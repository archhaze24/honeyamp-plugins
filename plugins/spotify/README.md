# Spotify for honeyamp

Browse Spotify in honeyamp and control an active Spotify Connect device. Spotify plays the audio. The local queue and honeyamp playlists cannot play Spotify tracks. Starting Connect does not pause local audio.

This experimental plugin targets macOS. You can try the sample library on Linux too. Live sign-in, artwork and device control still need testing with an authorized account. Review [Spotify's policy](https://developer.spotify.com/personal/documentation/policy) before using Spotify content or distributing an integration. The source shows text attribution and an item menu link. It has no slot for Spotify's logo.

## Build and install

Install [rustup](https://rustup.rs). In Terminal, get the honeyamp version with [external playback support](https://github.com/archhaze24/honeyamp/blob/9ee9bc757c9ea204bcb80bd15b1ac584903fa904/docs/plugins.md#external-playback).

```sh
git clone https://github.com/archhaze24/honeyamp.git
cd honeyamp
git switch --detach 9ee9bc757c9ea204bcb80bd15b1ac584903fa904
```

Follow the [Mac build guide](https://github.com/archhaze24/honeyamp/blob/9ee9bc757c9ea204bcb80bd15b1ac584903fa904/docs/getting-started.md#building-on-macos) to start the player. You can skip setup without choosing a music folder.

In a directory outside honeyamp, build the plugin for both the live and sample packages.

```sh
git clone --branch feat/spotify https://github.com/archhaze24/honeyamp-plugins.git
cd honeyamp-plugins
cargo build --locked --release -p honeyamp-spotify
```

Both packages run native code with your account's privileges. Only approve builds you trust. To install either package, open Settings, then Plugins, then Installed. Choose Install from file, select the package and enable it.

For the live package, skip to [Connect your account](#connect-your-account). To try an offline sample with fictional data, run this extra command.

```sh
cargo run --locked -p honeyamp-spotify --example spotify-pack -- sample target/release/honeyamp-spotify sample.hamp
```

Install `sample.hamp` and select `honeyamp.spotify.sample` in the Music source menu on the Installed tab. Press `/`, type `track 119` and press Enter. Press Enter again to open the album and artist links. Sample actions never contact a device.

## Connect your account

With Premium, create a personal Web API app in the [Spotify dashboard](https://developer.spotify.com/dashboard). Register exactly `http://127.0.0.1:43687/callback` as a redirect URI. Run this command in `honeyamp-plugins`, replacing CLIENT_ID with the public Client ID in the app settings. Never supply the client secret. Use a fresh output filename each time.

```sh
cargo run --locked -p honeyamp-spotify --example spotify-pack -- CLIENT_ID target/release/honeyamp-spotify spotify.hamp
```

Install and enable spotify.hamp as above. Enable network access in honeyamp Settings under Network. Press `:` in the player, type `plugin honeyamp.spotify login`, press Enter and approve access in the browser. The player stores and refreshes the session using the system credential store. Select `honeyamp.spotify` under Music source. If Albums shows a retry row, press Enter on it after sign-in.

The plugin reads saved tracks and albums, followed artists, top tracks, playlists and playback state. It requests playback control. It cannot edit your Spotify library or playlists. Spotify playlists and Playlists · honeyamp are separate. If a response is too large, reduce Page size in the plugin settings. Spotify can hide editorial playlists.

## Listen on Spotify

Select a device in Spotify and start playback there. In honeyamp, right-click a track, album, artist or playlist and choose Play on Spotify Connect. Add to Spotify queue accepts one track. Open in Spotify opens the web player on Mac. Enter browses details. Reopen Connect queue to refresh it.

Press `:` and type `plugin honeyamp.spotify pause`. Replace `pause` with `play`, `previous`, `next`, `restart` for the start of the track, `forward` and `backward` for 15 seconds, `shuffle`, `ordered`, `repeat-track`, `repeat-all` and `repeat-off`. After a timeout, check the device before repeating a command.

For a shortcut, run `:open-config`, add `"<leader> s" = "plugin honeyamp.spotify play-item"` under `[keymap.grid]` and run `:reload-config`. By default, press comma then s on a selection.

## Play through Soloist on Apple Silicon

This optional player needs Premium and the live plugin above. Spotify's closed-source Soloist runs with your user privileges, connects to Spotify, stores a session on disk and plays audio outside honeyamp. Its local control port has no authentication. Even websites or other apps on your Mac could send commands. Leave it off unless you accept those risks. The plugin never downloads, launches, updates or stops Soloist.

1. Open Settings and select Spotify in the sidebar. Turn on "I agree to local Soloist control" only if you accept. Pause local playback yourself.
2. Download and unpack the [Mac ARM64 build](https://developer.spotify.com/personal/documentation/soloist/reference/downloads-and-updates). Get a [personal Soloist key](https://developer.spotify.com/personal/documentation/soloist/concepts/authentication). Never paste it into honeyamp or a command. Soloist receives it as a process argument, which local tools may see.
3. Open Terminal with zsh in the extracted directory. Check the build date. Builds expire after 90 days. Enter the key only at the hidden prompt and press Return.

   ```sh
   ./soloist --version
   (read -rs 'key?Soloist key: ' && print && ./soloist --device-name "My Mac" --api-key "${key:?Missing key}" --ws 127.0.0.1:0)
   ```

4. Choose "My Mac" in Spotify's device list on the same network. In Finder press Command-Shift-G, enter `~/Library/Application Support/soloist` and open `ws.port` as text. Copy the number to "Soloist port on 127.0.0.1" in the plugin settings. Port 0 lets Soloist choose a free port. Check it after each Soloist restart.
5. Run `:plugin honeyamp.spotify soloist-status`. Check that the message shows the Soloist playback status. Choose the [player bar](#use-the-player-bar) or use the individual commands below.

Right-click a track, album or playlist and choose "Soloist · Play selection". Only tracks can go into the queue. Replace `soloist-status` with `soloist-pause`, `soloist-play`, `soloist-next`, `soloist-previous` or `soloist-restart` to control playback. Restart seeks to the beginning of the track.

Reopen Soloist queue to refresh upcoming tracks. Each page reads the queue again, so changes can shift rows. Soloist can accept a command before playback changes. Check Spotify before retrying. Soloist commands stop working when you switch devices.

### Use the player bar

Play a track on "My Mac" in Spotify and pause it. Run `:plugin honeyamp.spotify soloist-session` to start "Soloist · Use player controls". Honeyamp pauses its local queue and routes the player bar and media keys to Soloist. Wait for the track title in the bar, then press Play. You can pause, skip, go back and use `:seek +15` to advance 15 seconds when Soloist allows it.

Click the × in the player bar or run `:stop` to pause Soloist and end the session. The local queue stays paused. Honeyamp also requests a pause when you choose Quit. Closing the window keeps honeyamp running. If the connection drops or Soloist takes too long to respond, check playback in Spotify.

### Shut down Soloist

Turn off "I agree to local Soloist control" in Settings and stop Soloist with Ctrl-C in its terminal when finished. Signing out of honeyamp leaves the Soloist session intact. If Soloist exits with code 10, replace it manually from the download page and repeat steps 3 and 4.

## Upgrade and sign out

Updating 0.1.0 requires fresh approval and sign-in. Its standalone Mac commands `login CLIENT_ID`, `play LINK`, `queue LINK`, `seek SECONDS` and `logout` still use a separate Keychain entry. Remove that old session with `target/release/honeyamp-spotify logout` if you no longer use it.

Run `:plugin honeyamp.spotify logout` to sign out of the plugin. Disabling it also revokes local access. Revoke the grant separately in [Spotify account settings](https://www.spotify.com/account/apps/).
