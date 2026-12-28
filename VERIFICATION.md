# Verifying Message Saver 2.2V

[GitHub Actions](https://github.com/Fr5quency/Message-Saver-Discord-Bot/actions/workflows/rust.yml) runs Windows and Linux builds, unit tests, SQL checks and Clippy. Chrome exercises the dashboard using synthetic data at desktop and mobile widths. It checks authentication, server and channel labels, DM labels, filters, pagination, downloads, purge and locking.

The Windows job creates an NSIS installer, compares the installed executable with the build, checks blank credentials and default settings, and tests a reinstall. Linux runs the installer in an isolated home folder and checks the installed build and configuration. Unit tests simulate an expired terminal session and use temporary directories for file operations.

## Live checks for a private test environment

The following checks require a separate test installation and authorized participants.

1. Stop other copies. Try each startup choice. Verify terminal-only mode has no listening dashboard and website-only mode produces no new log files.
2. Test two bots in one channel. Check both bot names and confirm only one saved record per message. Rename a channel and post again to check the folder and dashboard labels.
3. Try selected channels and automatic server archiving. Test an inaccessible channel. Use sample text to check edits, deletions, opt-outs and author purge.
4. With DM saving off, send a DM and confirm no storage. Enable it, restart and send another. Confirm the notice comes before opt-in. Reply with `!archive-optin`, wait two seconds and send a sample. Verify `!archive-optout` removes it.
5. In Both mode, keep the bot connected for an hour. Confirm the previous screen is hidden and new text stays hidden. Verify background saves continue, the dashboard remains unlocked and an incorrect token cannot restore the previous view.
6. Test separately on a physical Android device. Linux checks do not establish Termux compatibility.
