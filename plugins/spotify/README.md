# Spotify for honeyamp

Browse your albums, followed artists, liked songs and playlists in honeyamp. Search the Spotify catalog and control playback on a Spotify Connect device or a local Spotify Soloist player. Spotify has its own queue. You cannot mix these tracks with local files, download them or apply honeyamp audio effects.

Start with **Spotify Connect** if you use the Spotify app. On an Apple Silicon Mac, **Soloist** can play music after you quit Spotify. **librespot** is an experimental open source player for users who prefer to run a separate receiver.

## Install Spotify

Use a [current development build of honeyamp](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md#install)
on Linux, Windows or macOS. Version 0.4.0 cannot load this package.
Spotify is an **External** plugin. It can change files and use the network with your permissions on this computer. Install only builds you trust.

1. Allow network access in **Settings → Network**. Open **Settings → Plugins → Find plugins**
   and choose **Connect official catalog** if needed.
2. Select **Spotify (experimental)** and choose **Download and review**. Review the permissions, leave **Allow and enable** checked
   and choose **Install** after ten seconds.
3. The Spotify page opens. If it says **Disabled**, choose **Enable**, review access and choose **Allow and enable**.
   To return later, open **Settings → Plugins → Installed → Spotify (experimental)**.

## Connect your account

The plugin [requests permission](https://developer.spotify.com/personal/documentation/web-api/concepts/scopes)
to read your library, private and collaborative playlists, follows, top artists and tracks, and recently played tracks.
It can also see and control playback on your Spotify devices.

1. Use Spotify Premium and your own [personal Web API app](https://developer.spotify.com/dashboard). Choose **Create app**, select **Web API** if asked, enter a name and a description, add exactly `http://127.0.0.1:43687/callback` under **Redirect URIs** and save. Open the saved app in the dashboard and copy **Client ID** from **Basic Information**.
2. Choose **Sign in** at the top of the [Spotify page](#install-spotify). The first time,
   paste the Client ID into `client_id`, leave `client_secret` empty and choose **Apply**.
   To replace a saved ID, use **OAuth client** on the same page. This signs out the previous session.
3. Approve access in the browser and return to honeyamp. The player saves the session in your system credential store.
   If you cancel, choose **Sign in** again. You can also run `:spotify login` outside Settings.
4. Wait for **Signed in**. Settings stays open with **Open service** selected.
   Press Enter or click **Open service** to switch to Spotify without starting or interrupting playback.

## Update Spotify

Check the version at the top of the Spotify page. Open **Settings → Plugins → Catalogs** and
choose **Check for updates**, then select Spotify under **Find plugins**. Review the permissions.
When updating from 0.5.2 through the same signed catalog, leave the option to keep access selected.
Choose **Update**. If you upgrade from 0.5.0, enable Spotify and [sign in again](#connect-your-account).
For a file installation, use **Install from file…** with the newer package.

## Home

Home needs access to your listening history. It shows recently played albums, your playlists, saved albums, more releases by an
artist you listen to and recently liked songs. Sections appear as they load.
Daily Mix appears only if Spotify includes it in your playlists. Spotify may
restrict access to playlists you do not own or edit. Right-click a playlist and choose
**Open in Spotify** to view it in the web player. The commands `:spotify library`,
`:spotify liked` and `:spotify search` also open web pages.

To find music in honeyamp, click the magnifying glass in the title bar and press Enter after typing a name.
Open an artist to browse releases. Press Enter on a track or choose **Play** on an expanded album.
If a collection page is too large, lower **Page size** on the [Spotify page](#install-spotify).
Choose a value between 2 and 10 and reopen the collection.

## Play on Spotify Connect

On the [Spotify page](#install-spotify), open **Playback device** and choose **Spotify Connect**.
Use the arrow keys and press Enter to save or Esc to keep the previous choice.
In the Spotify app, choose this computer or another playback device, start a track and pause it.
Leave that device selected.

In honeyamp, open **Liked songs** or search for a song. Press Enter on a track or use **Play** on an expanded album.
honeyamp pauses its local queue before giving the plugin control. Use the player bar to pause, resume, seek or skip.
**Add to queue** appends one track. **Play next** is unavailable. The right sidebar shows the device queue.
Volume, shuffle and repeat controls appear when the device supports them.

Select a track in an album or playlist to continue playing from that position.
When you take over playback from another app, Spotify supplies a preview of up to 20 upcoming tracks. The progress bar replaces the
waveform because the audio plays on the device. Hover to preview a time or drag to seek. Enable **LRCLIB** under **Settings → Plugins → Installed** to look up lyrics.

Use `:stop` before changing **Playback device**. Pausing keeps the current session active.

To take control of a track already playing, run `:plugin honeyamp.spotify connect-session`. Use `:stop` to pause the device and end the session. Your local queue stays paused. If the connection drops, check the device before retrying.

## Try a named librespot receiver

This option is experimental. Some Premium accounts get silent playback and skipped songs even while the progress bar moves. Choose Spotify Connect or Soloist if you hear no audio.

1. Install [librespot](https://github.com/librespot-org/librespot) separately. For librespot 0.8.0, run `librespot --name honeyamp-librespot --enable-oauth --disable-credential-cache` and sign in through the browser. Keep it running.
2. On the [Spotify page](#install-spotify), set **librespot device name** to `honeyamp-librespot` and **Playback device** to **librespot**. The name must match exactly one device in Spotify.
3. Open an album in honeyamp and click **Play**. Honeyamp sends playback commands only to that receiver during the session. If Spotify refuses a command, check the device in the Spotify app.

## Use Soloist on an Apple Silicon Mac

[Spotify Soloist](https://developer.spotify.com/personal/documentation/soloist/reference/downloads-and-updates) is a separate player from Spotify. It runs with your permissions and saves a key and session on disk. Other apps or websites could control playback through its local port without a password. Continue only if you accept this risk.

1. Download the Mac ARM64 archive from Spotify, unpack it and get a [personal Soloist key](https://developer.spotify.com/personal/documentation/soloist/concepts/authentication). In Terminal, type `cd `, drag the unpacked folder into the window and press Enter. Run the following commands. Paste the key only at the setup prompt.

```sh
./soloist setup-api-key
./soloist --device-name "honeyamp-Soloist" --ws 127.0.0.1:0
```

2. Open Spotify on this Mac or on a phone on the same local network. In the device picker, select **honeyamp-Soloist**. Play a track and pause it.
3. On the [Spotify page](#install-spotify), type `auto` under **Soloist port on 127.0.0.1**, enable **I agree to local Soloist control** and choose **Soloist** under **Playback device**. If detection fails, press Command-Shift-G in Finder, open `~/Library/Application Support/soloist` and enter the number from `ws.port` instead. A manual port can change when Soloist restarts.
4. Close Settings. In honeyamp, type `:spotify soloist-status`, press Enter and check the message in the player. If Soloist is inactive, select **honeyamp-Soloist** in Spotify again. Once it is active, you can quit the Spotify app. Keep the Soloist terminal open and play an album in honeyamp.

To stop Soloist, press Ctrl-C in its terminal. To restart, repeat only the second command. If it exits with code 10, download a fresh build from Spotify.

For later sessions, put the `soloist` executable in `~/.local/bin` or a directory on honeyamp's PATH. Leave the port on `auto` and turn on **Start Soloist on demand**. Play a track in honeyamp. If prompted, select **honeyamp-Soloist** in Spotify. `:stop` closes a copy started by the plugin and leaves a manually started copy running.

## Sign out

Run `:stop` to end device control. Before [uninstalling](../../catalog/README.md#uninstall-a-plugin), open **Settings → Plugins → Installed → Spotify (experimental)**
and choose **Sign out** below **Permissions and details**. You can also run `:spotify logout`.
honeyamp removes the session from your system credential store. It keeps the Client ID until you
disable or uninstall the plugin. Your playback device stays signed in. To revoke access, open
[Spotify account settings](https://www.spotify.com/account/apps/).

If you started [librespot](#try-a-named-librespot-receiver) with the command above, press Ctrl+C
in its terminal. That command [turns off credential caching](https://github.com/librespot-org/librespot/blob/v0.8.0/src/main.rs#L1084-L1095).

Removing Soloist's key and session resets Soloist for every app under your Mac user account.
You will need to set up the key and pair the device again to use Soloist.
Turn off **Start Soloist on demand**. If you started Soloist in Terminal, press Ctrl+C there.
Once Soloist has stopped, press Command-Shift-G in Finder and open `~/Library/Application Support`.
Move only the `soloist` folder to the Trash. The files remain there until you delete that folder from the Trash.

[Spotify user journeys](journeys/spotify.md)

## Build a local package

Install [Rust](https://rustup.rs) and run these commands from the plugins repository root. On Windows, append `.exe` to the input binary path.

```sh
cargo build --locked --release -p honeyamp-spotify
cargo run --locked -p honeyamp-spotify --example spotify-pack -- personal target/release/honeyamp-spotify spotify.hamp
```

Choose **Install from file…** at the top of **Settings → Plugins** and select `spotify.hamp`.
Review the permissions, leave **Allow and enable** checked and choose **Install** after ten seconds.
If the plugin is disabled, choose **Enable** on its page, then **Allow and enable**.
[Connect your account](#connect-your-account) to use Spotify.
