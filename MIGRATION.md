# Moving from V1 to V2

1. Stop the V1 process. Keep any authorized backups private. V2 does not import old logs.
2. Install V2 in its own directory. See [the setup guide](README.md).
3. Move official bot tokens into the local `.env` file as a comma-separated list. Remove the old `token.txt` when finished. If a token was exposed, reset it in the Discord Developer Portal.
4. Generate a separate dashboard secret. Keep the database and both configuration files out of Git.
5. Add a dedicated channel to `config.toml`. Review the privacy notice with members. Existing users must explicitly opt in.
6. Start V2, open the dashboard and follow the [test checklist](VERIFICATION.md). Remove old logs and exports when no longer authorized.

V2 no longer records private messages, member activity, attachments, embeds, audit events or edit history. Removing a channel from configuration clears its messages and preferences on restart.
