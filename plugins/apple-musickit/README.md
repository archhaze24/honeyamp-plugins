# Apple Music for Mac

This experimental native plugin builds a queue in honeyamp and asks a separate Mac app,
HoneyampMusic, to play it through Apple's MusicKit. The Mac app still needs a live test.
For browsing and opening songs on the web, you can use the separate [catalog plugin](../apple-music/).

## What you need

- A Mac running macOS 14 or later, Xcode 15 or later and [Rust](https://rustup.rs/).
- An Apple Developer team that can enable MusicKit for an explicit App ID and sign a Mac app.
- A listener signed in to Music on the Mac with an active Apple Music subscription.

Extract the [plugin sources](https://github.com/archhaze24/honeyamp-plugins/archive/refs/heads/feat/apple-music.zip)
and [player sources](https://github.com/archhaze24/honeyamp/archive/9ee9bc757c9ea204bcb80bd15b1ac584903fa904.zip)
into sibling folders. Name the player folder `honeyamp`.

## Build the Mac app

1. [Register an explicit App ID and enable MusicKit under App Services](https://developer.apple.com/documentation/musickit/using-automatic-token-generation-for-apple-music-api).
   MusicKit uses the signed app's bundle identifier to manage tokens automatically.
2. In the plugin sources, open `plugins/apple-musickit/mac/HoneyampMusic.xcodeproj` in Xcode. Select the HoneyampMusic target.
   In **Signing & Capabilities**, select your team, enable automatic signing and enter the registered bundle identifier.
3. Choose **My Mac**, then **Product → Build**. Under **Products**, right-click
   `HoneyampMusic.app` and choose **Show in Finder**. Copy your signed app to
   `/Applications/HoneyampMusic.app`. The plugin starts it on demand.

## Build the plugin

Run these commands in the plugin repository root, next to `Cargo.toml`.

```sh
cargo build --locked --release -p honeyamp-apple-musickit
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/apple-musickit/plugin.json target/release/honeyamp-apple-musickit apple-musickit.hamp
```

[Build and start honeyamp](https://github.com/archhaze24/honeyamp/blob/9ee9bc757c9ea204bcb80bd15b1ac584903fa904/docs/getting-started.md).
Enable network access in Settings → Network. In Settings → Plugins → Installed,
choose **Install from file…** and select `apple-musickit.hamp`.
Only approve native code you trust. It runs with your Mac user permissions.
Install the plugin, choose **Allow and enable**, then select **Apple Music for Mac** under **Music source** on the same settings page.

## Listen

1. Set **Catalog country** under Settings → Apple Music for Mac to your Apple Music country.
   In **Top songs**, press `/`, type a song name or paste a song link from music.apple.com and press Enter.
   The plugin sends searches and catalog IDs to the iTunes Store.
2. Right-click a song and choose **Add to or remove from Mac queue**.
   Check **Mac queue** for the order. It holds up to 25 distinct songs. Changes apply to the next session.
3. In the main window, press Command+Shift+P to open the command palette.
   Enter `plugin honeyamp.apple-musickit session` and press Return.
   Allow HoneyampMusic to access Apple Music when macOS asks. MusicKit connects directly to Apple.
   If a song is unavailable in your subscription country, remove it and restart the session.
4. When the first song appears on the playback bar, press **Play**.
   Use the bar to pause, skip or seek. Click **×** to end the session.
   Playback from your honeyamp library stays paused.

**Open in Apple Music** opens a website outside the session. The plugin never plays previews or local files.
