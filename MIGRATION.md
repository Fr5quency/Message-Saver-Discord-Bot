# Updating V2

Stop the running bot and install the updated build. Existing settings remain unchanged. The published 2.0V binary cannot read the new switch. See the [setup guide](README.md) before changing modes. Reverting to a channel list removes unlisted messages on startup, including all messages when the list is empty.

## Moving from V1 to V2

1. Stop the V1 process. Keep any authorized backups private. V2 does not import old logs.
2. Install V2 in its own directory. See [the setup guide](README.md).
3. Move official bot tokens into the local `.env` file as a comma-separated list. Remove the old `token.txt` when finished. If a token was exposed, reset it in the Discord Developer Portal.
4. Generate a separate dashboard secret. Keep the database and both configuration files out of Git.
5. Choose a mode in [the setup guide](README.md). Use `archive_all_servers = true` above all channel blocks for automatic server text archiving with administrator approval and member notice. The default requires a channel list and opt-ins.
6. Start V2, open the dashboard and follow the [test checklist](VERIFICATION.md). Remove old logs and exports when no longer authorized.

V2 no longer records private messages, member activity, attachments, embeds, audit events or edit history. In opt-in mode, removing a channel clears its messages and active permissions on restart. Opt-outs remain in effect.
