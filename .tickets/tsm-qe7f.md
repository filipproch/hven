---
id: tsm-qe7f
status: closed
deps: [tsm-e3ht]
links: []
created: 2026-04-07T10:36:59Z
type: task
priority: 1
assignee: Filip Prochazka
parent: tsm-fpr2
---
# Integrate run with unlock agent

Teach the run command to consult the unlock agent first, use unlocked vars when valid, and fall back to the current password prompt path when no valid unlock is available.

## Acceptance Criteria

Run uses agent-provided environment vars when an unlock is active and still preserves existing behavior, exit-code passthrough, and explicit failure messages when unlock is unavailable or invalid.

