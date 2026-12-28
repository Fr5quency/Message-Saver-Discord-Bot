#!/usr/bin/env bash
# Message Saver V2: build from an extracted, trusted source archive.
# Run: bash setup-termux.sh [repository directory] [install directory]
set -euo pipefail
umask 077
root="${1:-$(cd -- "$(dirname -- "$0")" && pwd)}"
project="$root/Discord-Bot"
dest="${2:-$HOME/.local/share/message-saver-bot}"
if [[ ! -f "$project/Cargo.toml" || ! -f "$project/.env.example" || ! -f "$project/config.example.toml" ]]; then
  printf '%s\n' 'Extract the V2 source ZIP, then pass its repository directory to this script.' >&2
  exit 1
fi
if ! command -v cargo >/dev/null 2>&1; then
  printf '%s\n' 'Install Rust and a C compiler first. On Termux: pkg install rust clang make' >&2
  exit 1
fi
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
printf '%s\n' 'Testing and building Message Saver V2 from local source...'
cargo test --manifest-path "$project/Cargo.toml" --target-dir "$work/target"
cargo build --release --manifest-path "$project/Cargo.toml" --target-dir "$work/target"
mkdir -p -- "$dest"
install -m 700 -- "$work/target/release/discord_client" "$dest/discord_client"
install -m 600 -- "$project/.env.example" "$dest/.env.example"
install -m 600 -- "$project/config.example.toml" "$dest/config.example.toml"
if [[ ! -e "$dest/.env" && ! -L "$dest/.env" ]]; then
  install -m 600 -- "$project/.env.example" "$dest/.env"
fi
if [[ ! -e "$dest/config.toml" && ! -L "$dest/config.toml" ]]; then
  install -m 600 -- "$project/config.example.toml" "$dest/config.toml"
fi
cat > "$dest/start-bot.sh" <<'START'
#!/usr/bin/env bash
set -euo pipefail
umask 077
cd -- "$(dirname -- "$0")"
exec ./discord_client
START
chmod 700 -- "$dest/start-bot.sh"
printf '\nInstalled to %s\n' "$dest"
printf '%s\n' 'Edit .env and config.toml locally before starting. Use only voluntary, disclosed archive channels. No DMs are collected.'
printf 'Start with: bash %q\n' "$dest/start-bot.sh"
printf '%s\n' 'Dashboard (same device): http://127.0.0.1:8787'
