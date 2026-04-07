---
id: tsm-fpr2
status: closed
deps: []
links: []
created: 2026-04-07T10:36:35Z
type: epic
priority: 1
assignee: Filip Prochazka
---
# Add run-only unlock agent

Add an optional local unlock agent that lets the run command skip the password prompt for a selected environment after explicit unlock. Keep unlock state memory-only and environment-scoped; all non-run commands still prompt normally.
