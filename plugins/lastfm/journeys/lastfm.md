# Last.fm

[Journeys](https://github.com/archhaze24/honeyamp/blob/main/journeys/README.md) · [Routes](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md) · [Keys](https://github.com/archhaze24/honeyamp/blob/main/journeys/keys.md) · [Commands](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md) · [Motion](https://github.com/archhaze24/honeyamp/blob/main/journeys/motion.md) · [Guide](https://github.com/archhaze24/honeyamp/blob/main/journeys/guide.md)

[Setup guide](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/lastfm/README.md) · Test play counting offline, sign in and share your listening history.

[Open the map](lastfm.canvas)

### Z01

**Install Last.fm**

**Start** The official catalog is connected.

**Event** Select Last.fm (experimental) in Settings → Plugins → Catalog and review its permissions.

**Response** Select Allow and enable, then Install.

**Check** Cancel leaves the plugin list unchanged.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#package-format-and-approval) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/lastfm/plugin.json) · [Plugins](https://github.com/archhaze24/honeyamp/blob/main/journeys/plugins.md)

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

**Event** Stop the test. Run the login command from the setup guide. Approve access in the browser.

**Response** The plugin stores the session in the system credential store.

**Check** If you cancel, run login again. Never paste credentials into the player.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/lastfm/src/account.rs) · [Plugins](https://github.com/archhaze24/honeyamp/blob/main/journeys/plugins.md)

### Z04

**Start sharing**

`:plugin honeyamp.lastfm share`

**Start** You signed in and allowed network access.

**Event** Start the sharing service.

**Response** Last.fm receives the current song, then the play after half the duration or four minutes, whichever comes first.

**Check** Only tracks longer than 30 seconds qualify. Repeating the track starts another play.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/lastfm/src/service.rs) · [Playback and audio](https://github.com/archhaze24/honeyamp/blob/main/journeys/playback.md)

### Z05

**Switch players**

**Start** A local song is playing.

**Event** Start an external player, then return to the local song.

**Response** The plugin skips external playback and keeps the local play ID.

**Check** Returning to the same listen cannot send it twice. A new play has a new ID.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/lastfm/src/listen.rs) · [Music services](https://github.com/archhaze24/honeyamp/blob/main/journeys/service.md)

### Z06

**Recover offline plays**

`:plugin honeyamp.lastfm status`

**Start** Sharing is active.

**Event** Run `:network off`, play a song, then restart sharing.

**Response** Eligible plays remain in the queue. Run `:network on` to send them in order.

**Check** The queue belongs to the account that created it. A lost reply can cause a duplicate.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/lastfm/src/queue.rs) · [Plugins](https://github.com/archhaze24/honeyamp/blob/main/journeys/plugins.md)

### Z07

**Stop and update**

`:plugin honeyamp.lastfm share`

**Start** The service is running.

**Event** For versions before 0.1.3, follow the migration steps in the README. Otherwise stop sharing and open the update.

**Response** Choose Update. If the plugin is disabled, open it under Installed and choose Allow and enable.

**Check** Check the startup setting. To remove the account, run logout before uninstalling.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/lastfm/src/main.rs) · [Plugins](https://github.com/archhaze24/honeyamp/blob/main/journeys/plugins.md)
