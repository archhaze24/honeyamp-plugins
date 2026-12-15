# Apple Music for honeyamp

Browse iTunes Store charts and search for songs, albums and artists without signing in.
Choose **Open in Apple Music** from an item's menu to listen outside honeyamp.
Apple handles sign-in and playback. Full songs require an Apple Music subscription.
This plugin cannot play previews or full songs in honeyamp or read your Apple Music library.

## Build and install

Already have the player and `apple-music.hamp`? Try **Install from file…** below.
Compatible players show **Open links on music.apple.com** in the permission list.

To build from source, install [Rust](https://rustup.rs/). Extract the [plugin sources](https://github.com/archhaze24/honeyamp-plugins/archive/refs/heads/feat/apple-music.zip)
and [player sources](https://github.com/archhaze24/honeyamp/archive/refs/heads/main.zip)
into sibling folders. Name the player folder `honeyamp`.
If `honeyamp/crates/honeyamp-plugins/src/manifest.rs` lacks `OpenUrl`, wait for a player
update that includes it. Older builds cannot install this plugin.
Run these commands in the plugin repository root, next to `Cargo.toml`.

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release -p honeyamp-apple-music --target wasm32-unknown-unknown
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/apple-music/plugin.json target/wasm32-unknown-unknown/release/apple-music.wasm apple-music.hamp
```

[Build and start the player](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md).
Enable network access in Settings → Network. In Settings → Plugins → Installed,
choose **Install from file…** and select `apple-music.hamp`. Review the permissions,
install the plugin and choose **Allow and enable**. Select **Apple Music** under **Music source**.

The plugin sends searches, country codes and catalog IDs to `itunes.apple.com`.
Only **Open in Apple Music** asks the player to open `music.apple.com`.

## Browse

Press `/` in **Top songs**, enter a song name, `artist:Nirvana`, `album:Nevermind`
or a song, album or artist link from `https://music.apple.com/`, then press Enter.
Open a song to find its album and artist. Right-click a row to open its menu.
Search returns up to 50 matches. Select the row below result 25 to load more.
The iTunes Store catalog can differ from Apple Music.

The default country is US. To change it, set **Storefront** in honeyamp under Settings → Apple Music
to a two-letter code such as GB or JP. Links and bookmarks keep their original country.

Choose **Save or remove bookmark** in an item's menu to keep up to 100 items on this computer.
Open **Bookmarks** to see them offline. Loading details needs network access.
Uninstalling the plugin clears its bookmarks.
