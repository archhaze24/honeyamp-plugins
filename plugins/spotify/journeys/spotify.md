# Spotify

[Journeys](https://github.com/archhaze24/honeyamp/blob/main/journeys/README.md) · [Routes](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md) · [Keys](https://github.com/archhaze24/honeyamp/blob/main/journeys/keys.md) · [Commands](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md) · [Motion](https://github.com/archhaze24/honeyamp/blob/main/journeys/motion.md) · [Guide](https://github.com/archhaze24/honeyamp/blob/main/journeys/guide.md)

[Setup guide](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/README.md) · Install and update Spotify, sign in, browse your library and control Spotify Connect, librespot or Soloist.

[Open the map](spotify.canvas)

### O01

**Install Spotify**

**Start** Network access is on in Settings → Network.

**Event** In Settings → Plugins → Find plugins, connect the official catalog and select Spotify (experimental). Choose Download and review. Check the red External warning. Leave Allow and enable checked and choose Install after ten seconds.

**Response** The Spotify page opens with Sign in selected.

**Check** Cancel if you do not trust the publisher. If installed without approval, choose Enable, review access and choose Allow and enable.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#check-a-plugin-before-installing) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/plugin.json) · [network](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#network) · [Plugins](https://github.com/archhaze24/honeyamp/blob/main/journeys/plugins.md)

### O02

**Register the browser callback**

**Start** You have Spotify Premium and a personal Web API app in the Spotify developer dashboard.

**Event** Save `http://127.0.0.1:43687/callback` as a redirect URI in the app.

**Response** The saved app shows its Client ID under Basic Information.

**Check** The address, port and path must match exactly.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#configuring-a-plugin-for-browser-sign-in) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/plugin.json)

### O03

**Save the Client ID**

**Start** Spotify is enabled and has no saved Client ID.

**Event** Choose Sign in under Settings → Plugins → Installed → Spotify (experimental). Paste the Client ID into `client_id`, leave `client_secret` empty and choose Apply.

**Response** The player saves the ID and opens the browser. Settings stays open.

**Check** Esc cancels the form. To replace a saved ID, choose OAuth client on the same page. This signs out the previous session.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#configuring-a-plugin-for-browser-sign-in) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/plugin.json)

### O04

**Sign in through the browser**

`:spotify login`

**Start** Sign in opened the browser with the saved Client ID.

**Event** Approve Spotify access in the browser and return to the plugin page.

**Response** The player saves the session in the system credential store. Signed in appears and focus moves to Open service.

**Check** The player waits for your choice. Outside Settings, use `:spotify login` or `:plugin honeyamp.spotify login` if the short name conflicts.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#account-sign-in) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/plugin.json) · [plugin](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#plugin) · [Plugins](https://github.com/archhaze24/honeyamp/blob/main/journeys/plugins.md)

### O05

**Update from the signed catalog**

**Start** Spotify is enabled and signed in.

**Event** In Settings → Plugins, choose Catalogs → Check for updates, then Find plugins → Spotify (experimental). Review access, select the saved account option if offered and choose Update.

**Response** The compatible update keeps Spotify enabled and reuses the saved account.

**Check** After restarting, open Liked songs. For an update from 0.5.0, enable Spotify, enter the Client ID and sign in again.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#updating-a-plugin-with-a-saved-account) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/plugin.json) · [Plugins](https://github.com/archhaze24/honeyamp/blob/main/journeys/plugins.md)

### O06

**Sign out of this profile**

`:spotify logout`

**Start** Spotify is signed in.

**Event** Run `:stop`. Under Settings → Plugins → Installed → Spotify (experimental), choose Sign out below Permissions and details.

**Response** Sign in returns to the top of the page. A separate device can still have its own session.

**Check** Sign out before uninstalling. The command `:spotify logout` also works. Revoke app access separately in Spotify account settings.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#account-sign-in) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/plugin.json) · [plugin](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#plugin) · [stop](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#stop)

### O07

**Recover a sign-in**

`:spotify login`

**Start** The browser closes early or Spotify refuses a request.

**Event** Check the redirect URI and Settings → Network. If honeyamp cannot read your sign-in, unlock your keychain or keyring and try again. To [sign in again](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/README.md#connect-your-account), close Settings, type `:spotify login` in honeyamp and press Enter.

**Response** After approval in Settings, choose Open service and reopen the affected page.

**Check** A playlist access error can persist even after sign-in. Check whether you own or edit that playlist.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#account-sign-in) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/main.rs) · [plugin](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#plugin)

### O08

**Select Spotify**

`Enter`

**Start** Settings → Plugins → Installed → Spotify (experimental) shows Signed in.

**Event** Press Enter on Open service or click it at the top of the Spotify page.

**Response** Settings closes. The player shows Home, Albums, Artists, Liked songs and Playlists.

**Check** Playing music continues. Stopped playback stays stopped. Check the device queue in the right sidebar when you start a track.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#open-a-plugin) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/catalog.rs) · [Music services](https://github.com/archhaze24/honeyamp/blob/main/journeys/service.md)

Motion without a recording · Settings closes as the Spotify tabs appear.

### O09

**Browse the library**

`gt · gT`

**Start** Spotify is the current source.

**Event** Click a tab or press g then t or g then T. Open a followed artist, a saved album or a playlist.

**Response** The highlight moves to the tab. Artist pages lead to releases. Albums and playlists open their tracks.

**Check** Return to a tab to check the previous selection and scroll position.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#music-sources) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/catalog.rs) · [next-view](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#next-view) · [previous-view](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#previous-view) · [Music services](https://github.com/archhaze24/honeyamp/blob/main/journeys/service.md)

Motion without a recording · The highlight follows the selected tab.

### O10

**Filter a collection**

`/ · Esc`

**Start** A full collection is open.

**Event** Press / and type part of a title. Switch the search scope to reach the catalog.

**Response** The list narrows to matching entries. Home offers catalog search directly.

**Check** Cancel with Esc and check that keyboard navigation works again.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/browsing.md#the-live-filter) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/catalog.rs) · [filter](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#filter) · [Music services](https://github.com/archhaze24/honeyamp/blob/main/journeys/service.md)

### O11

**Find music in the catalog**

`⌘/Alt+Shift+F · Enter`

**Start** You want music outside your library.

**Event** Click the magnifying glass, enter a query and press Enter. Open an artist in the results.

**Response** Spotify groups tracks, albums, artists and playlists. Opening an artist shows releases without starting device playback.

**Check** Open a section for more matches. Esc cancels a pending search. An older response must not replace a newer query. The command `:spotify search` opens Spotify's web player.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/browsing.md#the-live-filter) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/catalog.rs) · [search](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#search) · [Music services](https://github.com/archhaze24/honeyamp/blob/main/journeys/service.md)

### O12

**Explore Home**

**Start** Home is open.

**Event** Browse the sections as they arrive. Open a section heading when it links to a full list.

**Response** Home can show recent albums, playlists, saved albums, more releases by an artist and recently liked tracks.

**Check** Empty sections are skipped. A Daily Mix appears only if Spotify returns it among your playlists.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#music-sources) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/home.rs) · [Music services](https://github.com/archhaze24/honeyamp/blob/main/journeys/service.md)

Motion without a recording · Each populated section appears as it loads.

### O13

**Check a restricted playlist**

**Start** Spotify denies access to playlist contents.

**Event** Use Open in Spotify on the playlist or choose one you own or edit.

**Response** Open in Spotify sends the selected playlist to the web player.

**Check** Other albums and playlists should still open in honeyamp.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#music-sources) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/main.rs) · [plugin](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#plugin) · [Music services](https://github.com/archhaze24/honeyamp/blob/main/journeys/service.md)

### O14

**Load more items**

**Start** A collection has more than one page.

**Event** Move down the list. If Spotify reports that a page is too large, reduce Page size in Settings → Plugins → Installed → Spotify (experimental).

**Response** The plugin requests smaller pages the next time it loads the collection.

**Check** Choose a value from 2 to 10. After a rate limit, wait before retrying.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#open-a-plugin) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/plugin.json) · [Settings](https://github.com/archhaze24/honeyamp/blob/main/journeys/settings.md)

### O15

**Recover a missing section**

`:spotify login`

**Start** A section is empty or a page fails to load.

**Event** Check Settings → Network. If your system asks, allow honeyamp to read your saved Spotify sign-in. If Spotify asks for listening history, [sign in again](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/README.md#connect-your-account). On an error page, choose Try again. For a missing section, switch tabs and return.

**Response** The player requests the available sections again.

**Check** A missing recent album alone does not mean the session expired. Check the Albums or Liked songs tab too.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#account-sign-in) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/home.rs) · [plugin](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#plugin)

### O16

**Choose where to play**

`:stop · Enter · Esc`

**Start** Use `:stop` to end an active device session before switching. Pausing keeps the session active.

**Event** In Settings → Plugins → Installed → Spotify (experimental), open Playback device. Choose Spotify Connect for a speaker or phone in the Spotify app. Choose librespot or Soloist only if you set it up separately. Press Enter.

**Response** The player saves the choice for the next playback session.

**Check** Reopen the list, move to another device and press Esc. The saved choice stays selected.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#open-a-plugin) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/plugin.json) · [stop](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#stop) · [Settings](https://github.com/archhaze24/honeyamp/blob/main/journeys/settings.md)

### O17

**Use Spotify Connect**

**Start** Playback device is Spotify Connect.

**Event** If the device is idle, select it in Spotify, play a track and pause it. To control a song already playing, leave it playing and follow O20.

**Response** When you play a selection in honeyamp, Spotify Connect uses the active device.

**Check** If Spotify cannot find a device, start a track on it again. Verify which device is active before retrying.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#external-playback) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/device.rs) · [Playback and audio](https://github.com/archhaze24/honeyamp/blob/main/journeys/playback.md)

### O18

**Try a named librespot receiver**

**Start** Playback device is librespot.

**Event** Follow the [librespot setup instructions](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/README.md#try-a-named-librespot-receiver). Under Settings → Plugins → Installed → Spotify (experimental), set librespot device name to match the receiver.

**Response** The plugin sends controls to the named receiver.

**Check** Exactly one device must match. If songs skip or remain silent despite a moving clock, use Spotify Connect or Soloist.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#external-playback) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/device.rs) · [Playback and audio](https://github.com/archhaze24/honeyamp/blob/main/journeys/playback.md)

### O19

**Set up Soloist**

**Start** Playback device is Soloist.

**Event** Follow the [Soloist setup instructions](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/README.md#use-soloist-on-an-apple-silicon-mac). Review the local control warning in Settings → Plugins → Installed → Spotify (experimental).

**Response** Enabling I agree to local Soloist control allows the plugin to contact the local player.

**Check** Other apps or websites may control the local port without a password. Leave consent off if you do not accept that risk.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#external-playback) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/soloist.rs) · [Settings](https://github.com/archhaze24/honeyamp/blob/main/journeys/settings.md)

### O20

**Attach to an active session**

**Start** Spotify is already playing on a device.

**Event** Close Settings. In honeyamp, type `:spotify connect-session` for the Spotify app, `:spotify librespot-session` for librespot or `:spotify soloist-session` for Soloist. Press Enter.

**Response** Honeyamp pauses local playback and follows the current device track.

**Check** Check the title and elapsed time before pressing Play or Pause. An idle librespot receiver shows its name until you start a track.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#external-playback) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/plugin.json) · [plugin](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#plugin) · [Queue](https://github.com/archhaze24/honeyamp/blob/main/journeys/queue.md)

### O21

**Play a selection**

`Enter`

**Start** The receiver is ready.

**Event** Press Enter on a track or choose Play on an expanded album.

**Response** Local playback pauses. The receiver starts at the selected track and the player bar follows its position.

**Check** Confirm that you hear the selected song on the intended device. Check the album cover and the current track marker.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#external-playback) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/catalog.rs) · [activate](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#activate) · [Playback and audio](https://github.com/archhaze24/honeyamp/blob/main/journeys/playback.md)

Motion without a recording · The player bar changes to the device track.

### O22

**Recover a disconnected receiver**

`:stop`

**Start** The device drops out or a command times out.

**Event** Check playback on the receiver. If the track is still playing, follow O20 to reconnect. If needed, stop the session and select the receiver again in Spotify.

**Response** A fresh session reads the current device state.

**Check** The receiver may have acted before the timeout. Check the track before sending Next again.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#external-playback) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/device.rs) · [stop](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#stop) · [Playback and audio](https://github.com/archhaze24/honeyamp/blob/main/journeys/playback.md)

### O23

**Start Soloist on demand**

**Start** Local control is allowed. Soloist is installed and configured.

**Event** Set Soloist port to auto, enable Start Soloist on demand and play a track.

**Response** The plugin connects to a running receiver or starts an installed copy. If prompted, select honeyamp-Soloist in Spotify.

**Check** Allow up to 90 seconds to activate a newly started receiver. If the executable is missing, install it in `~/.local/bin` or run it manually.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#external-playback) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/soloist.rs) · [Plugins](https://github.com/archhaze24/honeyamp/blob/main/journeys/plugins.md)

### O24

**Connect to a running Soloist**

`:spotify soloist-status`

**Start** You prefer to start Soloist yourself.

**Event** Follow the [Soloist setup guide](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/README.md#use-soloist-on-an-apple-silicon-mac). On Mac, set Soloist port to `auto` or enter the number from `~/Library/Application Support/soloist/ws.port`.

**Response** Run `:spotify soloist-status` to see the receiver status. A manual port disables automatic startup.

**Check** If the port changes, stop the session and update the setting. If Soloist exits with code 10, replace the expired build.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#external-playback) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/soloist.rs) · [plugin](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#plugin) · [Settings](https://github.com/archhaze24/honeyamp/blob/main/journeys/settings.md)

### O25

**Inspect the queue**

**Start** A device session is active.

**Event** Open the queue panel and select a track.

**Response** The panel uses album numbers or playlist positions. Missing numbers fall back to positions in the visible queue.

**Check** After connecting to an existing session, expect the current track and up to 20 upcoming tracks. Check the order again after shuffle.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#external-playback) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/device.rs) · [Queue](https://github.com/archhaze24/honeyamp/blob/main/journeys/queue.md)

### O26

**Add one track**

**Start** A track is selected in Spotify.

**Event** Right-click a Spotify track and choose Add to queue if available.

**Response** The receiver appends the track to its own queue.

**Check** Check the order on the receiver if the new track is beyond the preview. Play next and mixing in local files are unavailable.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#external-playback) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/device.rs) · [Queue](https://github.com/archhaze24/honeyamp/blob/main/journeys/queue.md)

### O27

**Control playback**

`Space · [ · ] · w · e · Esc`

**Start** The player bar shows the device track.

**Event** Press Space to pause or resume. Skip a track, or hover over the progress bar and drag to seek.

**Response** The time label previews the target. Releasing the pointer sends the seek to the receiver when duration is known.

**Check** Esc cancels a drag. When the device omits duration, `?` then `w` explains why seeking is unavailable. Enable LRCLIB for lyrics lookup.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/playback.md#playback-on-another-device) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/device.rs) · [play-pause](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#play-pause) · [next](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#next) · [previous](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#previous) · [seek](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#seek) · [Lyrics and Now Playing](https://github.com/archhaze24/honeyamp/blob/main/journeys/lyrics.md)

Motion without a recording · The progress fill stays inside the rounded bar.

### O28

**Change order or volume**

`s · R`

**Start** The receiver reports its available controls.

**Event** Click Shuffle or Repeat. Drag the volume slider or click the speaker.

**Response** Shuffle toggles track order. Repeat cycles through all tracks, one track and off. Mute restores the last audible level when clicked again.

**Check** Missing controls stay hidden. Check `:repeat ` for supported modes and `:volume` for a reported value. Unmuting a device that connected muted starts at 25%.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/playback.md#playback-on-another-device) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/device.rs) · [shuffle](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#shuffle) · [repeat](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#repeat) · [volume](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#volume) · [mute](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#mute) · [Playback and audio](https://github.com/archhaze24/honeyamp/blob/main/journeys/playback.md)

Motion without a recording · The mode icons and slider follow device reports.

### O29

**Stop and return to local playback**

`,x · :stop · ×`

**Start** The device has control.

**Event** Click × in the playback bar, press `,x` or run `:stop`.

**Response** Honeyamp pauses the device, ends control and restores the paused local queue. A Soloist process started for this session exits.

**Check** Check that a manually started receiver stays open. Resume local playback explicitly or choose another receiver.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/playback.md#playback-on-another-device) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/spotify/src/soloist.rs) · [stop](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#stop) · [Playback and audio](https://github.com/archhaze24/honeyamp/blob/main/journeys/playback.md)
