# Plan: #38 Visual check

## Goal
After a web project is built, a reviewer that can see images looks at a screenshot of the page, not just the code.

## Approach
- Take a screenshot headlessly with Chrome if it's installed (`--headless --screenshot --window-size=1200,900 file://…/index.html`), into `.consortium/shots/`. No Chrome: skip quietly.
- Attach it to the code review turn of reviewers whose model takes images (`Participant.vision`), with a note: check it looks right and matches the request.
- Show the screenshot in the chat under the build ("What the page looks like").

## Files
- `consortium-rs/src/project.rs` — `screenshot(root) -> Option<PathBuf>`.
- `consortium-rs/src/app.rs` — take it after Build/Fix; attach to ReviewCode for vision reviewers.
- `consortium-rs/src/views/chat.rs` — show it.

## Tests
- Unit: finds Chrome / builds the command.
- Live: screenshot of the audit shop; a vision reviewer describes and judges it.
