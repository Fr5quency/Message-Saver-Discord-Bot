// Keep a small, local journal. Never persist tokens, message text or raw errors.
use crate::{bot::Statuses, database::now};
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::Path, sync::Mutex, time::Duration};
const FILE: &str = "data/events.json";
static WRITE: Mutex<()> = Mutex::new(());
#[derive(Serialize, Deserialize)]
pub struct Entry {
    time: i64,
    pub kind: String,
    version: String,
    detail: String,
}
pub fn entries() -> Vec<Entry> {
    fs::read(FILE)
        .ok()
        .and_then(|v| serde_json::from_slice(&v).ok())
        .unwrap_or_default()
}
fn save(items: &[Entry]) -> anyhow::Result<()> {
    let mut f = tempfile::NamedTempFile::new_in("data")?;
    serde_json::to_writer(&mut f, items)?;
    f.flush()?;
    f.persist(FILE)?;
    Ok(())
}
pub fn attach_notes(version: &str, notes: &str) {
    if cfg!(test) || notes.is_empty() {
        return;
    }
    let _guard = WRITE.lock().unwrap();
    let mut items = entries();
    if let Some(launch) = items
        .iter_mut()
        .find(|e| e.kind == "First launch" && e.version == version && e.detail.is_empty())
    {
        launch.detail = notes.chars().take(6000).collect();
        let _ = save(&items);
    }
}
pub fn event(kind: &str, version: &str, detail: &str) {
    if cfg!(test) || !Path::new("data").is_dir() {
        return;
    }
    crate::push::notice(kind,detail);
    let _guard = WRITE.lock().unwrap();
    let log = || -> anyhow::Result<()> {
        let mut items = entries();
        items.insert(
            0,
            Entry {
                time: now(),
                kind: kind.into(),
                version: version.into(),
                detail: detail.chars().take(6000).collect(),
            },
        );
        let mut ordinary = 0;
        items.retain(|i| {
            if i.version.is_empty() {
                ordinary += 1;
            }
            !i.version.is_empty() || ordinary <= 200
        });
        items.truncate(300);
        save(&items)
    };
    if log().is_err() {
        eprintln!("Could not write notification history");
    }
}
pub fn blocked(version: &str) -> bool {
    entries()
        .iter()
        .find(|e| {
            e.version == version && matches!(e.kind.as_str(), "Automatic rollback" | "Installed")
        })
        .is_some_and(|e| e.kind == "Automatic rollback")
}
pub fn started() {
    let current = env!("CARGO_PKG_VERSION");
    if !entries()
        .iter()
        .any(|e| e.version == current && matches!(e.kind.as_str(), "Installed" | "First launch"))
    {
        event("First launch", current, "");
    }
}
pub async fn monitor(statuses: Statuses, low: u64) {
    let mut last = Vec::new();
    let mut warned = false;

    loop {
        let now: Vec<_> = statuses
            .read()
            .await
            .iter()
            .map(|b| (b.state.clone(), b.errors, b.health.last_error.clone()))
            .collect();

        for (i, (state, errors, err)) in now.iter().enumerate() {
            let label = format!("#{}", i + 1);
            if let Some((old, n, previous_error)) = last.get(i) {
                if state != old && old == "Connected" {
                    event("Disconnected", "", &label)
                }
                if errors > n || (!err.is_empty() && err != previous_error) {
                    event("Bot error", "", &label)
                }
                if state != old && state == "Connected" {
                    event("Connected", "", &label)
                }
            }
        }
        let scarce = crate::insights::free().is_some_and(|n| n < low * 1048576);
        if scarce && !warned {
            event("Low disk space", "", "");
            eprintln!("Low disk space. Check storage.");
        }
        warned = scarce;
        last = now;
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
}
