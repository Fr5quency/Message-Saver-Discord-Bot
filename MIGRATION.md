# Upgrade to 2.2V

1. Stop every active copy before replacing files. Preserve any authorized backup privately on encrypted storage.
2. Install the new build in the existing folder. Your `.env`, `config.toml` and data stay in place. Compare the updated example files with your existing settings.
3. Follow the [token setup](README.md#2-set-up-your-bot-and-tokens) for Terminal or Both. Website-only users can keep their current dashboard token. For first-time terminal enrollment, leave TERMINAL_TOKEN blank. Back up .env privately after the verifier is created. Existing plaintext files are not encrypted retroactively.
4. Keep `archive_all_servers = true` for automatic server archiving. Changing it to false removes stored server messages outside your selected channel list on restart, including all server messages if the list is empty.
5. To offer DM saving, add `save_dms = true` above the first channel block. Each sender must opt in after receiving the notice. Leave it off to skip DMs.
6. Start the bot and select 1, 2 or 3. Website records from previous versions keep their IDs and gain names when new messages arrive. Modes apply to new messages. Old messages are not copied into another output.

Moving from 1.1V? Use the official bot tokens in `.env`, separated by commas. Do not upload old logs or `token.txt`. Rotate any exposed tokens. There is no automatic import of older logs.
