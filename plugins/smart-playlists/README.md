# Smart Playlists

Build up to four local playlists from filters. Each one appears in honeyamp’s Playlists tab. Refresh it from the command palette after a scan or a rule change.

## Build and install

Install [Rust stable](https://rustup.rs/) on macOS or Linux. Use the [tested honeyamp source](https://github.com/archhaze24/honeyamp/tree/7362d6713346b54a7199d8292b549036aa4c5163) at `../honeyamp` and install the [player build prerequisites](https://github.com/archhaze24/honeyamp/blob/7362d6713346b54a7199d8292b549036aa4c5163/docs/getting-started.md#building-on-macos). Quit any running copy of honeyamp. The last command builds and starts the matching player. These commands assume the default Cargo output directory. From the root of honeyamp-plugins, run

```sh
cargo build --locked --release -p honeyamp-smart-playlists
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/smart-playlists/plugin.json target/release/honeyamp-smart-playlists smart-playlists.hamp
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp --bin honeyamp
```

Choose an unused filename for the `.hamp` package. In **Settings → Plugins → Installed**, choose **Install from file…**, select `smart-playlists.hamp`, review the permissions and click **Install**. Select Smart Playlists and choose **Allow and enable**. Only install a build you trust. Native plugins run with your account’s full access.

## Make a playlist

1. Create a folder only you use for this player profile. In **Settings → Smart Playlists → Data folder**, enter its full path. Never share it between profiles, including after resetting the player. Playlist IDs can overlap.
2. Set **1 · Name** and **1 · Filter**. Try `seconds<240` for songs under four minutes. Choose **Sort** and a **Track limit** from 1 to 1000.
3. Close Settings. Press `:`, type `Preview smart playlist 1` and press Enter to check the matches. Run `:plugin smart.playlists refresh-1` to save. If you see “Repeat the same action to continue”, run that action again.
4. Press `gs`, select your playlist and press `p` to play. Refreshing leaves the current queue alone.

Use numbers 2 through 4 for the other playlists. To bind refresh to a shortcut, put this line under `[keymap.grid]` in the player config (`:open-config`) and run `:reload-config`. Press `,` then `s` in the grid.

```toml
"<leader> s" = "plugin smart.playlists refresh-1"
```

## Filters

Newest and Oldest sort by album year. Library follows the order returned by the player. Use `*` for all tracks. Combine conditions with `&` (all) and groups with `|` (any). For example, `artist~Miles & year>=1950 | title=Blue` includes songs by artists containing Miles from 1950 onward, plus any song titled Blue. Parentheses and literal `&` or `|` in values are unsupported.

- `artist`, `albumartist`, `album`, `title` accept `=`, `!=`, `~` (contains) and `!~` (excludes). Text comparisons ignore case.
- `year` (album year), `disc`, `number`, `seconds` (rounded down) and `starts` accept `=`, `!=`, `<`, `<=`, `>`, `>=` and nonnegative integers. Missing numbers do not match.

**Remember track starts** is off by default. Enable it for the Unheard and Favorites presets. It counts local queue entries observed playing while enabled. Pausing and resuming the same entry adds no start. Fast skips can be missed. The plugin cannot import past plays or tell whether you finished a song.

## Keep your edits

Refresh reuses the linked playlist, skips unchanged results and leaves empty matches alone. Rename the playlist and change its cover in Playlists. The Name setting only applies on creation.

After a manual track edit, restore the previous sequence or run `:plugin smart.playlists unlink-1` and refresh to create a separate list. Use the same steps after deleting the linked playlist. Unlink leaves the old playlist intact. If a change interrupts an update, check the playlist and refresh again. Interrupted creation can leave an empty list.

The plugin stores links, track IDs, optional counts and unfinished scans (including track metadata) in `smart-playlists-v1` inside Data folder. Uninstalling clears player settings but leaves that folder and your playlists in place.
