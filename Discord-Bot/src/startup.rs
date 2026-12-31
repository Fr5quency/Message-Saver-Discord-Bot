// Register a visible per-user login shortcut only on explicit local request.
use crate::access::Mode;
use anyhow::{ensure, Context, Result};
#[cfg(not(windows))]
use std::path::Path;
use std::{fs, path::PathBuf};
const LAST: &str = "data/last-mode";
pub fn remember(mode: Mode) -> Result<()> {
    fs::create_dir_all("data")?;
    let mut t = tempfile::NamedTempFile::new_in("data")?;
    use std::io::Write;
    write!(t, "{mode:?}")?;
    t.persist(LAST)?;
    Ok(())
}
pub fn mode() -> Result<Mode> {
    match fs::read_to_string(LAST)?.as_str() {
        "Website" => Ok(Mode::Website),
        "Terminal" => Ok(Mode::Terminal),
        "Both" => Ok(Mode::Both),
        _ => anyhow::bail!("Choose a mode manually once before enabling startup"),
    }
}
fn target() -> Result<PathBuf> {
    if cfg!(windows) {
        return Ok(
            PathBuf::from(std::env::var_os("APPDATA").context("Missing APPDATA")?)
                .join("Microsoft/Windows/Start Menu/Programs/Startup/Message Saver.lnk"),
        );
    }
    ensure!(
        cfg!(target_os = "linux"),
        "Startup requires Windows or Linux desktop"
    );
    let dir = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or(
            PathBuf::from(std::env::var_os("HOME").context("Missing HOME")?).join(".config"),
        );
    Ok(dir.join("autostart/message-saver.desktop"))
}
pub fn installed() -> bool {
    target().is_ok_and(|p| p.is_file())
}
#[cfg(not(windows))]
fn desktop(exe: &Path) -> Result<String> {
    let raw = exe.to_str().context("Expected a UTF-8 path")?;
    ensure!(
        !raw.contains(['\n', '\r', '"', '`', '$', '\\']),
        "Choose an installation path without special characters"
    );
    let safe = raw.replace('%', "%%");
    Ok(format!("[Desktop Entry]\nType=Application\nName=Message Saver\nExec=\"{safe}\" --startup\nTerminal=true\n"))
}
pub fn configure(on: bool) -> Result<()> {
    let path = target()?;
    if !on {
        if path.try_exists()? {
            fs::remove_file(path)?;
        }
        println!("Login startup disabled.");
        return Ok(());
    }
    let exe = std::env::current_exe()?;
    ensure!(
        exe.parent() == Some(std::env::current_dir()?.as_path()),
        "Run from the installation directory"
    );
    mode().context("Start Message Saver manually once before enabling this")?;
    ensure!(
        !path.try_exists()?,
        "Startup entry already exists. Disable it before changing installations."
    );
    fs::create_dir_all(path.parent().unwrap())?;
    #[cfg(windows)]
    {
        let status=std::process::Command::new("powershell.exe").env("MS_TARGET",&exe).env("MS_LINK",&path).args(["-NoProfile","-NonInteractive","-Command",r#"$ErrorActionPreference='Stop'; $s=(New-Object -ComObject WScript.Shell).CreateShortcut($env:MS_LINK); $s.TargetPath=$env:MS_TARGET; $s.Arguments='--startup'; $s.WorkingDirectory=Split-Path $env:MS_TARGET; $s.Save()"#]).status()?;
        ensure!(
            status.success() && path.is_file(),
            "Could not create startup shortcut"
        );
    }
    #[cfg(not(windows))]
    {
        use std::io::Write;
        let body = desktop(&exe)?;
        fs::File::create_new(path)?.write_all(body.as_bytes())?;
    }
    println!(
        "Startup enabled at desktop sign-in. Protected log modes prompt for the terminal token."
    );
    Ok(())
}
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    #[test]
    fn launch_path() {
        let line = desktop(Path::new("/home/test user/Bot 20%/discord_client")).unwrap();
        assert!(line.contains("Exec=\"/home/test user/Bot 20%%/discord_client\" --startup"));
        assert!(desktop(Path::new("/home/user/x\nExec=bad")).is_err());
    }
}
