# Yandex Music for honeyamp

Browse the public catalog without signing in. Sign in to open your collection,
like music, stream full tracks and start the My Wave radio station. Availability depends on your
account and the track. The plugin skips previews.

To [sign in](#check-a-yandex-music-account), you need a Yandex app with Music access.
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

Before installing beta.25, update to the latest [honeyamp development build](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md).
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
or [search the catalog](#browse-the-catalog). For your collection and full tracks,
[sign in](#check-a-yandex-music-account) on the Yandex Music page.

## Update Yandex Music

Open **Settings → Plugins → Catalogs** and choose **Check for updates**.
Select **Yandex Music** under **Find plugins**. If you installed from a file, use
**Install from file…** with a newer package instead. A catalog update cannot replace a file installation.

When upgrading from beta.19, enable the new package and sign in again. Have your app ID ready.
For updates from beta.21 or later, review **Follow audio redirects to \*.strm.yandex.net**
and select the saved account checkbox before clicking **Update** to stay signed in.
If the checkbox is missing or unchecked, review the new permissions, enable the plugin after updating and sign in again.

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
For an [update](#update-yandex-music), review the saved account option. Versions beta.21 through beta.25 use the same sign-in settings.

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
honeyamp clears the session and account cache. It keeps your Client ID and any client secret
in the system credential store for your next sign-in. Outside Settings, you can also use
`:plugin honeyamp.yandex-music login` and `:plugin honeyamp.yandex-music logout`.

If you **Disable** or [uninstall](../../catalog/README.md#uninstall-a-plugin) the plugin, honeyamp also
forgets the Client ID and secret. You will need to enter them again. Tracks you saved stay in your library.
To revoke the app's access to your Yandex account, remove the app under [Data access in Yandex ID](https://id.yandex.ru/personal/data-access).

## Play music

- Under **Settings → Plugins → Installed → Yandex Music**, open **Start screen**.
  Choose **Home** or **Albums** with the arrow keys and press Enter. Esc keeps the previous choice.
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
