# Apple Music for honeyamp

Browse iTunes Store charts and search for songs, albums and artists without signing in.
Choose **Open in Apple Music** from an item's menu to listen outside honeyamp.
Apple handles sign-in and playback. Full songs require an Apple Music subscription.
This plugin cannot play previews or full songs in honeyamp or read your Apple Music library.

## Build and install

This experimental plugin is available as source only. Install [Rust](https://rustup.rs/). Extract the [plugin sources](https://github.com/archhaze24/honeyamp-plugins/archive/refs/heads/feat/apple-music.zip)
and [player sources](https://github.com/archhaze24/honeyamp/archive/11a924436bf91e2facea47889288b2d6f6966709.zip)
into the same parent folder. Rename the player folder `honeyamp`.
For example, keep `Downloads/honeyamp` and `Downloads/honeyamp-plugins` side by side.
Open a terminal. Type `cd `, drag the extracted plugin folder into the terminal and press Enter.
Check that it contains `Cargo.toml` and `plugins/`, then run these commands.

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release -p honeyamp-apple-music --target wasm32-unknown-unknown
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/apple-music/plugin.json target/wasm32-unknown-unknown/release/apple-music.wasm apple-music.hamp
```

[Start honeyamp](https://github.com/archhaze24/honeyamp/blob/11a924436bf91e2facea47889288b2d6f6966709/docs/getting-started.md).
Enable network access in Settings → Network. In Settings → Plugins,
choose **Install from file…** and select `apple-music.hamp` next to `Cargo.toml`. Review the permissions,
leave **Allow and enable** checked and choose **Install**. Choose **Open service** on the plugin page.

The plugin sends searches, country codes and song, album and artist IDs to `itunes.apple.com`.
Only **Open in Apple Music** asks the player to open `music.apple.com`.

## Browse

Select **Top songs** or **Top albums** for the charts.

Click the magnifying glass. In **Entire catalog**, enter a song name, `artist:Nirvana`, `album:Nevermind`
or a song, album or artist link from `https://music.apple.com/`, then press Enter.
Open a song to find its album and artist. Right-click a row to open its menu.
Search returns up to 50 matches in total. Scroll down to load the next page.
The iTunes Store catalog can differ from Apple Music.

The default country is US. To change it, set **Storefront** under Settings → Plugins → Installed → Apple Music
to a two-letter code such as GB or JP. Links and bookmarks keep their original country.

Choose **Save or remove bookmark** in an item's menu to keep up to 100 items on this computer.
Open **Bookmarks** to see them offline. Loading details needs network access.
Uninstalling the plugin clears its bookmarks.
