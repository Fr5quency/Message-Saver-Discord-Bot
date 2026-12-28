<img width="1774" height="887" alt="Message Saver Bot artwork" src="https://github.com/user-attachments/assets/8fd9c5e5-c2f8-4975-9d97-80a2681bb0d3" />

**Automatic message saving is back in 2.1V.** One setting covers every server and channel your connected bots can see, including new channels. You can keep using the V2 dashboard, search, exports and retention controls.

## Save new messages across servers

1. Stop the bot and install 2.1V below. Existing `.env` and `config.toml` files are preserved.
2. Get approval in every affected server, tell members how archiving works and restrict bot access to authorized channels. Keep your database and exports on encrypted storage.
3. In `config.toml`, change the switch to the value below. If upgrading, add the line once **above all** `[[channels]]` blocks. Keep `port` and `retention_days` in place.

```toml
archive_all_servers = true
```

4. Restart the bot. Confirm **Archive scope → All servers** on the dashboard and run `!archive-info` in a test channel.

No channel IDs or member opt-in commands are needed in automatic mode. The bot saves new text from members, bots and webhooks. It honors opt-outs, tracks edits and removes messages when it receives deletion events. It skips archive controls, DMs, files, embed bodies and empty posts. It cannot recover history from before startup or while offline.

**Prefer the existing V2 behavior?** Leave the switch off or absent. This requires a channel list and individual opt-in. Switching back deletes saved messages outside that list on restart. An empty list clears every saved message.

**Upgrading from V1?** Stop V1 first. Move your official bot tokens from `token.txt` to the private `.env` file, separated by commas. Old logs stay separate. Never upload your tokens or database.

## Run on Windows

1. Download **MessageSaverBot-Setup.exe** below and run it. The installer is unsigned.
2. From the Start menu, open **Message Saver Bot V2 → Open Setup Folder**.
3. Complete the setup below, then select **Start Bot**.

## Run on Android (Termux) or Linux

1. On Android, install [Termux](https://f-droid.org/packages/com.termux/) and run `pkg install rust clang make curl tar`. On Linux, install Rust, Cargo, a C compiler, curl and tar.
2. Download **setup-termux.sh** below. In Termux, run `termux-setup-storage` and then `bash ~/storage/downloads/setup-termux.sh`. On Linux, run `bash setup-termux.sh` from the download folder.
3. The script downloads the V2.1 Rust source from this repository and builds it on your device. Allow time and disk space for compilation.
4. Complete the setup in `~/.local/share/message-saver-bot`, then run `bash ~/.local/share/message-saver-bot/start-bot.sh`.

## First start

1. Enable **Message Content Intent** for each bot in the [Discord Developer Portal](https://discord.com/developers/applications). Grant **View Channel** and **Send Messages** in approved channels.
2. Set `DISCORD_BOT_TOKENS` and a separate, random `DASHBOARD_TOKEN` in `.env`. Choose the mode in `config.toml` as described above. See the [setup guide](https://github.com/Fr5quency/Message-Saver-Discord-Bot/blob/MessageSaver2.1V/README.md).
3. Pin a notice explaining who can access and export messages, retention and how to opt out. Start the bot and open **http://127.0.0.1:8787** on the same device.
4. Try `!ping` and `!archive-info`. Members can use `!archive-optout` to clear their saved messages and stop saving in that channel. Use `!archive-optin` to resume. The dashboard can purge an author across all servers.

## Testing and limits

Windows and Linux builds, automated database tests and installer checks passed. The dashboard also passed desktop and mobile layout checks in Chrome using sample data. Live Discord behavior and installation on an Android device have not been tested. Try a private test channel first. Edits and deletions missed while offline cannot be recovered. Exported copies must be deleted separately.
