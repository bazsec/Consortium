# Plan: #29 Run what was built

## Goal
One click runs the project: a web page opens in the browser; anything else starts in the Terminal tab.

## Approach
- `detect_run(root)`: package.json with `dev`/`start` → `npm run dev`/`npm start`; index.html → open it in the default browser; Cargo.toml → `cargo run`; main.py → `python3 main.py`; project.godot → `godot --path .`.
- A ▶ Run button in the project panel header, with a tooltip naming what it runs.
- Commands run like model commands (process group, streamed to the Terminal tab) but are started by the human, so there's no permission card. Running again stops the previous run first; Stop ends it.

## Files
- `consortium-rs/src/project.rs` — `detect_run`, `RunTarget{Open(path), Command(cmd)}`.
- `consortium-rs/src/app.rs` — `Message::RunProject`, its handle.
- `consortium-rs/src/views/project.rs` — the button.

## Tests
- Unit: detection for each project type.
