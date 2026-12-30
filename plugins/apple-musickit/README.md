# Apple Music for Mac

This experimental plugin lets you select songs in honeyamp. A separate Mac app,
HoneyampMusic, plays them through Apple's MusicKit. Playback on a Mac is still unverified.
For browsing and opening songs on the web, you can use the separate [catalog plugin](../apple-music/).

## What you need

- A Mac running macOS 14 or later, Xcode 15 or later and [Rust](https://rustup.rs/).
- Access to [Identifiers](https://developer.apple.com/account/resources/identifiers/list) on an Apple Developer Program team.
  An [individual membership or access through an organization](https://developer.apple.com/help/account/membership/program-enrollment) works.
  Membership normally costs extra. A free Xcode Personal Team cannot register MusicKit there.
- A listener signed in to Music on the Mac with an active Apple Music subscription.

Extract the [plugin sources](https://github.com/archhaze24/honeyamp-plugins/archive/refs/heads/feat/apple-music.zip)
and [player sources](https://github.com/archhaze24/honeyamp/archive/11a924436bf91e2facea47889288b2d6f6966709.zip)
into the same parent folder. Rename the player folder `honeyamp`.
For example, keep `Downloads/honeyamp` and `Downloads/honeyamp-plugins` side by side.

## Build the Mac app

1. [Register an explicit App ID and enable MusicKit under App Services](https://developer.apple.com/documentation/musickit/using-automatic-token-generation-for-apple-music-api).
   Choose a unique bundle ID, such as `com.yourdomain.HoneyampMusic`. Use this same value in Xcode.
2. In the plugin sources, open `plugins/apple-musickit/mac/HoneyampMusic.xcodeproj` in Xcode. In the left sidebar, click the project, then **HoneyampMusic** under **Targets**.
   In **Signing & Capabilities**, select your team, enable automatic signing and enter the registered bundle identifier.
3. Choose **My Mac**, then **Product → Build**. Under **Products**, right-click
   `HoneyampMusic.app` and choose **Show in Finder**. Copy your signed app to
   `/Applications/HoneyampMusic.app`. Replace the previous app when you update the plugin.
   The plugin starts it on demand.

## Build the plugin

Open Terminal. Type `cd `, drag the extracted plugin folder into Terminal and press Return.
Check that it contains `Cargo.toml` and `plugins/`, then run these commands.

```sh
cargo build --locked --release -p honeyamp-apple-musickit
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/apple-musickit/plugin.json target/release/honeyamp-apple-musickit apple-musickit.hamp
```

[Start honeyamp](https://github.com/archhaze24/honeyamp/blob/11a924436bf91e2facea47889288b2d6f6966709/docs/getting-started.md).
Enable network access in Settings → Network. In Settings → Plugins,
choose **Install from file…** and select `apple-musickit.hamp` next to `Cargo.toml`.
Only approve native code you trust. It runs with your Mac user permissions.
Leave **Allow and enable** checked and choose **Install**. On the plugin page, set
**Catalog country** to your Apple Music country and choose **Open service**.

## Listen

For commands that start with `:`, press `:` in the main honeyamp window, type the rest and press Return.

1. Click the magnifying glass. In **Entire catalog**, type a song name or paste a song link from
   music.apple.com and press Return. The plugin sends searches and catalog IDs to the iTunes Store.
2. Press Return on a song or `p` on an album to replace the queue in HoneyampMusic.
   The Music app has its own queue. Allow HoneyampMusic to access Apple Music when macOS asks.
   If you denied access, enable HoneyampMusic in **System Settings → Privacy & Security → Media & Apple Music**.
   MusicKit connects directly to Apple. A song must be available in your subscription country.
3. Use the playback bar to pause, skip or seek. Press `a` on a song to append it without starting it.
   The active queue holds up to 100 distinct songs.
4. Click **×** or run `:stop` to end the session. Turning off network access also ends it.
   To return to your library, type `:source` and choose **Local library**. Press Space to resume local playback.

## Save a Mac queue

Right-click a song and choose **Add to or remove from Mac queue**. The **Mac queue** tab
keeps up to 25 distinct songs for later. Changes leave the active queue alone.
To play the saved order, end any active session, run `:plugin honeyamp.apple-musickit session`
and press **Play** when **Apple Music for Mac** appears on the playback bar.

**Open in Apple Music** opens a website outside the session. The plugin never plays previews or local files.
