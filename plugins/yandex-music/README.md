# Yandex Music for honeyamp

Browse the public catalog without signing in. Sign in to open your collection,
like music, stream full tracks and start the My Wave radio station. The plugin needs a full track your
account can play without encryption. It skips previews.

To [sign in](#check-a-yandex-music-account), you need your own Yandex OAuth app with Music access.
Full tracks and My Wave have been tested with Yandex Plus.

Searches, catalog IDs and account requests go to `api.music.yandex.net`.
The player loads covers from `avatars.yandex.net`. Audio requests use `api.music.yandex.net`,
`storage.mds.yandex.net` or `mds.storage.yandex.net`. Yandex can redirect audio to a server
under `strm.yandex.net`. honeyamp doesn't forward cookies or authorization headers on these redirects.
Guest browsing sends no playback reports. After sign-in, My Wave reports when you start,
finish or skip a station track and how long you listened.

Thanks to [Plastinka](https://github.com/welcomeforalone/plastinka-yamusic-rust)
for examples of how Yandex Music handles device sign-in, collections, audio formats and radio sessions.

## Install from the catalog

Use [honeyamp 0.5.0 or later](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md#install)
or a current development build.
For your collection and full tracks, first [check whether Yandex has granted your app Music access](#check-a-yandex-music-account).
During setup you can choose **Music services**, allow network access and choose **Connect catalog**.
You can skip music folder setup for streaming.

1. If setup is complete, allow network access in **Settings → Network**. Open **Settings → Plugins → Find plugins**
   and choose **Connect official catalog** if needed.
2. Select **Yandex Music** and choose **Download and review**. Check for **Sandboxed** beside the version.
   Review network access, account permissions, radio requests and playback events.
   Leave **Allow and enable** checked and choose **Install** after five seconds.
3. The Yandex Music page opens. If it says **Disabled**, choose **Enable**, review access and choose **Allow and enable**.
   To return later, open **Settings → Plugins → Installed → Yandex Music**.

To browse as a guest, choose **Open service** below **Sign in**. Open **Public playlists**
or [search the catalog](#browse-the-catalog).

## Update Yandex Music

Check your version in **Settings → Plugins → Installed → Yandex Music**. Update from the same source.

- **From a file**. In [packages](../../catalog/packages), open the `honeyamp.yandex-music-` file
  with the latest version and use the download button, or [build it yourself](#build-and-install-from-a-file).
  Choose **Settings → Plugins → Install from file…** and select the new `.hamp` file.
- **From the catalog**. Open **Settings → Plugins → Catalogs**, choose **Check for updates**
  and select **Yandex Music** under **Find plugins**.

Review the permissions. To keep the plugin enabled, check **Enable the update** above **Update**.
This also lets the new version use your saved account, if any. For file updates, the box starts unchecked.
If the box is missing or unchecked, choose **Enable** after updating and sign in again if needed.
To browse as a guest, [sign out](#sign-out) if needed. On the Yandex Music page, choose
**Open service** below **Sign in**. You can [search the entire catalog](#browse-the-catalog) as a guest.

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
in the extracted player folder and launch honeyamp. Enable network access in **Settings → Network**.
Choose **Install from file…** at the top of **Settings → Plugins** and select the `.hamp` file.
For a first installation, review the permissions, leave **Allow and enable** checked
and choose **Install** after five seconds. On the Yandex Music page, choose **Open service** to browse
or **Sign in** for your collection.
For an [update](#update-yandex-music), check whether the plugin will stay enabled and keep your sign-in.

## Check a Yandex Music account

If you kept your sign-in during the update, skip to step 4.
Otherwise, you need your own Yandex app with Music access and support for
[device codes](https://yandex.ru/dev/id/doc/ru/codes/screen-code-oauth).
[Registering an app](https://yandex.ru/dev/id/doc/ru/register-client) does not guarantee Music access.
The plugin cannot grant that access. If step 5 still reports a guest account,
ask Yandex whether it can enable Music for your app, or [browse as a guest](#browse-the-catalog).

1. Open your app in [Yandex OAuth](https://oauth.yandex.ru/). Check its permissions and copy its Client ID.
   The plugin uses your app's permissions. It doesn't request a separate list when you sign in.
   This ID tells Yandex which app is requesting access.
2. Under **Settings → Plugins → Installed → Yandex Music**, choose **Sign in** at the top.
   If asked, paste your app's Client ID into `client_id`.
   Check that the OAuth client dialog shows `https://oauth.yandex.ru/token`.
   Leave `client_secret` blank unless Yandex instructs you to use it for this app. Choose **Apply**.
   The player stores both values in the system credential store. Changing them under **OAuth client** signs you out.
3. Press Enter to copy the code and Enter again to open
   [Yandex device authorization](https://oauth.yandex.ru/device). Paste the code there.
   Check the app name and permissions before confirming. Esc in honeyamp cancels the code and returns to the plugin page.
   If the code expires, choose **Sign in** again.
4. When **Signed in** appears, Settings stays open with **Open service** selected.
   Press Enter or click **Open service** to switch tabs. This leaves playback unchanged.
5. Run `:plugin honeyamp.yandex-music check` in the player to see the result.
   If Yandex returns a guest session, check which account you approved and your app's permissions in Yandex OAuth.
   You can still search and browse **Public playlists**. If Yandex recognizes your account,
   play a full track to check streaming access.

## Sign out

Choose **Sign out** below **Permissions and details** on the Yandex Music page.
honeyamp ends the session and removes the account cache and songs you chose to keep offline.
It keeps your Client ID and any client secret in the system credential store for your next sign-in. Outside Settings, you can also use
`:plugin honeyamp.yandex-music login` and `:plugin honeyamp.yandex-music logout`.

If you **Disable** or [uninstall](../../catalog/README.md#uninstall-a-plugin) the plugin, honeyamp also
forgets the Client ID and secret. You will need to enter them again. Files you saved separately to **Local library** stay there.
To revoke the app's access to your Yandex account, remove the app under [Data access in Yandex ID](https://id.yandex.ru/personal/data-access).

## Play music

- Under **Settings → Plugins → Installed → Yandex Music**, open **Start screen**.
  Choose **Home** or **Albums** with the arrow keys and press Enter. Esc keeps the previous choice.
  Home opens by default.
- Open **Albums** for your liked albums or **Home** for My Wave, liked albums and your playlists.
  Press Enter on an album, select a track and press Enter to play from there. To retry an expired link, play the track again.
- Open a playlist with Enter. Select a track and press Enter to play from there.
  In playlists and **Liked tracks**, rows marked **Unavailable** stay in the list.
  You can't start playback on those rows. Select any available song instead.
  The player skips unavailable rows when it builds the queue. The other tracks keep their order.
- [Sign in](#check-a-yandex-music-account) to change your likes. Right-click a track, album, artist or public playlist
  in search results and choose **Like** or **Remove like**. If only **Like** appears for something you already
  like, open **Liked tracks**, **Albums** or **Artists** and remove the like there.
  For playlists, scroll to **Liked playlists** under **My playlists**.
- For personal recommendations, select **My Wave** on **Home** and press Enter.
- To start **My Wave** from a track, select the song and press `W` or run `:track-wave`.
  In the queue, clear any marks with Esc before choosing a track.
  After filtering a list with `/`, press Enter to leave the field, select a track and press `W`.
  In **Entire catalog**, press `W` on the track, including after **Show All**.
  In the [search popup](https://github.com/archhaze24/honeyamp/blob/main/docs/search.md), use Ctrl+Shift+Enter.
  You can also right-click a track or the playing title and choose **Start track radio**.
  Use plugin 0.6.0-beta.31 or later with honeyamp 0.6.0 or later.
  On a development build, check for **Start track radio** in a playable track's menu while online.
  Yandex Music chooses the first song. It can start with the one you picked.
  If you picked the current track, it keeps its position even on pause, and recommendations follow it.
  If Yandex Music declines the request, your queue stays intact.
- Both stations send starts, skips, completions and listening time to Yandex Music.
  If the session expires, start the station again.
- Very large collections may fail to load if Yandex returns more than 512 KiB of track information at once.

## Listen offline

Check the player version in **About** and the [plugin version](#update-yandex-music) in Settings.
You need honeyamp 0.6.0 or later and plugin 0.6.0-beta.33 or later.
If the [latest release](https://github.com/archhaze24/honeyamp/releases/latest) is still 0.5.0,
wait for 0.6.0 or [build the development version](https://github.com/archhaze24/honeyamp/blob/dev/docs/getting-started.md#install)
from [source](https://github.com/archhaze24/honeyamp/tree/dev).

1. Sign in while connected. Select a track, album or playlist in Yandex Music.
   Right-click it or press Shift+F10. If Yandex lets your account play and save this music,
   choose **Keep offline**. If it is missing, [check the account](#check-a-yandex-music-account)
   and make sure you can stream the full song. Try another track. You can save the available
   songs individually. Only Yandex can grant offline access.
2. Open the **Offline** tab beside **Home** in honeyamp's Yandex Music view. Check how many songs are ready before you disconnect.
   Choose a saved playlist and press Enter to play. If some songs are missing,
   press Enter again to play the available ones. Esc keeps your queue.
3. To find a saved song, turn on **Available offline** in Yandex Music search.

Yandex limits how long you can listen offline. You can restart honeyamp while offline.
Stay signed in. The player doesn't show the deadline.
Before a trip, connect to the internet and choose **Update offline music** in **Offline**.
This asks Yandex for the current access period, retries missing tracks and checks for playlist changes.
Only Yandex can extend the deadline. Updates also run when you reconnect unless **Data Saver** is on in **Settings → Network**.

If you see **Unavailable offline**, reconnect and press F5 to check your account again.
[More about offline playback](https://github.com/archhaze24/honeyamp/blob/dev/docs/browsing.md#listen-offline).

## Edit your playlists

Use honeyamp 0.5.0 or later and [update the plugin](#update-yandex-music) to 0.6.0-beta.30 or later.
[Sign in](#check-a-yandex-music-account) and right-click a track in **Liked tracks** or press `M`.

- In 0.5.0, choose **Add to playlist…**. `P` opens the same Yandex Music picker.
- If you see **Add to Yandex Music playlist…**, choose that instead. On those older development
  builds, `P` only saves to a playlist on this computer.

Select a playlist you created and press Enter to add the track. Use **Load more playlists** for the next page.
Press Esc to cancel.
If the list is empty, create a playlist in the Yandex Music app or on its website, then reopen the picker.
Liked and generated playlists don't appear here.

To remove a track, open **My playlists** and open your playlist. Select the copy you want to remove,
press `M` and choose **Remove from this playlist…**. Check the name and choose **Remove**.
If the list changed or Yandex Music didn't confirm the edit, run `:sync` to refresh your collection.
Reopen the list and check whether the edit went through before trying again.

To find playlists saved on this computer after updating, type `:source`,
choose **Local library** and press `gs`.

## Browse the catalog

- Open **Public playlists** or press `g` then `u` for a selection of public playlists. Scroll down for more.
  If the connection drops, you may see a saved copy of the first page without images or navigation.
- Press Option+Space on macOS or Ctrl+Alt+Space on Windows and Linux to open a search window that checks your collection first.
- Press `/` in a list such as **Liked tracks** to filter it as you type. Press Tab to switch to the full catalog.
- Press Command+Shift+F on macOS or Alt+Shift+F on Windows and Linux to open **Entire catalog**.
  Type a name and press Enter. Search groups tracks, artists, albums and playlists.
  Press `A` in a section marked **Show All** to see more results. To search only one type, try
  `track:piano`, `artist:piano`, `album:piano` or `playlist:piano`.
- Click **Artists** or press `gr` to see artists you like. You can also find any artist in the catalog.
  Right-click an artist in either view and choose **Play artist**. With the keyboard, select the artist
  with the arrow keys and press Shift+Enter or `p`. Up to ten popular tracks replace the queue
  and the first starts immediately. You stay on the same page.
  Press Enter to open the profile instead. Use **Play** there to start the popular tracks
  or choose **Show All** beside **Popular tracks** for the full track list.
  The profile also shows albums, guest appearances and similar artists.
- Use `j` and `k` to move and Esc to go back. Right-click a track and choose **Open** to see
  similar tracks, artists and albums.
- To open a single page, search for an ID such as `track:60847681` or paste a `https://music.yandex.ru/` link
  to an artist, album, track or playlist with numeric user and playlist IDs.
  The plugin can't open short links directly.
- To find someone's public playlists, look for a number after `/users/` in a shared playlist link.
  For `/users/414787002/playlists/…`, enter `playlists:414787002` in **Entire catalog** and press Enter.
  If you have a short link, open it in a browser and check the full address.
  The plugin can't look up a user by name. For your private playlists, open **My playlists**.

## Track files

Right-click a track, album or playlist to [copy it or save it to your local library](https://github.com/archhaze24/honeyamp/blob/main/docs/library.md#yandex-music).
To download the selection, press ⌘⇧D on Mac or Ctrl+Shift+D on Windows and Linux. Files go under `Yandex Music/Album artist/Year - Album`.
Copying an album or playlist prepares a ZIP. Saving a playlist creates a local playlist with the downloaded tracks.
To add a destination, switch to **Local library**, choose **⋯ → Add music folder…**, then switch back to Yandex Music.
See the [user journeys](journeys/yandex.md) and [Canvas map](journeys/yandex.canvas) for the full set of actions.

## For Yandex

If you have any concerns about this plugin, please email me and we'll work it out together. Please don't sue me 🙃
