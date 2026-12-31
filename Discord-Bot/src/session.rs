// Device credentials are random. Only keyed fingerprints, never bearer tokens,
// reach disk. The key follows the authenticated supervisor handoff across updates.
use crate::database::now;
use axum::http::HeaderMap;
use ring::{
    hmac,
    rand::{SecureRandom, SystemRandom},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;

pub fn random() -> [u8; 32] {
    let mut bytes = [0; 32];
    SystemRandom::new()
        .fill(&mut bytes)
        .expect("System randomness unavailable");
    bytes
}
pub fn generate() {
    println!("Enter this private setup key in a TOTP authenticator (SHA1, 6 digits, 30 seconds). Save it in .env and restart. Never share it.\nDASHBOARD_TOTP_SECRET={}",data_encoding::BASE32_NOPAD.encode(&random()[..20]));
}
fn otp(key: &[u8], counter: u64) -> String {
    let mac = hmac::sign(
        &hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, key),
        &counter.to_be_bytes(),
    );
    let offset = (mac.as_ref()[19] & 15) as usize;
    let word =
        u32::from_be_bytes(mac.as_ref()[offset..offset + 4].try_into().unwrap()) & 0x7fffffff;
    format!("{:06}", word % 1_000_000)
}
fn second_factor(raw: &str) -> Option<Zeroizing<Vec<u8>>> {
    if raw.is_empty() {
        return None;
    }
    // An invalid secret deliberately prevents every public login.
    Some(Zeroizing::new(
        data_encoding::BASE32_NOPAD
            .decode(raw.to_ascii_uppercase().as_bytes())
            .unwrap_or_default(),
    ))
}
#[derive(Clone, Serialize, Deserialize)]
struct Device {
    id: String,
    label: String,
    ip: String,
    started: i64,
    last: i64,
}
#[derive(Serialize, Deserialize, Default)]
struct Registry {
    epoch: String,
    devices: HashMap<String, Device>,
    last_code: u64,
    #[serde(skip)]
    tickets: HashMap<String, (String, Instant)>,
    #[serde(skip)]
    flushed: i64,
}
impl Registry {
    fn trim(&mut self, t: i64) {
        self.devices
            .retain(|_, d| t - d.last < 86400 && t - d.started < 604800);
        self.tickets.retain(|_, (_, until)| *until > Instant::now());
    }
}
#[derive(Clone)]
pub struct Grant {
    pub id: String,
    pub public: bool,
    pub bearer: String,
}
pub struct Auth {
    dashboard: Zeroizing<String>,
    browser: Zeroizing<String>,
    factor: std::sync::OnceLock<Zeroizing<Vec<u8>>>,
    pairing: Mutex<Option<Pairing>>,
    public: bool,
    registry: Mutex<Registry>,
    path: Option<std::path::PathBuf>,
}
struct Pairing {
    owner: String,
    secret: Zeroizing<Vec<u8>>,
    expires: Instant,
}
pub fn address(h: &HeaderMap, public: bool) -> Option<std::net::IpAddr> {
    if !public {
        return Some(std::net::Ipv4Addr::LOCALHOST.into());
    }
    let custom = std::env::var("PUBLIC_DASHBOARD_URL").is_ok_and(|s| !s.trim().is_empty());
    let named = std::env::var("CLOUDFLARE_TUNNEL_TOKEN_FILE").is_ok_and(|s| !s.trim().is_empty());
    let header = if !custom || named {
        "cf-connecting-ip"
    } else if std::env::var("TRUST_PROXY_IP").as_deref() == Ok("1") {
        "x-real-ip"
    } else {
        return None;
    };
    if h.get_all(header).iter().count() != 1 {
        return None;
    }
    h.get(header)?.to_str().ok()?.parse().ok()
}
fn ip(h: &HeaderMap, public: bool) -> String {
    address(h, public).map_or_else(|| "IP unavailable".into(), |v| v.to_string())
}
pub fn source(h: &HeaderMap, public: bool) -> String {
    format!(
        "{} · {} · {}",
        if public { "Remote" } else { "Local" },
        ip(h, public),
        describe(h)
    )
}
fn describe(h: &HeaderMap) -> String {
    let ua = h
        .get("user-agent")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let pick = |choices: &[(&str, &'static str)]| {
        choices
            .iter()
            .find_map(|(id, name)| ua.contains(id).then_some(*name))
            .unwrap_or("Other")
    };
    let model = h
        .get("sec-ch-ua-model")
        .and_then(|v| v.to_str().ok())
        .map(|v| v.trim_matches('"'))
        .filter(|s| !s.is_empty())
        .or_else(|| {
            let android = ua.split_once("Android")?.1.split_once(')')?.0;
            android
                .split(';')
                .next_back()?
                .split(" Build/")
                .next()
                .map(str::trim)
        })
        .filter(|s| {
            s.len() >= 2
                && s.len() <= 60
                && s.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b" -_.+".contains(&b))
        });
    format!(
        "{} · {}{}",
        pick(&[
            ("Edg/", "Edge"),
            ("Firefox", "Firefox"),
            ("CriOS", "Chrome"),
            ("FxiOS", "Firefox"),
            ("Chrome", "Chrome"),
            ("Safari", "Safari")
        ]),
        pick(&[
            ("Android", "Android"),
            ("iPhone", "iPhone"),
            ("iPad", "iPad"),
            ("Windows", "Windows"),
            ("Mac OS", "Mac"),
            ("Linux", "Linux")
        ]),
        model.map_or(String::new(), |v| format!(" · {v}"))
    )
}
fn fingerprint(key: &str, bytes: &[u8]) -> String {
    hex::encode(hmac::sign(
        &hmac::Key::new(hmac::HMAC_SHA256, key.as_bytes()),
        bytes,
    ))
}
impl Auth {
    pub fn new(dashboard: String, seed: &[u8; 32]) -> Self {
        let mac = hmac::sign(
            &hmac::Key::new(hmac::HMAC_SHA256, seed),
            dashboard.as_bytes(),
        );
        Self {
            dashboard: Zeroizing::new(dashboard),
            browser: Zeroizing::new(format!("session.{}", hex::encode(mac))),
            factor: Default::default(),
            pairing: Default::default(),
            public: false,
            registry: Default::default(),
            path: None,
        }
    }
    pub fn persistent(mut self, dir: &std::path::Path) -> Self {
        let path = dir.join(if self.public {
            "remote-sessions.json"
        } else {
            "local-sessions.json"
        });
        let epoch = fingerprint(
            &self.browser,
            self.factor.get().map_or(&[][..], |k| k.as_slice()),
        );
        let mut reg: Registry = std::fs::read(&path)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        if reg.epoch != epoch {
            reg = Registry {
                epoch,
                last_code: reg.last_code,
                ..Default::default()
            };
        }
        reg.trim(now());
        self.registry = Mutex::new(reg);
        self.path = Some(path);
        self
    }
    pub fn public_scope(&self) -> Self {
        let key = hmac::Key::new(hmac::HMAC_SHA256, self.dashboard.as_bytes());
        let mut seed = Zeroizing::new([0; 32]);
        seed.copy_from_slice(hmac::sign(&key, self.browser.as_bytes()).as_ref());
        let mut result = Self::new(self.dashboard.to_string(), &seed);
        result.public = true;
        if !cfg!(test) {
            let env = std::env::var("DASHBOARD_TOTP_SECRET").unwrap_or_default();
            let setup = match std::fs::read_to_string("data/remote-totp") {
                Ok(v) if !v.is_empty() => v,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => env,
                _ => "invalid".into(),
            };
            if let Some(key) = second_factor(&setup) {
                let _ = result.factor.set(key);
            }
        }
        if let Some(dir) = self.path.as_ref().and_then(|p| p.parent()) {
            result = result.persistent(dir);
        }
        result
    }
    pub fn start_pairing(&self, owner: &str) -> Option<String> {
        if !self.public || owner.is_empty() || self.factor.get().is_some() {
            return None;
        }
        let secret = Zeroizing::new(random()[..20].to_vec());
        let key = data_encoding::BASE32_NOPAD.encode(&secret);
        *self.pairing.lock().unwrap() = Some(Pairing {
            owner: owner.into(),
            secret,
            expires: Instant::now() + Duration::from_secs(300),
        });
        Some(key)
    }
    pub fn finish_pairing(&self, owner: &str, code: &str) -> anyhow::Result<()> {
        use std::io::Write;
        let mut slot = self.pairing.lock().unwrap();
        let Some(p) = slot.as_ref() else {
            anyhow::bail!("Missing setup")
        };
        let step = now() as u64 / 30;
        anyhow::ensure!(
            p.owner == owner
                && p.expires > Instant::now()
                && self.factor.get().is_none()
                && bool::from(otp(&p.secret, step).as_bytes().ct_eq(code.as_bytes())),
            "Check the code and clock"
        );
        let dir = self
            .path
            .as_ref()
            .and_then(|p| p.parent())
            .ok_or_else(|| anyhow::anyhow!("Missing private folder"))?;
        let mut r = self.registry.lock().unwrap();
        let mut f = tempfile::NamedTempFile::new_in(dir)?;
        f.write_all(data_encoding::BASE32_NOPAD.encode(&p.secret).as_bytes())?;
        f.as_file().sync_all()?;
        f.persist_noclobber(dir.join("remote-totp"))?;
        r.devices.clear();
        r.tickets.clear();
        r.last_code = step;
        r.epoch = fingerprint(&self.browser, &p.secret);
        let _ = self.factor.set(slot.take().unwrap().secret);
        self.save(&mut r);
        Ok(())
    }
    pub fn factor(&self) -> &'static str {
        match self.factor.get() {
            None => "Off",
            Some(k) if k.len() >= 20 => "On",
            _ => "Invalid",
        }
    }
    fn save(&self, r: &mut Registry) -> bool {
        let Some(path) = &self.path else { return true };
        let write = || -> anyhow::Result<()> {
            let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
            serde_json::to_writer(&mut file, r)?;
            file.as_file().sync_all()?;
            file.persist(path)?;
            Ok(())
        };
        if write().is_err() {
            let _ = std::fs::remove_file(path);
            return false;
        }
        r.flushed = now();
        true
    }
    fn key(&self, v: &str) -> String {
        fingerprint(&self.browser, v.as_bytes())
    }
    pub fn resume(&self, v: &str) -> Option<Grant> {
        if !v.starts_with("device.") {
            return None;
        }
        let mut r = self.registry.lock().unwrap();
        let t = now();
        r.trim(t);
        let d = r.devices.get_mut(&self.key(v))?;
        d.last = t;
        let result = Grant {
            public: self.public,
            id: d.id.clone(),
            bearer: v.into(),
        };
        if t - r.flushed >= 60 {
            self.save(&mut r);
        }
        Some(result)
    }
    // Terminal recovery, browser recovery and ordinary logins must consume
    // the same counter under one lock. Invalid enrollment never falls back.
    fn accept_code(&self, r: &mut Registry, answer: &[u8]) -> bool {
        let Some(secret) = self.factor.get() else {
            return false;
        };
        if secret.len() < 20 || answer.len() != 6 {
            return false;
        }
        let counter = now() as u64 / 30;
        let Some(step) = (counter - 1..=counter + 1)
            .find(|&n| n > r.last_code && bool::from(otp(secret, n).as_bytes().ct_eq(answer)))
        else {
            return false;
        };
        r.last_code = step;
        true
    }
    pub fn consume_code(&self, value: &str) -> bool {
        let mut r = self.registry.lock().unwrap();
        self.accept_code(&mut r, value.as_bytes()) && self.save(&mut r)
    }
    pub fn matches_dashboard(&self, attempt: &str) -> bool {
        crate::config::valid_secret(&self.dashboard)
            && bool::from(self.dashboard.as_bytes().ct_eq(attempt.as_bytes()))
    }
    pub fn local_reminder(&self) -> Option<&str> {
        (!self.public && crate::config::valid_secret(&self.dashboard))
            .then_some(self.dashboard.as_str())
    }
    pub fn login(&self, v: &str, h: &HeaderMap, stats: bool) -> Option<Grant> {
        if v.is_empty() {
            return None;
        }
        if stats && v.starts_with("reload.") {
            let (bearer, until) = self.registry.lock().unwrap().tickets.remove(v)?;
            return if until > Instant::now() {
                self.resume(&bearer)
            } else {
                None
            };
        }
        let master = bool::from(v.as_bytes().ct_eq(self.dashboard.as_bytes()));
        // A 2.4.1 tab can exchange its old credential only during migration.
        let legacy = stats
            && self.factor.get().is_none()
            && self.path.as_ref().is_some_and(|p| !p.exists())
            && bool::from(v.as_bytes().ct_eq(self.browser.as_bytes()));
        if !(master || legacy) {
            return None;
        }
        if !stats {
            return (!self.public).then(|| Grant {
                public: false,
                id: String::new(),
                bearer: String::new(),
            });
        }
        let mut r = self.registry.lock().unwrap();
        let t = now();
        r.trim(t);
        if self.factor.get().is_some() && !self.accept_code(&mut r, h.get("x-ms-code")?.as_bytes())
        {
            return None;
        }
        if r.devices.len() >= 64 {
            let oldest = r
                .devices
                .iter()
                .min_by_key(|(_, d)| d.last)
                .unwrap()
                .0
                .clone();
            r.devices.remove(&oldest);
        }
        let bearer = format!("device.{}", hex::encode(random()));
        let id = hex::encode(&random()[..16]);
        let label = describe(h);
        let k = self.key(&bearer);
        r.devices.insert(
            k.clone(),
            Device {
                id: id.clone(),
                label,
                ip: ip(h, self.public),
                started: t,
                last: t,
            },
        );
        if !self.save(&mut r) {
            r.devices.remove(&k);
            return None;
        }
        drop(r);
        crate::history::event("Sign-in", "", &source(h, self.public));
        Some(Grant {
            bearer,
            id,
            public: self.public,
        })
    }
    pub fn list(&self) -> serde_json::Value {
        let mut r = self.registry.lock().unwrap();
        r.trim(now());
        serde_json::json!(r.devices.values().collect::<Vec<_>>())
    }
    pub fn revoke(&self, id: Option<&str>) -> bool {
        let mut r = self.registry.lock().unwrap();
        let count = r.devices.len();
        r.devices.retain(|_, d| id.is_some_and(|v| d.id != v));
        if id.is_none() {
            r.tickets.clear();
        }
        let found = count != r.devices.len();
        if found || id.is_none() {
            self.save(&mut r);
        }
        found
    }
    pub fn ticket(&self, bearer: &str) -> Option<String> {
        let mut r = self.registry.lock().unwrap();
        r.trim(now());
        if !r.devices.contains_key(&self.key(bearer)) || r.tickets.len() >= 128 {
            return None;
        }
        let code = format!("reload.{}", hex::encode(random()));
        r.tickets.insert(
            code.clone(),
            (bearer.into(), Instant::now() + Duration::from_secs(45)),
        );
        Some(code)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_devices_and_handoff() {
        let tmp = tempfile::tempdir().unwrap();
        let auth = |n| Auth::new("private".into(), &[n; 32]).persistent(tmp.path());
        let local = auth(1);
        let h = HeaderMap::new();
        let a = local.login("private", &h, true).unwrap();
        let b = local.login("private", &h, true).unwrap();
        assert_ne!(a.id, b.id);
        assert!(local.public_scope().resume(&a.bearer).is_none());
        let ticket = local.ticket(&a.bearer).unwrap();
        assert!(local.login(&ticket, &h, true).is_some());
        assert!(local.login(&ticket, &h, true).is_none());
        let ticket = local.ticket(&a.bearer).unwrap();
        local.revoke(Some(&a.id));
        assert!(local.login(&ticket, &h, true).is_none());
        let resumed = auth(1);
        assert!(resumed.resume(&a.bearer).is_none());
        assert!(resumed.resume(&b.bearer).is_some());
        assert!(auth(2).resume(&b.bearer).is_none());
        assert!(
            !std::fs::read_to_string(tmp.path().join("local-sessions.json"))
                .unwrap()
                .contains(&b.bearer)
        );
    }
    #[test]
    fn remote_factor_cannot_be_bypassed_or_replayed() {
        let secret = b"12345678901234567890";
        assert_eq!(otp(secret, 1), "287082");
        let mut a = Auth::new("secret".into(), &random()).public_scope();
        a.factor
            .set(second_factor("GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ").unwrap())
            .unwrap();
        let mut h = HeaderMap::new();
        assert!(a.login("secret", &h, true).is_none());
        h.insert("x-ms-code", otp(secret, now() as u64 / 30).parse().unwrap());
        assert!(a.login("secret", &h, false).is_none());
        assert!(a.login("wrong", &h, true).is_none());
        assert!(a.login("secret", &h, true).is_some());
        assert!(a.login("secret", &h, true).is_none());
        a.factor.take();
        a.factor.set(second_factor("invalid").unwrap()).unwrap();
        assert_eq!(a.factor(), "Invalid");
        assert!(a.login("secret", &h, true).is_none());
    }

    #[test]
    fn enrollment_and_device_hints() {
        let dir = tempfile::tempdir().unwrap();
        let a = Auth::new("credential".into(), &random())
            .public_scope()
            .persistent(dir.path());
        let mut h = HeaderMap::new();
        h.insert("user-agent", "Chrome Android 10; K)".parse().unwrap());
        h.insert("sec-ch-ua-model", "\"Pixel 9\"".parse().unwrap());
        assert!(source(&h, false).contains("127.0.0.1 · Chrome · Android · Pixel 9"));
        let key = a.start_pairing("first").unwrap();
        let code = otp(
            &data_encoding::BASE32_NOPAD.decode(key.as_bytes()).unwrap(),
            now() as u64 / 30,
        );
        assert!(a.finish_pairing("wrong", &code).is_err());
        assert!(a.finish_pairing("first", &code).is_ok());
        assert_eq!(a.factor(), "On");
        assert!(a.start_pairing("first").is_none());
        assert!(a.login("credential", &h, true).is_none());
    }

    #[test]
    fn recovery_shares_login_replay_protection() {
        let a = Auth::new("local".into(), &random()).public_scope();
        let key = b"12345678901234567890";
        a.factor.set(Zeroizing::new(key.to_vec())).unwrap();
        let code = otp(key, now() as u64 / 30);
        assert!(!a.consume_code("wrong"));
        assert!(a.consume_code(&code));
        assert!(!a.consume_code(&code));
        let mut h = HeaderMap::new();
        h.insert("x-ms-code", code.parse().unwrap());
        assert!(a.login("local", &h, true).is_none());
        assert!(a.local_reminder().is_none());
    }
}
