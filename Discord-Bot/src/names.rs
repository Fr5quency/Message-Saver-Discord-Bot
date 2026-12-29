// Fallbacks apply only to dashboard responses. The original snapshot also
// determines the encrypted filename, so never overwrite it during a read.
use crate::{bot::Statuses, config::valid_id, database::MessageRow};
use rusqlite::{Connection, OptionalExtension};
use serenity::all::UserId;
use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};
use tokio::{task::JoinSet, time::timeout};

pub fn from_archive(c: &Connection, rows: &mut [MessageRow], cutoff: i64) -> rusqlite::Result<()> {
    let mut author = c.prepare("SELECT n.author_name FROM messages m JOIN message_names n ON m.id=n.id
        WHERE m.author=?1 AND m.created>=?2 AND n.author_name<>'' ORDER BY m.created DESC,m.id DESC LIMIT 1")?;
    let mut bot = c.prepare("SELECT n.bot_name FROM messages m JOIN message_names n ON m.id=n.id
        WHERE m.bot=?1 AND m.created>=?2 AND n.bot_name<>'' ORDER BY m.created DESC,m.id DESC LIMIT 1")?;
    let mut authors = HashMap::new();
    let mut bots = HashMap::new();
    for row in rows {
        for (id, name, query, cache) in [
            (&row.author, &mut row.author_name, &mut author, &mut authors),
            (&row.bot, &mut row.bot_name, &mut bot, &mut bots),
        ] {
            if !name.is_empty() {
                continue;
            }
            if !cache.contains_key(id) {
                let found: Option<String> =
                    query.query_row((id, cutoff), |r| r.get(0)).optional()?;
                cache.insert(id, found.unwrap_or_default());
            }
            name.clone_from(&cache[id]);
        }
    }
    Ok(())
}

pub async fn from_discord(statuses: &Statuses, rows: &mut [MessageRow]) {
    let bots = statuses.read().await.clone();
    let mut names: HashMap<_, _> = bots
        .iter()
        .filter(|b| !b.id.is_empty())
        .map(|b| (b.id.clone(), b.name.clone()))
        .collect();
    let mut seen = HashSet::new();
    let mut missing = Vec::new();
    for row in rows.iter() {
        for (id, name) in [(&row.bot, &row.bot_name), (&row.author, &row.author_name)] {
            if !name.is_empty() || names.contains_key(id) || !valid_id(id) {
                continue;
            }
            let Some((cache, http)) = bots
                .iter()
                .find(|b| b.id == row.bot)
                .and_then(|b| b.client.as_ref())
            else {
                continue;
            };
            if !seen.insert(id) {
                continue;
            }
            let user = UserId::new(id.parse().unwrap());
            if let Some(profile) = cache.user(user) {
                names.insert(id.clone(), profile.name.clone());
            } else if missing.len() < 50 {
                missing.push((user, http.clone()));
            }
        }
    }
    // A large legacy export, offline bot or rate limit must not stall the
    // dashboard. Only request account profiles, never message history.
    let mut pending = JoinSet::new();
    let _ = timeout(Duration::from_secs(3), async {
        let mut requests = missing.into_iter();
        loop {
            while pending.len() < 4 {
                let Some((id, http)) = requests.next() else {
                    break;
                };
                pending.spawn(async move { http.get_user(id).await });
            }
            match pending.join_next().await {
                Some(Ok(Ok(user))) => {
                    names.insert(user.id.to_string(), user.name);
                }
                Some(_) => {}
                None => break,
            }
        }
    })
    .await;
    for row in rows {
        for (id, name) in [
            (&row.author, &mut row.author_name),
            (&row.bot, &mut row.bot_name),
        ] {
            if name.is_empty() {
                if let Some(found) = names.get(id) {
                    name.clone_from(found);
                }
            }
        }
    }
}
