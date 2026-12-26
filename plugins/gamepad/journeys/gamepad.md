# Gamepad

[Journeys](https://github.com/archhaze24/honeyamp/blob/main/journeys/README.md) · [Routes](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md) · [Keys](https://github.com/archhaze24/honeyamp/blob/main/journeys/keys.md) · [Commands](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md) · [Motion](https://github.com/archhaze24/honeyamp/blob/main/journeys/motion.md) · [Guide](https://github.com/archhaze24/honeyamp/blob/main/journeys/guide.md)

Connect a controller, check assignments, browse the library and resume control after interruptions.

[Open the map](gamepad.canvas)

### G01

**Approve Gamepad**

**Start** You trust the native package and have a keyboard or mouse available.

**Event** Select Gamepad in Settings → Plugins → Catalog. Choose Allow and enable, then Install.

**Response** Gamepad starts by default and waits quietly for a controller.

**Check** The command palette offers Stop Gamepad. Declining approval leaves the service off.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#package-format-and-approval) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/gamepad/plugin.json) · [Plugins](https://github.com/archhaze24/honeyamp/blob/main/journeys/plugins.md)

### G02

**Connect a controller**

**Start** Gamepad is running without a controller.

**Event** Connect a supported controller. Release the buttons and center both sticks.

**Response** The service picks up the controller without restarting honeyamp.

**Check** If the controls do nothing, leave one device connected and set Controller number to 1.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#plugin-settings) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/gamepad/src/input.rs) · [Settings](https://github.com/archhaze24/honeyamp/blob/main/journeys/settings.md)

### G03

**Identify a binding**

**Start** The controller is connected.

**Event** Type `:toggle-gamepad`. Press Enter for Stop Gamepad or Esc if already stopped. Run `:identify-gamepad`, release all controls and center both sticks. Tap X at "Press a control". The check lasts ten seconds.

**Response** The player shows the button and its assignment without running it. The default is X → Toggle.

**Check** If time runs out, follow the message and retry. Run `:toggle-gamepad` to restore controller input.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#actions-and-shortcuts) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/gamepad/src/main.rs) · [Search and commands](https://github.com/archhaze24/honeyamp/blob/main/journeys/search.md)

### G04

**Change the library view**

**Start** Albums has focus and Gamepad uses the default bindings.

**Event** Press the right bumper once. Hold the D-pad down in a long list, then release it.

**Response** The next view opens. The selection moves faster until you release the D-pad.

**Check** The track stays the same. Press the left bumper to return. Tap Back to change focus.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#actions-and-shortcuts) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/gamepad/src/actions.rs) · [Library](https://github.com/archhaze24/honeyamp/blob/main/journeys/library.md)

### G05

**Control playback**

**Start** The player has a track ready and no editor has focus.

**Event** Press X (Square on DualShock 4) and keep it down, then release it.

**Response** A tap toggles playback once. Holding X does not repeat the command.

**Check** Tap X briefly. Playback should return to its previous state.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/gamepad/src/input.rs) · [Playback and audio](https://github.com/archhaze24/honeyamp/blob/main/journeys/playback.md)

### G06

**Type into search**

**Start** The Latin layout is active. Typing is off by default.

**Event** Assign Type to X (Square on DualShock 4) in Settings → Gamepad. Close Settings. Hold Back and click the left stick. Release both.

**Response** Search opens. Press X to start typing. Tap B three times within 750 ms to enter r.

**Check** Click either stick to stop typing. Close search and restore the previous binding for X.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/gamepad/src/actions.rs) · [Search and commands](https://github.com/archhaze24/honeyamp/blob/main/journeys/search.md)

### G07

**Return to the player**

**Start** You have closed search and selected the first row in a long list.

**Event** Switch away from honeyamp. Hold the right stick down and return to the player.

**Response** The held gesture stays inactive until the stick returns to center.

**Check** The first row stays selected. Center the stick and move it down again to advance one page.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/gamepad/src/main.rs) · [Window and focus](https://github.com/archhaze24/honeyamp/blob/main/journeys/window.md)

### G08

**Reconnect while holding X**

**Start** Playback is active and Gamepad is running.

**Event** Disconnect the controller. Reconnect it with X (Square on DualShock 4) held down.

**Response** The service waits for neutral input and ignores the held button.

**Check** Playback continues. Release all controls and tap X once to pause.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/gamepad/src/input.rs) · [Playback and audio](https://github.com/archhaze24/honeyamp/blob/main/journeys/playback.md)

### G09

**Stop and update**

**Start** The service is active and you want to start it manually after an update.

**Event** Use a keyboard to run `:toggle-gamepad`. Turn off automatic startup in Settings → Gamepad, then install the update.

**Response** Review any new permissions. Updates from Gamepad 0.4.0 keep your startup choice. After upgrading from Gamepad 0.3.1, turn automatic startup off again.

**Check** Restart honeyamp. The controller stays idle until you type `:toggle-gamepad` on the keyboard.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#plugin-settings) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/gamepad/plugin.json) · [Plugins](https://github.com/archhaze24/honeyamp/blob/main/journeys/plugins.md)
