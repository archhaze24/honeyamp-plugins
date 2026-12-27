# Last.fm

[Journeys](https://github.com/archhaze24/honeyamp/blob/main/journeys/README.md) · [Routes](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md) · [Keys](https://github.com/archhaze24/honeyamp/blob/main/journeys/keys.md) · [Commands](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md) · [Motion](https://github.com/archhaze24/honeyamp/blob/main/journeys/motion.md) · [Guide](https://github.com/archhaze24/honeyamp/blob/main/journeys/guide.md)

[Setup guide](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/lastfm/README.md) · Test play counting offline, sign in and share your listening history.

[Open the map](lastfm.canvas)

### Z01

**Install Last.fm**

**Start** The official catalog is connected.

**Event** Select Last.fm (experimental) in Settings → Plugins → Find plugins. Choose Download and review. Check the red External warning. Leave Allow and enable checked and choose Install after ten seconds.

**Response** The Last.fm page opens. Sharing is off by default.

**Check** Cancel leaves the plugin list unchanged. If installed without approval, choose Enable on the page, then Allow and enable.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#check-a-plugin-before-installing) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/lastfm/plugin.json) · [Plugins](https://github.com/archhaze24/honeyamp/blob/main/journeys/plugins.md)

### Z02

**Count without sharing**

`:plugin honeyamp.lastfm preview`

**Start** The plugin is enabled.

**Event** Start the offline test and play a track longer than 30 seconds.

**Response** The player bar counts eligible plays. Nothing is saved or sent.

**Check** Pause and seek. Only time heard counts. Run the command again to stop.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/lastfm/src/listen.rs) · [Playback and audio](https://github.com/archhaze24/honeyamp/blob/main/journeys/playback.md)

### Z03

**Sign in**

**Start** You have a Last.fm API account and Pro subscription.

**Event** Stop the test. Run the [login utility](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/lastfm/README.md#connect-your-account), approve access in the browser and press Enter in the terminal.

**Response** The plugin stores the session in the system credential store.

**Check** If you cancel, run login again. Never paste credentials into the player.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/lastfm/src/account.rs) · [Plugins](https://github.com/archhaze24/honeyamp/blob/main/journeys/plugins.md)

### Z04

**Start sharing**

`:plugin honeyamp.lastfm share`

**Start** You signed in and allowed network access.

**Event** Run the sharing command or turn on Share automatically in Settings → Plugins → Installed → Last.fm (experimental).

**Response** Sharing starts immediately. With automatic sharing on, it also starts when you enable the plugin or open honeyamp.

**Check** Last.fm receives the current song. For tracks longer than 30 seconds, it counts a play after half the track or four minutes, whichever comes first. Repeat the command to stop until the next automatic start.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/lastfm/src/service.rs) · [Playback and audio](https://github.com/archhaze24/honeyamp/blob/main/journeys/playback.md)

### Z05

**Switch players**

**Start** A local song is playing.

**Event** Start an external player, then return to the local song.

**Response** The plugin skips playback on other devices.

**Check** Resuming the local song keeps a single queue entry. Starting it again creates a new play.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/lastfm/src/listen.rs) · [Music services](https://github.com/archhaze24/honeyamp/blob/main/journeys/service.md)

### Z06

**Recover offline plays**

`:plugin honeyamp.lastfm status`

**Start** Sharing is active.

**Event** Run `:network off` and play a song past the threshold. Stop and restart sharing during that song.

**Response** The same play stays in the queue once, even after seeking back. Run `:network on` to send pending plays in order.

**Check** The queue belongs to the account that created it. A lost reply can cause a duplicate.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/lastfm/src/queue.rs) · [Plugins](https://github.com/archhaze24/honeyamp/blob/main/journeys/plugins.md)

### Z07

**Stop and update**

`:plugin honeyamp.lastfm share`

**Start** Check the version in Settings → Plugins → Installed.

**Event** For versions older than 0.1.3, follow the [migration steps](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/lastfm/README.md#switch-from-an-older-plugin). Otherwise turn off Share automatically and stop any manual sharing. Use Catalogs → Check for updates, then Find plugins → Last.fm (experimental).

**Response** Choose Update. If the page says Disabled, choose Enable, then Allow and enable.

**Check** Before uninstalling, run the login utility with logout to clear pending plays and saved credentials.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#open-a-plugin) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/lastfm/src/main.rs) · [Plugins](https://github.com/archhaze24/honeyamp/blob/main/journeys/plugins.md)
