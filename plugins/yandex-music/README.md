# Yandex Music for honeyamp

Browse the public catalog without signing in. Sign in to open your collection,
like music, stream full tracks and start the My Wave radio station. Availability depends on your
account and the track. The plugin skips previews.

To sign in, you need an app ID that tells Yandex which app is requesting access to your account.
Use an existing app with Music access if you have one. Registering a new app does not guarantee
Music access. The plugin cannot grant it or detect which permissions your app lacks.
Full tracks and My Wave have been tested with Yandex Plus.

Searches, catalog IDs and account requests go to `api.music.yandex.net`.
The player loads covers from `avatars.yandex.net`. Audio requests use `api.music.yandex.net`,
`storage.mds.yandex.net` or `mds.storage.yandex.net`. Yandex can redirect audio to a server
under `strm.yandex.net`.

Thanks to [Plastinka](https://github.com/welcomeforalone/plastinka-yamusic-rust)
for examples of how Yandex Music handles device sign-in, collections, audio formats and radio sessions.

## Install from the catalog

When upgrading from Yandex Music beta.19, enable the new package and sign in again. Have your app ID ready.

Before installing beta.25, update to the latest [honeyamp development build](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md). Enable network access in Settings → Network.
In Settings → Plugins → Catalog, connect the official catalog. If already connected, check for updates under **Sources**.
In **Catalog**, select **Yandex Music** and review its permissions.
For a first installation, wait five seconds and choose **Install**.
If necessary, enable it under **Installed**. Choose **Installed → Music source → Yandex Music**.
For updates from beta.21 or later, review **Follow audio redirects to \*.strm.yandex.net**
and select the saved account checkbox before clicking **Update** to stay signed in.
If the checkbox is missing, review the new permissions. After updating, enable the plugin and sign in again.
A catalog update cannot replace a file installation. Keep using files for those updates.

## Build and install from a file

Download and extract the [plugin source archive](https://github.com/archhaze24/honeyamp-plugins/archive/refs/heads/main.zip)
and install Rust through [rustup](https://rustup.rs/). Download the
[honeyamp source archive](https://github.com/archhaze24/honeyamp/archive/refs/heads/main.zip)
and rename its extracted folder to `honeyamp`. Put both extracted folders side by side.
Run these commands from the plugin archive's top folder, which contains `plugins` and `Cargo.toml`. Use a new output filename if `yandex-music.hamp` already exists.

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release -p honeyamp-yandex-music --target wasm32-unknown-unknown
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/yandex-music/plugin.json target/wasm32-unknown-unknown/release/yandex-music.wasm yandex-music.hamp
```

If you already run the latest honeyamp from `main`, open it. Otherwise follow the [player build instructions](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md)
in the extracted player folder and launch honeyamp. You can skip music folder setup for streaming. Enable network access in Settings → Network.
In Settings → Plugins → Installed, choose **Install from file…** and open the `.hamp` file you just built.

- **First install:** Review network access and playback events. Enable the plugin if needed.
- **Updating:** Review the new permissions.
  To stay signed in, select the checkbox that lets the update use your saved account before you click **Update**.
  For beta.21 through beta.25 the sign-in settings match. If the box is missing or unchecked, enable the plugin and sign in again.

Select **Yandex Music** under **Settings → Plugins → Installed → Music source**.

## Check a Yandex Music account

If you kept your sign-in during the update, skip straight to the command in step 4.

1. [Register your own Yandex app](https://yandex.ru/dev/id/doc/ru/register-client) for user sign-in
   or use an existing one that supports [device codes](https://yandex.ru/dev/id/doc/ru/codes/screen-code-oauth).
   Open the app in [Yandex OAuth](https://oauth.yandex.ru/) and copy its Client ID.
   The plugin requests the permissions already registered for your app.
2. Press `:` and enter `plugin honeyamp.yandex-music login`. If asked, enter your app's `client_id`.
   Check that the OAuth client dialog shows `https://oauth.yandex.ru/token`.
   Leave `client_secret` blank unless Yandex instructs you to use it for this app. Choose **Apply**.
   The player stores both values in the system credential store. Replacing them signs you out.
3. Press Enter to copy the code and Enter again to open
   [Yandex device authorization](https://oauth.yandex.ru/device). Paste the code there.
   Check the app name and permissions before confirming. Press Esc in honeyamp to cancel.
   If it expires, start sign-in again. Wait for **Signed in** in honeyamp.
4. Run `:plugin honeyamp.yandex-music check` in the player to see the result.
   A guest response means this sign-in cannot open your collection or play tracks.
   Check the account and your app's permissions in Yandex OAuth. If the response is still guest, try an existing app with confirmed Music access.
   If the check succeeds, try playing a full track.
   A successful account check alone does not confirm streaming access.
   You can still search the catalog and browse **Public playlists**.

Run `:plugin honeyamp.yandex-music logout` to sign out. The player keeps your app registration.

## Play music

- In **Settings → Yandex Music → Start screen**, choose **Home** or **Albums**.
  Home opens by default.
- Open **Albums** for your liked albums or **Home** for My Wave, liked albums and your playlists.
  Press Enter on an album, select a track and press Enter to play from there. To retry an expired link, play the track again.
- [Sign in](#check-a-yandex-music-account) to change your likes. Right-click a track, album, artist or public playlist
  in search results and choose **Like** or **Remove like**. If only **Like** appears for something you already
  like, open **Liked tracks**, **Albums** or **Artists** and remove the like there.
  For playlists, scroll to **Liked playlists** under **My playlists**.
- Open **Home**, select **My Wave** and press Enter. For this station, the plugin sends starts, skips,
  completions and listening time to Yandex Music. If the session expires, start My Wave again.
- Very large collections may fail to load if Yandex returns more than 512 KiB of track information at once.

## Browse the catalog

- Open **Public playlists** to browse the grid. If the network goes down, you can still see
  a saved copy of the first page without images or navigation.
- Press Option+Space on macOS or Ctrl+Alt+Space on Windows and Linux to open a search window that checks your collection first.
- Press `/` in a list such as **Liked tracks** to filter it as you type. Press Tab to switch to the full catalog.
- Press Command+Shift+F on macOS or Alt+Shift+F on Windows and Linux to search the full catalog.
  Type a name and press Enter. Search groups tracks, artists, albums and playlists.
  Press Shift+A in a section marked **Show All** to see more results. To search only one type, try
  `track:piano`, `artist:piano`, `album:piano` or `playlist:piano`.
- Open an artist to browse popular tracks, albums, guest appearances and similar artists.
  Choose **Show All** beside **Popular tracks** for the full track list.
- Use `j` and `k` to move and Esc to go back. Right-click a track and choose **Open** to see
  similar tracks, artists and albums.
- To open a single page, search for an ID such as `track:60847681` or paste a `https://music.yandex.ru/` link
  to an artist, album, track or playlist with numeric user and playlist IDs.
  Search for `playlists:414787002` to see public playlists by numeric user ID.
  For private playlists, use **My playlists**. Short links are unsupported.

## Track files

Right-click a track, album or playlist to [copy it or save it to your local library](https://github.com/archhaze24/honeyamp/blob/main/docs/library.md#yandex-music).
To download the selection, press ⌘⇧D on Mac or Ctrl+Shift+D on Windows and Linux. Files go under `Yandex Music/Album artist/Year - Album`.
Copying an album or playlist prepares a ZIP. Saving a playlist creates a local playlist with the downloaded tracks.
To add a destination, switch to **Local library**, choose **⋯ → Add music folder…**, then switch back to Yandex Music.
See the [user journeys](journeys/yandex.md) and [Canvas map](journeys/yandex.canvas) for the full set of actions.

## For Yandex

If you have any concerns about this plugin, please email me and we'll work it out together. Please don't sue me 🙃
