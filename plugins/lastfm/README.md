# Last.fm for honeyamp

Share the current track on your Last.fm profile and add plays to your listening history.
Sharing is off by default. The [offline test](#try-it-without-an-account) counts plays without saving
or sending them.

Live sharing is experimental and requires Last.fm Pro and a [login utility built with Rust](#build-from-source).
Last.fm is an **External** plugin. It can change files and use the network with your permissions on this computer.

## Install from the catalog

Check your installed version under **Settings → Plugins → Installed**. If it's older than 0.1.3, [finish sending your old plays](#switch-from-an-older-plugin) first.

1. Allow network access in **Settings → Network**. Open **Settings → Plugins → Find plugins**.
   Choose **Connect official catalog** if needed. To refresh it, choose **Catalogs → Check for updates**.
2. Under **Find plugins**, select **Last.fm (experimental)** and choose **Download and review**. Review the permissions.
   Leave **Allow and enable** checked and choose **Install** after ten seconds.
3. The Last.fm page opens. If it says **Disabled**, choose **Enable**, review access and choose **Allow and enable**.
   To return later, open **Settings → Plugins → Installed → Last.fm (experimental)**.

The package supports Windows and Linux on x64 and macOS on Intel and Apple Silicon.
[Try the offline test](#try-it-without-an-account) or [connect your account](#connect-your-account).
For later versions, [update from the same source](../../catalog/README.md#update-an-installed-plugin).

## Switch from an older plugin

The plugin ID changed in 0.1.3. Check `:plugin archhaze.lastfm status` and let the old plugin send pending plays until the queue is empty. If sharing is running, stop it with `:plugin archhaze.lastfm share`. If you signed in, run `honeyamp-lastfm logout` with the old utility before uninstalling the old plugin. If needed, rebuild the utility from the [0.1.2 source](https://github.com/archhaze24/honeyamp-plugins/archive/780a2e026705249afa69e7701f248a5425052ca9.zip) using the build command below. The new plugin has a separate queue and settings. Sign in again with the new utility.

## Build from source

[Install Rust](https://rustup.rs/). [Download the source](https://github.com/archhaze24/honeyamp-plugins/archive/refs/heads/main.zip) on the computer that runs honeyamp and extract it. Open Terminal, type `cd `, drag the extracted folder into Terminal and press Enter. Run this command.

```sh
cargo build --locked --release -p honeyamp-lastfm
```

This builds the login utility. If you installed Last.fm from the catalog, [connect your account](#connect-your-account).
To install the plugin from a file instead, run the following command.

```sh
cargo run --locked --release -p honeyamp-lastfm --example package-lastfm
```

This creates `lastfm.hamp`. Rename any previous package before running it.
Choose **Install from file…** at the top of **Settings → Plugins**. Select the package and
review its permissions. Leave **Allow and enable** checked and choose **Install** after ten seconds.
If a file update leaves Last.fm disabled, choose **Enable** on its page, then **Allow and enable**.

## Try it without an account

In honeyamp, press `:`, type `plugin honeyamp.lastfm preview` and press Enter. Play a local track longer than 30 seconds with a title and artist. Hover over the Last.fm indicator on the player bar. Pause for ten seconds, resume and listen to half the track or four minutes, whichever comes first. "Eligible plays" should reach one. Seeking ahead should not count as listening. Repeat the command to stop. This test never contacts Last.fm or saves plays.

## Connect your account

Last.fm requires an active Pro subscription to create and use API keys.
[Register your copy of the plugin](https://www.last.fm/api/account/create) with your contact email and an application name such as `My honeyamp player`. The plugin doesn't need a callback URL. Keep the confirmation page open for the API key and shared secret. On macOS, unlock Keychain.

On Linux, open a terminal in the same desktop session as honeyamp. Check for the credential tool and the session bus socket.

```sh
test -x /usr/bin/secret-tool && echo "Found secret-tool"
test -S "/run/user/$(id -u)/bus" && echo "Found session bus socket"
```

If the first line prints nothing, install `libsecret-tools` on Debian or Ubuntu.
If the second prints nothing, the plugin cannot reach your desktop keyring at the address it uses.
Sign in to a desktop session with a D-Bus socket at that path. Unlock the default keyring in your
desktop's password manager, such as **Passwords and Keys** on GNOME.

Last.fm uses a separate login utility, even with the catalog package. Stop the offline test or sharing first.
Follow [Build from source](#build-from-source) through `cargo build`. In the same terminal, run `target/release/honeyamp-lastfm login` or `target\release\honeyamp-lastfm.exe login` on Windows. Enter the API key and shared secret at the hidden prompts. Approve access in the browser, then press Enter in the terminal. The plugin stores the credentials and session in the system credential store. Sign in again if Last.fm revokes access.

Enable network access in honeyamp. In the main window, type `:plugin honeyamp.lastfm share`
and press Enter to start sharing. The Last.fm indicator appears on the player bar. Hover over it to check whether you're sharing or running the offline test. Repeat the sharing command to stop until the next automatic start.

For automatic sharing, open **Settings → Plugins → Installed → Last.fm (experimental)** and turn on
**Share automatically**. Sharing starts now and whenever you enable the plugin or open honeyamp.
Turning the switch off stops the current session too. To make sure sharing stays off, disable the plugin
on this page. Pending plays stay on disk.
If the indicator says "Uploads off on this player", the plugin saves plays locally until you share with a player that supports network controls. Terminal login uses its own connection.

## What gets sent

The plugin sends the artist, title, album when available and duration to Last.fm over HTTPS. It sends the start time with each history entry. [Last.fm counts a play](https://www.last.fm/api/scrobbling) for tracks longer than 30 seconds after half the duration or four minutes, whichever comes first. If you stop sharing before a play qualifies, the count starts over when you resume. It counts streams played by honeyamp. It skips tracks controlled through another player, such as a Spotify Connect device, and tracks without an artist, title or duration.

Only time spent listening counts. Pauses and skipped sections don't count.

While sharing is active, the plugin saves eligible plays in `plugin-honeyamp.lastfm/pending.json`
under [honeyamp's plugins folder](../../catalog/README.md#uninstall-a-plugin).
The file contains unencrypted track details and start times. It keeps the player session and play ID
of the last counted play even after upload, so stopping and restarting sharing during the same song
doesn't count it twice. Restarting honeyamp starts a new play, even if you resume the same track.
You'll need to listen for the full threshold again. The plugin retries pending plays in order after network failures and restarts.
If Last.fm accepts a play but its reply never arrives, a retry can still cause a duplicate.
Current track updates are never queued. Run `:plugin honeyamp.lastfm status` to check the queue.
The plugin does not retry rejected plays.
If the queue already holds 2,000 plays, the next eligible play is lost and sharing stops.
Restore network access and run `:plugin honeyamp.lastfm share` to send the saved plays.

## Sign out or clear the queue

Check `:plugin honeyamp.lastfm status` and let pending plays finish if you want to keep them.
Stop sharing or the offline test. Run one of these commands in the source folder.
If you deleted it, [build the utility again](#build-from-source) under the same user account.
On Windows, use `target\release\honeyamp-lastfm.exe` with the same argument.

* `target/release/honeyamp-lastfm clear` discards pending plays and resets the rejection count.
* `target/release/honeyamp-lastfm logout` clears the queue and removes the saved credentials. Run it before [uninstalling](../../catalog/README.md#uninstall-a-plugin). To revoke access on Last.fm, visit [Connected applications](https://www.last.fm/settings/applications).

See the [Last.fm user journeys](journeys/lastfm.md) for counting, network failures and updates.
