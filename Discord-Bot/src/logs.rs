use crate::{config::valid_id, database::MessageRow};
use anyhow::{ensure, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

// Windows forbids a literal colon. Retain Unicode names and a stable ID suffix.
fn component(name: &str, id: &str) -> String {
    let mut clean = String::new();
    for ch in name.chars().take(42) {
        if ch.is_control() || r#"<>:"/\|?*"#.contains(ch) {
            clean.push('_')
        } else {
            clean.push(ch)
        }
    }
    let clean = clean.trim_matches(' ');
    format!(
        "{} ({})",
        if clean.is_empty() { "Unknown" } else { clean },
        id
    )
}
pub fn checked_dir(path: &Path) -> Result<()> {
    if let Ok(meta) = fs::symlink_metadata(path) {
        ensure!(
            meta.is_dir() && !meta.file_type().is_symlink(),
            "Unsafe log folder"
        );
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            ensure!(
                meta.file_attributes() & 0x400 == 0,
                "Log folder cannot be a junction"
            );
        }
    }
    Ok(())
}
// 2.2.2V folders used a literal "ID " prefix. Resolve each level independently
// so an untouched legacy channel still works after its server directory is renamed.
fn folder_label(name: &str, id: &str) -> String {
    // Match the original trimming order so earlier paths resolve exactly.
    let short: String = name.chars().take(42).collect();
    component(short.trim_matches([' ', '.']), id)
}
fn existing(parent: &Path, name: &str, id: &str) -> Result<PathBuf> {
    let current = parent.join(folder_label(name, id));
    checked_dir(&current)?;
    if current.try_exists()? {
        return Ok(current);
    }
    let legacy = parent.join(folder_label(name, &format!("ID {id}")));
    checked_dir(&legacy)?;
    if legacy.try_exists()? {
        Ok(legacy)
    } else {
        Ok(current)
    }
}
fn folder(root: &Path, g: &str, c: &str, gn: &str, cn: &str) -> Result<PathBuf> {
    ensure!(
        (valid_id(g) || g == "DM") && valid_id(c),
        "Invalid location"
    );
    checked_dir(root)?;
    let server = if g == "DM" {
        root.join("Direct Messages")
    } else {
        existing(root, gn, g)?
    };
    checked_dir(&server)?;
    existing(&server, cn, c)
}
pub fn names(db: &Connection, g: &str, c: &str) -> Result<(String, String)> {
    Ok(db.query_row(
        "SELECT COALESCE((SELECT name FROM server_names WHERE id=?1),'Unknown server'),
        COALESCE((SELECT name FROM channel_names WHERE id=?2),'Unknown channel')",
        params![g, c],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}
fn rename(old: &Path, new: &Path) -> Result<()> {
    if old != new && old.try_exists()? {
        checked_dir(old)?;
        checked_dir(new)?;
        if !new.try_exists()?
            || old
                .to_string_lossy()
                .eq_ignore_ascii_case(&new.to_string_lossy())
        {
            fs::rename(old, new)?;
        } else {
            anyhow::bail!("Conflicting archive folders");
        }
    }
    Ok(())
}
pub fn remember(db: &Connection, root: &Path, m: &MessageRow) -> Result<()> {
    let (g, c) = (&m.guild, &m.channel);
    let (old_g, old_c) = names(db, g, c)?;
    let gn = if m.guild_name.is_empty() {
        &old_g
    } else {
        &m.guild_name
    };
    let cn = if m.channel_name.is_empty() {
        &old_c
    } else {
        &m.channel_name
    };
    let previous = folder(root, g, c, &old_g, &old_c)?;
    let server = if g == "DM" {
        root.join("Direct Messages")
    } else {
        root.join(folder_label(gn, g))
    };
    checked_dir(&server)?;
    rename(previous.parent().unwrap(), &server)?;
    rename(
        &server.join(previous.file_name().unwrap()),
        &server.join(folder_label(cn, c)),
    )?;
    if gn != &old_g {
        db.execute(
            "INSERT OR REPLACE INTO server_names VALUES(?1,?2)",
            params![g, gn],
        )?;
    }
    if cn != &old_c {
        db.execute(
            "INSERT OR REPLACE INTO channel_names VALUES(?1,?2)",
            params![c, cn],
        )?;
    }
    Ok(())
}
fn file(db: &Connection, root: &Path, g: &str, c: &str, id: &str) -> Result<PathBuf> {
    ensure!(valid_id(id), "Invalid message ID");
    let (gn, cn) = names(db, g, c)?;
    let author: Option<String> = db
        .query_row(
            "SELECT author_name FROM message_names WHERE id=?1",
            [id],
            |r| r.get(0),
        )
        .optional()?;
    let stem = match author {
        Some(name) if !name.is_empty() => component(&name, id),
        _ => id.to_owned(), // older logs have no username snapshot
    };
    Ok(folder(root, g, c, &gn, &cn)?.join(format!("{stem}.txt.locked")))
}
pub fn write(
    db: &Connection,
    root: &Path,
    m: &MessageRow,
    key: &crate::vault::Key,
    quota: &crate::performance::Quota,
) -> Result<()> {
    let path = file(db, root, &m.guild, &m.channel, &m.id)?;
    let parent = path.parent().unwrap();
    fs::create_dir_all(parent)?;
    let mut tmp = tempfile::NamedTempFile::new_in(parent)?;
    let plain = format!(
        "Message ID: {}\nAuthor ID: {}\nBot ID: {}\nSent (Unix): {}\nEdited (Unix): {}\nAttachments: {}\n\n{}",
        m.id, m.author, m.bot, m.created, m.edited, m.attachments.map(|n|n.to_string()).unwrap_or_else(||"unknown".into()),m.content
    );
    tmp.write_all(&crate::vault::seal(key, &m.id, plain.as_bytes())?)?;
    tmp.flush()?;
    let old = path.metadata().map(|m| m.len()).unwrap_or(0);
    let len = tmp.as_file().metadata()?.len();
    quota.check(db, old, len)?;
    tmp.persist(path)?;
    quota.replace(old, len);
    Ok(())
}
pub fn tracked(db: &Connection, id: &str) -> Result<bool> {
    Ok(db
        .query_row("SELECT 1 FROM log_files WHERE id=?1", [id], |_| Ok(()))
        .optional()?
        .is_some())
}
// A delete trigger queues all removals including retention, purge and opt-out.
// Failed unlinks stay queued for another attempt after a restart.
pub fn drain(db: &Connection, root: &Path, quota: &crate::performance::Quota) -> Result<()> {
    let mut stmt = db.prepare("SELECT id,guild,channel FROM log_files WHERE deleted=1")?;
    let mut cursor = stmt.query([])?;
    let mut failed = false;
    while let Some(row) = cursor.next()? {
        let (id, g, c): (String, String, String) = (row.get(0)?, row.get(1)?, row.get(2)?);
        let path = file(db, root, &g, &c, &id)?;
        let old = path.metadata().map(|m| m.len()).unwrap_or(0);
        if let Err(e) = fs::remove_file(path) {
            if e.kind() != std::io::ErrorKind::NotFound {
                failed = true;
                continue;
            }
        }
        quota.replace(old, 0);
        db.execute("DELETE FROM log_files WHERE id=?1", [id])?;
    }
    ensure!(!failed, "Some message files could not be removed");
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn safe_folder_labels() {
        assert_eq!(component("Café", "8"), "Café (8)");
        assert_eq!(component(".delta.", "91"), ".delta. (91)");
        assert_eq!(folder_label("...channel.", "2"), "channel (2)");
        let s = component("../bad:name\\x", "1");
        assert!(!s.contains(['/', ':', '\\']));
        assert!(folder(Path::new("Logs"), "7", "../a", "x", "y").is_err());
    }
}
