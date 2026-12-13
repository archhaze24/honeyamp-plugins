# honeyamp plugins

[honeyamp](https://github.com/archhaze24/honeyamp) ships with two optional plugins.
Turn on network access in Settings → Network, then choose each plugin in Settings → Plugins.

- [LRCLIB](plugins/lrclib) looks up timed and plain lyrics on lrclib.net. It sends the artist, track title, album and duration.
- [Artist Pictures](plugins/artist-pictures) looks up photos on Wikimedia Commons. It sends artist names to MusicBrainz, MusicBrainz IDs to Wikidata and image filenames to Wikimedia.

Each plugin has its own Cargo package, version and `plugin.json` manifest listing
its interfaces and permissions. The [SDK and protocol](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md)
live in the player repository.

## Build and test

From this repository’s root with Rust installed through rustup, run:

```sh
rustup target add wasm32-unknown-unknown
cargo test --workspace --locked
cargo build --locked --release --bins -p honeyamp-lrclib -p honeyamp-artist-pictures --target wasm32-unknown-unknown
```

The tests use sample responses. The build writes `lrclib.wasm` and `artist-pictures.wasm`
to `target/wasm32-unknown-unknown/release/`. See [the catalog guide](catalog/README.md)
to package the modules.

To inspect the first request each plugin would send, run the native versions with
the sample inputs. Neither command contacts a music service.

```sh
cargo run --locked -p honeyamp-lrclib < examples/lyrics.json
cargo run --locked -p honeyamp-artist-pictures < examples/picture.json
```

The player includes a pinned copy of each plugin. To try local edits, check out
`honeyamp` and `honeyamp-plugins` side by side under those names. From the player’s root, run:

```sh
cargo --config 'patch."https://github.com/archhaze24/honeyamp-plugins".honeyamp-lrclib.path="../honeyamp-plugins/plugins/lrclib"' --config 'patch."https://github.com/archhaze24/honeyamp-plugins".honeyamp-artist-pictures.path="../honeyamp-plugins/plugins/artist-pictures"' run -p honeyamp
```

Keep the resulting local changes to the player’s Cargo.lock out of commits.

## License

[GPL-3.0-or-later](LICENSE)
