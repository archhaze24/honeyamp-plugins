# Yandex Music

[Journeys](https://github.com/archhaze24/honeyamp/blob/main/journeys/README.md) · [Routes](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md) · [Keys](https://github.com/archhaze24/honeyamp/blob/main/journeys/keys.md) · [Commands](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md) · [Motion](https://github.com/archhaze24/honeyamp/blob/main/journeys/motion.md) · [Guide](https://github.com/archhaze24/honeyamp/blob/main/journeys/guide.md)

Sign-in, Home, library sync, likes, My Wave, downloads and offline listening.

[Open the map](yandex.canvas)

### Y01

**Allow network access**

`:network on`

**Start** You want to browse or stream Yandex Music.

**Event** Turn on Network access in Settings → Network.

**Response** The player allows online requests. Individual plugin permissions still apply.

**Check** If the Yandex Music page offers Network access, open it, turn the switch on and press Esc to return.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#connect-a-plugin-catalog) · [network](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#network) · [Settings](https://github.com/archhaze24/honeyamp/blob/main/journeys/settings.md)

### Y02

**Connect a plugin catalog**

**Start** Network access is on.

**Event** In Settings → Plugins → Find plugins, choose Connect official catalog.

**Response** The player checks the signature and lists new plugins and updates.

**Check** If already connected, choose Catalogs → Check for updates and return to Find plugins. A failed refresh leaves installed packages in place.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#connect-a-plugin-catalog)

Motion without a recording · The catalog list replaces Connect official catalog

### Y03

**Review Yandex Music**

**Start** The official catalog is connected.

**Event** Select Yandex Music under Find plugins and choose Download and review.

**Response** Sandboxed appears next to the version. The review shows the author, account access, radio requests, network hosts and playback events.

**Check** Cancel stops installation. A current package installed from a file needs no reinstall.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#connect-a-plugin-catalog) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/main_window/settings/view/review.rs#L193)

- Demo · [Download and review opens the signed Yandex Music package](https://raw.githubusercontent.com/archhaze24/honeyamp-media/5230773f2233e146b82bca9483ec9a40533297da/clips/settings-service-download.gif)
- Demo · [The Yandex Music permissions scroll while Allow and enable stays in view](https://raw.githubusercontent.com/archhaze24/honeyamp-media/5230773f2233e146b82bca9483ec9a40533297da/clips/settings-service-review.gif)

### Y04

**Install Yandex Music**

`→ then Enter`

**Start** You have reviewed the permissions.

**Event** Leave Allow and enable checked. After five seconds, move from Cancel to Install and press Enter.

**Response** The Yandex Music page opens with Sign in selected.

**Check** With the box cleared, Enable takes focus. Choose Enable, review the permissions and choose Allow and enable.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#open-a-plugin)

- Demo · [Installing Yandex Music leaves Sign in selected on its page](https://raw.githubusercontent.com/archhaze24/honeyamp-media/552b0fd11d80c4b44d7cb8b80c3fbe5410d9b4cb/clips/settings-service-install.gif)

### Y05

**Update from a file**

**Start** You installed Yandex Music from a file.

**Event** Choose Install from file… at the top of Settings → Plugins. Select a newer `.hamp` file.

**Response** The player compares versions and shows permissions. You can confirm the Sandboxed update after five seconds.

**Check** Cancel keeps the current version. Check Enable the update to keep the plugin on with any saved sign-in. If the box is missing or unchecked, Update disables the plugin and clears its saved sign-in.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#updating-a-plugin-with-a-saved-account) · [Plugins](https://github.com/archhaze24/honeyamp/blob/main/journeys/plugins.md)

- Demo · [Canceling a file update leaves the earlier version of Yandex Music installed](https://raw.githubusercontent.com/archhaze24/honeyamp-media/f3ea5acf53db46ec934f9011d548687d26eba8c9/clips/settings-service-update.gif)

### Y06

**Keep the account signed in**

`Shift+Tab · Space · Tab twice · Enter`

**Start** My Wave is paused. The update offers to keep the saved account.

**Event** Review redirects to *.strm.yandex.net. If the saved account box is empty, press Shift+Tab from Cancel, then Space.

**Response** Choosing Update with the box checked keeps Yandex Music enabled and signed in.

**Check** After restart, check the selected service, resume the track and check queue covers. Without the option, enable the plugin and sign in again.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#updating-a-plugin-with-a-saved-account)

### Y07

**Select Yandex Music**

`Enter`

**Start** Yandex Music is enabled.

**Event** Open Settings → Plugins → Installed → Yandex Music.

**Response** The plugin page offers Sign in and Open service. If already signed in, Open service comes first.

**Check** Press Enter on Open service to close Settings and switch tabs. Music keeps playing. Stopped playback stays stopped.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#open-a-plugin) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/main_window/settings/page.rs#L41)

- Demo · [The Installed list opens the Yandex Music page and the focus moves to Open service](https://raw.githubusercontent.com/archhaze24/honeyamp-media/552b0fd11d80c4b44d7cb8b80c3fbe5410d9b4cb/clips/settings-service-select.gif)

### Y08

**Choose the start screen**

`Enter · ↑ ↓ · Enter · Esc`

**Start** Settings → Plugins → Installed → Yandex Music is open.

**Event** On the Yandex Music plugin page, open Start screen. Choose Home or Albums and press Enter.

**Response** The selected tab comes first. Home is the default.

**Check** Reopen the list and move to the other option. Esc keeps the previous choice.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#open-a-plugin) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/main.rs#L576)

### Y09

**Start sign-in**

`Enter · :plugin honeyamp.yandex-music login`

**Start** Network access is on. The Yandex app supports device codes.

**Event** Choose Sign in at the top of the Yandex Music plugin page.

**Response** First use opens the OAuth client form. With a saved ID, a code appears.

**Check** If storage is unavailable, unlock the system credential store and retry. Outside Settings, use `:plugin honeyamp.yandex-music login`.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#account-sign-in) · [plugin](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#plugin)

### Y10

**Enter the Yandex Client ID**

`Enter on Apply`

**Start** Sign in opened the form because no Client ID is saved.

**Event** Check that the form shows https://oauth.yandex.ru/token. Enter your app's Client ID in `client_id` and choose Apply.

**Response** honeyamp saves the app details in the system credential store and requests a Yandex code.

**Check** Leave `client_secret` blank unless Yandex tells you to use it for this app. Esc cancels. On a database error, press Enter to retry with the same details.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#account-sign-in) · [Route 11](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md#route-11)

- Demo · [Retry Apply after a database error without retyping the sample Yandex Client ID](https://raw.githubusercontent.com/archhaze24/honeyamp-media/3e87ca2a4eaad6950274bc5bf826983d5d64e531/clips/yandex-client-id.gif)

### Y11

**Copy the code**

`Enter · Copy`

**Start** Yandex Music shows a sign-in code.

**Event** Press Enter on Copy.

**Response** The code goes to the clipboard. The outline moves to Open in browser and the button turns yellow.

**Check** Press Left to return to Copy. Tab moves to Open in browser and then Cancel. Shift+Tab moves back.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#account-sign-in) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/api/plugins/background/device.rs#L138) · [Route 11](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md#route-11)

- Demo · [Copy a sample Yandex code, move between buttons with Tab and Shift+Tab, then press Esc to cancel](https://raw.githubusercontent.com/archhaze24/honeyamp-media/3e87ca2a4eaad6950274bc5bf826983d5d64e531/clips/account-tab.gif)

### Y12

**Open the browser**

`Enter · Open`

**Start** Copied code.

**Event** The user presses Enter again.

**Response** The default browser opens the Yandex confirmation page. The player waits for a response.

**Check** Check https://oauth.yandex.ru/device and the app name before approving. If the code expires, choose Sign in again.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#account-sign-in) · [Route 11](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md#route-11)

### Y13

**Authorize the app**

**Start** You started sign-in on the plugin page.

**Event** Enter the code in the browser, approve access and return to honeyamp.

**Response** Settings stays open. Signed in appears and Open service takes focus.

**Check** Press Enter to open Yandex Music. No track starts automatically. Denying access leaves the personal collection private.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#open-a-plugin) · [Route 11](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md#route-11)

### Y14

**Cancel sign-in**

`Esc`

**Start** You started sign-in on the Yandex Music plugin page.

**Event** Press Esc while the sign-in code is visible.

**Response** The code fades out. Focus returns to Sign in on the plugin page.

**Check** Press Enter to request another code, or choose Open service to browse as a guest. With reduced motion the code disappears immediately.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#account-sign-in) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/api/plugins/background/device.rs#L346) · [Route 11](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md#route-11)

- Demo · [Copy a sample Yandex code, move between buttons with Tab and Shift+Tab, then press Esc to cancel](https://raw.githubusercontent.com/archhaze24/honeyamp-media/3e87ca2a4eaad6950274bc5bf826983d5d64e531/clips/account-tab.gif)

### Y15

**Check the account**

`:plugin honeyamp.yandex-music check`

**Start** The plugin page shows Signed in.

**Event** Press Enter on Open service, then run the account check in the player.

**Response** The player reports whether Yandex Music recognizes the account without requesting a stream.

**Check** Try a full track to test playback. If Yandex still reports a guest, use public search or ask Yandex about Music access for your app.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#account-sign-in) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/main.rs#L618) · [plugin](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#plugin)

### Y16

**Sign out**

`:plugin honeyamp.yandex-music logout`

**Start** My Wave is playing.

**Event** On the Yandex Music plugin page, choose Sign out below Permissions and details.

**Response** Playback pauses. The player clears search and offline copies. The queue, Client ID and separate Local files stay.

**Check** Sign in with another account. Press Play to check access again. The first account's offline copies must be gone.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#trouble-signing-out) · [plugin](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#plugin)

### Y17

**Open Home**

`go`

**Start** Service page.

**Event** Type go to open Home.

**Response** My Wave appears with recommendations and collection sections. Recently played fades in below My Wave when the page loads.

**Check** Try a slow connection and an empty history. Empty sections stay hidden. Sign in to see your collection.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/keyboard.md#going-places-g) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/library.rs#L316) · [view](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#view) · [Route 11](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md#route-11) · [Route 13](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md#route-13)

- Demo · [Four recent tracks fade in below My Wave when Home loads](https://raw.githubusercontent.com/archhaze24/honeyamp-media/332953c89ae96d3819fae1a6ff7c450cf4906dd7/clips/svc-recent-tracks.gif)

### Y18

**Expand a section**

`A · Esc`

**Start** Service home.

**Event** The user presses A on a linked section.

**Response** The player opens the full list. Esc returns home.

**Check** Sections without a link have no button.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/keyboard.md#going-places-g) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/library.rs#L316)

- Demo · [A opens all the top tracks and Esc returns to the section](https://raw.githubusercontent.com/archhaze24/honeyamp-media/16bb8aa4d4b86fb873b270e3c60287f7f65d977e/clips/svc-show-all.gif)

### Y19

**Browse liked albums**

`ga`

**Start** Service page.

**Event** The user types ga.

**Response** The album grid appears. A heart shows on a focused or hovered cover.

**Check** An empty collection has no tracks to play.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/keyboard.md#going-places-g) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/library.rs#L5) · [view](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#view)

- Demo · [The liked album keeps its heart as focus moves to another cover](https://raw.githubusercontent.com/archhaze24/honeyamp-media/91702b87290771b69f5635782acc3ed31aa6a347/clips/svc-grid-focus.gif)

### Y20

**Browse liked artists**

`gr · Enter · Shift+Enter · p`

**Start** Service page.

**Event** Type gr to open Artists. Select an artist with the arrows and press Shift+Enter or p, or right-click and choose Play artist.

**Response** Up to ten popular tracks replace the queue. The grid of liked artists stays open.

**Check** Enter opens the artist profile. Esc returns to the grid. An artist with no playable songs leaves the queue unchanged.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/keyboard.md#going-places-g) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/library.rs#L5) · [view](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#view) · [activate](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#activate) · [play-selection](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#play-selection) · [play-album](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#play-album) · [context-menu](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#context-menu)

- Demo · [Play artist starts Sky song 03 and queues Sky song 01 without leaving Artists](https://raw.githubusercontent.com/archhaze24/honeyamp-media/332953c89ae96d3819fae1a6ff7c450cf4906dd7/clips/svc-artist-quick.gif)

### Y21

**Browse liked tracks**

`gf`

**Start** Yandex Music Home after sign-in.

**Event** Press `g` then `f`.

**Response** The list opens. The first page shows up to 24 tracks.

**Check** Later pages load up to 60 tracks each. Scroll for more if Settings → Network → Data Saver is on. Compare rows 25 and 85 with Yandex. Count Unavailable rows too.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/keyboard.md#going-places-g) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/library.rs#L222) · [view](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#view)

- Demo · [The outline crosses the covers moving down the list and back up](https://raw.githubusercontent.com/archhaze24/honeyamp-media/7e6636a240244a4cdfb8112d64e4e20d70eac479/clips/svc-rows.gif)

### Y22

**Filter liked tracks**

`/ · ↑ ↓ · Enter · Shift+Enter · P · Tab · Esc`

**Start** Liked tracks.

**Event** The user types part of a title in the filter field.

**Response** Matches from loaded likes appear first. After a restart the filter can reuse saved titles in the current order. New matches fade in as the list loads.

**Check** On a saved match, wait for the likes to sync. Check for Add to playlist… in the track menu. Shift+Enter plays the selection. Esc clears the filter. Tab sends its text to catalog search.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/browsing.md#the-live-filter) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/main_window/source/filter.rs#L260) · [filter](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#filter) · [play-selection](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#play-selection) · [add-to-playlist](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#add-to-playlist)

- Demo · [Matches fade in as the list loads. Down selects a track and Esc clears the filter.](https://raw.githubusercontent.com/archhaze24/honeyamp-media/830f3640c50bc27f74a40e4fe25ea1903d3ffde1/clips/svc-filter.gif)

### Y23

**Browse personal playlists**

`gs · F5`

**Start** Signed in to Yandex Music.

**Event** Press g then s to open My playlists.

**Response** Your playlists appear first. Liked playlists fade in below. With no playlists of your own, the player waits for the second group. Two empty groups show No results.

**Check** On error, press F5 while the notification is visible. If you miss it, switch tabs and come back. Enter retries only on an empty page.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/keyboard.md#going-places-g) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/main_window/source/native.rs#L273) · [view](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#view)

- Demo · [Liked playlists appear below your own without moving the selected cover](https://raw.githubusercontent.com/archhaze24/honeyamp-media/a4f72f015e64d7cc8f8e0a8e65b0d39dca5dbaee/clips/svc-playlist-groups.gif)
- Demo · [My playlists waits for liked playlists when you have none of your own](https://raw.githubusercontent.com/archhaze24/honeyamp-media/a4f72f015e64d7cc8f8e0a8e65b0d39dca5dbaee/clips/svc-liked-playlists.gif)

### Y24

**View listening history**

`gh · gb`

**Start** Service page.

**Event** Press gh after streaming a track.

**Response** The player opens recent listening history for the current service.

**Check** A rejected play request adds no track. Press gb to return to the previous page.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/keyboard.md#going-places-g) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/main_window/source.rs#L1801) · [view](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#view) · [back](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#back)

### Y25

**Browse public playlists**

`gu`

**Start** Yandex Music Home. Guests can browse too.

**Event** Press `g` then `u`.

**Response** Scroll down for more playlists. Check for duplicate cards.

**Check** Sign in. Open a playlist with over 24 tracks. Press Enter on the song before Unavailable. Press `g` then `q` to open the queue. The next entry should be the next available song.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/keyboard.md#going-places-g) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/playlists.rs#L32) · [view](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#view)

### Y26

**View a saved copy**

**Start** Public playlists.

**Event** The user returns offline or the server responds with 5xx.

**Response** If a copy exists, Saved copy appears with titles and no covers. Playback is unavailable.

**Check** Saved items cannot open or play. Without a copy, an error appears. The user refreshes the tab after reconnecting.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/search.md#the-popup) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/cache.rs#L35) · [view](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#view)

### Y27

**Search from the desktop**

`⌥+Space / Ctrl+Alt+Space`

**Start** Service page.

**Event** The user opens desktop search and types a query.

**Response** Saved names match without accents and in either Russian or US keyboard layout. Catalog results arrive in batches.

**Check** Reopen search after indexing likes. Check a track near the end. Data saver prioritizes only the first collection page.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/search.md#the-popup) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/library.rs#L42) · [search-popup](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#search-popup)

- Demo · [Search a sample service for Three and press Esc to return to the previous app](https://raw.githubusercontent.com/archhaze24/honeyamp-media/065d9866f9abacb6db0f82708c966b6c4f796f8d/clips/svc-external-popup.gif)

### Y28

**Search the catalog**

`⌘/Alt+Shift+F → Enter`

**Start** Service page.

**Event** The user clicks the magnifying glass and submits a query.

**Response** Results appear in groups for tracks, albums, artists and playlists.

**Check** Empty groups stay hidden. Select an artist in the results and press Shift+Enter to play popular tracks. Esc returns to the previous page.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/search.md#the-popup) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/discovery.rs#L27) · [search](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#search)

- Demo · [The search icon opens catalog results grouped by section](https://raw.githubusercontent.com/archhaze24/honeyamp-media/91702b87290771b69f5635782acc3ed31aa6a347/clips/svc-catalog.gif)

### Y29

**Expand a category**

`A`

**Start** Catalog results.

**Event** The user chooses Show All for a result group.

**Response** The player shows one result type and retains the original query.

**Check** Esc restores mixed results.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/search.md#the-popup) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/main.rs#L235)

- Demo · [The same query switches between track and album results](https://raw.githubusercontent.com/archhaze24/honeyamp-media/91702b87290771b69f5635782acc3ed31aa6a347/clips/svc-categories.gif)

### Y30

**Limit the result type**

`track: · artist: · album: · playlist:`

**Start** Catalog search.

**Event** The user enters a prefix such as `track:piano`.

**Response** The service searches only the requested item type.

**Check** The service rejects empty queries and queries longer than 512 characters.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/search.md#search) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/main.rs#L385) · [search](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#search)

### Y31

**Open a direct link**

`track:ID`

**Start** Catalog search.

**Event** The user pastes a Yandex link or types `track:` followed by a number.

**Response** The player opens the item. An album ID selects a specific release.

**Check** Short links are unsupported. Playlists require numeric owner and playlist IDs.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/search.md#search) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/main.rs#L331) · [search](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#search)

### Y32

**Find a user's playlists**

`playlists:ID → Enter`

**Start** Catalog search.

**Event** The user types `playlists:` followed by a numeric profile ID.

**Response** The grid lists public playlists. Scroll down for more. A playlist on both pages appears once. Different playlists can share a name.

**Check** Open a playlist. With Data Saver off, all tracks load automatically. Press End to reach the last one. With Data Saver on, scroll to load more. Use `gs` for private playlists.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/search.md#search) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/playlists.rs#L9) · [search](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#search)

### Y33

**Open an artist profile**

`Enter`

**Start** Liked artists.

**Event** The user opens an artist tile.

**Response** Popular songs, albums, guest appearances and similar artists fade in.

**Check** Check the large picture after loading a thumbnail. An unavailable release leaves the profile open. Esc returns to the grid.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/search.md#the-popup) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/discovery.rs#L57) · [activate](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#activate) · [open](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#open)

- Demo · [The artist link opens the artist page and Back restores the track](https://raw.githubusercontent.com/archhaze24/honeyamp-media/91702b87290771b69f5635782acc3ed31aa6a347/clips/svc-artist.gif)

### Y34

**View popular tracks**

**Start** Artist profile.

**Event** The user chooses Show All in the profile.

**Response** The artist's song list replaces the short section.

**Check** Esc returns to the profile.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/search.md#the-popup) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/discovery.rs#L98)

### Y35

**View a track**

`o`

**Start** Full list.

**Event** Press o on a track. The l key moves right when another column is available.

**Response** The track page shows up to 75 tracks from the same album and up to 10 similar tracks.

**Check** If the like check fails, the heart at the top and the heart beside the same track keep the last known state.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/keyboard.md#going-places-g) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/discovery.rs#L154) · [open-folder](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#open-folder) · [move](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#move) · [open](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#open) · [Music services](https://github.com/archhaze24/honeyamp/blob/main/journeys/service.md)

- Demo · [The list returns and the third track reopens](https://raw.githubusercontent.com/archhaze24/honeyamp-media/91702b87290771b69f5635782acc3ed31aa6a347/clips/svc-track.gif)

### Y36

**Like a result**

`Right click → Like`

**Start** Catalog results.

**Event** The user chooses Like in an item's menu.

**Response** After confirmation, the heart fills and the menu item changes. Guests see a sign-in prompt.

**Check** Failed confirmation must leave the like unchanged.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/keyboard.md#moving) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/library.rs#L122) · [like](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#like)

- Demo · [A click removes a like and L restores it](https://raw.githubusercontent.com/archhaze24/honeyamp-media/91702b87290771b69f5635782acc3ed31aa6a347/clips/svc-like.gif)

### Y37

**Remove a like**

`L`

**Start** Liked item.

**Event** Press L on a liked item.

**Response** The heart's fill fades after the service confirms the change.

**Check** If search only offers Like, open the saved item with gf for tracks, ga for albums or gs for playlists.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/keyboard.md#moving) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/library.rs#L110) · [like](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#like)

- Demo · [A click removes a like and L restores it](https://raw.githubusercontent.com/archhaze24/honeyamp-media/91702b87290771b69f5635782acc3ed31aa6a347/clips/svc-like.gif)

### Y38

**Unlike a playlist**

`Right click`

**Start** My playlists.

**Event** The user removes a like through another user's playlist menu.

**Response** The selected playlist's status changes after the service responds.

**Check** An owned playlist without like information has no such action.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/keyboard.md#moving) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/library.rs#L96) · [like](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#like)

### Y39

**Like a history item**

`L`

**Start** Service history.

**Event** The user presses L and switches tabs.

**Response** The player updates matching items in other sections.

**Check** Pressing L again removes the like if the service supports that action.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/keyboard.md#moving) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/main_window/source/likes.rs#L49) · [like](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#like)

- Demo · [A click removes a like and L restores it](https://raw.githubusercontent.com/archhaze24/honeyamp-media/91702b87290771b69f5635782acc3ed31aa6a347/clips/svc-like.gif)

### Y40

**Play an album track**

`Enter`

**Start** Liked albums.

**Event** Open an album, select a track and press Enter.

**Response** The player fetches the specific release and starts playback.

**Check** Full playback depends on the account and track. The plugin skips previews and encrypted streams. If several editions exist, check the album title.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/keyboard.md#moving) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/playback.rs#L207) · [activate](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#activate) · [open](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#open) · [Playback and audio](https://github.com/archhaze24/honeyamp/blob/main/journeys/playback.md) · [Route 14](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md#route-14)

- Demo · [Enter starts Dawn Flight, the third track in the open album](https://raw.githubusercontent.com/archhaze24/honeyamp-media/50bae57438ef8a8e91d84d75b36873b148bb9226/clips/svc-album-play.gif)

### Y41

**Like the playing track**

`⌘/Alt+Shift+L`

**Start** Track playback.

**Event** The user likes the current song in the bottom bar.

**Response** The playing track's heart changes color and fill.

**Check** The service must provide the command.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/keyboard.md#moving) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp-core/src/keymap.rs#L116) · [like-playing](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#like-playing)

Motion without a recording · Heart fills

### Y42

**Load a long playlist**

**Start** Local playlist with service tracks.

**Event** The user opens a local playlist containing Yandex tracks.

**Response** The player requests up to 24 unique IDs at a time. After a partial failure, reopening requests only missing IDs.

**Check** With 50 entries and 49 IDs, the expected batches are 24, 24 and 1. If the second batch fails, reopening retries only its 24 IDs. Opening the playlist again should send no requests.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/keyboard.md#moving) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/api/plugins/playlist.rs#L63) · [open](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#open) · [Selections and playlists](https://github.com/archhaze24/honeyamp/blob/main/journeys/playlists.md)

- Demo · [End loads the next page at the bottom of the list](https://raw.githubusercontent.com/archhaze24/honeyamp-media/91702b87290771b69f5635782acc3ed31aa6a347/clips/svc-pagination.gif)

### Y43

**Start My Wave**

`Enter · Play`

**Start** Service home.

**Event** The user presses Enter on the station.

**Response** The player requests the first track. The background moves and Play changes to Pause.

**Check** The user restarts the station after the session expires. The station itself cannot enter the queue.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#radio-queues) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/wave.rs#L67) · [activate](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#activate) · [Playback and audio](https://github.com/archhaze24/honeyamp/blob/main/journeys/playback.md) · [Route 13](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md#route-13)

- Demo · [A local track drives the station background and icon in a test build](https://raw.githubusercontent.com/archhaze24/honeyamp-media/91702b87290771b69f5635782acc3ed31aa6a347/clips/svc-station-light.gif)

### Y44

**Pause My Wave**

`Space`

**Start** My Wave.

**Event** The user presses Space during playback.

**Response** The icon changes smoothly. The background freezes on the current frame and resumes moving on playback.

**Check** Pressing Space again resumes playback.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#radio-queues) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/main_window/source/station.rs#L169) · [play-pause](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#play-pause) · [Route 13](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md#route-13)

- Demo · [A local track drives the station background and icon in a test build](https://raw.githubusercontent.com/archhaze24/honeyamp-media/91702b87290771b69f5635782acc3ed31aa6a347/clips/svc-station-light.gif)

### Y45

**Advance to another track**

`]`

**Start** My Wave.

**Event** A song ends or the user skips it.

**Response** The player changes tracks. The service receives listening, skip and completion events.

**Check** Does the service receive only one final event per item?

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#radio-queues) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/wave.rs#L264) · [next](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#next) · [Route 13](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md#route-13)

- Demo · [Playback advances to the next track and then another album](https://raw.githubusercontent.com/archhaze24/honeyamp-media/91702b87290771b69f5635782acc3ed31aa6a347/clips/bar-change.gif)

### Y46

**Extend the queue**

**Start** My Wave is playing.

**Event** Play either of the last two tracks.

**Response** The player queues more tracks. It discards replies received during a pause and requests the same batch on resume.

**Check** Hold the next reply. Pause, release the reply and resume. Expect one batch. Signing out or replacing the last track cancels the request.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#radio-queues) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/api/plugins/radio.rs#L205) · [Queue](https://github.com/archhaze24/honeyamp/blob/main/journeys/queue.md) · [Route 13](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md#route-13)

### Y47

**Retry recommendations**

**Start** My Wave queue extension.

**Event** A recommendation request fails temporarily.

**Response** The player retries up to three times after 2, 5 and 15 seconds, honoring longer server delays.

**Check** Automatic retries stop if the delay exceeds 300 seconds or authorization fails.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#radio-queues) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/api/plugins/radio.rs#L295) · [Route 13](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md#route-13)

### Y48

**Refresh an expired link**

`Enter`

**Start** Track playback.

**Event** The service returns 401, 403, 404 or 410 during stream URL lookup.

**Response** The plugin requests available stream options one more time.

**Check** A 429 at startup schedules one retry after the wait. Skipping cancels it. A second 429 pauses playback on that track.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#music-sources) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/playback.rs#L267) · [activate](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#activate)

### Y49

**Handle an expired session**

`Enter`

**Start** Service page.

**Event** The service requires a new sign-in on a personal page.

**Response** Sign in appears and public search still works. Enter may leave the personal list unchanged.

**Check** What does the personal page show after access returns and the user sends a fresh request?

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#music-sources) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/tests.rs#L1009) · [plugin](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#plugin)

- Demo · [Replay asks the listener to sign in while the local track keeps playing](https://raw.githubusercontent.com/archhaze24/honeyamp-media/50bae57438ef8a8e91d84d75b36873b148bb9226/clips/relay-signin.gif)

### Y50

**Handle an unavailable stream**

**Start** Full list.

**Event** The user starts a track and the stream URL request returns 403.

**Response** If the service still refuses the link, the player reports the failed step and HTTP status when available. Enter retries the request.

**Check** Switching to Local leaves playback stopped. With three saved tracks, `:resume-library` restores all three and the saved position.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#music-sources) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/playback.rs#L5) · [activate](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#activate)

- Demo · [Playback stops when Replay refuses the stream](https://raw.githubusercontent.com/archhaze24/honeyamp-media/50bae57438ef8a8e91d84d75b36873b148bb9226/clips/relay-denied.gif)

### Y51

**Handle an oversized response**

**Start** Liked tracks.

**Event** The collection response exceeds 512 KiB.

**Response** The request may fail. Catalog search remains available separately.

**Check** Retrying leaves the response size unchanged. The user looks up individual tracks in the catalog.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#music-sources) · [view](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#view) · [Search and commands](https://github.com/archhaze24/honeyamp/blob/main/journeys/search.md)

### Y52

**Handle rate limits**

**Start** Service page.

**Event** The service returns HTTP 429.

**Response** Search shows the wait time. The collection asks the user to retry later. Search never retries automatically. Try again refreshes the list.

**Check** After the wait, press Enter in the catalog search field to try again. When starting a track, the player retries once after the delay and keeps the queue.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#music-sources) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/lib.rs#L20)

- Demo · [A manual retry follows a simulated rate limit in Replay](https://raw.githubusercontent.com/archhaze24/honeyamp-media/91702b87290771b69f5635782acc3ed31aa6a347/clips/relay-limit.gif)

### Y53

**Restore Home**

`⌘/Ctrl+W · Show window`

**Start** Yandex Music home.

**Event** The user closes the window on Home and reopens it from the Dock.

**Response** The player restores Home. The local Albums tab leaves the service selection intact.

**Check** Restoration depends on the previous session, source version and start tab. An explicit navigation command takes priority.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/keyboard.md#the-window) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/main_window/mod.rs#L3119) · [close-window](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#close-window) · [show-window](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#show-window) · [Window and focus](https://github.com/archhaze24/honeyamp/blob/main/journeys/window.md) · [Route 14](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md#route-14)

- Demo · [The window closes and reopens on Orbit. The local track keeps playing.](https://raw.githubusercontent.com/archhaze24/honeyamp-media/50bae57438ef8a8e91d84d75b36873b148bb9226/clips/svc-reopen.gif)

### Y54

**Copy a track**

**Start** Online with access to the full track.

**Event** Press ⌘/Ctrl+Shift+C on a track in the catalog, search, queue or a local playlist.

**Response** If Copy file appears, click it or repeat the shortcut on the same track. The prepared MP3 goes to the clipboard.

**Check** Paste into a folder. A second press during preparation keeps one request in progress. Esc cancels without interrupting playback.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/library.md#yandex-music) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/file_share/remote.rs#L70)

- Demo · [Once Copy file appears, repeating the shortcut copies the prepared MP3.](https://raw.githubusercontent.com/archhaze24/honeyamp-media/0fe20bfffe33efbb8858078744f95becf6f8495d/clips/svc-copy-track.gif)

### Y55

**Save to local library**

**Start** Online with a music folder and access to a complete track in MP3 format.

**Event** Press ⌘/Ctrl+Shift+D or choose Save to local library on a track, including in a local playlist.

**Response** With several folders, use ↑ or ↓ and Enter or click one. The player groups MP3s under Yandex Music by album artist and release.

**Check** Esc cancels the choice. Check genre, disc and track tags. A repeat keeps the original file. A failed transfer leaves no partial file. Reconnect a missing drive and retry.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/library.md#yandex-music) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/file_share/remote.rs#L219)

### Y56

**Copy an album or playlist**

**Start** Online with playable tracks.

**Event** Press ⌘/Ctrl+Shift+C on an album or playlist cover.

**Response** When Copy ZIP appears, click it or repeat the shortcut. Paste into a folder. Skipped counts unavailable tracks, even after copying.

**Check** Playlist ZIPs include Playlist.m3u8. Pressing Esc or signing out during preparation cancels the copy. Signing back in won't resume it.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/library.md#yandex-music) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/file_share/collection.rs#L403)

- Demo · [The playlist ZIP is ready. The confirmation still counts one skipped track.](https://raw.githubusercontent.com/archhaze24/honeyamp-media/0fe20bfffe33efbb8858078744f95becf6f8495d/clips/svc-copy-playlist.gif)

### Y57

**Save an album or playlist**

**Start** Online with a local music folder.

**Event** Press ⌘/Ctrl+Shift+D on an album or playlist. If a folder list opens, Enter saves to the selected folder and Esc cancels.

**Response** The player saves MP3s and rescans. With playlists enabled, Local library → Playlists shows the list in order, including repeats.

**Check** Save twice. Identical files and lists are reused. Different files under the same name stay intact. A conflicting copy in another folder blocks the playlist. If the drive disconnects, saving stops.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/library.md#yandex-music) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/file_share/collection.rs#L609)

### Y58

**Add to a Yandex Music playlist**

`P · M · Enter · Esc`

**Start** Signed in with a playlist you created.

**Event** On a track press P, or press M and choose Add to playlist…. Select a playlist and press Enter.

**Response** Yandex Music appends one copy. The picker omits local, liked and generated playlists.

**Check** Esc cancels. Add from Liked tracks to a list with 30 tracks. Press gs, open the list and check track 31. Recently played keeps the action on Home and in the full list after a restart.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/browsing.md#edit-a-playlist-in-a-music-service) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/playlist_edit.rs#L152) · [add-to-playlist](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#add-to-playlist) · [context-menu](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#context-menu)

- Demo · [Choose a service playlist on the next page](https://raw.githubusercontent.com/archhaze24/honeyamp-media/06b42074d18a7f76357eb1886c0ead96e806be87/clips/svc-playlist-add.gif)

### Y59

**Remove a specific copy**

`M · Esc · → · Enter`

**Start** Two copies on different pages.

**Event** Open one of your playlists. On the second copy of a track, press M and choose Remove from this playlist….

**Response** After confirmation, only the selected entry disappears. If the account or playlist changed, the plugin refuses the edit.

**Check** Check the first copy. Also remove a single track and an unavailable entry. If the reply was lost, run `:sync` and reopen before retrying. The plugin never repeats the write.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/browsing.md#edit-a-playlist-in-a-music-service) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/playlist_edit.rs#L229) · [context-menu](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#context-menu)

- Demo · [Remove the second copy of a track from a service playlist](https://raw.githubusercontent.com/archhaze24/honeyamp-media/06b42074d18a7f76357eb1886c0ead96e806be87/clips/svc-playlist-remove.gif)

### Y60

**Start My Wave from a track**

`W · Ctrl+Shift+Enter`

**Start** Yandex Music is online.

**Event** Press W on a track. In the queue, clear marks with Esc first. In the search popup, press Ctrl+Shift+Enter.

**Response** Yandex Music chooses the first song. If you picked the current track, recommendations follow it.

**Check** Pause and start the station. Look for a new track after the paused one. Resume without a restart. My Wave on Home still starts the personal station.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/browsing.md#track-radio) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/wave.rs#L60) · [track-wave](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#track-wave) · [Music services](https://github.com/archhaze24/honeyamp/blob/main/journeys/service.md) · [Queue](https://github.com/archhaze24/honeyamp/blob/main/journeys/queue.md) · [Route 13](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md#route-13)

Motion without a recording · Start from the playing title and watch the queue refill.

### Y61

**Keep offline**

`Shift+F10 · Enter`

**Start** You are signed in with offline access.

**Event** On a track, album or playlist, press Shift+F10 and choose Keep offline.

**Response** Offline shows how many tracks are ready. The copies belong to this account.

**Check** Open Offline without a connection. Check that the list keeps its order.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/browsing.md#listen-offline) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/main_window/source/offline.rs#L342) · [context-menu](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#context-menu) · [Music services](https://github.com/archhaze24/honeyamp/blob/main/journeys/service.md)

Motion without a recording · Keep a playlist and open Offline.

### Y62

**Play part of a playlist**

`Enter · Esc`

**Start** Some saved songs are unavailable.

**Event** Open the playlist in Offline. Press Enter to play.

**Response** The player offers the available count. Esc keeps your queue. Enter plays the available songs in order.

**Check** Missing tracks stay dimmed. A repeated song plays at both positions.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/browsing.md#listen-offline) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/main_window/source/offline.rs#L572) · [Music services](https://github.com/archhaze24/honeyamp/blob/main/journeys/service.md)

Motion without a recording · Cancel once, then play the available songs.

### Y63

**Refresh the list**

`:network on`

**Start** A track was added on another device.

**Event** Reconnect. With Data Saver on, choose Update offline music in Offline.

**Response** Without Data Saver the player checks for changes automatically. The playing queue stays intact.

**Check** Interrupt the update. The previous list stays available. Retry and reopen it.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/browsing.md#listen-offline) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/main_window/source/offline.rs#L303) · [network](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#network) · [data-saver](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#data-saver) · [Music services](https://github.com/archhaze24/honeyamp/blob/main/journeys/service.md)

Motion without a recording · Retry after an interrupted update.

### Y64

**Check offline access again**

`F5 · Enter`

**Start** The account's permission expired.

**Event** Reconnect and press F5 on Unavailable offline.

**Response** The plugin asks Yandex Music whether the same account can play and save tracks.

**Check** If access returns, resume the paused song. Otherwise check the account and its permissions.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/browsing.md#listen-offline) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/yandex-music/src/offline.rs#L15) · [network](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md#network) · [Music services](https://github.com/archhaze24/honeyamp/blob/main/journeys/service.md)

Motion without a recording · Reconnect after offline access expires.

### Y65

**Search saved music**

`, f · Tab · Enter`

**Start** Offline contains several playlists.

**Event** Press comma, then f. Turn on Available offline and enter a song title.

**Response** Search shows only playable copies saved for this account.

**Check** Disconnect and play a result. Check that unavailable tracks stay out of the results.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/browsing.md#listen-offline) · [Source](https://github.com/archhaze24/honeyamp/blob/main/crates/honeyamp/src/popup/service/offline.rs#L26) · [Music services](https://github.com/archhaze24/honeyamp/blob/main/journeys/service.md)

Motion without a recording · Search for a saved track while disconnected.
