# Release 2.0V — Message Saver Bot

<img width="1774" height="887" alt="Original Message Saver Bot artwork" src="https://github.com/user-attachments/assets/8fd9c5e5-c2f8-4975-9d97-80a2681bb0d3" />

**Major V2 update! Rust-powered multi-bot support with a local dashboard, SQLite storage and voluntary message archiving.**

## What's new

- Local SQLite database with duplicate prevention and configurable 1–30 day retention.
- Password-protected local web dashboard with live bot statistics, search, filters and JSON/CSV export.
- Bounded reconnect retries and asynchronous database operations.
- Official bot tokens configured locally in `.env` instead of `token.txt`.
- Explicit server/channel allowlist, member opt-in and opt-out, deletion handling and operator purge controls. No DM logging.
- Windows installer build definition, Termux/Linux installer and GitHub Actions checks.

## Run on Windows

Once the Windows build and installer checks pass, download `MessageSaverBot-Setup.exe` from the release assets and run it. It installs per-user, without administrator access. Open the setup folder from the Start menu, fill in `.env` and `config.toml`, then use the Start Bot shortcut. Do not publish an executable until compilation and installer smoke testing succeed.

## Run on Android (Termux) or Linux

Install Rust and a C compiler (in Termux: `pkg install rust clang make`). Extract the V2 source archive, open the extracted directory, and run `bash setup-termux.sh`. The installer builds and tests the local source and preserves existing local configuration. Edit the `.env` and `config.toml` files in the install directory printed by the script, then run the printed start command. Termux compatibility has not yet been verified.

## Dashboard and privacy

Open http://127.0.0.1:8787 on the same device. Only use dedicated channels with administrator approval and informed member participation. Members can use `!archive-info`, `!archive-optin`, and `!archive-optout`. Never share bot tokens, the dashboard secret or private archives. Offline events may be missed; no historical catch-up is performed.

**Release gate:** this is draft release text. Publish only after the CI builds, tests, installer smoke tests and a voluntary test-server run succeed. Keep V1 releases intact. The artwork above is the original release image, not a screenshot of the V2 dashboard.
