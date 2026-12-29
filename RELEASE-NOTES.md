<img width="1774" height="887" alt="Message Saver Bot artwork" src="https://github.com/user-attachments/assets/8fd9c5e5-c2f8-4975-9d97-80a2681bb0d3" />

**Message Saver 2.2V** lets you choose where new messages go each time you start the bot. The local dashboard shows server and channel names with IDs. The terminal shows each connected bot’s number and name.

[Setup guide](https://github.com/Fr5quency/Message-Saver-Discord-Bot/blob/main/README.md) · [Upgrade guide](https://github.com/Fr5quency/Message-Saver-Discord-Bot/blob/main/MIGRATION.md) · [Troubleshooting](https://github.com/Fr5quency/Message-Saver-Discord-Bot/blob/main/README.md#troubleshooting)

## Install and configure

1. Stop the old bot. Download **MessageSaverBot-Setup.exe** for Windows or **setup-termux.sh** for Linux and Android with Termux. The Windows installer is unsigned. Both installers preserve existing settings.
2. Open **Start → Message Saver Bot V2 → Open Setup Folder** on Windows or `~/.local/share/message-saver-bot` on Linux and Termux. In `.env`, put your official bot tokens in `DISCORD_BOT_TOKENS`, separated by commas. Enable **Message Content Intent** for each bot.
3. For **Website only** or **Both**, set `DASHBOARD_TOKEN`. For first-time terminal setup, leave `TERMINAL_TOKEN=` blank. Enter a separate terminal token twice when prompted. Each local token must contain 32–128 ASCII letters, digits, hyphens or underscores. **Keep the original terminal token and back up the updated .env privately.** If a `v1:` value is already present, preserve it.
4. Choose your sources in `config.toml` before starting. Edit existing keys above any `[[channels]]` blocks.

## What gets saved

Both switches default to **false**. A fresh install has no active channels.

- **Selected channels** require a channel list and `!archive-optin` in each channel.
- **All visible server channels** use `archive_all_servers = true`. Obtain administrator approval and notify members first. This mode needs no channel list or member opt-in. Switching back removes stored server messages outside the list, including all server messages if the list is empty.
- **DMs sent to the bot** require `save_dms = true` separately. The sender receives a notice and must reply `!archive-optin` before future text is saved. Use `!archive-optout` to stop and remove saved messages in that conversation.

## Startup menu

Run **Start Bot** on Windows or `bash ~/.local/share/message-saver-bot/start-bot.sh` on Linux and Termux.

| Choice | What it does |
| --- | --- |
| 1 · Terminal + Logs folder | Prints messages and saves individual encrypted files. No website. |
| 2 · Website only | Starts the [local dashboard](http://127.0.0.1:8787) on the default port. The Windows console closes after startup. |
| 3 · Both | Runs both outputs with separate logins. |
| 4 · Open protected logs | Uses your terminal token to browse existing files without starting another bot. |

The terminal locks hourly while connected. Background saving continues and the dashboard stays signed in. Use the viewer to read `.txt.locked` files. Explorer still shows names and IDs. File encryption excludes the dashboard database, exports, terminal history and old plaintext logs.

## Testing and limits

Windows and Linux builds, installer checks, database and protected-file tests, and Chrome tests with sample data passed. Live Discord, a physical Android device and a full hour of real-time use remain untested. Messages missed offline cannot be recovered.
