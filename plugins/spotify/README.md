# Spotify for honeyamp

Control the active Spotify Connect device from honeyamp on macOS. Audio stays in Spotify. The optional music source is an offline demo with fictional tracks. It never imports your library or changes the honeyamp queue.

## Build and install

Install Rust with [rustup](https://rustup.rs). Clone [honeyamp](https://github.com/archhaze24/honeyamp) and [honeyamp-plugins](https://github.com/archhaze24/honeyamp-plugins/tree/feat/spotify) into sibling directories. For a fresh checkout, use `git clone -b feat/spotify https://github.com/archhaze24/honeyamp-plugins.git` and `git clone https://github.com/archhaze24/honeyamp.git`. In the fresh honeyamp directory run `git switch --detach 7362d6713346b54a7199d8292b549036aa4c5163` for the tested player. From the honeyamp-plugins root, run these commands. Choose a new output filename if spotify.hamp already exists.

```sh
cargo build --locked --release -p honeyamp-spotify
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/spotify/plugin.json target/release/honeyamp-spotify spotify.hamp
```

[Build and start honeyamp](https://github.com/archhaze24/honeyamp/blob/7362d6713346b54a7199d8292b549036aa4c5163/docs/getting-started.md#building-on-macos) at the tested revision (`0.4.0-dev+7362d67`). In Settings → Plugins → Installed, choose Install from file and select spotify.hamp. Enable it only if you trust the build. Native code runs as your user and can use the network independently of honeyamp’s network switch.

## Connect on Mac

With Spotify Premium, open the [dashboard](https://developer.spotify.com/dashboard), create a personal app and choose Web API. Copy its Client ID from app settings. Register exactly `http://127.0.0.1:43687/callback` as a redirect URI. Return to the honeyamp-plugins root. Replace CLIENT_ID with the public client ID. Keep the client secret out of the command.

```sh
target/release/honeyamp-spotify login CLIENT_ID
```

Approve playback control in the browser within three minutes. Check the terminal for success. The plugin stores one session in macOS Keychain and refreshes it when needed. Allow the installed copy to access the Keychain item if prompted. Run login again to change accounts.

Start music in Spotify and select your device there. In honeyamp press `:`, type `plugin honeyamp.spotify pause` and press Enter. Replace `pause` with `play`, `previous`, `next`, `restart`, `shuffle`, `ordered`, `repeat-track`, `repeat-all` or `repeat-off`. `restart` seeks to the beginning of the track. To bind pause in the album grid to comma then s with the default leader, run `:open-config`, add `"<leader> s" = "plugin honeyamp.spotify pause"` under `[keymap.grid]` and run `:reload-config`.

In the same command, the actions `library`, `liked`, `albums`, `artists`, `playlists`, `discover` and `search` open the Spotify web player. The browser has its own sign-in. Discover opens Home.

From the same directory, use `target/release/honeyamp-spotify play 'LINK'` with a Spotify track, album, artist or playlist link. Use `queue 'LINK'` for a track or `seek 45` to jump to 0:45. After a timeout, check playback before repeating a command.

Before uninstalling, run `:plugin honeyamp.spotify logout` or `target/release/honeyamp-spotify logout` to remove the local session. Disabling the plugin leaves it in Keychain. Revoke access separately in [Spotify account settings](https://www.spotify.com/account/apps/).

## Offline demo on Mac or Linux

Select honeyamp.spotify under Music source in Installed. In Demo playlists, press Enter to open the list. Press `/`, type `Track 119` and press Enter. Open the track to browse its artist and album. Adjust Demo page size in plugin settings. Select Local library to return to your music.
