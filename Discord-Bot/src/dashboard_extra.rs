// All private endpoints pass through the same Host, origin and bearer checks.
use super::*;
use crate::{history, insights};
use axum::response::sse::{Event, KeepAlive, Sse};
use std::convert::Infallible;

pub(super) async fn stream(State(a): State<App>) -> Response {
    let mut rx = a.db.changes.subscribe();
    rx.mark_changed();
    let events = futures_util::stream::unfold(rx, |mut rx| async move {
        rx.changed().await.ok()?;
        let revision = *rx.borrow_and_update();
        Some((
            Ok::<_, Infallible>(Event::default().data(revision.to_string())),
            rx,
        ))
    });
    Sse::new(events)
        .keep_alive(KeepAlive::default())
        .into_response()
}
pub(super) async fn explorer(State(a): State<App>) -> ApiResult {
    let start = cutoff(&a);
    let rows =
        a.db.run(move |c| {
            let mut stmt = c.prepare(
                "SELECT guild, channel,
          COALESCE((SELECT name FROM server_names WHERE id=guild),guild),
          COALESCE((SELECT name FROM channel_names WHERE id=channel),channel),
          count(*),sum(length(CAST(content AS BLOB)))
          FROM messages m WHERE created>=?1 AND (content<>'' OR EXISTS
          (SELECT 1 FROM message_meta WHERE id=m.id AND web=1 AND attachments>0))
          GROUP BY guild,channel ORDER BY 3 COLLATE NOCASE,1,4 COLLATE NOCASE",
            )?;
            let items = stmt.query_map([start], |r| {
                Ok(
                    json!({"guild":r.get::<_,String>(0)?,"channel":r.get::<_,String>(1)?,
          "server":r.get::<_,String>(2)?,"name":r.get::<_,String>(3)?,
          "count":r.get::<_,u64>(4)?,"bytes":r.get::<_,u64>(5)?}),
                )
            })?;
            Ok(items.collect::<rusqlite::Result<Vec<_>>>()?)
        })
        .await
        .map_err(internal)?;
    Ok(Json(rows).into_response())
}
pub(super) async fn events() -> ApiResult {
    let list = tokio::task::spawn_blocking(history::entries)
        .await
        .map_err(|e| internal(e.into()))?;
    Ok(Json(list).into_response())
}
pub(super) async fn diagnostics(State(a): State<App>) -> ApiResult {
    let database = a
        .db
        .run(|c| Ok(c.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))? == "ok"))
        .await
        .unwrap_or(false);
    let bots = a.statuses.read().await;
    let n = bots.len();
    let slots=bots.iter().map(|b|json!({"slot":b.slot,"state":b.state,"notes":b.health.diagnostics,"error":b.health.last_error})).collect::<Vec<_>>();
    drop(bots);
    let config = Config::settings().is_ok_and(|cfg| cfg.profiles.iter().all(|p| p.slot <= n));
    let backup = a.backups.lock().unwrap().state;
    Ok(Json(
        json!({"database":database,"config":config,"slots":slots,"backup":backup,
        "available":insights::free(),"threshold":a.cfg.low_disk_mb,"tunnel":a.remote.status(),"quota":a.db.quota.status(),"factor":a.remote.auth.factor()}),
    )
    .into_response())
}

#[derive(Deserialize)]
pub(super) struct Preview {
    original: String,
    settings: Config,
}

fn render(original: &str, cfg: &Config) -> Result<String> {
    use toml_edit::{value, Array, ArrayOfTables, DocumentMut, Table};
    cfg.validate()?;
    let mut doc = crate::config::normalized_toml(original).parse::<DocumentMut>()?;
    let before = Config::parse(original)?;
    for (k, v) in [
        (
            "auto-update",
            value(if cfg.auto_update { "On" } else { "Off" }),
        ),
        (
            "Enforce-Public-dashboard",
            value(if cfg.public_dashboard { "On" } else { "Off" }),
        ),
        ("port", value(cfg.port as i64)),
        ("retention_days", value(cfg.retention_days as i64)),
        (
            "terminal_lock_minutes",
            value(cfg.terminal_lock_minutes as i64),
        ),
        ("low_disk_mb", value(cfg.low_disk_mb as i64)),
        ("archive_limit_mb", value(cfg.archive_limit_mb as i64)),
        ("archive_all_servers", value(cfg.archive_all_servers)),
        ("save_dms", value(cfg.save_dms)),
    ] {
        let mut v = v;
        if let Some(old) = doc.get(k).and_then(|i| i.as_value()) {
            *v.as_value_mut().unwrap().decor_mut() = old.decor().clone();
        }
        doc[k] = v;
    }
    for (k, b) in [
        ("backups", cfg.backups),
        ("desktop_notifications", cfg.desktop_notifications),
    ] {
        if let Some(b) = b {
            doc[k] = value(b)
        } else {
            doc.remove(k);
        }
    }
    if before.channels != cfg.channels {
        let mut tables = ArrayOfTables::new();
        for c in &cfg.channels {
            let mut table = Table::new();
            table["guild"] = value(c.guild.clone());
            table["channel"] = value(c.channel.clone());
            tables.push(table);
        }
        doc.remove("channels");
        if !tables.is_empty() {
            doc["channels"] = toml_edit::Item::ArrayOfTables(tables);
        }
    }
    if before.profiles != cfg.profiles {
        let mut tables = ArrayOfTables::new();
        for p in &cfg.profiles {
            let mut table = Table::new();
            table["slot"] = value(p.slot as i64);
            table["record"] = value(p.record);
            table["save_dms"] = value(p.save_dms);
            table["retention_days"] = value(p.retention_days as i64);
            table["channels"] = value(p.channels.iter().map(String::as_str).collect::<Array>());
            tables.push(table);
        }
        doc.remove("profiles");
        if !tables.is_empty() {
            doc["profiles"] = toml_edit::Item::ArrayOfTables(tables);
        }
    }
    let text = doc.to_string();
    Config::parse(&text)?;
    Ok(text)
}
pub(super) async fn preview(State(a): State<App>, Json(p): Json<Preview>) -> ApiResult {
    let bad = (
        StatusCode::BAD_REQUEST,
        "Check profile slots, retention, channel IDs and settings.",
    );
    let slots = a.statuses.read().await.len();
    if p.original.len() > 262144 || p.settings.profiles.iter().any(|b| b.slot > slots) {
        return Err(bad);
    }
    let text = render(&p.original, &p.settings).map_err(|_| bad)?;
    Ok(Json(json!({"text":text})).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn visual_roundtrip() -> Result<()> {
        let old = "port=8787 # local\nretention_days=8\n[[channels]]\nguild='1'\nchannel='2'\n";
        let mut cfg = Config::parse(old)?;
        cfg.profiles.push(crate::config::Profile {
            slot: 1,
            record: true,
            save_dms: false,
            retention_days: 3,
            channels: vec!["2".into()],
        });
        cfg.auto_update = true;
        cfg.public_dashboard = false;
        let text = render(old, &cfg)?;
        assert!(text.contains("# local"));
        let saved = Config::parse(&text)?;
        assert!(saved.auto_update);
        assert!(!saved.public_dashboard);
        assert_eq!(saved.for_slot(1).retention_days, 3);
        assert!(!saved.for_slot(1).permits_recording("3", false));
        assert!(!saved.for_slot(1).save_dms);
        assert_eq!(saved.for_slot(2).retention_days, 8);
        cfg.profiles[0].retention_days = 10;
        assert!(render(old, &cfg).is_err());
        Ok(())
    }
}
