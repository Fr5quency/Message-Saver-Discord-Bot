// v1 stream: magic, password verifier, then authenticated length-prefixed
// frames. Bind the sequence number and require a final encrypted end marker.
use crate::{
    database::{now, Db},
    vault::{self, Key},
};
use anyhow::{ensure, Context, Result};
use std::{
    env,
    fs::{self, File},
    io::{Read, Write},
    path::{Component, Path, PathBuf},
    time::Duration,
};
use zeroize::Zeroizing;

const MAGIC: &[u8; 4] = b"MSB1";
const BLOCK: usize = 256 * 1024;
fn put(out: &mut File, key: &Key, index: &mut u64, bytes: &[u8]) -> Result<()> {
    let enc = vault::seal(key, &format!("snapshot:{index}"), bytes)?;
    out.write_all(&(enc.len() as u32).to_le_bytes())?;
    out.write_all(&enc)?;
    *index += 1;
    Ok(())
}
fn get(input: &mut File, key: &Key, index: &mut u64) -> Result<Vec<u8>> {
    let mut len = [0; 4];
    input.read_exact(&mut len)?;
    let len = u32::from_le_bytes(len) as usize;
    ensure!((40..=BLOCK + 40).contains(&len), "Invalid backup block");
    let mut enc = vec![0; len];
    input.read_exact(&mut enc)?;
    let bytes = vault::open(key, &format!("snapshot:{index}"), &enc)?;
    *index += 1;
    Ok(bytes)
}
fn allowed(s: &str) -> bool {
    !s.contains(['\\', ':', '\0'])
        && Path::new(s)
            .components()
            .all(|x| matches!(x, Component::Normal(_)))
        && (matches!(s, "data/archive.sqlite" | "config.toml")
            || (s.starts_with("Logs/") && s.ends_with(".txt.locked")))
}
pub fn visit(
    path: &Path,
    depth: u8,
    action: &mut impl FnMut(&Path, u64) -> Result<()>,
) -> Result<()> {
    if !path.try_exists()? {
        return Ok(());
    }
    let m = path.symlink_metadata()?;
    if m.is_file() {
        action(path, m.len())?;
    } else if m.is_dir() && depth > 0 {
        for item in fs::read_dir(path)? {
            visit(&item?.path(), depth - 1, action)?;
        }
    }
    Ok(())
}
fn snapshots(dir: &Path) -> Result<Vec<(i64, PathBuf)>> {
    let mut out = Vec::new();
    visit(dir, 1, &mut |path, _| {
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if let Some(t) = name
            .strip_prefix("archive-")
            .and_then(|s| s.strip_suffix(".msbackup"))
            .and_then(|x| x.parse::<i64>().ok())
        {
            out.push((t, path.to_owned()));
        }
        Ok(())
    })?;
    out.sort();
    Ok(out)
}
fn create(root: &Path, password: &str, stamp: i64, keep: usize) -> Result<()> {
    let dir = root.join("data/backups");
    fs::create_dir_all(&dir)?;
    ensure!(dir.symlink_metadata()?.is_dir(), "Invalid backup directory");
    let mut temp = tempfile::NamedTempFile::new_in(&dir)?;
    let (record, key) = vault::register(password)?;
    let out = temp.as_file_mut();
    out.write_all(MAGIC)?;
    out.write_all(&(record.len() as u32).to_le_bytes())?;
    out.write_all(record.as_bytes())?;
    let mut seq = 0;
    let mut buf = Zeroizing::new(vec![0; BLOCK]);
    {
        let mut save = |path: &Path, _: u64| -> Result<()> {
            let relative = path
                .strip_prefix(root)?
                .to_str()
                .context("Invalid path")?
                .replace(std::path::MAIN_SEPARATOR, "/");
            if !allowed(&relative) {
                return Ok(());
            }
            ensure!(path.symlink_metadata()?.is_file(), "Expected regular file");
            let mut file = File::open(path)?;
            put(out, &key, &mut seq, relative.as_bytes())?;
            loop {
                let n = file.read(&mut buf)?;
                put(out, &key, &mut seq, &buf[..n])?;
                if n == 0 {
                    break;
                }
            }
            Ok(())
        };
        save(&root.join("data/archive.sqlite"), 0)?;
        save(&root.join("config.toml"), 0)?;
        visit(&root.join("Logs"), 4, &mut save)?;
    }
    put(out, &key, &mut seq, &[])?;
    out.sync_all()?;
    // Verify the encrypted, flushed bytes before promoting or pruning a backup.
    verify_snapshot(temp.path(), password, &dir)?;
    temp.persist_noclobber(dir.join(format!("archive-{stamp}.msbackup")))?;
    let files = snapshots(&dir)?;
    for (_, file) in files.iter().take(files.len().saturating_sub(keep)) {
        fs::remove_file(file)?;
    }
    Ok(())
}
fn verify_snapshot(path: &Path, password: &str, parent: &Path) -> Result<()> {
    let temp = tempfile::tempdir_in(parent)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(temp.path(), std::fs::Permissions::from_mode(0o700))?;
    }
    let copy = extract(path, password, temp.path())?;
    crate::config::Config::parse(&fs::read_to_string(copy.join("config.toml"))?)?;
    let db = rusqlite::Connection::open_with_flags(
        copy.join("data/archive.sqlite"),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
    )?;
    ensure!(
        db.query_row("PRAGMA integrity_check(1)", [], |row| row
            .get::<_, String>(0))?
            == "ok",
        "Backup integrity check failed"
    );
    db.prepare("SELECT id FROM messages LIMIT 0")?;
    drop(db);
    temp.close()?;
    Ok(())
}
fn extract(source: &Path, password: &str, parent: &Path) -> Result<PathBuf> {
    let mut input = File::open(source)?;
    let mut bytes = [0; 4];
    input.read_exact(&mut bytes)?;
    ensure!(&bytes == MAGIC, "Invalid backup");
    input.read_exact(&mut bytes)?;
    let len = u32::from_le_bytes(bytes) as usize;
    ensure!(len <= 512, "Invalid header");
    let mut header = vec![0; len];
    input.read_exact(&mut header)?;
    let key = vault::verify(std::str::from_utf8(&header)?, password)?
        .context("Wrong password or damaged header")?;
    let dest = tempfile::Builder::new()
        .prefix("Recovered-")
        .tempdir_in(parent)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(dest.path(), fs::Permissions::from_mode(0o700))?;
    }
    let mut seq = 0;
    loop {
        let relative = String::from_utf8(get(&mut input, &key, &mut seq)?)?;
        if relative.is_empty() {
            break;
        }
        ensure!(allowed(&relative), "Invalid path");
        let path = dest.path().join(relative);
        fs::create_dir_all(path.parent().unwrap())?;
        let mut file = File::create_new(path)?;
        loop {
            let block = Zeroizing::new(get(&mut input, &key, &mut seq)?);
            if block.is_empty() {
                break;
            }
            file.write_all(&block)?;
        }
        file.sync_all()?;
    }
    ensure!(
        input.read(&mut [0])? == 0 && dest.path().join("data/archive.sqlite").is_file(),
        "Incomplete or trailing data"
    );
    Ok(dest.keep())
}
pub fn restore() -> Result<()> {
    let file = env::args_os()
        .nth(2)
        .context("Use --restore path-to-backup")?;
    let password = Zeroizing::new(rpassword::prompt_password("Backup password (hidden): ")?);
    let output = extract(Path::new(&file), &password, Path::new("."))?;
    println!(
        "Recovered private files in {}. Review before restoring. Live data unchanged.",
        output.display()
    );
    Ok(())
}

#[derive(Clone, Default, serde::Serialize)]
pub struct Status {
    pub interval: u64,
    pub keep: usize,
    pub last: Option<i64>,
    pub state: &'static str,
}
pub type Shared = std::sync::Arc<std::sync::Mutex<Status>>;
pub fn schedule(db: Db, secrets: &crate::config::Secrets, enabled: Option<bool>) -> Shared {
    let status = Shared::default();
    status.lock().unwrap().state = "Disabled";
    let password = Zeroizing::new(env::var("BACKUP_PASSWORD").unwrap_or_default());
    if enabled == Some(false) {
        return status;
    }
    if password.is_empty() {
        if enabled == Some(true) {
            status.lock().unwrap().state = "Missing backup password";
        }
        return status;
    }
    let number = |k, default| {
        env::var(k)
            .ok()
            .filter(|s| !s.is_empty())
            .map(|s| s.parse::<u64>().unwrap_or(0))
            .unwrap_or(default)
    };
    let hours = number("BACKUP_INTERVAL_HOURS", 24);
    let keep = number("BACKUP_KEEP", 7) as usize;
    if !crate::config::valid_secret(&password)
        || *password == secrets.dashboard
        || secrets.tokens.contains(&password)
        || !(1..=720).contains(&hours)
        || !(1..=100).contains(&keep)
    {
        status.lock().unwrap().state = "Invalid backup settings";
        eprintln!(
            "Backups disabled. Check BACKUP_PASSWORD, BACKUP_INTERVAL_HOURS and BACKUP_KEEP."
        );
        return status;
    }
    *status.lock().unwrap() = Status {
        interval: hours,
        keep,
        last: None,
        state: "Scheduled",
    };
    let shared = status.clone();
    let password = std::sync::Arc::new(password);
    tokio::spawn(async move {
        loop {
            let secret = password.clone();
            let status = shared.clone();
            let result = {
                let _guard = db.activity.read().await;
                // One serialized SQLite connection also owns all protected log writes.
                db.run(move |_| {
                    let stamp = now();
                    let files = snapshots(Path::new("data/backups"))?;
                    let last = files.last().map(|f| f.0);
                    if last.is_none_or(|t| stamp - t >= hours as i64 * 3600) {
                        status.lock().unwrap().state = "Saving";
                        create(Path::new("."), &secret, stamp, keep)?;
                        Ok(Some(stamp))
                    } else {
                        Ok(last)
                    }
                })
                .await
            };
            match result {
                Ok(last) => {
                    let mut s = shared.lock().unwrap();
                    if s.state == "Saving" {
                        crate::history::event("Backup verified", "", "");
                    }
                    s.last = last;
                    s.state = if s.state == "Saving" || s.state == "Verified" {
                        "Verified"
                    } else {
                        "Scheduled"
                    };
                }
                Err(_) => {
                    shared.lock().unwrap().state = "Failed · retry in one minute";
                    crate::history::event("Backup failed", "", "");
                    eprintln!("Backup failed. Check disk space and file permissions.");
                }
            }
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    });
    status
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn snapshot_restore_authentication_and_rotation() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        fs::create_dir(root.join("data"))?;
        fs::create_dir_all(root.join("Logs/g/c"))?;
        fs::write(root.join("Logs/g/c/1.txt.locked"), b"locked")?;
        rusqlite::Connection::open(root.join("data/archive.sqlite"))?.execute_batch(
            "CREATE TABLE messages(id BLOB); INSERT INTO messages VALUES(zeroblob(280000))",
        )?;
        fs::write(
            root.join("config.toml"),
            "port=8787\nretention_days=7\n# private example",
        )?;
        fs::write(root.join(".env"), "never copy")?;
        create(root, "example", 1, 1)?;
        create(root, "example", 2, 1)?;
        let files = snapshots(&root.join("data/backups"))?;
        assert_eq!(files.len(), 1);
        let file = &files[0].1;
        assert_eq!(files[0].0, 2);
        assert!(extract(file, "wrong", root).is_err());
        let dest = extract(file, "example", root)?;
        assert_eq!(
            fs::read(dest.join("data/archive.sqlite"))?,
            fs::read(root.join("data/archive.sqlite"))?
        );
        assert!(!dest.join(".env").exists());
        assert_eq!(fs::read(dest.join("Logs/g/c/1.txt.locked"))?, b"locked");
        fs::write(root.join("data/archive.sqlite"), b"damaged")?;
        assert!(create(root, "example", 3, 1).is_err());
        assert!(file.is_file());
        let mut raw = fs::read(file)?;
        assert!(!raw.windows(15).any(|s| s == b"private example"));
        raw.pop();
        fs::write(file, raw)?;
        assert!(extract(file, "example", root).is_err());
        assert!(!allowed("Logs/../../bad.txt.locked"));
        Ok(())
    }
}
