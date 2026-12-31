use crate::vault;
use anyhow::{bail, Result};
#[cfg(unix)]
use std::io::IsTerminal;
use std::{
    io::{self, Write},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode {
    Terminal,
    Website,
    Both,
    Viewer,
}
impl Mode {
    pub fn choose() -> Result<Self> {
        loop {
            println!("\nMessage Saver 2.5.1V\n  1  Terminal + Logs folder\n  2  Website only\n  3  Both\n  4  Open protected logs");
            print!("Choose 1, 2, 3 or 4: ");
            io::stdout().flush()?;
            let mut choice = String::new();
            if io::stdin().read_line(&mut choice)? == 0 {
                bail!("Start Message Saver in an interactive console to choose an output.");
            }
            match choice.trim() {
                "1" => return Ok(Self::Terminal),
                "2" => return Ok(Self::Website),
                "3" => return Ok(Self::Both),
                "4" => return Ok(Self::Viewer),
                _ => println!("Please enter a number from 1 to 4."),
            }
        }
    }
    pub fn web(self) -> bool {
        matches!(self, Self::Website | Self::Both)
    }
    pub fn files(self) -> bool {
        matches!(self, Self::Terminal | Self::Both)
    }
}

const HOUR: Duration = Duration::from_secs(3600);

#[derive(Clone)]
pub struct Access {
    pub mode: Mode,
    pub window: Duration,
    pub key: Option<vault::Key>,
    pub reminder: Option<Vec<u8>>,
    until: Arc<Mutex<Option<Instant>>>,
    hidden: Arc<AtomicBool>,
}
impl Access {
    pub fn new(mode: Mode) -> Self {
        Self {
            mode,
            window: HOUR,
            key: None,
            reminder: None,
            until: Arc::new(Mutex::new(None)),
            hidden: Default::default(),
        }
    }
    pub fn connected(&self) {
        if self.mode.files() {
            self.until
                .lock()
                .unwrap()
                .get_or_insert_with(|| Instant::now() + self.window);
        }
    }
    // An automatic restart must not buy another hour or unlock a locked terminal.
    // Zero denotes a timer which has not yet started.
    pub fn lock_at(&self) -> u64 {
        self.until.lock().unwrap().map_or(0, |end| {
            crate::database::now() as u64 + end.saturating_duration_since(Instant::now()).as_secs()
        })
    }
    pub fn resume_lock(&self, deadline: u64) {
        if self.mode.files() && deadline != 0 {
            let seconds = deadline
                .saturating_sub(crate::database::now() as u64)
                .min(self.window.as_secs());
            *self.until.lock().unwrap() = Some(Instant::now() + Duration::from_secs(seconds));
        }
    }
    pub fn hide_messages(&self, hidden: bool) {
        self.hidden.store(hidden, Ordering::Relaxed);
    }
    pub fn show_messages(&self) -> bool {
        self.unlocked() && !self.hidden.load(Ordering::Relaxed)
    }
    pub fn unlocked(&self) -> bool {
        self.until
            .lock()
            .unwrap()
            .is_none_or(|deadline| Instant::now() < deadline)
    }
    // Once started by the first connection, the deadline survives all disconnects.
    async fn wait_for_lock(&self) {
        while self.unlocked() {
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
    async fn offer_updates(&self, updates: &crate::update::Updates) {
        let mut announced = String::new();
        loop {
            let notice = updates.status();
            if let Some(version) = notice.offered() {
                if version != announced {
                    announced = version.to_owned();
                    #[cfg(windows)]
                    crate::update::windows_prompt(updates.clone(), announced.clone());
                    #[cfg(unix)]
                    println!("Message Saver {version}V available. Type U then Enter to update and close, or I then Enter to ignore.");
                }
                #[cfg(unix)]
                if io::stdin().is_terminal() {
                    let mut input = libc::pollfd {
                        fd: 0,
                        events: libc::POLLIN,
                        revents: 0,
                    };
                    // Only read a completed terminal line. Never leave a reader at the hourly password prompt.
                    if unsafe { libc::poll(&mut input, 1, 0) } > 0
                        && input.revents & libc::POLLIN != 0
                    {
                        let mut line = String::new();
                        if io::stdin().read_line(&mut line).is_ok() {
                            match line.trim().to_ascii_lowercase().as_str() {
                                "u" | "update" => {
                                    updates.decide(version, "update");
                                }
                                "i" | "ignore" => {
                                    updates.decide(version, "ignore");
                                }
                                _ => println!("Type U to update or I to ignore."),
                            }
                        }
                    }
                }
            } else {
                announced.clear();
            }
            tokio::time::sleep(Duration::from_secs(1)).await;
        }
    }
    pub async fn monitor(
        self,
        token: String,
        updates: crate::update::Updates,
        recovery: Arc<crate::recovery::Recovery>,
    ) -> Result<()> {
        let mut reminder = self.reminder.clone();
        let mut inherited_lock = !self.unlocked();
        loop {
            tokio::select! {
                biased;
                _=self.wait_for_lock()=>{},
                _=recovery.notice.notified()=>{recovery.show_unlocked(&self).await?;continue},
                _=self.offer_updates(&updates)=>unreachable!(),
            }
            use crossterm::{
                cursor::MoveTo,
                execute,
                terminal::{Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
            };
            execute!(
                io::stdout(),
                EnterAlternateScreen,
                Clear(ClearType::All),
                MoveTo(0, 0)
            )?;
            println!("Terminal locked. Saving continues in the background.");
            // A detached reader lets Ctrl+C stop the service even at a password prompt.
            let (send, recv) = tokio::sync::oneshot::channel();
            recovery.transition(true);
            let record = token.clone();
            let key = self.key.clone().expect("file mode needs key");
            let service = recovery.clone();
            std::thread::spawn(move || {
                let _ = send.send(service.unlock(&record, &key, reminder));
            });
            // Never restore the previous screen if the prompt failed or the reader stopped.
            reminder = recv.await??;
            if inherited_lock {
                // An exec during the previous hidden prompt skips its cleanup.
                // Never restore echo until authentication has succeeded.
                crate::restart::finish_interrupted_prompt();
                inherited_lock = false;
            }
            execute!(io::stdout(), LeaveAlternateScreen)?;
            *self.until.lock().unwrap() = Some(Instant::now() + self.window);
            recovery.transition(false);
            println!("Terminal unlocked.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn output_modes() {
        assert!(Mode::Both.files() && Mode::Both.web());
        assert!(Mode::Terminal.files() && !Mode::Terminal.web());
        assert!(Mode::Website.web() && !Mode::Website.files());
        assert!(!Mode::Viewer.web() && !Mode::Viewer.files());
    }

    #[tokio::test]
    async fn lock_does_not_wait_for_reconnection() {
        for mode in [Mode::Terminal, Mode::Both] {
            let access = Access::new(mode);
            assert!(access.until.lock().unwrap().is_none());
            access.connected();
            let deadline = access.until.lock().unwrap().unwrap();
            let other = access.clone();
            other.connected();
            assert_eq!(*access.until.lock().unwrap(), Some(deadline));
            *access.until.lock().unwrap() = Some(Instant::now() - Duration::from_secs(1));
            tokio::time::timeout(Duration::from_millis(100), other.wait_for_lock())
                .await
                .expect("expired session should lock even with no bots online");
            other.connected();
            assert!(!access.unlocked());
        }
    }

    #[tokio::test]
    async fn expired_session_still_saves_encrypted_files() {
        use crate::database::{now, Db, MessageRow};
        let tmp = tempfile::tempdir().unwrap();
        let mut access = Access::new(Mode::Both);
        let (_, key) = vault::register("synthetic-test-token").unwrap();
        access.key = Some(key.clone());
        *access.until.lock().unwrap() = Some(Instant::now());
        let db = Db::configured(":memory:", access.clone(), tmp.path().into()).unwrap();
        let ts = now();
        let msg = MessageRow {
            slot: 1,
            days: 7,
            attachments: Some(0),
            id: "31".into(),
            guild: "1".into(),
            channel: "2".into(),
            author: "3".into(),
            author_name: "delta".into(),
            bot_name: "Recorder".into(),
            content: "background test".into(),
            created: ts,
            edited: ts,
            bot: "4".into(),
            guild_name: "Server".into(),
            channel_name: "general".into(),
        };
        assert!(db.insert(msg, 0, true).await.unwrap());
        let file = tmp
            .path()
            .join("Server (1)/general (2)/delta (31).txt.locked");
        let data = std::fs::read(file).unwrap();
        assert!(vault::open(&key, "31", &data)
            .unwrap()
            .ends_with(b"background test"));
        assert_eq!(db.count(0).await.unwrap(), 1);
        assert!(!access.unlocked());
    }
}
