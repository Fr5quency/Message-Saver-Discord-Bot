use anyhow::{bail, Context, Result};
use serde::Deserialize;
use std::{collections::HashSet, env, fs};

#[derive(Debug, Clone, Deserialize, PartialEq, Eq, Hash)]
#[serde(deny_unknown_fields)]
pub struct Channel {
    pub guild: String,
    pub channel: String,
}

#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Config {
    pub retention_days: u32,
    pub port: u16,
    #[serde(
        default,
        rename = "auto-update",
        deserialize_with = "parse_auto_update"
    )]
    pub auto_update: bool,
    #[serde(default)]
    pub archive_all_servers: bool,
    #[serde(default)]
    pub save_dms: bool,
    #[serde(default)]
    pub channels: Vec<Channel>,
}

fn parse_auto_update<'de, D: serde::Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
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
        _ => Err(serde::de::Error::custom("auto-update must be On or Off")),
    }
}

// TOML requires quotes around words. Accept the shorthand auto-update=On
// only for this top-level key, leaving comments and all other values intact.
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
                if key.trim() == "auto-update"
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
        let mut seen = HashSet::new();
        for c in &self.channels {
            if !valid_id(&c.guild) || !valid_id(&c.channel) || !seen.insert(c.channel.clone()) {
                bail!("Channel IDs must be unique, canonical, nonzero Discord IDs");
            }
        }
        Ok(())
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
