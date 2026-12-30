use crate::{
    backup::visit,
    database::{now, Db},
};
use anyhow::Result;
use serde_json::{json, Value};
use std::path::Path;

#[cfg(unix)]
pub fn free() -> Option<u64> {
    let mut stat = std::mem::MaybeUninit::<libc::statvfs>::uninit();
    // SAFETY: statvfs initializes the out parameter on success.
    let stat = unsafe {
        if libc::statvfs(c".".as_ptr(), stat.as_mut_ptr()) != 0 {
            return None;
        }
        stat.assume_init()
    };
    (stat.f_bavail as u128 * stat.f_frsize as u128)
        .try_into()
        .ok()
}
#[cfg(windows)]
pub fn free() -> Option<u64> {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetDiskFreeSpaceExW(
            dir: *const u16,
            available: *mut u64,
            total: *mut u64,
            free: *mut u64,
        ) -> i32;
    }
    let mut n = 0;
    // NULL selects the current directory, the other two outputs are optional.
    let ok = unsafe {
        GetDiskFreeSpaceExW(
            std::ptr::null(),
            &mut n,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    (ok != 0).then_some(n)
}
fn size(path: &str) -> Result<u64> {
    let mut sum = 0;
    visit(Path::new(path), 4, &mut |_, len| {
        sum += len;
        Ok(())
    })?;
    Ok(sum)
}
pub async fn report(db: &Db, cutoff: i64) -> Result<Value> {
    let (hour,day,server,channel,count)=db.run(move |c|{
        let series=|field:&str,start:i64,order:&str| -> Result<Vec<(String,u64)>> {
            // All expressions and ordering are fixed below.
            let mut stmt=c.prepare(&format!("SELECT {field},COUNT(*) FROM messages m WHERE (content<>'' OR EXISTS(SELECT 1 FROM message_meta WHERE id=m.id AND web=1 AND attachments>0)) AND created>=?1 GROUP BY 1 ORDER BY {order}"))?;
            let rows=stmt.query_map([start],|r|Ok((r.get(0)?,r.get(1)?)))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        };
        let hour=series("strftime('%Y-%m-%d %H:00',created,'unixepoch')",cutoff.max((now()/3600-23)*3600),"1")?;
        let day=series("date(created,'unixepoch')",cutoff,"1")?;
        let server=series("COALESCE((SELECT name FROM server_names WHERE id=m.guild),'Server')||' · '||guild",cutoff,"2 DESC,1")?;
        let channel=series("COALESCE((SELECT name FROM channel_names WHERE id=m.channel),'Channel')||' · '||channel",cutoff,"2 DESC,1")?;
        let count:u64=c.query_row("SELECT count(*) FROM messages",[],|r|r.get(0))?;
        Ok((hour,day,server,channel,count))
    }).await?;
    tokio::task::spawn_blocking(move ||{
        let database=size("data/archive.sqlite")?;
        let mut by_server=std::collections::BTreeMap::<String,u64>::new();
        let mut logs=0;
        visit(Path::new("Logs"),4,&mut |path,len|{
            logs+=len;
            let server=path.components().nth(1).unwrap().as_os_str().to_string_lossy().into_owned();
            *by_server.entry(server).or_default()+=len;
            Ok(())
        })?;
        let backups=size("data/backups")?;
        let available=free();
        let estimate=available.and_then(|n|Some(n / (database+logs).checked_div(count)?.max(1)));
        Ok(json!({"log_sizes":by_server,"hour":hour,"day":day,"server":server,"channel":channel,"database":database,"logs":logs,"backups":backups,"available":available,"estimate":estimate}))
    }).await?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn chart_scope() -> Result<()> {
        let db = Db::open(":memory:")?;
        db.run(|c|{c.execute("INSERT INTO messages VALUES ('1','2','3','4','text',?1,0,'5'),('2','2','3','4','',?1,0,'5'),('3','2','3','4','expired',0,0,'5')",[now()])?; Ok(())}).await?;
        let r = report(&db, now() - 3600).await?;
        for key in ["hour", "day", "server", "channel"] {
            assert_eq!(r[key][0][1], 1);
        }
        assert!(r["available"].is_number());
        Ok(())
    }
}
