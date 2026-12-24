# KeyMemo Cryptographic & Storage Specification (v2)

KeyMemo is designed around a single security invariant:

> **Silent background recording never needs the user's passphrase or private key; reading, searching, or exporting history always requires the user's passphrase, and migrating machines never requires managing separate `.key` files.**

---

## 1. Primitives

| Role | Algorithm | Implementation |
| --- | --- | --- |
| Password KDF | **Argon2id** (`m = 64 MiB`, `t = 3`, `p = 1`, 16-byte random salt) | `argon2` crate |
| Asymmetric Key Agreement | **X25519** (Curve25519 ECDH) | `x25519-dalek` |
| Subkey Derivation | **HKDF-SHA256** | `hkdf` + `sha2` |
| Authenticated Encryption | **XChaCha20-Poly1305** (192-bit random nonce) | `chacha20poly1305` |
| Memory Hygiene | `Zeroizing<T>` / `Zeroize` on secret key & unlocked RAM cache | `zeroize` |

---

## 2. Vault Metadata (`vault/vault.meta`)

When initializing a vault with a user passphrase:

1. Generate a fresh 32-byte X25519 static secret key `sk` and derive public key `pk = X25519(sk, G)`.
2. Generate a random 16-byte Argon2id salt and derive a 32-byte key-encryption key `kek = Argon2id(passphrase, salt, m=65536, t=3, p=1)`.
3. Encrypt `sk` with XChaCha20-Poly1305:
   - Nonce: random 24 bytes
   - AAD: `"keymemo:wrap-sk:v2:" || pk`
   - Ciphertext: `wrapped_sk` (32 bytes + 16-byte Poly1305 tag)
4. Atomically write `vault.meta` (JSON with `version: 2`, `public_key_b64`, `kdf`, `wrap_nonce_b64`, `wrapped_secret_key_b64`, timestamps) with `0600` file permissions on Unix.

### Password Changes & Machine Migration

- **Changing passphrase** unwraps `sk` with the old passphrase and re-wraps the *same* 32-byte `sk` under a new random salt & nonce. No historical `.kmv2` ciphertext needs to be re-encrypted.
- **Migrating machines** only requires copying or syncing the `vault/` directory (e.g., via iCloud Drive, Syncthing, Dropbox, or Git) and entering the same passphrase.

---

## 3. Envelope Encryption for Records (`vault/YYYY-MM-DD.<device_id>.kmv2`)

Background capture loads **only `pk`** from `vault.meta` (`VaultWriter`).

For every flushed entry (or logical delete control record):

1. Generate a fresh ephemeral X25519 keypair `(eph_sk, eph_pk)`.
2. Compute shared secret `ss = X25519(eph_sk, pk)`.
3. Derive a 32-byte symmetric record key via HKDF-SHA256:
   - `ikm = ss`
   - `salt = eph_pk || pk`
   - `info = "keymemo:v2:entry"`
4. Encrypt the JSON plaintext with XChaCha20-Poly1305:
   - Nonce: random 24 bytes
   - AAD: `"keymemo:v2:entry:" || day_key` (or `"keymemo:v2:digest:" || period` for digest records)
5. Format as one line:
   ```text
   v2:<base64(eph_pk || nonce || ciphertext)>
   ```
6. Append to `vault/YYYY-MM-DD.<device_id>.kmv2` (or `vault/digests/<period>.<device_id>.kmv2` for periodic digests) while holding an OS-level exclusive file lock (`File::lock()` / `File::unlock()`), preventing interleaved writes from concurrent processes.

> **Backward compatibility**: Readers scan both legacy `YYYY-MM-DD.kmv2` files and all `YYYY-MM-DD.<device_id>.kmv2` device shards for a given day, merge them, deduplicate by entry UUID, and sort chronologically.

### Periodic Digests (`vault/digests/<period>.<device_id>.kmv2`)

Daily, weekly, monthly, and yearly digests (`day`, `week`, `month`, `year`) reuse the exact same public-key envelope encryption under `vault/digests/`:

- **Public-key writes**: Saving a digest via `keymemo digest save` requires only `pk` from `vault.meta` (no passphrase required) and never touches raw daily entry shards.
- **Versioned append-only updates**: Saving an updated digest for the same `(period, period_key)` appends a new encrypted record; readers keep the newest `updated_at` version across all device shards.
- **Logical deletes**: Deleting a digest appends an encrypted `DigestControlRecord::DigestTombstone { period, period_key, deleted_at }` without affecting raw daily entries.
- **Memory & WebView hygiene**: Decrypted digest titles, bodies, and tags cached in `UnlockedSession` are explicitly zeroized on lock/close/sleep, and desktop rendering uses a zero-HTML-passthrough Markdown renderer to prevent stored XSS.

---

## 4. Multi-Device Sync & Tombstone Deletes

Because each machine writes exclusively to its own shard (`YYYY-MM-DD.<device_id>.kmv2`, where `device_id` is an anonymous 8-hex local identifier stored in `config.json`), two machines writing on the same day never produce file-sync conflicts.

Deletions are also append-only and conflict-free:

- **Single-entry delete**: Appends an encrypted `VaultControlRecord::Tombstone { target_id, deleted_at }` to the current device's shard.
- **Day delete**: Appends an encrypted `VaultControlRecord::DayTombstone { day_key, deleted_at }` to the current device's shard, hiding all entries with `timestamp <= deleted_at` while allowing future entries written later that day to appear normally.
- Active files are never rewritten or truncated during deletion, avoiding writer/reader races and preserving any unreadable ciphertext lines from other keys or partial syncs.

---

## 5. Runtime Security Boundaries

1. **Zero-password background capture**: While locked, the desktop process holds only `pk` and cannot decrypt its own files.
2. **Automatic locking & memory zeroization**: Closing the window, clicking Lock, hitting the idle timeout, or macOS screen lock / sleep (`com.apple.screenIsLocked`, `NSWorkspaceWillSleepNotification`) drops `UnlockedSession`, zeroizing both the 32-byte `sk` and every cached plaintext entry in RAM.
3. **Self-app & password field exclusion**:
   - KeyMemo unconditionally skips keystrokes while its own window is frontmost (`dev.keymemo.desktop`, `KeyMemo`), even if removed from user settings.
   - macOS capture skips events when `IsSecureEventInputEnabled()` is active **and** checks the focused Accessibility element's `AXSubrole == AXSecureTextField` as a fallback for apps that do not enable Secure Event Input.
   - Common password managers (1Password, Bitwarden, KeePassXC, Apple Passwords, Keychain Access) are excluded by default.
   - Clipboard paste contents are **not** recorded by default (only `[⌘V]` marker unless explicitly opted in).
