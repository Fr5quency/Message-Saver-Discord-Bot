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
    #[serde(default)]
    pub archive_all_servers: bool,
    #[serde(default)]
    pub channels: Vec<Channel>,
}

pub struct Secrets {
    pub tokens: Vec<String>,
    pub dashboard: String,
}

pub fn valid_id(s: &str) -> bool {
    s.parse::<u64>().is_ok_and(|v| v > 0 && v.to_string() == s)
}

impl Config {
    pub fn load() -> Result<(Self, Secrets)> {
        // Missing .env is fine if variables are supplied by the shell.
        if std::path::Path::new(".env").exists() {
            dotenvy::from_path(".env").context("Could not read .env")?;
        }
        let cfg: Self = toml::from_str(&fs::read_to_string("config.toml")
            .context("Copy config.example.toml to config.toml first")?)?;
        cfg.validate()?;
        let raw = env::var("DISCORD_BOT_TOKENS").context("Set DISCORD_BOT_TOKENS")?;
        let tokens: Vec<_> = raw.split(',').map(str::trim).filter(|s| !s.is_empty())
            .map(str::to_owned).collect();
        if tokens.is_empty() || tokens.len() > 16 || tokens.iter().collect::<HashSet<_>>().len() != tokens.len() {
            bail!("Supply 1–16 distinct official bot tokens");
        }
        let dashboard = env::var("DASHBOARD_TOKEN").context("Set DASHBOARD_TOKEN")?;
        if dashboard.len() < 32 || dashboard.len() > 128 || !dashboard.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') {
            bail!("Dashboard token must be 32–128 ASCII letters/digits, '-' or '_'");
        }
        Ok((cfg, Secrets { tokens, dashboard }))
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
        self.archive_all_servers || self.channels.iter().any(|c| c.guild == guild && c.channel == channel)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn existing_settings_and_all_servers() {
        let old = "port = 8787\nretention_days = 7\n[[channels]]\nguild = '1'\nchannel = '2'";
        let cfg: Config = toml::from_str(old).unwrap();
        assert!(!cfg.archive_all_servers);
        assert!(cfg.allowed("1","2"));
        assert!(!cfg.allowed("9","2"));
        let template: Config = toml::from_str(include_str!("../config.example.toml")).unwrap();
        assert!(!template.allowed("1","2"));
        let all: Config = toml::from_str("archive_all_servers = true\nport = 8787\nretention_days = 7").unwrap();
        all.validate().unwrap();
        assert!(all.channels.is_empty());
        assert!(all.allowed("1","2") && all.allowed("3","4"));
        assert!(toml::from_str::<Config>(&format!("{old}\narchive_all_servers = true")).is_err());
    }
}
