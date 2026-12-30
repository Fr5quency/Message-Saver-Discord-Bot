use crate::{bot::BotStatus, config::Config, database::now};
use serde::Serialize;
use serenity::all::{Cache, ChannelId, GuildId, Permissions};
use tokio::sync::watch;

#[derive(Clone, Serialize)]
pub struct Health {
    pub since: Option<i64>,
    pub reconnects: u64,
    pub latency_ms: Option<u64>,
    pub last_error: String,
    pub diagnostics: Vec<String>,
    #[serde(skip)]
    pub control: watch::Sender<bool>,
    #[serde(skip)]
    pub connected_once: bool,
}

impl Default for Health {
    fn default() -> Self {
        Self {
            since: None,
            reconnects: 0,
            latency_ms: None,
            last_error: String::new(),
            diagnostics: vec![],
            control: watch::channel(true).0,
            connected_once: false,
        }
    }
}

impl BotStatus {
    pub fn transition(&mut self, value: &str) {
        if value == "Connected" {
            if self.health.since.is_none() {
                if self.health.connected_once {
                    self.health.reconnects += 1;
                }
                self.health.connected_once = true;
                self.health.since = Some(now());
            }
        } else {
            self.health.since = None;
            self.health.latency_ms = None;
        }
        self.state = value.into();
    }
    pub fn command(&mut self, action: &str) -> bool {
        let running = *self.health.control.borrow();
        let enable = match action {
            "start" if !running => true,
            "restart" if running => true,
            "stop" if running => false,
            _ => return false,
        };
        self.health.control.send_replace(enable);
        self.transition(if enable { "Starting" } else { "Stopping" });
        true
    }
}

// Inspect only cached guilds and channels. A missing cache entry isn't proof of a permission denial.
pub fn diagnose(cache: &Cache, cfg: &Config) -> Vec<String> {
    let mut notes = Vec::new();
    if !cfg.archive_all_servers && cfg.channels.is_empty() {
        notes.push("No server channels selected in config.toml.".into());
    }
    let me = cache.current_user().id;
    let mut missing_view = 0;
    let mut missing_send = 0;
    let mut unknown = 0;
    let mut check = |guild: GuildId, id: ChannelId| {
        let Some(g) = cache.guild(guild) else {
            unknown += 1;
            return;
        };
        let (Some(channel), Some(member)) = (g.channels.get(&id), g.members.get(&me)) else {
            unknown += 1;
            return;
        };
        let permissions = g.user_permissions_in(channel, member);
        let warning = if !permissions.contains(Permissions::VIEW_CHANNEL) {
            missing_view += 1;
            "View Channel"
        } else if !permissions.contains(Permissions::SEND_MESSAGES) {
            missing_send += 1;
            "Send Messages (notices)"
        } else {
            return;
        };
        if notes.len() < 4 {
            notes.push(format!("#{0} ({id}) needs {warning}", channel.name));
        }
    };
    if cfg.archive_all_servers {
        for gid in cache.guilds() {
            let ids = cache
                .guild(gid)
                .map(|g| {
                    g.channels
                        .values()
                        .filter(|c| {
                            matches!(
                                c.kind,
                                serenity::all::ChannelType::Text | serenity::all::ChannelType::News
                            )
                        })
                        .map(|c| c.id)
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            for id in ids {
                check(gid, id);
            }
        }
    } else {
        for c in &cfg.channels {
            if let (Ok(g), Ok(id)) = (c.guild.parse::<u64>(), c.channel.parse::<u64>()) {
                check(GuildId::new(g), ChannelId::new(id));
            }
        }
    }
    if missing_view + missing_send > 4 {
        notes.push(format!(
            "{missing_view} missing View Channel · {missing_send} missing Send Messages"
        ));
    }
    if unknown > 0 {
        notes.push(format!(
            "{unknown} channel(s) unverified. Check server membership, IDs and visibility."
        ));
    }
    if cache.guild_count() == 0 {
        notes.push("No servers in cache. Check the bot invitation.".into());
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_control_and_reconnects() {
        let mut a = BotStatus::new(1);
        let b = BotStatus::new(2);
        let mut rx = a.health.control.subscribe();
        a.transition("Connected");
        a.transition("Connected");
        assert_eq!(a.health.reconnects, 0);
        assert!(a.command("stop"));
        assert!(!a.command("stop"));
        assert!(!*rx.borrow_and_update());
        assert!(*b.health.control.borrow());
        assert!(a.command("start"));
        a.transition("Connected");
        assert_eq!(a.health.reconnects, 1);
        rx.borrow_and_update();
        assert!(a.command("restart"));
        assert!(rx.has_changed().unwrap());
        assert!(serde_json::to_value(a).unwrap().get("control").is_none());
    }
}
