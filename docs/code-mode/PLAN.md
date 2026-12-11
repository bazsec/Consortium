# Plan: #37 Cost per step

## Goal
Each step shows roughly what it cost, next to how long it took ("Review · 22s · $0.01").

## Approach
- Ask each provider's stream for token usage (OpenAI-style `stream_options.include_usage`; Anthropic message_start/message_delta usage; Gemini usageMetadata).
- Add the tokens of every round of a reply (lookups included) and price them from the model list's prices (price_in / price_out per million) where known.
- Store on the message; show when known.

## Tests
- Unit: usage parsing per provider; cost from tokens and prices; formatting.
- Live: one small call per provider prints its usage.
