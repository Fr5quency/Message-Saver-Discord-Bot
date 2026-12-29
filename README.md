# Message Saver Discord Bot · 2.2.4V

Save new Discord messages on your device in encrypted files, a local dashboard, or both. You choose the output each time you start the bot.

[Windows installer](https://github.com/Fr5quency/Message-Saver-Discord-Bot/releases/download/MessageSaver2.2.4V/MessageSaverBot-Setup.exe) · [Termux and Linux installer](https://github.com/Fr5quency/Message-Saver-Discord-Bot/releases/download/MessageSaver2.2.4V/setup-termux.sh) · [Updating an existing installation](MIGRATION.md)

**Already installed?** [Set up your tokens](#tokens) → [choose which messages to save](#recording) → [start the bot](#startup).

## Automatic updates

On 2.2.2V and 2.2.3V, choose **Update** when prompted. Those versions check every six hours. Restart once to check sooner. On 2.2.1V or earlier, install **2.2.4V** manually once. Start the installed app as usual. In modes 1–3, it checks the public GitHub Latest release at startup and every three minutes while running. New stable releases appear when GitHub has published the installer and its checksum for your platform. If offline or rate limited, the app tries again on the next check. It sends no tokens, settings or message data to GitHub. The offline viewer skips these checks.

- **Dashboard** — Sign in and choose **Update** or **Ignore** in the new version banner.
- **Windows terminal** — Choose **Yes** to update or **No** to ignore in the Windows dialog.
- **Termux or Linux terminal** — Type **U** to update or **I** to ignore, then press Enter.

**Ignore** dismisses that version until the next session. **Update** downloads the installer from this repository and checks its size and SHA-256 against GitHub. The app prepares it in a private folder while the bots keep working. Keep the terminal open. Termux and Linux require the build tools below and enough free space to compile again.

Before switching versions, the app validates the merged settings, finishes active message operations and stops all bot clients in that session. It replaces the program in the same folder, keeps existing values in `.env` and `config.toml`, adds missing defaults, and leaves `data` and `Logs` in place. Use one bot session per folder with comma-separated tokens. The offline viewer can still run separately.

**Start Message Saver again** after it closes. Confirm the new version in the menu. The app cannot recover messages missed while closed. A failed download or preparation leaves the old session running. If a file swap fails, the updater attempts to restore the previous files. Keep private backups in case of interruption.

## Installation

### Windows

1. Run `MessageSaverBot-Setup.exe`. The installer is unsigned. The Windows version includes the compiled bot.
2. Open **Start → Message Saver Bot V2 → Open Setup Folder**. The shortcut still says **V2** in 2.2.4V. The default location is `%LOCALAPPDATA%\MessageSaverBotV2`.
3. Edit the existing `.env` and `config.toml` files in that folder. Keep their exact names, without a `.txt` extension.

### Android with Termux

Install [Termux](https://f-droid.org/packages/com.termux/) and download `setup-termux.sh` to Downloads. Run these commands in Termux and grant storage access when prompted.

```bash
pkg install rust clang make curl tar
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

In 2.2.4V, option **4**, the Windows shortcut and `--logs` use the original terminal token and its saved verifier. You can browse offline without Discord credentials, a dashboard token or `config.toml`. If you use the older 2.2V build, use the **Open Protected Logs** shortcut or `--logs` for offline access.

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

In modes **1** and **3**, the first bot connection starts the hourly lock timer. In 2.2.4V the terminal locks even if every bot disconnects. The lock leaves background saving active for incoming messages. Unlocking restores the previous screen on terminals that support alternate screens. Lock your device to protect scrollback and other copies.

### Local dashboard

In modes **2** and **3**, open [http://127.0.0.1:8787](http://127.0.0.1:8787) on the same device. If you changed `port`, use that port. Keep the dashboard local. Its token stays in the tab until you lock, reload or close it. The hourly terminal lock leaves the website session active.

The dashboard shows the server, channel, author username and recording bot username with their IDs. A server nickname or display name never substitutes for the username. Webhooks use the author name Discord provides. For older messages without a saved username, the dashboard and JSON export try the latest matching username in the retained archive, then the connected bot's profile cache or Discord's user API. These names may differ from the ones in use at the time. Each request looks up at most 50 uncached accounts and waits up to three seconds. Unresolved names appear as **Username unavailable** with the ID and export as empty strings. No message history is downloaded. Statistics refresh every five seconds. Use **Search** to refresh results. New JSON downloads put each message in its own indented block inside a single array. Download again to replace an older compact export. CSV and JSON downloads use the last applied filters and allow up to 10,000 matching records.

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
- The bot saves new text while online. It excludes attachments, embed bodies and archive commands. Observed edits replace text and observed deletions remove records. Missed or out-of-order events can leave gaps or stale text. Backups, screenshots, terminal history and exports require separate cleanup.

## Building from source

Install stable Rust and a C compiler. In `Discord-Bot`, copy `.env.example` to `.env` and `config.example.toml` to `config.toml` only for a fresh setup. Configure the files above, then run `cargo test` and `cargo run --release`. On Linux you can also install a local checkout with `bash setup-termux.sh .` from the repository root. See [verification](VERIFICATION.md).
