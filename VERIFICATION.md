# Verifying Message Saver 2.5.1V

[GitHub Actions](https://github.com/Fr5quency/Message-Saver-Discord-Bot/actions/workflows/rust.yml) runs Windows and Linux builds, unit tests, SQL checks and Clippy. Chrome exercises the dashboard using synthetic data at desktop and mobile widths. It checks authentication, server and channel labels, DM labels, filters, pagination, downloads, purge and locking.

The Windows job creates an NSIS installer, compares the installed executable with the build, checks blank credentials and default settings, and tests a reinstall. Linux runs the installer in an isolated home folder and checks the installed build and configuration. Unit tests simulate an expired terminal session and check terminal-only indexing, encrypted file edits and deletions, DM consent, and rejection of wrong tokens and altered data.

## Security and recovery in 2.5.1V

Use a disposable Both session. Test a terminal code before and after the lock, including approval on the locked console. Verify the code works only once in the requesting tab. Confirm that forwarded, public and cross-origin requests fail. Check that Enter clears each reminder, that a timeout leaves the console locked and that the terminal token does not appear in files. Repeat with and without an authenticator. Confirm that a code used for recovery cannot be reused for login.

Use a private test directory and a loopback HTTPS proxy. Test separate sessions, revocation, incorrect codes and replay. Enroll locally with a disposable key and an independent TOTP client. Check that remote setup is rejected and the registered secret never appears in exported settings or browser storage. Test IP reporting with trusted proxy rewriting and browser-provided model hints. Check maintenance and lockdown, including local recovery.

In a disposable desktop profile, register and remove startup and verify the previous mode launches. Check the 7- and 30-day graphs, budget warnings and rejected over-limit writes. Confirm a damaged database fails backup verification without pruning the last good snapshot. Use separate test accounts for live Pushover and managed tunnel tests. Do not send real archive contents to a test service.

## Public dashboard checks

Use disposable configuration, fake bot clients and a temporary token. Start in Website only with the public switch Off and a test HTTPS reverse proxy on loopback. Verify the local dashboard opens and the proxy gets HTTP 403. Enable the switch while running. Check the exact hostname and forwarded scheme, cross-origin rejection, invalid token handling, rate limits, separate browser sessions and one-use reload tickets. Disable it while signed in remotely. Check that public requests stop, the remote tab locks on its next poll, the link clears and the local dashboard remains usable.

The Linux test substitutes a local helper and verifies the address appears only after registration and the process exits on cancellation. The browser test uses a simulated HTTPS address. For an external deployment, verify the actual link from another network, then turn public access off and verify it closes. Never use real archive data in a tunnel test.

## 2.4V checks

Test the visual editor with a restricted profile, a shorter expiry and an invalid duplicate slot. Verify advanced filters affect both the page and downloaded results. Check the explorer, diagnostics, notification history, Arabic layout and standalone manifest. The browser suite uses synthetic responses. For a streaming test, disable fallback polling in a disposable test build and confirm a new record arrives on the first page.

In an isolated test installation with simulated clients, terminate just the worker and check the same mode resumes. Repeat with a staged test executable that passes version checks but fails at startup. Verify the original settings and program return, the history records the failure, and subsequent polls offer manual retry. Never use production credentials for fault injection.

A child process receives the restart data through an anonymous pipe for each running mode. Tests check stopped bot slots, encrypted log compatibility, locked terminals and rejected invalid handoffs. Session tests check token changes, cold starts, ticket expiry and replay. The browser test changes the version between polls and checks automatic reconnection, locked tabs and manual refresh.

Both installers check that automatic installation defaults to Off and public access defaults to On. The in-place upgrade test starts with `auto-update=On` in a disposable installation and uses a synthetic offer with the actual installer. The test checks that staging starts without user input and that the setting survives installation. Failed downloads return to manual retry. The rollback test verifies the official 2.5V installer can read the resulting configuration.

The Rust suite covers independent bot commands, connection transitions, search boundaries, chart counts, valid and conflicting configuration edits, backup rotation, wrong passwords, corruption and recovery. Browser tests simulate two viewport widths and exercise live refresh, pausing, bot commands, filters, activity charts, capacity, settings, theme switching and locking.

For a disposable installation, set a test backup password and verify a new encrypted file appears. Restore to a new folder, check SQLite integrity and verify the original files are unchanged. Test notifications with the native tools installed. Check permissions against an authorized private test server and verify stopping one bot leaves another online. Test rollback only in a disposable copy.

## Username and file checks

The dashboard endpoint test compares the web rows and the downloaded JSON array, including IDs larger than JavaScript’s safe integer range, line breaks, missing accounts, a connected bot and a username recovered from another message. The archive test checks filtered results and editing a numeric log after reading an inferred name.

Use an authorized test account with a server nickname different from its username. Save two messages in Both mode and verify the server and channel ID folders, the two username and message ID filenames, and both usernames and IDs on the dashboard. Check an older numeric file in the same folder. Try clicking and using Enter. Rename the channel, edit a message and then opt out. Confirm both files and their username records disappear. Run these checks with synthetic data only.

## Updater tests

The Rust tests check stable release selection, digest and size matching, stale requests, defaults, original tokens, channel settings and rollback. A simulated running session checks that a failed poll recovers, an ignored version stays dismissed and the next version appears. Dashboard tests introduce a release after sign-in and exercise both choices without reloading. After building each installer, CI explicitly runs the otherwise skipped `upgrade_running_copy` test with a disposable running executable. It stages the real installer in a folder containing spaces, checks the new version and merged settings, replaces the live executable and verifies synthetic data and logs remain unchanged.

Keep future installers compatible with the updater. Use a stable `MessageSaverX.Y.ZV` release tag and the same two filenames. Windows must support `/S /STAGE /D=path` without changing live shortcuts. The shell script must support `--stage path` for the pinned source. Keep `--version` and `--check-update-settings` available without a Discord login. Compare the pinned revision against the release source and test both artifacts before publishing.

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
