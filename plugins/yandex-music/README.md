# Yandex Music for honeyamp

Browse the public catalog and play matching files from your local library. This experimental
plugin cannot stream Yandex audio or sign in. It uses undocumented endpoints that may change.
Search terms and catalog IDs go to `api.music.yandex.net`. The player loads covers from
`avatars.yandex.net`. Local library results stay on your computer.

## Build and install

Get the [plugins repository](https://github.com/archhaze24/honeyamp-plugins/tree/feat/yandex-music)
and install Rust through [rustup](https://rustup.rs/). Download the
[tested honeyamp source archive](https://github.com/archhaze24/honeyamp/archive/b59da8ac87b49871397298b28cf2c2cc700e58e0.zip)
and extract it beside the plugins repository as `honeyamp`. Run these commands from the plugins
repository root. Use a new output filename if `yandex-music.hamp` already exists.

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release -p honeyamp-yandex-music --target wasm32-unknown-unknown
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/yandex-music/plugin.json target/wasm32-unknown-unknown/release/yandex-music.wasm yandex-music.hamp
```

Follow the [player build instructions](https://github.com/archhaze24/honeyamp/blob/b59da8ac87b49871397298b28cf2c2cc700e58e0/docs/getting-started.md)
in the extracted player folder and launch honeyamp. You can skip folder setup for browsing and test tones. Turn on Settings → Network.
In Settings → Plugins → Installed, choose **Install from file…**,
open the package, enable it and approve network and library access. Select **Yandex Music**
under **Music source**. When updating, approve the new permissions to enable the plugin again.
Updates preserve bookmarks and saved IDs. Uninstalling clears bookmarks and settings.

## Browse and play

- Open **Chart albums**, **Chart artists** or **Public playlists** to browse the grids.
  If the network goes down, the first page of each of these tabs and **Chart** can show
  a saved copy without images or navigation.
- Press `/`, type a track name and press Enter. Choose a search category
  to see artists, albums or playlists. You can also search directly with `artist:piano`,
  `album:piano` or `playlist:piano`.
- Use `j` and `k` to move, Enter to open a row and Esc to go back. Open a track to see
  similar tracks, artists, albums and local files with the same title. Check the artist
  and album before playing. To index your own files, type `:library-add ~/Music` in the
  player and press Enter. Replace `~/Music` with your music folder.
- On an album or playlist, **Find local files** lists matches by title and first artist.
  If several files match or more than 50 results come back, open the track to choose a file.
  On a **Local file** row, Enter plays, `i` queues next, `a` appends and `P` adds to a
  playlist in **Playlists · honeyamp**. These playlists belong to this source on this computer.
- Right-click a track, album, artist or playlist and choose **Save or remove bookmark**.
  Reopen **Bookmarks** to see your changes. To enter IDs by hand, use Settings → Yandex Music
  → Saved pages, for example `artist:332307 album:123`. Open **Saved pages** to see those IDs.
- To open a single page, search for an ID such as `track:60847681` or paste a `https://music.yandex.ru/` link
  to an artist, album, track or playlist with numeric user and playlist IDs.
  Search for `playlists:414787002` to see public playlists by numeric user ID.
  Short links and private pages are unsupported.

## Test radio playback

The separate **Radio test tones** example plays a one-second 440 Hz WAV from Web Platform Tests
nine times. It uses `raw.githubusercontent.com` and needs no music folder. It does not contact Yandex.

```sh
cargo build --locked --release -p honeyamp-yandex-music --example radio_test --target wasm32-unknown-unknown
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/yandex-music/examples/radio_test.json target/wasm32-unknown-unknown/release/examples/radio_test.wasm radio-test.hamp
```

Install and enable `radio-test.hamp`, choose `test.yandex-radio` under **Music source** and
lower the volume. Press Enter on the first row. The queue grows to five and then nine tracks.
The second row tests an unavailable track. Switch back to Yandex Music when finished.
