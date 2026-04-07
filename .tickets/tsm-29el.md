---
id: tsm-29el
status: closed
deps: [tsm-s9ag, tsm-34bl]
links: []
created: 2026-04-07T09:08:49Z
type: task
priority: 1
parent: tsm-8ulc
---
# Implement env management commands

Implement init, env list/create/delete/rename, and variable list/show/set/unset with secure prompts and masked output.

## Acceptance Criteria

All management commands from spec.md work; set can prompt for values; show masks by default and warns on reveal.

