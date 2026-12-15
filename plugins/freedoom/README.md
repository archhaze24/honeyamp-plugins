# Play Freedoom in honeyamp

This native plugin runs Freedoom: Phase 2 in a honeyamp panel with keyboard controls and stereo sound. Build honeyamp at the `rev` listed for `honeyamp-plugin-sdk` in [Cargo.toml](Cargo.toml) to get the matching panel support. Closing the panel discards game progress and temporary saves.

## Build and test on Ubuntu 26.04

Run these commands at the repository root with Rust, GCC, Make, an authenticated GitHub CLI and the Ubuntu package `freedoom=0.13.0-3` available. Only the exact `freedoom2.wad` from this package passes the SHA256 check. Disable debug symbols to fit the plugin size limit.

```bash
mkdir -p target
mkdir target/core
export CARGO_PROFILE_DEV_DEBUG=0
export PRBOOM_DIR="$PWD/target/core"
gh api repos/libretro/libretro-prboom/tarball/ab781e69a8bdb1e8b086df960b09a786f69850f1 | tar -xz -C "$PRBOOM_DIR" --strip-components=1
make -C "$PRBOOM_DIR" -j2 STATIC_LINKING=1 TARGET=libprboom.a GIT_VERSION=ab781e6
(cd target && apt download freedoom=0.13.0-3 && dpkg-deb -x freedoom_0.13.0-3_all.deb data)
export FREEDOOM_WAD="$PWD/target/data/usr/share/games/doom/freedoom2.wad"
cargo test --locked -p honeyamp-freedoom -- --include-ignored --nocapture
```

Without `PRBOOM_DIR`, Cargo builds the plugin without the engine and skips the engine tests.

## Install the plugin

In the same shell, save the tested package to a new file. Pick another filename if `freedoom.hamp` already exists.

```bash
FREEDOOM_PACKAGE="$PWD/target/freedoom.hamp" cargo test --locked -p honeyamp-freedoom --test installed -- --ignored
```

Start a [development build of honeyamp](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md#building-on-linux). In Settings > Plugins > Installed, choose **Install from file** and select `target/freedoom.hamp`. Choose **Allow and enable** only if you trust the build. It runs with your user permissions. Select the file named by `FREEDOOM_WAD` in the Freedoom settings.

The package includes the [PrBoom engine](https://github.com/libretro/libretro-prboom/tree/ab781e69a8bdb1e8b086df960b09a786f69850f1). Keep the [Freedoom data](https://github.com/freedoom/freedoom) separate.

## Play

Press `:` in the player, type `plugin honeyamp.freedoom play` and press Enter. Press M to open the game menu. Use the arrow keys and E or Enter to choose New Game and a difficulty. The game pauses when the panel loses focus. Esc closes the panel.

| Keys | Action |
| --- | --- |
| W and S or Up and Down | Move forward and backward |
| Left and Right | Turn |
| A and D | Move sideways |
| R | Hold to run |
| E or Enter | Use a switch or open a door |
| Space | Fire |
| Q and F | Select the previous or next weapon |
| Tab | Toggle the map |
| Backspace | Go back in the menu |

For a silent test, run `plugin honeyamp.freedoom check` instead. Expect a notification with 140 video frames and 102900 stereo frames. Repeat the command to cancel the test.
