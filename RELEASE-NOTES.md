<img width="1774" height="887" alt="Message Saver Bot artwork" src="https://github.com/user-attachments/assets/8fd9c5e5-c2f8-4975-9d97-80a2681bb0d3" />

## Message Saver 2.5V for Windows, Android (Termux) and Linux

[Download Windows installer](https://github.com/Fr5quency/Message-Saver-Discord-Bot/releases/download/MessageSaver2.5V/MessageSaverBot-Setup.exe) · [Download Termux and Linux installer](https://github.com/Fr5quency/Message-Saver-Discord-Bot/releases/download/MessageSaver2.5V/setup-termux.sh)

## 2.5V · Security and reliability

The app and startup menu report **2.5.0**. The public login page still defaults to On in Website only and Both. For a private setup, set `Enforce-Public-dashboard = "Off"` above the first section in `config.toml`, enroll an authenticator locally, then enable public access when ready.

| Feature | What it does |
| --- | --- |
| 1. Two-factor authentication | Adds a six-digit time-based code to new remote logins. A successful setup signs out existing remote sessions. Local login still uses the dashboard token. |
| 2. Permanent HTTPS address | Runs a named Cloudflare Tunnel for your own domain. The hostname stays the same across restarts and updates. The temporary link remains available without a domain. |
| 3. Mobile alerts | Pushover can notify you of disconnects, a new version starting, low space, tunnel problems, login throttling and backup failures. It works with the dashboard closed. |
| 4. Session manager | **Security** lists each browser session, sign-in IP, reported device, sign-in time and last activity. Revoke a device to deny its next request. The local dashboard can revoke any session. Remote users can revoke remote sessions. |
| 5. Security activity | **Security** shows up to 50 recent login, failure, throttling and access events with available sign-in details. Ten failed remote attempts in one minute temporarily block new logins from that IP or shared proxy. |
| 6. Archive limit | Set **Settings → Archive limit in MiB**. Zero means unlimited. The app warns at 90% and rejects message writes that exceed the limit. It never deletes old messages to free capacity. Missed messages are not recovered later. |
| 7. Desktop startup | Optionally start the previous mode when you sign into a Windows or Linux desktop. Website mode can start unattended. Protected log modes still require the terminal token. |
| 8. Performance graphs | **Activity** shows 7 or 30 days of sampled fleet uptime, gateway latency, new errors and active archive size. Each bar represents a UTC day. Uptime is the connected fraction of bot samples during app runtime, including stopped slots. Offline hosts produce gaps. |
| 9. Automatic diagnostics | Checks config and available space, cached Discord permissions, the HTTPS route and SQLite health. Open **Bots** for the current checks and suggested fixes. SQLite quick checks run every 15 minutes and when requested. |
| 10. Maintenance | Pause public access from **Security**. Bots continue saving, local sessions stay available and remote sessions close. Resume locally. |
| 11. Emergency lockdown | Stops public access and invalidates all dashboard sessions, including the current one. The pause survives a restart. Sign back in locally and use **Resume public access** after reviewing your credentials. |
| 12. Backup verification | Before rotating any scheduled backup, the app decrypts the new snapshot into a private temporary directory, checks all authenticated blocks, parses the configuration and runs SQLite integrity checks. A failed check preserves older snapshots and records a failure. |
| 13. Connection watchdog | Checks the public version endpoint about once a minute without sending a dashboard token. After three consecutive failures, managed tunnels restart. If a helper exits, it retries with increasing delays. External proxies receive a warning and require their own recovery. |

### Set up Google Authenticator

1. On the host, open [the local dashboard](http://127.0.0.1:8787) using your configured port. Sign in and choose **Security → Set up Google Authenticator**. This button is available only locally while the second factor is off.
2. Open **Google Authenticator** by Google LLC on your phone. Tap **+ → Enter a setup key**. Other TOTP apps work with the same settings.
3. Set **Account name** to **Message Saver Dashboard**. Paste the private **Setup key** displayed by your local dashboard. Choose **Time based** and tap **Add**. The standard settings are SHA-1, six digits and 30 seconds.
4. Within five minutes, enter the current code in the local setup form and choose **Verify and enable**. If verification fails, check automatic time on both devices. Use the next code for your first remote login. Successful codes cannot be reused.
5. Open your public HTTPS link and enter both your dashboard token and the current authenticator code. Lock the dashboard before leaving a shared device.

Keep the key in a private password manager. The local enrollment saves it in `data/remote-totp`, separately from archive backups. Protect the installation folder. If you lose the phone, restore the authenticator from your saved key. For a reset, first disable public access, stop the app and move the old key file to private storage. Restart locally, enroll again and re-enable public access. An optional `DASHBOARD_TOTP_SECRET` in `.env` supplies a Base32 key when no enrollment file exists. Remove that override before resetting. Never share your setup key, app codes or dashboard token.

[Full setup instructions for IP reporting, named tunnels, mobile alerts and desktop startup](https://github.com/Fr5quency/Message-Saver-Discord-Bot/blob/MessageSaver2.5V/README.md#ip-addresses-and-devices)

### Public HTTPS dashboard

**The public login page is on by default in Website only and Both.** For local access only, set `Enforce-Public-dashboard = "Off"` in `config.toml` before starting the bot. Put the setting above any `[[channels]]` or `[[profiles]]` sections. Terminal and offline log modes never start a web server.

1. Use a long, random `DASHBOARD_TOKEN` in `.env`. Choose **2 · Website only** or **3 · Both** and leave the bot running.
2. Sign in on the host at [http://127.0.0.1:8787](http://127.0.0.1:8787) or your configured port. Under **Overview → Public dashboard**, wait for **HTTPS active** and choose **Copy HTTPS link**.
3. Save the link privately and test it on your phone over mobile data before leaving. Check the exact HTTPS address and enter your dashboard token. Never put the token in the URL. Anyone with the token can read, export or delete messages, control bots and change settings.
4. To disconnect public access, clear **Settings → Public dashboard** and save, or edit the file. The bot checks this switch every two seconds. You can always sign in locally. A remote tab checks for changes every five seconds.

```toml
Enforce-Public-dashboard = "On"
```

The app also accepts `Enforce-Public-dashboard=On` and `Enforce-Public-dashboard=Off`. A missing key defaults to On. A missing or invalid configuration file disables public access.

The automatic address is temporary. Cloudflare terminates TLS and handles token and archive traffic. Copy the new address after a restart or update. Windows x64 and supported Linux builds fetch and verify cloudflared on first use. Android Termux users should run `pkg install cloudflared`. For a fixed address, see the HTTPS proxy instructions in README.md.

Upgrading preserves your existing public access preference. Manual rollback to 2.4.1V disables public access and automatic installation, and removes the archive limit. The older release cannot enforce two-factor authentication.

### Update an existing installation

Back up your settings and logs privately first. **2.4.1V**, **2.4V**, **2.3.2V**, **2.3.1V**, **2.3V** and **2.2.4V** check at startup and every three minutes. **2.2.2V** and **2.2.3V** check every six hours or when restarted. The menu shows **2.5.0V** after upgrading. The internal version number is **2.5.0**.

- **Dashboard** — Sign in and click **Update** or **Ignore**.
- **Windows terminal** — Choose **Yes** to update or **No** to ignore.
- **Termux and Linux terminals** — Enter **U** to update or **I** to ignore.

**Ignore** hides that version for the session. **Update** downloads the installer, checks its size and SHA-256 against GitHub and prepares it while the bots continue saving. Keep the app open until it finishes. On Termux and Linux, keep the Rust build tools installed.

The app finishes pending writes, stops all bots in the session and replaces its files in the same folder. It preserves existing `.env` and `config.toml` values, fills in missing defaults and leaves your data and encrypted logs in place. For a manual update, start Message Saver again after the session closes. Messages sent while offline cannot be recovered.

### Manual installation for new users and older versions

For manual upgrades, stop all running copies first. Back up `.env`, `config.toml`, `data` and `Logs` privately. Keep your original terminal token and the existing `TERMINAL_TOKEN=v1:…` verifier. Both installers preserve existing settings.

### Windows

1. Download and run **MessageSaverBot-Setup.exe**. The installer is unsigned. For an upgrade, choose the same installation folder.
2. Open **Start → Message Saver Bot V2 → Open Setup Folder**. For a first install, follow **First setup** below.
3. Open **Start → Message Saver Bot V2 → Start Bot** and check for **2.5.0V**. Use **Open Protected Logs** to browse offline.

### Android with Termux

1. Install [Termux](https://f-droid.org/packages/com.termux/). Open it and install the build tools.

   ```bash
   pkg update
   pkg install rust clang make curl tar cloudflared sed coreutils nano
   ```

2. Download **setup-termux.sh** directly into your Termux home folder and run it. This method needs no shared storage permission.

   ```bash
   cd ~
   curl -fL https://github.com/Fr5quency/Message-Saver-Discord-Bot/releases/download/MessageSaver2.5V/setup-termux.sh -o setup-termux-2.5.0.sh && bash setup-termux-2.5.0.sh
   ```

3. Keep Termux open while the bot builds. When installation finishes, follow **First setup** if needed, then run the launcher.

   ```bash
   bash ~/.local/share/message-saver-bot/start-bot.sh
   ```

### Linux

1. Install Bash, a C compiler, Make, curl, tar and [current stable Rust with Cargo](https://rustup.rs/). On Ubuntu or Debian, install the system packages with the command below.

   ```bash
   sudo apt update
   sudo apt install build-essential curl tar sed coreutils nano
   ```

2. After installing Rust, open a new terminal and run the following as your normal user. The installer downloads the fixed 2.5V source, runs the tests and builds locally.

   ```bash
   cd ~
   curl -fL https://github.com/Fr5quency/Message-Saver-Discord-Bot/releases/download/MessageSaver2.5V/setup-termux.sh -o setup-termux-2.5.0.sh && bash setup-termux-2.5.0.sh
   ```

3. Follow **First setup** if needed, then run the launcher.

   ```bash
   bash ~/.local/share/message-saver-bot/start-bot.sh
   ```

### First setup

On Windows, edit the existing files in **Open Setup Folder**. In Termux or Linux, run these commands. In nano, save with **Ctrl+O**, press **Enter**, then exit with **Ctrl+X**.

```bash
cd ~/.local/share/message-saver-bot
nano .env
nano config.toml
```

1. In `.env`, set `DISCORD_BOT_TOKENS` to your official bot token or comma-separated bot tokens. Enable **Message Content Intent** for each bot in the [Discord Developer Portal](https://discord.com/developers/applications).
2. For **2 · Website only** or **3 · Both**, set `DASHBOARD_TOKEN` to a separate random secret. For **1 · Terminal + Logs** or **3 · Both**, leave `TERMINAL_TOKEN=` blank only for first enrollment. Create a different terminal token twice at the hidden prompt. Each local secret must use 32–128 letters, digits, underscores or hyphens. Back up the updated `.env` privately.
3. In `config.toml`, choose [which messages to save](https://github.com/Fr5quency/Message-Saver-Discord-Bot/blob/main/README.md#recording). Fresh installs record nothing until you configure a source. **Switching to selected channels removes archived server messages outside the list. An empty list removes all server messages.**

### Check the installation

The startup menu should show **Message Saver 2.5.0V**. In modes **2** and **3**, open the [local dashboard](http://127.0.0.1:8787) on the same device if using the default port. To open existing logs in Termux or Linux without starting another bot, choose **4** or run the following command.

```bash
bash ~/.local/share/message-saver-bot/start-bot.sh --logs
```

### Verification limits

Windows and Linux checks use disposable installations, synthetic data and the actual installer files. The updater test replaces a running test copy. Physical Android use, live Discord delivery and a full real-time hour remain unverified. Lock your device to protect terminal scrollback.
