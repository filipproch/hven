# Havenv Spec

## Summary

`Havenv` is a small single-user terminal application for storing environment-variable sets locally in encrypted form and running commands with one named set injected into the child process.

Chosen short command: `hven`

Example:

```sh
hven run work npm -- npm install
```

The product is intentionally narrow:

- local-only
- single user
- password-protected
- file-based
- no daemon
- no shell plugin required
- no cloud sync
- no team sharing

The goal is to replace long-lived secrets in `.zshrc` with explicit per-command injection.

## Product Goals

- Keep secrets out of shell startup files.
- Make secret use explicit at execution time.
- Be reliable enough for daily use.
- Keep implementation and maintenance burden low.
- Favor boring, inspectable storage and process behavior over clever integrations.

## Non-Goals

- Multi-user support
- Remote sync or backup
- Secret rotation workflows
- Secret templating
- Full `.env` file manager
- Shell-wide session export
- Background agent
- OS keychain integration in v1
- Secret sharing across machines

## Recommended Name

Product name: `Havenv`

Reasoning:

- reads as "haven for env vars"
- easy to remember
- specific enough to describe the purpose
- not as generic as `envgate`

Recommended command: `hven`

Reasoning:

- short
- mnemonic
- locally unused in the checked shell
- no exact crate match found in quick `cargo search`

This is still only a best-effort availability check, not a guarantee across all package ecosystems.

Fallback names:

- `Envlock` / `envlock`
- `Hushenv` / `hushenv`
- `Seedgate` / `seedgate`

## Fixed v1 Decisions

These are explicitly decided for v1 and should not be reopened during initial implementation:

- prompt for the password on every decrypting operation
- `run` inherits the current process environment and overlays the selected secret environment on top
- selected secret variables overwrite same-named inherited variables
- no `.env` import/export support

## Core UX

### Main Use Cases

1. Create a named environment.
2. Add, replace, remove, and inspect variables in that environment.
3. Run a command with that environment injected.
4. List and delete environments.

### Example Flow

```sh
hven init
hven env create work
hven set work OPENAI_API_KEY
hven set work DATABASE_URL
hven list work
hven run work npm -- npm install
```

### Command Model

```text
hven init
hven env list
hven env create <name>
hven env delete <name>
hven env rename <old> <new>

hven list <env>
hven show <env> [--reveal]
hven set <env> <key> [--value <value>]
hven unset <env> <key>
hven run <env> <program> -- [args...]
```

Notes:

- `set` without `--value` prompts securely for the value.
- `list` shows keys only.
- `show` shows masked values by default.
- `show --reveal` prints plaintext values and should warn on stderr.
- `run` executes the child directly, without invoking a shell unless the user explicitly runs one.

## Architectural Decisions

### 1. Single encrypted store file

Use one encrypted store file under XDG config/data paths instead of one file per environment.

Recommended paths:

- config: `~/.config/hven/config.toml`
- data: `~/.local/share/hven/store.enc`

Why:

- simpler backup story
- fewer atomic write paths
- easier integrity/version management
- easier future migration

Store structure before encryption:

```json
{
  "version": 1,
  "created_at": "2026-04-07T12:00:00Z",
  "updated_at": "2026-04-07T12:15:00Z",
  "environments": {
    "work": {
      "vars": {
        "OPENAI_API_KEY": "sk-...",
        "DATABASE_URL": "postgres://..."
      }
    }
  }
}
```

### 2. Password-derived master key

Use a user password as the only root secret.

Derivation:

- Argon2id
- random 16-byte salt
- calibrated cost with a sensible default profile stored in metadata

Encryption:

- XChaCha20-Poly1305 for authenticated encryption

Why:

- strong modern default
- available in mature Rust crates
- no need to invent envelope schemes for v1

Encrypted file format:

```text
magic + version + kdf params + salt + nonce + ciphertext
```

This should be a compact binary format, not ad hoc text.

### 3. No password cache in v1

`hven` prompts for the password on every operation that needs decryption.

This is a deliberate scope cut and an accepted v1 behavior.

Why:

- avoids daemon/agent complexity
- avoids designing a local unlock-token protocol
- reduces subtle security bugs
- keeps failure modes obvious

Tradeoff:

- more prompts during heavy daily usage

Follow-up path if needed:

- add an optional short-lived local unlock agent in v2

### 4. Direct child-process execution

`hven run` should:

1. decrypt the store
2. build the child environment
3. inherit the current process environment
4. overlay the selected named environment variables, overwriting same-named inherited variables
5. `exec` or spawn the target program directly

Behavior:

- no shell interpretation
- no string command parsing
- no interpolation logic

Why:

- avoids shell quoting bugs
- easier to reason about
- more reliable

### 5. Flat key-value environment model

Each named environment is just a map of `KEY -> VALUE`.

No inheritance, composition, overlays, or profiles in v1.

Why:

- smaller surface area
- fewer surprising precedence rules
- easier mental model

### 6. Full-store rewrite on mutation

Every mutating operation rewrites the entire encrypted store atomically.

Write procedure:

1. decrypt current store
2. apply mutation in memory
3. serialize
4. encrypt
5. write to temp file in same directory
6. fsync temp file
7. rename over original
8. fsync parent directory

Why:

- simplest reliable persistence model
- store size will remain small for one-person usage

### 7. Strict file permissions

On creation:

- data dir: `0700`
- config dir: `0700`
- store file: `0600`
- config file: `0600`

If permissions are broader than expected, warn and refuse by default.

### 8. Process-safe locking

Use an advisory file lock during mutating operations.

Read operations may skip the lock in v1 if they only open the final file after rename, but mutation must lock.

Why:

- prevents concurrent writes from clobbering the store
- avoids needing a database

## Data Model

### Store Metadata

- version
- created_at
- updated_at

### Environment

- name
- vars: map of string to string

Validation:

- environment name: `^[a-zA-Z0-9][a-zA-Z0-9._-]{0,63}$`
- variable key: `^[A-Z_][A-Z0-9_]*$`

Reject invalid names and keys rather than normalizing them.

## CLI Behavior

### `hven init`

- creates config/data directories
- prompts for new password twice
- writes empty encrypted store
- refuses to overwrite unless `--force` is passed

### `hven env create <name>`

- creates an empty environment
- fails if it already exists

### `hven env delete <name>`

- deletes the environment
- requires explicit confirmation unless `--yes`

### `hven env rename <old> <new>`

- renames an environment
- fails if destination exists

### `hven set <env> <key> [--value <value>]`

- if `--value` absent, prompt securely on tty
- upserts the key

### `hven unset <env> <key>`

- removes the key
- fails if key does not exist

### `hven list <env>`

- prints keys only, one per line

### `hven show <env>`

- prints keys with masked values
- masking format should preserve a little shape but not the value, for example `sk-****abcd`

### `hven show <env> --reveal`

- prints plaintext key/value pairs
- emits a warning to stderr
- intended for rare inspection, not piping by default

### `hven run <env> <program> -- [args...]`

- loads the named environment
- merges it over the current process environment
- launches the child
- exits with the child exit code

If `<program>` cannot be found, return a normal command-not-found style error.

## Error Handling

The tool should fail loudly and specifically.

Examples:

- `store not initialized`
- `invalid password or corrupted store`
- `environment 'work' does not exist`
- `key 'OPENAI_API_KEY' does not exist in environment 'work'`
- `refusing to read store with insecure permissions`

Do not silently create missing environments or keys.

## Security Model

### Defends Against

- accidental exposure via shell rc files
- casual filesystem inspection
- lost laptop or copied disk where attacker does not know the password
- accidental secret printing during normal management flows

### Does Not Defend Against

- malware running as the same user
- a compromised shell at the time `hven run` is executed
- secrets visible to child processes you explicitly launch
- secrets visible via process environment inspection on platforms where same-user inspection is allowed
- memory scraping on a live unlocked process

This is a practical secrecy tool, not a hardened secrets platform.

## Reliability Requirements

- zero silent data loss
- atomic writes on every mutation
- schema versioning from day one
- deterministic CLI exit codes
- child exit code passthrough for `run`
- no network dependency

## Implementation Notes for Rust

Recommended crates:

- `clap` for CLI
- `argon2` for password KDF
- `chacha20poly1305` for XChaCha20-Poly1305
- `rand` for salt/nonce generation
- `rpassword` for hidden password input
- `serde` + `serde_json` for plaintext store serialization
- `fs4` or `fd-lock` for file locking
- `thiserror` or `anyhow` for errors
- `zeroize` for sensitive in-memory buffers where practical
- `directories` for XDG paths

Recommended code modules:

- `cli`
- `store`
- `crypto`
- `locking`
- `commands`
- `errors`

Keep the internal structure boring and testable. Avoid traits and abstraction layers unless a concrete need appears.

## Test Plan

### Unit Tests

- name/key validation
- masking logic
- encryption/decryption roundtrip
- wrong-password failure
- store serialization version checks

### Integration Tests

- init -> create env -> set -> run
- overwrite existing key
- unset missing key
- atomic rewrite behavior
- concurrent mutation lock behavior
- child exit code passthrough

### Manual Tests

- run with `npm`, `cargo`, and a shell command
- interrupted mutation does not corrupt previous store
- file permissions are enforced correctly

## Scope Cuts Kept Out of v1

- import/export `.env` files
- editing values in `$EDITOR`
- partial environment overlays
- session unlock caching
- shell completions
- clipboard integration
- secret metadata
- audit logs

These are all plausible later additions, but each adds maintenance cost or failure modes.
