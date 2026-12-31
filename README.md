# Message Saver Discord Bot · 2.5.1V

Save new Discord messages on your device in encrypted files, a token-protected dashboard, or both. You choose the output each time you start the bot.

[Windows installer](https://github.com/Fr5quency/Message-Saver-Discord-Bot/releases/download/MessageSaver2.5.1V/MessageSaverBot-Setup.exe) · [Termux and Linux installer](https://github.com/Fr5quency/Message-Saver-Discord-Bot/releases/download/MessageSaver2.5.1V/setup-termux.sh) · [Updating an existing installation](MIGRATION.md)

**Already installed?** [Set up your tokens](#tokens) → [choose which messages to save](#recording) → [start the bot](#startup).

## 2.5.1V · Forgot a token?

**Dashboard** — On the device running Message Saver, open [the local dashboard](http://127.0.0.1:8787) at your configured port and choose **Forgot dashboard token?**. Use Google Authenticator if enrolled, or choose **Get terminal code** in **Both** mode with a connected bot and an interactive console. Enter the eight digits within 90 seconds in the same tab. If the terminal is locked, type `code`, press Enter and confirm your terminal token there first. The terminal stays locked. The public HTTPS address cannot reveal tokens.

**Terminal** — At the running bot’s lock prompt, type `forgot` and press Enter. Enter a fresh Google Authenticator code if enabled. Otherwise enter your separate dashboard token. Save the displayed terminal token in a password manager and press Enter to clear it and unlock. After 30 seconds the reminder clears and the terminal stays locked. On the dashboard, Enter, hiding the tab or a 30-second timeout clears the reminder. Lock the dashboard separately when finished.

**Keep a private copy of both tokens.** Five failed attempts pause recovery for five minutes. Protect your console, authenticator and dashboard token as you would your logs. The terminal reminder uses an encrypted copy held in the running session. Existing encrypted logs and the verifier in `.env` stay unchanged. After an automatic upgrade from 2.5V, enter your original terminal token once to enable its reminder. A cold start or offline log viewer still requires the original token.

## Security and reliability

The app and startup menu report **2.5.1**. The public login page still defaults to On in Website only and Both. For a private setup, set `Enforce-Public-dashboard = "Off"` above the first section in `config.toml`, enroll an authenticator locally, then enable public access when ready.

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

### IP addresses and devices

Quick and named Cloudflare Tunnels use Cloudflare's connecting IP. A custom proxy must overwrite `X-Real-IP` with the verified client address and remove client-supplied values. Only then set `TRUST_PROXY_IP=1` in `.env` and restart. Otherwise the app reports **IP unavailable** and shares one attempt limit across the proxy. Local access shows 127.0.0.1. VPNs and mobile carriers can share or change IPs.

Browsers that report a model may show a name such as Pixel 9. Many browsers hide it, especially on iPhone. The dashboard falls back to browser and platform. These reports can be inaccurate. The local journal and session files in `data` contain this private metadata. Sessions expire after 24 hours idle or seven days total. The session lists are limited to 64 per scope. The security log shares the bounded notification journal. A closed tab can remain listed until expiration. Use **Lock dashboard** to sign out explicitly.

### Connect a permanent address

Create a remotely managed tunnel in Cloudflare Zero Trust and publish a hostname on your domain. Set the origin service to `http://127.0.0.1:8787` or your selected port. Preserve the public Host. Dedicate the tunnel to this dashboard. Keep its token in a private file outside the repository and archive. In `.env` set both values below, substituting your real domain and token file path. Then restart. Termux still needs `pkg install cloudflared`.

```dotenv
PUBLIC_DASHBOARD_URL=https://archive.example.org
CLOUDFLARE_TUNNEL_TOKEN_FILE=/absolute/private/path/tunnel-token
```

On Windows use a path such as `C:/Users/YourName/Private/tunnel-token`. To run a separate HTTPS proxy, set only the URL. For a temporary link leave both blank. Cloudflare terminates HTTPS and handles traffic. Check access over mobile data before relying on it. If your network blocks the public hostname from inside, watchdog checks may fail.

### Mobile notifications

Install Pushover and create an application in your Pushover account. The provider may charge for its app. Add `PUSHOVER_APP_TOKEN` and `PUSHOVER_USER_KEY` to the host's `.env`. Restart and choose **Security → Send test alert** locally. Leave `PUSHOVER_INCLUDE_LINK=0` for generic notices. Set it to `1` only if you want the public URL sent through Pushover when a tunnel connects. Alerts never include message content, login IPs, or dashboard and Discord tokens. Delivery needs working internet. A powered-off host cannot send an alert.

### Desktop startup and storage

Start the app normally once to save your mode. From the installation folder use the commands for your platform. The shortcut runs under your own account at desktop login. Disable it before moving the installation.

| Platform | Enable | Disable |
| --- | --- | --- |
| Windows PowerShell | `.\discord_client.exe --enable-startup` | `.\discord_client.exe --disable-startup` |
| Linux desktop with XDG autostart | `bash start-bot.sh --enable-startup` | `bash start-bot.sh --disable-startup` |

The archive limit uses `archive_limit_mb = 0` by default. Set it above all TOML sections and restart after changing it. It counts active SQLite pages and protected logs. SQLite free pages, backups, temporary files and security records are separate. Keep enough disk space for a full temporary restore during backup verification. The check validates the encrypted snapshot and database. You still need the original terminal credentials to read protected logs.


## Public HTTPS dashboard

**The public login page is on by default in Website only and Both.** For local access only, set `Enforce-Public-dashboard = "Off"` in `config.toml` before starting the bot. Put the setting above any `[[channels]]` or `[[profiles]]` sections. Terminal and offline log modes never start a web server.

1. Use a long, random `DASHBOARD_TOKEN` in `.env`. Choose **2 · Website only** or **3 · Both** and leave the bot running.
2. Sign in on the host at [http://127.0.0.1:8787](http://127.0.0.1:8787) or your configured port. Under **Overview → Public dashboard**, wait for **HTTPS active** and choose **Copy HTTPS link**.
3. Save the link privately and test it on your phone over mobile data before leaving. Check the exact HTTPS address and enter your dashboard token. Never put the token in the URL. Anyone with the token can read, export or delete messages, control bots and change settings.
4. To disconnect public access, clear **Settings → Public dashboard** and save, or edit the file. The bot checks this switch every two seconds. You can always sign in locally. A remote tab checks for changes every five seconds.

```toml
Enforce-Public-dashboard = "On"
```

The app also accepts `Enforce-Public-dashboard=On` and `Enforce-Public-dashboard=Off`. A missing key defaults to On. A missing or invalid configuration file disables public access.

**Temporary link.** With `PUBLIC_DASHBOARD_URL` blank, the bot opens an outbound [Cloudflare Quick Tunnel](https://developers.cloudflare.com/cloudflare-one/connections/connect-networks/do-more-with-tunnels/trycloudflare/). Keep the host online. No router port forwarding is needed. The login page is public and Cloudflare terminates TLS, so use this only if you trust Cloudflare to handle the token and archive traffic. The database stays on the host. A restart, update or reconnection may change the URL. Copy the new address locally and sign in again. Quick Tunnels are intended for testing and have no uptime guarantee.

- Windows x64 and Linux x64, ARM64 and ARM download the official `cloudflared` 2026.12.2 helper on first use and check its size and SHA-256 before running it. The cache lives in `.message-saver-tools`.
- In Android Termux, run `pkg install cloudflared`. Keep Termux running. If the tunnel fails, local access stays available and the bot retries. Off skips the helper entirely.

**Fixed address.** For reliable access after restarts, configure a trusted HTTPS reverse proxy on the same host with a domain and a valid certificate. Preserve the original Host, overwrite `X-Forwarded-Proto` with `https` for HTTPS requests, redirect HTTP to HTTPS and disable caching and sensitive request logging. Forward to `127.0.0.1:8787` or your selected port. Set `PUBLIC_DASHBOARD_URL=https://archive.example.org` in `.env` using your actual domain without a path or custom port, then restart. This selects the proxy instead of a Quick Tunnel. It does not configure DNS or provision a certificate. Test the link from another network.

## What's new in 2.4V

- **Recovery** restarts a crashed worker in the same mode. Three retries in five minutes prevent restart loops. Future in-app upgrades keep the previous files until the new worker starts and restore them if startup fails.
- **Archive** streams changes to the first page. **Explore** opens servers and channels. Search for exact phrases, up to 50 comma-separated author IDs, character ranges and messages with or without attachments. Only the attachment count is recorded from 2.4V onward.
- **Notifications** shows bot events, errors, backups and update history with dates, outcomes and available release notes. **Bots → Run checks** checks configuration, SQLite, disk space and cached permissions.
- **Activity** shows text and encrypted file usage by server. The dashboard warns below 512 MiB free by default.
- **Settings** adds visual controls and bot profiles with recording, DM, channel and retention limits. The advanced TOML editor remains available.
- **العربية** switches the dashboard to Arabic with a right-to-left layout. In a compatible browser, choose **Install app** or **Add to Home Screen** on the same device. The installed dashboard still needs the local bot running. It never caches your archive offline.

[Automatic updates](#automatic-updates) restart the bot in the same mode and refresh open dashboard tabs. Signed-in tabs can reconnect automatically when the address stays the same. The feature is off by default.

Open **Website only** or **Both** and sign in on the same device. The dashboard token now allows bot control, configuration changes, updates and rollback. Keep it private and lock the dashboard before leaving the device.

- **Archive** receives authenticated change events and keeps a five-second fallback. Pause freezes the view while recording continues. Resume returns to page one. Turn off **Follow newest** to hold your place. Search by text, saved username, author ID, exact message ID, server ID, channel ID, bot ID and inclusive UTC dates. Text matches are highlighted. Search uses saved names, including the latest retained name for a legacy ID. A current name available only through Discord may appear on screen without matching the username filter.
- **Bots** shows uptime for each current connection, heartbeat latency, reconnects, messages saved this session, errors and cached permission warnings. Start, stop or restart a single bot. A stopped slot stays off for this session. Missed messages cannot be recovered. Disconnected or crashed clients retry automatically with increasing delays up to five minutes. If the entire application exits, start it again. Check Message Content Intent and channel access when troubleshooting. Hidden channels may be absent from Discord’s cache.
- **Activity** groups retained dashboard messages by UTC hour, day, server or channel. Select a bar to open its records. Refresh to recalculate charts, database size, log size, backup size and free disk space. Remaining message capacity is an estimate based on average stored size. Terminal-only text stays outside the web archive.
- **Settings** offers dark, light and AMOLED black themes and a custom accent. Browser alerts require permission and an unlocked tab. The configuration editor validates `config.toml` and refuses conflicting edits. Public access changes within seconds. Other changes apply after restart. Review recording permissions and data removal before saving. Never put secrets in this file or its comments.
- **Check for updates** reads GitHub’s latest release and changelog. Manual checks are limited to one per minute. Automatic checks continue every three minutes. Rollback reinstalls the verified **2.5V** build and keeps compatible settings, data and logs. It requires network access and the same build tools as an update. Manual rollback resets automatic installation to Off and sets public access to Off. The archive limit stays in place. Bot profiles stay in place. To recover without the dashboard, stop all bots, open the setup folder and run `.\\discord_client.exe --rollback` on Windows or `bash start-bot.sh --rollback` on Termux or Linux. Restart after installation and choose **Ignore** if you want to stay on that version.

### Native alerts and encrypted backups

These options start disabled. Edit `.env` in the installation folder and restart. If you installed manually, copy missing option names from `.env.example` without replacing your current values.

- Set `DESKTOP_NOTIFICATIONS=1` for disconnect, reconnect and update alerts with the app running, even without a browser. Windows uses Windows PowerShell and the notification area. Linux needs `notify-send` and a graphical notification service. Android needs Termux:API, the `termux-api` package and notification permission. OS settings may suppress alerts. Enabling browser and native alerts together can produce duplicates.
- Set `BACKUP_PASSWORD` to a separate random 32–128 character secret using letters, numbers, underscores or hyphens. Store it privately. Set `BACKUP_INTERVAL_HOURS` to 1–720 (default 24) and `BACKUP_KEEP` to 1–100 (default 7). Keep your original `.env` and terminal token separately. Neither is included in the backup.
- The app checks the schedule at startup and every minute while recording modes are active. The first due snapshot encrypts the SQLite archive, `config.toml` and protected logs into `data/backups/archive-<timestamp>.msbackup`. Archive writes queue during a snapshot. Large archives may take time and require extra free space. Copy backups to private storage on a separate device for protection against disk loss.
- The newest configured number of backups are kept after a successful snapshot. Existing snapshots are independent copies. Deletions, opt-outs and retention changes do not modify them. Remove obsolete copies according to your privacy obligations. A password change applies to new backups only.
- To recover, run `.\\discord_client.exe --restore ".\\data\\backups\\archive-<timestamp>.msbackup"` on Windows or `bash start-bot.sh --restore "data/backups/archive-<timestamp>.msbackup"` in the installation folder on Termux or Linux. Replace the example filename with an actual backup filename. Enter the password at the hidden prompt. A private `Recovered-*` folder contains the recovered files, including readable SQLite data. The running installation remains untouched. Verify your files, respect later opt-outs and stop all bots before replacing data. Keep the original terminal token and verifier for protected logs.

## Bot profiles and recovery

Bot profile changes apply at restart. Slots start at 1 and follow the order of `DISCORD_BOT_TOKENS`. Recheck profiles when reordering tokens. A profile can restrict the global scope, never expand it. An empty profile channel list inherits the global selection. A DM still requires consent. Every bot that can see a channel must be configured appropriately. When multiple bots see a message, its first successful recording determines the slot and expiry. Older records without slot metadata use the global retention limit. A shorter retention setting can permanently delete older records at restart.

```toml
# Put global settings above all tables.
terminal_lock_minutes = 60
low_disk_mb = 512
# Optional overrides for .env. Backups require a separate BACKUP_PASSWORD.
# desktop_notifications = true
# backups = true

[[profiles]]
slot = 1
record = true
save_dms = false
retention_days = 3
channels = ["123456789012345678"]
```

Use a lock interval of 1–60 minutes. Set profile retention between 1 day and the global limit. Use **Notifications → Update history** to see installations, available updates, failures and recovery. The journal in `data/events.json` is limited to 300 entries, including at most 200 non-update events. It includes security metadata such as IP addresses, device labels, local timestamps, event types, slot numbers, versions and release notes. Keep it private.

The supervisor restarts a failed worker after 2, 4 and 8 seconds. Terminal output locks on crash recovery. Saving can resume without typing a password. Closing the entire program, stopping the supervisor or a device reboot requires starting the app again. During future in-app updates the new build must open its database and bind the dashboard if enabled. A failed startup, a crash in the initial three seconds or a startup timeout of 60 seconds triggers file recovery. A blocked version is offered for manual retry. This does not undo database changes or cover power loss. Keep separate backups.

## Automatic updates

In **2.3.2V** or later, set this in `config.toml` above any `[[channels]]` blocks and restart to enable automatic installation.

```toml
auto-update = "On"
```

The app also accepts `auto-update=On`. The default `"Off"` or an absent key keeps the **Update** and **Ignore** prompt. Both modes check for updates. With **On**, verified releases install without confirmation. The bot restarts in the same mode. Stopped bot slots stay stopped, and the terminal lock keeps its original deadline. A failed download leaves the session running with manual retry available.

**Upgrading from 2.3.1V or earlier requires one final manual start.** Select your mode and sign in again. Future automatic upgrades refresh open tabs on the same port. Unlocked tabs reconnect with a single-use code that expires in 45 seconds. Locked tabs stay locked. A changed token, a manual restart or blocked tab storage requires a new sign-in.

On 2.2.4V or 2.3V, wait up to three minutes for the prompt. On 2.2.2V and 2.2.3V, choose **Update** when prompted. Those versions check every six hours. Restart once to check sooner. On 2.2.1V or earlier, install **2.5.1V** manually once. Start the installed app as usual. In modes 1–3, it checks the public GitHub Latest release at startup and every three minutes while running. New stable releases appear when GitHub has published the installer and its checksum for your platform. If offline or rate limited, the app tries again on the next check. It sends no tokens, settings or message data to GitHub. The offline viewer skips these checks.

- **Dashboard** — Sign in and choose **Update** or **Ignore** in the new version banner.
- **Windows terminal** — Choose **Yes** to update or **No** to ignore in the Windows dialog.
- **Termux or Linux terminal** — Type **U** to update or **I** to ignore, then press Enter.

**Ignore** dismisses that version until the next session. **Update** downloads the installer from this repository and checks its size and SHA-256 against GitHub. The app prepares it in a private folder while the bots keep working. Keep the terminal open. Termux and Linux require the build tools below and enough free space to compile again.

Before switching versions, the app validates the merged settings, finishes active message operations and stops all bot clients in that session. It replaces the program in the same folder, keeps existing values in `.env` and `config.toml`, adds missing defaults, and leaves `data` and `Logs` in place. Use one bot session per folder with comma-separated tokens. The offline viewer can still run separately.

For manual updates, **start Message Saver again** after it closes. Confirm the new version in the menu. The app cannot recover messages missed while closed. A failed download or preparation leaves the old session running. If a file swap fails, the updater attempts to restore the previous files. Keep private backups in case of interruption.

## Installation

### Windows

1. Run `MessageSaverBot-Setup.exe`. The installer is unsigned. The Windows version includes the compiled bot.
2. Open **Start → Message Saver Bot V2 → Open Setup Folder**. The shortcut still says **V2** in 2.5.1V. The default location is `%LOCALAPPDATA%\MessageSaverBotV2`.
3. Edit the existing `.env` and `config.toml` files in that folder. Keep their exact names, without a `.txt` extension.

### Android with Termux

Install [Termux](https://f-droid.org/packages/com.termux/) and download `setup-termux.sh` to Downloads. Run these commands in Termux and grant storage access when prompted.

```bash
pkg install rust clang make curl tar cloudflared
termux-setup-storage
bash ~/storage/downloads/setup-termux.sh
cd ~/.local/share/message-saver-bot
```

### Linux

Install Rust, Cargo, a C compiler, curl and tar. From the folder containing the downloaded script, run the following commands.

```bash
bash setup-termux.sh
cd ~/.local/share/message-saver-bot
```

The shell installer downloads a pinned revision and builds the bot locally. Allow time and space for compilation. On both Linux and Termux, edit `.env` and `config.toml` in `~/.local/share/message-saver-bot`.

## Tokens

In the [Discord Developer Portal](https://discord.com/developers/applications), select your bot and enable **Message Content Intent** on the **Bot** page. Add the bot to your server with **View Channel** and **Send Messages** in the approved channels. Limit who can invite it and which channels it can see.

On a fresh install, open `.env`. Fill in the existing lines according to your output choice. Keep all tokens private.

| Setting | What goes here |
| --- | --- |
| `DISCORD_BOT_TOKENS` | Your official Discord bot token. For multiple bots, separate distinct tokens with commas on one line. Never use a personal account token. |
| `DASHBOARD_TOKEN` | For **2** or **3**, generate a random secret in a password manager and paste it after the equals sign. You can leave it blank for **1**. |
| `TERMINAL_TOKEN` | **Leave blank on first setup.** When you first choose **1** or **3**, the bot prompts you to create and confirm a separate token. Input is hidden. |

Use **32–128 characters** for each local token. Allowed characters are English letters, digits, `-` and `_`. Use a different secret for each purpose.

> **Already have a line starting with `TERMINAL_TOKEN=v1:`?** Keep it intact. This is the verification data the bot writes after setup. Enter your original terminal token when prompted. Back up the updated `.env` privately and keep the original token in your password manager. You need both to open protected logs.

## Recording

**A fresh installation saves no messages until you configure a source.** Open `config.toml`. Edit these settings in place above the first `[[channels]]` block. Each key should appear only once. The installer defaults are shown below.

```toml
archive_all_servers = false
save_dms = false
retention_days = 7
port = 8787
```

Choose one server mode. The DM setting is independent. Restart the bot after changing settings.

### All visible server channels

With permission from every affected server administrator, inform members about recording, access, exports, retention and how to opt out. Then change **one existing line** to `archive_all_servers = true`. No channel IDs or individual opt-in commands are required in this mode.

This covers new text from members, bots and webhooks in every server channel visible to any connected bot, including channels it gains access to later. Existing opt-outs still apply. The bot ignores the channel list for recording, but any blocks left in the file must still contain valid IDs.

### Selected channels

Keep `archive_all_servers = false`. Enable Developer Mode in Discord and copy the server and channel IDs. Add a block like this for each approved channel, keeping the quotes and replacing both example numbers.

```toml
[[channels]]
guild = "123456789012345678"
channel = "234567890123456789"
```

Members start saving their own future messages with `!archive-optin` in that channel. Bot and webhook posts are excluded in this mode.

> **Before switching back from all servers**, check your list. On startup, selected-channel mode removes archived server messages outside the list. An empty list clears all stored server messages.

### DMs sent directly to the bot

1. Set `save_dms = true` and restart. This works independently of the server mode.
2. Have the sender message the bot privately. A new sender receives a notice. Their first message is not archived.
3. After the notice, the sender can reply `!archive-optin`, wait two seconds and send a new message. They can use `!archive-optout` to stop and remove their saved messages in that DM.

The bot cannot read private conversations between other users. Disabling DM saving clears active DM opt-ins on restart. Previously saved DMs remain until expiry or purge.

## Startup

On Windows choose **Start → Message Saver Bot V2 → Start Bot**. On Linux or Termux run `bash ~/.local/share/message-saver-bot/start-bot.sh`. Enter one number when prompted.

| Number | Menu choice | What happens |
| --- | --- | --- |
| **1** | Terminal + Logs folder | Enter your terminal token. Messages print in the console and each new saved message gets an encrypted file. The website stays off. |
| **2** | Website only | Open the dashboard and enter your dashboard token. Windows closes the console after the local server starts. No new log files are created. |
| **3** | Both | Unlock the terminal first. Use the separate dashboard token in your browser. Both outputs receive new messages. |
| **4** | Open protected logs | Enter your original terminal token to browse existing files. This opens the viewer without starting another bot. |

**Check your setup.** Run `!ping` in an enabled server channel. Use `!archive-info` to check its recording mode. In selected-channel mode, send `!archive-optin` and wait two seconds. Send a new test message. Look for it in the terminal or use **Search** on the dashboard. If several bots see the same message, the archive keeps one record.

### Protected logs

In 2.4V, option **4**, the Windows shortcut and `--logs` use the original terminal token and its saved verifier. You can browse offline without Discord credentials, a dashboard token or `config.toml`. If you use the older 2.2V build, use the **Open Protected Logs** shortcut or `--logs` for offline access.

Open **Open Protected Logs** in the Windows Start menu, choose **4** in a new console, or run `bash ~/.local/share/message-saver-bot/start-bot.sh --logs`. Click a folder or file in a mouse-enabled terminal, or browse with **↑ / ↓** and press **Enter** to open an item. Press **Backspace** to go back and **Q** to quit. The viewer exits after an hour.

A new message from the Discord username `delta.user` appears in the viewer like this.

```text
Logs/
  Study group (123)/
    general (456)/
      delta.user (789).txt
```

The numbers are the server, channel and message IDs. Folders appear when the first eligible message is saved in Terminal or Both. Direct messages use the **Direct Messages** folder. The viewer lists the newest message IDs first. Older ID-only logs still open with the original terminal token. Older folder labels change on the next saved message in that location.

**Privacy** On disk, the example file is `delta.user (789).txt.locked`. Encryption protects its contents. Anyone with folder access can see usernames, folder names and IDs. Keep the installation private and inform participants. Names use the Discord username at capture time. File names replace unsupported characters with underscores.

In modes **1** and **3**, the first bot connection starts the terminal lock timer (60 minutes by default). In 2.4V the terminal locks even if every bot disconnects. The lock leaves background saving active for incoming messages. Unlocking restores the previous screen on terminals that support alternate screens. Lock your device to protect scrollback and other copies.

### Local dashboard

In modes **2** and **3**, open [http://127.0.0.1:8787](http://127.0.0.1:8787) on the same device. If you changed `port`, use that port. For remote use, see [Public HTTPS dashboard](#public-https-dashboard). The tab exchanges the dashboard token for an in-memory session. Locking, manually reloading or closing the tab clears that session. The terminal lock leaves the website session active.

The dashboard shows the server, channel, author username and recording bot username with their IDs. A server nickname or display name never substitutes for the username. Webhooks use the author name Discord provides. For older messages without a saved username, the dashboard and JSON export try the latest matching username in the retained archive, then the connected bot's profile cache or Discord's user API. These names may differ from the ones in use at the time. Each request looks up at most 50 uncached accounts and waits up to three seconds. Unresolved names appear as **Username unavailable** with the ID and export as empty strings. No message history is downloaded. Statistics refresh every five seconds. Page one refreshes live locally and every five seconds remotely unless paused. New JSON downloads put each message in its own indented block inside a single array. Download again to replace an older compact export. CSV and JSON downloads use the last applied filters and allow up to 10,000 matching records.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| Windows closes immediately | Open the setup folder, type `cmd` in the Explorer address bar, press Enter and run `discord_client.exe`. Read the error there. After choosing **2**, try the dashboard first. |
| Dashboard token error | Check its length, allowed characters and that it differs from all bot tokens. Restart after saving `.env`. |
| Terminal asks for a token again | Use your original terminal token. Never paste the saved `v1:` value into the prompt. If the verifier is missing, restore the original private backup. |
| Bot connects but nothing appears | Check Message Content Intent, channel permissions, the two recording settings and whether opt-in is required. Try a new text message after the bot connects. |

## Storage and removal

- `!archive-optout` stops saving and removes the sender’s recorded messages in the current channel or DM. Dashboard purge removes an author’s records across servers and DMs. A later opt-in applies to that conversation only.
- Set `retention_days` to 1–30 and `port` to 1024–65535. Cleanup runs at startup and every minute. Protect `.env`, `Logs` and `data/archive.sqlite` with private account permissions and encrypted storage.
- Terminal-only mode uses SQLite for names, IDs, timestamps, preferences and file tracking. Website and Both store message bodies in SQLite outside log-file encryption. Existing website records remain subject to retention. Website-only mode removes a stale encrypted copy if it receives an edit it cannot re-encrypt.
- The bot saves new text while online. It stores attachment counts, excludes attachment files and their download links, and skips embed bodies and archive commands. Links typed in messages are part of their text. Observed edits replace text and observed deletions remove records. Missed or out-of-order events can leave gaps or stale text. Backups, screenshots, terminal history and exports require separate cleanup.

## Building from source

Install stable Rust and a C compiler. In `Discord-Bot`, copy `.env.example` to `.env` and `config.example.toml` to `config.toml` only for a fresh setup. Configure the files above, then run `cargo test` and `cargo run --release`. On Linux you can also install a local checkout with `bash setup-termux.sh .` from the repository root. See [verification](VERIFICATION.md).
