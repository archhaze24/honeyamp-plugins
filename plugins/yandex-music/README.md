# Yandex Music for honeyamp

Browse the public catalog and play matching files from your local library. This experimental
plugin cannot stream Yandex audio or sign in. It uses undocumented endpoints that may change.
Search terms and catalog IDs go to `api.music.yandex.net`. Local library results stay on your computer.

## Build and install

Install Rust through [rustup](https://rustup.rs/). Download the
[tested honeyamp source archive](https://github.com/archhaze24/honeyamp/archive/7362d6713346b54a7199d8292b549036aa4c5163.zip)
and extract it beside the plugins repository as `honeyamp`. Run these commands from the plugins
repository root. Use a new output filename if `yandex-music.hamp` already exists.

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release -p honeyamp-yandex-music --target wasm32-unknown-unknown
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/yandex-music/plugin.json target/wasm32-unknown-unknown/release/yandex-music.wasm yandex-music.hamp
```

Add your music folder with `:library-add ~/Music` in honeyamp. Turn on Settings → Network.
In Settings → Plugins → Installed, choose **Install from file…**,
open the package, enable it and approve network and library access. Select **Yandex Music**
under **Music source**.

## Browse and play

- On **Chart**, press `/`, type a track name and press Enter. Choose a search category
  to see artists, albums or playlists. You can also search directly with `artist:piano`,
  `album:piano` or `playlist:piano`.
- Use `j` and `k` to move, Enter to open a row and Esc to go back. Open a track to see
  similar tracks, artists, albums and local files with the same title. Check the artist
  and album before playing. Different recordings can share a title.
- On an album or playlist, **Find local files** lists matches by title and first artist.
  If several files match or more than 50 results come back, open the track to choose a file.
  On any **Local file**
  row, Enter plays, `i` queues next, `a` appends and `P` adds to a honeyamp playlist.
- Copy public IDs from the detail rows into Settings → Yandex Music → Saved pages, for example `artist:332307 album:123`.
  Separate them with spaces. Open **Saved pages** to revisit them. These bookmarks stay
  on this computer. Never enter credentials.
- To open a single page, search for an ID such as `track:60847681` or paste a `https://music.yandex.ru/` link
  to an artist, album, track or playlist with numeric user and playlist IDs.
  Short links and private pages are unsupported.
