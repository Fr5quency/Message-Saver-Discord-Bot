#!/usr/bin/env bash
# Message Saver V2.5.0 for Android (Termux) and Linux
# With no arguments, fetch the pinned source revision for this build.
# To use a trusted local checkout, run bash setup-termux.sh /path/to/repo
set -euo pipefail
umask 077
dest="${2:-$HOME/.local/share/message-saver-bot}"
if ! command -v cargo >/dev/null 2>&1 || ! command -v rustc >/dev/null 2>&1; then
  printf '%s\n' 'Install Rust and a C compiler first. In Termux run pkg install rust clang make curl tar' >&2
  exit 1
fi
work="$(mktemp -d)"
trap 'rm -rf -- "$work"' EXIT
# --stage always fetches the pinned release, never a caller-supplied checkout.
if [[ ${1:-} == --stage ]]; then
  [[ $# == 2 && ! -e "$dest" && ! -L "$dest" ]] || exit 1
  shift 2
fi
if [[ $# -gt 0 ]]; then
  root="$1"
else
  revision="12a29f2eb04024f083875fc94067e3429139b7a3"
  root="$work/source"
  mkdir "$root"
  printf '%s\n' 'Downloading Message Saver V2.5.0 source from Fr5quency on GitHub...'
  curl --fail --show-error --location --proto '=https' --proto-redir '=https' --retry 3 \
    "https://github.com/Fr5quency/Message-Saver-Discord-Bot/archive/$revision.tar.gz" \
    -o "$work/source.tar.gz"
  tar -xzf "$work/source.tar.gz" --strip-components=1 -C "$root"
fi
project="$root/Discord-Bot"
if [[ ! -f "$project/Cargo.toml" || ! -f "$project/.env.example" || ! -f "$project/config.example.toml" ]]; then
  echo 'Expected the Message Saver V2.5.0 source folder.' >&2
  exit 1
fi
if [[ -n "${TERMUX_VERSION:-}" ]]; then
  export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-1}"
  export CARGO_PROFILE_DEV_DEBUG=0
fi
printf '%s\n' 'Testing and building Message Saver V2.5.0 from source...'
cargo test --locked --manifest-path "$project/Cargo.toml" --target-dir "$work/target"
cargo build --release --locked --manifest-path "$project/Cargo.toml" --target-dir "$work/target"
mkdir -p -- "$dest"
install -m 700 -- "$work/target/release/discord_client" "$dest/discord_client.new"
mv -f -- "$dest/discord_client.new" "$dest/discord_client"
install -m 600 -- "$project/.env.example" "$dest/.env.example"
if [[ -f "$root/README.md" ]]; then
  install -m 600 -- "$root/README.md" "$dest/README.md"
fi
install -m 600 -- "$project/config.example.toml" "$dest/config.example.toml"
if [[ ! -e "$dest/.env" && ! -L "$dest/.env" ]]; then
  install -m 600 -- "$project/.env.example" "$dest/.env"
fi
if [[ ! -e "$dest/config.toml" && ! -L "$dest/config.toml" ]]; then
  install -m 600 -- "$project/config.example.toml" "$dest/config.toml"
fi
cat > "$work/start-bot.sh" <<'START'
#!/usr/bin/env bash
set -euo pipefail
umask 077
cd -- "$(dirname -- "$0")"
exec ./discord_client "$@"
START
install -m 700 -- "$work/start-bot.sh" "$dest/start-bot.sh"
printf '\nMessage Saver 2.5.0V installed to %s\n' "$dest"
printf '%s\n' 'Edit .env and config.toml in the setup folder. See README.md for all four choices.'
printf '%s\n' 'Leave TERMINAL_TOKEN blank for first setup only. Preserve any existing v1: value.'
printf '%s\n' 'By default no channels are selected. Bot DMs require save_dms = true and sender opt-in.'
printf 'Start with: bash %q\n' "$dest/start-bot.sh"
printf 'Open protected logs: bash %q --logs\n' "$dest/start-bot.sh"
printf '%s\n' 'Website only or Both uses http://127.0.0.1:8787 unless you change the port.'
printf '%s\n' 'Public HTTPS login defaults to On in Website only and Both. Set Enforce-Public-dashboard=Off in config.toml for local access only.'
printf '%s\n' 'Copy the current link from the unlocked dashboard. For the temporary link on Termux, run pkg install cloudflared.'
