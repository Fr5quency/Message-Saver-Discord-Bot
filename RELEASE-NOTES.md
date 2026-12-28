<img width="1774" height="887" alt="Message Saver Bot artwork" src="https://github.com/user-attachments/assets/8fd9c5e5-c2f8-4975-9d97-80a2681bb0d3" />

**Choose how you save messages with 2.2V.** Automatic server archiving from 2.1V is still available.

## What changed

- **Terminal** prints new messages and saves one encrypted file per message in named server and channel folders. SQLite tracks files and preferences without adding message bodies to the website.
- **Website** starts the redesigned local dashboard with server names, channel names and IDs. On Windows the console detaches after startup.
- **Both** keeps both outputs running. Each connected bot displays its number and name in terminal modes. The old 16-slot application limit has been removed.
- **Open protected logs** unlocks the local viewer with your terminal token. Use arrows, Enter, Backspace and Q. File contents are encrypted. Explorer still displays names and IDs.
- **Direct messages to the bot** are off by default. To offer this option, add `save_dms = true` above all channel blocks in `config.toml`. Senders receive a notice and must reply with `!archive-optin` before saving begins. Use `!archive-optout` to stop and remove saved messages in that conversation.

## Install and start

1. Stop the old bot. Download **MessageSaverBot-Setup.exe** for Windows or **setup-termux.sh** for Termux and Linux. Both installers keep your existing settings. The Windows installer is unsigned.
2. On Windows open **Start → Message Saver Bot V2 → Open Setup Folder**. In Termux or Linux use `~/.local/share/message-saver-bot`. Configure your official bot tokens in `.env`.
3. For the website set a random `DASHBOARD_TOKEN`. Leave `TERMINAL_TOKEN=` blank on first setup. Terminal and Both will prompt for a separate terminal token twice, then store a verifier in `.env`. Use 32–128 random letters, digits, hyphens or underscores for each. **Keep the original terminal token and back up the updated .env privately. Losing either can make logs unreadable.**
4. To save new text across visible server channels, set `archive_all_servers = true` once above any `[[channels]]` blocks. Obtain administrator approval and notify members first. Leave it off to use selected channels and member opt-ins. Switching back removes server messages outside the list.
5. Run **Start Bot** or `bash ~/.local/share/message-saver-bot/start-bot.sh`. Choose 1, 2 or 3. Use option 4 to open saved messages. The terminal locks hourly while connected and background saving continues. The website uses a separate login at http://127.0.0.1:8787.

[Complete setup instructions](https://github.com/Fr5quency/Message-Saver-Discord-Bot/blob/MessageSaver2.2V/README.md) · [Upgrade guide](https://github.com/Fr5quency/Message-Saver-Discord-Bot/blob/MessageSaver2.2V/MIGRATION.md)

## Testing and limits

Windows and Linux builds, installer checks, database and protected-file tests, and Chrome tests with sample data passed. Live Discord, a physical Android device and a full hour of real-time use remain untested. Older plaintext logs, exports, terminal history and the local dashboard database are outside file encryption. Use encrypted storage. Messages missed offline cannot be recovered.
