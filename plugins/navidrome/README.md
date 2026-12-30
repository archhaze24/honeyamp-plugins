# Navidrome for honeyamp

Browse tracks and albums, search for tracks and play them from your server. This native plugin runs with your user privileges. Build it only from source you trust.

## Before you connect

Use Navidrome 0.65.0 with player API keys. Serve it at the root of an HTTPS domain on port 443, without redirects. The certificate must cover that name and chain to a Mozilla trusted root. A self-signed certificate will fail even if your browser trusts it. To test the chain without a key, download the [Mozilla CA bundle](https://curl.se/docs/caextract.html) as `cacert.pem`. Run `curl --cacert cacert.pem https://music.example.org/rest/ping.view` with your hostname. A Navidrome authentication error is expected. Resolve any TLS errors before continuing.

Use the same lowercase DNS name in the plugin, honeyamp and your keyring. Replace `music.example.org` throughout. The plugin refuses this placeholder. Use at most 185 ASCII characters. IP literals, single names such as `nas`, and names ending in `.local`, `.localhost`, `.internal` or `.home.arpa` are unsupported.

### Private servers

Skip this section for a public server. If Navidrome listens on HTTP port 4533, use an [HTTPS reverse proxy](https://caddyserver.com/docs/quick-starts/reverse-proxy) on port 443. For example, on the same host, a Caddy site for your domain can forward requests with `reverse_proxy 127.0.0.1:4533`. You can get a certificate for a domain you control through [DNS validation](https://letsencrypt.org/docs/challenge-types/#dns-01-challenge) without exposing the server to the internet.

Quit honeyamp and create or edit `~/.config/honeyamp/config.toml` on Linux or macOS. If `[network]` already exists, add only the `private_server` line to it.

```toml
[network]
private_server = { plugin = "honeyamp.navidrome", host = "music.example.org", address = "192.168.1.23" }
```

Use one private IPv4 address (RFC 1918) or unique local IPv6 address (ULA, without brackets) for the HTTPS endpoint. Configure local DNS to return only that address for the hostname. honeyamp rejects loopback and mixed answers, including a second address of another family. If the address changes, update both DNS and `address` in the file.

In your router's DNS settings, use a single A record for IPv4 or AAAA for IPv6. Run `nslookup music.example.org` with your hostname. The answer must list only the configured address. Check that the name resolves to the proxy and that the HTTPS test below reaches Navidrome without a certificate warning.

### Check the logs

The plugin sends the key in the URL. Before using a key, open `https://music.example.org/rest/ping.view?c=logcheck&v=1.16.1&f=json` with your hostname. Expect a JSON authentication error from Navidrome.

Check the reverse proxy access log and Navidrome's standard error or its `--logfile` at the request time. If you see `logcheck`, configure the proxy to log paths without queries or set [Navidrome's LogLevel](https://www.navidrome.org/docs/usage/configuration/options/) to `error` and retest. If you cannot verify that request logging is disabled or excludes query strings, stop before creating a key.

Find the configuration file in Navidrome's startup log and check `LogLevel` and `LogFile`. Check your service or container configuration for `ND_LOGLEVEL` and `ND_LOGFILE` overrides. For a standard systemd installation, read the logs with `journalctl -u navidrome`. For Docker, use `docker logs` with the container name. For [Caddy](https://caddyserver.com/docs/caddyfile/directives/log), leave access logging off for this site by omitting the `log` directive. Check imported configuration too. In [nginx](https://nginx.org/en/docs/http/ngx_http_log_module.html), find the `log_format` used by the site's `access_log`. `$request` and `$request_uri` include the query. Use `$uri` for the path and omit `$args`.

## Build and install

Download and extract the [plugins source with Navidrome](https://github.com/archhaze24/honeyamp-plugins/archive/refs/heads/feat/navidrome.zip). Open a terminal in the folder containing `Cargo.toml` and `plugins/`.

Install Rust with Cargo and the player build dependencies for [Linux](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md#building-on-linux) or [macOS](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md#building-on-macos). Extract the [player source](https://github.com/archhaze24/honeyamp/archive/11a924436bf91e2facea47889288b2d6f6966709.zip) beside this repository as `../honeyamp`.

Before you run this player, quit honeyamp and back up the entire [data folder](https://github.com/archhaze24/honeyamp/blob/11a924436bf91e2facea47889288b2d6f6966709/docs/getting-started.md#where-honeyamp-keeps-its-files). The new player can upgrade the database. To return to the previous version, quit the player and restore the backup first.

In `plugins/navidrome/plugin.json`, replace the single `network` value with your hostname, without a scheme, port or path. The build embeds this name. If it changes, rebuild and reinstall with a new output filename. The package appears beside the top-level `Cargo.toml`.

```sh
cargo build --locked --release --manifest-path ../honeyamp/Cargo.toml -p honeyamp
cargo build --locked --release -p honeyamp-navidrome
cargo run --locked --manifest-path ../honeyamp/Cargo.toml -p honeyamp-plugins --example pack -- plugins/navidrome/plugin.json target/release/honeyamp-navidrome navidrome.hamp
```

By default, the plugin requests the original file. To have Navidrome convert tracks to MP3 at up to 128 kbps, append `--features mp3` to the build command for `honeyamp-navidrome` before packaging. Neither mode supports seeking.

## Connect

Start `../honeyamp/target/release/honeyamp`. In Navidrome, open **Players**, create a player, copy its API key and save the player. Store the key for the same hostname you used above. Never put it in `plugin.json` or plugin settings.

* On macOS, open Keychain Access and create a password item in the login keychain. Use `honeyamp.navidrome` as the item name, your hostname as the account and the key as the password.
* On Linux, use a desktop with an unlocked Secret Service keyring and `/usr/bin/secret-tool` from libsecret. Check that `/usr/bin/secret-tool` exists and unlock the login keyring in your password manager. Replace the hostname below and paste the key at the hidden prompt.

```sh
secret-tool store --label="Navidrome for honeyamp" service honeyamp.navidrome server music.example.org
```

In honeyamp, enable **Settings → Network → Network access**. Open **Settings → Plugins → Installed → Install from file…**, select `navidrome.hamp`, check the hostname, then choose **Install**. If the plugin is disabled, choose **Enable** and confirm **Allow and enable**. Choose **honeyamp.navidrome** under **Music source**. Press `/` to search and Enter to open an album or play a track.

To revoke access, disable the plugin, delete the player in Navidrome and remove the saved key from your keyring. For a private server, also remove the `private_server` line while honeyamp is closed. Removing that line alone still allows public addresses.
