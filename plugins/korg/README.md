# korg (experimental) for honeyamp

Import new albums and fetch synced lyrics from the player. korg is an **External** plugin. It can change files and use the network with your permissions on this computer. Install only builds and executables you trust.

If you used an older version, open **Settings → Plugins → Installed** and select korg.
Check the ID under **Permissions and details**. For the old ID `korg`, check `:plugin korg status`,
finish the job or run `:plugin korg cancel`, then disable the old plugin.
The player treats `honeyamp.korg` as a separate plugin. Reenter your settings and update your shortcuts.

## Install from the catalog

1. Allow network access in **Settings → Network**. Open **Settings → Plugins → Find plugins**.
   Choose **Connect official catalog** if needed. To refresh it, choose **Catalogs → Check for updates**.
2. Under **Find plugins**, select **korg (experimental)** and choose **Download and review**. Review the permissions.
   Leave **Allow and enable** checked and choose **Install** after ten seconds.
3. The korg page opens. If it says **Disabled**, choose **Enable**, review access and choose **Allow and enable**.
   [Install the korg executable](#requirements), then [choose your folders](#configure-korg).

The package supports Windows and Linux on x64 and macOS on Intel and Apple Silicon.
For later versions, [update from the same source](../../catalog/README.md#update-an-installed-plugin).

## Requirements

Install the korg executable separately, even if you installed the plugin from the catalog. [Install Rust and Cargo](https://rustup.rs/), then run `cargo install --locked --git https://github.com/archhaze24/korg.git --force`. In PowerShell on Windows or Terminal on macOS and Linux, run these checks.

```sh
korg --help
korg fetch --help
```

Look for `--machine-v1` in the first result and `--file` in the second. The plugin needs the first for imports and the second for lyrics on selected tracks. If the shell cannot find korg, reopen it after installing Cargo. On Windows, Cargo installs `korg.exe` under `.cargo\bin` in your user folder by default.

Install [`opusenc` (opus-tools)](https://opus-codec.org/downloads/) for encoding. On a Mac with Homebrew, `brew install rust opus-tools` provides Rust, Cargo and the encoder. For optional cover cleanup and playback volume tags, install rsgain 3.1 or later and its `opus` preset as described in the [korg requirements](https://github.com/archhaze24/korg#requirements). On Windows, choose **Windows** under **opus-tools** on the download page. Extract `opusenc.exe` and any accompanying DLLs beside `korg.exe`. Put optional tools there too. On macOS and Linux, tools must be in a standard Homebrew bin directory, /usr/local/bin, /usr/bin or /bin.

## Build the plugin from source

Already installed the plugin from the catalog? [Configure korg](#configure-korg) next.

Extract the [plugin source](https://github.com/archhaze24/honeyamp-plugins/archive/refs/heads/main.zip) as `honeyamp-plugins` and the [player source](https://github.com/archhaze24/honeyamp/archive/6dd3dc17a78b3624ef8ddb64b17c15e107579f3a.zip) as a folder named `honeyamp` alongside `honeyamp-plugins`. On Windows, append `.exe` to `target/release/honeyamp-korg` in the second command. From the honeyamp-plugins root, run

```sh
cargo build --locked --release -p honeyamp-korg
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/korg/korg.json target/release/honeyamp-korg korg.hamp
```

Choose **Install from file…** at the top of **Settings → Plugins**, select the package and review its permissions.
Leave **Allow and enable** checked and choose **Install** after ten seconds.
If an update leaves korg disabled, choose **Enable** on its page, then **Allow and enable**.

## Configure korg

Open **Settings → Plugins → Installed → korg (experimental)**. Leave **korg executable** at
`~/.cargo/bin/korg` if you installed it with Cargo. On Windows the plugin adds `.exe` to this default path. Otherwise select the executable. Click the folder icon
or press `p` on a path setting to browse. Press Enter to type a path. Use a full path such as `C:\Music\Source`. A leading `~/` starts in your user folder.

Choose separate existing folders for **Source folder** and **Destination folder**.
Use the parent of your FLAC or MP3 album folders as Source. For a first import, put just one album folder under that parent. Include title, artist and album tags for lyrics. Keep your FLAC originals. korg creates smaller, lossy Opus files in Destination and copies MP3s, covers, booklets and local lyric files there. Close Settings and choose **⋯ → Add music folder…** in the main window to add Destination. Leave **Home folder** empty to use your system home for paths and tool preferences.

### Convert source FLACs to CD quality

**Overwrite source FLACs at 16-bit/44.1 kHz** is off by default. Back up Source before enabling it. Every import then permanently replaces eligible FLACs throughout Source, even in albums you already imported. Cancellation leaves completed conversions in place.

Install FFmpeg (`brew install ffmpeg` on macOS). The plugin's tools check skips FFmpeg. On Windows, put `ffmpeg.exe` beside `korg.exe`, open PowerShell there and check `./ffmpeg.exe -version`. Check that `korg run --help` lists `--cd-quality`, substituting the executable selected in Settings.

korg skips FLACs already at CD quality and any file below 16 bits or 44.1 kHz. Conversion leaves existing Opus files in place.

To see which originals would change, substitute your full folder paths below and keep the quotes.
If you enabled cover and ReplayGain updates, use `--skip lyrics` instead. Check each `Would replace` line before importing.

```sh
korg run --cd-quality --skip covers,lyrics,gain --dry-run -v -s "SOURCE" -d "DESTINATION"
```

In PowerShell, if you chose a different executable, replace the first `korg` with its full path, for example `& "C:\Music Tools\korg.exe"`.

Enable the setting and run `:plugin honeyamp.korg preview`. Check the FLAC count even if no albums are pending. To apply the changes, run `:plugin honeyamp.korg run`. Turn the setting off to prevent future conversions.

After a successful import, check **Source FLACs replaced** in the result or run `:plugin honeyamp.korg status`. **Albums: 0** means there were no new albums to import. korg may still have replaced source files. If the count is missing, run the status command again until it no longer reports a busy or running job. A result with an unavailable count means the job finished. Compare Source and the backup by file contents with subfolders included and sync off. Review the changed FLACs before resuming.

## Commands

Close Settings. In the main window, type `:` and search for korg, or enter the full command. Start with a preview.

A preview with zero pending albums can still mean changes to `cover.jpg`, `booklet.pdf` and `.lrc` files in Destination. To list planned copies for a standard import, run `korg encode --dry-run -v -s "SOURCE" -d "DESTINATION"` in your terminal. Substitute the two folder paths. Check the lines starting with `copy` and back up any copies you edited in Destination.

| Command | Result |
| --- | --- |
| `:plugin honeyamp.korg doctor` | Check the executable and tools. Without rsgain or its preset, leave **Update covers and ReplayGain** off. |
| `:plugin honeyamp.korg preview` | Count pending albums and tracks without writing music. |
| `:plugin honeyamp.korg run` | Encode new albums, resume unfinished ones and sync covers, booklets and local lyric files. With both optional updates off, Source stays untouched. Matching covers, booklets and lyrics in Destination can be replaced even in existing albums. **Update covers and ReplayGain** can rename, resize or re-encode source artwork and writes volume tags across both libraries. |
| `:plugin honeyamp.korg status` | Show current progress or the last result. |
| `:plugin honeyamp.korg cancel` | Stop at the next checkpoint. Current tools or requests may finish first. Completed changes stay in place. |
| `:plugin honeyamp.korg track` | Fetch missing synced lyrics beside the playing local track. |
| `:plugin honeyamp.korg album` | Include tracks with the same album title in that folder. |

Each player profile allows one korg job at a time. Watch progress in the player.
Click the indicator or repeat the running action to cancel. Quitting honeyamp or disabling korg also
requests cancellation. The current tool can finish another file after you request a stop. Check `:plugin honeyamp.korg status` before restarting the import.
Successful imports refresh the library. If an album is missing, try `:rescan-library`.

After a crash, `:plugin honeyamp.korg status` can still find a running job. Use `:plugin honeyamp.korg cancel` to stop it.

In `plugin-honeyamp.korg` under [honeyamp's plugins folder](../../catalog/README.md#uninstall-a-plugin),
the plugin saves its last result in `job.json`. The separate korg executable writes `machine/status.json`.
Both reports can contain local paths. Uninstalling the plugin leaves the executable, your music and both
reports in place. To remove the reports, wait for the job to finish, quit honeyamp and delete those two files.

## Synced lyrics

Enable network access in honeyamp and **Allow korg lyrics requests** on the [korg page](#configure-korg) to send tags and duration to LRCLIB. Turning off network access requests cancellation. A request in progress may finish. Imports never request lyrics.

See the [korg user journeys](journeys/korg.md) for cancellation, recovery and lyrics checks.

Right-click a local track or album and choose **Fetch synced lyrics with korg**. Playback can be stopped. korg saves a matching `.lrc` beside each selected file and keeps existing files, including untimed ones. The player refreshes after a save.

To try a new match, move the old `.lrc` to a backup folder first. For immediate playback, edit the copy beside the track you play, such as `Song.lrc` for `Song.opus`. Keep the same corrections beside the original in Source as `Song.lrc` for `Song.flac` so they survive the next import. Edit [timestamps](https://github.com/archhaze24/honeyamp/blob/main/docs/library.md#lyrics) such as `[01:23.45]` in a text editor. After you edit or restore a file in your library, run `:rescan-library`. To see local lyrics during playback, use `:lyrics-source local`.

Menu actions pass each selected file directly to korg, even when other tracks have identical tags. The `track` and `album` commands search for the playing track in **Lyrics folder** if set, otherwise in Destination. These commands need a unique match by title, artist, album and duration (within one second).

## Shortcuts

Run `:open-config`, add bindings under the existing grid section or create it, then run `:reload-config`. With the grid focused, press comma then k to import. Repeat to cancel.

```toml
[keymap.grid]
"<leader> k" = "plugin honeyamp.korg run"
"<leader> s" = "plugin honeyamp.korg status"
"<leader> z" = "plugin honeyamp.korg cancel"
"<leader> t" = "plugin honeyamp.korg track"
```

For a system-wide shortcut on macOS, add `"<C-A-k>" = "plugin honeyamp.korg run"` under `[hotkeys]` and restart honeyamp. This binds Control+Option+K.
