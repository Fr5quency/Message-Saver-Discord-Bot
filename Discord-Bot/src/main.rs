mod access;
mod backup;
mod bot;
mod config;
mod dashboard;
mod database;
mod desktop;
mod fleet;
mod history;
mod insights;
mod logs;
mod names;
mod performance;
mod push;
mod recovery;
mod remote;
mod restart;
mod session;
mod startup;
mod supervisor;
mod update;
mod vault;
mod viewer;

use anyhow::{Context, Result};
use std::{sync::Arc, time::Duration};
use tokio::{sync::RwLock, task::JoinSet};

#[tokio::main]
async fn main() -> Result<()> {
    if std::env::args().nth(1).as_deref() == Some("--startup") {
        std::env::set_current_dir(
            std::env::current_exe()?
                .parent()
                .context("Missing install folder")?,
        )?;
    }
    match std::env::args().nth(1).as_deref() {
        Some("--enable-startup") => return startup::configure(true),
        Some("--disable-startup") => return startup::configure(false),
        Some("--new-2fa") => {
            session::generate();
            return Ok(());
        }
        Some("--restore") => return backup::restore(),
        Some("--version") => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Some("--check-update-settings") => {
            config::load_env()?;
            config::Config::settings()?;
            return Ok(());
        }
        _ => {}
    }
    let action = std::env::args().nth(1);
    let worker = action.as_deref() == Some("--worker");
    let resume = worker || action.as_deref() == Some("--resume-update");
    let choice = match action.as_deref() {
        Some("--rollback") => Some(access::Mode::Website),
        Some("--logs") => Some(access::Mode::Viewer),
        Some("--startup") => Some(startup::mode()?),
        Some("--resume-update" | "--worker") => None,
        _ => Some(access::Mode::choose()?),
    };
    let imported = config::load_env()?;
    if choice == Some(access::Mode::Viewer) {
        return viewer::browse(&std::env::var("TERMINAL_TOKEN").unwrap_or_default());
    }
    let (cfg, mut secrets) = config::Config::load()?;
    let instance = std::fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(if worker {
            ".message-saver.worker.lock"
        } else {
            ".message-saver.lock"
        })?;
    // On Windows a newly spawned process can begin before its parent exits.
    // The handoff pipe is consumed before any bot starts or dashboard binds.
    let resumed = if resume {
        Some(restart::Session::read(&secrets.terminal)?)
    } else {
        None
    };
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        match instance.try_lock() {
            Ok(()) => break,
            Err(std::fs::TryLockError::WouldBlock)
                if resume && std::time::Instant::now() < deadline =>
            {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Err(e) => {
                return Err(e).context(
                    "Another bot session is running in this folder. Use one session for all bot tokens."
                );
            }
        }
    }
    if action.as_deref() == Some("--rollback") {
        return update::rollback().await;
    }
    let mode = choice
        .or_else(|| resumed.as_ref().map(|s| s.access.mode))
        .context("Missing restart mode")?;
    secrets.check(mode)?;
    let mut session = if let Some(session) = resumed {
        session
    } else {
        let mut access = access::Access::new(mode);
        if mode.files() {
            let (key, reminder) = vault::enroll(&mut secrets)?;
            access.key = Some(key);
            access.reminder = Some(reminder);
        }
        restart::Session::initial(access)
    };
    if !worker {
        return supervisor::run(session, imported).await;
    }
    let dir = supervisor::worker_dir()?;
    let deadline = session.access.lock_at();
    session.access.window = Duration::from_secs(cfg.terminal_lock_minutes * 60);
    session.access.resume_lock(deadline);
    let access = session.access.clone();
    let automatic = cfg.auto_update;
    let updates = update::Updates::new(automatic);
    if dir.join("resumed").exists() && access.unlocked() {
        println!(
            "Message Saver {}V resumed · {mode:?}",
            env!("CARGO_PKG_VERSION")
        );
    }
    let cfg = Arc::new(cfg);
    std::fs::create_dir_all("data").context("Create private data directory")?;
    let db = database::Db::limited(
        "data/archive.sqlite",
        access.clone(),
        "Logs".into(),
        cfg.archive_limit_mb,
    )?;
    let listener = if mode.web() {
        Some(tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, cfg.port)).await?)
    } else {
        None
    };
    if dir.join("trial").exists() {
        db.run(|c| {
            let ok = c.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))?;
            anyhow::ensure!(ok == "ok", "Database check failed");
            Ok(())
        })
        .await?;
    }
    if dir.join("probe").exists() {
        std::fs::write(dir.join("ready"), b"")?;
        return Ok(());
    }
    db.cleanup((*cfg).clone()).await?;
    startup::remember(mode)?;
    push::start();
    push::version();
    history::started();
    if cfg.archive_all_servers {
        println!("Automatic archiving is ON for all visible server channels. Announce it in each server. Members can use !archive-optout.");
    } else if cfg.channels.is_empty() {
        println!("No server channels enabled.");
    }
    let statuses: bot::Statuses = Arc::new(RwLock::new(session.bots(secrets.tokens.len())));
    if cfg
        .desktop_notifications
        .unwrap_or_else(|| std::env::var("DESKTOP_NOTIFICATIONS").as_deref() == Ok("1"))
    {
        tokio::spawn(desktop::monitor(statuses.clone(), updates.clone()));
    }
    let backups = backup::schedule(db.clone(), &secrets, cfg.backups);
    tokio::spawn(performance::monitor(db.clone(), statuses.clone()));
    tokio::spawn(history::monitor(statuses.clone(), cfg.low_disk_mb));
    if secrets.tokens.contains(&secrets.dashboard) {
        secrets.dashboard.clear();
    }
    let recovery = Arc::new(recovery::Recovery::new(
        session::Auth::new(secrets.dashboard, &session.seed)
            .persistent(std::path::Path::new("data")),
    ));
    let mut tasks = JoinSet::new();
    if mode.files() {
        tasks.spawn(
            access
                .clone()
                .monitor(secrets.terminal, updates.clone(), recovery.clone()),
        );
    }
    if let Some(listener) = listener {
        tasks.spawn(dashboard::serve(
            listener,
            db.clone(),
            cfg.clone(),
            statuses.clone(),
            recovery.clone(),
            backups,
            mode,
            updates.clone(),
        ));
    }
    for (slot, token) in secrets.tokens.into_iter().enumerate() {
        let (db, cfg, statuses) = (
            db.clone(),
            Arc::new(cfg.for_slot(slot + 1)),
            statuses.clone(),
        );
        tasks.spawn(async move {
            bot::run(token, slot, db, cfg, statuses).await;
            Ok(())
        });
    }
    let cleaner = db.clone();
    tasks.spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        loop {
            interval.tick().await;
            cleaner.cleanup((*cfg).clone()).await?;
        }
        #[allow(unreachable_code)]
        Ok(())
    });
    // Stop the whole application if any essential task fails, rather than silently lose retention or status.
    std::fs::write(dir.join("ready"), b"")?;
    let mut prepared = None;
    let result = tokio::select! {
        plan=updates.watch(access), if update::Prepared::installed()=>{
            prepared=Some(plan);
            Ok(())
        }
        _=supervisor::stop(&dir)=>Ok(()),
        result=tokio::signal::ctrl_c()=>result.map_err(anyhow::Error::from),
        result=tasks.join_next()=>match result {Some(Ok(Err(e)))=>Err(e),Some(Err(e))=>Err(e.into()),_=>Err(anyhow::anyhow!("An essential task stopped"))},
    };
    // Stop new event handlers and dashboard writes, then let accepted operations finish.
    let _drained = db.activity.write().await;
    tasks.shutdown().await;
    recovery.close().await;
    result?;
    if let Some(plan) = prepared {
        db.run(|_| Ok(())).await?; // SQLite commit barrier and pending file removals
        let version = plan.version.clone();
        let restart = automatic && !plan.is_rollback();
        session.remember(&statuses.read().await)?;
        if plan.is_rollback() {
            plan.apply()?;
            history::event("Manual rollback", &version, "");
        } else {
            let state = supervisor::Switch {
                version: version.clone(),
                notes: updates.notes(),
                restart,
                deadline: session.access.lock_at(),
                stopped: session.stopped,
            };
            std::fs::write(dir.join("request"), serde_json::to_vec(&state)?)?;
            if let Err(e) = plan.guarded(&dir) {
                history::event("Update failed", &version, &state.notes);
                return Err(e);
            }
            std::fs::write(dir.join("swapped"), b"")?;
            return Ok(());
        }
        if mode.files() {
            println!("Installed {version}V. Start Message Saver again to resume.");
        }
    }
    Ok(())
}
