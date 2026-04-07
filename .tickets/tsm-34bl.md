---
id: tsm-34bl
status: closed
deps: [tsm-s9ag]
links: []
created: 2026-04-07T09:08:49Z
type: task
priority: 0
parent: tsm-8ulc
---
# Implement safe persistence and locking

Implement XDG paths, strict permissions, atomic full-store rewrites, and advisory locking for mutating operations.

## Acceptance Criteria

Directories/files are created with expected permissions; mutations use temp-file rewrite plus fsync and rename; concurrent mutations do not clobber each other.

