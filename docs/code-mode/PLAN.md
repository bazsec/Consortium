# Plan: #52 Ambiguities the driver resolves alone

## Goal
When a request can be read two ways, the team notices, and Brett is asked once instead of the driver silently picking.

## Approach
- Plan prompt: if the request is ambiguous, add a line `ASSUMING: <the reading chosen>` for each real choice.
- Critique prompt: reviewers see the ASSUMING lines and say `READ DIFFERENTLY: <how>` if they'd read it otherwise.
- If any reviewer reads differently, the app asks Brett one question (the existing question card) before building; otherwise it carries on.

## Tests
- Unit: parse ASSUMING and READ DIFFERENTLY lines.
- Live: the duration request ("shortest" vs the example) produces an ASSUMING line; a reviewer agrees or differs.
