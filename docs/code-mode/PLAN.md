# Plan: #42 Reviewers click through the page

## Goal
A reviewer can check how a web page behaves, not just how it looks: click, type, wait, and see what changed.

## Approach
- New lookup for reviewers (and the driver) on web projects: a fenced block after `PLAY:` with plain JavaScript run in the page after it loads, with helpers `click(selector)`, `type(selector, text)`, `wait(ms)`, `text(selector)`, `log(...)`.
- The app runs it in headless Chrome on a throwaway copy of the page (an extra script tag in a temp file under .consortium/), with a 20 s budget, and returns the log, any page errors, and an after-screenshot (attached for vision models).
- Only the project's own files are loaded; nothing is written back.

## Files
- `consortium-rs/src/project.rs` — `play(root, script) -> PlayResult`.
- `consortium-rs/src/conductor.rs` — parse `PLAY:` blocks; mention it in the review prompt for web projects.
- `consortium-rs/src/app.rs` — run it as a lookup.

## Tests
- Unit: parse; the harness page is built inside .consortium and removed after.
- Live: the reviewer plays the memory game and reports what happened.
