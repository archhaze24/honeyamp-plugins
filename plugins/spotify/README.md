# Spotify for honeyamp

Browse your albums, followed artists, liked songs and playlists in honeyamp. Search the Spotify catalog and control playback on a Spotify Connect device or a local Spotify Soloist player. Spotify has its own queue. You cannot mix these tracks with local files, download them or apply honeyamp audio effects.

Start with **Spotify Connect** if you use the Spotify app. On an Apple Silicon Mac, **Soloist** can play music after you quit Spotify. **librespot** is an experimental open source player for users who prefer to run a separate receiver.

## Connect your account

1. Use Spotify Premium and your own [personal Web API app](https://developer.spotify.com/dashboard). Choose **Create app**, select **Web API** if asked, enter a name and a description, add exactly `http://127.0.0.1:43687/callback` under **Redirect URIs** and save. Open the saved app in the dashboard and copy **Client ID** from **Basic Information**.
2. On Linux, Windows or macOS, [build honeyamp from main](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md#install). The 0.4.0 release cannot load this package. In **Settings → Network**, enable network access. Under **Plugins → Catalog**, connect or refresh the official catalog. Select **Spotify**, review access and install it. This plugin runs native code as your user. Install it only if you trust the publisher.
3. Enable Spotify under **Plugins → Installed**. Open **Settings → Spotify → OAuth client**, paste the Client ID into `client_id`, leave `client_secret` empty and save. Saving signs out the previous session.
4. Close Settings. Type `:spotify login` in the player, press Enter and approve access in the browser. Honeyamp stores the session in your system credential store. Select Spotify under **Plugins → Installed → Music source**.

Check your version in **Settings → Plugins → Installed**. Under **Sources**, choose **Check for updates**. Open **Catalog**, select Spotify and press Enter. When updating from 0.5.2 through the same signed catalog, leave the option to keep access selected. If you upgrade from 0.5.0, enable Spotify and repeat steps 3 and 4.
Home needs permission to read your listening history.

## Home

Home shows recently played albums, your playlists, saved albums, more releases by an
artist you listen to and recently liked songs. Sections appear as they load.
Daily Mix appears only if Spotify includes it in your playlists. Spotify may
restrict access to playlists you do not own or edit.

## Play on Spotify Connect

Set **Settings → Spotify → Playback device** to **Spotify Connect**. Honeyamp follows the device selected in Spotify. In the Spotify app, choose this computer or another playback device, start a track and pause it. Leave that device selected. In honeyamp, select **Liked songs** in the top bar or click the magnifying glass in the title bar and search for a song. Press Enter on a track or use Play on an expanded album. Honeyamp pauses its local queue before giving the plugin control. Use the player bar to pause, resume, seek or skip. Add to queue appends one track. Play next is unavailable. The right sidebar shows the device queue. Volume, shuffle and repeat controls appear when the device supports them.

Select a track in an album or playlist to continue playing from that position.
When you take over playback from another app, Spotify supplies a preview of up to 20 upcoming tracks. The progress bar replaces the
waveform because the audio plays on the device. Hover to preview a time or drag to seek. Enable **LRCLIB** under **Settings → Plugins** to look up lyrics.

Use `:stop` before changing **Settings → Spotify → Playback device**. Honeyamp remembers the selection.

To take control of a track already playing, run `:plugin honeyamp.spotify connect-session`. Use `:stop` to pause the device and end the session. Your local queue stays paused. If the connection drops, check the device before retrying.

## Try a named librespot receiver

This option is experimental. Some Premium accounts get silent playback and skipped songs even while the progress bar moves. Choose Spotify Connect or Soloist if you hear no audio.

1. Install [librespot](https://github.com/librespot-org/librespot) separately. For librespot 0.8.0, run `librespot --name honeyamp-librespot --enable-oauth` and sign in through the browser. Keep it running.
2. In **Settings → Spotify**, set **librespot device name** to `honeyamp-librespot` and **Playback device** to **librespot**. The name must match exactly one device in Spotify.
3. Open an album in honeyamp and click **Play**. Honeyamp sends playback commands only to that receiver during the session. If Spotify refuses a command, check the device in the Spotify app.

## Use Soloist on an Apple Silicon Mac

[Spotify Soloist](https://developer.spotify.com/personal/documentation/soloist/reference/downloads-and-updates) is a separate player from Spotify. It runs with your permissions and saves a key and session on disk. Other apps or websites could control playback through its local port without a password. Continue only if you accept this risk.

1. Download the Mac ARM64 archive from Spotify, unpack it and get a [personal Soloist key](https://developer.spotify.com/personal/documentation/soloist/concepts/authentication). In Terminal, type `cd `, drag the unpacked folder into the window and press Enter. Run the following commands. Paste the key only at the setup prompt.

```sh
./soloist setup-api-key
./soloist --device-name "honeyamp-Soloist" --ws 127.0.0.1:0
```

2. Open Spotify on this Mac or on a phone on the same local network. In the device picker, select **honeyamp-Soloist**. Play a track and pause it.
3. In **Settings → Spotify**, type `auto` under **Soloist port on 127.0.0.1**, enable **I agree to local Soloist control** and choose **Soloist** under **Playback device**. If detection fails, press Command-Shift-G in Finder, open `~/Library/Application Support/soloist` and enter the number from `ws.port` instead. A manual port can change when Soloist restarts.
4. Close Settings. In honeyamp, type `:spotify soloist-status`, press Enter and check the message in the player. If Soloist is inactive, select **honeyamp-Soloist** in Spotify again. Once it is active, you can quit the Spotify app. Keep the Soloist terminal open and play an album in honeyamp.

To stop Soloist, press Ctrl-C in its terminal. To restart, repeat only the second command. If it exits with code 10, download a fresh build from Spotify.

For later sessions, put the `soloist` executable in `~/.local/bin` or a directory on honeyamp's PATH. Leave the port on `auto` and turn on **Start Soloist on demand**. Play a track in honeyamp. If prompted, select **honeyamp-Soloist** in Spotify. `:stop` closes a copy started by the plugin and leaves a manually started copy running.

## Sign out

Run `:spotify logout`. Revoke access separately in [Spotify account settings](https://www.spotify.com/account/apps/). Signing out of honeyamp leaves the device session intact.

[Spotify user journeys](journeys/spotify.md)

## Build a local package

Install [Rust](https://rustup.rs) and run these commands from the plugins repository root. On Windows, append `.exe` to the input binary path.

```sh
cargo build --locked --release -p honeyamp-spotify
cargo run --locked -p honeyamp-spotify --example spotify-pack -- personal target/release/honeyamp-spotify spotify.hamp
```

Open `spotify.hamp` with honeyamp, review the permissions and continue from step 3 under [Connect your account](#connect-your-account).
