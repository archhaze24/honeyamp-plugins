# Gamepad

Use a [honeyamp development build with native plugin actions](https://github.com/archhaze24/honeyamp/tree/7362d6713346b54a7199d8292b549036aa4c5163).
Build and install Gamepad first using the steps below.

Run **Control playback with a gamepad** from honeyamp’s command palette (`:`).
Release the controls first, then press a button during the four-second session.
Wait for the session to finish before starting another one. Overlapping sessions
can send the same command twice.

| Control | Default |
| --- | --- |
| A | Play or pause |
| Start or D-pad up | Play |
| B or D-pad down | Pause |
| X, left bumper, D-pad left or left stick left | Previous |
| Y, right bumper, D-pad right or left stick right | Next |
| Back | End the session |

Previous restarts the track unless it’s near the start. Use **Check a gamepad control** to see
a button or axis assignment without changing playback. In **Settings → Gamepad**
you can remap controls, enable triggers and the right stick, adjust the axis
threshold, select a controller or enable **Repeat track skips**. Toggle means
play or pause. A, B, X and Y normally mean bottom, right, left and top.
Release between presses. If detection fails, connect just one controller,
set **Controller number** to 1 and try **Check a gamepad control** again.

A session ends after four seconds or ten commands. Input can be missed while a command runs.
Switching windows does not cancel the session. There is no always-on listener,
volume control, seeking, queue editing or menu navigation through this plugin.

## Build and install

Use Rust, CMake and a C/C++ toolchain on the machine that runs honeyamp.
On macOS, install the Xcode Command Line Tools with `xcode-select --install`,
Rust and Cargo from [rustup](https://rustup.rs/) and [CMake](https://cmake.org/download/).
Cargo builds SDL2 from source. On Linux, if X11 headers are installed, you
may also need the Xext development headers. From the repository root with
Cargo’s default target directory, run the following on macOS or Linux.

```sh
cargo build --locked --release -p honeyamp-gamepad
cargo run --locked --release -p honeyamp-gamepad --example pack-gamepad -- target/release/honeyamp-gamepad target/gamepad.hamp
```

For a rebuild, change the last argument to a new filename and install that file.
In **Settings → Plugins → Installed**,
select **Install from file…**, open `target/gamepad.hamp`, review the permissions
and install. Select Gamepad and choose **Allow and enable**. Only enable builds
you trust. Native code runs with your account’s access.

To start a session with the leader key (default `,`) then `g` in the album grid, run `:open-config`,
add the binding under the existing section or create it, then run `:reload-config`.

```toml
[keymap.grid]
"<leader> g" = "plugin honeyamp.gamepad listen"
```

## Test without a controller

The first command runs input tests, including a virtual SDL controller.
The second tests approval and remapping with the release executable.

```sh
cargo test --locked -p honeyamp-gamepad
cargo test --locked --release -p honeyamp-gamepad --test broker -- --ignored
```

With a queue loaded and the plugin enabled, this sends the **first mapped
gesture** to the running player. With default settings it pauses playback.
Samples give elapsed milliseconds and control levels in percent. An empty
object releases all controls. Use `"levels":null` for a disconnect.
Control names are the button and axis keys in [plugin.json](plugin.json).

```sh
honeyamp api plugins.call '{"id":"honeyamp.gamepad","method":"simulate","params":{"frames":[{"ms":0,"levels":{}},{"ms":80,"levels":{"b":100}}]}}'
```
