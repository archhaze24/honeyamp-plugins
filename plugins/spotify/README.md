# Spotify for honeyamp

Browse your albums, followed artists, liked songs and playlists in honeyamp. Search the Spotify catalog and control playback on a Spotify Connect device or a local Spotify Soloist player. Audio stays on the device. Spotify has its own queue. You cannot mix these tracks with local files, download them or apply honeyamp audio effects.

## Connect your account

1. Use Spotify Premium and your own [personal Web API app](https://developer.spotify.com/dashboard). Choose **Create app**, enter a name and a description, add exactly `http://127.0.0.1:43687/callback` under **Redirect URIs** and save. Open the saved app in the dashboard and copy **Client ID** from **Basic Information**.
2. On Linux, Windows or macOS, [build honeyamp from main](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md#install). The 0.4.0 release cannot load this package. In **Settings → Network**, enable network access. Under **Plugins → Catalog**, connect or refresh the official catalog. Select **Spotify**, review access and install it. This plugin runs native code as your user. Install it only if you trust the publisher.
3. Enable Spotify under **Plugins → Installed**. Open **Settings → Spotify → OAuth client**, paste the Client ID into `client_id`, leave `client_secret` empty and save. Saving signs out the previous session.
4. Close Settings. Type `:plugin honeyamp.spotify login` in the player, press Enter and approve access in the browser. Honeyamp stores the session in your system credential store. Select Spotify under **Plugins → Installed → Music source**.

After updating the Spotify plugin from 0.5.0, check that Spotify is enabled and repeat steps 3 and 4.
Home needs permission to read your listening history.

## Home

Home shows recently played albums, your playlists, saved albums, more releases by an
artist you listen to and recently liked songs. Sections appear as they load.
Daily Mix appears only if Spotify includes it in your playlists. Spotify may
restrict access to playlists you do not own or edit.

## Play on Spotify Connect

In the Spotify app, choose this computer or another playback device, start a track and pause it. Leave that device selected. In honeyamp, select **Liked songs** in the top bar or click the magnifying glass in the title bar and search for a song. Press Enter on a track or use Play on an expanded album. Honeyamp pauses its local queue before giving the plugin control. Use the player bar to pause, resume, seek or skip. Add to queue appends one track. Play next is unavailable. Open **Connect queue** in the top bar for a snapshot of the device queue. Reopen the tab after adding a track to check the order on the device.

Select a track in an album or playlist to continue playing from that position.
The side panel follows the selected album or list. When you take over playback from another app, Spotify supplies a preview of up to 20 upcoming tracks. The progress bar replaces the
waveform because the audio plays on the device. Hover to preview a time or drag to seek. Enable **LRCLIB** under **Settings → Plugins** to look up lyrics.

If you already run [librespot](https://github.com/librespot-org/librespot), select it in Spotify like any other Connect device. Check that the track actually starts there. Some accounts cannot play through librespot. If playback fails, choose another device or set up Soloist below. Honeyamp does not install or start either program.

To take control of a track already playing, run `:plugin honeyamp.spotify connect-session`. Use `:stop` to pause the device and end the session. Your local queue stays paused. If the connection drops, check the device before retrying.

## Use Soloist on an Apple Silicon Mac

[Spotify Soloist](https://developer.spotify.com/personal/documentation/soloist/reference/downloads-and-updates) is a separate player from Spotify. It runs with your permissions and saves a key and session on disk. Other apps or websites could send commands to its local port without a password. Continue only if you accept this risk.

1. Download the Mac ARM64 archive from Spotify, unpack it and get a [personal Soloist key](https://developer.spotify.com/personal/documentation/soloist/concepts/authentication). In Terminal, type `cd `, drag the unpacked folder into the window and press Enter. Run the following commands. Paste the key only at the setup prompt.

```sh
./soloist setup-api-key
./soloist --device-name "My Mac" --ws 127.0.0.1:0
```

2. Select **My Mac** in the Spotify app on the same network. Play a track and pause it.
3. In Finder press Command-Shift-G, open `~/Library/Application Support/soloist` and read the number in `ws.port`. In **Settings → Spotify**, enter that number under **Soloist port on 127.0.0.1**, enable **I agree to local Soloist control** and choose **Soloist** under **Playback device**. Check the port each time you restart Soloist.
4. Run `:plugin honeyamp.spotify soloist-status`. Once it reports the active device, play a track in honeyamp.

Use `:stop` before switching devices. To stop Soloist, press Ctrl-C in its terminal. If it exits with code 10, download a fresh build from Spotify.

## Sign out

Run `:plugin honeyamp.spotify logout`. Revoke access separately in [Spotify account settings](https://www.spotify.com/account/apps/). Signing out of honeyamp leaves the device session intact.

## Build a local package

Install [Rust](https://rustup.rs) and run these commands from the plugins repository root. On Windows, append `.exe` to the input binary path.

```sh
cargo build --locked --release -p honeyamp-spotify
cargo run --locked -p honeyamp-spotify --example spotify-pack -- personal target/release/honeyamp-spotify spotify.hamp
```

Open `spotify.hamp` with honeyamp, review the permissions and continue from step 3 under [Connect your account](#connect-your-account).
