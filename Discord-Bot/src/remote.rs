// The origin stays on loopback. Either an explicitly configured TLS proxy
// preserves the public host, or a private cloudflared child supplies one.
use crate::{config::Config, session::Auth};
use anyhow::{ensure, Context, Result};
use axum::http::{header, HeaderMap};
use std::{
    collections::HashMap,
    net::IpAddr,
    path::PathBuf,
    process::Stdio,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    process::Command,
    time::{sleep, timeout},
};

#[derive(Clone, serde::Serialize)]
pub struct Status {
    pub state: &'static str,
    pub url: Option<String>,
    pub failures: u8,
    pub checked: Option<i64>,
}
type Attempts = HashMap<Option<IpAddr>, (Instant, u8)>;

#[derive(Clone)]
pub struct Remote {
    status: Arc<Mutex<Status>>,
    pub auth: Arc<Auth>,
    limits: Arc<Mutex<Attempts>>,
    wake: Arc<tokio::sync::Notify>,
}
impl Remote {
    pub fn new(local: &Auth) -> Self {
        Self {
            status: Arc::new(Mutex::new(Status {
                state: "local",
                url: None,
                failures: 0,
                checked: None,
            })),
            auth: Arc::new(local.public_scope()),
            limits: Default::default(),
            wake: Default::default(),
        }
    }
    pub fn status(&self) -> Status {
        self.status.lock().unwrap().clone()
    }
    fn set(&self, state: &'static str, url: Option<String>) {
        *self.status.lock().unwrap() = Status {
            state,
            url,
            failures: 0,
            checked: None,
        };
    }
    // Separate the local and public authorities. No wildcard hosts or trust
    // in X-Forwarded-Host. A proxy must replace X-Forwarded-Proto itself.
    pub fn scope(&self, headers: &HeaderMap, port: u16) -> Option<bool> {
        if headers.get_all(header::HOST).iter().count() != 1 {
            return None;
        }
        let host = headers.get(header::HOST)?.to_str().ok()?;
        let public = host != format!("127.0.0.1:{port}");
        if public && paused().is_some() {
            return None;
        }
        let origin = if public {
            let url = format!("https://{host}");
            if self.status.lock().unwrap().url.as_deref() != Some(&url)
                || headers.get_all("x-forwarded-proto").iter().count() != 1
                || headers.get("x-forwarded-proto")? != "https"
            {
                return None;
            }
            url
        } else {
            if [
                "forwarded",
                "x-forwarded-host",
                "x-forwarded-for",
                "x-forwarded-proto",
                "cf-connecting-ip",
            ]
            .iter()
            .any(|h| headers.contains_key(*h))
            {
                return None;
            }
            format!("http://{host}")
        };
        if headers.get_all(header::ORIGIN).iter().count() > 1
            || headers
                .get(header::ORIGIN)
                .is_some_and(|h| h.as_bytes() != origin.as_bytes())
        {
            return None;
        }
        Some(public)
    }
    pub fn authorize(
        &self,
        headers: &HeaderMap,
        value: &str,
        stats: bool,
    ) -> Result<crate::session::Grant, u16> {
        let key = crate::session::address(headers, true);
        let now = Instant::now();
        let mut limits = self.limits.lock().unwrap();
        let blocked = limits.get(&key).is_some_and(|(start, n)| {
            now.duration_since(*start) < Duration::from_secs(60) && *n >= 10
        });
        // Continue serving already signed-in users during a lockout.
        if let Some(session) = self.auth.resume(value) {
            return Ok(session);
        }
        if blocked {
            return Err(429);
        }
        if let Some(session) = self.auth.login(value, headers, stats) {
            return Ok(session);
        }
        if !value.is_empty() {
            if limits.len() >= 1024 {
                limits.retain(|_, (t, _)| now.duration_since(*t) < Duration::from_secs(60));
                if limits.len() >= 1024 && !limits.contains_key(&key) {
                    return Err(429);
                }
            }
            let bucket = limits.entry(key).or_insert((now, 0));
            if now.duration_since(bucket.0) >= Duration::from_secs(60) {
                *bucket = (now, 0);
            }
            bucket.1 += 1;
            crate::history::event(
                if bucket.1 == 10 {
                    "Login throttled"
                } else {
                    "Failed sign-in"
                },
                "",
                &crate::session::source(headers, true),
            );
        }
        Err(401)
    }
    pub fn pause(&self, mode: &str) -> Result<()> {
        use std::io::Write;
        match mode {
            "resume" => {
                if std::path::Path::new(PAUSE).try_exists()? {
                    std::fs::remove_file(PAUSE)?;
                }
            }
            "maintenance" | "lockdown" => {
                let mut tmp = tempfile::NamedTempFile::new_in("data")?;
                write!(tmp, "{mode}")?;
                tmp.as_file().sync_all()?;
                tmp.persist(PAUSE)?;
                self.set(
                    if mode == "lockdown" {
                        "lockdown"
                    } else {
                        "maintenance"
                    },
                    None,
                );
                self.auth.revoke(None);
            }
            _ => anyhow::bail!("Unknown mode"),
        }
        self.wake.notify_one();
        Ok(())
    }
    pub async fn manage(self, port: u16) {
        let custom = std::env::var("PUBLIC_DASHBOARD_URL").unwrap_or_default();
        let file = std::env::var("CLOUDFLARE_TUNNEL_TOKEN_FILE").unwrap_or_default();
        loop {
            let mode = policy().await;
            if mode != "active" {
                self.set(mode, None);
                self.auth.revoke(None);
                tokio::select! {_=changed(mode)=>{},_=self.wake.notified()=>{}}
                continue;
            }
            tokio::select! {
             _=changed(mode)=>{},
             _=self.wake.notified()=>{},
             _=self.connect(port,custom.trim(),file.trim())=>{}
            }
        }
    }
    async fn connect(&self, port: u16, custom: &str, file: &str) {
        let target = origin(custom);
        if (!custom.is_empty() || !file.is_empty()) && target.is_none() {
            self.set("invalid", None);
            return std::future::pending().await;
        }
        if let (Some(url), true) = (target.as_ref(), file.is_empty()) {
            self.set("fixed", Some(url.clone()));
            self.watchdog(url, false).await;
            return;
        }
        let mut delay = 5;
        loop {
            self.set("starting", None);
            let result = async {
                let named = if let Some(url) = &target {
                    let path = std::fs::canonicalize(file)?;
                    ensure!(path.is_file(), "Missing tunnel credentials");
                    Some((url.clone(), path))
                } else {
                    None
                };
                self.tunnel(helper().await?, port, named).await
            }
            .await;
            if self.status().url.is_some() {
                delay = 5
            }
            self.set(
                if cfg!(target_os = "android") && result.is_err() {
                    "termux"
                } else {
                    "retry"
                },
                None,
            );
            crate::history::event("Tunnel unavailable", "", "Retrying automatically");
            sleep(Duration::from_secs(delay)).await;
            delay = (delay * 2).min(300);
        }
    }
    async fn watchdog(&self, url: &str, managed: bool) {
        let Ok(client) = reqwest::Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(12))
            .build()
        else {
            return;
        };
        loop {
            sleep(Duration::from_secs(60)).await;
            // No credentials or archive requests leave the host during a probe.
            let ok = async {
                let mut response = client.get(format!("{url}/version")).send().await.ok()?;
                if !response.status().is_success() {
                    return None;
                }
                let mut v = Vec::new();
                while let Some(chunk) = response.chunk().await.ok()? {
                    if v.len() + chunk.len() > 64 {
                        return None;
                    }
                    v.extend_from_slice(&chunk)
                }
                Some(v == env!("CARGO_PKG_VERSION").as_bytes())
            }
            .await
            .unwrap_or(false);
            let mut status = self.status.lock().unwrap();
            status.checked = Some(crate::database::now());
            let last = status.failures;
            status.failures = if ok { 0 } else { last.saturating_add(1) };
            if ok && last >= 3 {
                crate::history::event("Tunnel recovered", "", "");
            }
            if status.failures == 3 {
                crate::history::event("HTTPS check failed", "", "Check proxy, DNS and certificate");
                if managed {
                    return;
                }
            }
        }
    }
    async fn tunnel(
        &self,
        helper: PathBuf,
        port: u16,
        named: Option<(String, PathBuf)>,
    ) -> Result<()> {
        let home = tempfile::tempdir()?;
        let mut command = Command::new(helper);
        command
            .env_clear()
            .current_dir(home.path())
            .env("HOME", home.path())
            .env("USERPROFILE", home.path())
            .env("TUNNEL_TRANSPORT_PROTOCOL", "http2")
            .args(["tunnel", "--no-autoupdate", "--metrics", "127.0.0.1:0"]);
        if let Some((_, file)) = &named {
            command.args(["run", "--token-file"]).arg(file);
        } else {
            command.arg("--url").arg(format!("http://127.0.0.1:{port}"));
        }
        command
            .kill_on_drop(true)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        for k in [
            "SystemRoot",
            "WINDIR",
            "TEMP",
            "TMP",
            "TMPDIR",
            "PREFIX",
            "SSL_CERT_FILE",
            "SSL_CERT_DIR",
        ] {
            if let Some(v) = std::env::var_os(k) {
                command.env(k, v);
            }
        }
        #[cfg(windows)]
        command.creation_flags(0x08000000);
        #[cfg(any(target_os = "linux", target_os = "android"))]
        {
            let parent = std::process::id();
            // SAFETY: only async-signal-safe syscalls in the post-fork child.
            unsafe {
                command.pre_exec(move || {
                    if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL) != 0
                        || libc::getppid() as u32 != parent
                    {
                        return Err(std::io::Error::from(std::io::ErrorKind::Interrupted));
                    }
                    Ok(())
                });
            }
        }
        let mut child = command.spawn()?;
        #[cfg(windows)]
        let _job = guard_process(&child)?;
        let mut lines =
            BufReader::new(child.stderr.take().context("Tunnel output unavailable")?).lines();
        let _process = HelperProcess(Some(child));
        let url = timeout(Duration::from_secs(70), async {
            let mut address = named.as_ref().map(|(url, _)| url.clone());
            let mut connected = false;
            while let Some(line) = lines.next_line().await? {
                if address.is_none() {
                    address = quick_origin(&line);
                }
                connected |= line.contains("Registered tunnel connection");
                if connected && address.is_some() {
                    break;
                }
            }
            address
                .filter(|_| connected)
                .context("No public connection")
        })
        .await??;
        self.set(
            if named.is_some() { "named" } else { "quick" },
            Some(url.clone()),
        );
        crate::history::event("Tunnel connected", "", "");
        crate::push::address(&url);
        tokio::select! {
            result=async {while lines.next_line().await?.is_some(){} Ok::<(),std::io::Error>(())}=>result?,
            _=self.watchdog(&url,true)=>{}
        }
        Ok(())
    }
}
// A cancelled read must terminate the helper AND reap it, even when no
// subsequent process is launched. kill_on_drop also covers setup failures.
struct HelperProcess(Option<tokio::process::Child>);
impl Drop for HelperProcess {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.start_kill();
            if let Ok(runtime) = tokio::runtime::Handle::try_current() {
                runtime.spawn(async move {
                    let _ = child.wait().await;
                });
            }
        }
    }
}

// Even if the worker crashes, the public helper must not continue
// forwarding to whichever service later binds the same port.
#[cfg(windows)]
fn guard_process(child: &tokio::process::Child) -> Result<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows_sys::Win32::System::JobObjects::*;
    let process = child.raw_handle().context("Tunnel already exited")?;
    // SAFETY: a new unnamed job has a unique owner. The process handle stays
    // valid during assignment. The OS closes the job if the worker exits.
    unsafe {
        let handle = CreateJobObjectW(std::ptr::null(), std::ptr::null());
        ensure!(!handle.is_null(), "Cannot create tunnel job");
        let job = OwnedHandle::from_raw_handle(handle);
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        ensure!(
            SetInformationJobObject(
                handle,
                JobObjectExtendedLimitInformation,
                std::ptr::from_ref(&limits).cast(),
                std::mem::size_of_val(&limits) as u32
            ) != 0
                && AssignProcessToJobObject(handle, process) != 0,
            "Cannot manage tunnel lifetime"
        );
        Ok(job)
    }
}

const PAUSE: &str = "data/public-pause";
pub fn paused() -> Option<&'static str> {
    match std::fs::read_to_string(PAUSE) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Ok(v) if v == "maintenance" => Some("maintenance"),
        _ => Some("lockdown"),
    }
}
async fn policy() -> &'static str {
    tokio::task::spawn_blocking(|| {
        if let Some(p) = paused() {
            return p;
        }
        if Config::settings().is_ok_and(|cfg| cfg.public_dashboard) {
            "active"
        } else {
            "local"
        }
    })
    .await
    .unwrap_or("local")
}
async fn changed(current: &str) {
    loop {
        sleep(Duration::from_secs(2)).await;
        if policy().await != current {
            return;
        }
    }
}

fn origin(raw: &str) -> Option<String> {
    let parsed = reqwest::Url::parse(raw).ok()?;
    let domain = parsed.domain()?;
    if !domain.contains('.')
        || domain.ends_with('.')
        || domain.ends_with(".localhost")
        || parsed.scheme() != "https"
        || parsed.port().is_some()
        || parsed.path() != "/"
        || parsed.query().is_some()
        || parsed.fragment().is_some()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return None;
    }
    let canonical = format!("https://{domain}");
    (raw.trim_end_matches('/').eq_ignore_ascii_case(&canonical)).then_some(canonical)
}
fn quick_origin(line: &str) -> Option<String> {
    line.split_whitespace().find_map(|word| {
        let slug = word
            .strip_prefix("https://")?
            .trim_end_matches('/')
            .strip_suffix(".trycloudflare.com")?;
        if slug.is_empty()
            || slug.len() > 63
            || !slug
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        {
            return None;
        }
        origin(word)
    })
}

#[cfg(target_os = "android")]
async fn helper() -> Result<PathBuf> {
    let file = PathBuf::from(std::env::var_os("PREFIX").context("Termux required")?)
        .join("bin/cloudflared");
    ensure!(
        file.is_absolute() && file.is_file(),
        "Install cloudflared with pkg"
    );
    Ok(file)
}

#[cfg(not(target_os = "android"))]
async fn helper() -> Result<PathBuf> {
    use ring::digest::{digest, SHA256};
    use std::io::Write;
    // Only execute the exact upstream binary for this platform. Recheck the
    // private cached file on each launch. Never search the working directory.
    const RELEASE: &str = "2026.12.2";
    let (asset, size, checksum) = match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => (
            "cloudflared-windows-amd64.exe",
            56006800,
            "6957105acaf646bd45a85f651057bde93738a7124dc41d6324f8abfe530a7264",
        ),
        ("linux", "x86_64") => (
            "cloudflared-linux-amd64",
            40733367,
            "758796d8fdea3c095a6899865e50a7a80b99d12d63a6e0e881ac14dcb1da51c2",
        ),
        ("linux", "aarch64") => (
            "cloudflared-linux-arm64",
            38129246,
            "4dcab96c353485a9b7f3919c2762f2875560553469460c821a696b6f16e2d947",
        ),
        ("linux", "arm") => (
            "cloudflared-linux-arm",
            37518209,
            "e175a36a85d351d0eb2078bd1f7b7b1ce65330644ab85ce30849244f4eb60010",
        ),
        _ => anyhow::bail!("No supported helper on this platform"),
    };
    let dir = std::env::current_dir()?.join(".message-saver-tools");
    if !dir.try_exists()? {
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o700).create(&dir)?;
        }
        #[cfg(not(unix))]
        std::fs::create_dir(&dir)?;
    }
    ensure!(dir.symlink_metadata()?.is_dir(), "Invalid tools folder");
    let file = dir.join(format!("{RELEASE}-{asset}"));
    let valid =
        |bytes: &[u8]| bytes.len() == size && hex::encode(digest(&SHA256, bytes)) == checksum;
    if file.try_exists()? {
        let metadata = file.symlink_metadata()?;
        ensure!(metadata.is_file(), "Invalid helper path");
        if metadata.len() == size as u64 && valid(&tokio::fs::read(&file).await?) {
            return Ok(file);
        }
    }
    let client = reqwest::Client::builder()
        .https_only(true)
        .user_agent("MessageSaver")
        .build()?;
    let url =
        format!("https://github.com/cloudflare/cloudflared/releases/download/{RELEASE}/{asset}");
    let bytes = crate::update::get(&client, url, size, 180).await?;
    ensure!(valid(&bytes), "Tunnel helper integrity check failed");
    let mut tmp = tempfile::NamedTempFile::new_in(&dir)?;
    tmp.write_all(&bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tmp.as_file()
            .set_permissions(std::fs::Permissions::from_mode(0o700))?;
    }
    tmp.persist(&file)?;
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn secure_origins_only() {
        assert_eq!(
            origin("https://archive.example.org/").as_deref(),
            Some("https://archive.example.org")
        );
        for url in [
            "http://archive.example.org",
            "https://login@example.org",
            "https://127.0.0.1",
            "https://a.test/path",
            "https://x.test?x",
            "https://x.test#fragment",
            "https://x.test:8080",
            "https://localhost",
        ] {
            assert!(origin(url).is_none(), "{url}");
        }
        let log = "2026-01-01 INF |  https://one-secure-address.trycloudflare.com   |";
        assert_eq!(
            quick_origin(log).as_deref(),
            Some("https://one-secure-address.trycloudflare.com")
        );
        for url in [
            "https://trycloudflare.com",
            "https://one.trycloudflare.com.example.org",
            "https://foo.bar.trycloudflare.com",
            "https://a@b.trycloudflare.com",
            "https://a.trycloudflare.com/path",
        ] {
            assert!(quick_origin(url).is_none());
        }
    }
    #[test]
    fn exact_host_tls_origin_and_off_switch() {
        let r = Remote::new(&Auth::new("secret".into(), &[1; 32]));
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, "127.0.0.1:8787".parse().unwrap());
        assert_eq!(r.scope(&headers, 8787), Some(false));
        headers.insert("x-forwarded-proto", "https".parse().unwrap());
        assert_eq!(r.scope(&headers, 8787), None);
        headers.insert(header::HOST, "home.example.org".parse().unwrap());
        assert_eq!(r.scope(&headers, 8787), None);
        r.set("fixed", Some("https://home.example.org".into()));
        assert_eq!(r.scope(&headers, 8787), Some(true));
        headers.insert(
            header::ORIGIN,
            "https://attacker.example.org".parse().unwrap(),
        );
        assert_eq!(r.scope(&headers, 8787), None);
        headers.insert(header::ORIGIN, "https://home.example.org".parse().unwrap());
        assert_eq!(r.scope(&headers, 8787), Some(true));
        headers.insert("x-forwarded-proto", "http".parse().unwrap());
        assert_eq!(r.scope(&headers, 8787), None);
        headers.remove("x-forwarded-proto");
        assert_eq!(r.scope(&headers, 8787), None);
        headers.insert("x-forwarded-proto", "https".parse().unwrap());
        headers.append(header::HOST, "home.example.org".parse().unwrap());
        assert_eq!(r.scope(&headers, 8787), None);
        headers.insert(header::HOST, "home.example.org".parse().unwrap());
        r.set("local", None);
        assert_eq!(r.scope(&headers, 8787), None);
    }
    #[test]
    fn public_and_local_auth_are_separate() {
        let local = Auth::new("secret".into(), &[7; 32]);
        let r = Remote::new(&local);
        let headers = HeaderMap::new();
        let session = r.authorize(&headers, "secret", true).unwrap();
        assert!(local.resume(&session.bearer).is_none());
        assert_eq!(r.authorize(&headers, "", true).err(), Some(401));
        for _ in 0..10 {
            assert_eq!(r.authorize(&headers, "invalid", true).err(), Some(401));
        }
        assert_eq!(r.authorize(&headers, "invalid", true).err(), Some(429));
        assert!(local.login("secret", &headers, true).is_some());
        assert!(r.authorize(&headers, &session.bearer, true).is_ok());
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn tunnel_registers_before_advertising_and_dies_on_cancel() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = tempfile::tempdir().unwrap();
        let script = tmp.path().join("helper");
        let pid = tmp.path().join("helper.pid");
        let ready = tmp.path().join("helper.ready");
        std::fs::write(
            &script,
            r#"#!/bin/sh
set -eu
test "$6" = "http://127.0.0.1:8787"
test -z "${DASHBOARD_TOKEN:-}${DISCORD_BOT_TOKENS:-}"
echo '| https://private-test.trycloudflare.com |' >&2
echo $$ > "$0.pid"
while ! test -f "$0.ready"; do /bin/sleep 0.05; done
echo 'Registered tunnel connection' >&2
exec /bin/sleep 15
"#,
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o700)).unwrap();
        let remote = Remote::new(&Auth::new("secret".into(), &[4; 32]));
        let worker = remote.clone();
        let task = tokio::spawn(async move { worker.tunnel(script, 8787, None).await });
        timeout(Duration::from_secs(5), async {
            while std::fs::read_to_string(&pid).unwrap_or_default().is_empty() {
                if task.is_finished() {
                    panic!("Helper failed: {:?}", task.await);
                }
                sleep(Duration::from_millis(20)).await;
            }
            assert!(remote.status().url.is_none());
            std::fs::write(ready, "").unwrap();
            while remote.status().url.is_none() {
                sleep(Duration::from_millis(20)).await;
            }
            assert_eq!(
                remote.status().url.unwrap(),
                "https://private-test.trycloudflare.com"
            );
            let process = PathBuf::from(format!(
                "/proc/{}",
                std::fs::read_to_string(pid).unwrap().trim()
            ));
            assert!(process.is_dir());
            task.abort();
            assert!(task.await.unwrap_err().is_cancelled());
            while process.exists() {
                sleep(Duration::from_millis(20)).await;
            }
        })
        .await
        .unwrap();
    }
}
