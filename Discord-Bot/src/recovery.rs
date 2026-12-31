// Both prompts share the remote authenticator's replay protection. Only the
// local dashboard can request a code from this instance's interactive console.
use crate::{
    access::Access,
    remote::Remote,
    session::{random, Auth},
    vault,
};
use anyhow::{Context, Result};
use crossterm::{
    cursor::MoveTo,
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen},
};
use std::{
    io::{self, IsTerminal, Write},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

const TTL: Duration = Duration::from_secs(90);
struct Challenge {
    id: String,
    code: Zeroizing<String>,
    issued: Instant,
    locked: bool,
    shown: bool,
}
#[derive(Default)]
struct State {
    pending: Option<Challenge>,
    last_issue: Option<Instant>,
    failures: Vec<Instant>,
}
impl State {
    fn limited(&mut self) -> bool {
        self.failures
            .retain(|t| t.elapsed() < Duration::from_secs(300));
        self.failures.len() >= 5
    }
    fn current(&self, locked: bool) -> Option<&Challenge> {
        self.pending
            .as_ref()
            .filter(|c| c.locked == locked && c.issued.elapsed() < TTL)
    }
}
pub struct Recovery {
    pub local: Arc<Auth>,
    pub remote: Remote,
    state: Mutex<State>,
    pub notice: tokio::sync::Notify,
    console_closed: tokio::sync::Mutex<bool>,
}
#[derive(Debug, PartialEq)]
pub enum Failure {
    Limited,
    Invalid,
}

pub fn interactive() -> bool {
    io::stdout().is_terminal() && io::stdin().is_terminal()
}

impl Recovery {
    pub fn new(local: Auth) -> Self {
        Self {
            remote: Remote::new(&local),
            local: Arc::new(local),
            state: Default::default(),
            notice: Default::default(),
            console_closed: Default::default(),
        }
    }
    // A detached password reader may still be alive when an update lands.
    // Wait for an active reveal to clear and restore the console before exit.
    pub async fn close(&self) {
        self.state.lock().unwrap().pending = None;
        *self.console_closed.lock().await = true;
    }
    pub fn request(&self, locked: bool) -> Result<String, Failure> {
        let mut state = self.state.lock().unwrap();
        if state.limited()
            || state
                .last_issue
                .is_some_and(|t| t.elapsed() < Duration::from_secs(15))
        {
            return Err(Failure::Limited);
        }
        let id = hex::encode(&random()[..16]);
        let number = u64::from_le_bytes(random()[..8].try_into().unwrap()) % 100_000_000;
        let issued = Instant::now();
        state.last_issue = Some(issued);
        state.pending = Some(Challenge {
            id: id.clone(),
            code: Zeroizing::new(format!("{number:08}")),
            issued,
            locked,
            shown: false,
        });
        if !locked {
            self.notice.notify_one();
        }
        Ok(id)
    }
    fn take_display(&self, locked: bool) -> Option<(String, Zeroizing<String>)> {
        let mut state = self.state.lock().unwrap();
        if state.current(locked)?.shown {
            return None;
        }
        let c = state.pending.as_mut()?;
        c.shown = true;
        Some((c.id.clone(), c.code.clone()))
    }
    fn visible(&self, id: &str, locked: bool) -> bool {
        self.state
            .lock()
            .unwrap()
            .current(locked)
            .is_some_and(|c| c.id == id)
    }
    pub fn transition(&self, locked: bool) {
        let mut state = self.state.lock().unwrap();
        if state.current(locked).is_none() {
            state.pending = None;
        }
    }
    fn check(&self, valid: impl FnOnce(&State) -> bool) -> Result<(), Failure> {
        let mut state = self.state.lock().unwrap();
        if state.limited() {
            return Err(Failure::Limited);
        }
        if !valid(&state) {
            state.failures.push(Instant::now());
            if state.limited() {
                state.pending = None;
            }
            return Err(Failure::Invalid);
        }
        state.pending = None;
        Ok(())
    }
    pub fn authenticate(&self, code: &str) -> Result<(), Failure> {
        self.check(|_| self.remote.auth.consume_code(code))
    }
    pub fn redeem(&self, id: &str, code: &str, locked: bool) -> Result<(), Failure> {
        self.check(|s| {
            s.current(locked).is_some_and(|c| {
                c.shown && c.id == id && bool::from(c.code.as_bytes().ct_eq(code.as_bytes()))
            })
        })
    }
    pub async fn show_unlocked(&self, access: &Access) -> Result<()> {
        if !interactive() || !access.unlocked() {
            return Ok(());
        }
        if let Some((id, code)) = self.take_display(false) {
            execute!(io::stdout(), EnterAlternateScreen)?;
            access.hide_messages(true);
            let _screen = CodeScreen(access);
            show_code(&code)?;
            while access.unlocked() && self.visible(&id, false) {
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
        Ok(())
    }
    // Called only on the locked alternate screen, with a live log key.
    pub fn unlock(
        &self,
        record: &str,
        key: &vault::Key,
        mut reminder: Option<Vec<u8>>,
    ) -> Result<Option<Vec<u8>>> {
        loop {
            println!("Type forgot for terminal recovery or code to approve a dashboard request.");
            let input = Zeroizing::new(rpassword::prompt_password("Terminal token (hidden): ")?);
            if input.eq_ignore_ascii_case("forgot") {
                if !interactive() {
                    println!("Recovery requires an interactive console.");
                    continue;
                }
                let proof = match self.remote.auth.factor() {
                    "On" => self.authenticate(&Zeroizing::new(rpassword::prompt_password(
                        "Google Authenticator code: ",
                    )?)),
                    "Off" if self.local.local_reminder().is_some() => {
                        let answer = Zeroizing::new(rpassword::prompt_password(
                            "Dashboard token (hidden): ",
                        )?);
                        self.check(|_| {
                            self.remote.auth.factor() == "Off"
                                && self.local.matches_dashboard(&answer)
                        })
                    }
                    _ => {
                        println!("Recovery unavailable. Use your terminal token.");
                        continue;
                    }
                };
                match proof {
                    Err(Failure::Limited) => {
                        println!("Too many attempts. Try recovery again in five minutes.")
                    }
                    Err(Failure::Invalid) => println!("Verification failed. Try again."),
                    Ok(()) => {
                        crate::history::event("Terminal recovery", "", "Local console");
                        if let Some(data) = &reminder {
                            let closed = self.console_closed.blocking_lock();
                            anyhow::ensure!(!*closed, "Console closed");
                            if reveal(key, data)? {
                                return Ok(reminder);
                            }
                            println!("Reminder cleared. Terminal still locked.");
                        } else {
                            println!("This session started on an older version. Sign in with the original terminal token once to enable reminders.");
                            return Ok(None);
                        }
                    }
                }
                continue;
            }
            let approve = input.eq_ignore_ascii_case("code");
            let answer = if approve {
                if !interactive() || self.state.lock().unwrap().current(true).is_none() {
                    println!("Request a fresh code on the local dashboard first.");
                    continue;
                }
                Zeroizing::new(rpassword::prompt_password(
                    "Confirm terminal token (hidden): ",
                )?)
            } else {
                input
            };
            if vault::verify(record, &answer)?.is_none() {
                eprintln!("Incorrect terminal token. Try again.");
                std::thread::sleep(Duration::from_secs(1));
                continue;
            }
            reminder = Some(vault::seal(key, vault::REMINDER, answer.as_bytes())?);
            drop(answer);
            if !approve {
                return Ok(reminder);
            }
            if let Some((id, code)) = self.take_display(true) {
                let closed = self.console_closed.blocking_lock();
                anyhow::ensure!(!*closed, "Console closed");
                show_code(&code)?;
                while self.visible(&id, true) {
                    std::thread::sleep(Duration::from_millis(100));
                }
                clear()?;
            }
            println!("Terminal still locked.");
        }
    }
}
fn clear() -> io::Result<()> {
    execute!(io::stdout(), Clear(ClearType::All), MoveTo(0, 0))
}
struct CodeScreen<'a>(&'a Access);
impl Drop for CodeScreen<'_> {
    fn drop(&mut self) {
        let _ = clear();
        let _ = execute!(io::stdout(), LeaveAlternateScreen);
        self.0.hide_messages(false);
    }
}
fn show_code(code: &str) -> io::Result<()> {
    clear()?;
    println!("Dashboard recovery code: {code}\nUse only in the local dashboard. Expires 90 seconds after request.");
    io::stdout().flush()
}
struct ReminderScreen;
impl Drop for ReminderScreen {
    fn drop(&mut self) {
        let _ = clear();
        let _ = terminal::disable_raw_mode();
    }
}
fn reveal(key: &vault::Key, data: &[u8]) -> Result<bool> {
    let bytes = Zeroizing::new(vault::open(key, vault::REMINDER, data)?);
    let token = std::str::from_utf8(&bytes)
        .ok()
        .filter(|s| crate::config::valid_secret(s))
        .context("Invalid reminder")?;
    clear()?;
    terminal::enable_raw_mode()?;
    let _screen = ReminderScreen;
    print!("Terminal token: {token}\r\nSave it in a password manager. Press Enter within 30 seconds to clear and unlock.\r\n");
    io::stdout().flush()?;
    let deadline = Instant::now() + Duration::from_secs(30);
    while Instant::now() < deadline
        && event::poll(deadline.saturating_duration_since(Instant::now()))?
    {
        if matches!(event::read()?,Event::Key(k) if k.code==KeyCode::Enter && k.kind==KeyEventKind::Press)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn service() -> Recovery {
        Recovery::new(Auth::new("x".repeat(40), &random()))
    }
    #[test]
    fn code_requires_display_same_request_and_lock_state() {
        let r = service();
        let id = r.request(true).unwrap();
        assert_eq!(r.request(true), Err(Failure::Limited));
        assert!(r.take_display(false).is_none());
        let code = r
            .state
            .lock()
            .unwrap()
            .pending
            .as_ref()
            .unwrap()
            .code
            .clone();
        assert!(r.redeem(&id, &code, true).is_err());
        assert_eq!(r.take_display(true).unwrap().0, id);
        assert!(r.redeem("other", &code, true).is_err());
        assert!(r.redeem(&id, &code, false).is_err());
        r.redeem(&id, &code, true).unwrap();
        assert!(r.redeem(&id, &code, true).is_err());
    }
    #[test]
    fn expiry_lock_transition_and_shared_attempt_limit() {
        let r = service();
        let id = r.request(false).unwrap();
        let (_, code) = r.take_display(false).unwrap();
        r.state.lock().unwrap().pending.as_mut().unwrap().issued -= TTL;
        assert!(r.redeem(&id, &code, false).is_err());
        r.transition(true);
        assert!(r.state.lock().unwrap().pending.is_none());
        for _ in 1..5 {
            assert_eq!(r.authenticate(""), Err(Failure::Invalid))
        }
        assert_eq!(r.check(|_| true), Err(Failure::Limited));
    }
}
