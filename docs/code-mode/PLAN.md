# Plan: #49 A reviewer who tries to break it

## Goal
Someone on the team tries hostile and edge-case inputs before approving, like a tester would, so bugs outside the plan get caught.

## Approach
- New review role **Breaker**: first in the rotation when there are 2+ reviewers. Its focus text: try to break it — boundary values, empty and huge input, wrong types, impossible values (negative sizes, below absolute zero), and for pages, odd click orders; RUN or PLAY at least three such cases and report what broke.
- A lone reviewer (All-round) also gets one line: "before deciding, try at least two edge cases with RUN or PLAY".

## Tests
- Unit: rotation starts with Breaker; prompt text.
- Live: Grok as the lone reviewer on the audit-7 converter; does it find the absolute-zero bug?
