// Only signed-in dashboard requests or the local terminal can accept an offer.
// The client supplies a decision and version, never a download URL or a path.
mod install;
use crate::access::Access;
use anyhow::{ensure, Result};
pub use install::Prepared;
use reqwest::Client;
use ring::digest::{digest, SHA256};
use semver::Version;
use serde::{Deserialize, Serialize};
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::Notify;

const REPO: &str = "Fr5quency/Message-Saver-Discord-Bot";
// One check per installation, independent of the number of connected bots.
const CHECK_PERIOD: Duration = Duration::from_secs(180);
const CURRENT: &str = env!("CARGO_PKG_VERSION");
#[cfg(windows)]
const ASSET: &str = "MessageSaverBot-Setup.exe";
#[cfg(not(windows))]
const ASSET: &str = "setup-termux.sh";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
    state: String,
    size: usize,
    digest: Option<String>,
}
struct Offer {
    tag: String,
    version: String,
    size: usize,
    hash: String,
}
fn parse_release(data: &[u8]) -> Option<Offer> {
    let release: Release = serde_json::from_slice(data).ok()?;
    let version = release
        .tag_name
        .strip_prefix("MessageSaver")?
        .strip_suffix('V')?;
    // Earlier releases use both x.yV and x.y.zV tag formats.
    let normalized = if version.matches('.').count() == 1 {
        format!("{version}.0")
    } else {
        version.to_owned()
    };
    let v = Version::parse(&normalized).ok()?;
    if release.draft
        || release.prerelease
        || !v.pre.is_empty()
        || !v.build.is_empty()
        || v <= Version::parse(CURRENT).ok()?
    {
        return None;
    }
    let asset = release
        .assets
        .into_iter()
        .find(|a| a.name == ASSET && a.state == "uploaded")?;
    let hash = asset.digest?.strip_prefix("sha256:")?.to_owned();
    if hash.len() != 64
        || !hash.bytes().all(|c| c.is_ascii_hexdigit())
        || !(1..=128 * 1024 * 1024).contains(&asset.size)
    {
        return None;
    }
    Some(Offer {
        tag: release.tag_name,
        version: normalized,
        size: asset.size,
        hash,
    })
}

async fn get(client: &Client, url: String, max: usize, seconds: u64) -> Result<Vec<u8>> {
    let mut response = client
        .get(url)
        .timeout(Duration::from_secs(seconds))
        .send()
        .await?
        .error_for_status()?;
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        ensure!(bytes.len() + chunk.len() <= max, "Unexpected download size");
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}
fn verify(offer: &Offer, bytes: &[u8]) -> Result<()> {
    ensure!(
        bytes.len() == offer.size && hex::encode(digest(&SHA256, bytes)) == offer.hash,
        "Installer verification failed"
    );
    Ok(())
}
async fn prepare(client: &Client, offer: &Offer) -> Result<Prepared> {
    let url = format!(
        "https://github.com/{REPO}/releases/download/{}/{ASSET}",
        offer.tag
    );
    let bytes = get(client, url, offer.size, 300).await?;
    verify(offer, &bytes)?;
    let version = offer.version.clone();
    tokio::task::spawn_blocking(move || Prepared::stage(&version, &bytes)).await?
}

#[derive(Clone, Default, Serialize)]
pub struct Notice {
    version: String,
    state: &'static str,
}
#[derive(Default, Clone)]
pub struct Updates {
    notice: Arc<Mutex<Notice>>,
    changed: Arc<Notify>,
}
impl Updates {
    pub fn status(&self) -> Notice {
        self.notice.lock().unwrap().clone()
    }

    fn set(&self, version: &str, state: &'static str) {
        *self.notice.lock().unwrap() = Notice {
            version: version.into(),
            state,
        };
    }

    pub fn decide(&self, version: &str, action: &str) -> bool {
        let mut n = self.notice.lock().unwrap();
        if n.version != version || !matches!(n.state, "available" | "failed") {
            return false;
        }
        n.state = match action {
            "update" => "preparing",
            "ignore" => "ignored",
            _ => return false,
        };
        self.changed.notify_one();
        true
    }

    pub async fn watch(&self, access: Access) -> Prepared {
        let Ok(client) = Client::builder()
            .https_only(true)
            .user_agent(concat!("MessageSaver/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(8))
            .build()
        else {
            return std::future::pending().await;
        };
        self.watch_with(access, &client, CHECK_PERIOD, || async {
            let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
            let body = get(&client, url, 2 * 1024 * 1024, 15).await.ok()?;
            parse_release(&body)
        })
        .await
    }

    async fn watch_with<F: std::future::Future<Output = Option<Offer>>>(
        &self,
        access: Access,
        client: &Client,
        period: Duration,
        mut poll: impl FnMut() -> F,
    ) -> Prepared {
        let mut timer = tokio::time::interval(period);
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut offer: Option<Offer> = None;
        loop {
            tokio::select! {
                _=timer.tick()=>{
                    let Some(next)=poll().await else {continue};
                    // A decision can arrive while GitHub is responding. Check and
                    // publish under one lock so an accepted update is never lost.
                    let mut status=self.notice.lock().unwrap();
                    if status.state=="preparing" || status.version==next.version {continue}
                    *status=Notice {version:next.version.clone(),state:"available"};
                    if access.mode.files() && !access.unlocked() {
                        println!("Message Saver {}V available. Unlock the terminal for update options.",next.version);
                    }
                    offer=Some(next);
                }
                _=self.changed.notified()=>{
                    if self.status().state!="preparing" {continue}
                    let Some(next)=&offer else {continue};
                    if access.mode.files() { println!("Preparing the verified update. Saving continues during download and setup."); }
                    match prepare(client,next).await {
                        Ok(staged)=>{
                            self.set(&next.version,"installing");
                            return staged
                        }
                        Err(_)=>{
                            self.set(&next.version,"failed");
                            if access.mode.files() { eprintln!("Update failed. Check the network, free space and installer requirements. Your current installation is still running."); }
                        }
                    }
                }
            }
        }
    }
}

#[cfg(windows)]
pub fn windows_prompt(updates: Updates, version: String) {
    // A dedicated thread keeps the hourly lock and background writes independent.
    std::thread::spawn(move || {
        #[link(name = "user32")]
        extern "system" {
            fn MessageBoxW(hwnd: usize, text: *const u16, title: *const u16, flags: u32) -> i32;
        }
        let text:Vec<u16>=format!("Message Saver {version}V is available.\n\nYes — Update in this folder, keeping your settings and logs. This session will close when ready.\nNo — Ignore this version for this session.\0").encode_utf16().collect();
        let title: Vec<u16> = "Message Saver | Update available\0"
            .encode_utf16()
            .collect();
        // MB_YESNO | MB_ICONINFORMATION | MB_DEFBUTTON2
        let choice = unsafe { MessageBoxW(0, text.as_ptr(), title.as_ptr(), 0x124) };
        updates.decide(&version, if choice == 6 { "update" } else { "ignore" });
    });
}

impl Notice {
    pub fn offered(&self) -> Option<&str> {
        matches!(self.state, "available" | "failed").then_some(&self.version)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn sample() -> serde_json::Value {
        json!({"tag_name":"MessageSaver20.10.0V","draft":false,"prerelease":false,
            "assets":[{"name":ASSET,"state":"uploaded","size":3,
            "digest":format!("sha256:{}",hex::encode(digest(&SHA256,b"abc")))}]})
    }
    #[tokio::test]
    async fn new_release_during_session_and_ignore_until_next_version() {
        assert_eq!(CHECK_PERIOD, Duration::from_secs(180));
        let updates = Updates::default();
        let client = Client::new();
        let mut polls = 0;
        let done = Notify::new();
        let watch = updates.watch_with(
            Access::new(crate::access::Mode::Website),
            &client,
            Duration::from_millis(10),
            || {
                polls += 1;
                let mut release = sample();
                // Inspect the previous tick before supplying the next response.
                let status = updates.status();
                match polls {
                    1 => release["tag_name"] = json!(format!("MessageSaver{CURRENT}V")),
                    2 => {
                        assert!(status.offered().is_none());
                        release = json!(null);
                    }
                    3 => assert!(status.offered().is_none()),
                    4 => {
                        assert_eq!(status.offered(), Some("20.10.0"));
                        assert!(updates.decide("20.10.0", "ignore"));
                    }
                    5 => {
                        assert_eq!(status.state, "ignored");
                        release["tag_name"] = json!("MessageSaver20.11.0V");
                    }
                    _ => {
                        assert_eq!(status.offered(), Some("20.11.0"));
                        done.notify_one();
                        release = json!(null);
                    }
                }
                std::future::ready(parse_release(release.to_string().as_bytes()))
            },
        );
        tokio::select! {
            _=watch => panic!("unexpected install"),
            _=tokio::time::sleep(Duration::from_secs(5)) => panic!("stopped polling"),
            _=done.notified()=>{},
        }
    }

    #[test]
    fn only_newer_official_format_stable_versions() {
        let mut r = sample();
        let read = |v: &serde_json::Value| parse_release(v.to_string().as_bytes());
        let offer = read(&r).unwrap();
        r["tag_name"] = json!("MessageSaver3.1V");
        let short = read(&r).unwrap();
        assert_eq!(short.version, "3.1.0");
        assert_eq!(short.tag, "MessageSaver3.1V");
        assert_eq!(offer.version, "20.10.0");
        assert!(verify(&offer, b"abc").is_ok());
        assert!(verify(&offer, b"xyz").is_err());
        assert!(verify(&offer, b"abcd").is_err());
        for tag in [
            "MessageSaver2.2.1V",
            "MessageSaver20.1.0-betaV",
            "../../installer",
            "MessageSaver9.1.2+buildV",
        ] {
            r["tag_name"] = json!(tag);
            assert!(read(&r).is_none());
        }
        r["tag_name"] = json!(format!("MessageSaver{CURRENT}V"));
        assert!(read(&r).is_none());
        for field in ["draft", "prerelease"] {
            let mut bad = sample();
            bad[field] = json!(true);
            assert!(read(&bad).is_none());
        }
        for (key, value) in [
            ("name", json!("other")),
            ("state", json!("pending")),
            ("digest", json!(null)),
            ("size", json!(0)),
        ] {
            let mut bad = sample();
            bad["assets"][0][key] = value;
            assert!(read(&bad).is_none());
        }
    }

    #[test]
    fn reject_stale_duplicate_or_unsolicited_decisions() {
        let u = Updates::default();
        assert!(!u.decide("", "update"));
        u.set("3.0.0", "available");
        assert!(!u.decide("3.0.1", "update"));
        assert!(!u.decide("3.0.0", "other"));
        assert!(u.decide("3.0.0", "ignore"));
        assert!(!u.decide("3.0.0", "update"));
        u.set("3.0.1", "available");
        assert!(u.decide("3.0.1", "update"));
        assert!(!u.decide("3.0.1", "update"));
        u.set("3.0.1", "failed");
        assert!(u.decide("3.0.1", "update"));
    }
}
