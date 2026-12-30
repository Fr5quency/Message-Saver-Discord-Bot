mod access;
mod backup;
mod bot;
mod config;
mod dashboard;
mod database;
mod desktop;
mod fleet;
mod insights;
mod logs;
mod names;
mod restart;
mod session;
mod update;
mod vault;
mod viewer;

use anyhow::{Context, Result};
use std::{sync::Arc, time::Duration};
use tokio::{sync::RwLock, task::JoinSet};

#[tokio::main]
async fn main() -> Result<()> {
    match std::env::args().nth(1).as_deref() {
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
    let resume = action.as_deref() == Some("--resume-update");
    let choice = match action.as_deref() {
        Some("--rollback") => Some(access::Mode::Website),
        Some("--logs") => Some(access::Mode::Viewer),
        Some("--resume-update") => None,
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
        .open(".message-saver.lock")?;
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
            access.key = Some(vault::enroll(&mut secrets)?);
        }
        restart::Session::initial(access)
    };
    let access = session.access.clone();
    let automatic = cfg.auto_update;
    let updates = update::Updates::new(automatic);
    if resume && access.unlocked() {
        println!(
            "Message Saver {}V resumed · {mode:?}",
            env!("CARGO_PKG_VERSION")
        );
    }
    let cfg = Arc::new(cfg);
    std::fs::create_dir_all("data").context("Create private data directory")?;
    let db = database::Db::configured("data/archive.sqlite", access.clone(), "Logs".into())?;
    db.cleanup((*cfg).clone()).await?;
    if cfg.archive_all_servers {
        println!("Automatic archiving is ON for all visible server channels. Announce it in each server. Members can use !archive-optout.");
    } else if cfg.channels.is_empty() {
        println!("No server channels enabled.");
    }
    let statuses: bot::Statuses = Arc::new(RwLock::new(session.bots(secrets.tokens.len())));
    if std::env::var("DESKTOP_NOTIFICATIONS").as_deref() == Ok("1") {
        tokio::spawn(desktop::monitor(statuses.clone(), updates.clone()));
    }
    let backups = backup::schedule(db.clone(), &secrets);
    let mut tasks = JoinSet::new();
    if mode.files() {
        tasks.spawn(access.clone().monitor(secrets.terminal, updates.clone()));
    }
    if mode.web() {
        tasks.spawn(dashboard::serve(
            db.clone(),
            cfg.clone(),
            statuses.clone(),
            session::Auth::new(secrets.dashboard, &session.seed),
            backups,
            mode,
            updates.clone(),
        ));
    }
    for (slot, token) in secrets.tokens.into_iter().enumerate() {
        let (db, cfg, statuses) = (db.clone(), cfg.clone(), statuses.clone());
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
    let mut prepared = None;
    let result = tokio::select! {
        plan=updates.watch(access), if update::Prepared::installed()=>{
            prepared=Some(plan);
            Ok(())
        }
        result=tokio::signal::ctrl_c()=>result.map_err(anyhow::Error::from),
        result=tasks.join_next()=>match result {Some(Ok(Err(e)))=>Err(e),Some(Err(e))=>Err(e.into()),_=>Err(anyhow::anyhow!("An essential task stopped"))},
    };
    // Stop new event handlers and dashboard writes, then let accepted operations finish.
    let _drained = db.activity.write().await;
    tasks.shutdown().await;
    result?;
    if let Some(plan) = prepared {
        db.run(|_| Ok(())).await?; // SQLite commit barrier and pending file removals
        let version = plan.version.clone();
        let restart = automatic && !plan.is_rollback();
        let executable = std::env::current_exe()?;
        if restart {
            session.remember(&statuses.read().await)?;
        }
        plan.apply()?;
        if restart {
            return session.launch(&executable, imported);
        }
        if mode.files() {
            println!("Installed {version}V. Start Message Saver again to resume.");
        }
    }
    Ok(())
}
