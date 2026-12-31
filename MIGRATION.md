# Updating Message Saver to 2.5.1V

For a first installation, use the [setup guide](README.md#installation).

## Upgrade from 2.5V

Back up `.env`, `config.toml`, `data` and `Logs` privately. Choose **Update** and reopen the bot after a manual installation. Automatic updates keep your running mode. If your session began before 2.5.1V, sign in with the original terminal token at the next lock or restart to enable its reminder. A session inherited from an older version can unlock after verification but cannot display a token it never received. See [token recovery](README.md#251v--forgot-a-token).

Manual rollback to 2.5V keeps the archive limit and turns off public access and automatic installation.

## Upgrade from 2.4.1V

Keep your original `.env`, `config.toml`, `data` and `Logs` folders private. Existing On and Off preferences survive an in-place upgrade. The public login page defaults to On when unspecified. To enroll before remote use, set `Enforce-Public-dashboard = "Off"` in 2.4.1V first. Use **Update**, then reopen once for a manual update. An automatic installation resumes your mode. A changed HTTPS link or expired session requires a new sign-in.

After installing, follow the [Google Authenticator instructions](README.md#set-up-google-authenticator). The archive limit defaults to unlimited. Mobile alerts, named tunnels, two-factor authentication and login startup are opt-in. Review the [security log privacy information](README.md#ip-addresses-and-devices). For Termux, run `pkg install cloudflared` if needed.

## Upgrade from 2.4V or 2.3.2V

With auto-update enabled the existing updater can install 2.5.1V and resume your mode and unlocked tabs. With manual updates select **Update** and relaunch once. The internal version and startup menu use **2.5.1**. Recovery supervision covers future updates after 2.5.1V is installed.

Existing channel rules and consent settings remain in effect. Profiles are optional. Older messages lack attachment metadata and keep using global retention. See [profiles and recovery](README.md#bot-profiles-and-recovery) before changing token order or downgrading.

## Upgrade from 2.3.1V

Keep your existing auto-update preference. After 2.3.1V finishes installing 2.5.1V, reopen the app once, choose your mode and sign in again. Future [automatic updates](README.md#automatic-updates) restart in that mode. Leave the dashboard open on the same port to reconnect. A locked tab stays locked.

## Upgrade from 2.3V or 2.2.4V

Install 2.5.1V before adding `auto-update` to your settings. Older versions reject this key. The in-app updater adds `auto-update = "Off"` to existing configurations. Manual installs preserve your file and default to Off if the key is missing. [Enable automatic installation](README.md#automatic-updates) if desired.

Choose **Update** when prompted. Keep the app open until the update finishes, then restart. The menu displays **2.5.1V** and the executable reports **2.5.1**. Existing settings, recording scope and protected logs stay in place. Backups and native notifications are opt-in. The dashboard token now controls bots and settings. See [new controls, backup recovery and rollback](README.md#whats-new-in-24v).

## Upgrade from 2.2.2V or 2.2.3V

These versions check at startup and every six hours. Restart once to check immediately or wait for the next check. After this upgrade, Message Saver checks every three minutes while running. Sign in to the dashboard in Website mode or unlock the terminal to act on the prompt.

Back up your settings and logs privately. Use **Update** in the dashboard, **Yes** in the Windows dialog, or **U** then **Enter** in the Termux or Linux terminal. Wait for the session to close, then reopen the bot. The menu should show **2.5.1V**.

Old numeric log files stay readable. The app adds a username index when starting a bot session. New encrypted filenames include the author username and message ID, so anyone who can list files can see them. Old records keep their original IDs. The dashboard and new JSON downloads can use a later username for an older ID if available. Export again to get the new multiline format. No historical Discord messages are fetched.

## Manual installation

1. Stop all running copies. Use **Ctrl+C** in an active terminal. If Windows detached the console in Website mode, close the relevant `discord_client.exe` process in Task Manager.
2. Back up your existing `.env`, `config.toml`, `data` and `Logs` privately on encrypted storage. Preserve the original terminal token separately if you already set one.
3. From 2.2.1V or earlier, install [2.5.1V](https://github.com/Fr5quency/Message-Saver-Discord-Bot/releases/tag/MessageSaver2.5.1V) once in the existing folder. Use `MessageSaverBot-Setup.exe` on Windows or `bash setup-termux.sh` on Termux and Linux. Existing configuration files are preserved. Compare the new examples with your settings.
4. For later updates, use the [in-app prompt](README.md#automatic-updates). It carries existing values forward, including the terminal verifier and channel list, and fills in missing defaults. Keep the app open while it prepares the update. After a manual update, launch the bot again.

## Check your settings before restarting

| Setting | What to keep or change |
| --- | --- |
| `DISCORD_BOT_TOKENS` | Keep your distinct official bot tokens on one comma-separated line. |
| `DASHBOARD_TOKEN` | Keep your existing dashboard token for **Website only** or **Both** if it meets the [token requirements](README.md#tokens). |
| `TERMINAL_TOKEN` | Leave blank or absent for the first **Terminal** or **Both** setup. Create the terminal token twice at the hidden prompts. Once the bot writes a `v1:` value, preserve that line and back up the updated `.env`. |
| `archive_all_servers` | Keep `true` if you already use automatic archiving with authorization and notice. False or absent selects the channel list and requires individual opt-ins. |
| `save_dms` | False or absent keeps DM saving off. Set it to `true` to offer [sender opt-in for DMs](README.md#dms-sent-directly-to-the-bot). |

Put both recording switches above any `[[channels]]` blocks in `config.toml`. Keep one copy of each setting. **Switching to selected channels deletes server messages outside the list on restart. An empty list clears all server messages.**

## Start Message Saver

Choose **1** for Terminal + Logs folder, **2** for Website only or **3** for Both. **4** opens protected logs without running a bot. Follow the [startup check](README.md#startup). The output choice applies to new messages. Existing dashboard messages are not copied into encrypted files. Older records gain location names as new messages arrive.

## If you previously used plain text logs

Move official bot tokens into `.env` and rotate any exposed tokens. Keep earlier plaintext files private and separate. The viewer reads encrypted files from 2.2V through 2.5.1V. It does not import or encrypt earlier logs. If a previous 2.2V installation already has protected logs, restore its original `.env` verifier before attempting to unlock them.
