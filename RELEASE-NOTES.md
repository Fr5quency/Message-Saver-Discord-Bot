<img width="1774" height="887" alt="Message Saver Bot artwork" src="https://github.com/user-attachments/assets/8fd9c5e5-c2f8-4975-9d97-80a2681bb0d3" />

## Message Saver 2.2.1V for Windows

- **Open protected logs** from option 4 or the Start menu using the original terminal token and saved verifier. Neither route requires a dashboard token, a Discord connection, bot credentials or `config.toml`.
- The **hourly terminal lock** now hides the previous screen even if all bots disconnect after the first connection. A reconnect cannot extend the deadline. A failed login prompt no longer requests restoration of the old screen.
- Saving continues while the terminal is locked. The dashboard session stays independent. Messages missed while disconnected cannot be recovered.

### Update Windows

1. Stop the old bot. Back up `.env`, `config.toml`, `data` and `Logs` privately. Keep the original terminal token and the existing `TERMINAL_TOKEN=v1:…` verifier.
2. Run the unsigned **MessageSaverBot-Setup.exe** in the same installation folder. Existing settings and encrypted files are compatible.
3. Open **Start → Message Saver Bot V2 → Start Bot** and check for **2.2.1V**. Use **Open Protected Logs** to browse offline.

[First setup](https://github.com/Fr5quency/Message-Saver-Discord-Bot/blob/main/README.md) · [Upgrade guide](https://github.com/Fr5quency/Message-Saver-Discord-Bot/blob/main/MIGRATION.md) · [Termux and Linux remain on 2.2V](https://github.com/Fr5quency/Message-Saver-Discord-Bot/releases/tag/MessageSaver2.2V)

### Verification limits

Tests simulate deadline expiry and check background saves with synthetic messages. Live Discord delivery, a full hour of use and screen restoration in each Windows terminal still need hands-on verification. Lock your device to protect scrollback.
