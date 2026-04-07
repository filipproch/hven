---
id: tsm-s9ag
status: closed
deps: [tsm-21kl]
links: []
created: 2026-04-07T09:08:49Z
type: task
priority: 0
parent: tsm-8ulc
---
# Implement encrypted store and crypto

Implement the versioned plaintext store schema, binary encrypted file format, Argon2id key derivation, and XChaCha20-Poly1305 encryption/decryption.

## Acceptance Criteria

Store can be serialized, encrypted, decrypted, and validated; wrong password fails cleanly; version metadata is present.

