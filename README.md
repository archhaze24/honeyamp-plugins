# honeyamp plugins

[honeyamp](https://github.com/archhaze24/honeyamp) ships with two optional plugins.
Turn on network access in **Settings → Network**. Under **Settings → Plugins → Installed**,
open the plugin you want. Choose **Enable**, review its permissions and choose **Allow and enable**.

- [LRCLIB](plugins/lrclib) looks up timed and plain lyrics on lrclib.net. It sends the artist, track title, album and duration.
- [Artist Pictures](plugins/artist-pictures) looks up photos on Wikimedia Commons. It sends artist names to MusicBrainz, MusicBrainz IDs to Wikidata and image filenames to Wikimedia.

## Install a plugin

Use [honeyamp 0.5.0 or later](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md#install).
Until 0.5.0 ships, use a current development build.
With network access on, open **Settings → Plugins → Find plugins**.
Choose **Connect official catalog** if needed, then select a plugin to download and review.
To refresh the list, open **Catalogs**, choose **Check for updates** and return to **Find plugins**.
If you already have a `.hamp` file, choose **Install from file…** at the top of **Plugins**.
You can install a file offline.

Check the author, permissions and type beside the version.

- **Sandboxed** plugins run inside honeyamp. The player limits their access. You can install after five seconds.
- **External** plugins run as separate programs with your permissions on this computer. They can change files and
  use the network even if honeyamp is offline. Only run plugins you trust. You can install after ten seconds.

You approve the listed permissions together. Leave **Allow and enable** checked to use the plugin right away.
Choose **Install**. The plugin page opens with its settings.
You can reopen it under **Installed**. If the plugin is disabled, choose **Enable**,
review its permissions and choose **Allow and enable**.

## Choose a plugin

- [Yandex Music](plugins/yandex-music) lets you search and browse public playlists as a guest. For your collection, full tracks and My Wave, Yandex must grant your app [Music access](plugins/yandex-music#check-a-yandex-music-account). Registering an app alone doesn't give you access.
- [Spotify (experimental)](plugins/spotify) lets you browse your library and control a Spotify Connect device. On an Apple Silicon Mac, you can also use Spotify's separate [Soloist player](plugins/spotify#use-soloist-on-an-apple-silicon-mac). You need Premium and an [app registered in the Spotify developer dashboard](plugins/spotify#connect-your-account).
- [Last.fm (experimental)](plugins/lastfm) shares plays with Last.fm using your personal API credentials and a Pro subscription. To sign in or out, you need to [build the login utility with Rust](plugins/lastfm#build-from-source). Its [offline test](plugins/lastfm#try-it-without-an-account) counts plays without saving or sending them.
- [Gamepad](plugins/gamepad) lets you control the player with a game controller.
- [korg (experimental)](plugins/korg) imports albums and fetches lyrics. Install the korg executable separately.

To connect an account, choose **Sign in** on the Yandex Music or Spotify page. After approval,
press Enter on **Open service** to switch tabs without starting or interrupting playback.
Press Enter on a track to play it. Each service has its own queue. To resume your local queue,
type `:source`, choose **Local library** and run `:resume-library`.

LRCLIB, Artist Pictures and Yandex Music are **Sandboxed**. Spotify, Last.fm, Gamepad and korg are **External**.
See the catalog guide to [update a plugin](catalog/README.md#update-an-installed-plugin)
or [sign out and uninstall it](catalog/README.md#uninstall-a-plugin).

## Build and test

Each plugin has its own Cargo package, version and manifest listing
its interfaces and permissions. The [SDK and protocol](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md)
live in the player repository.

Gamepad builds SDL2 from source. Install [its build dependencies](plugins/gamepad#build-from-source) before testing the workspace.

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
