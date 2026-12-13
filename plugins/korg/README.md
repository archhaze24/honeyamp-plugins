# Korg for honeyamp

Import new albums and fetch synced lyrics from the player. This native plugin runs with your account's file and network access. Install only builds and executables you trust.

## Requirements

Use macOS or Linux and [honeyamp with native plugin actions and settings](https://github.com/archhaze24/honeyamp/blob/7362d6713346b54a7199d8292b549036aa4c5163/docs/plugins.md). Tested with `honeyamp 0.4.0-dev+7362d67`.

Install `opusenc` (opus-tools) for encoding. On a Mac with Homebrew, `brew install rust opus-tools` provides Rust, Cargo and the encoder. For optional cover cleanup and playback volume tags, install rsgain 3.1 or later and its `opus` preset as described in Korg's README. Tools must be in a standard Homebrew bin directory, /usr/local/bin, /usr/bin or /bin.

## Build and install

You need a separate **Korg build with `--machine-v1` and `fetch`**. This integration build is not publicly distributed yet. If you have the compatible Korg source, run `cargo install --locked --path .` there and check both options with `korg --help`. Otherwise the plugin can be built but cannot run jobs.

Extract the [tested player source](https://github.com/archhaze24/honeyamp/archive/7362d6713346b54a7199d8292b549036aa4c5163.zip) as a folder named `honeyamp` alongside `honeyamp-plugins`. From the honeyamp-plugins root, run

```sh
cargo build --locked --release -p honeyamp-korg
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/korg/korg.json target/release/honeyamp-korg korg.hamp
```

Choose **Settings → Plugins → Installed → Install from file…**, select the new package, review its permissions and choose **Install**, then **Allow and enable**.

In **Settings → Korg**, enter the executable path without flags and two existing, separate folders. Choose the parent of your FLAC or MP3 album folders as Source. For a first import, put just one album folder under that parent. Include title, artist and album tags for lyrics. Destination receives Opus, copied MP3s and assets. Add it via **⋯ → Add music folder…**. Absolute paths and `~/` work. Leave Home folder empty for normal use.

## Commands

Type `:` and search for Korg, or enter the full command. Start with a preview.

| Command | Result |
| --- | --- |
| `:plugin korg doctor` | Check the executable and tools. Without rsgain or its preset, leave **Update covers and ReplayGain** off. |
| `:plugin korg preview` | Count pending albums and tracks without writing music. |
| `:plugin korg run` | Encode new albums, resume unfinished ones and sync covers, booklets and lyrics. Assets can change in existing albums. **Update covers and ReplayGain** can rename, resize or re-encode source artwork and writes volume tags across both libraries. |
| `:plugin korg status` | Show current progress or the last result. Repeat to refresh. |
| `:plugin korg cancel` | Stop at the next checkpoint. Current tools or requests may finish first. Completed changes stay in place. |
| `:plugin korg track` | Fetch missing synced lyrics beside the playing local track. |
| `:plugin korg album` | Include tracks with the same album title in that folder. |

For lyrics, turn on **Allow Korg lyrics requests**. This sends tags and duration to LRCLIB independently of honeyamp's network switch. Imports never request lyrics. Korg searches Destination or the configured Lyrics folder for a unique match by title, artist, album and duration (within one second). It skips existing `.lrc` files, including untimed ones.

One job runs at a time per Home folder. Korg continues if you close honeyamp or disable the plugin. Cancel before disabling or changing Home. Progress and the last result, including local paths, stay in `~/.honeyamp-korg`. The library normally refreshes automatically. Try `:rescan-library` if an album is missing and replay the track if lyrics have not refreshed.

## Shortcuts

Run `:open-config`, add bindings under the existing grid section or create it, then run `:reload-config`. With the grid focused, press comma then k to import.

```toml
[keymap.grid]
"<leader> k" = "plugin korg run"
"<leader> s" = "plugin korg status"
"<leader> z" = "plugin korg cancel"
"<leader> t" = "plugin korg track"
```

For a system-wide shortcut on macOS, add `"<C-A-k>" = "plugin korg run"` under `[hotkeys]` and restart honeyamp. This binds Control+Option+K.
