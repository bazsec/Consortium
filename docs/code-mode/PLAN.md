# Plan: #26 Keep every round of a reply visible

## Goal
When a reply looks things up and carries on, the text it wrote before the lookup stays visible instead of being replaced by the last round.

## Approach
- When a round ends in lookups, keep its prose (with the lookup lines removed) and start the next round below it, separated by a thin "looked at …" line.
- Long earlier rounds are shown collapsed to their first lines, with "Show more".
- The model's history still gets only the final text, so prompts don't grow.

## Files
- `consortium-rs/src/data.rs` — `ChatMessage.earlier: Vec<String>`.
- `consortium-rs/src/app.rs` — save the round's prose in `carry_on`.
- `consortium-rs/src/views/chat.rs` — show it.

## Tests
- Unit: lookup lines are removed from the saved prose.
