# Message Saver Discord Bot · 2.2V

Save new Discord messages on your device. Choose the terminal, a local dashboard or both when you start the bot. Supports multiple official bot accounts and keeps one record when several bots receive the same message.

[Windows installer](https://github.com/Fr5quency/Message-Saver-Discord-Bot/releases/download/MessageSaver2.2V/MessageSaverBot-Setup.exe) · [Android and Linux installer](https://github.com/Fr5quency/Message-Saver-Discord-Bot/releases/download/MessageSaver2.2V/setup-termux.sh) · [Upgrade guide](MIGRATION.md)

## 1. Install or update

- **Windows** — Stop any running copy. Run the unsigned installer, then open **Start → Message Saver Bot V2 → Open Setup Folder**. The default folder is `%LOCALAPPDATA%\MessageSaverBotV2`. Reinstallation preserves local settings. Uninstalling leaves your settings and data.
- **Android / Termux** — Install [Termux](https://f-droid.org/packages/com.termux/). Run `pkg install rust clang make curl tar`, then `termux-setup-storage`. Download the shell installer and run `bash ~/storage/downloads/setup-termux.sh`.
- **Linux** — Install Rust, Cargo, a C compiler, curl and tar. From the download folder run `bash setup-termux.sh`. Both shell installs download a pinned source revision, test it and compile locally. The setup folder is `~/.local/share/message-saver-bot`.

## 2. Set up your bot and tokens

Open the [Discord Developer Portal](https://discord.com/developers/applications), select your bot and enable **Message Content Intent** on the Bot page. Grant only **View Channel** and **Send Messages** where authorized. Keep private channels inaccessible to the bot. Never use a personal Discord account token.

Edit `.env` in your setup folder, using the example as a guide. Keep these values private. For multiple bots, separate their tokens with commas. There is no fixed slot limit in the app. Available memory and Discord limits still apply.

```dotenv
DISCORD_BOT_TOKENS=replace_with_official_bot_token
DASHBOARD_TOKEN=replace_with_a_random_dashboard_secret
TERMINAL_TOKEN=
```

**Website or Both** requires a random dashboard token of 32–128 ASCII letters, digits, hyphens or underscores. Generate it with a password manager. Terminal-only users may leave the dashboard token blank.

**Terminal or Both** asks you to create a different terminal token at first launch. Leave `TERMINAL_TOKEN=` blank, generate another random 32–128 character value with the same allowed characters and enter it twice at the hidden prompts. Save the actual token in your password manager. The program stores a salt and verification value under `TERMINAL_TOKEN` in `.env`. Keep that line intact on updates. **Back up the updated .env privately. You need both the terminal token and this verifier to read your encrypted logs.**

## 3. Choose what to save

Put the settings at the top of `config.toml`, before any `[[channels]]` blocks. Never repeat the same setting. Restart after edits.

```toml
archive_all_servers = true
save_dms = false
retention_days = 7
port = 8787
```

**Automatic server archiving** saves new text from members, bots and webhooks across all channels visible to any connected bot, including newly accessible channels. There is no channel list or member opt-in requirement in this mode. Obtain permission from each server administrator, restrict who can invite the bot and notify members before enabling it. Tell them what is stored, who can read and export messages, the retention period, how to opt out and who handles deletion requests.

**Selected channels** are the default. Set `archive_all_servers = false` and add one block per permitted channel. Enable Developer Mode in Discord to copy IDs. Replace these examples with your own IDs.

```toml
[[channels]]
guild = "123456789012345678"
channel = "234567890123456789"
```

Only members who use `!archive-optin` in that channel are recorded in this mode. **Switching back to selected channels removes all stored server messages outside the list on startup. An empty list clears all server messages.**

**Direct messages** are separate and off by default. Set `save_dms = true` to let people opt in to saving text sent directly to the bot. The first DM prompts a notice. The sender must reply with `!archive-optin` before new messages are saved. Automatic server archiving never enables DMs. The bot cannot see other people's conversations. Disabling DMs stops collection and clears active DM permissions on restart. Previously saved DM records expire on schedule or can be purged.

## 4. Start and choose an output

Run **Start Bot** on Windows or `bash ~/.local/share/message-saver-bot/start-bot.sh` on Linux or Termux. Choose a number at startup.

| Choice | Terminal and files | Website |
|---|---|---|
| 1 · Terminal | Yes | Off |
| 2 · Website | Off | Yes |
| 3 · Both | Yes | Yes |

Each connection shows the bot number and name in terminal modes. The terminal asks for its own token before connecting and locks hourly while connected. Background saving continues. Unlocking restores the previous terminal view. Screen locking depends on terminal support for alternate screens. It cannot secure OS scrollback, screenshots or other copies. Lock your device when away.

## Protected Logs

Open **Start → Message Saver Bot V2 → Open Protected Logs** on Windows, select **4** in a new console, or run `bash ~/.local/share/message-saver-bot/start-bot.sh --logs` on Linux or Termux. Use the same terminal token. Browse using the arrow keys and Enter. Backspace goes up a level and Q closes the viewer. It closes automatically after an hour.

Example on disk — `Logs/Study group (ID 123)/general (ID 456)/789.txt.locked`. The viewer decrypts a single message in memory and shows it as `789.txt`. Bot DMs have their own Direct Messages folder. Windows reserves the colon, so folder labels use a space after ID. Unsupported characters are replaced and long names shortened. Folder names update on the next saved message after a rename.

Explorer can list the folders, names and IDs. Only file contents are encrypted. Existing plaintext logs from 1.1V remain outside this system. Protect old logs separately. Website-only sessions cannot rewrite a previous encrypted copy after an edit, so they remove the stale file. In Both mode the dashboard database holds a separate readable copy. Use disk encryption and a private OS account.

## Website

In website modes open [127.0.0.1:8787](http://127.0.0.1:8787) on the same device. Use your configured port if different. On Windows the console detaches in website-only mode. Keep the dashboard local. Do not forward the port. The dashboard keeps its token in tab memory until lock, reload or tab close. The hourly terminal lock does not lock the website.

The dashboard shows server and channel names with IDs. Names reflect the most recent archived message in each location. Older messages may have only IDs until the next message arrives. Search results are paginated. JSON and CSV downloads use the last applied filters with a 10,000-record limit. Delete downloaded copies separately.

## Commands and privacy

- `!ping` checks connectivity.
- `!archive-info` explains the current mode.
- `!archive-optin` allows future text in this channel or DM. Wait at least one second after opting in.
- `!archive-optout` stops saving and removes your archived messages here. The dashboard can purge an author across all servers and DMs.

Only new text is captured. Files, embed bodies, archive commands and previous versions are excluded. Edits replace saved text and observed deletions remove it. No history is imported. Events missed while offline cannot be recovered. Events received out of order can occasionally produce missing or stale records. Use 1–30 days of retention. Expiry runs at startup and every minute while running. Backups, exports and terminal history are outside this cleanup.

Use private device accounts and encrypted storage. Protect `.env`, `Logs` and `data/archive.sqlite`. Website modes store message text in local SQLite. Terminal-only mode uses SQLite for IDs, names, timestamps, preferences and file tracking. It does not add message bodies to the dashboard. Existing website records remain subject to retention.

## Building from source

Install stable Rust and a C compiler. In `Discord-Bot`, copy the example files to `.env` and `config.toml` on a fresh setup. Configure them as above. Run `cargo test` and `cargo run --release`. To install from a local checkout on Linux, run `bash setup-termux.sh .` from the repository root. See [verification](VERIFICATION.md).
