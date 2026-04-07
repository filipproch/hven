---
id: tsm-up11
status: closed
deps: []
links: []
created: 2026-04-07T10:36:59Z
type: task
priority: 1
assignee: Filip Prochazka
parent: tsm-fpr2
---
# Add unlock agent IPC and in-memory state

Add the agent module, Unix socket transport, request and response types, and in-memory run-only unlock state with TTL and store metadata snapshot support.

## Acceptance Criteria

A local same-user agent can track unlocked environments for run-only use, including TTL and store-change invalidation metadata.

