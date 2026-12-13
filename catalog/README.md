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
