# Yandex Music for honeyamp

Browse the public catalog without signing in. Sign in to open your collection,
like music, stream full tracks and start the My Wave radio station. Availability depends on your
account and the track. The plugin skips previews.

Signing in to like or stream music requires a [Yandex OAuth app](https://oauth.yandex.ru/) for device sign-in in addition to your listener account.
New apps may lack Music access. We have no verified way to obtain that permission.
The account check confirms identity only.
Full tracks and My Wave have been tested with Yandex Plus. Try playing a track to check your access.

Searches, catalog IDs and account requests go to `api.music.yandex.net`.
The player loads covers from `avatars.yandex.net` and requests audio from
`storage.mds.yandex.net` and `mds.storage.yandex.net`. These undocumented endpoints may change.

Thanks to [Plastinka](https://github.com/welcomeforalone/plastinka-yamusic-rust)
for examples of how Yandex Music handles device sign-in, collections, audio formats and radio sessions.

## Install from the catalog

Use the latest [honeyamp development build](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md). Enable network access in Settings → Network.
In Settings → Plugins → Catalog, connect the official catalog. If already connected, check for updates under **Sources**.
In **Catalog**, select **Yandex Music** and review its permissions. After five seconds, choose **Install**.
If necessary, enable it under **Installed**. Choose **Installed → Music source → Yandex Music**.
If you installed the same version from a file, keep it. You do not need to reinstall.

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
in the extracted player folder and launch honeyamp. You can skip music folder setup. Enable network access in Settings → Network.
In Settings → Plugins → Installed, choose **Install from file…** and open the `.hamp` file you just built.

- **First install:** Review network access and playback events. Enable the plugin if needed.
- **Updating:** Review the new permissions.
  To stay signed in, select the checkbox that lets the update use your saved account before you click **Update**.
  If you leave it unchecked, enable the plugin and sign in again.

Select **Yandex Music** under **Settings → Plugins → Installed → Music source**.

## Check a Yandex Music account

If you kept your sign-in during the update, run the account check in step 4 immediately.

1. [Register your own Yandex app](https://yandex.ru/dev/id/doc/ru/register-client) for user sign-in
   or use an existing one that supports [device codes](https://yandex.ru/dev/id/doc/ru/codes/screen-code-oauth).
   Open the app in [Yandex OAuth](https://oauth.yandex.ru/) and copy its Client ID.
   The plugin requests the permissions already registered for your app. Use step 4 to test Music access.
2. Press `:` and enter `plugin honeyamp.yandex-music login`. If asked, enter your app's `client_id`.
   Check that the OAuth client dialog shows `https://oauth.yandex.ru/token`.
   Leave `client_secret` blank unless Yandex instructs you to use it for this app. Choose **Apply**.
   The player stores both values in the system credential store. Replacing them signs you out.
3. Press Enter to copy the code and Enter again to open
   [Yandex device authorization](https://oauth.yandex.ru/device). Paste the code there.
   Check the app name and permissions before confirming. Press Esc in honeyamp to cancel.
   If it expires, start sign-in again.
4. Wait for **Signed in** in honeyamp. Run `:plugin honeyamp.yandex-music check` in the player to see the result.
   A guest response means this sign-in cannot open your collection or play tracks.
   Check which account you used and whether your app has Music access in [Yandex OAuth](https://oauth.yandex.ru/).
   You can still search the catalog and browse **Public playlists**.

Run `:plugin honeyamp.yandex-music logout` to sign out. The player keeps your app registration.

## Play music

- In **Settings → Yandex Music → Start screen**, choose `home` for Home or `library-albums` for Albums.
  Home opens by default.
- Open **Albums** for your liked albums or **Home** for My Wave, liked albums and your playlists.
  Press Enter on an album, select a track and press Enter to play from there. To retry an expired link, play the track again.
- [Sign in](#check-a-yandex-music-account) to change your likes. Right-click a track, album, artist or public playlist
  in search results and choose **Like** or **Remove like**. If only **Like** appears for something you already
  like, open **Liked tracks**, **Albums** or **Artists** and remove the like there.
  For playlists, open **My playlists** and choose **Liked playlists**.
- Open **Home**, select **My Wave** and press Enter. For this station, the plugin sends starts, skips,
  completions and listening time to Yandex Music. If the session expires, start My Wave again.
- A collection may fail to load if its list exceeds 512 KiB. This limit does not apply to audio.

## Browse the catalog

- Open **Public playlists** to browse the grid. If the network goes down, you can still see
  a saved copy of the first page without images or navigation.
- Press Option+Space on macOS or Ctrl+Alt+Space on Windows and Linux to open a search window that checks your collection first.
- Press `/`, type a name and press Enter. Search groups tracks, artists, albums and playlists.
  Choose **Show All** beside a section to see more results. To search only one type, try
  `track:piano`, `artist:piano`, `album:piano` or `playlist:piano`.
- Open an artist to browse popular tracks, albums, guest appearances and similar artists.
  Choose **Show All** beside **Popular tracks** for the full track list.
- Use `j` and `k` to move and Esc to go back. Right-click a track and choose **Open** to see
  similar tracks, artists and albums.
- To open a single page, search for an ID such as `track:60847681` or paste a `https://music.yandex.ru/` link
  to an artist, album, track or playlist with numeric user and playlist IDs.
  Search for `playlists:414787002` to see public playlists by numeric user ID.
  For private playlists, use **My playlists**. Short links are unsupported.
