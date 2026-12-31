use crate::{access::Access,config::Config,logs};
use std::path::PathBuf;
use anyhow::{anyhow, Result};
use rusqlite::{params, Connection, Row};
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::{Arc, Mutex}, time::{SystemTime, UNIX_EPOCH}};
use tokio::sync::Semaphore;

#[derive(Clone)]
pub struct Db {
    conn: Arc<Mutex<Connection>>,
    gate: Arc<Semaphore>,
    pub access: Access,
    pub quota:Arc<crate::performance::Quota>,
    pub activity: Arc<tokio::sync::RwLock<()>>,
    root: PathBuf,
    pub changes:tokio::sync::watch::Sender<u64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct MessageRow {
    pub id: String,
    pub guild: String,
    pub channel: String,
    pub author: String,
    pub author_name: String,
    pub bot_name: String,
    pub content: String,
    pub created: i64,
    pub edited: i64,
    pub bot: String,
    pub guild_name: String,
    pub channel_name: String,
    pub attachments:Option<u32>,
    #[serde(skip)] pub slot:usize,
    #[serde(skip)] pub days:u32,
}

#[derive(Clone, Default, Deserialize)]
pub struct Filter {
    #[serde(default)] pub exact:String,
    #[serde(default)] pub files:String,
    #[serde(default)] pub min:u32,
    #[serde(default)] pub max:Option<u32>,
    #[serde(default)] pub q: String,
    #[serde(default)] pub guild: String,
    #[serde(default)] pub channel: String,
    #[serde(default)] pub bot: String,
    #[serde(default)] pub offset: u32,
    #[serde(default)] pub username: String,
    #[serde(default)] pub message: String,
    #[serde(default)] pub author: String,
    #[serde(default)] pub start: i64,
    #[serde(default)] pub end: i64,
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS consent (
 guild TEXT NOT NULL, channel TEXT NOT NULL, author TEXT NOT NULL,
 command_id TEXT NOT NULL, active INTEGER NOT NULL, since INTEGER NOT NULL,
 PRIMARY KEY(guild,channel,author)
);
CREATE TABLE IF NOT EXISTS purged_authors (
 author TEXT PRIMARY KEY, through_time INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS messages (
 id TEXT PRIMARY KEY, guild TEXT NOT NULL, channel TEXT NOT NULL,
 author TEXT NOT NULL, content TEXT NOT NULL, created INTEGER NOT NULL,
 edited INTEGER NOT NULL, bot TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS message_meta(
 id TEXT PRIMARY KEY,slot INTEGER NOT NULL,expires INTEGER NOT NULL,attachments INTEGER,web INTEGER NOT NULL
);
CREATE INDEX IF NOT EXISTS meta_expires ON message_meta(expires);
CREATE TRIGGER IF NOT EXISTS drop_meta AFTER DELETE ON messages BEGIN
 DELETE FROM message_meta WHERE id=OLD.id;
END;
CREATE INDEX IF NOT EXISTS msg_created ON messages(created DESC,id DESC);
CREATE INDEX IF NOT EXISTS msg_author_time ON messages(author,created DESC,id DESC);
CREATE INDEX IF NOT EXISTS msg_bot_time ON messages(bot,created DESC,id DESC);
CREATE INDEX IF NOT EXISTS msg_scope ON messages(guild,channel,author);
CREATE TABLE IF NOT EXISTS server_names(id TEXT PRIMARY KEY,name TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS channel_names(id TEXT PRIMARY KEY,name TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS log_files(id TEXT PRIMARY KEY,guild TEXT,channel TEXT,deleted INTEGER DEFAULT 0);
CREATE TABLE IF NOT EXISTS message_names(
 id TEXT PRIMARY KEY, author_name TEXT NOT NULL, bot_name TEXT NOT NULL
);
CREATE TRIGGER IF NOT EXISTS drop_web_names AFTER DELETE ON messages
 WHEN NOT EXISTS(SELECT 1 FROM log_files WHERE id=OLD.id) BEGIN
 DELETE FROM message_names WHERE id=OLD.id;
END;
CREATE TRIGGER IF NOT EXISTS drop_log_names AFTER DELETE ON log_files
 WHEN NOT EXISTS(SELECT 1 FROM messages WHERE id=OLD.id) BEGIN
 DELETE FROM message_names WHERE id=OLD.id;
END;
CREATE INDEX IF NOT EXISTS queued_logs ON log_files(deleted);
CREATE TRIGGER IF NOT EXISTS remove_log AFTER DELETE ON messages BEGIN
 UPDATE log_files SET deleted=1 WHERE id=OLD.id;
END;
CREATE TABLE IF NOT EXISTS removed (
 id TEXT PRIMARY KEY, created INTEGER NOT NULL
);
";

impl Db {
    #[cfg(test)]
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        Self::configured(path,Access::new(crate::access::Mode::Website),"Logs".into())
    }
    #[cfg(test)]
    pub fn configured(path:impl AsRef<Path>, access:Access, root:PathBuf)->Result<Self> {
        Self::limited(path,access,root,0)
    }
    pub fn limited(path:impl AsRef<Path>, access:Access, root:PathBuf,limit:u64)->Result<Self> {
        let conn = Connection::open(path)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.execute_batch("PRAGMA secure_delete=ON; PRAGMA journal_mode=DELETE;")?;
        conn.execute_batch(SCHEMA)?;
        let quota=Arc::new(crate::performance::Quota::new(limit,&root,&conn)?);
        Ok(Self { quota,changes:tokio::sync::watch::channel(0).0,access, root, conn: Arc::new(Mutex::new(conn)), gate: Arc::new(Semaphore::new(1)), activity: Arc::new(tokio::sync::RwLock::new(())) })
    }

    // One blocking database operation at a time; never perform SQLite I/O on async workers.
    pub async fn run<T, F>(&self, f: F) -> Result<T>
    where T: Send + 'static, F: FnOnce(&mut Connection) -> Result<T> + Send + 'static {
        let permit = self.gate.clone().acquire_owned().await?;
        let conn = self.conn.clone();
        let changes=self.changes.clone();
        let quota=self.quota.clone();
        let root = self.root.clone();
        tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let mut conn = conn.lock().map_err(|_| anyhow!("Database lock poisoned"))?;
            let before=conn.total_changes();
            let result=f(&mut conn)?;
            if conn.total_changes()!=before{changes.send_replace(conn.total_changes());}
            logs::drain(&conn,&root,&quota)?;
            Ok(result)
        }).await?
    }

    pub async fn consent(&self, guild: String, channel: String, author: String, command_id: String, since: i64, active: bool) -> Result<bool> {
        self.run(move |c| {
            let tx = c.transaction()?;
            // Compare canonical snowflakes numerically (length first, lexical second).
            let changed = tx.execute("INSERT INTO consent VALUES(?1,?2,?3,?4,?5,?6)
                ON CONFLICT(guild,channel,author) DO UPDATE SET command_id=excluded.command_id,active=excluded.active,since=excluded.since
                WHERE excluded.since>=consent.since AND (length(excluded.command_id)>length(consent.command_id) OR
                    (length(excluded.command_id)=length(consent.command_id) AND excluded.command_id>consent.command_id))",
                params![guild,channel,author,command_id,active,since])?;
            if !active {
                tx.execute("DELETE FROM messages WHERE guild=?1 AND channel=?2 AND author=?3 AND (?4=1 OR created<=?5)", params![guild,channel,author,changed>0,since])?;
            }
            tx.commit()?;
            Ok(changed > 0)
        }).await
    }

    pub async fn insert(&self, m: MessageRow, cutoff: i64, automatic: bool) -> Result<bool> {
        let access=self.access.clone();
        let root=self.root.clone();
        let quota=self.quota.clone();
        self.run(move |c| {
            let tx=c.transaction()?;
            let text=if access.mode.web() {m.content.as_str()} else {""};
            let saved=tx.execute("INSERT OR IGNORE INTO messages SELECT ?1,?2,?3,?4,?5,?6,?7,?8
            WHERE ?6>=?9 AND COALESCE(
                (SELECT active=1 AND since<?6 AND since>COALESCE(
                    (SELECT through_time FROM purged_authors WHERE author=?4), -1)
                 FROM consent WHERE guild=?2 AND channel=?3 AND author=?4),
                ?10 AND NOT EXISTS(SELECT 1 FROM purged_authors WHERE author=?4)
            )
            AND NOT EXISTS(SELECT 1 FROM removed WHERE id=?1)",
            params![m.id,m.guild,m.channel,m.author,text,m.created,m.edited,m.bot,cutoff,automatic && m.guild!="DM"])? > 0;
            if !saved { return Ok(false); }
            tx.execute("INSERT OR REPLACE INTO message_meta VALUES(?1,?2,?3,?4,?5)",params![m.id,m.slot,m.created+i64::from(m.days)*86400,m.attachments,access.mode.web()])?;
            // Snapshot usernames only after consent, scope and deduplication checks.
            // Keep them until both the database row and any queued log file are gone.
            tx.execute("INSERT INTO message_names(id,author_name,bot_name) VALUES(?1,?2,?3)",
                params![m.id,m.author_name,m.bot_name])?;
            logs::remember(&tx,&root,&m)?;
            if access.mode.files() {
                tx.execute("INSERT INTO log_files(id,guild,channel) VALUES(?1,?2,?3)",params![m.id,m.guild,m.channel])?;
                logs::write(&tx,&root,&m,access.key.as_ref().ok_or_else(||anyhow!("Missing log key"))?,&quota)?;
            } else {quota.check(&tx,0,0)?;}
            tx.commit()?;
            if access.mode.files() && access.show_messages() {
                println!("[{:?} ({}) / {:?} ({})] {}: {:?}",m.guild_name,m.guild,m.channel_name,m.channel,m.author,m.content);
            }
            Ok(true)
        }).await
    }

    #[cfg(test)]
    pub async fn edit(&self, guild:String, channel:String,id:String,content:String,edited:i64)->Result<()>{
        self.edit_message(guild,channel,id,content,edited,None).await
    }
    pub async fn edit_message(&self, guild: String, channel: String, id: String, content: String, edited: i64,attachments:Option<u32>) -> Result<()> {
        let root=self.root.clone();
        let quota=self.quota.clone();
        let key=self.access.key.clone();
        self.run(move |c| {
            let tx=c.transaction()?;
            let changed=tx.execute("UPDATE messages SET content=?4,edited=?5 WHERE guild=?1 AND channel=?2 AND id=?3 AND edited<=?5 AND (content<>'' OR EXISTS(SELECT 1 FROM message_meta WHERE message_meta.id=messages.id AND web=1))",params![guild,channel,id,content,edited])?;
            if let Some(count)=attachments{
                tx.execute("UPDATE message_meta SET attachments=?1 WHERE id=?2 AND EXISTS(SELECT 1 FROM messages WHERE id=?2 AND guild=?3 AND channel=?4 AND edited<=?5)",params![count,id,guild,channel,edited])?;
            }
            if changed>0 { quota.check(&tx,0,0)?; }
            if logs::tracked(&tx,&id)? {
                let mut rows=tx.prepare("SELECT id,guild,channel,author,content,created,edited,bot,'','',
                    COALESCE((SELECT author_name FROM message_names WHERE id=messages.id),''),
                    COALESCE((SELECT bot_name FROM message_names WHERE id=messages.id),''),
                (SELECT attachments FROM message_meta WHERE id=messages.id)
                    FROM messages WHERE guild=?1 AND channel=?2 AND id=?3 AND edited<=?4")?;
                let mut found=rows.query_map(params![guild,channel,id,edited],read_row)?;
                if let Some(row)=found.next() {
                    let mut m=row?;
                    m.content=content;
                    m.edited=edited;
                    if changed==0 {tx.execute("UPDATE messages SET edited=?2 WHERE id=?1",params![id,edited])?;}
                    if let Some(key)=key {
                        logs::write(&tx,&root,&m,&key,&quota)?;
                    } else {
                        // A website-only session cannot re-encrypt an older copy. Remove stale text.
                        tx.execute("UPDATE log_files SET deleted=1 WHERE id=?1",[&id])?;
                    }
                }
            }
            tx.commit()?;
            Ok(())
        }).await
    }

    pub async fn dm_preference(&self, channel:String, author:String)->Result<Option<bool>> {
        use rusqlite::OptionalExtension;
        self.run(move |c| Ok(c.query_row("SELECT active FROM consent WHERE guild='DM' AND channel=?1 AND author=?2",
            params![channel,author],|r|r.get(0)).optional()?)).await
    }

    pub async fn remove(&self, guild: String, channel: String, ids: Vec<String>) -> Result<()> {
        self.run(move |c| {
            let tx = c.transaction()?;
            for id in ids {
                tx.execute("INSERT OR IGNORE INTO removed VALUES(?1,?2)", params![id,now()])?;
                tx.execute("DELETE FROM messages WHERE guild=?1 AND channel=?2 AND id=?3",params![guild,channel,id])?;
            }
            tx.commit()?;
            Ok(())
        }).await
    }

    pub async fn cleanup(&self, cfg: Config) -> Result<()> {
        self.run(move |c| {
            let tx = c.transaction()?;
            let cutoff = now() - i64::from(cfg.retention_days)*86400;
            tx.execute("DELETE FROM messages WHERE created<?1", [cutoff])?;
            tx.execute("DELETE FROM removed WHERE created<?1", [cutoff])?;
            let stamp=now();
            tx.execute("DELETE FROM messages WHERE id IN (SELECT id FROM message_meta WHERE expires<=?1)",[stamp])?;
            for p in &cfg.profiles{
                tx.execute("DELETE FROM messages WHERE created<?1 AND id IN (SELECT id FROM message_meta WHERE slot=?2)",params![stamp-i64::from(p.retention_days)*86400,p.slot])?;
            }
            if !cfg.save_dms {
                tx.execute("DELETE FROM consent WHERE guild='DM' AND active=1",[])?;
            }
            // Automatic mode includes every channel. Retention still applies.
            if cfg.archive_all_servers {
                tx.commit()?;
                return Ok(());
            }
            // Remember opt-outs even if the operator changes modes later.
            let scopes: Vec<(String,String)> = {
                let mut s = tx.prepare("SELECT guild,channel FROM consent WHERE active=1 UNION SELECT guild,channel FROM messages")?;
                let rows = s.query_map([], |r| Ok((r.get(0)?,r.get(1)?)))?;
                rows.collect::<rusqlite::Result<_>>()?
            };
            for (guild,channel) in scopes {
                if guild!="DM" && !cfg.allowed(&guild,&channel) {
                    tx.execute("DELETE FROM messages WHERE guild=?1 AND channel=?2",params![guild,channel])?;
                    tx.execute("DELETE FROM consent WHERE guild=?1 AND channel=?2 AND active=1",params![guild,channel])?;
                }
            }
            tx.commit()?;
            Ok(())
        }).await
    }

    pub async fn purge_author(&self, author: String) -> Result<usize> {
        self.run(move |c| {
            let tx = c.transaction()?;
            let n = tx.execute("DELETE FROM messages WHERE author=?1", [&author])?;
            // Block new automatic inserts even in channels without a consent row.
            let ts = now();
            tx.execute("INSERT OR REPLACE INTO purged_authors VALUES(?1,?2)",params![author,ts])?;
            tx.execute("UPDATE consent SET active=0,since=?2+1 WHERE author=?1",params![author,ts])?;
            tx.commit()?;
            Ok(n)
        }).await
    }

    pub async fn list(&self, f: Filter, limit: u32, cutoff: i64) -> Result<Vec<MessageRow>> {
        self.run(move |c| {
            let mut s = c.prepare("SELECT id,guild,channel,author,content,created,edited,bot,
                COALESCE((SELECT name FROM server_names WHERE id=messages.guild),'Unknown server'),
                COALESCE((SELECT name FROM channel_names WHERE id=messages.channel),'Unknown channel'),
                COALESCE((SELECT author_name FROM message_names WHERE id=messages.id),''),
                COALESCE((SELECT bot_name FROM message_names WHERE id=messages.id),''),
                (SELECT attachments FROM message_meta WHERE id=messages.id)
                FROM messages WHERE (content<>'' OR EXISTS(SELECT 1 FROM message_meta WHERE id=messages.id AND web=1 AND attachments>0)) AND created>=?1 AND (?2='' OR instr(lower(content),lower(?2))>0)
                AND (?3='' OR guild=?3) AND (?4='' OR channel=?4) AND (?5='' OR bot=?5)
                AND (?8='' OR messages.id=?8) AND (?9='' OR instr(','||?9||',',','||author||',')>0)
                AND length(content)>=?13 AND (?14 IS NULL OR length(content)<=?14)
                AND (?15='' OR instr(content,?15)>0)
                AND (?16='' OR EXISTS(SELECT 1 FROM message_meta WHERE id=messages.id AND (attachments>0)=(?16='yes')))
                AND created>=?10 AND (?11=0 OR created<?11)
                AND (?12='' OR instr(lower(COALESCE(
                    NULLIF((SELECT author_name FROM message_names WHERE id=messages.id),''),
                    (SELECT n.author_name FROM messages m JOIN message_names n ON n.id=m.id
                        WHERE m.author=messages.author AND m.created>=?1 AND n.author_name<>'' ORDER BY m.created DESC,m.id DESC LIMIT 1),'')),lower(?12))>0)
                ORDER BY created DESC,id DESC LIMIT ?6 OFFSET ?7")?;
            let rows = s.query_map(params![cutoff,f.q,f.guild,f.channel,f.bot,limit,f.offset,f.message,f.author,f.start,f.end,f.username,f.min,f.max,f.exact,f.files], read_row)?;
            let mut rows = rows.collect::<rusqlite::Result<Vec<_>>>()?;
            crate::names::from_archive(c, &mut rows, cutoff)?;
            Ok(rows)
        }).await
    }

    pub async fn revision(&self)->Result<u64>{
        self.run(|c|Ok(c.total_changes())).await
    }

    pub async fn count(&self, cutoff: i64) -> Result<u64> {
        self.run(move |c| Ok(c.query_row("SELECT COUNT(*) FROM messages WHERE (content<>'' OR EXISTS(SELECT 1 FROM message_meta WHERE id=messages.id AND web=1 AND attachments>0)) AND created>=?1",[cutoff],|r| r.get(0))?)).await
    }
}

fn read_row(r: &Row<'_>) -> rusqlite::Result<MessageRow> {
    Ok(MessageRow { attachments:r.get(12)?,slot:0,days:0,id:r.get(0)?,guild:r.get(1)?,channel:r.get(2)?,author:r.get(3)?,content:r.get(4)?,created:r.get(5)?,edited:r.get(6)?,bot:r.get(7)?,guild_name:r.get(8)?,channel_name:r.get(9)?,author_name:r.get(10)?,bot_name:r.get(11)? })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{config::Channel,access::Mode};
    fn unlocked(mode:Mode)->Access {
        let mut a=Access::new(mode);
        a.key=Some(crate::vault::register("sample-test-secret").unwrap().1);
        a
    }
    fn read_log(db:&Db,path:&Path)->String {
        let data=std::fs::read(path).unwrap();
        assert!(!data.windows(5).any(|w| w==b"hello"));
        String::from_utf8(crate::vault::open(db.access.key.as_ref().unwrap(),"31",&data).unwrap()).unwrap()
    }
    #[tokio::test]
    async fn budget_rejects_growth_without_dropping_saved_messages() -> Result<()> {
        let root = tempfile::tempdir()?;
        let db = Db::limited(":memory:", unlocked(Mode::Both), root.path().into(), 1)?;
        assert!(db.insert(message("100", now()), 0, true).await?);
        let mut large = message("101", now());
        large.content = "x".repeat(600_000);
        assert!(db.insert(large, 0, true).await.is_err());
        assert_eq!(db.count(0).await?, 1);
        assert_eq!(db.quota.status()["blocked"], true);
        assert!(db.insert(message("102", now()), 0, true).await?);
        assert_eq!(db.count(0).await?, 2);
        assert_eq!(db.quota.status()["blocked"], false);
        Ok(())
    }
    fn cfg() -> Config { Config { archive_limit_mb:0, public_dashboard:false,profiles:vec![],backups:None,desktop_notifications:None,terminal_lock_minutes:60,low_disk_mb:512,auto_update:false,save_dms:false,archive_all_servers:false,retention_days:7,port:8787,channels:vec![Channel{guild:"1".into(),channel:"2".into()}] } }
    fn message(id:&str,created:i64) -> MessageRow { MessageRow{slot:1,days:7,attachments:Some(0),id:id.into(),guild:"1".into(),channel:"2".into(),author:"3".into(),author_name:"delta".into(),bot_name:"Recorder".into(),content:"hello".into(),created,edited:created,bot:"4".into(),guild_name:"Server".into(),channel_name:"general".into()} }
    async fn consent(db:&Db,ts:i64,active:bool,id:&str) { db.consent("1".into(),"2".into(),"3".into(),id.into(),ts,active).await.unwrap(); }
    #[tokio::test]
    async fn opt_in_dedup_and_revoke() {
        let db=Db::open(":memory:").unwrap(); let ts=now();
        assert!(!db.insert(message("10",ts),0,false).await.unwrap());
        consent(&db,ts-2,true,"9").await;
        assert!(db.insert(message("10",ts),0,false).await.unwrap());
        assert!(!db.insert(message("10",ts),0,false).await.unwrap());
        assert_eq!(db.count(0).await.unwrap(),1);
        consent(&db,ts+1,false,"11").await;
        assert_eq!(db.count(0).await.unwrap(),0);
        assert!(!db.insert(message("12",ts+2),0,false).await.unwrap());
    }
    #[tokio::test]
    async fn delete_before_insert_and_latest_edit() {
        let db=Db::open(":memory:").unwrap(); let ts=now();
        consent(&db,ts-2,true,"9").await;
        db.remove("1".into(),"2".into(),vec!["10".into()]).await.unwrap();
        assert!(!db.insert(message("10",ts),0,false).await.unwrap());
        assert!(db.insert(message("11",ts),0,false).await.unwrap());
        db.edit("1".into(),"2".into(),"11".into(),"new".into(),ts+2).await.unwrap();
        db.edit("1".into(),"2".into(),"11".into(),"stale".into(),ts+1).await.unwrap();
        let rows=db.list(Filter{q:"new".into(),..Filter::default()},50,0).await.unwrap();
        assert_eq!(rows.len(),1); assert_eq!(rows[0].content,"new");
    }
    #[tokio::test]
    async fn expiry_and_scope_cleanup() {
        let db=Db::open(":memory:").unwrap(); let ts=now();
        consent(&db,ts-9*86400,true,"9").await;
        assert!(db.insert(message("10",ts-8*86400),0,false).await.unwrap());
        assert!(db.insert(message("11",ts),0,false).await.unwrap());
        db.cleanup(cfg()).await.unwrap(); assert_eq!(db.count(0).await.unwrap(),1);
        let mut empty=cfg();empty.channels.clear();db.cleanup(empty).await.unwrap();
        assert_eq!(db.count(0).await.unwrap(),0);
        assert!(!db.insert(message("12",ts+1),0,false).await.unwrap());
    }
    #[tokio::test]
    async fn operator_purge_revokes() {
        let db=Db::open(":memory:").unwrap();let ts=now();
        consent(&db,ts-2,true,"9").await;
        assert!(db.insert(message("10",ts),0,false).await.unwrap());
        assert_eq!(db.purge_author("3".into()).await.unwrap(),1);
        assert!(!db.insert(message("12",ts+2),0,false).await.unwrap());
    }

    #[tokio::test]
    async fn automatic_archive_respects_scope_optouts_deletions_and_retention() {
        let db = Db::open(":memory:").unwrap();
        let ts = now();
        let mut all = cfg();
        all.archive_all_servers = true;
        all.channels.clear();
        let mut second = message("12",ts);
        second.guild = "5".into();
        second.channel = "6".into();
        assert!(db.insert(message("10",ts),0,true).await.unwrap());
        assert!(!db.insert(message("10",ts),0,true).await.unwrap());
        assert!(db.insert(second,0,true).await.unwrap());
        assert!(!db.insert(message("13",ts-8*86400),ts-7*86400,true).await.unwrap());
        assert!(db.insert(message("14",ts-8*86400),0,true).await.unwrap());
        db.cleanup(all.clone()).await.unwrap();
        assert_eq!(db.count(0).await.unwrap(),2);
        consent(&db,ts+1,false,"15").await;
        assert_eq!(db.count(0).await.unwrap(),1);
        assert!(!db.insert(message("16",ts+2),0,true).await.unwrap());
        db.remove("5".into(),"6".into(),vec!["12".into()]).await.unwrap();
        assert_eq!(db.count(0).await.unwrap(),0);
        all.archive_all_servers=false;
        db.cleanup(all).await.unwrap();
        assert!(!db.insert(message("17",ts+3),0,true).await.unwrap());
        consent(&db,ts+4,true,"18").await;
        assert!(db.insert(message("19",ts+5),0,true).await.unwrap());
    }

    #[tokio::test]
    async fn dashboard_purge_blocks_automatic_saving_across_servers() {
        let db = Db::open(":memory:").unwrap();
        assert!(db.insert(message("20",now()),0,true).await.unwrap());
        assert_eq!(db.purge_author("3".into()).await.unwrap(),1);
        let ts = now();
        assert!(!db.insert(message("21",ts+1),0,true).await.unwrap());
        consent(&db,ts+2,true,"22").await;
        assert!(db.insert(message("23",ts+3),0,true).await.unwrap());
        let mut other = message("24",ts+3);
        other.guild = "5".into();
        other.channel = "6".into();
        assert!(!db.insert(other,0,true).await.unwrap());
    }

    #[tokio::test]
    async fn terminal_index_and_file_lifecycle() {
        let tmp=tempfile::tempdir().unwrap();
        let root=tmp.path().join("Logs");
        let db=Db::configured(":memory:",unlocked(Mode::Terminal),root.clone()).unwrap();
        let ts=now();
        assert!(db.insert(message("31",ts),0,true).await.unwrap());
        let file=root.join("Server (1)/general (2)/delta (31).txt.locked");
        assert!(read_log(&db,&file).contains("hello"));
        db.edit("1".into(),"2".into(),"31".into(),"updated".into(),ts+1).await.unwrap();
        assert!(read_log(&db,&file).contains("updated"));
        assert_eq!(db.count(0).await.unwrap(),0);
        let mut renamed=message("32",ts);
        renamed.guild_name="New".into();
        renamed.channel_name="chat".into();
        db.insert(renamed,0,true).await.unwrap();
        let moved=root.join("New (1)/chat (2)");
        assert!(moved.join("delta (31).txt.locked").exists() && !file.exists());
        consent(&db,ts+2,false,"33").await;
        assert!(!moved.join("delta (31).txt.locked").exists() && !moved.join("delta (32).txt.locked").exists());
    }
    #[tokio::test]
    async fn direct_messages_need_consent_even_in_both_mode() {
        let tmp=tempfile::tempdir().unwrap();
        let db=Db::configured(":memory:",unlocked(Mode::Both),tmp.path().into()).unwrap();
        let ts=now();
        let mut m=message("40",ts);
        m.guild="DM".into();
        m.guild_name="Direct Messages".into();
        assert!(!db.insert(m.clone(),0,true).await.unwrap());
        db.consent("DM".into(),"2".into(),"3".into(),"39".into(),ts-2,true).await.unwrap();
        assert!(db.insert(m,0,false).await.unwrap());
        let path=tmp.path().join("Direct Messages/general (2)/delta (40).txt.locked");
        assert!(path.exists());
        let rows=db.list(Filter::default(),50,0).await.unwrap();
        assert_eq!(rows[0].channel_name,"general");
        assert_eq!(rows[0].content,"hello");
        db.purge_author("3".into()).await.unwrap();
        assert!(!path.exists());
    }

    #[tokio::test]
    async fn old_and_named_logs_survive_reopen_edit_and_purge() {
        let tmp=tempfile::tempdir().unwrap();
        let root=tmp.path().join("Logs");
        let path=tmp.path().join("archive.sqlite");
        let access=unlocked(Mode::Both);
        let ts=now();
        let legacy=root.join("Server (ID 1)/general (ID 2)");
        std::fs::create_dir_all(&legacy).unwrap();
        // Simulate the old index, which had no name record for message 31.
        {
            let db=Db::configured(&path,access.clone(),root.clone()).unwrap();
            db.run(move |conn| {
                conn.execute("INSERT INTO messages VALUES('31','1','2','3','old',?1,?1,'4')",[ts])?;
                conn.execute("INSERT INTO server_names VALUES('1','Server')",[])?;
                conn.execute("INSERT INTO channel_names VALUES('2','general')",[])?;
                conn.execute("INSERT INTO log_files(id,guild,channel) VALUES('31','1','2')",[])?;
                Ok(())
            }).await.unwrap();
            db.edit("1".into(),"2".into(),"31".into(),"before".into(),ts+1).await.unwrap();
            assert!(read_log(&db,&legacy.join("31.txt.locked")).contains("before"));
        }
        let db=Db::configured(&path,access,root.clone()).unwrap();
        assert!(db.insert(message("32",ts+2),0,true).await.unwrap());
        let mut renamed=message("33",ts+3);
        renamed.author_name="new.name".into();
        renamed.bot_name="SecondBot".into();
        assert!(db.insert(renamed,0,true).await.unwrap());
        let folder=root.join("Server (1)/general (2)");
        assert!(folder.join("delta (32).txt.locked").exists());
        assert!(folder.join("new.name (33).txt.locked").exists());
        assert!(!legacy.exists());
        db.edit("1".into(),"2".into(),"31".into(),"after".into(),ts+4).await.unwrap();
        assert!(read_log(&db,&folder.join("31.txt.locked")).contains("after"));
        let rows=db.list(Filter::default(),50,0).await.unwrap();
        assert_eq!(rows[0].author_name,"new.name");
        assert_eq!(rows[0].bot_name,"SecondBot");
        assert_eq!(rows[1].author_name,"delta");
        assert_eq!(rows[1].bot_name,"Recorder");
        assert_eq!(rows[2].author_name,"new.name");
        assert_eq!(rows[2].bot_name,"SecondBot");
        let filtered=db.list(Filter {q:"after".into(),..Default::default()},1,0).await.unwrap();
        assert_eq!(filtered[0].author_name,"new.name");
        assert_eq!(filtered[0].bot_name,"SecondBot");
        // Reading an inferred name must not change the legacy file path.
        db.edit("1".into(),"2".into(),"31".into(),"still readable".into(),ts+5).await.unwrap();
        assert!(read_log(&db,&folder.join("31.txt.locked")).contains("still readable"));
        assert_eq!(db.purge_author("3".into()).await.unwrap(),3);
        assert_eq!(std::fs::read_dir(folder).unwrap().count(),0);
        assert_eq!(db.run(|c| Ok(c.query_row("SELECT COUNT(*) FROM message_names",[],|r|r.get::<_,i64>(0))?)).await.unwrap(),0);
    }

    #[tokio::test]
    async fn website_names_follow_consent_and_removal() {
        let db=Db::open(":memory:").unwrap();
        let ts=now();
        assert!(!db.insert(message("80",ts),0,false).await.unwrap());
        assert!(db.insert(message("81",ts),0,true).await.unwrap());
        assert_eq!(db.list(Filter::default(),1,0).await.unwrap()[0].author_name,"delta");
        db.remove("1".into(),"2".into(),vec!["81".into()]).await.unwrap();
        assert_eq!(db.run(|c| Ok(c.query_row("SELECT COUNT(*) FROM message_names",[],|r|r.get::<_,i64>(0))?)).await.unwrap(),0);
    }

    #[tokio::test]
    async fn combined_search_and_revision(){
        let db=Db::open(":memory:").unwrap();
        let before=db.revision().await.unwrap();
        assert!(db.insert(message("85",100),0,true).await.unwrap());
        assert!(db.revision().await.unwrap()>before);
        let mut f=Filter{message:"85".into(),username:"DEL".into(),author:"3".into(),start:100,end:101,..Default::default()};
        assert_eq!(db.list(f.clone(),50,0).await.unwrap().len(),1);
        f.end=100;assert!(db.list(f.clone(),50,0).await.unwrap().is_empty());
        f.end=0;f.username="nickname".into();assert!(db.list(f,50,0).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn advanced_search_and_expiry()->Result<()>{
        let db=Db::open(":memory:")?;
        let mut rx=db.changes.subscribe();
        let mut m=message("42",now()-2*86400);
        m.attachments=Some(2);
        m.content="Hello world".into();
        m.days=1;
        assert!(db.insert(m,0,true).await?);
        assert!(rx.has_changed()?);
        rx.borrow_and_update();
        let mut f=Filter{exact:"Hello w".into(),author:"33,3".into(),min:11,max:Some(11),files:"yes".into(),..Default::default()};
        assert_eq!(db.list(f.clone(),10,0).await?[0].attachments,Some(2));
        f.author="33".into();assert!(db.list(f.clone(),10,0).await?.is_empty());
        f.author.clear();f.files="no".into();assert!(db.list(f,10,0).await?.is_empty());
        assert!(!rx.has_changed()?);
        db.cleanup(cfg()).await?;
        assert_eq!(db.count(0).await?,0);
        assert!(rx.has_changed()?);
        Ok(())
    }
}
