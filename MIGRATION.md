# Upgrade V1 to V2 — GitHub checklist

1. Back up the original project. On GitHub, create a new branch named `v2-development` from `main`. Do not merge until tests pass.
2. From this package, copy files into your existing repository, preserving paths. Replace `README.md`, `Discord-Bot/Cargo.toml`, and `Discord-Bot/src/main.rs`.
3. Add `.gitignore`, `.github/workflows/rust.yml`, `Discord-Bot/.env.example`, `Discord-Bot/config.example.toml`, `Discord-Bot/src/bot.rs`, `Discord-Bot/src/config.rs`, `Discord-Bot/src/database.rs`, `Discord-Bot/src/dashboard.rs`, and the three files in `Discord-Bot/web/`. You may also add this `MIGRATION.md`.
4. Delete the tracked `Discord-Bot/token.txt` and `Discord-Bot/READ THIS BEFORE SETTING UP.txt`. Their replacements are `.env.example` and `README.md`. If any real Discord tokens were ever committed, reset them in the developer portal; a deletion commit does not remove them from old commits. Do not import the old V1 logs into V2.
5. From a local clone, review `git status` and `git diff` before committing. Create your local `.env` and `config.toml` from the examples (both ignored). Run `cargo check --all-targets`, `cargo test`, `cargo build --release` and `cargo run --release` from `Discord-Bot/`. Commit the generated `Cargo.lock` for repeatable application builds after a successful build. Never commit `.env`, `config.toml`, old logs or the SQLite data folder.
6. With a dedicated private test server and willing test users, validate: non-allowlisted channels never save; DMs never save; messages before opt-in never save; later opted-in messages save exactly once with two bots; edit replaces text; delete removes the row; opt-out clears records; dashboard denies invalid credentials; search and exports work; restart persists state and cleanup; purge revokes; `!ping` replies. Test reconnection by temporarily interrupting your own test connection. Do not add the bot to unrelated servers.
7. Commit to your branch, push, and inspect GitHub Actions. If green and your tests pass, open a pull request into `main`. Review the diff, then merge when satisfied. Build fresh release binaries; old V1 releases do not contain the V2 improvements. Android/Termux builds have not been tested.

## Verification performed by the package author

- Original uploaded ZIP inspected.
- JavaScript syntax checked with Node.js.
- SQLite queries checked with Python's SQLite engine using synthetic test data (see `VERIFICATION.md`).
- Rust compilation, Rust unit tests, browser behavior and live Discord gateway behavior have not been executed here because the build environment does not contain Rust/Cargo or a live test bot. CI and local commands above are required before deployment.
