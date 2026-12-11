# Plan: #57 Missing DECISIONS block

## Goal
When the driver answers a critique, what it adopted or kept is always recorded.

## Approach
- After a Respond turn, if the reply answers points but has no DECISIONS block (and no QUESTION), ask once for only the block.
- Merge the block into the decisions list as usual.

## Tests
- Unit: detecting a response with no block.
- Live: the downloads request's response gets its block.
