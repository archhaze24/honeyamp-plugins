# Gamepad

Control playback, browse albums, edit playlists and type in honeyamp.
Gamepad uses SDL2's built-in list of supported controllers.
An Xbox or PlayStation layout is a good starting point. Use the control
check below to test your model.

Run `honeyamp --version` to check for the tested player build, `0.4.0-dev+767a6f3`.
If your version differs, try installing Gamepad first. If it fails, build the tested version using the
[macOS instructions](https://github.com/archhaze24/honeyamp/blob/767a6f3bfd3d6d4362acbe2e78e79ac8a93d222b/docs/getting-started.md#building-on-macos) or
[Linux instructions](https://github.com/archhaze24/honeyamp/blob/767a6f3bfd3d6d4362acbe2e78e79ac8a93d222b/docs/getting-started.md#building-on-linux).
In the fresh player clone, run `git switch --detach 767a6f3` right after `cd honeyamp`.

Gamepad stops sending commands and exits typing mode when honeyamp loses focus.
Playback continues. Use a keyboard or mouse to approve plugin permissions.
In the tested build, volume and playback controls still work during permission prompts.
If the player signals that input is blocked, Gamepad pauses all controls.

## Install on macOS or Linux

Build on the computer that runs honeyamp. Install [Rust and Cargo](https://rustup.rs/),
[CMake](https://cmake.org/download/) and a C/C++ toolchain. On macOS, run
`xcode-select --install` for the compiler. Cargo builds SDL2 from source.
On Linux with X11 headers, install the Xext development headers too (`libxext-dev` on Debian or Ubuntu).

In Terminal, get the plugin source and build with Cargo's default target directory.
Skip the first two commands if you already have this branch open.

```sh
git clone --branch feat/gamepad https://github.com/archhaze24/honeyamp-plugins.git
cd honeyamp-plugins
cargo build --locked --release -p honeyamp-gamepad --bin honeyamp-gamepad --example pack-gamepad
target/release/examples/pack-gamepad target/release/honeyamp-gamepad target/gamepad.hamp
```

The packer requires a new output filename. In **Settings → Plugins → Installed**,
choose **Install from file…** and open `target/gamepad.hamp`. Review the permissions,
install, select Gamepad and choose **Allow and enable**. Only enable builds you
trust. Native code runs with your account's access.

After an update, choose **Allow and enable** again. Custom bindings carry over if the action is still available.
Check **Settings → Gamepad** for the new defaults, especially A, B and Back.

## Start and stop

In honeyamp, press `:`, type `plugin honeyamp.gamepad listen` and press Enter. Repeat to stop.
For automatic startup, turn on **Settings → Gamepad → Start Gamepad automatically**.
The Gamepad indicator in the player bar shows 0 while waiting, 1 when connected and 2 while typing.
Click it to stop. After reconnecting, returning to honeyamp or switching text fields,
release all buttons and triggers and center both sticks before pressing again.

To check a mapping, stop Gamepad and run `:plugin honeyamp.gamepad identify`.
Press a control within ten seconds. Start Gamepad again after the check.
If the indicator stays at 0, leave one controller connected and set
**Settings → Gamepad → Controller number** to 1. Gamepad checks again automatically.
Device order can change on reconnect.

## Default controls

A, B, X and Y usually mean bottom, right, left and top. Back is often called Select.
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
| Start | Play selection | Settings |
| Left/right bumper | Previous/next track | Previous/next focus area |
| Left/right trigger | Seek back/forward | Add to playlist/create playlist |
| Left/right stick click | Type (opens search)/mute | Search/filter |

Tap Back alone for the command palette. Hold A to play the selection, Y to search
or Start for Settings. Previous restarts a track unless it is near the start.

In **Settings → Gamepad**, change assignments, hold and repeat delays, axis
threshold and volume or seek steps. Changes apply within about a second.
A button with a hold action sends its tap on release. Set the hold to Off for
immediate taps. Toggle plays or pauses. Stop ends playback. End stops Gamepad.
Track skips repeat only if enabled.

Navigation uses the player's default shortcuts. For a custom keymap, assign
**Shortcut 1** or **Shortcut 2** to a hold or Back combination. Enter up to
four space-separated keys, for example `g q` or `shift+enter`. Modifiers are
`shift`, `ctrl`, `alt`, `cmd` and `app`. The last means Command on macOS and Alt on Linux.

## Type with the controller

Hold Y to open search. You can also select another text field. When the Gamepad indicator shows 2,
you can type immediately. If it stays at 1, use the keyboard for that field.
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
