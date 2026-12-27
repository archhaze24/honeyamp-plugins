# Official plugin catalog

During setup, choose **Music services**, allow network access and choose **Connect catalog**.
If you already use honeyamp, allow network access in **Settings → Network**, then open
**Settings → Plugins → Find plugins** and choose **Connect official catalog** if needed.
honeyamp checks the catalog signature and lists available plugins and updates.

1. Select a [plugin](../README.md#choose-a-plugin) and choose **Download and review**.
   If you already have a `.hamp` file, choose **Install from file…** at the top of **Plugins** instead.
2. Check the author, permissions and [plugin type](../README.md#install-a-plugin).
   An **External** plugin can change files and use the network with your permissions on this computer.
   Leave **Allow and enable** checked to start using the plugin. Choose **Install** after five seconds
   for **Sandboxed** or ten for **External**.
3. The plugin page opens. If it says **Disabled**, choose **Enable**, review access and choose **Allow and enable**.
   For [Yandex Music](../plugins/yandex-music#check-a-yandex-music-account) or [Spotify](../plugins/spotify#connect-your-account),
   choose **Sign in**. After approval, press Enter on **Open service**.
   This closes Settings and opens the service without starting or interrupting playback.
   Last.fm uses a [separate login utility](../plugins/lastfm#connect-your-account).

To return to the [plugin page](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#open-a-plugin),
open **Settings → Plugins → Installed** and select the plugin. Check **Permissions and details**
or change settings there.

## Update an installed plugin

Open **Settings → Plugins → Catalogs** and choose **Check for updates** beside the official catalog.
Return to **Find plugins** and select the update. If you installed from a file, use
**Install from file…** with a newer package from the same publisher.

Review any new permissions. A change to **External** means the new version runs as a separate program.
To stay signed in, select the saved account option if offered. Choose **Update** when the countdown ends.
If the plugin is disabled, enable it on its page and sign in again if needed.
To use [another catalog](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#connect-a-plugin-catalog),
choose **Catalogs → Add catalog…**. Compare all 64 characters of the public key with a copy the publisher sent through another trusted channel.

## Uninstall a plugin

Before removing [Spotify](../plugins/spotify#sign-out), close Settings, type `:stop` in the player and press Enter.
For Last.fm, [stop sharing and sign out in the terminal](../plugins/lastfm#sign-out-or-clear-the-queue).

Open **Settings → Plugins → Installed** and select the plugin. For Spotify or
[Yandex Music](../plugins/yandex-music#sign-out), choose **Sign out** if available.
Choose **Uninstall** at the bottom of the page, then **Uninstall** again to confirm.
honeyamp removes the package, its previous version, its settings and the plugin data it manages.
Your music, playlists and listening history stay in place.

External plugins can also save files outside the player database. Look in the `plugins` folder
under [honeyamp's data folder](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md#where-honeyamp-keeps-its-files).
On Linux this defaults to `~/.local/share/honeyamp/plugins`, on macOS to
`~/Library/Application Support/honeyamp/plugins` and on Windows to `%APPDATA%\honeyamp\plugins`.

- Uninstalling Last.fm without signing out leaves its credentials in the system credential store
  and its queue in `plugin-honeyamp.lastfm/pending.json`.
- [korg](../plugins/korg#commands) leaves job reports in `plugin-honeyamp.korg`. The separate korg executable stays installed.
- Gamepad can leave an empty `plugin-honeyamp.gamepad/controller.lock` file. Uninstalling clears your bindings.
- [Soloist](../plugins/spotify#sign-out) keeps its own key and session outside the honeyamp folder.

## Publish an update

A release consists of `plugins.json`, its detached
Ed25519 signature `plugins.json.sig`, the signed display names and the `.hamp` files under `packages/`.
**Sandboxed** plugins use Wasm modules. **External** plugins use native executables.
Each External package needs four builds covering Linux x64, Windows x64, Intel Macs and Apple Silicon.
Before building, bump the version in the changed plugin's `Cargo.toml` and `plugin.json` (`korg.json` for korg).
Run `cargo check` from the repository root to refresh `Cargo.lock`. Commit the lockfile with the version change. Pushing that commit to `main` starts the builds. The catalog tool reuses published packages with unchanged versions and manifests.

For Last.fm, Gamepad or korg, download all four artifacts from [Native plugin builds](https://github.com/archhaze24/honeyamp-plugins/actions/workflows/native.yml) for that commit.
Extract each into a folder named after the artifact under `target/`, for example `target/native-x86_64-pc-windows-msvc/honeyamp-gamepad.exe`.
The catalog tool bundles the executables and checks their platforms.

For a Spotify update, open [Spotify builds](https://github.com/archhaze24/honeyamp-plugins/actions/workflows/spotify.yml)
and select the successful run for the commit with your new version. Download its four artifacts
and extract each into a folder named after its artifact under `target/`.
Use `personal` so each listener supplies their own Client ID. Replace `0.5.0` with the version in
`plugins/spotify/plugin.json`.

```sh
cargo run --locked -p honeyamp-spotify --example spotify-pack -- personal \
  target/spotify-aarch64-apple-darwin/honeyamp-spotify \
  target/spotify-x86_64-apple-darwin/honeyamp-spotify \
  target/spotify-x86_64-unknown-linux-gnu/honeyamp-spotify \
  target/spotify-x86_64-pc-windows-msvc/honeyamp-spotify.exe \
  target/honeyamp.spotify-0.5.0.hamp
```

Skip this step when the Spotify version is unchanged.
If `honeyamp-catalog` reports a manifest or client ID error, compare the package in `target/` (or `catalog/packages/` if absent) with `plugins/spotify/plugin.json`. Rebuild with `personal` if they differ or the package includes a client ID.

After [building any changed Wasm modules](../README.md#build-and-test), run this command from
the repository root to stage a new revision in an unused directory. Replace `3` with a number higher than the published revision.

```sh
cargo run --locked -p honeyamp-catalog -- 3 target/staging
```

Inspect `target/staging/catalog/plugins.json` and the packages beside it. The tool
also writes `plugins.json.names` from the package manifests. Each entry pairs a display name with the plugin ID and package digest. The tool does not sign or publish anything.

[Sign the exact bytes](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#publish-a-catalog) of `plugins.json` and `plugins.json.names` separately with the same key. Keep the private key outside the repository. Put the two 64-byte signatures next to the files as `plugins.json.sig` and `plugins.json.names.sig`.
Set `PUBLIC_KEY_HEX` to the 64 hex digits printed when you [created the signing key](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#publish-a-catalog). If someone else signs the catalog, confirm those digits directly with them over a separate channel.
Check the signed index and every listed package with the same verifier the player uses.

```sh
cargo run --locked -p honeyamp-catalog -- verify target/staging/catalog "$PUBLIC_KEY_HEX"
```

This checks the signature, expiration time, download URLs, package IDs, versions, sizes and
SHA-256 hashes. It reads local files only. Fetch `origin/main` and check that its catalog revision still matches the one you started from. If it changed, rebuild from the latest catalog and sign the new revision.

After verification, publish all four files together with the packages under `catalog/`.
Refresh and sign the index before it expires, even when the plugins are unchanged. Each index is valid for 30 days.
