use std::collections::HashMap;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Instant;

use serenity::all::audit_log::{Action, ChannelAction};
use serenity::all::{
    AuditLogEntry, AuditLogs, Embed, GuildChannel, Member, MessageId, MessageUpdateEvent,
    PartialGuild, User,
};
use serenity::async_trait;
use serenity::gateway::ShardManager;
use serenity::model::channel::Message;
use serenity::model::gateway::Ready;
use serenity::model::id::{ChannelId, GuildId};
use serenity::prelude::*;
use time::format_description;
use time::OffsetDateTime;
use tokio::sync::{Mutex, RwLock};

const MAX_CACHED_MESSAGES: usize = 5000;

struct ShardManagerKey;

impl TypeMapKey for ShardManagerKey {
    type Value = Arc<ShardManager>;
}

/// Each running bot keeps its own name here. It starts as a placeholder
/// ("bot1", "bot2", ...) and is filled in with the real username once
/// Discord confirms the login, in `ready()`.
struct BotNameKey;

impl TypeMapKey for BotNameKey {
    type Value = Arc<RwLock<String>>;
}

/// How many bots were started this run (from the number of lines/tokens).
struct TotalBotsKey;

impl TypeMapKey for TotalBotsKey {
    type Value = usize;
}

/// Shared across every bot, so we can print "Number of bots connected: N"
/// once the last one finishes logging in.
struct ConnectedCounterKey;

impl TypeMapKey for ConnectedCounterKey {
    type Value = Arc<AtomicUsize>;
}

#[derive(Clone)]
struct CachedMessage {
    author_tag: String,
    author_id: u64,
    is_bot: bool,
    content: String,
}

struct MessageCacheKey;

impl TypeMapKey for MessageCacheKey {
    type Value = Arc<Mutex<HashMap<MessageId, CachedMessage>>>;
}

struct Handler;

fn sanitize_name(input: &str) -> String {
    let cleaned: String = input
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() {
        "unknown".to_string()
    } else {
        trimmed.chars().take(40).collect()
    }
}

fn format_user_tag(user: &User) -> String {
    format!("{}#0000", user.name)
}

fn sanitize_log_text(input: &str) -> String {
    input.replace('\n', "\\n").replace('\r', "")
}

fn format_embeds(embeds: &[Embed]) -> String {
    if embeds.is_empty() {
        return String::new();
    }

    let parts: Vec<String> = embeds
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let mut fields = Vec::new();
            if let Some(ref title) = e.title {
                fields.push(format!("title={}", sanitize_log_text(title)));
            }
            if let Some(ref desc) = e.description {
                fields.push(format!("desc={}", sanitize_log_text(desc)));
            }
            if !e.fields.is_empty() {
                let f_str: Vec<String> = e
                    .fields
                    .iter()
                    .map(|f| {
                        format!(
                            "{}: {}",
                            sanitize_log_text(&f.name),
                            sanitize_log_text(&f.value)
                        )
                    })
                    .collect();
                fields.push(format!("fields=[{}]", f_str.join(" ; ")));
            }
            if let Some(ref footer) = e.footer {
                fields.push(format!("footer={}", sanitize_log_text(&footer.text)));
            }
            format!("embed#{i}{{{}}}", fields.join(" | "))
        })
        .collect();

    format!(" | Embeds: {}", parts.join(" ; "))
}

fn format_message_body(content: &str, embeds: &[Embed]) -> String {
    let clean_content = sanitize_log_text(content);
    let embed_text = format_embeds(embeds);
    if clean_content.is_empty() && !embed_text.is_empty() {
        format!("<embed-only>{embed_text}")
    } else {
        format!("{clean_content}{embed_text}")
    }
}

fn format_dt(dt: OffsetDateTime) -> String {
    match format_description::parse_borrowed::<2>(
        "[year]-[month]-[day] [hour]:[minute]:[second] UTC",
    ) {
        Ok(desc) => dt.format(&desc).unwrap_or_else(|_| dt.to_string()),
        Err(_) => dt.to_string(),
    }
}

fn now_utc_string() -> String {
    format_dt(OffsetDateTime::now_utc())
}

/// The name of the bot that is currently handling this event ("Connected
/// as ..." fills this in; until then it's a placeholder like "bot1").
async fn current_bot_name(ctx: &Context) -> String {
    let data = ctx.data.read().await;
    match data.get::<BotNameKey>() {
        Some(lock) => lock.read().await.clone(),
        None => "bot".to_string(),
    }
}

/// Every bot gets its own folder under logs/, named after it, so logs from
/// different bots never mix: logs/<bot name>/<server name>_<server id>.log
async fn bot_log_dir(ctx: &Context) -> PathBuf {
    let bot_name = current_bot_name(ctx).await;
    PathBuf::from("logs").join(sanitize_name(&bot_name))
}

async fn guild_log_info(ctx: &Context, guild_id: GuildId) -> (String, String, PathBuf) {
    let bot_name = current_bot_name(ctx).await;
    let guild_name = ctx.cache.guild(guild_id).map(|g| g.name.clone());

    let guild_name = match guild_name {
        Some(name) => name,
        None => match guild_id.to_partial_guild(&ctx.http).await {
            Ok(PartialGuild { name, .. }) => name,
            Err(_) => "guild".to_string(),
        },
    };

    let safe = sanitize_name(&guild_name);
    let path = bot_log_dir(ctx)
        .await
        .join(format!("{safe}_{guild_id}.log"));
    (bot_name, format!("{guild_name} ({guild_id})"), path)
}

/// Same as guild_log_info, but also covers DMs (no guild at all).
async fn log_context(ctx: &Context, guild_id: Option<GuildId>) -> (String, String, PathBuf) {
    match guild_id {
        Some(gid) => guild_log_info(ctx, gid).await,
        None => {
            let bot_name = current_bot_name(ctx).await;
            let path = bot_log_dir(ctx).await.join("direct_messages.log");
            (bot_name, "Direct Messages".to_string(), path)
        }
    }
}

fn append_line(path: &PathBuf, line: &str) {
    if let Some(parent) = path.parent() {
        if let Err(e) = fs::create_dir_all(parent) {
            eprintln!("Failed to create logs directory: {e}");
            return;
        }
    }

    match OpenOptions::new().create(true).append(true).open(path) {
        Ok(mut file) => {
            if let Err(e) = file.write_all(line.as_bytes()) {
                eprintln!("Failed to write log {}: {e}", path.display());
            }
        }
        Err(e) => eprintln!("Failed to open log {}: {e}", path.display()),
    }
}

async fn resolve_channel_label(
    ctx: &Context,
    guild_id: Option<GuildId>,
    channel_id: ChannelId,
) -> String {
    if let Some(gid) = guild_id {
        if let Some(name) = ctx
            .cache
            .guild(gid)
            .and_then(|g| g.channels.get(&channel_id).map(|c| c.name.clone()))
        {
            return format!("#{name} ({channel_id})");
        }
    }

    match channel_id.to_channel(&ctx.http).await {
        Ok(ch) => {
            if let Some(guild_ch) = ch.guild() {
                format!("#{} ({channel_id})", guild_ch.name)
            } else {
                format!("DM ({channel_id})")
            }
        }
        Err(_) => format!("channel_{channel_id}"),
    }
}

async fn find_audit_actor(
    ctx: &Context,
    guild_id: GuildId,
    target_channel_id: ChannelId,
    action: Action,
) -> String {
    let logs_res = guild_id
        .audit_logs(&ctx.http, Some(action), None, None, Some(10))
        .await;

    let AuditLogs { entries, users, .. } = match logs_res {
        Ok(logs) => logs,
        Err(_) => return "Unknown (missing View Audit Log permission)".to_string(),
    };

    let matched: Option<&AuditLogEntry> = entries.iter().find(|entry| {
        entry
            .target_id
            .map(|id| id.get() == target_channel_id.get())
            .unwrap_or(false)
    });

    let Some(entry) = matched else {
        return "Unknown".to_string();
    };

    if let Some(user) = users.get(&entry.user_id) {
        format!("{} ({})", format_user_tag(user), user.id)
    } else if let Ok(user) = entry.user_id.to_user(&ctx.http).await {
        format!("{} ({})", format_user_tag(&user), user.id)
    } else {
        format!("Unknown ({})", entry.user_id)
    }
}

async fn cache_message(ctx: &Context, msg: &Message) {
    let cache_arc = {
        let data = ctx.data.read().await;
        data.get::<MessageCacheKey>().cloned()
    };
    let Some(cache_arc) = cache_arc else {
        return;
    };

    let mut cache = cache_arc.lock().await;
    if cache.len() >= MAX_CACHED_MESSAGES {
        if let Some(oldest_key) = cache.keys().next().copied() {
            cache.remove(&oldest_key);
        }
    }

    cache.insert(
        msg.id,
        CachedMessage {
            author_tag: format_user_tag(&msg.author),
            author_id: msg.author.id.get(),
            is_bot: msg.author.bot,
            content: format_message_body(&msg.content, &msg.embeds),
        },
    );
}

async fn append_message_log(ctx: &Context, msg: &Message) {
    let author_tag = format_user_tag(&msg.author);
    let author_label = format!("{author_tag} ({})", msg.author.id);
    let bot_flag = if msg.author.bot { " [BOT]" } else { "" };
    let timestamp = OffsetDateTime::from_unix_timestamp(msg.timestamp.unix_timestamp())
        .map(format_dt)
        .unwrap_or_else(|_| msg.timestamp.to_string());
    let body = format_message_body(&msg.content, &msg.embeds);

    let (bot_name, server_label, path) = log_context(ctx, msg.guild_id).await;

    let channel_label = resolve_channel_label(ctx, msg.guild_id, msg.channel_id).await;
    let line = format!(
        "[{timestamp}] | Server: {server_label} | Channel: {channel_label} | Author: {author_label}{bot_flag} | Event: MESSAGE_SENT | Message: {body}\n"
    );

    append_line(&path, &line);
    println!(
        "Bot: \"{bot_name}\" logged: [{timestamp}] [{server_label}] [{channel_label}] {author_label}{bot_flag}: {body}"
    );
}

async fn log_deleted(
    ctx: &Context,
    guild_id: Option<GuildId>,
    channel_id: ChannelId,
    message_id: MessageId,
) {
    let timestamp = now_utc_string();
    let (bot_name, server_label, path) = log_context(ctx, guild_id).await;
    let channel_label = resolve_channel_label(ctx, guild_id, channel_id).await;

    // Discord only sends the ID of a deleted message, so the text comes from our cache.
    let cache_arc = ctx.data.read().await.get::<MessageCacheKey>().cloned();
    let cached = match cache_arc {
        Some(cache) => cache.lock().await.remove(&message_id),
        None => None,
    };
    let (author_label, body) = match cached {
        Some(c) => {
            let bot_flag = if c.is_bot { " [BOT]" } else { "" };
            (
                format!("{} ({}){bot_flag}", c.author_tag, c.author_id),
                sanitize_log_text(&c.content),
            )
        }
        None => ("Unknown".to_string(), "<not in cache>".to_string()),
    };

    let line = format!(
        "[{timestamp}] | Server: {server_label} | Channel: {channel_label} | Author: {author_label} | Event: MESSAGE_DELETED | MessageID: {message_id} | Message: {body}\n"
    );
    append_line(&path, &line);
    print!("Bot: \"{bot_name}\" logged: {line}");
}

/// Reads every non-empty line of token.txt as a separate bot's own token,
/// so any number of bots can run from one file (one token per line).
/// Falls back to the DISCORD_TOKEN environment variable as a single bot
/// if token.txt is missing or empty.
fn load_tokens() -> Vec<String> {
    let from_file: Vec<String> = fs::read_to_string("token.txt")
        .map(|text| {
            text.lines()
                .map(|l| l.trim().to_string())
                .filter(|l| !l.is_empty())
                .collect()
        })
        .unwrap_or_default();

    if !from_file.is_empty() {
        from_file
    } else {
        vec![env::var("DISCORD_TOKEN").expect(
            "Put at least one bot token in token.txt (one per line, in the folder where you run cargo run)",
        )]
    }
}

#[async_trait]
impl EventHandler for Handler {
    async fn message_delete(
        &self,
        ctx: Context,
        channel_id: ChannelId,
        deleted_message_id: MessageId,
        guild_id: Option<GuildId>,
    ) {
        log_deleted(&ctx, guild_id, channel_id, deleted_message_id).await;
    }

    async fn message_delete_bulk(
        &self,
        ctx: Context,
        channel_id: ChannelId,
        deleted_ids: Vec<MessageId>,
        guild_id: Option<GuildId>,
    ) {
        for id in deleted_ids {
            log_deleted(&ctx, guild_id, channel_id, id).await;
        }
    }

    async fn guild_member_addition(&self, ctx: Context, new_member: Member) {
        let timestamp = now_utc_string();
        let (bot_name, server_label, path) = guild_log_info(&ctx, new_member.guild_id).await;
        let user_tag = format_user_tag(&new_member.user);
        let bot_flag = if new_member.user.bot { " [BOT]" } else { "" };

        let line = format!(
            "[{timestamp}] | Server: {server_label} | Event: MEMBER_JOIN | Member: {user_tag} ({}){bot_flag}\n",
            new_member.user.id
        );
        append_line(&path, &line);
        println!(
            "Bot: \"{bot_name}\" logged: [{timestamp}] [{server_label}] MEMBER JOIN: {user_tag} ({}){bot_flag}",
            new_member.user.id
        );
    }

    async fn guild_member_removal(
        &self,
        ctx: Context,
        guild_id: GuildId,
        user: User,
        _member_data_if_available: Option<Member>,
    ) {
        let timestamp = now_utc_string();
        let (bot_name, server_label, path) = guild_log_info(&ctx, guild_id).await;
        let user_tag = format_user_tag(&user);
        let bot_flag = if user.bot { " [BOT]" } else { "" };

        let line = format!(
            "[{timestamp}] | Server: {server_label} | Event: MEMBER_LEAVE | Member: {user_tag} ({}){bot_flag}\n",
            user.id
        );
        append_line(&path, &line);
        println!(
            "Bot: \"{bot_name}\" logged: [{timestamp}] [{server_label}] MEMBER LEAVE: {user_tag} ({}){bot_flag}",
            user.id
        );
    }

    async fn channel_create(&self, ctx: Context, channel: GuildChannel) {
        let timestamp = now_utc_string();
        let (bot_name, server_label, path) = guild_log_info(&ctx, channel.guild_id).await;
        let actor = find_audit_actor(
            &ctx,
            channel.guild_id,
            channel.id,
            Action::Channel(ChannelAction::Create),
        )
        .await;

        let line = format!(
            "[{timestamp}] | Server: {server_label} | Event: CHANNEL_CREATED | Channel: #{} ({}) | By: {actor}\n",
            channel.name, channel.id
        );
        append_line(&path, &line);
        println!(
            "Bot: \"{bot_name}\" logged: [{timestamp}] [{server_label}] CHANNEL CREATED: #{} ({}) by {actor}",
            channel.name, channel.id
        );
    }

    async fn channel_delete(
        &self,
        ctx: Context,
        channel: GuildChannel,
        _messages: Option<Vec<Message>>,
    ) {
        let timestamp = now_utc_string();
        let (bot_name, server_label, path) = guild_log_info(&ctx, channel.guild_id).await;
        let actor = find_audit_actor(
            &ctx,
            channel.guild_id,
            channel.id,
            Action::Channel(ChannelAction::Delete),
        )
        .await;

        let line = format!(
            "[{timestamp}] | Server: {server_label} | Event: CHANNEL_DELETED | Channel: #{} ({}) | By: {actor}\n",
            channel.name, channel.id
        );
        append_line(&path, &line);
        println!(
            "Bot: \"{bot_name}\" logged: [{timestamp}] [{server_label}] CHANNEL DELETED: #{} ({}) by {actor}",
            channel.name, channel.id
        );
    }

    async fn message(&self, ctx: Context, msg: Message) {
        cache_message(&ctx, &msg).await;
        append_message_log(&ctx, &msg).await;

        if msg.author.bot {
            return;
        }

        if msg.content == "!ping" {
            let start = Instant::now();
            let sent = msg.channel_id.say(&ctx.http, "Pong! Measuring...").await;
            let rest_ms = start.elapsed().as_millis();

            let gateway_text = {
                let data = ctx.data.read().await;
                if let Some(shard_manager) = data.get::<ShardManagerKey>() {
                    let runners = shard_manager.runners.lock().await;
                    if let Some(runner) = runners.get(&ctx.shard_id) {
                        runner
                            .latency
                            .map(|d| format!(" | Gateway: {}ms", d.as_millis()))
                            .unwrap_or_default()
                    } else {
                        String::new()
                    }
                } else {
                    String::new()
                }
            };

            match sent {
                Ok(mut reply) => {
                    let text = format!("Pong! REST: {rest_ms}ms{gateway_text}");
                    if let Err(why) = reply
                        .edit(
                            &ctx.http,
                            serenity::builder::EditMessage::new().content(text),
                        )
                        .await
                    {
                        eprintln!("Error editing ping reply: {why:?}");
                    }
                }
                Err(why) => eprintln!("Error sending ping message: {why:?}"),
            }
        }
    }

    async fn message_update(
        &self,
        ctx: Context,
        old_if_available: Option<Message>,
        new: Option<Message>,
        event: MessageUpdateEvent,
    ) {
        let timestamp = event
            .timestamp
            .and_then(|ts| OffsetDateTime::from_unix_timestamp(ts.unix_timestamp()).ok())
            .map(format_dt)
            .unwrap_or_else(now_utc_string);

        let guild_id = event
            .guild_id
            .or_else(|| new.as_ref().and_then(|m| m.guild_id));
        let (bot_name, server_label, path) = log_context(&ctx, guild_id).await;

        let channel_label = resolve_channel_label(&ctx, guild_id, event.channel_id).await;

        let cached_before = {
            let cache_arc = {
                let data = ctx.data.read().await;
                data.get::<MessageCacheKey>().cloned()
            };
            if let Some(cache_arc) = cache_arc {
                let cache = cache_arc.lock().await;
                cache.get(&event.id).cloned()
            } else {
                None
            }
        };

        let (author_label, bot_flag) = if let Some(ref msg) = new {
            (
                format!("{} ({})", format_user_tag(&msg.author), msg.author.id),
                if msg.author.bot { " [BOT]" } else { "" },
            )
        } else if let Some(ref author) = event.author {
            (
                format!("{} ({})", format_user_tag(author), author.id),
                if author.bot { " [BOT]" } else { "" },
            )
        } else if let Some(ref c) = cached_before {
            (
                format!("{} ({})", c.author_tag, c.author_id),
                if c.is_bot { " [BOT]" } else { "" },
            )
        } else {
            ("Unknown#0000 (unknown)".to_string(), "")
        };

        let before_raw = old_if_available
            .map(|m| format_message_body(&m.content, &m.embeds))
            .or_else(|| cached_before.map(|c| c.content))
            .unwrap_or_else(|| "<not cached before restart>".to_string());

        let after_raw = if let Some(ref msg) = new {
            format_message_body(&msg.content, &msg.embeds)
        } else {
            let content = event.content.as_deref().unwrap_or("");
            let embeds_text = event
                .embeds
                .as_deref()
                .map(format_embeds)
                .unwrap_or_default();
            if content.is_empty() && embeds_text.is_empty() {
                "<unavailable>".to_string()
            } else if content.is_empty() {
                format!("<embed-only>{embeds_text}")
            } else {
                format!("{}{embeds_text}", sanitize_log_text(content))
            }
        };

        let before_clean = sanitize_log_text(&before_raw);
        let after_clean = sanitize_log_text(&after_raw);

        if let Some(cache_arc) = {
            let data = ctx.data.read().await;
            data.get::<MessageCacheKey>().cloned()
        } {
            let mut cache = cache_arc.lock().await;
            if let Some(entry) = cache.get_mut(&event.id) {
                entry.content = after_raw.clone();
            } else if let Some(ref msg) = new {
                cache.insert(
                    event.id,
                    CachedMessage {
                        author_tag: format_user_tag(&msg.author),
                        author_id: msg.author.id.get(),
                        is_bot: msg.author.bot,
                        content: after_raw.clone(),
                    },
                );
            }
        }

        let line = format!(
            "[{timestamp}] | Server: {server_label} | Channel: {channel_label} | Author: {author_label}{bot_flag} | Event: MESSAGE_EDITED | MessageID: {} | Before: {before_clean} | After: {after_clean}\n",
            event.id
        );

        append_line(&path, &line);
        println!(
            "Bot: \"{bot_name}\" logged: [{timestamp}] [{server_label}] [{channel_label}] MESSAGE EDITED ({}) by {author_label}{bot_flag} | Before: {before_clean} | After: {after_clean}",
            event.id
        );
    }

    async fn ready(&self, ctx: Context, ready: Ready) {
        let data = ctx.data.read().await;

        if let Some(name_lock) = data.get::<BotNameKey>() {
            let mut name = name_lock.write().await;
            *name = ready.user.name.clone();
        }
        println!("Connected as \"{}\"", ready.user.name);

        // Once every bot in token.txt has logged in, print the total.
        if let (Some(counter), Some(total)) = (
            data.get::<ConnectedCounterKey>(),
            data.get::<TotalBotsKey>(),
        ) {
            let connected = counter.fetch_add(1, Ordering::SeqCst) + 1;
            if connected == *total {
                println!("Number of bots connected: {total}");
            }
        }
    }
}

/// Logs in and runs one bot (one line of token.txt) until it disconnects
/// for good. Several of these run at the same time, one per token, so any
/// number of bots in token.txt all come online together.
async fn run_bot(token: String, index: usize, total: usize, connected: Arc<AtomicUsize>) {
    let intents = GatewayIntents::GUILDS
        | GatewayIntents::GUILD_MEMBERS
        | GatewayIntents::GUILD_MESSAGES
        | GatewayIntents::DIRECT_MESSAGES
        | GatewayIntents::MESSAGE_CONTENT;

    let mut client = match Client::builder(&token, intents)
        .event_handler(Handler)
        .await
    {
        Ok(client) => client,
        Err(why) => {
            eprintln!("Bot #{index}: could not create client: {why:?}");
            return;
        }
    };

    {
        let mut data = client.data.write().await;
        data.insert::<ShardManagerKey>(client.shard_manager.clone());
        data.insert::<MessageCacheKey>(Arc::new(Mutex::new(HashMap::new())));
        // Placeholder name until "ready" reports the real one.
        data.insert::<BotNameKey>(Arc::new(RwLock::new(format!("bot{index}"))));
        data.insert::<TotalBotsKey>(total);
        data.insert::<ConnectedCounterKey>(connected);
    }

    if let Err(why) = client.start().await {
        eprintln!("Bot #{index}: client error: {why:?}");
    }
}

#[tokio::main]
async fn main() {
    let tokens = load_tokens();
    let total = tokens.len();
    let connected = Arc::new(AtomicUsize::new(0));

    let mut handles = Vec::new();
    for (i, token) in tokens.into_iter().enumerate() {
        handles.push(tokio::spawn(run_bot(
            token,
            i + 1,
            total,
            connected.clone(),
        )));
    }

    for handle in handles {
        let _ = handle.await;
    }
}
