# Gamepad

Browse your library and control playback in honeyamp.
After installing Gamepad, [check a gamepad control](#start-and-stop) to test your model.
Install [honeyamp 0.5.0 or later](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md#install)
or build the latest `main` for
[Windows](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md#building-on-windows),
[macOS](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md#building-on-macos) or
[Linux](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md#building-on-linux).
The [Gamepad map](journeys/gamepad.md) covers setup, controls and recovery.

Gamepad pauses input when honeyamp loses focus or asks for plugin permissions.
Playback continues. Use a keyboard or mouse to approve permissions.

## Install from the catalog

1. Allow network access in **Settings → Network**. Open **Settings → Plugins → Find plugins**.
   Choose **Connect official catalog** if needed.
2. Select **Gamepad** and choose **Download and review**. Review the permissions with a keyboard or mouse.
   Gamepad is an **External** plugin. It can change files and use the network with your permissions on this computer.
   Leave **Allow and enable** checked and choose **Install** after ten seconds.
3. The Gamepad page opens. If it says **Disabled**, choose **Enable**, review access and choose **Allow and enable**.
   To return later, open **Settings → Plugins → Installed → Gamepad**.

The package supports Windows and Linux on x64 and macOS on Intel and Apple Silicon.
To update a catalog installation, open **Settings → Plugins → Catalogs → Check for updates**,
then **Find plugins → Gamepad**. Review any new permissions and choose **Update**.
An update from Gamepad 0.3.1 leaves it disabled. For [manual startup](#start-and-stop), turn off
**Start Gamepad automatically** on the Gamepad page before you enable it in step 3.
Custom bindings carry over. If you installed from a file, [update from a file](#build-from-source) too.

## Build from source

Build on the computer that runs honeyamp. Install [Rust and Cargo](https://rustup.rs/),
[CMake](https://cmake.org/download/) and a C/C++ toolchain. On macOS, run
`xcode-select --install` for the compiler.
On Linux with X11 headers, install the Xext development headers too. On Debian or Ubuntu, install `libxext-dev`.

In Terminal, get the plugin source and build with Cargo's default target directory.
If you already have a clean checkout of `main`, run `git pull --ff-only` there
and start with the `cargo build` line.

```sh
git clone https://github.com/archhaze24/honeyamp-plugins.git
cd honeyamp-plugins
cargo build --locked --release -p honeyamp-gamepad --bin honeyamp-gamepad --example pack-gamepad
target/release/examples/pack-gamepad target/release/honeyamp-gamepad target/gamepad-0.5.3.hamp
```

On Windows, use this last command instead.

```powershell
.\target\release\examples\pack-gamepad.exe .\target\release\honeyamp-gamepad.exe target\gamepad-0.5.3.hamp
```

If the output file already exists, change the last argument to a new `.hamp` filename.
Choose **Install from file…** at the top of **Settings → Plugins** and open the
file you just built, normally `target/gamepad-0.5.3.hamp`. Review the permissions. Only enable builds you trust.

- **First install**. For [manual startup](#start-and-stop), uncheck **Allow and enable**.
  Click **Install** after ten seconds.
- **Update**. Click **Update** after ten seconds. The plugin stays disabled until you approve it again.
  Custom bindings carry over.

For manual startup, turn off **Start Gamepad automatically** on the Gamepad page.
If disabled, choose **Enable**, then **Allow and enable**.

## Start and stop

By default, Gamepad starts when you approve it and each time you open honeyamp.
It waits for a controller without showing a progress indicator.
To start or stop it for this session, type `:toggle-gamepad` in the player and press Enter.
If the suggestion says **Stop Gamepad**, it is already running.
For manual startup, open **Settings → Plugins → Installed → Gamepad** and turn off **Start Gamepad automatically**.

On Gamepad 0.3.1, use `:plugin honeyamp.gamepad listen` to start or stop it.
If you've already enabled Gamepad, turning it off also stops the current session.
Updates from Gamepad 0.4.0 or later keep your choice.

To check a binding, stop Gamepad if it is running. Type `:identify-gamepad` and press Enter.
Keep honeyamp in focus. Release the buttons and triggers and center both sticks.
When you see **Press a control**, tap a button. The check lasts ten seconds in total.
The player reports the button and its assignment without running the action.
For example, **X → Toggle** means X plays or pauses the music.
Run `:toggle-gamepad` to restore controller input.

If the check times out, follow the message and try again. With a single controller
connected, set **Controller number** to 1 on the Gamepad page. Device order can change on reconnect.
If the player still finds no controller, check whether your operating system detects it.
Gamepad uses SDL2's [controller mappings](https://github.com/libsdl-org/SDL/blob/release-2.32.10/src/joystick/SDL_gamecontrollerdb.h).

After reconnecting, returning to honeyamp or switching text fields, release all buttons
and triggers and center both sticks before pressing again.

## Default controls

A, B, X and Y usually mean bottom, right, left and top. On a DualShock 4 they are
Cross, Circle, Square and Triangle. Use Share for Back and Options for Start.
L1/R1 are the bumpers, L2/R2 the triggers and L3/R3 the stick clicks.
Hold Back first for a combination. On players with controller hints, pressing a button shows your current bindings. A keyboard press brings back keyboard hints. Return the stick to center between gestures.

| Control | Tap or move | With Back held |
| --- | --- | --- |
| D-pad | Move | Up opens lyrics, down opens Playlists, left/right go to first/last |
| Left stick | Move | Off |
| Right stick | Up/down page, left/right go to first/last | Up/down volume, left/right seek |
| A | Open or confirm (Enter) | Off |
| B | Go back (Escape) | Off |
| X | Play or pause | Off |
| Y | Toggle full-screen lyrics | Command palette |
| Start | Play selection | Settings |
| Back | Change focus (Tab) | |
| Left/right bumper | Previous/next library view | Shuffle/repeat |
| Left/right trigger | Previous/next track | Off |
| Left/right stick click | Go to queue/mute | Search/filter |

Hold a direction on the D-pad or left stick to move faster through a long list.
Hold the right stick up or down to scroll faster by page.
On a DualShock 4, press L1 or R1 to switch library tabs. Hold Share and move
the right stick up or down to adjust volume. Previous restarts a track unless
it is near the start.

In **Settings → Plugins → Installed → Gamepad**, change assignments, hold and repeat delays
and volume or seek steps. Select a control and press Enter to see the choices.
Use the arrow keys and press Enter to save or Esc to keep the previous assignment.
Changes apply within about a second.

**Axis threshold (%)** sets how far you move a stick or press a trigger before it responds.
The default is 55%. Raise it if small movements trigger actions by mistake.

Hold actions default to Off. If you assign one, a short press sends its tap
on release. Toggle plays or pauses. Stop ends playback. End stops Gamepad.
Track skips repeat only if enabled. If a quick tap goes unnoticed, press a little longer.

**Previous view** and **Next view** switch library tabs. **Previous tab** and **Tab**
move focus between the grid and panels. You can also assign a view such as **Artists**
directly. **Go to queue** selects the playing track in the queue. **Queue panel**
shows or hides the queue. **Full-screen lyrics** expands the lyrics inside the player.
**Selection order** lets you reorder marked items before playback.
**Play selection** sends Shift+Enter. If you haven't marked any items, press Start on an artist, year or genre to replace the queue with the group's albums and start playback. If you marked items, Start plays those instead.
Assign **Rename** to a button to send F2. With the default keymap on the latest `main`, it renames a playlist from its cover or a track. A custom F2 binding takes priority.

Navigation uses the player's default shortcuts. For a custom keymap, assign
**Shortcut 1** or **Shortcut 2** to a control. Enter up to
four space-separated keys, for example `g q` or `shift+enter`. Modifiers are
`shift`, `ctrl`, `alt`, `cmd` and `app`. Use `app` for Command on macOS or Alt on Windows and Linux.

## Type with the controller

Hold Back and click the left stick for search or the right stick for a filter.
Use a physical keyboard or your system's on-screen keyboard to enter text.
While editing, Gamepad blocks Play selection, Rename and shortcuts that would type text, such as
Full-screen lyrics (`f`). Use the keyboard for private fields such as sign-in details.

To add a search result to the queue, open **Settings → Plugins → Installed → Gamepad**.
Note your current **Left bumper** and **Shortcut 1** settings so you can restore them.
Set **Left bumper** to **Shortcut 1** and enter `shift+enter` in the **Shortcut 1** field.
This replaces **Previous view** everywhere. Outside search, the button now acts
like Start and can replace your queue.

Open search. If you typed with the controller, click either stick to leave typing
mode first. While you type, the left bumper erases text. Select a track with the
D-pad. In honeyamp 0.6.0 or later, the hint shows LB on Xbox and L1 on DualShock 4.
Press that button to add the track to the queue. Older players may need another
button press to refresh the hints.

Controller typing is off by default. In **Settings → Plugins → Installed → Gamepad**, assign **Type**
to a control. Focus a text field and press that control to start typing.
Use the D-pad for directions. Tap a button repeatedly to
cycle its letters. By default, wait 750 ms before the next letter on the same button.
For example, to type "rain", tap B three times, Up once, Down three times and A twice.

| Layout | Up | Right | Down | Left | A | B | X | Y |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Latin | abc | def | ghi | jkl | mno | pqrs | tuv | wxyz |
| Cyrillic | абвг | деёжз | ийкл | мноп | рсту | фхцч | шщъы | ьэюя |
| Digits | 123 | 456 | 789 | 0., | !?- | _+@ | /(): | `'&#` |

Typing starts in lowercase with the configured layout. Left trigger cycles layouts.
Right trigger switches case. Left bumper erases,
right bumper inserts a space and the left stick moves the caret horizontally.
Start sends Enter and Back sends Escape. Click either stick to navigate
results while the field still has focus. Press A (Cross) to open the selected result. Press your **Type** control to resume.

Switching fields ends typing. If you move the caret or edit the text
with the keyboard while cycling a letter, honeyamp can reject the next tap.
Press **Type** again to start a new letter.

## Test without hardware

Run both suites to exercise the installed executable in an isolated registry
and check a process-local virtual controller. Keep the virtual build for testing only.

```sh
cargo test --locked --release -p honeyamp-gamepad -- --include-ignored
cargo test --locked --release -p honeyamp-gamepad --features virtual-controller -- --include-ignored
```

With a queue loaded and Gamepad enabled, this diagnostic sends one transport
gesture to the running player. With default settings it toggles playback.
Samples use elapsed milliseconds and levels in percent. Use `"levels":{}` to
release controls and `"levels":null` to disconnect.

```sh
honeyamp api plugins.call '{"id":"honeyamp.gamepad","method":"simulate","params":{"frames":[{"ms":0,"levels":{}},{"ms":80,"levels":{"x":100}}]}}'
```
