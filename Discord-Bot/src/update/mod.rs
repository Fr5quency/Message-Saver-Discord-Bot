// An explicit config opt-in, signed-in dashboard or local terminal can accept an offer.
// The client supplies a decision and version, never a download URL or a path.
mod install;
use crate::access::Access;
use anyhow::{ensure, Result};
pub use install::{undo, Prepared};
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
    #[serde(default)]
    body: Option<String>,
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

pub(crate) async fn get(client: &Client, url: String, max: usize, seconds: u64) -> Result<Vec<u8>> {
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

// Recovery target for 2.5.0. Only these two already published, verified
// installers are accepted. No URLs, hashes or paths are supplied by the UI.
const PREVIOUS: &str = "2.4.1";
fn previous() -> Offer {
    #[cfg(windows)]
    let (size, hash) = (
        6877868,
        "03b4ce98955240b20ca2a23c2408c9aa60fc1cec5dd2ad9f9354241cc38706e1",
    );
    #[cfg(not(windows))]
    let (size, hash) = (
        3533,
        "e792fa331abe3be126eee855c932f3c20ec788d08453a8e9bcfd8b0729efa26e",
    );
    Offer {
        tag: "MessageSaver2.4.1V".into(),
        version: PREVIOUS.into(),
        size,
        hash: hash.into(),
    }
}
pub async fn rollback() -> Result<()> {
    ensure!(Prepared::installed(), "Run from the installation folder");
    println!("Reinstalling 2.4.1V with automatic installation turned off.");
    let client = Client::builder()
        .https_only(true)
        .user_agent(concat!("MessageSaver/", env!("CARGO_PKG_VERSION")))
        .build()?;
    prepare(&client, &previous()).await?.apply()?;
    crate::history::event("Manual rollback", PREVIOUS, "");
    println!("Reopen Message Saver to resume.");
    Ok(())
}
#[derive(Default, Clone, Serialize)]
struct ReleaseInfo {
    latest: String,
    notes: String,
    checked: i64,
    checking: bool,
    failed: bool,
    #[serde(skip)]
    requested: i64,
}

#[derive(Clone, Default, Serialize)]
pub struct Notice {
    version: String,
    state: &'static str,
}
#[derive(Default, Clone)]
pub struct Updates {
    automatic: bool,
    notice: Arc<Mutex<Notice>>,
    changed: Arc<Notify>,
    manual: Arc<Notify>,
    info: Arc<Mutex<ReleaseInfo>>,
}
impl Updates {
    pub fn new(automatic: bool) -> Self {
        Self {
            automatic,
            ..Default::default()
        }
    }
    pub fn info(&self) -> serde_json::Value {
        serde_json::json!({"automatic":self.automatic,"current":CURRENT,"previous":PREVIOUS,"installed":Prepared::installed(),"details":self.info.lock().unwrap().clone()})
    }
    pub fn check(&self) -> bool {
        let mut info = self.info.lock().unwrap();
        let now = crate::database::now();
        if !Prepared::installed() || info.checking || now - info.requested < 60 {
            return false;
        }
        info.requested = now;
        info.checking = true;
        self.manual.notify_one();
        true
    }
    fn record(&self, body: Option<&[u8]>) {
        let mut info = self.info.lock().unwrap();
        info.checked = crate::database::now();
        info.checking = false;
        info.failed = true;
        if let Some(release) = body.and_then(|b| serde_json::from_slice::<Release>(b).ok()) {
            if !release.draft && !release.prerelease {
                info.latest = release
                    .tag_name
                    .trim_start_matches("MessageSaver")
                    .to_owned();
                info.notes = release
                    .body
                    .unwrap_or_default()
                    .chars()
                    .take(24000)
                    .collect();
                if info.latest.trim_end_matches('V') == CURRENT
                    || format!("{}.0", info.latest.trim_end_matches('V')) == CURRENT
                {
                    crate::history::attach_notes(CURRENT, &info.notes);
                }
                info.failed = false;
            }
        }
    }
    pub fn notes(&self) -> String {
        self.info.lock().unwrap().notes.clone()
    }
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
        if action == "rollback"
            && version == PREVIOUS
            && Prepared::installed()
            && !matches!(n.state, "preparing" | "installing")
        {
            *n = Notice {
                version: PREVIOUS.into(),
                state: "preparing",
            };
            self.changed.notify_one();
            return true;
        }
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
        self.watch_with(
            access,
            CHECK_PERIOD,
            || async {
                let url = format!("https://api.github.com/repos/{REPO}/releases/latest");
                let body = get(&client, url, 2 * 1024 * 1024, 15).await.ok();
                self.record(body.as_deref());
                parse_release(&body?)
            },
            async |next| prepare(&client, next).await,
        )
        .await
    }

    async fn watch_with<F: std::future::Future<Output = Option<Offer>>>(
        &self,
        access: Access,
        period: Duration,
        mut poll: impl FnMut() -> F,
        stage: impl AsyncFn(&Offer) -> Result<Prepared>,
    ) -> Prepared {
        let mut timer = tokio::time::interval(period);
        timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        let mut offer: Option<Offer> = None;
        loop {
            tokio::select! {
                _=self.manual.notified()=>timer.reset_immediately(),
                _=timer.tick()=>{
                    let Some(next)=poll().await else {continue};
                    // A decision can arrive while GitHub is responding. Check and
                    // publish under one lock so an accepted update is never lost.
                    let mut status=self.notice.lock().unwrap();
                    if status.state=="preparing" || status.version==next.version {continue}
                    // Never expose an actionable prompt before automatic staging.
                    // A failed download stays available for manual retry, once per version.
                    let auto=self.automatic && !crate::history::blocked(&next.version);
                    crate::history::event("Update available",&next.version,&self.notes());
                    let state=if auto {"preparing"}else{"available"};
                    *status=Notice {version:next.version.clone(),state};
                    if auto {
                        self.changed.notify_one();
                    } else if access.mode.files() && !access.unlocked() {
                        println!("Message Saver {}V available. Unlock the terminal for update options.",next.version);
                    }
                    offer=Some(next);
                }
                _=self.changed.notified()=>{
                    if self.status().state!="preparing" {continue}
                    let recovery=previous();
                    let next=if self.status().version==PREVIOUS {&recovery} else {
                        let Some(next)=&offer else {continue};next
                    };
                    if access.mode.files() { println!("Preparing the verified update. Saving continues during download and setup."); }
                    match stage(next).await {
                        Ok(staged)=>{
                            self.set(&next.version,"installing");
                            return staged
                        }
                        Err(_)=>{
                            crate::history::event("Update failed", &next.version, &self.notes());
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
    pub fn phase(&self) -> &'static str {
        self.state
    }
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
        let mut polls = 0;
        let done = Notify::new();
        let watch = updates.watch_with(
            Access::new(crate::access::Mode::Website),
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
            async |_| panic!("manual mode must wait for approval"),
        );
        tokio::select! {
            _=watch => panic!("unexpected install"),
            _=tokio::time::sleep(Duration::from_secs(5)) => panic!("stopped polling"),
            _=done.notified()=>{},
        }
    }

    #[tokio::test]
    async fn automatic_update_skips_prompt_and_waits_after_failure() {
        let updates = Updates::new(true);
        let attempts = std::cell::Cell::new(0);
        let mut polls = 0;
        let done = Notify::new();
        let watch = updates.watch_with(
            Access::new(crate::access::Mode::Website),
            Duration::from_millis(10),
            || {
                polls += 1;
                if polls == 1 {
                    return std::future::ready(None);
                }
                if polls == 5 {
                    assert_eq!(updates.status().state, "failed");
                    assert_eq!(attempts.get(), 1);
                    assert!(updates.decide("20.10.0", "ignore"));
                    done.notify_one();
                }
                std::future::ready(parse_release(sample().to_string().as_bytes()))
            },
            async |offer| {
                assert_eq!(updates.status().state, "preparing");
                assert!(updates.status().offered().is_none());
                assert_eq!(offer.version, "20.10.0");
                attempts.set(attempts.get() + 1);
                anyhow::bail!("test download failed")
            },
        );
        tokio::select! {
            _=watch=>panic!("unexpected installation"),
            _=done.notified()=>{},
            _=tokio::time::sleep(Duration::from_secs(5))=>panic!("stopped polling"),
        }
    }

    #[test]
    fn release_details_and_recovery_target() {
        let u = Updates::default();
        let mut r = sample();
        r["body"] = json!("notes");
        u.record(Some(r.to_string().as_bytes()));
        assert_eq!(u.info()["details"]["notes"], "notes");
        u.record(None);
        assert_eq!(u.info()["details"]["failed"], true);
        assert!(!u.decide("1.0.0", "rollback"));
        assert!(verify(&previous(), b"wrong").is_err());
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
