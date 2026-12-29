# Verifying Message Saver 2.2.1V

[GitHub Actions](https://github.com/Fr5quency/Message-Saver-Discord-Bot/actions/workflows/rust.yml) runs Windows and Linux builds, unit tests, SQL checks and Clippy. Chrome exercises the dashboard using synthetic data at desktop and mobile widths. It checks authentication, server and channel labels, DM labels, filters, pagination, downloads, purge and locking.

The Windows job creates an NSIS installer, compares the installed executable with the build, checks blank credentials and default settings, and tests a reinstall. Linux runs the installer in an isolated home folder and checks the installed build and configuration. Unit tests simulate an expired terminal session and check terminal-only indexing, encrypted file edits and deletions, DM consent, and rejection of wrong tokens and altered data.

## Live checks for a private test environment

The following checks require a separate test installation and authorized participants.

1. Stop other copies. Try modes 1, 2 and 3 separately. Verify terminal-only mode has no listening dashboard and website-only mode produces no new log files.
2. Test two bots in one channel. Check both bot names and confirm only one saved record per message. Rename a channel and post again to check the folder and dashboard labels.
3. Try selected channels and automatic server archiving. Test an inaccessible channel. Use sample text to check edits, deletions, opt-outs and author purge.
4. With `save_dms = false`, send a DM and confirm no storage. Set `save_dms = true` above all `[[channels]]` blocks, restart and send another. Confirm the notice comes before opt-in. Reply with `!archive-optin`, wait two seconds and send a sample. Verify `!archive-optout` removes it.
5. In Both mode, keep the bot connected for an hour. Confirm the previous screen is hidden and new text stays hidden. Verify background saves continue, the dashboard remains unlocked and an incorrect token cannot restore the previous view.
6. Disconnect all bots just before the deadline and verify the previous screen is hidden on time. Reconnecting must leave the screen locked until you authenticate.
7. Open **4 · Open protected logs** in a second console. Verify the terminal token unlocks the viewer, the dashboard token fails, and the matching `.txt.locked` file appears as `.txt` in the viewer. Check the Windows **Open Protected Logs** shortcut and the `--logs` shell argument where applicable.
8. With a disposable copy of the enrolled verifier and synthetic logs only, omit the dashboard token, Discord tokens and `config.toml`. Check that option 4 opens the same viewer as `--logs`.
9. Test separately on a physical Android device. Linux checks do not establish Termux compatibility.
