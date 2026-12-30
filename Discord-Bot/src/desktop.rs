// Native opt-in notices never include Discord content, credentials or usernames.
use crate::{bot::Statuses, update::Updates};
use std::process::{Command, Stdio};
use std::time::Duration;
fn send(message: &str) {
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut ps = Command::new("powershell.exe");
        ps.creation_flags(0x08000000).env("MS_NOTICE",message).args(["-NoProfile","-NonInteractive","-Command",r#"Add-Type -AssemblyName System.Windows.Forms; Add-Type -AssemblyName System.Drawing; $n=New-Object System.Windows.Forms.NotifyIcon; $n.Icon=[System.Drawing.SystemIcons]::Information; $n.Visible=$true; $n.ShowBalloonTip(5000,'Message Saver',$env:MS_NOTICE,[System.Windows.Forms.ToolTipIcon]::Info); Start-Sleep -Seconds 6; $n.Dispose()"#]);
        ps
    };
    #[cfg(unix)]
    let mut cmd = {
        let mut cmd = if cfg!(target_os = "android") {
            Command::new("termux-notification")
        } else {
            Command::new("notify-send")
        };
        if cfg!(target_os = "android") {
            cmd.args(["--title", "Message Saver", "--content", message]);
        } else {
            cmd.args(["Message Saver", message]);
        }
        cmd
    };
    for key in [
        "DISCORD_BOT_TOKENS",
        "TERMINAL_TOKEN",
        "DASHBOARD_TOKEN",
        "BACKUP_PASSWORD",
    ] {
        cmd.env_remove(key);
    }
    if !cmd
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
    {
        eprintln!("Desktop alert unavailable. Check notification permissions and tools.");
    }
}
pub async fn monitor(statuses: Statuses, updates: Updates) {
    let mut previous = vec![None; statuses.read().await.len()];
    let mut announced = String::new();
    loop {
        let mut alerts = vec![];
        for (prev, b) in previous.iter_mut().zip(statuses.read().await.iter()) {
            let online = b.state == "Connected";
            let current = (online, b.health.reconnects);
            if let Some((was, count)) = *prev {
                if was && !online {
                    alerts.push(format!("Bot #{} disconnected", b.slot));
                }
                if online && count != b.health.reconnects {
                    alerts.push(format!("Bot #{} reconnected", b.slot));
                }
            }
            *prev = Some(current);
        }
        if let Some(v) = updates.status().offered() {
            if v != announced {
                announced = v.to_owned();
                alerts.push(format!("Version {v} is available"));
            }
        }
        if !alerts.is_empty() {
            let message = alerts.join(" · ");
            tokio::task::spawn_blocking(move || send(&message));
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
}
