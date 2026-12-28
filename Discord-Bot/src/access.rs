use anyhow::{bail, Context, Result};
use std::{io::{self, Write}, sync::{Arc, Mutex}, time::{Duration, Instant}};
use subtle::ConstantTimeEq;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Mode { Terminal, Website, Both }
impl Mode {
    pub fn choose() -> Result<Self> {
        loop {
            println!("\nMessage Saver 2.2V\n  1  Terminal + Logs folder\n  2  Website only\n  3  Both");
            print!("Choose 1, 2 or 3: ");
            io::stdout().flush()?;
            let mut choice = String::new();
            if io::stdin().read_line(&mut choice)? == 0 {
                bail!("Start Message Saver in an interactive console to choose an output.");
            }
            match choice.trim() {
                "1" => return Ok(Self::Terminal),
                "2" => return Ok(Self::Website),
                "3" => return Ok(Self::Both),
                _ => println!("Please enter a number from 1 to 3."),
            }
        }
    }
    pub fn web(self) -> bool { self != Self::Terminal }
    pub fn files(self) -> bool { self != Self::Website }
}

pub fn login(secret: &str) -> Result<()> {
    loop {
        let input = rpassword::prompt_password("Terminal token (hidden): ")
            .context("Open an interactive terminal to unlock the archive")?;
        if bool::from(input.as_bytes().ct_eq(secret.as_bytes())) { return Ok(()); }
        eprintln!("Incorrect terminal token. Try again.");
        std::thread::sleep(Duration::from_secs(1));
    }
}

const HOUR: Duration = Duration::from_secs(3600);

#[derive(Clone)]
pub struct Access {
    pub mode: Mode,
    until: Arc<Mutex<Option<Instant>>>,
}
impl Access {
    pub fn new(mode: Mode) -> Self {
        Self { mode, until: Arc::new(Mutex::new(None)) }
    }
    pub fn connected(&self) {
        if self.mode.files() {
            self.until.lock().unwrap().get_or_insert_with(|| Instant::now()+HOUR);
        }
    }
    pub fn unlocked(&self) -> bool {
        self.until.lock().unwrap().is_none_or(|deadline| Instant::now() < deadline)
    }
    pub async fn monitor(self, token: String, statuses: crate::bot::Statuses) -> Result<()> {
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            if self.unlocked() || !statuses.read().await.iter().any(|b| b.state == "Connected") { continue; }
            use crossterm::{execute,terminal::{EnterAlternateScreen, LeaveAlternateScreen, Clear, ClearType}, cursor::MoveTo};
            execute!(io::stdout(), EnterAlternateScreen, Clear(ClearType::All), MoveTo(0,0))?;
            println!("Terminal locked. Saving continues in the background.");
            // A detached reader lets Ctrl+C stop the service even at a password prompt.
            let (send,recv) = tokio::sync::oneshot::channel();
            let key = token.clone();
            std::thread::spawn(move || { let _ = send.send(login(&key)); });
            let result = recv.await;
            execute!(io::stdout(), LeaveAlternateScreen)?;
            result??;
            *self.until.lock().unwrap() = Some(Instant::now()+HOUR);
            println!("Terminal unlocked.");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn modes_and_hourly_lock() {
        assert!(Mode::Both.files() && Mode::Both.web());
        assert!(!Mode::Terminal.web() && !Mode::Website.files());
        let a=Access::new(Mode::Terminal);
        a.connected();
        let b=a.clone();
        assert!(a.unlocked());
        *a.until.lock().unwrap()=Some(Instant::now()-Duration::from_secs(1));
        b.connected();
        assert!(!b.unlocked());
    }
}
