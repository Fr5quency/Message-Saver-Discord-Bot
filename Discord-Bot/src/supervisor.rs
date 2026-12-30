// The parent owns the session key and the install lock. Only the worker opens
// the gateway and the web listener. No credentials go in the control directory.
use crate::{history, restart::Session, update};
use anyhow::{ensure, Context, Result};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use tempfile::TempDir;
use tokio::time::sleep;

#[derive(serde::Serialize, serde::Deserialize)]
pub struct Switch {
    pub version: String,
    pub notes: String,
    pub restart: bool,
    pub deadline: u64,
    pub stopped: Vec<u8>,
}
pub fn worker_dir() -> Result<PathBuf> {
    let dir = PathBuf::from(std::env::args_os().nth(2).context("Missing session")?);
    ensure!(
        dir.parent() == Some(std::env::current_dir()?.as_path())
            && dir
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .starts_with(".message-saver-session-")
            && dir.symlink_metadata()?.is_dir(),
        "Invalid session"
    );
    Ok(dir)
}
pub async fn stop(dir: &Path) {
    let Ok(lease) = fs::File::open(dir.join("lease")) else {
        return;
    };
    while !dir.join("stop").exists() {
        if lease.try_lock_shared().is_ok() {
            break;
        }
        sleep(Duration::from_millis(300)).await;
    }
}
struct Trial {
    previous: TempDir,
    state: Switch,
}
impl Trial {
    fn restore(self) -> Result<()> {
        history::event("Automatic rollback", &self.state.version, &self.state.notes);
        let path = self.previous.keep();
        update::undo(Path::new("."), &path)
            .with_context(|| format!("Keep original files in {}", path.display()))?;
        // This private directory was created by us and contains only staging files.
        let _ = fs::remove_dir_all(path);
        Ok(())
    }
}
fn retry(crashes: &mut Vec<Instant>, now: Instant) -> Option<Duration> {
    crashes.retain(|t| now.duration_since(*t) < Duration::from_secs(300));
    if crashes.len() >= 3 {
        return None;
    }
    crashes.push(now);
    Some(Duration::from_secs(1 << crashes.len()))
}
pub async fn run(mut session: Session, imported: Vec<std::ffi::OsString>) -> Result<()> {
    let exe = std::env::current_exe()?;
    let mut crashes = Vec::new();
    let mut trial: Option<Trial> = None;
    let mut resumed = std::env::args().nth(1).as_deref() == Some("--resume-update");
    #[cfg(windows)]
    if session.access.mode == crate::access::Mode::Website {
        #[link(name = "kernel32")]
        extern "system" {
            fn FreeConsole() -> i32;
        }
        // Detach the supervisor as well as the website-only worker.
        unsafe {
            FreeConsole();
        }
    }
    loop {
        let dir = tempfile::Builder::new()
            .prefix(".message-saver-session-")
            .tempdir_in(std::env::current_dir()?)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700))?;
        }
        let marker = |name: &str| dir.path().join(name);
        let lease = fs::File::create(marker("lease"))?;
        lease.try_lock()?;
        if trial.is_some() {
            fs::write(marker("trial"), b"")?;
        }
        let probe = trial.as_ref().is_some_and(|t| !t.state.restart);
        if probe {
            fs::write(marker("probe"), b"")?;
        }
        if resumed {
            fs::write(marker("resumed"), b"")?;
        }
        let mut command = session.command(&exe)?;
        command.arg("--worker").arg(dir.path());
        for key in &imported {
            command.env_remove(key);
        }
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(e) => {
                if let Some(t) = trial.take() {
                    let manual = !t.state.restart;
                    t.restore()?;
                    if manual {
                        return Ok(());
                    }
                    continue;
                }
                return Err(e.into());
            }
        };
        let start = Instant::now();
        let mut ready = false;
        let mut stopping = false;
        let status = loop {
            ready |= marker("ready").exists();
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if !ready && trial.is_some() && start.elapsed() > Duration::from_secs(60) {
                let _ = child.kill();
                break child.wait()?;
            }
            if ready && !probe && start.elapsed() >= Duration::from_secs(3) {
                if let Some(t) = trial.take() {
                    history::event("Installed", &t.state.version, &t.state.notes);
                }
            }
            tokio::select! {
                _=tokio::signal::ctrl_c(), if !stopping=>{stopping=true;let _=fs::write(marker("stop"),b"");}
                _=sleep(Duration::from_millis(200))=>{}
            }
        };
        ready |= marker("ready").exists();
        if stopping && !marker("swapped").exists() {
            return Ok(());
        }
        if let Some(t) = trial.take() {
            if !ready || !status.success() {
                let manual = !t.state.restart;
                t.restore()?;
                if manual {
                    return Ok(());
                }
                continue;
            }
            history::event("Installed", &t.state.version, &t.state.notes);
            if probe {
                println!("Update verified. Start Message Saver again to resume.");
                return Ok(());
            }
        }
        if marker("swapped").exists() {
            let state: Switch = match fs::read(marker("request"))
                .ok()
                .and_then(|v| serde_json::from_slice(&v).ok())
            {
                Some(s) => s,
                None => {
                    let path = dir.keep();
                    update::undo(Path::new("."), &path)?;
                    anyhow::bail!("Interrupted handoff. Previous files restored")
                }
            };
            session.access.resume_lock(state.deadline);
            session.stopped = state.stopped.clone();
            trial = Some(Trial {
                previous: dir,
                state,
            });
            resumed = true;
            continue;
        }
        if status.success() {
            return Ok(());
        }
        if marker("request").exists() {
            let path = dir.keep();
            update::undo(Path::new("."), &path)?;
            anyhow::bail!(
                "Installation interrupted. Check the restored files and reopen Message Saver."
            )
        }
        ensure!(
            ready,
            "Worker failed before startup. Check settings, database and dashboard port."
        );
        let Some(delay) = retry(&mut crashes, Instant::now()) else {
            history::event("Recovery stopped", "", "");
            anyhow::bail!("Three restarts in five minutes. Check diagnostics before reopening.")
        };
        history::event("Crash recovery", "", "");
        // Crash data is untrusted. Fail closed for terminal output while saving resumes.
        session.access.resume_lock(1);
        if let Ok(bytes) = fs::read(marker("stopped")) {
            if bytes.len() <= 384 {
                session.stopped = bytes;
            }
        }
        resumed = true;
        tokio::select! {_=sleep(delay)=>{},_=tokio::signal::ctrl_c()=>return Ok(())}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn limits_restarts_and_recovers_after_cooldown() {
        let mut recent = vec![];
        let t = Instant::now();
        for seconds in [2, 4, 8] {
            assert_eq!(retry(&mut recent, t), Some(Duration::from_secs(seconds)))
        }
        assert_eq!(retry(&mut recent, t), None);
        assert!(retry(&mut recent, t + Duration::from_secs(301)).is_some());
    }
}
