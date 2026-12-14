# Smart Playlists

Create playlists from rules in honeyamp's **Playlists** tab. They update when your local library changes. You can play them, change their covers and edit tracks like other playlists.

## Build and install

Use [Rust stable](https://rustup.rs/) and the [matching honeyamp source](https://github.com/archhaze24/honeyamp/tree/18f6a53878f4125d6914e3293f1565c694628fd6) in `../honeyamp`. Install the [player build prerequisites](https://github.com/archhaze24/honeyamp/blob/18f6a53878f4125d6914e3293f1565c694628fd6/docs/getting-started.md#building-on-macos) for your system and quit honeyamp. Before starting the new player, copy the entire [data folder](https://github.com/archhaze24/honeyamp/blob/18f6a53878f4125d6914e3293f1565c694628fd6/docs/getting-started.md#where-honeyamp-keeps-its-files), including `plugins.sqlite` and `user-data.sqlite`. The player upgrades the database. Returning to the old player requires restoring the backup. From the root of honeyamp-plugins, run these commands with Cargo's default output directory and an unused package filename. The last command starts the player.

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release --target wasm32-unknown-unknown -p honeyamp-smart-playlists
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/smart-playlists/plugin.json target/wasm32-unknown-unknown/release/honeyamp-smart-playlists.wasm smart-playlists.hamp
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp --bin honeyamp --features runtime-shaders
```

If you use 0.2.x, keep it installed. Uninstalling deletes its stored rules. If you use 0.1.x, copy your filters first.

In **Settings → Plugins → Installed**, choose **Install from file…**, select `smart-playlists.hamp` and review the permissions. Choose **Install** for a new installation or **Update** for an upgrade. If **Update** is missing on an upgrade, cancel and check that you opened the same profile. Click **Enable** and **Allow and enable**. On the **Installed** tab, set the **Smart playlists** dropdown to `smart.playlists`.

## Upgrade existing playlists

**From 0.2.x**. Leave **Apply settings to existing playlists** off in **Settings → Smart Playlists**. In **Local**, press `g` then `s` to open **Playlists**, right-click each smart playlist cover and choose **Smart playlist**. Check the conditions, sort order and excluded count in the preview. If the rule is missing or looks wrong, cancel. Saving a replacement makes it the active rule. To recover the original, quit the player and restore the whole backup. This also undoes later changes to your data. Otherwise choose **Save** once per playlist. Until then, the playlist stays playable but automatic updates pause. Saving copies the rule, order settings and exclusions into the player's database. The old copy stays in plugin storage. The player now keeps the rule until you delete the playlist.

**From 0.1.x**. Your old playlists stay in place. Recreate the rules in new playlists. This version stores rules in honeyamp and cannot read the old data folder or import its play counts.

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

The player saves the name, tracks and rule together. Cancelling before the final save leaves the playlist unchanged. If someone edits the playlist during a save, reopen it and check the preview before retrying.

Each playlist can hold up to 10,000 entries including manual tracks. The player stops each update after 30 seconds. Each rule can use 512 KiB. All Smart Playlists rules share 4 MiB and a limit of 1,024 playlists. If a rule is too large, lower the match limit and save again.
