# Havenv

`Havenv` is a local Rust CLI for storing named environment-variable sets in one encrypted file and running commands with a selected set overlaid onto the current environment.

The installed command is `hven`.

## Installation

Build and install into a user-writable bin directory:

```sh
./install.sh
```

By default this installs to `/usr/local/bin/hven`.

Run the script directly as your normal user. Do not run `sudo ./install.sh`.

If `/usr/local/bin` needs elevated privileges, the script will invoke `sudo` internally for the final directory creation or install step.

If `/usr/local/bin` is not already on your `PATH`, add it in your shell config:

```sh
export PATH="/usr/local/bin:$PATH"
```

You can also install somewhere else:

```sh
PREFIX="$HOME/bin" ./install.sh
```

## Status

This is a v1 local-only tool:

- single-user
- password prompt on every decrypting operation
- one encrypted store file
- direct child-process execution, no shell wrapping unless you invoke a shell yourself

## Commands

```text
hven init [--force]
hven unlock <env> [--ttl <duration>]
hven lock <env>
hven lock --all
hven status
hven env list
hven env create <name>
hven env delete <name> [--yes]
hven env rename <old> <new>

hven list <env>
hven show <env> [--reveal]
hven set <env> <key> [--value <value>]
hven unset <env> <key>
hven run <env> <program> -- [args...]
```

## Example

```sh
hven init
hven env create work
hven set work OPENAI_API_KEY
hven set work DATABASE_URL --value postgres://localhost/app
hven unlock work --ttl 15m
hven list work
hven show work
hven run work env -- printenv OPENAI_API_KEY
hven lock work
```

## Agent Delegation

`unlock` is designed for short-lived delegated workflows where an AI agent or other local automation needs to call `hven run` repeatedly without stopping for a password prompt each time.

Typical flow:

```sh
hven unlock work --ttl 15m
codex
```

While the unlock is active, the agent can use commands such as:

```sh
hven run work cargo test
hven run work npm -- npm publish
```

Important constraints:

- `unlock` only affects `hven run`.
- commands such as `show`, `set`, `unset`, `env create`, and `env delete` still prompt for the password.
- unlocks are stored only in the local same-user agent process memory.
- unlocks expire on TTL, can be revoked with `hven lock`, and are invalidated if the encrypted store changes.
- if you want to confirm what is currently available to delegated tooling, use `hven status`.

## Behavior Notes

- `set` prompts securely for a value if `--value` is omitted.
- `show` masks values by default.
- `show --reveal` prints plaintext values and warns on stderr.
- `run` inherits the current environment and overwrites same-named variables with the selected secret values.
- `run` returns the child exit code directly.
- `unlock` only affects `run`. All other commands still prompt for the password.
- `status` reports whether the local unlock agent is running and which environments are currently unlocked for `run`.
- unlocks are memory-only, expire automatically, and are scoped to the selected store path.
- if the encrypted store changes after an unlock, that unlock is invalidated and `run` falls back to the normal password path.

## Storage

- config path: XDG config dir under `hven/`
- data path: XDG data dir under `hven/`
- store file: `store.enc`
- lock file: `store.lock`

The plaintext store is serialized JSON before encryption. The encrypted file format is a compact binary blob using:

- Argon2id for password-based key derivation
- XChaCha20-Poly1305 for authenticated encryption

## Security Caveats

- This keeps secrets out of shell startup files and protects the store at rest with a password.
- It does not protect against malware running as your user, a compromised shell session, or secrets exposed by processes you explicitly launch.
- `show --reveal` prints plaintext secrets.
- Child processes started with `run` can access the injected values.
- `unlock` keeps selected env values in a same-user local agent process memory until TTL expiry, explicit lock, or agent exit.
- unlocked state is not persisted across reboot, logout, or agent shutdown.

## Development

```sh
cargo test
cargo run --bin hven -- --help
```
