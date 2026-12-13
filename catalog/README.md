# Official plugin catalog

The catalog is not published yet. A release consists of `plugins.json`, its detached
Ed25519 signature `plugins.json.sig` and the `.hamp` files under `packages/`. Each package contains a manifest and one Wasm module.

After [building both modules](../README.md#build-and-test), run this command from
the repository root to stage the first revision in a new directory:

```sh
cargo run --locked -p honeyamp-catalog -- 1 target/staging
```

Inspect `target/staging/catalog/plugins.json` and the packages beside it. The tool
does not sign or publish anything. For later revisions, use a larger number and a
fresh directory. Increase the version in the affected plugin’s Cargo.toml and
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
SHA-256 hashes. It reads local files only. Compare the revision with `catalog/plugins.json` on `origin/main` after fetching. Skip that comparison for the first publication.
