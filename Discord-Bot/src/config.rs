use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::{collections::HashSet, env, fs};

#[derive(Debug, Clone, Deserialize, serde::Serialize, PartialEq, Eq, Hash)]
#[serde(deny_unknown_fields)]
pub struct Channel {
    pub guild: String,
    pub channel: String,
}

#[derive(Clone, PartialEq, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Profile {
    pub slot: usize,
    pub record: bool,
    pub save_dms: bool,
    pub retention_days: u32,
    #[serde(default)]
    pub channels: Vec<String>,
}
fn enabled() -> bool {
    true
}
fn hour() -> u64 {
    60
}
fn threshold() -> u64 {
    512
}

#[derive(Clone, Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    #[serde(default)]
    pub profiles: Vec<Profile>,
    #[serde(default = "hour")]
    pub terminal_lock_minutes: u64,
    #[serde(default = "threshold")]
    pub low_disk_mb: u64,
    #[serde(default)]
    pub archive_limit_mb: u64,
    pub desktop_notifications: Option<bool>,
    pub backups: Option<bool>,
    pub retention_days: u32,
    pub port: u16,
    #[serde(default, rename = "auto-update", deserialize_with = "parse_switch")]
    pub auto_update: bool,
    #[serde(
        default = "enabled",
        rename = "Enforce-Public-dashboard",
        deserialize_with = "parse_switch"
    )]
    pub public_dashboard: bool,
    #[serde(default)]
    pub archive_all_servers: bool,
    #[serde(default)]
    pub save_dms: bool,
    #[serde(default)]
    pub channels: Vec<Channel>,
}

fn parse_switch<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Setting {
        Flag(bool),
        Word(String),
    }
    match Setting::deserialize(d)? {
        Setting::Flag(value) => Ok(value),
        Setting::Word(word) if word.eq_ignore_ascii_case("on") => Ok(true),
        Setting::Word(word) if word.eq_ignore_ascii_case("off") => Ok(false),
        _ => Err(serde::de::Error::custom("Expected On or Off")),
    }
}

// TOML requires quotes around words. Accept the shorthand auto-update=On
// only for these two top-level keys, leaving comments and all other values intact.
pub fn normalized_toml(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut root = true;
    for line in text.split_inclusive('\n') {
        if line.trim_start().starts_with('[') {
            root = false;
        }
        if root {
            if let Some((key, rhs)) = line.split_once('=') {
                let word = rhs.split('#').next().unwrap_or_default().trim();
                if matches!(key.trim(), "auto-update" | "Enforce-Public-dashboard")
                    && (word.eq_ignore_ascii_case("on") || word.eq_ignore_ascii_case("off"))
                {
                    result.push_str(&line.replacen(word, &format!("\"{word}\""), 1));
                    continue;
                }
            }
        }
        result.push_str(line);
    }
    result
}

pub struct Secrets {
    pub tokens: Vec<String>,
    pub dashboard: String,
    pub terminal: String,
}

pub fn valid_id(s: &str) -> bool {
    s.parse::<u64>().is_ok_and(|v| v > 0 && v.to_string() == s)
}

pub fn load_env() -> Result<Vec<std::ffi::OsString>> {
    // A restart should reload file values while retaining shell overrides.
    let inherited: HashSet<_> = env::vars_os().map(|(k, _)| k).collect();
    // Missing .env is fine if variables are supplied by the shell.
    if std::path::Path::new(".env").try_exists()? {
        dotenvy::from_path(".env").context("Could not read .env")?;
    }
    Ok(env::vars_os()
        .map(|(k, _)| k)
        .filter(|k| !inherited.contains(k))
        .collect())
}

impl Config {
    pub fn parse(text: &str) -> Result<Self> {
        let cfg: Self = toml::from_str(&normalized_toml(text))?;
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn settings() -> Result<Self> {
        Self::parse(
            &fs::read_to_string("config.toml")
                .context("Copy config.example.toml to config.toml first")?,
        )
    }

    pub fn load() -> Result<(Self, Secrets)> {
        let cfg = Self::settings()?;
        let raw = env::var("DISCORD_BOT_TOKENS").context("Set DISCORD_BOT_TOKENS")?;
        let tokens: Vec<_> = raw
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect();
        if tokens.is_empty() || tokens.iter().collect::<HashSet<_>>().len() != tokens.len() {
            bail!("Supply one or more distinct official bot tokens");
        }
        let dashboard = env::var("DASHBOARD_TOKEN").unwrap_or_default();
        let terminal = env::var("TERMINAL_TOKEN").unwrap_or_default();
        Ok((
            cfg,
            Secrets {
                tokens,
                dashboard,
                terminal,
            },
        ))
    }

    pub fn validate(&self) -> Result<()> {
        if !(1..=30).contains(&self.retention_days) || self.port < 1024 {
            bail!("retention_days must be 1–30; port must be 1024–65535");
        }
        if self.archive_limit_mb > 1048576 {
            bail!("Archive limit must be 0–1048576 MiB")
        }
        if !(1..=60).contains(&self.terminal_lock_minutes)
            || !(1..=1048576).contains(&self.low_disk_mb)
        {
            bail!("Invalid lock interval or disk threshold")
        }
        let mut slots = HashSet::new();
        for p in &self.profiles {
            if p.slot == 0
                || p.slot > 3072
                || !slots.insert(p.slot)
                || !(1..=self.retention_days).contains(&p.retention_days)
                || p.channels.iter().any(|c| !valid_id(c))
            {
                bail!("Profile needs a unique slot, valid channel IDs and retention within the global limit")
            }
        }
        let mut seen = HashSet::new();
        for c in &self.channels {
            if !valid_id(&c.guild) || !valid_id(&c.channel) || !seen.insert(c.channel.clone()) {
                bail!("Channel IDs must be unique, canonical, nonzero Discord IDs");
            }
        }
        Ok(())
    }

    pub fn for_slot(&self, slot: usize) -> Self {
        let mut cfg = self.clone();
        cfg.profiles.retain(|p| p.slot == slot);
        if let Some(p) = cfg.profiles.first() {
            cfg.retention_days = p.retention_days;
            cfg.save_dms &= p.save_dms && p.record;
        }
        cfg
    }
    pub fn permits_recording(&self, channel: &str, direct: bool) -> bool {
        self.profiles.first().is_none_or(|p| {
            p.record
                && (if direct {
                    p.save_dms
                } else {
                    p.channels.is_empty() || p.channels.iter().any(|id| id == channel)
                })
        })
    }
    pub fn allowed(&self, guild: &str, channel: &str) -> bool {
        if guild == "DM" {
            return self.save_dms;
        }
        self.archive_all_servers
            || self
                .channels
                .iter()
                .any(|c| c.guild == guild && c.channel == channel)
    }
}

pub fn valid_secret(s: &str) -> bool {
    (32..=128).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
impl Secrets {
    pub fn check(&self, mode: crate::access::Mode) -> Result<()> {
        if mode.web() && (!valid_secret(&self.dashboard) || self.tokens.contains(&self.dashboard)) {
            bail!(
                "Set a separate DASHBOARD_TOKEN in .env with 32–128 letters, digits, '-' or '_'."
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_dashboard_switch() {
        let read = |s: &str| {
            Config::parse(&format!("port=8787\nretention_days=5\n{s}")).map(|c| c.public_dashboard)
        };
        assert!(read("").unwrap());
        for value in [
            "Enforce-Public-dashboard=On",
            "Enforce-Public-dashboard = 'On'",
            "Enforce-Public-dashboard=true",
        ] {
            assert!(read(value).unwrap());
        }
        for value in [
            "Enforce-Public-dashboard=Off # local",
            "Enforce-Public-dashboard = 'off'",
            "Enforce-Public-dashboard=false",
        ] {
            assert!(!read(value).unwrap());
        }
        assert!(read("Enforce-Public-dashboard=public").is_err());
        assert!(read("Enforce-Public-dashboard=Off\nEnforce-Public-dashboard=On").is_err());
        assert!(read("[[channels]]\nguild='1'\nchannel='2'\nEnforce-Public-dashboard=On").is_err());
        assert!(
            Config::parse(include_str!("../config.example.toml"))
                .unwrap()
                .public_dashboard
        );
    }
    #[test]
    fn auto_update_is_opt_in() {
        let base = "port=8787\nretention_days=7\n";
        let parse = |setting: &str| Config::parse(&format!("{base}{setting}"));
        assert!(
            !Config::parse(include_str!("../config.example.toml"))
                .unwrap()
                .auto_update
        );
        for off in [
            "",
            "# auto-update=On",
            "auto-update=Off",
            "auto-update = false",
            "auto-update='Off'",
        ] {
            assert!(!parse(off).unwrap().auto_update);
        }
        for on in [
            "auto-update=On",
            "  auto-update = On # enable\r\n",
            "auto-update = true",
            "auto-update = \"On\"",
        ] {
            assert!(parse(on).unwrap().auto_update);
        }
        for bad in [
            "auto-update=maybe",
            "auto-update='yes'",
            "auto-update=1",
            "auto-update=Off\nauto-update=On",
            "[[channels]]\nguild='1'\nchannel='2'\nauto-update=On",
        ] {
            assert!(parse(bad).is_err());
        }
    }

    #[test]
    fn existing_settings_and_all_servers() {
        let old = "port = 8787\nretention_days = 7\n[[channels]]\nguild = '1'\nchannel = '2'";
        let cfg: Config = toml::from_str(old).unwrap();
        assert!(!cfg.archive_all_servers);
        assert!(cfg.allowed("1", "2"));
        assert!(!cfg.allowed("9", "2"));
        let template: Config = toml::from_str(include_str!("../config.example.toml")).unwrap();
        assert!(!template.allowed("1", "2"));
        let all: Config =
            toml::from_str("archive_all_servers = true\nport = 8787\nretention_days = 7").unwrap();
        all.validate().unwrap();
        assert!(all.channels.is_empty());
        assert!(all.allowed("1", "2") && all.allowed("3", "4"));
        assert!(toml::from_str::<Config>(&format!("{old}\narchive_all_servers = true")).is_err());
    }
}
