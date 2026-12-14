# Spotify for honeyamp

Browse Spotify in honeyamp and control an active Spotify Connect device. Spotify plays the audio. The player bar, local queue and honeyamp playlists cannot play Spotify tracks. Starting Connect does not pause local audio.

This experimental plugin targets macOS. You can try the sample library on Linux too. Live sign-in, artwork and device control still need testing with an authorized account. Review [Spotify's policy](https://developer.spotify.com/personal/documentation/policy) before using Spotify content or distributing an integration. The source shows text attribution and an item menu link. It has no slot for Spotify's logo.

## Build and install

Use [rustup](https://rustup.rs) and the [required honeyamp revision](https://github.com/archhaze24/honeyamp/tree/b59da8ac87b49871397298b28cf2c2cc700e58e0). In a fresh clone of honeyamp, run `git switch --detach b59da8ac87b49871397298b28cf2c2cc700e58e0`. Follow the [Mac build guide](https://github.com/archhaze24/honeyamp/blob/b59da8ac87b49871397298b28cf2c2cc700e58e0/docs/getting-started.md#building-on-macos) to start the player. You can skip setup without choosing a music folder.

In a directory outside honeyamp, get the plugins and build an offline sample with fictional data.

```sh
git clone --branch feat/spotify https://github.com/archhaze24/honeyamp-plugins.git
cd honeyamp-plugins
cargo build --locked --release -p honeyamp-spotify
cargo run --locked -p honeyamp-spotify --example spotify-pack -- sample target/release/honeyamp-spotify sample.hamp
```

Installing the sample is optional. In Settings, open Plugins, then Installed. Choose Install from file, select the package and enable it. Only approve builds you trust. Both packages run native code with your account's privileges. Select `honeyamp.spotify.sample` in the Music source menu on the Installed tab. Press `/`, type `track 119` and press Enter. Press Enter again to open the album and artist links. Sample actions never contact a device.

## Connect your account

With Premium, create a personal Web API app in the [Spotify dashboard](https://developer.spotify.com/dashboard). Register exactly `http://127.0.0.1:43687/callback` as a redirect URI. In the same directory, replace CLIENT_ID with the public Client ID in the app settings. Never supply the client secret. Use a fresh output filename each time.

```sh
cargo run --locked -p honeyamp-spotify --example spotify-pack -- CLIENT_ID target/release/honeyamp-spotify spotify.hamp
```

Install and enable spotify.hamp as above. Enable network access in honeyamp Settings under Network. Press `:` in the player, type `plugin honeyamp.spotify login`, press Enter and approve access in the browser. The player stores and refreshes the session using the system credential store. Select `honeyamp.spotify` under Music source. If Albums shows a retry row, press Enter on it after sign-in.

The plugin reads saved tracks and albums, followed artists, top tracks, playlists and playback state. It requests playback control. It cannot edit your Spotify library or playlists. Spotify playlists and Playlists · honeyamp are separate. If a response is too large, reduce Page size in the plugin settings. Spotify can hide editorial playlists.

## Listen on Spotify

Select a device in Spotify and start playback there. In honeyamp, right-click a track, album, artist or playlist and choose Play on Spotify Connect. Add to Spotify queue accepts one track. Open in Spotify opens the web player on Mac. Enter browses details. Reopen Connect queue to refresh it.

Press `:` and type `plugin honeyamp.spotify pause`. Replace `pause` with `play`, `previous`, `next`, `restart` for the start of the track, `forward` and `backward` for 15 seconds, `shuffle`, `ordered`, `repeat-track`, `repeat-all` and `repeat-off`. After a timeout, check the device before repeating a command.

For a shortcut, run `:open-config`, add `"<leader> s" = "plugin honeyamp.spotify play-item"` under `[keymap.grid]` and run `:reload-config`. By default, press comma then s on a selection.

## Upgrade and sign out

Updating 0.1.0 requires fresh approval and sign-in. Its standalone Mac commands `login CLIENT_ID`, `play LINK`, `queue LINK`, `seek SECONDS` and `logout` still use a separate Keychain entry. Remove that old session with `target/release/honeyamp-spotify logout` if you no longer use it.

Run `:plugin honeyamp.spotify logout` to sign out of the plugin. Disabling it also revokes local access. Revoke the grant separately in [Spotify account settings](https://www.spotify.com/account/apps/).
