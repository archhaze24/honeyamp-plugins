# Last.fm for honeyamp

Share the current track on your Last.fm profile and add plays to your listening history. Sharing starts only when you run the sharing action or enable automatic startup. Native plugins can access your files and network beyond the listed permissions.

Live sharing is experimental. You can [try the offline test](journeys/lastfm.md#z02) without a subscription.

## Install from the catalog

Version 0.1.3 uses a new plugin ID. If you used an earlier version, check `:plugin archhaze.lastfm status`. Let the old plugin send pending plays until the queue is empty. If sharing is running, stop it with `:plugin archhaze.lastfm share`. If you signed in, run `honeyamp-lastfm logout` with the old utility before uninstalling the old plugin. If needed, rebuild the utility from the [0.1.2 source](https://github.com/archhaze24/honeyamp-plugins/archive/780a2e026705249afa69e7701f248a5425052ca9.zip) using the build command below. The new plugin has a separate queue and settings. Sign in again with the new utility.

In Settings → Network, allow network access. In Settings → Plugins → Catalog, connect the official catalog or refresh it under Sources. Select Last.fm (experimental), review the permissions, then choose **Allow and enable** and **Install**. The package supports Windows and Linux on x64 and macOS on Intel and Apple Silicon.

## Build from source

[Install Rust](https://rustup.rs/). [Download the source](https://github.com/archhaze24/honeyamp-plugins/archive/refs/heads/main.zip) on the computer that runs honeyamp and extract it. Open Terminal, type `cd `, drag the extracted folder into Terminal and press Enter. Run these commands.

```sh
cargo build --locked --release -p honeyamp-lastfm
cargo run --locked --release -p honeyamp-lastfm --example package-lastfm
```

The second command creates `lastfm.hamp`. Rename any previous package before running it. In Settings → Plugins → Installed, choose **Install from file…**, select the package and review its permissions. Leave **Allow and enable** checked and click **Install**.

## Try it without an account

In honeyamp, press `:`, type `plugin honeyamp.lastfm preview` and press Enter. Play a local track longer than 30 seconds with a title and artist. Hover over the Last.fm indicator on the player bar. Pause for ten seconds, resume and listen to half the track or four minutes, whichever comes first. "Eligible plays" should reach one. Seeking ahead should not count as listening. Repeat the command to stop. This test never contacts Last.fm or saves plays.

## Connect your account

Last.fm requires an active Pro subscription to create and use API keys. [Register a Last.fm API application](https://www.last.fm/api/account/create). On macOS, unlock Keychain. On Linux, unlock Secret Service and install `/usr/bin/secret-tool` from `libsecret-tools`. Linux requires the standard user session bus.

Catalog users also need the login utility. Follow the source instructions above through `cargo build`. From the repository root, run `target/release/honeyamp-lastfm login` or `target\release\honeyamp-lastfm.exe login` on Windows. Enter the API key and shared secret at the hidden prompts. Approve access in the browser, then press Enter in the terminal. The plugin stores the credentials and session in the system credential store. Sign in again if Last.fm revokes access.

Enable network access in honeyamp. Run `:plugin honeyamp.lastfm share` to start sharing or repeat it to stop. For future sessions, enable **Start sharing when honeyamp opens** in the plugin settings. Uploads stay off if the player cannot report network access. Terminal login uses its own connection.

## What gets sent

The plugin sends the artist, title, album when available and duration to Last.fm over HTTPS. It sends the start time with each history entry. [Last.fm counts a play](https://www.last.fm/api/scrobbling) for tracks longer than 30 seconds after half the duration or four minutes, whichever comes first. The plugin counts from when it starts watching. It skips external players and tracks without an artist, title or duration.

The plugin counts only time the player reports as heard. It skips tracks without a listening counter. Pauses and skipped sections do not count.

While sharing is active, eligible plays go into a private file in the plugin data folder. The file contains unencrypted track details and start times. The plugin retries pending plays in order after network failures, even after restart. A lost acknowledgement can cause a duplicate. Current track updates are never queued. Run `:plugin honeyamp.lastfm status` to check the queue. If the queue already holds 2,000 plays, the next eligible play is lost and sharing stops. Restore network access and run `:plugin honeyamp.lastfm share` to send the saved plays.

Stop sharing before running either terminal command.

* `target/release/honeyamp-lastfm clear` discards pending plays and resets the rejection count.
* `target/release/honeyamp-lastfm logout` also removes the saved credentials. Run it before uninstalling. To revoke access on Last.fm, visit [Connected applications](https://www.last.fm/settings/applications).
