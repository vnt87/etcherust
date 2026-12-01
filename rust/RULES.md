# Port rules

Behavior the port must keep exactly, learned from corrections. Every agent prompt rust-anything writes includes these rules. Edit them by hand, or add one with `rust-anything rules --add`.

- The app must be drivable completely headlessly by agents: every action the window can take (list drives, choose an image and a target, write and verify, cancel, skip validation, read and change settings) is also a non-interactive CLI command with machine-readable JSON output, stable exit codes, and no prompts. The window and the CLI share one engine.
