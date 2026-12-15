# Yandex Music for honeyamp

Browse the public catalog without signing in. This experimental plugin cannot play audio,
access your collection or start My Wave. Version 0.3 removes local file matching.
Old local entries in Yandex Music playlists may no longer play.

Search terms and catalog IDs go to `api.music.yandex.net`. The player loads covers from
`avatars.yandex.net`. These undocumented endpoints may change.

Thanks to [Plastinka](https://github.com/welcomeforalone/plastinka-yamusic-rust)
for examples of how Yandex Music handles device sign-in, collections, audio formats and radio sessions.

## Build and install

Download and extract the [plugin branch ZIP](https://github.com/archhaze24/honeyamp-plugins/archive/refs/heads/feat/yandex-music.zip)
and install Rust through [rustup](https://rustup.rs/). Download the
[honeyamp source archive](https://github.com/archhaze24/honeyamp/archive/refs/heads/main.zip)
and rename its extracted folder to `honeyamp`. From the repository root, check that both `Cargo.toml`
and `../honeyamp/Cargo.toml` exist. Run these commands there. Use a new output filename if `yandex-music.hamp` already exists.

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release -p honeyamp-yandex-music --target wasm32-unknown-unknown
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/yandex-music/plugin.json target/wasm32-unknown-unknown/release/yandex-music.wasm yandex-music.hamp
```

Follow the [player build instructions](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md)
in the extracted player folder and launch honeyamp. You can skip folder setup for browsing and test tones. Enable network access in Settings → Network.
In Settings → Plugins → Installed, choose **Install from file…**,
open `yandex-music.hamp` in the plugins folder, enable it and approve network access. Select **Yandex Music**
under **Music source**. When updating, approve the new permissions to enable the plugin again.
Updates preserve bookmarks and saved IDs. Uninstalling clears bookmarks and settings.

## Check a Yandex Music account

Build both the player and the packer from the latest main branch for device sign-in.
Signing in to Yandex ID does not guarantee access to Music.

1. [Register your own Yandex app](https://oauth.yandex.ru/) for user sign-in.
   Your app must support device codes. This flow needs no callback URL.
   Yandex does not list a confirmed public Music permission in the material linked here.
   Use the account check below to test the access you have.
2. Open Settings → Yandex Music → **OAuth client**. Enter your app’s `client_id`.
   Leave `client_secret` blank unless Yandex instructs you to use it for this app. Check that the destination is
   `https://oauth.yandex.ru/token` before entering it. Choose **Apply**.
   The player stores both values in the system credential store. Replacing them signs you out.
3. In the player, press `:` and enter `plugin honeyamp.yandex-music login`.
   Read the short code in the player next to **Sign in**. The browser opens
   [Yandex device authorization](https://oauth.yandex.ru/device). Enter the code there.
   Check the app name and permissions before confirming. To cancel, click the code in honeyamp.
   If it expires, start sign-in again.
4. Wait for **Signed in** in honeyamp. Run `:plugin honeyamp.yandex-music check` in the player to see the result.
   This asks `api.music.yandex.net/account/status` whether Music recognizes your account.
   A guest response means Music did not identify you. Recognition does not prove playback access.

Run `:plugin honeyamp.yandex-music logout` to remove local tokens and app credentials.

## Browse the catalog

- Open **Chart albums**, **Chart artists** or **Public playlists** to browse the grids.
  If the network goes down, the first page of each of these tabs and **Chart** can show
  a saved copy without images or navigation.
- Press `/`, type a track name and press Enter. Choose a search category
  to see artists, albums or playlists. You can also search directly with `artist:piano`,
  `album:piano` or `playlist:piano`.
- Use `j` and `k` to move, Enter to open a row and Esc to go back. Open a track to see
  similar tracks, artists and albums. Choose **Check audio access** to see whether
  Yandex lists only previews or a full track for an anonymous request. The plugin
  never opens the audio link.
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
