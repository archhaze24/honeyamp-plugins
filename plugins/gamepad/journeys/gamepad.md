# Gamepad

[Journeys](https://github.com/archhaze24/honeyamp/blob/main/journeys/README.md) · [Routes](https://github.com/archhaze24/honeyamp/blob/main/journeys/routes.md) · [Keys](https://github.com/archhaze24/honeyamp/blob/main/journeys/keys.md) · [Commands](https://github.com/archhaze24/honeyamp/blob/main/journeys/commands.md) · [Motion](https://github.com/archhaze24/honeyamp/blob/main/journeys/motion.md) · [Guide](https://github.com/archhaze24/honeyamp/blob/main/journeys/guide.md)

Connect a controller, check assignments, browse the library and resume control after interruptions.

[Open the map](gamepad.canvas)

### G01

**Approve Gamepad**

**Start** You trust the native package and have a keyboard or mouse available.

**Event** Select Gamepad in Settings → Plugins → Catalog. Choose Allow and enable.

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

**Event** Run `:toggle-gamepad` to stop the service. Run `:identify-gamepad`, release all controls and press X within ten seconds.

**Response** The check reports the assignment without running it. X defaults to Toggle.

**Check** If the check times out, retry it. Run `:toggle-gamepad` to resume.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#actions-and-shortcuts) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/gamepad/src/main.rs) · [Search and commands](https://github.com/archhaze24/honeyamp/blob/main/journeys/search.md)

### G04

**Change the library view**

**Start** Albums has focus and Gamepad uses the default bindings.

**Event** Hold Back and press the right bumper once. Release both controls.

**Response** The player switches views using `g t`. A tap on Y moves focus instead.

**Check** The track stays the same. Hold Back and press the left bumper to return.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#actions-and-shortcuts) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/gamepad/src/actions.rs) · [Library](https://github.com/archhaze24/honeyamp/blob/main/journeys/library.md)

### G05

**Control playback**

**Start** The player has a track ready and no editor has focus.

**Event** Press X and keep it down, then release it.

**Response** Playback toggles once. Holding X does not repeat the command.

**Check** Press X again to return to the previous playback state.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/gamepad/src/input.rs) · [Playback and audio](https://github.com/archhaze24/honeyamp/blob/main/journeys/playback.md)

### G06

**Type into search**

**Start** The default Latin layout is active.

**Event** Hold Y to open search. Release it and tap B three times within 750 ms.

**Response** The letter cycles from p to q to r in the same position.

**Check** After a keyboard edit, a rejected tap leaves your edit intact. Release and tap again for a new letter.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/gamepad/src/actions.rs) · [Search and commands](https://github.com/archhaze24/honeyamp/blob/main/journeys/search.md)

### G07

**Return to the player**

**Start** You have left search and the controller can adjust volume.

**Event** Switch away from honeyamp. Hold the right stick down and return to the player.

**Response** The held gesture stays inactive until the stick returns to center.

**Check** Volume stays unchanged until you center the stick and move it down again.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/gamepad/src/main.rs) · [Window and focus](https://github.com/archhaze24/honeyamp/blob/main/journeys/window.md)

### G08

**Reconnect while holding X**

**Start** Playback is active and Gamepad is running.

**Event** Disconnect the controller. Reconnect it with X held down.

**Response** The service waits for neutral input and ignores the held button.

**Check** Playback continues. Release all controls and tap X once to pause.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#jobs-and-services) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/gamepad/src/input.rs) · [Playback and audio](https://github.com/archhaze24/honeyamp/blob/main/journeys/playback.md)

### G09

**Stop and update**

**Start** The service is active and you want to start it manually after an update.

**Event** Stop it with `:toggle-gamepad`. Turn off Start Gamepad automatically in Settings and install the new package.

**Response** Review any new permissions. Updates from 0.4.0 keep your startup choice. After upgrading from 0.3.1, turn automatic startup off again.

**Check** Restart honeyamp. The controller stays idle until you run `:toggle-gamepad`.

[Guide](https://github.com/archhaze24/honeyamp/blob/main/docs/plugins.md#plugin-settings) · [Source](https://github.com/archhaze24/honeyamp-plugins/blob/main/plugins/gamepad/plugin.json) · [Plugins](https://github.com/archhaze24/honeyamp/blob/main/journeys/plugins.md)
