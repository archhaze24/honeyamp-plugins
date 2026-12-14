# Navidrome for honeyamp

Browse tracks and albums, search for tracks and play them from your server. This native plugin runs with your user privileges. Build it only from source you trust.

Test with a disposable account and a library of generated tones first.

## Before you connect

Use Navidrome 0.65.0 with player API keys and a public HTTPS hostname on port 443. honeyamp blocks local addresses and private networks. Servers with a path prefix are unsupported.

OpenSubsonic sends the key in the URL. Before using a key, open `https://music.example.org/rest/ping.view?c=logcheck&v=1.16.1&f=json` with your hostname. Expect a JSON authentication error from Navidrome.

Check the reverse proxy access log and Navidrome's standard error or its `--logfile` at the request time. If you see `logcheck`, configure the proxy to log paths without queries or reduce Navidrome's `--loglevel` and retest. A missing log entry proves nothing. If you cannot verify that request logging is disabled or excludes query strings, stop before creating a key.

## Build and install

Download and extract the [plugins source with Navidrome](https://github.com/archhaze24/honeyamp-plugins/archive/refs/heads/feat/navidrome.zip). Open a terminal in the folder containing `Cargo.toml` and `plugins/`.

Install Rust with Cargo and the player build dependencies for [Linux](https://github.com/archhaze24/honeyamp/blob/83bb4347baf2ecdf77565b057d54cbddc0664b71/docs/getting-started.md#building-on-linux) or [macOS](https://github.com/archhaze24/honeyamp/blob/83bb4347baf2ecdf77565b057d54cbddc0664b71/docs/getting-started.md#building-on-macos). Extract the [compatible player source](https://github.com/archhaze24/honeyamp/archive/83bb4347baf2ecdf77565b057d54cbddc0664b71.zip) beside this repository as `../honeyamp`. Use it for both the player and the packaging tool.

In `plugins/navidrome/plugin.json`, replace `music.example.org` with your lowercase hostname, without a scheme, port or path. The build embeds this name. Run these commands from the plugins repository root.

```sh
cargo build --locked --release --manifest-path ../honeyamp/Cargo.toml -p honeyamp
cargo build --locked --release -p honeyamp-navidrome
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/navidrome/plugin.json target/release/honeyamp-navidrome navidrome.hamp
```

By default, the plugin requests the original file. To have Navidrome convert tracks to MP3 at up to 128 kbps, append `--features mp3` to the build command for `honeyamp-navidrome` before packaging. Neither mode supports seeking.

## Connect

Start `../honeyamp/target/release/honeyamp`. In Navidrome, open **Players**, create a player, copy its API key and save the player. Store the key for the same hostname you used above. Never put it in `plugin.json` or plugin settings.

* On macOS, open Keychain Access and create a password item in the login keychain. Use `honeyamp.navidrome` as the item name, your hostname as the account and the key as the password.
* On Linux, use a desktop with an unlocked Secret Service keyring and `/usr/bin/secret-tool` from libsecret. Replace the hostname below and paste the key at the hidden prompt.

```sh
secret-tool store --label="Navidrome for honeyamp" service honeyamp.navidrome server music.example.org
```

In honeyamp, enable **Settings → Network**. Open **Settings → Plugins → Installed → Install from file…**, select `navidrome.hamp`, check the hostname, then choose **Install**, **Enable** and **Allow and enable**. Choose **honeyamp.navidrome** under **Music source**. Press `/` to search and Enter to open an album or play a track.

To revoke access, delete the player in Navidrome and remove the saved key from your keyring. Disabling the plugin leaves the key in place.
