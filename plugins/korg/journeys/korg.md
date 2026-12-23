# Korg

[Journeys](https://github.com/archhaze24/honeyamp/blob/main/journeys/README.md) · [Routes](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md) · [Keys](https://github.com/archhaze24/honeyamp/blob/main/journeys/keys.md) · [Commands](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md) · [Motion](https://github.com/archhaze24/honeyamp/blob/main/journeys/motion.md) · [Guide](https://github.com/archhaze24/honeyamp/blob/main/journeys/guide.md)

Preview and resume imports, recover after a restart and fetch synced lyrics for local files.

[Open the map](korg.canvas)

### K01

**Install Korg**

**Start** You have a trusted Korg executable and package.

**Event** Choose Install from file in Settings → Plugins → Installed. Open `korg.hamp`.

**Response** The player lists the requested permissions.

**Check** Review native access before installing and enabling Korg.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#package-format-and-approval) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/korg.json) · [Plugins](https://github.com/archhaze24/honeyamp/blob/main/journeys/plugins.md)

### K02

**Choose paths**

**Start** Open Settings → Korg.

**Event** Press p or click the folder icon to select the executable, Source and Destination.

**Response** The player saves each path. Enter lets you type it.

**Check** Cancel keeps the old path. Use separate folders and add Destination to the library.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#plugin-settings) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/korg.json) · [Settings](https://github.com/archhaze24/honeyamp/blob/main/journeys/settings.md)

### K03

**Check tools**

**Start** The executable path is set.

**Event** Run `:plugin korg doctor`.

**Response** Korg checks its tools.

**Check** Install opusenc for encoding. Leave cover and ReplayGain updates off without rsgain.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs)

### K04

**Preview the import**

**Start** Source contains album folders.

**Event** Run `:plugin korg preview`.

**Response** Korg reports the pending work.

**Check** Check the counts and confirm that Destination has no new files.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs) · [Files and history](https://github.com/archhaze24/honeyamp/blob/main/journeys/files.md)

### K05

**Start an import**

**Start** The preview matches your folders.

**Event** Run `:plugin korg run`.

**Response** The player shows progress as Korg imports the albums.

**Check** Update covers and ReplayGain also changes artwork and volume tags in Source.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs)

### K06

**Cancel**

**Start** An import is running.

**Event** Click the progress indicator or repeat `:plugin korg run`.

**Response** Korg requests a stop at the next checkpoint.

**Check** Wait for the current tool to finish. Completed tracks stay on disk.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs)

### K07

**Check after a restart**

**Start** A session ended during import.

**Event** Run `:plugin korg status`.

**Response** Korg reports the active job or the latest known result.

**Check** Use `:plugin korg cancel` if still busy. Check both folders if the result is unknown.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs)

### K08

**Resume and refresh**

**Start** Korg has stopped.

**Event** Run `:plugin korg run` again.

**Response** Korg completes unfinished albums and requests a library scan.

**Check** Check for duplicates. Use `:rescan-library` if the previous session missed completion.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs) · [Library](https://github.com/archhaze24/honeyamp/blob/main/journeys/library.md)

### K09

**Allow lyrics requests**

**Start** You want synced lyrics from LRCLIB.

**Event** Enable network access and Allow Korg lyrics requests.

**Response** Lyrics actions can send tags and duration.

**Check** Turning off network access requests cancellation. Imports work offline.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs) · [Settings](https://github.com/archhaze24/honeyamp/blob/main/journeys/settings.md)

### K10

**Fetch for a selection**

**Start** Local playback can be stopped.

**Event** Right-click a local track or album and choose Fetch synced lyrics with Korg.

**Response** Korg checks the selected paths and saves matching lyrics beside the files.

**Check** A track with identical tags elsewhere stays untouched.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs) · [Lyrics and Now Playing](https://github.com/archhaze24/honeyamp/blob/main/journeys/lyrics.md)

### K11

**Fetch during playback**

**Start** A local track is playing.

**Event** Run `:plugin korg track` or `:plugin korg album`.

**Response** Korg matches the track in the Lyrics folder or Destination. Album includes matching tracks in the same folder.

**Check** For ambiguous matches, select the file directly.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs) · [Playback and audio](https://github.com/archhaze24/honeyamp/blob/main/journeys/playback.md)

### K12

**Repeat the lookup**

**Start** An earlier lookup finished or stopped.

**Event** Run the lyrics action again.

**Response** Korg keeps existing `.lrc` files and reports missing matches.

**Check** Check the lyrics after a save. Retry unavailable tracks later.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs) · [Lyrics and Now Playing](https://github.com/archhaze24/honeyamp/blob/main/journeys/lyrics.md)
