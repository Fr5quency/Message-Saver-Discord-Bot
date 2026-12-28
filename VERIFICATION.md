# V2 verification

The [Actions runs](https://github.com/Fr5quency/Message-Saver-Discord-Bot/actions?query=branch%3Av2-development) show the results for each build. The release job requires successful Windows and Linux checks.

- Both platforms run the SQLite checks, validate JavaScript syntax and run Cargo checks, unit tests and Clippy.
- Windows builds the optimized bot and NSIS package, installs it silently in a temporary directory, compares the installed binary against the original and tests startup with blank credentials. A second installation checks that local settings survive.
- Chrome runs the dashboard with sample API responses at desktop and mobile sizes. It checks login, paging, search, clearing filters, both downloads, purge and locking.
- Linux runs the shell installer from an isolated home directory. It downloads the pinned source revision, runs the Rust tests, builds the optimized application and checks configuration preservation and startup without credentials.

## Manual checks for a private test server

These checks require a real Discord bot and consenting participants. They are outside the automated build.

1. Confirm a private message, an excluded channel and messages before opt-in produce no archived text.
2. Run `!archive-info` and `!archive-optin` in the approved channel. Wait for the next second. Send a test message and check that the dashboard shows it once, even with two bots.
3. Verify edit, delete, opt-out, dashboard purge and restart. Confirm opting out removes earlier messages and blocks new ones until opt-in.
4. Test dashboard authentication, filters, exports and reconnection. Delete the test exports.
5. Check installation separately on a physical Android device. Linux checks alone do not verify Termux.
