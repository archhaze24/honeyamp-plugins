# Smart Playlists

Create playlists from rules in honeyamp's **Playlists** tab. They update when your local library changes. You can play them, change their covers and edit tracks like other playlists.

## Build and install

Check the Smart Playlists version in **Settings → Plugins → Installed**. If it is 0.1.x, open **Settings → Smart Playlists** in the old player and copy the numbered **Filter** fields before upgrading. Keep Smart Playlists 0.2.x installed. Uninstalling deletes its stored rules.

Install [Rust stable](https://rustup.rs/) and the [player build prerequisites](https://github.com/archhaze24/honeyamp/blob/11a924436bf91e2facea47889288b2d6f6966709/docs/getting-started.md#install) for your system. Extract the [Smart Playlists source](https://github.com/archhaze24/honeyamp-plugins/archive/refs/heads/feat/smart-playlists.zip) and the [matching player source](https://github.com/archhaze24/honeyamp/archive/11a924436bf91e2facea47889288b2d6f6966709.zip) into the same parent folder. Rename the player folder `honeyamp`.

Quit honeyamp. Back up the entire [data folder](https://github.com/archhaze24/honeyamp/blob/11a924436bf91e2facea47889288b2d6f6966709/docs/getting-started.md#where-honeyamp-keeps-its-files), including `plugins.sqlite` and `user-data.sqlite`. The player upgrades the database. Returning to the old player requires restoring the backup.

Open a terminal in the extracted plugin folder, next to `Cargo.toml`. These commands assume Cargo builds into `target/`. If `smart-playlists.hamp` already exists, choose another name for the output and install that file. The last command starts the player.

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release --target wasm32-unknown-unknown -p honeyamp-smart-playlists
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/smart-playlists/plugin.json target/wasm32-unknown-unknown/release/honeyamp-smart-playlists.wasm smart-playlists.hamp
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp --bin honeyamp --features runtime-shaders
```

In **Settings → Plugins → Installed**, choose **Install from file…**, select `smart-playlists.hamp` and review the permissions. Choose **Install** for a new installation or **Update** for an upgrade. If **Update** is missing, cancel and keep the installed copy. Check its version under **Installed**. Only open a newer package with the same plugin ID. If the plugin is disabled, choose **Enable** and confirm **Allow and enable**. On the **Installed** tab, set the **Smart playlists** dropdown to `smart.playlists`.

## Upgrade existing playlists

**From 0.2.x**. Leave **Apply settings to existing playlists** off in **Settings → Smart Playlists**. In **Local**, press `g` then `s` to open **Playlists**, right-click each smart playlist cover and choose **Smart playlist**. Check the conditions, sort order and excluded count in the preview. If the rule is missing or looks wrong, cancel. Saving a replacement makes it the active rule. Otherwise choose **Save** once per playlist. Until then, the playlist stays playable but automatic updates pause. Saving copies the rule, order settings and exclusions into the player's database. The player keeps the rule until you delete the playlist.

To roll back, quit the player, move the current data folder aside and put a copy of the entire backup in its place. Open the player version you used to make the backup. Changes made after the backup will be absent.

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

## If a save fails

The player saves the name, tracks and rule together. If the operation fails, times out or is cancelled before the final write, it leaves the playlist unchanged. If someone edits the playlist during a save, reopen it and check the preview before retrying. If the library is empty, the plugin blocks a save that would remove generated tracks. Wait for the scan to finish.

If the plugin cannot read a saved rule, keep the original playlist. The track list alone cannot tell you the conditions or which tracks you added manually. Restore the [backup you made before upgrading](#build-and-install) as described in [Upgrade existing playlists](#upgrade-existing-playlists), or start a new playlist with the conditions and tracks you want.

Each playlist can hold up to 10,000 entries including manual tracks. The player stops each update after 30 seconds. Each rule can use 512 KiB. All Smart Playlists rules share 4 MiB and a limit of 1,024 playlists.

The rule stores the conditions, settings and IDs of matched and excluded tracks. If it is too large, keep the original playlist and create a smaller one. In **Settings → Smart Playlists**, leave **Apply settings to existing playlists** off. Set **Match limit on save** to a positive number below the current match count. Check the order and play history filter, then preview the new playlist before saving. Only the first matches in the selected order go into the new playlist. Manual additions have no separate label. Compare both playlists and add any missing tracks you want. If even a small rule fails, the shared limits may be full.
