---
id: tsm-obsg
status: closed
deps: [tsm-21kl, tsm-s9ag]
links: []
created: 2026-04-07T09:08:49Z
type: task
priority: 0
parent: tsm-8ulc
---
# Implement run command with env overlay

Implement direct child-process execution that inherits the current environment and overlays selected secrets, overwriting same-named variables.

## Acceptance Criteria

run executes target programs without shell parsing, preserves stdio, and exits with the child exit code.

