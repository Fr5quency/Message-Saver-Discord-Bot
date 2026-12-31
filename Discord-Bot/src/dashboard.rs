#[path = "dashboard_extra.rs"]
mod extra;
use crate::session::{Auth, Grant};
use crate::{
    bot::Statuses,
    config::{valid_id, Config},
    database::{now, Db, Filter},
};
use anyhow::Result;
use axum::{
    extract::{Query, Request, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use serde::Deserialize;
use serde_json::json;
use std::{future::IntoFuture, sync::Arc};

#[derive(Clone)]
struct App {
    db: Db,
    cfg: Arc<Config>,
    statuses: Statuses,
    auth: Arc<Auth>,
    recovery: Arc<crate::recovery::Recovery>,
    remote: crate::remote::Remote,
    backups: crate::backup::Shared,
    updates: crate::update::Updates,
}
type ApiResult = std::result::Result<Response, (StatusCode, &'static str)>;
fn internal(_: anyhow::Error) -> (StatusCode, &'static str) {
    eprintln!("Dashboard database operation failed");
    (
        StatusCode::INTERNAL_SERVER_ERROR,
        "Database operation failed",
    )
}
fn cutoff(a: &App) -> i64 {
    now() - i64::from(a.cfg.retention_days) * 86400
}
fn validate(f: &Filter) -> std::result::Result<(), (StatusCode, &'static str)> {
    if f.q.len() > 256
        || f.username.len() > 128
        || f.start < 0
        || f.end < 0
        || (f.end > 0 && f.end <= f.start)
        || f.offset > 100_000
        || (f.guild != "DM" && !f.guild.is_empty() && !valid_id(&f.guild))
        || f.exact.len() > 256
        || !matches!(f.files.as_str(), "" | "yes" | "no")
        || f.max.is_some_and(|n| n < f.min)
        || (!f.author.is_empty()
            && (f.author.split(',').count() > 50 || f.author.split(',').any(|id| !valid_id(id))))
        || [&f.channel, &f.bot, &f.message]
            .iter()
            .any(|s| !s.is_empty() && !valid_id(s))
    {
        return Err((StatusCode::BAD_REQUEST, "Invalid search filter"));
    }
    Ok(())
}
async fn login_options(State(a): State<App>) -> Json<serde_json::Value> {
    Json(json!({"authenticator":a.remote.auth.factor()=="On"}))
}
#[derive(Deserialize)]
struct Proof {
    action: String,
    #[serde(default)]
    id: String,
    #[serde(default)]
    code: String,
}
async fn recover(State(a): State<App>, headers: HeaderMap, Json(proof): Json<Proof>) -> ApiResult {
    use crate::recovery::Failure;
    let blocked = (StatusCode::FORBIDDEN, "Local recovery only");
    if a.remote.scope(&headers, a.cfg.port) != Some(false)
        || !headers.contains_key(header::ORIGIN)
        || !headers.get("x-ms-recovery").is_some_and(|v| v == "1")
    {
        return Err(blocked);
    }
    let secret = a.auth.local_reminder().ok_or(blocked)?;
    let terminal = a.db.access.mode == crate::access::Mode::Both
        && crate::recovery::interactive()
        && a.statuses
            .read()
            .await
            .iter()
            .any(|b| b.state == "Connected");
    let locked = !a.db.access.unlocked();
    let limited = (StatusCode::TOO_MANY_REQUESTS, "Try again later");
    let result = match proof.action.as_str() {
        "options" => {
            let enabled = a.remote.auth.factor() == "On";
            let info = json!({"terminal": terminal, "locked": locked, "authenticator": enabled});
            return Ok(Json(info).into_response());
        }
        "request" if terminal => {
            let id = a.recovery.request(locked).map_err(|_| limited)?;
            return Ok(Json(json!({"id": id, "locked": locked})).into_response());
        }
        "terminal" if terminal => a.recovery.redeem(&proof.id, &proof.code, locked),
        "authenticator" if a.remote.auth.factor() == "On" => a.recovery.authenticate(&proof.code),
        _ => return Err(blocked),
    };
    result.map_err(|e| match e {
        Failure::Limited => limited,
        Failure::Invalid => (StatusCode::UNAUTHORIZED, "Invalid or expired code"),
    })?;
    let grant = a
        .auth
        .login(secret, &headers, true)
        .ok_or((StatusCode::SERVICE_UNAVAILABLE, "Unable to sign in"))?;
    crate::history::event("Dashboard recovery", "", "Local dashboard");
    Ok(Json(json!({"token":secret,"session":grant.bearer})).into_response())
}
async fn security(State(a): State<App>, mut req: Request, next: Next) -> Response {
    let Some(public) = a.remote.scope(req.headers(), a.cfg.port) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    let auth = if public { &a.remote.auth } else { &a.auth };
    let stats_request = req.method() == axum::http::Method::GET && req.uri().path() == "/api/stats";
    let mut new_session = None;
    if req.uri().path().starts_with("/api/") {
        let h = req.headers();
        let token = h
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "))
            .unwrap_or("");
        let grant = if public {
            match a.remote.authorize(h, token, stats_request) {
                Ok(g) => g,
                Err(429) => {
                    return (
                        StatusCode::TOO_MANY_REQUESTS,
                        [(header::RETRY_AFTER, "60")],
                        "Too many attempts. Try again in one minute.",
                    )
                        .into_response()
                }
                Err(_) => {
                    return (
                        StatusCode::UNAUTHORIZED,
                        "Check the dashboard token and authenticator code.",
                    )
                        .into_response()
                }
            }
        } else if let Some(g) = auth
            .resume(token)
            .or_else(|| auth.login(token, h, stats_request))
        {
            g
        } else {
            if stats_request && !token.is_empty() {
                crate::history::event("Failed sign-in", "", &crate::session::source(h, false))
            }
            return (StatusCode::UNAUTHORIZED, "Invalid dashboard token").into_response();
        };
        if public && req.uri().path() == "/api/stream" {
            return StatusCode::NOT_FOUND.into_response();
        }
        if stats_request {
            new_session = Some(grant.bearer.clone());
        }
        req.extensions_mut().insert(grant);
        req.extensions_mut().insert(auth.clone());
    }
    let _active = a.db.activity.read().await;
    let mut res = next.run(req).await;
    if let Some(credential) = new_session.filter(|_| res.status().is_success()) {
        let mut session = HeaderValue::from_str(&credential).expect("ASCII session");
        session.set_sensitive(true);
        res.headers_mut().insert("x-ms-session", session);
    }
    let h = res.headers_mut();
    if public {
        h.insert(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=86400"),
        );
        h.insert(
            "x-robots-tag",
            HeaderValue::from_static("noindex, nofollow, noarchive"),
        );
    }
    h.insert("accept-ch", HeaderValue::from_static("Sec-CH-UA-Model"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert(header::X_FRAME_OPTIONS, HeaderValue::from_static("DENY"));
    h.insert(header::CONTENT_SECURITY_POLICY,HeaderValue::from_static("default-src 'none'; manifest-src 'self'; worker-src 'self'; img-src 'self'; script-src 'self'; style-src 'self'; connect-src 'self'; frame-ancestors 'none'; base-uri 'none'; form-action 'none'"));
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    res
}
async fn security_report(
    State(a): State<App>,
    axum::Extension(g): axum::Extension<Grant>,
) -> ApiResult {
    let events = crate::history::entries()
        .into_iter()
        .filter(|e| {
            matches!(
                e.kind.as_str(),
                "Sign-in"
                    | "Authenticator enabled"
                    | "Terminal recovery"
                    | "Dashboard recovery"
                    | "Failed sign-in"
                    | "Login throttled"
                    | "Emergency lockdown"
                    | "Maintenance"
                    | "Public access resumed"
                    | "Session revoked"
                    | "HTTPS check failed"
                    | "Tunnel unavailable"
                    | "Tunnel connected"
                    | "Push delivery failed"
            )
        })
        .take(50)
        .collect::<Vec<_>>();
    Ok(Json(json!({"current":g.id,"public":g.public,"local":a.auth.list(),"remote":a.remote.auth.list(),"factor":a.remote.auth.factor(),"pause":crate::remote::paused(),"push":crate::push::enabled(),"events":events,"startup":crate::startup::installed(),"tunnel":a.remote.status()})).into_response())
}
#[derive(Deserialize)]
struct Action {
    action: String,
    id: Option<String>,
    code: Option<String>,
}
async fn security_action(
    State(a): State<App>,
    axum::Extension(g): axum::Extension<Grant>,
    Json(req): Json<Action>,
) -> ApiResult {
    let denied = (StatusCode::FORBIDDEN, "Use the local dashboard");
    let bad = (StatusCode::BAD_REQUEST, "Unknown action");
    match req.action.as_str() {
        "pair" | "verify" if g.public => return Err(denied),
        "pair" if !g.public => {
            let key = a.remote.auth.start_pairing(&g.id).ok_or(denied)?;
            return Ok(Json(json!({"key":key})).into_response());
        }
        "verify" if !g.public && !g.id.is_empty() => {
            a.remote
                .auth
                .finish_pairing(&g.id, req.code.as_deref().unwrap_or(""))
                .map_err(|_| {
                    (
                        StatusCode::BAD_REQUEST,
                        "Check the code, device clocks and setup expiry.",
                    )
                })?;
            crate::history::event("Authenticator enabled", "", "Local");
        }
        "logout" | "revoke" => {
            let id = if req.action == "logout" {
                &g.id
            } else {
                req.id.as_ref().ok_or(bad)?
            };
            if id.is_empty() {
                return Err(bad);
            }
            if !(a.remote.auth.revoke(Some(id)) || (!g.public && a.auth.revoke(Some(id)))) {
                return Err(denied);
            }
            if req.action == "revoke" {
                crate::history::event("Session revoked", "", "")
            }
        }
        "maintenance" | "resume" | "lockdown" => {
            if (req.action == "resume" || crate::remote::paused() == Some("lockdown")) && g.public {
                return Err(denied);
            }
            a.remote.pause(&req.action).map_err(internal)?;
            let event = match req.action.as_str() {
                "lockdown" => {
                    a.auth.revoke(None);
                    "Emergency lockdown"
                }
                "maintenance" => "Maintenance",
                _ => "Public access resumed",
            };
            crate::history::event(event, "", "");
        }
        "test" if !g.public && crate::push::enabled() => crate::push::notice("Push test", ""),
        _ => return Err(bad),
    }
    Ok(Json(json!({"ok":true})).into_response())
}
async fn stats(State(a): State<App>) -> ApiResult {
    let count = a.db.count(cutoff(&a)).await.map_err(internal)?;
    let bots = a.statuses.read().await.clone();
    let revision = a.db.revision().await.map_err(internal)?;
    let backup = a.backups.lock().unwrap().clone();
    Ok(Json(json!({"quota":a.db.quota.status(),"public_dashboard":a.remote.status(),"low_disk":crate::insights::free().is_some_and(|n|n<a.cfg.low_disk_mb*1048576),"backup":backup,"time":now(),"revision":revision,"release":a.updates.info(),"update":a.updates.status(),"count":count,"bots":bots,"retention_days":a.cfg.retention_days,"channels":a.cfg.channels.len(),"archive_all_servers":a.cfg.archive_all_servers})).into_response())
}
async fn messages(State(a): State<App>, Query(f): Query<Filter>) -> ApiResult {
    validate(&f)?;
    let mut rows = a.db.list(f, 51, cutoff(&a)).await.map_err(internal)?;
    let more = rows.len() > 50;
    rows.truncate(50);
    crate::names::from_discord(&a.statuses, &mut rows).await;
    Ok(Json(json!({"rows":rows,"more":more})).into_response())
}
#[derive(Deserialize)]
struct Purge {
    author: String,
}
async fn purge(State(a): State<App>, Json(p): Json<Purge>) -> ApiResult {
    if !valid_id(&p.author) {
        return Err((StatusCode::BAD_REQUEST, "Invalid author ID"));
    }
    let removed = a.db.purge_author(p.author).await.map_err(internal)?;
    Ok(Json(json!({"removed":removed})).into_response())
}
// Spreadsheet formula injection protection: prefix all user-controlled cells.
fn safe_cell(s: &str) -> String {
    format!("'{s}")
}
async fn export_json(State(a): State<App>, Query(mut f): Query<Filter>) -> ApiResult {
    validate(&f)?;
    f.offset = 0;
    let mut rows = a.db.list(f, 10001, cutoff(&a)).await.map_err(internal)?;
    if rows.len() > 10000 {
        return Err((
            StatusCode::PAYLOAD_TOO_LARGE,
            "Narrow your filters to at most 10000 rows",
        ));
    }
    crate::names::from_discord(&a.statuses, &mut rows).await;
    let mut body = tokio::task::spawn_blocking(move || serde_json::to_vec_pretty(&rows))
        .await
        .map_err(|e| internal(e.into()))?
        .map_err(|e| internal(e.into()))?;
    body.push(b'\n');
    let mut h = HeaderMap::new();
    h.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/json; charset=utf-8"),
    );
    h.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_static("attachment; filename=archive.json"),
    );
    Ok((h, body).into_response())
}
async fn export_csv(State(a): State<App>, Query(mut f): Query<Filter>) -> ApiResult {
    validate(&f)?;
    f.offset = 0;
    let rows = a.db.list(f, 10001, cutoff(&a)).await.map_err(internal)?;
    if rows.len() > 10000 {
        return Err((
            StatusCode::PAYLOAD_TOO_LARGE,
            "Narrow your filters to at most 10000 rows",
        ));
    }
    let body = tokio::task::spawn_blocking(move || -> Result<Vec<u8>> {
        let mut w = csv::Writer::from_writer(Vec::new());
        w.write_record([
            "id",
            "guild",
            "channel",
            "author",
            "content",
            "attachments",
            "created_unix",
            "edited_unix",
            "bot",
        ])?;
        for r in rows {
            w.write_record([
                safe_cell(&r.id),
                safe_cell(&r.guild),
                safe_cell(&r.channel),
                safe_cell(&r.author),
                safe_cell(&r.content),
                r.attachments.map(|n| n.to_string()).unwrap_or_default(),
                r.created.to_string(),
                r.edited.to_string(),
                safe_cell(&r.bot),
            ])?;
        }
        Ok(w.into_inner()?)
    })
    .await
    .map_err(|e| internal(e.into()))?
    .map_err(internal)?;
    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=archive.csv",
            ),
        ],
        body,
    )
        .into_response())
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Decision {
    version: String,
    action: String,
}
async fn decide(State(a): State<App>, Json(d): Json<Decision>) -> ApiResult {
    if !a.updates.decide(&d.version, &d.action) {
        return Err((
            StatusCode::CONFLICT,
            "Update offer changed. Refresh and try again.",
        ));
    }
    Ok(Json(a.updates.status()).into_response())
}
async fn check(State(a): State<App>) -> ApiResult {
    if !a.updates.check() {
        return Err((
            StatusCode::CONFLICT,
            "Check already running or unavailable. Wait a minute between manual checks.",
        ));
    }
    Ok(Json(a.updates.info()).into_response())
}
async fn insights(State(a): State<App>) -> ApiResult {
    Ok(Json(
        crate::insights::report(&a.db, cutoff(&a))
            .await
            .map_err(internal)?,
    )
    .into_response())
}
#[derive(Deserialize)]
struct Control {
    slot: usize,
    action: String,
}
async fn control(State(a): State<App>, Json(c): Json<Control>) -> ApiResult {
    let mut bots = a.statuses.write().await;
    let bot = bots
        .iter_mut()
        .find(|b| b.slot == c.slot)
        .ok_or((StatusCode::BAD_REQUEST, "Unknown bot"))?;
    if !bot.command(&c.action) {
        return Err((
            StatusCode::CONFLICT,
            "This action is unavailable for the current bot state",
        ));
    }
    let state = bot.state.clone();
    let mut bitmap = vec![0u8; bots.len().div_ceil(8)];
    for (i, b) in bots.iter().enumerate() {
        if !*b.health.control.borrow() {
            bitmap[i / 8] |= 1 << (i % 8);
        }
    }
    if let Ok(dir) = crate::supervisor::worker_dir() {
        let _ = std::fs::write(dir.join("stopped"), bitmap);
    }
    Ok(Json(json!({"state":state})).into_response())
}
#[derive(Deserialize)]
struct Edit {
    original: String,
    text: String,
    confirmed: bool,
}
async fn settings() -> ApiResult {
    let text = tokio::task::spawn_blocking(|| read_settings(std::path::Path::new("config.toml")))
        .await
        .map_err(|_| (StatusCode::INTERNAL_SERVER_ERROR, "Settings unavailable"))?
        .map_err(|_| (StatusCode::BAD_REQUEST, "Cannot read config.toml"))?;
    let settings = Config::parse(&text).ok();
    Ok(Json(json!({"text":text,"settings":settings})).into_response())
}
fn read_settings(path: &std::path::Path) -> Result<String> {
    let meta = path.symlink_metadata()?;
    anyhow::ensure!(
        meta.is_file() && meta.len() <= 256 * 1024,
        "Expected regular config.toml"
    );
    let text = std::fs::read_to_string(path)?;
    let _: Config = toml::from_str(&crate::config::normalized_toml(&text))?;
    Ok(text)
}
fn write_settings(path: &std::path::Path, e: Edit) -> Result<()> {
    use std::io::Write;
    anyhow::ensure!(
        e.confirmed && e.text.len() <= 256 * 1024,
        "Confirm settings"
    );
    Config::parse(&e.text)?;
    let mut file = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    file.write_all(e.text.as_bytes())?;
    file.as_file().sync_all()?;
    anyhow::ensure!(read_settings(path)? == e.original, "Stale settings");
    file.persist(path)?;
    Ok(())
}
async fn save_settings(State(a): State<App>, Json(e): Json<Edit>) -> ApiResult {
    if matches!(a.updates.status().phase(), "preparing" | "installing") {
        return Err((StatusCode::CONFLICT, "Update in progress"));
    }
    a.db.run(move |_| write_settings(std::path::Path::new("./config.toml"), e))
        .await
        .map_err(|_| {
            (
                StatusCode::BAD_REQUEST,
                "Settings unchanged. Check TOML syntax, port, retention, IDs and concurrent edits.",
            )
        })?;
    Ok(Json(json!({"restart":true})).into_response())
}
#[allow(clippy::too_many_arguments)]
pub async fn serve(
    listener: tokio::net::TcpListener,
    db: Db,
    cfg: Arc<Config>,
    statuses: Statuses,
    recovery: Arc<crate::recovery::Recovery>,
    backups: crate::backup::Shared,
    mode: crate::access::Mode,
    updates: crate::update::Updates,
) -> Result<()> {
    let remote = recovery.remote.clone();
    let a = App {
        remote: remote.clone(),
        db,
        cfg,
        statuses,
        updates,
        backups,
        auth: recovery.local.clone(),
        recovery,
    };
    let app = Router::new()
        .route(
            "/",
            get(|| async { Html(include_str!("../web/index.html")) }),
        )
        .route(
            "/style.css",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
                    include_str!("../web/style.css"),
                )
            }),
        )
        .route(
            "/app.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    include_str!("../web/app.js"),
                )
            }),
        )
        .route(
            "/manifest.webmanifest",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "application/manifest+json")],
                    &include_bytes!("../web/manifest.webmanifest")[..],
                )
            }),
        )
        .route(
            "/sw.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    &include_bytes!("../web/sw.js")[..],
                )
            }),
        )
        .route(
            "/language.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    &include_bytes!("../web/language.js")[..],
                )
            }),
        )
        .route(
            "/tools.js",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
                    &include_bytes!("../web/tools.js")[..],
                )
            }),
        )
        .route(
            "/icon192.png",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "image/png")],
                    &include_bytes!("../web/icon192.png")[..],
                )
            }),
        )
        .route(
            "/icon512.png",
            get(|| async {
                (
                    [(header::CONTENT_TYPE, "image/png")],
                    &include_bytes!("../web/icon512.png")[..],
                )
            }),
        )
        .route(
            "/recovery",
            post(recover).layer(axum::extract::DefaultBodyLimit::max(1024)),
        )
        .route("/login-options", get(login_options))
        .route("/version", get(|| async { env!("CARGO_PKG_VERSION") }))
        .route(
            "/api/reload",
            post(
                |axum::Extension(auth): axum::Extension<Arc<Auth>>,
                 axum::Extension(g): axum::Extension<Grant>| async move {
                    auth.ticket(&g.bearer)
                        .map(Json)
                        .ok_or(StatusCode::TOO_MANY_REQUESTS)
                },
            ),
        )
        .route("/api/security", get(security_report).post(security_action))
        .route(
            "/api/performance",
            get(|| async { Json(crate::performance::series()) }),
        )
        .route("/api/stream", get(extra::stream))
        .route("/api/explorer", get(extra::explorer))
        .route("/api/diagnostics", get(extra::diagnostics))
        .route("/api/events", get(extra::events))
        .route("/api/preview", post(extra::preview))
        .route("/api/stats", get(stats))
        .route("/api/messages", get(messages))
        .route("/api/export/json", get(export_json))
        .route("/api/export/csv", get(export_csv))
        .route("/api/update", post(decide))
        .route("/api/check", post(check))
        .route("/api/bot", post(control))
        .route("/api/insights", get(insights))
        .route("/api/settings", get(settings).post(save_settings))
        .route("/api/purge", post(purge))
        .with_state(a.clone())
        .layer(middleware::from_fn_with_state(a.clone(), security));
    println!("Dashboard: http://127.0.0.1:{}", a.cfg.port);
    if a.cfg.public_dashboard {
        println!("Public HTTPS login enabled. Copy the link from the unlocked dashboard. Set Enforce-Public-dashboard=Off for local access only.");
    }
    if mode == crate::access::Mode::Website {
        #[cfg(windows)]
        {
            #[link(name = "kernel32")]
            extern "system" {
                fn FreeConsole() -> i32;
            }
            // Release only this process's console after a successful local bind.
            unsafe {
                FreeConsole();
            }
        }
    }
    tokio::select! {
        result=axum::serve(listener,app).into_future()=>result?,
        _=remote.manage(a.cfg.port)=>anyhow::bail!("Dashboard manager stopped")
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bot::BotStatus;

    #[tokio::test]
    async fn legacy_dashboard_and_multiline_download() {
        let db = Db::open(":memory:").unwrap();
        let ts = now();
        db.run(move |c| {
            c.execute(
                "INSERT INTO messages VALUES
                ('9007199254740993','1','2','3',?1,?2,?2,'4'),
                ('11','1','2','3','newer',?3,?3,'5'),
                ('12','1','2','9','unknown',?2,?2,'7')",
                ("hello\n\"one\" 🌙", ts - 1, ts),
            )?;
            c.execute(
                "INSERT INTO message_names VALUES('11','delta.user','OriginalBot')",
                [],
            )?;
            Ok(())
        })
        .await
        .unwrap();
        let bot = BotStatus {
            slot: 1,
            id: "4".into(),
            name: "ConnectedBot".into(),
            state: "Connected".into(),
            saved_this_run: 0,
            errors: 0,
            client: None,
            health: Default::default(),
        };
        assert!(json!(bot).get("client").is_none());
        let recovery = Arc::new(crate::recovery::Recovery::new(Auth::new(
            "test".into(),
            &crate::session::random(),
        )));
        let app = App {
            db,
            cfg: Arc::new(toml::from_str("port=8787\nretention_days=7").unwrap()),
            statuses: Arc::new(tokio::sync::RwLock::new(vec![bot])),
            backups: Default::default(),
            remote: recovery.remote.clone(),
            auth: recovery.local.clone(),
            recovery,
            updates: Default::default(),
        };
        let response = export_json(State(app.clone()), Query(Filter::default()))
            .await
            .unwrap();
        assert_eq!(
            response.headers()[header::CONTENT_TYPE],
            "application/json; charset=utf-8"
        );
        assert_eq!(
            response.headers()[header::CONTENT_DISPOSITION],
            "attachment; filename=archive.json"
        );
        let bytes = axum::body::to_bytes(response.into_body(), 65536)
            .await
            .unwrap();
        let text = std::str::from_utf8(&bytes).unwrap();
        assert_eq!(text.matches("\n  {\n").count(), 3);
        assert!(text.ends_with("\n]\n"));
        let rows: serde_json::Value = serde_json::from_str(text).unwrap();
        assert_eq!(rows[0]["bot_name"], "OriginalBot");
        assert_eq!(rows[1]["id"], "9007199254740993");
        assert_eq!(rows[1]["content"], "hello\n\"one\" 🌙");
        assert_eq!(rows[1]["author_name"], "delta.user");
        assert_eq!(rows[1]["bot_name"], "ConnectedBot");
        assert_eq!(rows[2]["author_name"], "");
        assert_eq!(rows[2]["bot_name"], "");
        let page = messages(State(app), Query(Filter::default()))
            .await
            .unwrap();
        let bytes = axum::body::to_bytes(page.into_body(), 65536).await.unwrap();
        let data: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(data["rows"], rows);
    }

    #[test]
    fn settings_validated_and_conflict_safe() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("config.toml");
        let old = "port=8787\nretention_days=2";
        std::fs::write(&p, old).unwrap();
        let edit = |value: &str| Edit {
            original: old.into(),
            text: value.into(),
            confirmed: true,
        };
        assert!(write_settings(&p, edit("port=1\nretention_days=0")).is_err());
        assert_eq!(read_settings(&p).unwrap(), old);
        let new = "port=9999\nretention_days=1\nauto-update=On";
        write_settings(&p, edit(new)).unwrap();
        assert!(write_settings(&p, edit(old)).is_err());
        assert_eq!(read_settings(&p).unwrap(), new);
    }
}
