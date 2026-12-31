// The browser exchanges its dashboard token for an in-memory session.
// Only a verified restart inherits the random seed. A cold launch or a
// changed DASHBOARD_TOKEN invalidates the previous browser credential.
use ring::{
    hmac,
    rand::{SecureRandom, SystemRandom},
};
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

pub struct Auth {
    dashboard: Zeroizing<String>,
    browser: Zeroizing<String>,
    tickets: Mutex<HashMap<String, Instant>>,
}
impl Auth {
    pub fn new(dashboard: String, seed: &[u8; 32]) -> Self {
        let key = hmac::Key::new(hmac::HMAC_SHA256, seed);
        let mac = hmac::sign(&key, dashboard.as_bytes());
        Self {
            dashboard: Zeroizing::new(dashboard),
            browser: Zeroizing::new(format!("session.{}", hex::encode(mac))),
            tickets: Default::default(),
        }
    }
    pub fn public_scope(&self) -> Self {
        // Bind this separate session to both the real token and the inherited
        // browser session. Only a verified update can continue on a fixed URL.
        let key = hmac::Key::new(hmac::HMAC_SHA256, self.dashboard.as_bytes());
        let mac = hmac::sign(&key, self.browser.as_bytes());
        let mut seed = Zeroizing::new([0; 32]);
        seed.copy_from_slice(mac.as_ref());
        Self::new(self.dashboard.to_string(), &seed)
    }
    pub fn is_browser(&self, value: &str) -> bool {
        bool::from(value.as_bytes().ct_eq(self.browser.as_bytes()))
    }
    pub fn browser(&self) -> &str {
        self.browser.as_str()
    }
    pub fn allows(&self, value: &str, stats: bool) -> bool {
        if value.is_empty() {
            return false;
        }
        if bool::from(
            value.as_bytes().ct_eq(self.dashboard.as_bytes())
                | value.as_bytes().ct_eq(self.browser.as_bytes()),
        ) {
            return true;
        }
        stats
            && value.starts_with("reload.")
            && self
                .tickets
                .lock()
                .unwrap()
                .remove(value)
                .is_some_and(|deadline| Instant::now() < deadline)
    }
    // Issued by the NEW process to an already authenticated tab. Only this
    // short-lived, single-use code may cross the document reload.
    pub fn ticket(&self) -> Option<String> {
        let mut tickets = self.tickets.lock().unwrap();
        let now = Instant::now();
        tickets.retain(|_, expires| *expires > now);
        if tickets.len() >= 128 {
            return None;
        }
        let ticket = format!("reload.{}", hex::encode(random()));
        tickets.insert(ticket.clone(), now + Duration::from_secs(45));
        Some(ticket)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn resume_is_confined_to_the_same_session_and_secret() {
        let seed = random();
        let first = Auth::new("secret".into(), &seed);
        let resumed = Auth::new("secret".into(), &seed);
        assert!(first.allows("secret", false));
        assert!(!first.allows("", true));
        assert_ne!(first.browser(), "secret");
        assert!(resumed.allows(first.browser(), true));
        assert!(resumed
            .public_scope()
            .allows(first.public_scope().browser(), true));
        assert!(!resumed.public_scope().allows(first.browser(), true));
        assert!(!Auth::new("changed".into(), &seed).allows(first.browser(), true));
        assert!(!Auth::new("secret".into(), &random()).allows(first.browser(), true));
        let code = resumed.ticket().unwrap();
        assert!(!first.allows(&code, true));
        assert!(!resumed.allows(&code, false));
        assert!(resumed.allows(&code, true));
        assert!(!resumed.allows(&code, true));
        let expired = resumed.ticket().unwrap();
        resumed
            .tickets
            .lock()
            .unwrap()
            .insert(expired.clone(), Instant::now());
        assert!(!resumed.allows(&expired, true));
    }
}
