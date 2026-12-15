# Last.fm for honeyamp

Share the current track on your Last.fm profile and add plays to your listening history. Sharing starts only when you run the sharing action or enable automatic startup. Native plugins can access your files and network beyond the listed permissions.

## Install on macOS or Linux

[Install Rust](https://rustup.rs/). [Download the source](https://github.com/archhaze24/honeyamp-plugins/archive/refs/heads/feat/lastfm.zip) on the computer that runs honeyamp and extract it. Open Terminal, type `cd `, drag the extracted folder into Terminal and press Enter. Run these commands.

```sh
cargo build --locked --release -p honeyamp-lastfm
cargo run --locked --release -p honeyamp-lastfm --example package-lastfm
```

The second command creates `lastfm.hamp` and refuses to overwrite an existing file. In Settings → Plugins → Installed, choose **Install from file…**, select the package and review its permissions. Click **Install**, then select Last.fm and choose **Allow and enable**.

## Try it without an account

In honeyamp, press `:`, type `plugin archhaze.lastfm preview` and press Enter. Play a local track longer than 30 seconds with a title and artist. Hover over the Last.fm indicator on the player bar. Pause for ten seconds, resume and listen to half the track or four minutes, whichever comes first. "Eligible plays" should reach one. Seeking ahead should not count as listening. Repeat the command to stop. This test never contacts Last.fm or saves plays.

## Connect your account

[Register a Last.fm API application](https://www.last.fm/api/account/create). On macOS, unlock Keychain. On Linux, unlock Secret Service and install `/usr/bin/secret-tool` from `libsecret-tools`. Linux requires the standard user session bus.

From the same repository root and user account, run `target/release/honeyamp-lastfm login`. Enter the API key and shared secret at the hidden prompts. Approve access in the browser, then press Enter in the terminal. The plugin stores the credentials and session in the system credential store. Sign in again if Last.fm revokes access.

Enable network access in honeyamp. Run `:plugin archhaze.lastfm share` to start sharing or repeat it to stop. For future sessions, enable **Start sharing when honeyamp opens** in the plugin settings. On players that do not report network access, uploads stay off unless you enable **Allow direct uploads on older players**. This option bypasses the older player's network switch. Terminal login uses its own connection.

## What gets sent

The plugin sends the artist, title, album when available and duration to Last.fm over HTTPS. It sends the start time with each history entry. [Last.fm counts a play](https://www.last.fm/api/scrobbling) for tracks longer than 30 seconds after half the duration or four minutes, whichever comes first. The plugin counts from when it starts watching. It skips external players and tracks without an artist, title or duration.

Older players only report positions. The plugin estimates listening time twice a second. It can miss short intervals or mistake a seek from the end back to the start for a repeat.

While sharing is active, eligible plays go into a private file in the plugin data folder. The file contains unencrypted track details and start times. The plugin retries pending plays in order after network failures, even after restart. A lost acknowledgement can cause a duplicate. Current track updates are never queued. Run `:plugin archhaze.lastfm status` to check the queue. At 2,000 pending plays, the service stops on the next eligible play.

Stop sharing before running either terminal command.

* `target/release/honeyamp-lastfm clear` discards pending plays and resets the rejection count.
* `target/release/honeyamp-lastfm logout` also removes the saved credentials. Run it before uninstalling. To revoke access on Last.fm, visit [Connected applications](https://www.last.fm/settings/applications).
