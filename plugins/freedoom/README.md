# Play Freedoom in honeyamp

This native plugin runs Freedoom: Phase 2 in a honeyamp panel with keyboard controls and stereo sound. Use [honeyamp d26dabc](https://github.com/archhaze24/honeyamp/commit/d26dabc84da1a2d28714248e6b415f61e788ff1a) or newer so the panel catches short key presses. Closing the panel discards game progress and temporary saves.

## Build on macOS or Ubuntu

Install [Rust](https://rustup.rs/). On macOS, install the Xcode Command Line Tools with `xcode-select --install` if needed. On Ubuntu, install GCC, Make, curl and zstd.

Run this from the repository root:

```bash
bash plugins/freedoom/build.sh
```

The script downloads the PrBoom source and the Ubuntu package `freedoom=0.13.0-3`. It checks the SHA256 of both archives and the game data, builds the plugin for your machine and runs the tests. If your Mac cannot unpack Zstandard archives, install `zstd` with `brew install zstd` and run the script again.

If you already have `freedoom2.wad` from that Ubuntu package, skip the data download by running this instead:

```bash
FREEDOOM_WAD="$HOME/Downloads/freedoom2.wad" bash plugins/freedoom/build.sh
```

The script prints both file paths. If you plan to clean the build directory, move the downloaded `freedoom2.wad` somewhere permanent before selecting it in honeyamp.

## Install the plugin

Start a [development build of honeyamp](https://github.com/archhaze24/honeyamp/blob/d26dabc84da1a2d28714248e6b415f61e788ff1a/docs/getting-started.md). In Settings > Plugins > Installed, choose **Install from file** and select the printed `freedoom.hamp` path. Choose **Allow and enable** only if you trust the build. It runs with your user permissions.

In the Settings sidebar, open **Freedoom**, choose **Freedoom: Phase 2 data** and select `freedoom2.wad`.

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
