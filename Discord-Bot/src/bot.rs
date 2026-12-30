use crate::{
    config::Config,
    database::{now, Db, MessageRow},
};
use serde::Serialize;
use serenity::{
    all::{
        ActivityData, ChannelId, GuildId, MessageId, MessageUpdateEvent, Ready,
        ShardStageUpdateEvent,
    },
    async_trait,
    model::channel::Message,
    prelude::*,
};
use std::{collections::HashSet, sync::Arc, time::Duration};
use tokio::sync::RwLock;

#[derive(Clone, Serialize)]
pub struct BotStatus {
    #[serde(flatten)]
    pub health: crate::fleet::Health,
    pub slot: usize,
    pub id: String,
    pub name: String,
    pub state: String,
    pub saved_this_run: u64,
    pub errors: u64,
    #[serde(skip)]
    pub client: Option<(Arc<serenity::cache::Cache>, Arc<serenity::http::Http>)>,
}
impl BotStatus {
    pub fn new(slot: usize) -> Self {
        Self {
            slot,
            health: Default::default(),
            id: String::new(),
            name: format!("Bot {slot}"),
            state: "Starting".into(),
            saved_this_run: 0,
            errors: 0,
            client: None,
        }
    }
}
pub type Statuses = Arc<RwLock<Vec<BotStatus>>>;

#[derive(Debug, PartialEq)]
enum Source {
    Member,
    Automated,
}

fn source(
    cfg: &Config,
    guild: Option<GuildId>,
    channel: ChannelId,
    automated: bool,
) -> Option<(GuildId, Source)> {
    let guild = guild?;
    if !cfg.allowed(&guild.to_string(), &channel.to_string()) {
        return None;
    }
    if automated {
        return cfg
            .archive_all_servers
            .then_some((guild, Source::Automated));
    }
    Some((guild, Source::Member))
}

struct Handler {
    control: tokio::sync::watch::Receiver<bool>,
    db: Db,
    cfg: Arc<Config>,
    statuses: Statuses,
    slot: usize,
    notices: tokio::sync::Mutex<HashSet<ChannelId>>,
}
impl Handler {
    async fn state(&self, value: String) {
        let mut all = self.statuses.write().await;
        if !self.control.has_changed().unwrap_or(true) {
            all[self.slot].transition(&value);
        }
    }
    async fn failed(&self) {
        let mut list = self.statuses.write().await;
        list[self.slot].errors += 1;
        list[self.slot].health.last_error =
            "Archive write or Discord notice failed. Check storage and permissions.".into();
        eprintln!(
            "Bot #{}: archive operation failed; check local database availability",
            self.slot + 1
        );
    }
    async fn remove(&self, guild: Option<GuildId>, channel: ChannelId, ids: Vec<MessageId>) {
        let (g, c) = (
            guild.map(|g| g.to_string()).unwrap_or_else(|| "DM".into()),
            channel.to_string(),
        );
        if self.cfg.allowed(&g, &c)
            && self
                .db
                .remove(g, c, ids.into_iter().map(|id| id.to_string()).collect())
                .await
                .is_err()
        {
            self.failed().await;
        }
    }
}

#[async_trait]
impl EventHandler for Handler {
    async fn ready(&self, ctx: Context, ready: Ready) {
        if self.cfg.archive_all_servers {
            ctx.set_activity(Some(ActivityData::watching(
                "Archiving server text | !archive-info",
            )));
        }
        let mut s = self.statuses.write().await;
        let s = &mut s[self.slot];
        if self.control.has_changed().unwrap_or(true) {
            return;
        }
        s.client = Some((ctx.cache.clone(), ctx.http.clone()));
        s.name = ready.user.name.clone();
        s.id = ready.user.id.to_string();
        s.transition("Connected");
        self.db.access.connected();
        if self.db.access.unlocked() {
            let _ = std::io::Write::write_fmt(
                &mut std::io::stdout(),
                format_args!("Bot #{} Connected: {:?}\n", self.slot + 1, s.name),
            );
        }
    }
    async fn shard_stage_update(&self, _: Context, event: ShardStageUpdateEvent) {
        self.state(format!("{:?}", event.new)).await;
    }
    async fn message(&self, ctx: Context, msg: Message) {
        let _active = self.db.activity.read().await;
        if self.control.has_changed().unwrap_or(true) {
            return;
        }
        let automated = msg.author.bot || msg.webhook_id.is_some();
        let content = msg.content.trim();
        let author = msg.author.id.to_string();
        let id = msg.id.to_string();
        let created = msg.timestamp.unix_timestamp();
        let c = msg.channel_id.to_string();
        let direct = msg.guild_id.is_none();
        if !self.cfg.permits_recording(&c, direct) && content != "!archive-optout" {
            return;
        }
        let (g, sender, guild_name, channel_name) = if direct {
            if !self.cfg.save_dms || automated {
                return;
            }
            let pref = match self.db.dm_preference(c.clone(), author.clone()).await {
                Ok(p) => p,
                Err(_) => {
                    self.failed().await;
                    return;
                }
            };
            if pref.is_none() && content != "!archive-optout" {
                let first = self.notices.lock().await.insert(msg.channel_id);
                if first {
                    let notice=format!("This bot can save future DM text, attachment counts and your ID for {} days. The operator may view, save and export it. Nothing has been saved yet. Send !archive-optin to agree or !archive-optout to decline and remove stored messages.",self.cfg.retention_days);
                    if msg.channel_id.say(&ctx.http, notice).await.is_err() {
                        self.notices.lock().await.remove(&msg.channel_id);
                        self.failed().await;
                    }
                    return;
                }
            }
            if pref != Some(true)
                && !matches!(
                    content,
                    "!archive-info" | "!archive-optout" | "!archive-optin"
                )
            {
                return;
            }
            (
                "DM".to_owned(),
                Source::Member,
                "Direct Messages".to_owned(),
                msg.author.name.clone(),
            )
        } else {
            let Some((guild, sender)) = source(&self.cfg, msg.guild_id, msg.channel_id, automated)
            else {
                return;
            };
            let (mut gn, mut cn) = ctx
                .cache
                .guild(guild)
                .map(|server| {
                    let ch = server
                        .channels
                        .get(&msg.channel_id)
                        .or_else(|| server.threads.iter().find(|ch| ch.id == msg.channel_id));
                    (
                        server.name.clone(),
                        ch.map(|v| v.name.clone()).unwrap_or_default(),
                    )
                })
                .unwrap_or_default();
            if gn.is_empty() {
                if let Ok(server) = guild.to_partial_guild(&ctx.http).await {
                    gn = server.name;
                }
            }
            if cn.is_empty() {
                if let Ok(serenity::all::Channel::Guild(channel)) =
                    msg.channel_id.to_channel(&ctx.http).await
                {
                    cn = channel.name;
                }
            }
            (guild.to_string(), sender, gn, cn)
        };
        let automatic = self.cfg.archive_all_servers && !direct;
        let command = if sender == Source::Member {
            content
        } else {
            ""
        };
        match command {
            "!archive-info" => {
                let scope = if direct {
                    "DM archiving requires your !archive-optin."
                } else if automatic {
                    "Automatic text archive is ON in all server channels visible to this bot, including bot posts."
                } else {
                    "This channel archives text only after you use !archive-optin."
                };
                let notice = format!("{scope} The operator can search and export text and user IDs. Local retention is {} days. Only attachment counts are saved, never files or links. !archive-optout clears your saved messages here and stops saving new ones in this channel. !archive-optin resumes. Ask the operator about exports.", self.cfg.retention_days);
                if msg.channel_id.say(&ctx.http, notice).await.is_err() {
                    self.failed().await;
                }
                return;
            }
            "!archive-optin" | "!archive-optout" => {
                let active = content == "!archive-optin";
                match self.db.consent(g, c, author, id, created, active).await {
                    Ok(true) => {
                        let reply = if active {
                            "Opt-in saved. Only future text messages in this channel are eligible. Use !archive-optout to stop and remove your archive."
                        } else {
                            "Opt-out saved. Your archived messages in this channel have been removed from the database."
                        };
                        if msg.channel_id.say(&ctx.http, reply).await.is_err() {
                            self.failed().await;
                        }
                    }
                    Ok(false) => {} // Another bot already processed this command.
                    Err(_) => {
                        self.failed().await;
                        let _ = msg
                            .channel_id
                            .say(
                                &ctx.http,
                                "Archive preference could not be updated. Please retry.",
                            )
                            .await;
                    }
                }
                return;
            }
            "!ping" => {
                let start = std::time::Instant::now();
                if let Ok(mut reply) = msg.channel_id.say(&ctx.http, "Pong!").await {
                    let text = format!("Pong! REST: {}ms", start.elapsed().as_millis());
                    let _ = reply
                        .edit(
                            &ctx.http,
                            serenity::builder::EditMessage::new().content(text),
                        )
                        .await;
                }
                if !automatic {
                    return;
                }
            }
            _ => {}
        }
        if (content.is_empty() && msg.attachments.is_empty()) || content.starts_with("!archive-") {
            return;
        }
        let (bot, bot_name) = {
            let statuses = self.statuses.read().await;
            let connected = &statuses[self.slot];
            (connected.id.clone(), connected.name.clone())
        };
        if bot.is_empty() {
            return;
        }
        let m = MessageRow {
            slot: self.slot + 1,
            days: self.cfg.retention_days,
            attachments: Some(msg.attachments.len() as u32),
            id,
            guild: g,
            channel: c,
            author,
            author_name: msg.author.name,
            bot_name,
            content: msg.content,
            created,
            edited: created,
            bot,
            guild_name,
            channel_name,
        };
        match self
            .db
            .insert(
                m,
                now() - i64::from(self.cfg.retention_days) * 86400,
                automatic,
            )
            .await
        {
            Ok(true) => self.statuses.write().await[self.slot].saved_this_run += 1,
            Ok(false) => {}
            Err(_) => self.failed().await,
        }
    }
    async fn message_update(
        &self,
        _: Context,
        _: Option<Message>,
        new: Option<Message>,
        event: MessageUpdateEvent,
    ) {
        let _active = self.db.activity.read().await;
        if self.control.has_changed().unwrap_or(true) {
            return;
        }
        let guild = event
            .guild_id
            .or_else(|| new.as_ref().and_then(|m| m.guild_id));
        let (g, c) = (
            guild.map(|v| v.to_string()).unwrap_or_else(|| "DM".into()),
            event.channel_id.to_string(),
        );
        if !self.cfg.allowed(&g, &c) {
            return;
        }
        let count = event.attachments.as_ref().map(|a| a.len() as u32);
        let (Some(text), Some(ts)) = (
            event
                .content
                .or_else(|| new.as_ref().map(|m| m.content.clone())),
            event.edited_timestamp,
        ) else {
            return;
        };
        // Only previously archived rows can be changed. Never preserve the old text.
        if !self.cfg.permits_recording(&c, g == "DM") {
            return;
        }
        if (text.trim().is_empty() && count.unwrap_or(0) == 0)
            || text.trim().starts_with("!archive-")
        {
            self.remove(guild, event.channel_id, vec![event.id]).await;
        } else if self
            .db
            .edit_message(g, c, event.id.to_string(), text, ts.unix_timestamp(), count)
            .await
            .is_err()
        {
            self.failed().await;
        }
    }
    async fn message_delete(
        &self,
        _: Context,
        channel: ChannelId,
        id: MessageId,
        guild: Option<GuildId>,
    ) {
        let _active = self.db.activity.read().await;
        if self.control.has_changed().unwrap_or(true) {
            return;
        }
        self.remove(guild, channel, vec![id]).await;
    }
    async fn message_delete_bulk(
        &self,
        _: Context,
        channel: ChannelId,
        ids: Vec<MessageId>,
        guild: Option<GuildId>,
    ) {
        let _active = self.db.activity.read().await;
        if self.control.has_changed().unwrap_or(true) {
            return;
        }
        self.remove(guild, channel, ids).await;
    }
}

pub async fn run(token: String, slot: usize, db: Db, cfg: Arc<Config>, statuses: Statuses) {
    use futures_util::FutureExt;
    use std::panic::AssertUnwindSafe;
    let mut rx = statuses.read().await[slot].health.control.subscribe();
    let mut delay = 5;
    loop {
        if !*rx.borrow_and_update() {
            let mut list = statuses.write().await;
            let bot = &mut list[slot];
            bot.transition("Stopped");
            bot.client = None;
            drop(list);
            if rx.changed().await.is_err() {
                return;
            }
            continue;
        }
        statuses.write().await[slot].transition("Connecting");
        let intents = GatewayIntents::GUILDS
            | GatewayIntents::GUILD_MESSAGES
            | GatewayIntents::MESSAGE_CONTENT;
        let intents = if cfg.save_dms {
            intents | GatewayIntents::DIRECT_MESSAGES
        } else {
            intents
        };
        let handler = Handler {
            control: rx.clone(),
            notices: tokio::sync::Mutex::new(HashSet::new()),
            db: db.clone(),
            cfg: cfg.clone(),
            statuses: statuses.clone(),
            slot,
        };
        let started = std::time::Instant::now();
        let built = tokio::select! {
            _=rx.changed()=>{delay=5;continue},
            result=AssertUnwindSafe(async{Client::builder(&token,intents).event_handler(handler).await}).catch_unwind()=>result,
        };
        let problem = match built {
            Ok(Ok(mut client)) => {
                let manager = client.shard_manager.clone();
                let cache = client.cache.clone();
                let failure = {
                    let run = AssertUnwindSafe(client.start()).catch_unwind();
                    tokio::pin!(run);
                    let mut clock = tokio::time::interval(Duration::from_secs(10));
                    let mut sample = 0;
                    loop {
                        tokio::select! {
                            _=rx.changed()=>break None,
                            result=&mut run=>break Some(match result{
                                Err(_)=>"Bot task crashed. Retrying.",
                                Ok(Err(serenity::Error::Gateway(serenity::all::GatewayError::DisallowedGatewayIntents)))=>"Enable Message Content Intent in Discord's Developer Portal.",
                                Ok(Err(serenity::Error::Gateway(serenity::all::GatewayError::InvalidAuthentication)))=>"Discord rejected this bot token. Check .env.",
                                _=>"Gateway disconnected. Check network, token and intents.",
                            }),
                            _=clock.tick()=>{
                                let latency=manager.runners.lock().await.values().find_map(|r|r.latency);
                                let notes=if sample%6==1 {Some(crate::fleet::diagnose(&cache,&cfg))}else{None};
                                sample+=1;
                                let mut list=statuses.write().await;
                                let h=&mut list[slot].health;
                                h.latency_ms=latency.map(|d|d.as_millis() as u64);
                                if let Some(n)=notes{h.diagnostics=n;}
                            }
                        }
                    }
                };
                manager.shutdown_all().await;
                let Some(reason) = failure else {
                    delay = 5;
                    continue;
                };
                reason
            }
            _ => "Client setup failed. Check network and DISCORD_BOT_TOKENS.",
        };
        if started.elapsed() > Duration::from_secs(300) {
            delay = 5;
        }
        {
            let mut list = statuses.write().await;
            let b = &mut list[slot];
            b.client = None;
            b.transition(&format!("Retry in {delay}s"));
            b.health.last_error = problem.into();
            b.errors += 1;
        }
        if db.access.unlocked() {
            eprintln!("Bot #{} {problem} Retrying in {delay}s.", slot + 1);
        }
        tokio::select! {
            _=rx.changed()=>delay=5,
            _=tokio::time::sleep(Duration::from_secs(delay))=>delay=(delay*2).min(300),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn routes_only_visible_guild_events_and_identifies_automated_posts() {
        let mut cfg: Config =
            toml::from_str("port=8787\nretention_days=7\n[[channels]]\nguild='1'\nchannel='2'")
                .unwrap();
        let guild = Some(GuildId::new(1));
        let channel = ChannelId::new(2);
        assert_eq!(
            source(&cfg, guild, channel, false),
            Some((GuildId::new(1), Source::Member))
        );
        assert_eq!(source(&cfg, guild, channel, true), None);
        assert_eq!(source(&cfg, guild, ChannelId::new(3), false), None);
        cfg.archive_all_servers = true;
        assert_eq!(source(&cfg, None, channel, false), None);
        assert_eq!(source(&cfg, None, channel, true), None);
        assert_eq!(
            source(&cfg, Some(GuildId::new(8)), ChannelId::new(9), false),
            Some((GuildId::new(8), Source::Member))
        );
        assert_eq!(
            source(&cfg, guild, ChannelId::new(3), true),
            Some((GuildId::new(1), Source::Automated))
        );
    }
}
