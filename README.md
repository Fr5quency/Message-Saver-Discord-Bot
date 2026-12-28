# Message Saver Discord Bot V2

A local Rust archive for voluntary, explicitly configured Discord server text channels. Supports multiple official Discord bots, SQLite, a local authenticated web dashboard, search, CSV/JSON export and short retention. Created for Fr5quency's Message-Saver-Discord-Bot.

**Privacy first:** only authorized, dedicated channels and messages from members who explicitly opt in. No direct messages, historical backfill, attachments, embed bodies, old edit versions, member tracking or audit-log scraping. The archive is not a surveillance tool. Never use it in a server without administrator approval and informed member participation.

## Setup

1. Install stable Rust and Cargo from https://rustup.rs/. On Windows, Rust's MSVC toolchain may require Visual Studio Build Tools with Desktop development with C++. On Linux, install your distribution's C compiler and build tools (bundled SQLite requires a C compiler).
2. In the Discord developer portal (https://discord.com/developers/applications), create or select your official bot application and enable Message Content Intent in the Bot settings. Only invite bots to servers where you have permission. Grant View Channel and Send Messages in the dedicated archive channels; do not grant Administrator, View Audit Log or member/presence intents. Do not use personal account tokens.
3. Open a terminal in `Discord-Bot/`. Copy `.env.example` to `.env` and `config.example.toml` to `config.toml`. On PowerShell: `Copy-Item .env.example .env; Copy-Item config.example.toml config.toml`. On Linux/macOS: `cp .env.example .env; cp config.example.toml config.toml`.
4. In `.env`, supply your official bot tokens, separated by commas, and a separate random dashboard secret. Generate one using a password manager (32 or more ASCII letters/digits), or Python: `python -c "import secrets; print(secrets.token_urlsafe(32))"`. Never upload `.env` or the database. If a real token was previously committed, reset it immediately; deleting a file does not erase Git history.
5. Configure `config.toml` with authorized guild/channel IDs. In Discord, enable Developer Mode under Advanced to copy server and channel IDs. Example (replace the illustrative IDs):

```toml
retention_days = 7
port = 8787

[[channels]]
guild = "123456789012345678"
channel = "234567890123456789"
```

Repeat the channel block for additional dedicated channels. No configured channels means no archiving. Limit retention to 1–30 days. Changes require a restart. Removing a channel from configuration purges its archive and consent records at startup.

6. Post and pin a clear notice in every allowed channel before use: what is saved (message text, user ID, server/channel ID, timestamps, first bot ID), who can view and export it, retention, and how to opt out. Use a dedicated opt-in channel rather than everyday private conversations. Inform members that the operator may have downloaded exports and provide a deletion contact.
7. From `Discord-Bot/`, run:

```sh
cargo check --all-targets
cargo test
cargo build --release
cargo run --release
```

Open **http://127.0.0.1:8787** on the same computer (or your configured port). Enter the dashboard secret. It is not the Discord token. Do not expose this HTTP service to the internet, proxy it, or use port forwarding. Keep the host computer and its user account private.

## Discord commands

Commands work only in configured guild channels:

- `!archive-info` — explains the archive and retention.
- `!archive-optin` — permits future messages in this channel to be archived. Messages created during the same second as the command are conservatively skipped. Use only after reading the channel notice.
- `!archive-optout` — stops archiving and deletes that member's stored messages in this channel. A later opt-in is required to resume.
- `!ping` — checks the bot and REST response time.

A user opting in does not give permission to collect anyone else's messages. Avoid posting other people's personal information. Bots and webhook messages are excluded. When multiple bots see the same message, the first insert wins; the archive has one row per Discord message ID. Bot counts are per process run, not lifetime metrics. A bot ID filter refers to the bot that first saved the row. Multiple bots in one channel may each reply to ping/info; consent commands are deduplicated.

## Dashboard

Local dashboard, live statistics every five seconds, message search (SQLite case folding is ASCII-oriented), server/channel/first bot filters, 50-row pagination, CSV and JSON export of up to 10,000 matching rows, and an author purge/revoke control. The latter revokes consent in all configured channels where consent exists. CSV text cells include a leading apostrophe to reduce spreadsheet formula injection risk; JSON preserves the stored text. Exports are independent files that cannot be automatically revoked by the bot. Delete exports when no longer needed. Database is stored in `data/archive.sqlite`, not encrypted by the app; use OS-level file permissions and disk encryption.

## Reliability and limitations

Serenity handles gateway reconnects; if the client exits, V2 retries with bounded exponential backoff (5–300 seconds). Invalid tokens also retry; stop the program and correct them. No historical catch-up: events missed while offline cannot be recovered, including edit/delete events. Out-of-order events and edits in the same second can occasionally leave stale or missing text; this is a best-effort live archive, not an authoritative moderation record. Use the purge control when needed. The database stores only the latest text it received, not a revision history. The dashboard filters out expired rows immediately; physical cleanup runs every minute while the app is running and at startup. Active consent and minimal revocation metadata remain while the channel is configured; no message contents are retained in consent records. SQLite secure deletion is enabled, but cannot guarantee forensic erasure or erase external backups. Stop with Ctrl+C; do not rely on the bot for emergency or critical recordkeeping.

## Development

`src/main.rs` starts the dashboard, bot clients and retention task. `src/bot.rs` handles permitted Discord events. `src/database.rs` handles SQLite and unit tests. `src/config.rs` validates local configuration. `src/dashboard.rs` exposes authenticated local APIs. `web/` contains the bundled frontend. GitHub Actions checks Rust builds and tests on Windows and Linux.

This V2 source is a draft until the supplied CI/build commands pass and you test with a private test server. Existing V1 release binaries and old log files are not migrated; treat old logs as sensitive and delete them when no longer authorized. Never commit archived messages or secrets.

## Installer builds (release preparation)

For Android Termux or Linux, extract this repository and run `bash setup-termux.sh`. The script builds and tests from the local source, installs per-user, and preserves existing `.env` and `config.toml` files. It does not start the bot automatically. Termux requires Rust and a C compiler (`pkg install rust clang make`); actual Android compatibility remains unverified.

For Windows, GitHub Actions builds the release executable and packages it with NSIS using `installer/windows.nsi`. Download the `MessageSaverBot-Windows` workflow artifact after all checks pass, and test the installer on Windows before attaching `MessageSaverBot-Setup.exe` to a release. The installer preserves existing settings and does not start the bot automatically. Uninstalling preserves credentials, configuration and archived data for explicit cleanup. `RELEASE-NOTES.md` contains draft release notes and the previous release artwork.
