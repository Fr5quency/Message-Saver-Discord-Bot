use crate::{config::Config, database::{now, Db, MessageRow}};
use serde::Serialize;
use serenity::{all::{ChannelId, GuildId, MessageId, MessageUpdateEvent, Ready, ShardStageUpdateEvent}, async_trait, model::channel::Message, prelude::*};
use std::{sync::Arc, time::Duration};
use tokio::sync::RwLock;

#[derive(Clone, Serialize)]
pub struct BotStatus {
    pub slot: usize,
    pub id: String,
    pub name: String,
    pub state: String,
    pub saved_this_run: u64,
    pub errors: u64,
}
pub type Statuses = Arc<RwLock<Vec<BotStatus>>>;

struct Handler {
    db: Db,
    cfg: Arc<Config>,
    statuses: Statuses,
    slot: usize,
}
impl Handler {
    async fn state(&self, value: String) {
        self.statuses.write().await[self.slot].state = value;
    }
    async fn failed(&self) {
        self.statuses.write().await[self.slot].errors += 1;
        eprintln!("Bot #{}: archive operation failed; check local database availability", self.slot+1);
    }
    async fn remove(&self, guild: Option<GuildId>, channel: ChannelId, ids: Vec<MessageId>) {
        let Some(guild) = guild else { return; };
        let (g,c) = (guild.to_string(),channel.to_string());
        if self.cfg.allowed(&g,&c) && self.db.remove(g,c,ids.into_iter().map(|id| id.to_string()).collect()).await.is_err() {
            self.failed().await;
        }
    }
}

#[async_trait]
impl EventHandler for Handler {
    async fn ready(&self, _: Context, ready: Ready) {
        let mut s = self.statuses.write().await;
        let s = &mut s[self.slot];
        s.name = ready.user.name.clone();
        s.id = ready.user.id.to_string();
        s.state = "Connected".into();
        println!("Bot #{} connected", self.slot+1);
    }
    async fn shard_stage_update(&self, _: Context, event: ShardStageUpdateEvent) {
        self.state(format!("{:?}",event.new)).await;
    }
    async fn message(&self, ctx: Context, msg: Message) {
        let Some(guild) = msg.guild_id else { return; };
        let (g,c) = (guild.to_string(),msg.channel_id.to_string());
        if !self.cfg.allowed(&g,&c) || msg.author.bot || msg.webhook_id.is_some() { return; }
        let content = msg.content.trim();
        let author = msg.author.id.to_string();
        let id = msg.id.to_string();
        let created = msg.timestamp.unix_timestamp();
        match content {
            "!archive-info" => {
                let notice = format!("Voluntary text archive: only messages after !archive-optin in this channel are saved locally with your user ID for up to {} days. The operator can search and export them. No DMs, files, or old message versions are stored. !archive-optout removes your archived messages here and stops future archiving. Only opt in if you agree.", self.cfg.retention_days);
                if msg.channel_id.say(&ctx.http,notice).await.is_err() { self.failed().await; }
                return;
            }
            "!archive-optin" | "!archive-optout" => {
                let active = content == "!archive-optin";
                match self.db.consent(g,c,author,id,created,active).await {
                    Ok(true) => {
                        let reply = if active { "Opt-in saved. Only future text messages in this channel are eligible. Use !archive-optout to stop and remove your archive." } else { "Opt-out saved. Your archived messages in this channel have been removed from the database." };
                        if msg.channel_id.say(&ctx.http,reply).await.is_err() { self.failed().await; }
                    }
                    Ok(false) => {}, // Another bot already processed this command.
                    Err(_) => { self.failed().await; let _ = msg.channel_id.say(&ctx.http,"Archive preference could not be updated. Please retry.").await; }
                }
                return;
            }
            "!ping" => {
                let start = std::time::Instant::now();
                if let Ok(mut reply) = msg.channel_id.say(&ctx.http,"Pong!").await {
                    let text = format!("Pong! REST: {}ms", start.elapsed().as_millis());
                    let _ = reply.edit(&ctx.http,serenity::builder::EditMessage::new().content(text)).await;
                }
                return;
            }
            _ => {}
        }
        if content.is_empty() || content.starts_with("!archive-") { return; }
        let bot = self.statuses.read().await[self.slot].id.clone();
        if bot.is_empty() { return; }
        let m = MessageRow { id,guild:g,channel:c,author,content:msg.content,created,edited:created,bot };
        match self.db.insert(m,now()-i64::from(self.cfg.retention_days)*86400).await {
            Ok(true) => self.statuses.write().await[self.slot].saved_this_run += 1,
            Ok(false) => {},
            Err(_) => self.failed().await,
        }
    }
    async fn message_update(&self, _: Context, _: Option<Message>, new: Option<Message>, event: MessageUpdateEvent) {
        let Some(guild) = event.guild_id.or_else(|| new.as_ref().and_then(|m| m.guild_id)) else { return; };
        let (g,c) = (guild.to_string(),event.channel_id.to_string());
        if !self.cfg.allowed(&g,&c) { return; }
        let (Some(text),Some(ts)) = (event.content,event.edited_timestamp) else { return; };
        // Only previously archived rows can be changed. Never preserve the old text.
        if text.trim().is_empty() || text.trim().starts_with("!archive-") {
            self.remove(Some(guild),event.channel_id,vec![event.id]).await;
        } else if self.db.edit(g,c,event.id.to_string(),text,ts.unix_timestamp()).await.is_err() {
            self.failed().await;
        }
    }
    async fn message_delete(&self, _: Context, channel: ChannelId, id: MessageId, guild: Option<GuildId>) {
        self.remove(guild,channel,vec![id]).await;
    }
    async fn message_delete_bulk(&self, _: Context, channel: ChannelId, ids: Vec<MessageId>, guild: Option<GuildId>) {
        self.remove(guild,channel,ids).await;
    }
}

pub async fn run(token: String, slot: usize, db: Db, cfg: Arc<Config>, statuses: Statuses) {
    let mut delay = 5;
    loop {
        statuses.write().await[slot].state = "Connecting".into();
        let intents = GatewayIntents::GUILDS | GatewayIntents::GUILD_MESSAGES | GatewayIntents::MESSAGE_CONTENT;
        let handler = Handler {db:db.clone(),cfg:cfg.clone(),statuses:statuses.clone(),slot};
        let started = std::time::Instant::now();
        match Client::builder(&token,intents).event_handler(handler).await {
            Ok(mut client) => { let _ = client.start().await; }
            Err(_) => { eprintln!("Bot #{}: could not start client; check token and intents",slot+1); }
        }
        if started.elapsed() > Duration::from_secs(300) { delay = 5; }
        {
            let mut s = statuses.write().await;
            s[slot].state = format!("Retry in {delay}s");
            s[slot].errors += 1;
        }
        tokio::time::sleep(Duration::from_secs(delay)).await;
        delay = (delay*2).min(300);
    }
}
