<img width="1774" height="887" alt="Message Saver Bot artwork" src="https://github.com/user-attachments/assets/8fd9c5e5-c2f8-4975-9d97-80a2681bb0d3" />

**Message Saver V2 is here!** You can now search saved messages, check each bot’s connection and export results from a local dashboard.

## What changed

- SQLite keeps one copy of each message, even when two bots see it.
- Search by text, server, channel or saving bot. Export up to 10,000 matching messages as JSON or CSV.
- See live bot status, message counts and retries. Disconnected clients retry automatically.
- Choose a retention period from 1 to 30 days. The default is 7 days.
- The archive now saves text only in approved channels and only after each member opts in. DMs, attachments and earlier versions of edits are excluded.

**Upgrading from V1?** Stop V1 first. Move your official bot tokens from `token.txt` to the private `.env` file, separated by commas. Old logs stay separate. Never upload your tokens or database.

## Run on Windows

1. Download **MessageSaverBot-Setup.exe** below and run it. The installer is unsigned.
2. From the Start menu, open **Message Saver Bot V2 → Open Setup Folder**.
3. Complete the setup below, then select **Start Bot**.

## Run on Android (Termux) or Linux

1. On Android, install [Termux](https://f-droid.org/packages/com.termux/) and run `pkg install rust clang make curl tar`. On Linux, install Rust, Cargo, a C compiler, curl and tar.
2. Download **setup-termux.sh** below. In Termux, run `termux-setup-storage` and then `bash ~/storage/downloads/setup-termux.sh`. On Linux, run `bash setup-termux.sh` from the download folder.
3. The script downloads the V2 Rust source from this repository and builds it on your device. Allow time and disk space for compilation.
4. Complete the setup in `~/.local/share/message-saver-bot`, then run `bash ~/.local/share/message-saver-bot/start-bot.sh`.

## First start

1. Enable **Message Content Intent** for each bot in the [Discord Developer Portal](https://discord.com/developers/applications). Grant **View Channel** and **Send Messages** in approved channels.
2. Set `DISCORD_BOT_TOKENS` and a separate, random `DASHBOARD_TOKEN` in `.env`. Add your server and channel IDs in `config.toml`. See the [setup guide](https://github.com/Fr5quency/Message-Saver-Discord-Bot/blob/MessageSaver2.0V/README.md).
3. Pin a notice explaining who can access and export messages, retention and how to opt out. Start the bot and open **http://127.0.0.1:8787** on the same device.
4. Try `!ping` and `!archive-info`. Members can use `!archive-optin` to start saving their future messages or `!archive-optout` to stop and clear their saved messages in that channel.

## Testing and limits

Windows and Linux builds, automated database tests and installer checks passed. The dashboard also passed desktop and mobile layout checks in Chrome using sample data. Live Discord behavior and installation on an Android device have not been tested. Try a private test channel first. Edits and deletions missed while offline cannot be recovered. Exported copies must be deleted separately.
