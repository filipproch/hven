# Havenv Implementation Plan

## Goal

Build a small, reliable Rust CLI for encrypted local storage of named environment-variable sets and explicit command execution with selected secrets injected.

## Delivery Principles

- keep v1 local-only and single-user
- optimize for correctness and recoverability over feature breadth
- prefer straightforward modules and file I/O over abstractions
- ship a usable vertical slice early, then harden

## Phase 1: Project Skeleton

- initialize Cargo binary project
- add CLI parsing with stable command surface from `spec.md`
- define module layout: `cli`, `commands`, `crypto`, `store`, `locking`, `errors`
- add basic error types and exit behavior

## Phase 2: Store and Crypto Core

- define plaintext store schema and validation
- define binary encrypted file format with versioned header
- implement password-based key derivation with Argon2id
- implement authenticated encryption/decryption with XChaCha20-Poly1305
- implement store load/save roundtrip

## Phase 3: Safe Persistence

- implement XDG path resolution
- create config/data directories with strict permissions
- enforce file permissions on read/write
- implement atomic rewrite flow using temp file + fsync + rename
- add advisory locking for mutating operations

## Phase 4: User Commands

- implement `init`
- implement environment management: `env list/create/delete/rename`
- implement variable management: `list`, `show`, `set`, `unset`
- implement masked display and `--reveal` warning path
- implement secure password and secret value prompts

## Phase 5: Command Execution

- implement `run` with inherited environment overlay
- ensure selected secrets overwrite same-named inherited variables
- preserve child stdio behavior
- return child exit code directly

## Phase 6: Testing and Hardening

- add unit tests for validation, masking, and crypto roundtrips
- add integration tests for init/manage/run flows
- add tests for wrong password, missing env, missing key, and permission failures
- add tests for atomic persistence and mutation locking

## Phase 7: Packaging and Polish

- write concise README usage documentation
- add shell examples and security caveats
- verify behavior on a real shell workflow

## Suggested Execution Order

1. skeleton
2. schema + crypto
3. persistence guarantees
4. management commands
5. `run`
6. tests and polish

## First Milestone

Reach a vertical slice where this works end-to-end:

```sh
hven init
hven env create work
hven set work OPENAI_API_KEY
hven run work env -- printenv OPENAI_API_KEY
```

## Risks To Watch

- accidental data loss from incomplete atomic write handling
- confusing password failure vs corruption failure
- shell UX rough edges around `run ... -- ...`
- platform-specific permission semantics
