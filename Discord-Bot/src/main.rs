mod vault;
mod viewer;
mod access;
mod logs;
mod bot;
mod config;
mod dashboard;
mod database;

use anyhow::{Context,Result};
use std::{sync::Arc,time::Duration};
use tokio::{sync::RwLock,task::JoinSet};

#[tokio::main]
async fn main() -> Result<()> {
    let mode = if std::env::args().nth(1).as_deref() == Some("--logs") {
        access::Mode::Viewer
    } else {
        access::Mode::choose()?
    };
    // Both viewer entry points work offline, without loading bot settings or opening SQLite.
    config::load_env()?;
    if mode == access::Mode::Viewer {
        return viewer::browse(&std::env::var("TERMINAL_TOKEN").unwrap_or_default());
    }
    let (cfg,mut secrets)=config::Config::load()?;
    secrets.check(mode)?;
    let mut access=access::Access::new(mode);
    if mode.files() { access.key=Some(vault::enroll(&mut secrets)?); }
    let cfg=Arc::new(cfg);
    std::fs::create_dir_all("data").context("Create private data directory")?;
    let db=database::Db::configured("data/archive.sqlite",access.clone(),"Logs".into())?;
    db.cleanup((*cfg).clone()).await?;
    if cfg.archive_all_servers {
        println!("Automatic archiving is ON for all visible server channels. Announce it in each server. Members can use !archive-optout.");
    } else if cfg.channels.is_empty() { println!("No server channels enabled."); }
    let statuses: bot::Statuses=Arc::new(RwLock::new((1..=secrets.tokens.len()).map(|slot|bot::BotStatus{slot,id:String::new(),name:format!("Bot {slot}"),state:"Starting".into(),saved_this_run:0,errors:0}).collect()));
    let mut tasks=JoinSet::new();
    if mode.files() {
        tasks.spawn(access.monitor(secrets.terminal));
    }
    if mode.web() {
        tasks.spawn(dashboard::serve(db.clone(),cfg.clone(),statuses.clone(),secrets.dashboard,mode));
    }
    for (slot,token) in secrets.tokens.into_iter().enumerate() {
        let (db,cfg,statuses)=(db.clone(),cfg.clone(),statuses.clone());
        tasks.spawn(async move {bot::run(token,slot,db,cfg,statuses).await;Ok(())});
    }
    tasks.spawn(async move {
        let mut interval=tokio::time::interval(Duration::from_secs(60));
        loop { interval.tick().await; db.cleanup((*cfg).clone()).await?; }
        #[allow(unreachable_code)] Ok(())
    });
    // Stop the whole application if any essential task fails, rather than silently lose retention or status.
    let result=tokio::select! {
        result=tokio::signal::ctrl_c()=>result.map_err(anyhow::Error::from),
        result=tasks.join_next()=>match result {Some(Ok(Err(e)))=>Err(e),Some(Err(e))=>Err(e.into()),_=>Err(anyhow::anyhow!("An essential task stopped"))},
    };
    tasks.shutdown().await;
    result
}
