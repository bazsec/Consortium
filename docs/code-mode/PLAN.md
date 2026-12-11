# Plan: #51 No rubber-stamp approvals

## Goal
A reviewer of a planned (non-small) build can't sign off without checking anything.

## Approach
- A "bare" approval: ReviewCode, not quick, project folder set, reply approves, has no ✓/✗ checklist and this reviewer ran or read nothing this turn.
- First time: push back once ("You approved without checking anything. RUN the tests or two edge cases, tick each plan promise ✓/✗, then give your verdict.").
- If it's still bare: keep the approval but mark it "approved without checking" in the chat, so Brett sees it.

## Tests
- Unit: `bare_approval` detection.
- Live: Grok on the audit-8 library, several runs; count bare approvals before and after.
