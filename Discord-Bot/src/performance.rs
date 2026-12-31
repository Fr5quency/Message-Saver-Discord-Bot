use crate::{
    bot::Statuses,
    config::Config,
    database::{now, Db},
    history,
};
use anyhow::Result;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed},
    time::Duration,
};
#[derive(Default)]
pub struct Quota {
    limit: u64,
    logs: AtomicU64,
    used: AtomicU64,
    blocked: AtomicBool,
    warned: AtomicBool,
}
impl Quota {
    pub fn new(limit: u64, root: &Path, c: &Connection) -> Result<Self> {
        let mut logs = 0;
        crate::backup::visit(root, 4, &mut |_, len| {
            logs += len;
            Ok(())
        })?;
        let q = Self {
            limit: limit * 1048576,
            logs: AtomicU64::new(logs),
            ..Default::default()
        };
        q.measure(c)?;
        Ok(q)
    }
    fn pages(c: &Connection) -> Result<u64> {
        Ok(c.query_row("SELECT (page_count-freelist_count)*page_size FROM pragma_page_count,pragma_freelist_count,pragma_page_size",[],|r|r.get(0))?)
    }
    pub fn measure(&self, c: &Connection) -> Result<u64> {
        let used = Self::pages(c)? + self.logs.load(Relaxed);
        self.used.store(used, Relaxed);
        if self.limit > 0 {
            let high = used >= self.limit * 9 / 10;
            if high && !self.warned.swap(true, Relaxed) {
                history::event("Archive nearly full", "", "At least 90% of limit");
            }
            if !high {
                self.warned.store(false, Relaxed);
            }
        }
        Ok(used)
    }
    pub fn check(&self, c: &Connection, old: u64, new: u64) -> Result<()> {
        if self.limit == 0 {
            return Ok(());
        }
        let total = Self::pages(c)? + self.logs.load(Relaxed).saturating_sub(old) + new;
        if total >= self.limit * 9 / 10 && !self.warned.swap(true, Relaxed) {
            history::event("Archive nearly full", "", "At least 90% of limit");
        }
        if total > self.limit {
            if !self.blocked.swap(true, Relaxed) {
                history::event(
                    "Archive limit reached",
                    "",
                    "Recording paused for writes over the limit",
                );
                eprintln!("Archive limit reached. Increase archive_limit_mb or free space.");
            }
            anyhow::bail!("Archive limit reached")
        }
        self.blocked.store(false, Relaxed);
        Ok(())
    }
    pub fn replace(&self, old: u64, new: u64) {
        let _ = self
            .logs
            .try_update(Relaxed, Relaxed, |n| Some(n.saturating_sub(old) + new));
    }
    pub fn status(&self) -> serde_json::Value {
        serde_json::json!({"used":self.used.load(Relaxed),"limit":self.limit,"blocked":self.blocked.load(Relaxed)})
    }
}
#[derive(Default, Serialize, Deserialize)]
struct Day {
    day: i64,
    samples: u64,
    online: u64,
    delay: u64,
    measured: u64,
    errors: u64,
    storage: u64,
}
const FILE: &str = "data/performance.json";
fn days() -> Vec<Day> {
    std::fs::read(FILE)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}
pub fn series() -> serde_json::Value {
    let mut result = days();
    result.sort_by_key(|d| d.day);
    serde_json::json!(result)
}
fn record(point: Day) -> Result<()> {
    let mut all = days();
    all.retain(|d| d.day > point.day - 30 && d.day <= point.day);
    if let Some(day) = all.iter_mut().find(|d| d.day == point.day) {
        day.samples += point.samples;
        day.online += point.online;
        day.delay += point.delay;
        day.measured += point.measured;
        day.errors += point.errors;
        day.storage = point.storage;
    } else {
        all.push(point)
    }
    let mut tmp = tempfile::NamedTempFile::new_in("data")?;
    serde_json::to_writer(&mut tmp, &all)?;
    tmp.persist(FILE)?;
    Ok(())
}
pub async fn monitor(db: Db, bots: Statuses) {
    let mut errors = 0;
    let mut tick = 0;
    let mut invalid = false;
    loop {
        let fleet = bots.read().await;
        let mut point = Day {
            day: now() / 86400,
            ..Default::default()
        };
        let mut total = 0;
        for b in fleet.iter() {
            point.samples += 1;
            if b.state == "Connected" {
                point.online += 1
            }
            if let Some(n) = b.health.latency_ms {
                point.measured += 1;
                point.delay += n
            }
            total += b.errors;
        }
        let slots = fleet.len();
        drop(fleet);
        point.errors = total.saturating_sub(errors);
        errors = total;
        let quota = db.quota.clone();
        let result = db
            .run(move |c| {
                point.storage = quota.measure(c)?;
                if tick == 0 {
                    let ok = c.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))?
                        == "ok";
                    anyhow::ensure!(ok, "Database check failed");
                }
                Ok(point)
            })
            .await;
        match result {
            Ok(p) => {
                let _ = tokio::task::spawn_blocking(move || record(p)).await;
            }
            Err(_) => history::event(
                "Database check failed",
                "",
                "Check disk and restore a verified backup if necessary",
            ),
        }
        let bad = !Config::settings().is_ok_and(|c| c.profiles.iter().all(|p| p.slot <= slots));
        if bad && !invalid {
            history::event(
                "Invalid configuration",
                "",
                "Review config.toml and bot slot numbers",
            )
        }
        invalid = bad;
        tick = (tick + 1) % 15;
        tokio::time::sleep(Duration::from_secs(60)).await;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn budget_accounts_for_log_replacement_and_release() -> Result<()> {
        let c = Connection::open_in_memory()?;
        let dir = tempfile::tempdir()?;
        let q = Quota::new(1, dir.path(), &c)?;
        q.replace(0, 1048500);
        assert!(q.check(&c, 0, 100).is_err());
        assert!(q.check(&c, 100, 100).is_ok());
        q.replace(1048500, 0);
        assert!(q.check(&c, 0, 100).is_ok());
        Ok(())
    }
}
