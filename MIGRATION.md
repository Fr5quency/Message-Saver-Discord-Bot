# Updating from 2.0V to 2.1V

1. Stop the bot with Ctrl+C. Keep any permitted backup of your archive private and encrypted.
2. Install [2.1V](https://github.com/Fr5quency/Message-Saver-Discord-Bot/releases/tag/MessageSaver2.1V) in the same folder. Both installers preserve your existing `.env` and `config.toml`. The older executable cannot read the new switch.
3. For automatic saving in every visible server channel, get approval and notify members in all affected servers. Add `archive_all_servers = true` near the top of `config.toml` before any `[[channels]]`. The channel list is ignored in this mode. To keep V2.0 behavior, leave the setting out or set it to false.
4. Restart the bot and check **Archive scope** in the dashboard. In automatic mode it reads **All servers**. Existing opt-outs still apply. No DM or history import is enabled.

**Before switching back**, check the channel list. On restart, opt-in mode removes unlisted messages. An empty list clears all saved messages. See the [setup guide](README.md) for details.

## Moving from V1 to V2

1. Stop the V1 process. Keep any authorized backups private. V2 does not import old logs.
2. Install V2 in its own directory. See [the setup guide](README.md).
3. Move official bot tokens into the local `.env` file as a comma-separated list. Remove the old `token.txt` when finished. If a token was exposed, reset it in the Discord Developer Portal.
4. Generate a separate dashboard secret. Keep the database and both configuration files out of Git.
5. Choose a mode in [the setup guide](README.md). Use `archive_all_servers = true` above all channel blocks for automatic server text archiving with administrator approval and member notice. The default requires a channel list and opt-ins.
6. Start V2, open the dashboard and follow the [test checklist](VERIFICATION.md). Remove old logs and exports when no longer authorized.

V2 no longer records private messages, member activity, attachments, embeds, audit events or edit history. In opt-in mode, removing a channel clears its messages and active permissions on restart. Opt-outs remain in effect.
