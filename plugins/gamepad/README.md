# Gamepad

Control playback, browse albums, edit playlists and type in honeyamp.
Gamepad uses SDL2's built-in list of supported controllers.
An Xbox or PlayStation layout is a good starting point. Use the control
check below to test your model.

Gamepad requires honeyamp with plugin commands and automatic startup after approval.
If the player rejects this package, build honeyamp from `main` using the
[macOS instructions](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md#building-on-macos) or
[Linux instructions](https://github.com/archhaze24/honeyamp/blob/main/docs/getting-started.md#building-on-linux).
The [Gamepad map](journeys/gamepad.md) covers setup, controls and recovery.

Gamepad pauses input when honeyamp loses focus or asks for plugin permissions.
Playback continues. Use a keyboard or mouse to approve permissions.

## Install from the catalog

In Settings → Network, allow network access. In Settings → Plugins → Catalog, connect the official catalog or refresh it under Sources. Select Gamepad, review the permissions, then choose **Allow and enable** and **Install**. The package supports Windows and Linux on x64 and macOS on Intel and Apple Silicon.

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
target/release/examples/pack-gamepad target/release/honeyamp-gamepad target/gamepad-0.4.1.hamp
```

If the output file already exists, change the last argument to a new `.hamp` filename.
In **Settings → Plugins → Installed**, choose **Install from file…** and open the
file you just built, normally `target/gamepad-0.4.1.hamp`. Review the permissions,
leave **Allow and enable** checked and click **Install**. Only enable builds you
trust. Native code runs with your account's access.

After a local update, choose **Allow and enable** again. Custom bindings carry over.
Upgrading from 0.3.1 turns on automatic startup after approval, even if it was off before.

## Start and stop

Gamepad starts when you approve it and each time you open honeyamp.
It waits for a controller without showing a progress indicator.
To start or stop it for this session, type `:toggle-gamepad` in the player and press Enter.
If the suggestion says **Stop Gamepad**, it is already running.
For manual startup, turn off **Settings → Gamepad → Start Gamepad automatically**.

To check a binding, stop Gamepad, type `:identify-gamepad` and press Enter.
Release all controls, then press one within ten seconds. The player shows its name and action.
Run `:toggle-gamepad` to resume. If detection fails, leave one controller connected and set
**Settings → Gamepad → Controller number** to 1. Device order can change on reconnect.
After reconnecting, returning to honeyamp or switching text fields, release all buttons
and triggers and center both sticks before pressing again.

## Default controls

A, B, X and Y usually mean bottom, right, left and top. On a DualShock 4 they are
Cross, Circle, Square and Triangle. Use Share for Back and Options for Start.
L1/R1 are the bumpers, L2/R2 the triggers and L3/R3 the stick clicks.
Hold Back first for a combination. Return the stick to center between gestures.

| Control | Tap or move | With Back held |
| --- | --- | --- |
| D-pad | Move | Up/down reorder, left/right page |
| Left stick | Move | Up opens Playlists, down renames, left/right go to first/last |
| Right stick | Up/down volume, left/right seek | Up marks a range, down removes a row, left shuffles, right cycles repeat |
| A | Open or confirm | Mark or unmark |
| B | Go back | Undo |
| X | Play or pause | Append to queue |
| Y | Change focus | Play next |
| Start | Play selection | Toggle full screen |
| Left/right bumper | Previous/next track | Previous/next library view |
| Left/right trigger | Seek back/forward | Add to playlist/create playlist |
| Left/right stick click | Type (opens search)/mute | Search/filter |

On a DualShock 4, hold Share and press L1 or R1 to switch library tabs.
Hold Share and press Options to enter or leave full screen.
Tap Back alone for the command palette. Hold A to play the selection, Y to search
or Start for Settings. Previous restarts a track unless it is near the start.

In **Settings → Gamepad**, change assignments, hold and repeat delays, axis
threshold and volume or seek steps. Changes apply within about a second.
A button with a hold action sends its tap on release. Set the hold to Off for
immediate taps. Toggle plays or pauses. Stop ends playback. End stops Gamepad.
Track skips repeat only if enabled. If a quick tap goes unnoticed, press a little longer.
Gamepad samples the controls about every 20 ms while the window has focus.

**Previous view** and **Next view** switch library tabs. **Previous tab** and **Tab**
move focus between the grid and panels. You can also assign a view such as **Artists**
directly. **Go to queue** selects the playing track in the queue. **Queue panel**
shows or hides the queue. **Full-screen lyrics** expands the lyrics inside the player.
**Selection order** lets you reorder marked items before playback.

Navigation uses the player's default shortcuts. For a custom keymap, assign
**Shortcut 1** or **Shortcut 2** to a control. Enter up to
four space-separated keys, for example `g q` or `shift+enter`. Modifiers are
`shift`, `ctrl`, `alt`, `cmd` and `app`. The last means Command on macOS and Alt on Linux.

## Type with the controller

Hold Y to open search. Typing starts automatically in supported text fields.
Use the keyboard for protected fields.
Use the D-pad for directions. Tap a button repeatedly to
cycle its letters. Wait 750 ms before the next letter on the same button.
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
results while the field still has focus. Click the left stick to resume typing
with the default bindings. The Type action opens search outside a field.

Switching fields starts a new letter. If you move the caret or edit the text
with the keyboard while cycling a letter, honeyamp can reject the next tap.
Release the button and tap again to insert a new letter.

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
