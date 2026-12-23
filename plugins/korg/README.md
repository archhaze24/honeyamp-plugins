# korg (experimental) for honeyamp

Import new albums and fetch synced lyrics from the player. This native plugin runs with your account's file and network access. Install only builds and executables you trust.

If Settings → Plugins → Installed lists the ID `korg`, check `:plugin korg status`, finish the job or run `:plugin korg cancel`, then disable the old plugin. The player treats `honeyamp.korg` as a separate plugin. Reenter your settings and update your shortcuts.

## Install from the catalog

In Settings → Network, allow network access. In Settings → Plugins → Catalog, connect the official catalog or refresh it under Sources. Select korg (experimental), review the permissions, then choose **Allow and enable** and **Install**. The package supports Windows and Linux on x64 and macOS on Intel and Apple Silicon.

## Requirements

Install [`opusenc` (opus-tools)](https://opus-codec.org/downloads/) for encoding. On a Mac with Homebrew, `brew install rust opus-tools` provides Rust, Cargo and the encoder. For optional cover cleanup and playback volume tags, install rsgain 3.1 or later and its `opus` preset as described in the korg README under `opus.ini`. On Windows, put `opusenc.exe` and any optional tools beside `korg.exe` and select that executable in Settings → korg (experimental). On macOS and Linux, tools must be in a standard Homebrew bin directory, /usr/local/bin, /usr/bin or /bin.

Install the korg executable separately, even if you installed the plugin from the catalog. [Install Rust and Cargo](https://rustup.rs/), then run `cargo install --locked --git https://github.com/archhaze24/korg.git --force`. Check `~/.cargo/bin/korg --help` for `--machine-v1` and `~/.cargo/bin/korg fetch --help` for `--file`. On Windows the default path is `%USERPROFILE%\.cargo\bin\korg.exe`.

## Build the plugin from source

Extract the [plugin source](https://github.com/archhaze24/honeyamp-plugins/archive/refs/heads/main.zip) as `honeyamp-plugins` and the [player source](https://github.com/archhaze24/honeyamp/archive/6dd3dc17a78b3624ef8ddb64b17c15e107579f3a.zip) as a folder named `honeyamp` alongside `honeyamp-plugins`. From the honeyamp-plugins root, run

```sh
cargo build --locked --release -p honeyamp-korg
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/korg/korg.json target/release/honeyamp-korg korg.hamp
```

Choose **Settings → Plugins → Installed → Install from file…**, select the package and review its permissions. Leave **Allow and enable** checked and click **Install**. After an update, if korg (experimental) is disabled, open it under Installed and choose **Allow and enable**.

## Configure korg

In **Settings → korg (experimental)**, leave **korg executable** at `~/.cargo/bin/korg` if installed with Cargo. Otherwise select the executable. Click the folder icon or press `p` on a path setting to browse. Press Enter to type a path. Choose separate existing folders for Source and Destination. Use the parent of your FLAC or MP3 album folders as Source. For a first import, put just one album folder under that parent. Include title, artist and album tags for lyrics. Destination receives Opus, copied MP3s and assets. Add it via **⋯ → Add music folder…**. Absolute paths and `~/` work. Leave Home folder empty for normal use.

### Convert source FLACs to CD quality

**Overwrite source FLACs at 16-bit/44.1 kHz** is off by default. Back up Source before enabling it. Every import then permanently replaces eligible FLACs throughout Source, even in albums you already imported. Cancellation leaves completed conversions in place.

Install FFmpeg (`brew install ffmpeg` on macOS). Check that `~/.cargo/bin/korg run --help` lists `--cd-quality`, substituting the executable selected in Settings. Enable the setting and run `:plugin honeyamp.korg preview`. Check the FLAC count even if no albums are pending. Run `:plugin honeyamp.korg run` to apply the changes. Turn the setting off to prevent future conversions.

korg skips FLACs already at CD quality and any file below 16 bits or 44.1 kHz. Conversion leaves existing Opus files in place.

To see each candidate, run `~/.cargo/bin/korg run --cd-quality --skip covers,lyrics,gain --dry-run -v -s ~/Music/flac -d ~/Music/opus` with your Source and Destination paths. Look for `Would replace`. If you enabled cover and ReplayGain updates, use `--skip lyrics` instead.

## Commands

Type `:` and search for korg, or enter the full command. Start with a preview.

| Command | Result |
| --- | --- |
| `:plugin honeyamp.korg doctor` | Check the executable and tools. Without rsgain or its preset, leave **Update covers and ReplayGain** off. |
| `:plugin honeyamp.korg preview` | Count pending albums and tracks without writing music. |
| `:plugin honeyamp.korg run` | Encode new albums, resume unfinished ones and sync covers, booklets and local lyric files. Assets can change in existing albums. **Update covers and ReplayGain** can rename, resize or re-encode source artwork and writes volume tags across both libraries. |
| `:plugin honeyamp.korg status` | Show current progress or the last result. |
| `:plugin honeyamp.korg cancel` | Stop at the next checkpoint. Current tools or requests may finish first. Completed changes stay in place. |
| `:plugin honeyamp.korg track` | Fetch missing synced lyrics beside the playing local track. |
| `:plugin honeyamp.korg album` | Include tracks with the same album title in that folder. |

Watch progress in the player. Click the indicator or repeat the running action to cancel. Quitting honeyamp or disabling korg also requests cancellation. Wait for the current operation to finish, then run the import again to resume. Each player profile allows one korg job at a time and stores its last result, including local paths. Successful imports refresh the library. If an album is missing, try `:rescan-library`.

After a crash, check `:plugin honeyamp.korg status` in the player. If korg is still running, wait or use `:plugin honeyamp.korg cancel`. After cancellation, resume with `:plugin honeyamp.korg run`. The player uses the source and destination in Settings → korg (experimental) and never requests a full ReplayGain rescan.

## Synced lyrics

Enable network access in honeyamp and **Allow korg lyrics requests** in korg settings to send tags and duration to LRCLIB. Turning off network access requests cancellation. A request in progress may finish. Imports never request lyrics.

See the [korg user journeys](journeys/korg.md) for cancellation, recovery and lyrics checks.

Right-click a local track or album and choose **Fetch synced lyrics with korg**. Playback can be stopped. korg saves a matching `.lrc` beside each selected file and keeps existing files, including untimed ones. The player refreshes after a save.

Menu actions pass each selected file directly to korg, even when other tracks have identical tags. The `track` and `album` commands search Destination or the configured Lyrics folder for the playing track. These commands need a unique match by title, artist, album and duration (within one second).

## Shortcuts

Run `:open-config`, add bindings under the existing grid section or create it, then run `:reload-config`. With the grid focused, press comma then k to import. Repeat to cancel.

```toml
[keymap.grid]
"<leader> k" = "plugin honeyamp.korg run"
"<leader> s" = "plugin honeyamp.korg status"
"<leader> z" = "plugin honeyamp.korg cancel"
"<leader> t" = "plugin honeyamp.korg track"
```

For a system-wide shortcut on macOS, add `"<C-A-k>" = "plugin honeyamp.korg run"` under `[hotkeys]` and restart honeyamp. This binds Control+Option+K.
