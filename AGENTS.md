# Project Context

- Project name: `Havenv`
- Planned CLI command: `hven`
- Purpose: local Rust CLI for encrypted storage of named env var sets and explicit command execution with selected secrets injected

# Fixed v1 Decisions

- single-user, local-only, no daemon
- prompt for password on every decrypting operation
- `run` inherits current environment and overlays selected secret vars on top
- overlaid secret vars overwrite same-named inherited vars
- no `.env` import/export in v1

# Architecture Direction

- one encrypted store file, not one file per environment
- Argon2id for password KDF
- XChaCha20-Poly1305 for authenticated encryption
- atomic full-store rewrite on every mutation
- strict file permissions and advisory lock for writes

# Current Project Files

- [spec.md](/home/filip/work/personal/term-secret-manager/spec.md): product and architecture spec
- [docs/unlock-agent.md](/home/filip/work/personal/term-secret-manager/docs/unlock-agent.md): unlock-agent design note

# Ticketing

- use `tk`
- epic: `tsm-8ulc`
- start from `tk ready`
