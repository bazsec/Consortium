# Plan: #50 Real commit messages

## Goal
The commit offer uses a short summary the driver wrote, like a good commit subject, not the request cut short.

## Approach
- Build and Fix prompts: end with `COMMIT: <imperative summary, under 60 characters>` before NEXT.
- The app takes it off the reply (not shown as prose) and keeps the latest on the chat; the commit offer uses it, falling back to the request.

## Tests
- Unit: parse and strip the line; fallback.
