# Smart Playlists

Create playlists from rules in honeyamp's **Playlists** tab. They update when your local library changes. You can play them, change their covers and edit tracks like other playlists.

## Build and install

Use [Rust stable](https://rustup.rs/) and the [matching honeyamp source](https://github.com/archhaze24/honeyamp/tree/b59da8ac87b49871397298b28cf2c2cc700e58e0) in `../honeyamp`. Install the [player build prerequisites](https://github.com/archhaze24/honeyamp/blob/b59da8ac87b49871397298b28cf2c2cc700e58e0/docs/getting-started.md#building-on-macos) for your system and quit honeyamp. From the root of honeyamp-plugins, run these commands with Cargo's default output directory and an unused package filename. The last command starts the player.

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release --target wasm32-unknown-unknown -p honeyamp-smart-playlists
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/smart-playlists/plugin.json target/wasm32-unknown-unknown/release/honeyamp-smart-playlists.wasm smart-playlists.hamp
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp --bin honeyamp --features runtime-shaders
```

In **Settings → Plugins → Installed**, choose **Install from file…**, select `smart-playlists.hamp` and review the permissions. Click **Install** or **Update**, then **Enable** and **Allow and enable**. On the **Installed** tab, set the **Smart playlists** dropdown to `smart.playlists`.

Upgrading from 0.1? Copy your filters before updating. Your old playlists stay in place. Recreate the rules in new playlists. This version stores rules in honeyamp and cannot read the old data folder or import its play counts.

## Make a playlist

1. Switch to **Local** and press `gs` to open **Playlists**. Press `,` then `n` and choose **Smart playlist**.
2. Enter a name. Click **Artist** until it reads **Genre** and enter **Jazz**. Choose **Add condition** and click the field and comparison to set **Year > 1999**. Both conditions must match. Use **Add group** for an alternative, such as **Artist contains Miles**. Text ignores case. Durations use whole seconds.
3. Check the preview and choose **Save**. Zero matches can leave an empty playlist. Press `p` on its cover to play it once it has tracks.
4. To change the rule or refresh now, right-click the cover, choose **Smart playlist** and save. On an ordinary playlist this keeps all existing entries as manual tracks.

## Order, history and limits

**Settings → Smart Playlists** sets the order, match limit and play history filter for new playlists. Edits and automatic updates keep each playlist's saved settings. To replace them, turn on **Apply settings to existing playlists**, edit and save the playlist, then turn the switch off. Play counts come from honeyamp. Playing a song alone does not trigger an update.

With a match limit of 0, the plugin keeps all matches and refuses to save more than 5,000. To keep the first 5,000, set the limit to 5,000. Manual tracks do not count toward the limit. A library scan can take several seconds. If some playlists are still out of date after a scan, open and save individual lists.

## Keep your edits

Manual additions and duplicate entries stay. Removing a generated track excludes it from later updates, even after changing the rule. Add it back manually to hear it again. If you reorder tracks or add your own, the plugin keeps the remaining order and appends new matches. Refresh leaves the current queue alone.

Large updates add tracks in batches before rearranging them. An interruption can leave an empty or partially updated playlist. Remove any unwanted additions before saving again or the plugin may keep them as manual tracks.
