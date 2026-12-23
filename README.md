# honeyamp plugins

[honeyamp](https://github.com/archhaze24/honeyamp) ships with two optional plugins.
Turn on network access in Settings → Network, then choose each plugin in Settings → Plugins.

- [LRCLIB](plugins/lrclib) looks up timed and plain lyrics on lrclib.net. It sends the artist, track title, album and duration.
- [Artist Pictures](plugins/artist-pictures) looks up photos on Wikimedia Commons. It sends artist names to MusicBrainz, MusicBrainz IDs to Wikidata and image filenames to Wikimedia.

Each plugin has its own Cargo package, version and manifest listing
its interfaces and permissions. The [SDK and protocol](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md)
live in the player repository.

The [official catalog](catalog/README.md) also offers [Yandex Music](plugins/yandex-music) and
[Spotify (experimental)](plugins/spotify). Both require a current development build of honeyamp.
Spotify runs native code as your user and requires Premium and a playback device. See [Connect your account](plugins/spotify#connect-your-account).

## Native plugins in the official catalog

In Settings → Plugins → Catalog, select the plugin and review its permissions. These native plugins run with your user account's permissions. Review the code before installing them.

- [Last.fm (experimental)](plugins/lastfm) counts plays offline. Sharing requires personal API credentials and a Last.fm Pro subscription.
- [Gamepad](plugins/gamepad) lets you control the player with a game controller.
- [korg (experimental)](plugins/korg) imports albums and fetches lyrics. It requires a separate private korg executable.

## Build and test

Gamepad builds SDL2 from source. Install [its build dependencies](plugins/gamepad#install-on-macos-or-linux) before testing the workspace.

From this repository’s root with Rust installed through rustup, run:

```sh
rustup target add wasm32-unknown-unknown
cargo test --workspace --locked
cargo build --locked --release --bins -p honeyamp-lrclib -p honeyamp-artist-pictures -p honeyamp-yandex-music --target wasm32-unknown-unknown
```

The tests use sample responses. The build writes `lrclib.wasm`, `artist-pictures.wasm` and `yandex-music.wasm`
to `target/wasm32-unknown-unknown/release/`. See [the catalog guide](catalog/README.md)
to package the modules.

To inspect the first request each plugin would send, run the native versions with
the sample inputs. Neither command contacts a music service.

```sh
cargo run --locked -p honeyamp-lrclib < examples/lyrics.json
cargo run --locked -p honeyamp-artist-pictures < examples/picture.json
```

The player includes pinned copies of LRCLIB and Artist Pictures. To try local edits, check out
`honeyamp` and `honeyamp-plugins` side by side under those names. From the player’s root, run:

```sh
cargo --config 'patch."https://github.com/archhaze24/honeyamp-plugins".honeyamp-lrclib.path="../honeyamp-plugins/plugins/lrclib"' --config 'patch."https://github.com/archhaze24/honeyamp-plugins".honeyamp-artist-pictures.path="../honeyamp-plugins/plugins/artist-pictures"' run -p honeyamp
```

Keep the resulting local changes to the player’s Cargo.lock out of commits.

## License

[GPL-3.0-or-later](LICENSE)
