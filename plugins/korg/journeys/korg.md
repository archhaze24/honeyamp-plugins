# korg

[Journeys](https://github.com/archhaze24/honeyamp/blob/main/journeys/README.md) · [Routes](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md) · [Keys](https://github.com/archhaze24/honeyamp/blob/main/journeys/keys.md) · [Commands](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md) · [Motion](https://github.com/archhaze24/honeyamp/blob/main/journeys/motion.md) · [Guide](https://github.com/archhaze24/honeyamp/blob/main/journeys/guide.md)

[Setup guide](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/README.md) · Preview and resume imports, recover after a restart and fetch synced lyrics for local files.

[Open the map](korg.canvas)

### K01

**Install korg (experimental)**

**Start** The official catalog is connected. You have a trusted korg executable.

**Event** Select korg (experimental) in Settings → Plugins → Find plugins. Choose Download and review. Check the red External warning. Leave Allow and enable checked and choose Install after ten seconds.

**Response** The korg page opens with the settings for the executable and folders.

**Check** If the page says Disabled, choose Enable, review the permissions and choose Allow and enable.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#check-a-plugin-before-installing) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/korg.json) · [Plugins](https://github.com/archhaze24/honeyamp/blob/main/journeys/plugins.md)

### K02

**Choose paths**

`p · Enter · Esc`

**Start** korg is installed.

**Event** Open Settings → Plugins → Installed → korg (experimental). Press p or click the folder icon for korg executable, Source folder and Destination folder.

**Response** The player saves each selected path. Enter lets you type it. On Windows the default path points to korg.exe.

**Check** Cancel keeps the old path. Use separate folders and add Destination to the library.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#open-a-plugin) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/korg.json) · [Settings](https://github.com/archhaze24/honeyamp/blob/main/journeys/settings.md)

### K03

**Check tools**

**Start** The executable path is set.

**Event** Run `:plugin honeyamp.korg doctor`.

**Response** korg reports any missing tools or presets.

**Check** Install opusenc for encoding. Check FFmpeg separately before overwriting source FLACs. Leave cover and ReplayGain updates off without rsgain.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs)

### K04

**Preview the import**

**Start** Source contains album folders. For conversion, back up Source and enable Overwrite source FLACs at 16-bit/44.1 kHz before preview.

**Event** Run `:plugin honeyamp.korg preview`.

**Response** korg counts pending imports. With source FLAC conversion enabled, it also counts files to overwrite, even in albums already imported.

**Check** Preview leaves both folders intact. A later import can replace covers, lyrics and booklets in Destination even with no pending albums.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs) · [Files and history](https://github.com/archhaze24/honeyamp/blob/main/journeys/files.md)

### K05

**Start an import**

**Start** The preview matches your folders and settings. Preview again after any change.

**Event** Run `:plugin honeyamp.korg run`.

**Response** The player shows progress. With FLAC conversion on, the result also counts replaced originals.

**Check** Optional FLAC conversion permanently replaces eligible originals and keeps existing Opus files. Update covers and ReplayGain also changes artwork and volume tags in Source.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs)

### K06

**Cancel**

**Start** An import is running.

**Event** Click the progress indicator or repeat `:plugin honeyamp.korg run`.

**Response** The player confirms the stop request. korg stops at the next checkpoint.

**Check** Wait for the current tool to finish. Completed tracks stay on disk. Cancellation cannot restore overwritten FLACs.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs)

### K07

**Check after a restart**

**Start** A session ended during import.

**Event** Run `:plugin honeyamp.korg status`.

**Response** korg shows the active job or last result. Check the source FLAC count even if no albums were pending.

**Check** If busy, wait or run `:plugin honeyamp.korg cancel`. If the result is missing, compare Source with your backup.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs)

### K08

**Resume and refresh**

**Start** korg has stopped.

**Event** Run `:plugin honeyamp.korg run` again.

**Response** korg completes unfinished albums and requests a library scan.

**Check** Check for duplicates. Use `:rescan-library` if the previous session missed completion.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs) · [Library](https://github.com/archhaze24/honeyamp/blob/main/journeys/library.md)

### K09

**Allow lyrics requests**

**Start** You want synced lyrics from LRCLIB.

**Event** Enable network access and Allow korg lyrics requests.

**Response** Lyrics actions can send tags and duration.

**Check** Turning off network access requests cancellation. Imports work offline.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs) · [Settings](https://github.com/archhaze24/honeyamp/blob/main/journeys/settings.md)

### K10

**Fetch for a selection**

**Start** Local playback can be stopped.

**Event** Right-click a local track or album and choose Fetch synced lyrics with korg.

**Response** korg checks the selected paths and saves matching lyrics beside the files.

**Check** A track with identical tags elsewhere stays untouched.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs) · [Lyrics and Now Playing](https://github.com/archhaze24/honeyamp/blob/main/journeys/lyrics.md)

### K11

**Fetch during playback**

**Start** A local track is playing.

**Event** Run `:plugin honeyamp.korg track` or `:plugin honeyamp.korg album`.

**Response** korg matches the track in the Lyrics folder or Destination. Album includes matching tracks in the same folder.

**Check** For ambiguous matches, select the file directly.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs) · [Playback and audio](https://github.com/archhaze24/honeyamp/blob/main/journeys/playback.md)

### K12

**Repeat the lookup**

**Start** An earlier lookup finished or stopped.

**Event** Run the lyrics action again.

**Response** korg keeps existing `.lrc` files and reports missing matches.

**Check** Check the lyrics after a save. Retry unavailable tracks later.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/korg/src/job.rs) · [Lyrics and Now Playing](https://github.com/archhaze24/honeyamp/blob/main/journeys/lyrics.md)
