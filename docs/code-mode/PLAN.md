# Plan: #40 Steer while a step runs

## Goal
Brett can send a message while the models work; it isn't lost and doesn't wreck the step. The model working sees it at its next chance.

## Approach
- While a chat is busy, the composer stays usable; sending adds the message to the chat as "Queued" instead of starting a new turn.
- At the next lookup round of the reply in progress (or the next step's turn), queued notes are added to what the model sees: "(Brett, while you were working: …)". Then they're marked delivered.
- If nothing is running a round when the step ends, the note is treated as a normal new message (starts a new turn).

## Files
- `consortium-rs/src/app.rs` — queue, delivery in `carry_on` and `start_turn`.
- `consortium-rs/src/views/chat.rs` — composer enabled while busy, "Queued" badge.

## Tests
- Unit: the delivery text.
- Live: a note sent mid-build changes what the driver does.
