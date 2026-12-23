# Official plugin catalog

In honeyamp, turn on network access in **Settings → Network** and choose **Settings → Plugins → Catalog → Connect official catalog**.
The player checks the catalog signature. Choose a plugin to review its permissions.
After five seconds, choose **Install**.
If the plugin is disabled, select it under **Installed** and choose **Allow and enable**.
See [the player guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#connect-a-plugin-catalog).

## Publish an update

A release consists of `plugins.json`, its detached
Ed25519 signature `plugins.json.sig`, the signed display names and the `.hamp` files under `packages/`.
LRCLIB, Artist Pictures and Yandex Music use Wasm. Spotify, Last.fm, Gamepad and korg run native code as your user.
Each native package needs four builds covering Linux x64, Windows x64, Intel Macs and Apple Silicon.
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
