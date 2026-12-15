# Freedoom engine check

This native honeyamp job runs the PrBoom engine with Freedoom: Phase 2 data. It opens the menu with simulated buttons and checks for changing frames and nonzero audio samples. It opens no window and plays no sound. The player cannot display the game or send it live controls yet.

## Build and test on Ubuntu 26.04

Run these commands at the repository root with Rust, GCC, Make, an authenticated GitHub CLI and the Ubuntu package `freedoom=0.13.0-3` available. Use a fresh `target/core` directory for the first build. Only the exact `freedoom2.wad` from this package passes the SHA256 check.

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

## Try the job in honeyamp

In the same shell, save the tested package to a new file.

```bash
FREEDOOM_PACKAGE="$PWD/target/freedoom.hamp" cargo test --locked -p honeyamp-freedoom --test installed -- --ignored
```

Start a [development build of honeyamp](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md#building-on-linux). In Settings > Plugins > Installed, choose **Install from file** and select `target/freedoom.hamp`. Choose **Allow and enable** only if you trust the build. It runs with your user permissions. Select the file named by `FREEDOOM_WAD` in the Freedoom settings.

Press `:` in the player, type `plugin honeyamp.freedoom check` and press Enter. Expect a notification with 140 video frames and 102900 stereo frames. Repeat the command to cancel a running check.

The package includes the [PrBoom core](https://github.com/libretro/libretro-prboom/tree/ab781e69a8bdb1e8b086df960b09a786f69850f1). Keep the [Freedoom data](https://github.com/freedoom/freedoom) separate.
