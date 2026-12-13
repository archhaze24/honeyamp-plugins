# Official plugin catalog

In honeyamp, turn on network access in **Settings → Network** and choose **Settings → Plugins → Connect official catalog**.
The player checks the catalog signature. Choose a plugin to review its permissions.
Select the author’s name to open their profile. After five seconds, choose **Install**,
then select the installed plugin and choose **Allow and enable**.
See [the player guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#connect-a-plugin-catalog).

## Publish an update

A release consists of `plugins.json`, its detached
Ed25519 signature `plugins.json.sig` and the `.hamp` files under `packages/`. Each package contains a manifest and one Wasm module.

After [building both modules](../README.md#build-and-test), run this command from
the repository root to stage a new revision in an unused directory. Replace `2` with a number higher than the published revision.

```sh
cargo run --locked -p honeyamp-catalog -- 2 target/staging
```

Inspect `target/staging/catalog/plugins.json` and the packages beside it. The tool
does not sign or publish anything. Increase the version in the affected plugin’s Cargo.toml and
plugin.json whenever its package changes.

The publisher [signs the exact JSON bytes](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#publish-a-catalog)
with the catalog key before publishing the index, signature and packages together
in the repository’s `catalog/` directory. Keep the private key outside the repository.

Before publishing, put the detached signature in `target/staging/catalog/plugins.json.sig`.
Set `PUBLIC_KEY_HEX` to the 64 hex digits printed when you [created the signing key](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#publish-a-catalog). If someone else signs the catalog, confirm those digits directly with them over a separate channel.
Check the signed index and every listed package with the same verifier the player uses.

```sh
cargo run --locked -p honeyamp-catalog -- verify target/staging/catalog "$PUBLIC_KEY_HEX"
```

This checks the signature, expiration time, download URLs, package IDs, versions, sizes and
SHA-256 hashes. It reads local files only. Compare the revision with `catalog/plugins.json` on `origin/main` after fetching.

Refresh and sign the index before it expires, even when both plugins are unchanged. Each index is valid for 30 days.
