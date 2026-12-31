use super::ASSET;
use anyhow::{ensure, Context, Result};
use std::{
    collections::HashSet,
    env, fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};
use tempfile::TempDir;
use toml_edit::{DocumentMut, Table};

#[cfg(windows)]
const BIN: &str = "discord_client.exe";
#[cfg(not(windows))]
const BIN: &str = "discord_client";
#[cfg(windows)]
const LAUNCHER: &str = "Uninstall.exe";
#[cfg(not(windows))]
const LAUNCHER: &str = "start-bot.sh";

fn fill_missing(old: &mut Table, default: &Table) {
    for (name, item) in default.iter() {
        if let Some(existing) = old.get_mut(name) {
            if let (Some(target), Some(source)) = (existing.as_table_mut(), item.as_table()) {
                fill_missing(target, source);
            }
        } else {
            old.insert(name, item.clone());
        }
    }
}

fn merge_toml(old: &str, template: &str, rollback: bool) -> Result<String> {
    // Edit the existing document to retain comments, channel arrays and quoting.
    let mut doc = crate::config::normalized_toml(old)
        .parse::<DocumentMut>()
        .map_err(|_| anyhow::anyhow!("Invalid existing TOML"))?;
    let defaults = template
        .parse::<DocumentMut>()
        .map_err(|_| anyhow::anyhow!("Invalid template"))?;
    fill_missing(doc.as_table_mut(), defaults.as_table());
    // Fall back to Off so the previous version cannot immediately undo a rollback.
    if rollback {
        doc.remove("auto-update");
        doc.remove("archive_limit_mb");
        doc["Enforce-Public-dashboard"] = toml_edit::value("Off");
    }
    Ok(doc.to_string())
}

fn env_keys(text: &str) -> Result<HashSet<String>> {
    let mut keys = HashSet::new();
    for result in dotenvy::from_read_iter(text.as_bytes()) {
        let (key, _) = result.map_err(|_| anyhow::anyhow!("Invalid environment file"))?;
        keys.insert(key);
    }
    Ok(keys)
}

fn merge_env(old: &str, template: &str) -> Result<String> {
    let mut keys = env_keys(old)?;
    let mut result = old.to_owned();
    // Never reserialize existing secrets or copy expanded environment values.
    for line in template.lines().map(str::trim) {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let key = line
            .strip_prefix("export ")
            .unwrap_or(line)
            .split_once('=')
            .context("Invalid template")?
            .0
            .trim();
        if keys.insert(key.to_owned()) {
            if !result.is_empty() && !result.ends_with('\n') {
                result.push('\n');
            }
            result.push_str(line);
            result.push('\n');
        }
    }
    ensure!(env_keys(&result)? == keys, "Environment merge failed");
    Ok(result)
}

fn regular(path: &Path) -> Result<bool> {
    match path.symlink_metadata() {
        Ok(meta) => {
            ensure!(meta.is_file(), "Expected a regular file");
            Ok(true)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e.into()),
    }
}

fn command(exe: impl AsRef<std::ffi::OsStr>, dir: &Path) -> Command {
    let mut cmd = Command::new(exe);
    cmd.current_dir(dir)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for key in [
        "DISCORD_BOT_TOKENS",
        "TERMINAL_TOKEN",
        "DASHBOARD_TOKEN",
        "BACKUP_PASSWORD",
    ] {
        cmd.env_remove(key);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000); // CREATE_NO_WINDOW
    }
    cmd
}

pub struct Prepared {
    work: TempDir,
    root: PathBuf,
    files: Vec<&'static str>,
    originals: Vec<(&'static str, Option<String>)>,
    pub version: String,
}

impl Prepared {
    pub fn is_rollback(&self) -> bool {
        self.version == super::PREVIOUS
    }

    pub fn installed() -> bool {
        let Ok(exe) = env::current_exe() else {
            return false;
        };
        let Ok(local) = fs::canonicalize(BIN) else {
            return false;
        };
        exe.canonicalize().ok().as_ref() == Some(&local)
            && Path::new(".env.example").is_file()
            && Path::new("config.example.toml").is_file()
    }

    pub fn stage(version: &str, bytes: &[u8]) -> Result<Self> {
        ensure!(Self::installed(), "Run from the installation folder");
        let root = env::current_dir()?;
        let work = tempfile::Builder::new()
            .prefix(".message-saver-update-")
            .tempdir_in(&root)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(work.path(), fs::Permissions::from_mode(0o700))?;
        }
        let installer = work.path().join(ASSET);
        let next = work.path().join("new");
        fs::write(&installer, bytes)?;
        #[cfg(windows)]
        let status = {
            use std::os::windows::process::CommandExt;
            // NSIS requires an unquoted final /D argument even for directories with spaces.
            let mut dest = std::ffi::OsString::from("/D=");
            dest.push(&next);
            command(&installer, work.path())
                .args(["/S", "/STAGE"])
                .raw_arg(dest)
                .status()?
        };
        #[cfg(not(windows))]
        let status = command("bash", work.path())
            .arg(&installer)
            .arg("--stage")
            .arg(&next)
            .status()?;
        ensure!(status.success(), "Installer failed");
        let exe = next.join(BIN);
        let output = command(&exe, &next)
            .arg("--version")
            .stdout(Stdio::piped())
            .output()?;
        ensure!(
            output.status.success() && String::from_utf8(output.stdout)?.trim() == version,
            "Staged version mismatch"
        );
        let mut plan = Self {
            work,
            root,
            version: version.into(),
            files: vec![
                BIN,
                LAUNCHER,
                ".env.example",
                "config.example.toml",
                "README.md",
            ],
            originals: vec![],
        };
        plan.settings()?;
        ensure!(
            command(&exe, &next)
                .arg("--check-update-settings")
                .status()?
                .success(),
            "The new version cannot read the merged settings"
        );
        plan.preflight()?;
        Ok(plan)
    }

    fn settings(&mut self) -> Result<()> {
        let next = self.work.path().join("new");
        for (file, template) in [
            (".env", ".env.example"),
            ("config.toml", "config.example.toml"),
        ] {
            let path = self.root.join(file);
            let old = if regular(&path)? {
                Some(fs::read_to_string(path)?)
            } else {
                None
            };
            let defaults = fs::read_to_string(next.join(template))?;
            let merged = match &old {
                None => defaults,
                Some(s) if file == ".env" => merge_env(s, &defaults)?,
                Some(s) => merge_toml(s, &defaults, self.version == super::PREVIOUS)?,
            };
            let mut temp = tempfile::NamedTempFile::new_in(&next)?;
            temp.write_all(merged.as_bytes())?;
            temp.as_file().sync_all()?;
            temp.persist(next.join(file))?;
            if old.as_ref() != Some(&merged) {
                self.files.push(file);
            }
            self.originals.push((file, old));
        }
        Ok(())
    }

    fn preflight(&self) -> Result<()> {
        for name in &self.files {
            regular(&self.root.join(name))?;
            ensure!(
                regular(&self.work.path().join("new").join(name))?,
                "Missing staged file"
            );
        }
        for (file, original) in &self.originals {
            let path = self.root.join(file);
            let now = if regular(&path)? {
                Some(fs::read_to_string(path)?)
            } else {
                None
            };
            ensure!(
                &now == original,
                "Settings changed during update. Please retry"
            );
        }
        Ok(())
    }

    // Stage and backup on the same filesystem. Only replace the explicit allowlist.
    // Keep the old executable first so a Windows sharing violation fails before any settings change.
    pub fn apply(self) -> Result<()> {
        self.swap(None)
    }

    pub fn guarded(self, dir: &Path) -> Result<()> {
        self.swap(Some(dir))
    }

    fn swap(self, guard: Option<&Path>) -> Result<()> {
        self.preflight()?;
        let backup = guard.unwrap_or(self.work.path()).join("old");
        fs::create_dir(&backup)?;
        let mut replaced = Vec::new();
        let result = (|| -> Result<()> {
            for name in &self.files {
                let live = self.root.join(name);
                let saved = backup.join(name);
                let existed = regular(&live)?;
                if existed {
                    fs::rename(&live, &saved)?;
                }
                replaced.push((live.clone(), saved, existed));
                fs::rename(self.work.path().join("new").join(name), live)?;
            }
            Ok(())
        })();
        if let Err(e) = result {
            let mut failed = false;
            for (live, saved, existed) in replaced.into_iter().rev() {
                if live.exists() && fs::remove_file(&live).is_err() {
                    failed = true;
                    continue;
                }
                if existed && fs::rename(saved, live).is_err() {
                    failed = true;
                }
            }
            if failed {
                let path = guard
                    .map(Path::to_owned)
                    .unwrap_or_else(|| self.work.keep());
                anyhow::bail!(
                    "Recovery needed. Original files are in {}/old",
                    path.display()
                );
            }
            return Err(e.context("Update failed. Original installation restored"));
        }
        Ok(())
    }
}

// Only restore files moved by the allowlisted swap. Never overwrite the database.
pub fn undo(root: &Path, dir: &Path) -> Result<()> {
    for name in [
        BIN,
        LAUNCHER,
        ".env.example",
        "config.example.toml",
        "README.md",
        ".env",
        "config.toml",
    ] {
        let saved = dir.join("old").join(name);
        if !regular(&saved)? {
            continue;
        }
        let live = root.join(name);
        if regular(&live)? {
            fs::rename(&live, dir.join(format!("failed-{name}")))?;
        }
        fs::rename(saved, live)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn failed_boot_restores_only_replaced_files() -> Result<()> {
        let root = tempfile::tempdir()?;
        let dir = tempfile::tempdir_in(root.path())?;
        let old = dir.path().join("old");
        fs::create_dir(&old)?;
        for file in [BIN, "config.toml", ".env", "README.md"] {
            fs::write(old.join(file), "working")?;
            fs::write(root.path().join(file), "broken")?;
        }
        fs::write(root.path().join("other"), "private")?;
        fs::write(old.join("other"), "changed")?;
        undo(root.path(), dir.path())?;
        for file in [BIN, "config.toml", ".env", "README.md"] {
            assert_eq!(fs::read_to_string(root.path().join(file))?, "working");
        }
        assert_eq!(fs::read_to_string(root.path().join("other"))?, "private");
        Ok(())
    }
    #[test]
    fn update_preference_survives_merge_and_rollback_remains_readable() {
        let template = include_str!("../../config.example.toml");
        let old = "port=9100\nretention_days=3\n[[channels]]\nguild='1'\nchannel='2'\n";
        let defaulted = merge_toml(old, template, false).unwrap();
        assert!(defaulted.contains("auto-update"));
        assert!(
            crate::config::Config::parse(&defaulted)
                .unwrap()
                .public_dashboard
        );
        let private = merge_toml(
            &format!("Enforce-Public-dashboard=Off\n{old}"),
            template,
            false,
        )
        .unwrap();
        assert!(
            !crate::config::Config::parse(&private)
                .unwrap()
                .public_dashboard
        );
        assert!(
            !crate::config::Config::parse(&defaulted)
                .unwrap()
                .auto_update
        );
        let upgraded =
            merge_toml(&format!("auto-update=On # opt in\n{old}"), template, false).unwrap();
        assert!(crate::config::Config::parse(&upgraded).unwrap().auto_update);
        assert!(upgraded.contains("# opt in"));
        let rolled_back = merge_toml(&upgraded, "port=8787", true).unwrap();
        assert!(!rolled_back.contains("auto-update"));
        assert!(!rolled_back.contains("archive_limit_mb"));
        assert!(
            !crate::config::Config::parse(&rolled_back)
                .unwrap()
                .public_dashboard
        );
        let config = crate::config::Config::parse(&rolled_back).unwrap();
        assert_eq!(config.port, 9100);
        assert_eq!(config.channels[0].channel, "2");
    }
    #[test]
    fn preserve_settings_and_adopt_new_defaults() {
        let old = "# user\r\nexport TERMINAL_TOKEN='v1:synthetic'\r\nDASHBOARD_TOKEN=\r\nOTHER=ok";
        let template = "TERMINAL_TOKEN=\nDASHBOARD_TOKEN=replace\nNEW_SETTING=default\n";
        let merged = merge_env(old, template).unwrap();
        assert_eq!(merged, format!("{old}\nNEW_SETTING=default\n"));
        assert_eq!(merge_env(&merged, template).unwrap(), merged);
        let old="port=9123 # custom\narchive_all_servers=true\n[[channels]]\nguild='42'\nchannel='99'\n[options]\ncolor='blue'\n";
        let template="port=8787\nsave_dms=false\narchive_all_servers=false\n[options]\ncolor='red'\nsize=12\n";
        let merged = merge_toml(old, template, false).unwrap();
        assert!(merged.contains("# custom"));
        let v = merged.parse::<toml::Value>().unwrap();
        assert_eq!(v["port"].as_integer(), Some(9123));
        assert_eq!(v["channels"][0]["guild"].as_str(), Some("42"));
        assert_eq!(v["options"]["color"].as_str(), Some("blue"));
        assert_eq!(v["options"]["size"].as_integer(), Some(12));
        assert_eq!(v["archive_all_servers"].as_bool(), Some(true));
        assert_eq!(v["save_dms"].as_bool(), Some(false));
        assert!(merge_toml("port=[", template, false).is_err());
    }
    #[test]
    fn failed_swap_rolls_back_and_changed_settings_abort() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_owned();
        let work = tempfile::tempdir_in(&root).unwrap();
        let new = work.path().join("new");
        fs::create_dir(&new).unwrap();
        fs::write(root.join(BIN), "previous").unwrap();
        fs::write(new.join(BIN), "replacement").unwrap();
        fs::write(root.join(".env"), "CHANGED=yes").unwrap();
        let mut plan = Prepared {
            work,
            root: root.clone(),
            version: String::new(),
            originals: vec![(".env", Some("CHANGED=no".into()))],
            files: vec![BIN],
        };
        assert!(plan.preflight().is_err());
        plan.originals.clear();
        // A second copy has no destination parent. Fail after the first rename.
        fs::create_dir(new.join("missing")).unwrap();
        fs::write(new.join("missing/file"), "test").unwrap();
        plan.files.push("missing/file");
        assert!(plan.preflight().is_ok());
        assert!(plan.apply().is_err());
        assert_eq!(fs::read_to_string(root.join(BIN)).unwrap(), "previous");
        assert_eq!(
            fs::read_to_string(root.join(".env")).unwrap(),
            "CHANGED=yes"
        );
    }

    // CI runs this test explicitly after building the platform installer. Run from a
    // private folder with a real active executable, including Windows file sharing rules.
    #[test]
    #[ignore = "requires a built installer"]
    fn upgrade_running_copy() {
        if env::var_os("MS_UPDATE_TEST_CHILD").is_some() {
            let installer = fs::read(env::var_os("MS_TEST_INSTALLER").unwrap()).unwrap();
            use super::super::{digest, verify, Offer, Updates, CURRENT, SHA256};
            let config = crate::config::Config::settings().unwrap();
            assert!(config.auto_update);
            let updates = Updates::new(config.auto_update);
            let offer = Offer {
                tag: format!("MessageSaver{CURRENT}V"),
                version: CURRENT.into(),
                size: installer.len(),
                hash: hex::encode(digest(&SHA256, &installer)),
            };
            let mut fixture = Some(offer);
            let plan = tokio::runtime::Runtime::new().unwrap().block_on(async {
                updates
                    .watch_with(
                        crate::access::Access::new(crate::access::Mode::Website),
                        std::time::Duration::from_secs(180),
                        || std::future::ready(fixture.take()),
                        async |offer| {
                            assert_eq!(updates.status().phase(), "preparing");
                            verify(offer, &installer)?;
                            Prepared::stage(&offer.version, &installer)
                        },
                    )
                    .await
            });
            assert_eq!(updates.status().phase(), "installing");
            plan.apply().unwrap();
            return;
        }
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("Test installation");
        fs::create_dir(&root).unwrap();
        let exe = root.join(BIN);
        fs::copy(env::current_exe().unwrap(), &exe).unwrap();
        let settings = "DISCORD_BOT_TOKENS=synthetic\nTERMINAL_TOKEN=v1:sample\n";
        fs::write(root.join(".env"), settings).unwrap();
        fs::write(
            root.join("config.toml"),
            "port=9012\nretention_days=4\nauto-update=On\n",
        )
        .unwrap();
        for name in [".env.example", "config.example.toml", "README.md", LAUNCHER] {
            fs::write(root.join(name), "old").unwrap();
        }
        for f in ["data", "Logs"] {
            fs::create_dir(root.join(f)).unwrap();
            fs::write(root.join(f).join("keep"), b"untouched").unwrap();
        }
        let child = Command::new(&exe)
            .current_dir(&root)
            .env("MS_UPDATE_TEST_CHILD", "1")
            .args([
                "--ignored",
                "--exact",
                "update::install::tests::upgrade_running_copy",
                "--nocapture",
            ])
            .status()
            .unwrap();
        assert!(child.success());
        let result = Command::new(&exe)
            .current_dir(&root)
            .arg("--version")
            .output()
            .unwrap();
        assert!(result.status.success());
        assert_eq!(
            String::from_utf8(result.stdout).unwrap().trim(),
            super::super::CURRENT
        );
        let merged = fs::read_to_string(root.join(".env")).unwrap();
        assert!(merged.starts_with(settings) && merged.contains("DASHBOARD_TOKEN="));
        let cfg = fs::read_to_string(root.join("config.toml"))
            .unwrap()
            .parse::<toml::Value>()
            .unwrap();
        assert_eq!(cfg["auto-update"].as_str(), Some("On"));
        assert_eq!(cfg["Enforce-Public-dashboard"].as_str(), Some("On"));
        assert_eq!(cfg["port"].as_integer(), Some(9012));
        assert_eq!(cfg["retention_days"].as_integer(), Some(4));
        assert_eq!(cfg["save_dms"].as_bool(), Some(false));
        for f in ["data", "Logs"] {
            assert_eq!(fs::read(root.join(f).join("keep")).unwrap(), b"untouched");
        }
    }
}
