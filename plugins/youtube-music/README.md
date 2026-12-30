# YouTube Music for honeyamp

Search your exported song list, bookmark links and open YouTube Music in your browser.
Search checks your bookmarks and any songs you [import](#import-songs) on this computer.
Choose **Open in YouTube Music** to send the search
or open a link on `music.youtube.com`. Sign in and control playback there.
The plugin has no access to your Google account or audio. If honeyamp is playing, pause it
before you start a song in the browser.

## Install

This experimental plugin is available as source. You need both projects to pack the plugin.
If you use honeyamp 0.5.0, you can skip building the player and use
[search on the service page](#find-and-save-music). The two search popups need the newer build.

Install [Rust](https://rustup.rs/). Extract the [plugin sources](https://github.com/archhaze24/honeyamp-plugins/archive/refs/heads/feat/youtube-music.zip)
and [player sources](https://github.com/archhaze24/honeyamp/archive/4c0b630e8501aa33399756a60d4e4da084be0c98.zip)
into the same folder. Rename the two extracted folders `honeyamp-plugins` and `honeyamp`.

Follow the instructions for [macOS](https://github.com/archhaze24/honeyamp/blob/4c0b630e8501aa33399756a60d4e4da084be0c98/docs/getting-started.md#building-on-macos),
[Linux](https://github.com/archhaze24/honeyamp/blob/4c0b630e8501aa33399756a60d4e4da084be0c98/docs/getting-started.md#building-on-linux) or
[Windows](https://github.com/archhaze24/honeyamp/blob/4c0b630e8501aa33399756a60d4e4da084be0c98/docs/getting-started.md#building-on-windows).
Run the commands in the folder containing both projects and skip `git clone`.
Start the player you built.

Open a terminal in `honeyamp-plugins`, next to its `Cargo.toml`.
Run these commands to build the plugin and pack it into `youtube-music.hamp`.

```sh
rustup target add wasm32-unknown-unknown
cargo build --locked --release -p honeyamp-youtube-music --target wasm32-unknown-unknown
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/youtube-music/plugin.json target/wasm32-unknown-unknown/release/youtube-music.wasm youtube-music.hamp
```

Open Settings → Plugins → **Install from file…** in honeyamp. Select `youtube-music.hamp`
next to `Cargo.toml`. Check the permission to open `music.youtube.com`, leave **Allow and enable**
checked and choose **Install** after five seconds. Choose **Open service** on the plugin page.

## Find and save music

On the YouTube Music page, click the magnifying glass to the right of the filter.
Type a title, artist or album, or paste a YouTube Music link to a song, album, artist or playlist.
Press Enter. You'll see matching bookmarks, [imported songs](#import-songs) and a link
to search the website or open the pasted address. Right-click a result or press Shift+M
to open it in your browser or save it.

With the newer player, press `,` then `f` outside a text field to search inside the main window.
For a separate popup, press Option+Space on Mac or Ctrl+Alt+Space on Windows and Linux.
In either popup, type to search and select a result with Up or Down.
Enter opens the browser. Command+Enter on Mac or Alt+Enter on Windows and Linux toggles a bookmark.
Esc closes the popup.

To rename a bookmark, remove it first. To save a link with a custom title,
choose **Name a link**. Click **Name**, type the title and press Enter.
Paste the link into the next field and press Enter. Right-click the result or press Shift+M.
Choose **Save or remove bookmark**. Use the same menu in **Bookmarks** to remove a link.
A song link with `&list=` opens just the song. To keep the playlist, copy its own link.

Bookmarks hold up to 100 links and searches on this computer.
To return to your files, press Esc to leave any text field, type `:source local` and press Enter.

## Import songs

To search your own library, import it once. [Export your YouTube and YouTube Music data](https://support.google.com/accounts/answer/3024190)
with Google Takeout. Deselect all products and select **YouTube and YouTube Music**.
Keep all data types for that product selected, create the export and extract the archive.
Look in the YouTube and YouTube Music folder for the [music library songs CSV](https://developers.google.com/data-portability/schema-reference/youtube)
with columns `Video ID` and `Song Title`. File names can vary. The importer also reads `Album Title` and `Artist Name` when present.

Install [Python 3](https://www.python.org/downloads/). Keep honeyamp running with the plugin enabled.
The list holds up to 1,000 songs. Long names can fill the space for song details sooner.
For a larger CSV, add `--limit 1000` for the first 1,000 distinct songs, or choose a smaller number.
To pick individual songs, open a copy in a spreadsheet, keep the header and the rows you want,
then save it as a UTF-8 CSV with commas.

In the `honeyamp-plugins` folder, replace `songs.csv` with the path to your CSV file and run

```sh
python3 plugins/youtube-music/import_songs.py "songs.csv"
```

On Windows use `py -3` in place of `python3`. If the terminal cannot find honeyamp, append
`--player "/path/to/honeyamp"` with the path to the executable you started.
For the builds above, use `../honeyamp/target/release/honeyamp` on Linux,
`../honeyamp/target/release/honeyamp.exe` on Windows or
`/Applications/honeyamp.app/Contents/MacOS/honeyamp` on Mac.
In honeyamp, open YouTube Music → **Imported songs**. If it was already open, switch tabs and come back.
Right-click a song and choose **Open in YouTube Music**.

Each batch of up to 100 songs updates matching video IDs and adds new ones.
Earlier batches stay saved if a later one fails. Fix the reported problem and run the same command again.
Importing a shorter list keeps earlier songs. To make room, keep your original CSV.
This command removes **all imported songs** from honeyamp.
It keeps your bookmarks and leaves your Google account unchanged.

```sh
python3 plugins/youtube-music/import_songs.py --clear-imported
```

Run the import again with a smaller limit. Uninstalling the plugin clears both lists.
