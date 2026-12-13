# honeyamp plugins

[honeyamp](https://github.com/archhaze24/honeyamp) ships with two optional plugins.
Turn on network access in Settings → Network, then choose each plugin in Settings → Plugins.

- **LRCLIB** looks up timed and plain lyrics on lrclib.net. It sends the artist, track title, album and duration.
- **Artist Pictures** looks up photos on Wikimedia Commons. It sends artist names to MusicBrainz, MusicBrainz IDs to Wikidata and image filenames to Wikimedia.

## Build and test

From this repository’s root with Rust installed through rustup, run:

```sh
rustup target add wasm32-unknown-unknown
cargo test --locked
cargo build --locked --release --examples --target wasm32-unknown-unknown
```

The tests use sample responses. The build writes `lrclib.wasm` and `pictures.wasm`
to `target/wasm32-unknown-unknown/release/examples/`. The manifests are
[lrclib.json](lrclib.json) and [pictures.json](pictures.json).

The player pins a revision of this repository and compiles the same Rust code into the application.
You don’t need to install the Wasm modules. To try a change locally, check out both
repositories side by side and run this command from the player’s root.

```sh
cargo --config 'patch."https://github.com/archhaze24/honeyamp-plugins".honeyamp-providers.path="../honeyamp-plugins"' run -p honeyamp
```

This updates the player's local Cargo.lock. Keep that change out of commits.
See the [plugin guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md)
for the lookup protocol and instructions for writing a plugin.

## License

[GPL-3.0-or-later](LICENSE)
