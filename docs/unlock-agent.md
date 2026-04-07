# Unlock Agent Mini-Spec

## Goal

Add an optional local unlock flow that lets `hven run` skip the password prompt for selected environments after an explicit unlock step.

This is a v2-style feature layered on top of the current v1 design.

## Why This Needs an Agent

The current store is one encrypted file containing all environments. Because of that:

- there is no cryptographic way to unlock only one environment on disk
- skipping future password prompts requires some decrypted secret to remain available in memory
- a one-shot CLI process cannot provide that across later commands

The clean fit is a same-user local agent that holds unlock state in memory only.

## Non-Goals

- no plaintext temp files
- no password cache on disk
- no env-var based bypass
- no remote access
- no multi-user support
- no attempt to make per-environment unlock cryptographically isolated while the store remains a single encrypted blob

## Proposed Commands

```text
hven unlock <env> [--ttl <duration>]
hven lock <env>
hven lock --all
hven status
```

## Proposed Behavior

### `hven unlock <env> [--ttl <duration>]`

- prompts for the password
- decrypts the store via the local agent
- verifies the named environment exists
- records that the environment is unlocked in agent memory for `run`
- default TTL should be short, recommended `15m`
- explicit `--ttl` can override the default

### `hven lock <env>`

- removes that environment from the agent unlock set

### `hven lock --all`

- clears all unlock state from the agent

### `hven status`

- shows whether the agent is running
- shows currently unlocked environments
- shows remaining TTL if present
- must not print secret values

## Scope of Unlock

Recommended policy:

- unlocked environments may skip the password only for `run` on that specific environment
- all other commands still require the normal password flow

Reason:

- this keeps the agent scope narrow
- it avoids turning unlock into general management access
- it avoids write-through and cache-invalidation complexity for mutating commands

## Security Model

### Stored In Agent Memory

One of these approaches is acceptable:

1. derived encryption key plus decrypted store cache
2. password-derived key only, decrypting the store on each request
3. decrypted store only

Recommended approach:

- keep only unlocked environment values needed for `run` in memory
- also track unlocked environment names, TTLs, and store file metadata seen at unlock time
- on each `run`, compare current store metadata to the unlock snapshot and invalidate the unlock entry if the store changed

Reason:

- keeps cached secret scope as small as possible
- avoids repeated decrypt work while unlocked
- keeps everything memory-only

### Local IPC

- use a Unix domain socket in the user runtime directory when available
- fall back to the XDG data directory only if necessary
- restrict socket permissions to same-user access

Suggested path:

- `$XDG_RUNTIME_DIR/hven/agent.sock` if available
- else `~/.local/share/hven/agent.sock`

### Lifetime

- unlock state is lost on reboot, logout, or agent exit
- TTL expiry removes unlock state automatically
- `lock --all` should also support agent shutdown as a later refinement

## Agent Protocol

Keep it minimal and local.

Suggested requests:

- `unlock { env, password, ttl }`
- `lock_env { env }`
- `lock_all`
- `status`
- `get_env_for_run { env }`

Suggested responses:

- success/failure with explicit error messages
- environment variable map for `get_env_for_run`
- status payload with unlocked envs and expirations

JSON over Unix socket is sufficient for the first version.

## CLI Integration

Command flow for `run`:

1. try agent lookup for the target environment
2. if unlocked and the store metadata still matches, use agent-provided vars without prompting
3. if not unlocked, expired, or invalidated, fall back to the current password prompt and direct store load

All non-`run` commands:

- ignore agent unlock state and keep current password-prompt behavior

## Failure Modes

Required explicit errors:

- `unlock agent unavailable`
- `environment 'work' does not exist`
- `environment 'work' is not unlocked`
- `unlock expired for environment 'work'`
- `unlock invalidated for environment 'work' because the store changed`
- `failed to connect to unlock agent`

## Implementation Notes

- add an `agent` module for server/client IPC and in-memory run-unlock state
- preserve the existing encrypted file format and persistence path
- avoid introducing a daemon requirement for normal v1 usage; the agent should start lazily on first `unlock`

## Recommended Ticket Breakdown

1. Add unlock-agent design and IPC/state scaffolding
2. Implement agent lifecycle, Unix-socket transport, and in-memory TTL unlock state for `run`
3. Add `unlock`, `lock`, and `status` CLI commands
4. Integrate unlocked env resolution into `run` only
5. Add tests and docs for unlock/lock flows, expiry, invalidation, and agent failure cases

## Open Questions Resolved For Proposed Implementation

- unlock is environment-scoped, not store-wide
- unlock applies only to `run`
- unlock state is memory-only and never persisted
- unlock should expire automatically with a short default TTL
- reboot/logout/agent exit clears unlock state
- a local background agent is acceptable for this feature
