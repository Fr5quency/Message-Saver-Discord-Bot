// Only fixed operational notices go to Pushover. No raw errors or Discord data.
use std::{env, sync::OnceLock, time::Duration};
use tokio::sync::mpsc;
static QUEUE: OnceLock<mpsc::Sender<String>> = OnceLock::new();
pub fn enabled() -> bool {
    QUEUE.get().is_some()
}
fn configured() -> Option<(String, String)> {
    let token = env::var("PUSHOVER_APP_TOKEN").ok()?;
    let user = env::var("PUSHOVER_USER_KEY").ok()?;
    if token.is_empty() || user.is_empty() {
        return None;
    }
    Some((token, user))
}
pub fn start() {
    let Some((token, user)) = configured() else {
        return;
    };
    let Ok(client) = reqwest::Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(12))
        .build()
    else {
        return;
    };
    let (tx, mut rx) = mpsc::channel::<String>(24);
    if QUEUE.set(tx).is_err() {
        return;
    }
    tokio::spawn(async move {
        while let Some(msg) = rx.recv().await {
            let response = client
                .post("https://api.pushover.net/1/messages.json")
                .form(&[("token", &token), ("user", &user), ("message", &msg)])
                .send()
                .await;
            if !response.is_ok_and(|r| r.status().is_success()) {
                crate::history::event(
                    "Push delivery failed",
                    "",
                    "Check Pushover keys, network and allowance",
                );
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    });
}
fn send(text: String) {
    if let Some(tx) = QUEUE.get() {
        let _ = tx.try_send(format!("Message Saver · {text}"));
    }
}
pub fn address(url: &str) {
    if env::var("PUSHOVER_INCLUDE_LINK").as_deref() == Ok("1") {
        send(format!("HTTPS link ready · {url}"))
    } else {
        send("HTTPS link ready. Check the local dashboard for the current address.".into())
    }
}
pub fn notice(kind: &str, detail: &str) {
    match kind {
        "Disconnected"
            if detail.starts_with('#') && detail[1..].bytes().all(|b| b.is_ascii_digit()) =>
        {
            send(format!("Bot {detail} disconnected"))
        }
        "Low disk space"
        | "Archive nearly full"
        | "Archive limit reached"
        | "Backup failed"
        | "Database check failed"
        | "Tunnel unavailable"
        | "HTTPS check failed"
        | "Emergency lockdown"
        | "Login throttled"
        | "Push test" => send(kind.into()),
        _ => {}
    }
}
pub fn version() {
    if !enabled() {
        return;
    }
    let v = env!("CARGO_PKG_VERSION");
    let path = "data/last-push-version";
    if std::fs::read_to_string(path).as_deref().ok() != Some(v) {
        send(format!("Version {v} is running"));
        let _ = std::fs::write(path, v);
    }
}
