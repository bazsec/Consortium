# Plan: #45 No-verdict reviews

## Goal
A review that never reaches a verdict (only "I'll check…") doesn't turn into fake problems for the driver, and gets one real second chance.

## Approach
- After the lookup nudge, if a Critique/ReviewCode reply still only announces, retry it once as a fresh request with a short, direct instruction last ("Reply now with [APPROVE], numbered problems, [BLOCK] or ASK:").
- If the retry still has no verdict, mark the message "No review" (muted in the chat), skip it when collecting points, and don't count it as an approval.

## Tests
- Unit: classification of no-verdict replies.
- Live: Grok on the ask1 project.
