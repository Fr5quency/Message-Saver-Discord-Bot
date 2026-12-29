<img width="1774" height="887" alt="Message Saver Bot artwork" src="https://github.com/user-attachments/assets/8fd9c5e5-c2f8-4975-9d97-80a2681bb0d3" />

## Message Saver 2.2.3V for Windows, Android (Termux) and Linux

[Download Windows installer](https://github.com/Fr5quency/Message-Saver-Discord-Bot/releases/download/MessageSaver2.2.3V/MessageSaverBot-Setup.exe) · [Download Termux and Linux installer](https://github.com/Fr5quency/Message-Saver-Discord-Bot/releases/download/MessageSaver2.2.3V/setup-termux.sh)

### Usernames in protected logs and on the dashboard

New messages in **Terminal + Logs** or **Both** are organized by server, channel and author. For example, the protected viewer shows the following.

```text
Logs/
  Study group (123)/
    general (456)/
      delta.user (789).txt
      delta.user (790).txt
```

- Click a folder or file in a supported terminal, or use **↑ / ↓** and **Enter**. Press **Backspace** to go back.
- The dashboard shows the author's Discord username beside their ID and the recording bot's username beside its ID. Usernames are captured when a message is saved. Server nicknames and profile display names are excluded.
- Earlier numeric log files still open. Older messages without stored usernames show IDs only. No history is downloaded.

**Privacy note** — The disk file is `delta.user (789).txt.locked`. Message contents stay encrypted, but usernames and IDs are visible to anyone who can list the files. Keep your setup folder private.

### Update from 2.2.2V

Back up `.env`, `config.toml`, `data` and `Logs` privately. The installed bot checks for releases at startup and every six hours. Keep the app open while the update runs.

- **Dashboard** — Sign in and click **Update** or **Ignore**.
- **Windows terminal** — Choose **Yes** to update or **No** to ignore.
- **Termux and Linux terminals** — Enter **U** to update or **I** to ignore.

**Ignore** hides that version for the session. **Update** downloads the installer, checks its size and SHA-256 against GitHub and prepares it while the bots continue saving. Keep the app open until it finishes. On Termux and Linux, keep the Rust build tools installed.

The app finishes pending writes, stops all bots in the session and replaces its files in the same folder. It preserves existing `.env` and `config.toml` values, fills in missing defaults and leaves your data and encrypted logs in place. **Start Message Saver again after the session closes.** Messages sent while offline cannot be recovered.

### Manual installation for new users and older versions

For manual upgrades, stop all running copies first. Back up `.env`, `config.toml`, `data` and `Logs` privately. Keep your original terminal token and the existing `TERMINAL_TOKEN=v1:…` verifier. Both installers preserve existing settings.

### Windows

1. Download and run **MessageSaverBot-Setup.exe**. The installer is unsigned. For an upgrade, choose the same installation folder.
2. Open **Start → Message Saver Bot V2 → Open Setup Folder**. For a first install, follow **First setup** below.
3. Open **Start → Message Saver Bot V2 → Start Bot** and check for **2.2.3V**. Use **Open Protected Logs** to browse offline.

### Android with Termux

1. Install [Termux](https://f-droid.org/packages/com.termux/). Open it and install the build tools.

   ```bash
   pkg update
   pkg install rust clang make curl tar sed coreutils nano
   ```

2. Download **setup-termux.sh** directly into your Termux home folder and run it. This method needs no shared storage permission.

   ```bash
   cd ~
   curl -fL https://github.com/Fr5quency/Message-Saver-Discord-Bot/releases/download/MessageSaver2.2.3V/setup-termux.sh -o setup-termux-2.2.3.sh && bash setup-termux-2.2.3.sh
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

2. After installing Rust, open a new terminal and run the following as your normal user. The installer downloads the fixed 2.2.3V source, runs the tests and builds locally.

   ```bash
   cd ~
   curl -fL https://github.com/Fr5quency/Message-Saver-Discord-Bot/releases/download/MessageSaver2.2.3V/setup-termux.sh -o setup-termux-2.2.3.sh && bash setup-termux-2.2.3.sh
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

The startup menu should show **Message Saver 2.2.3V**. In modes **2** and **3**, open the [local dashboard](http://127.0.0.1:8787) on the same device if using the default port. To open existing logs in Termux or Linux without starting another bot, choose **4** or run the following command.

```bash
bash ~/.local/share/message-saver-bot/start-bot.sh --logs
```

### Verification limits

Windows and Linux checks use disposable installations, synthetic data and the actual installer files. The updater test replaces a running test copy. Physical Android use, live Discord delivery and a full real-time hour remain unverified. Lock your device to protect terminal scrollback.
