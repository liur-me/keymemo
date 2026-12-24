<div align="center">

# KeyMemo

**Local-first, passphrase-encrypted personal typing archive.**  
Unobtrusive background recording without screen capture, OCR, or cloud servers.

**English** · [简体中文](README.zh-CN.md)

[![CI](https://github.com/liur-me/keymemo/actions/workflows/ci.yml/badge.svg)](https://github.com/liur-me/keymemo/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/Rust-2021-orange.svg)](https://www.rust-lang.org/)
[![Tauri v2](https://img.shields.io/badge/Tauri-v2-24C8DB.svg)](https://v2.tauri.app/)

</div>

---

## Why KeyMemo?

We write thousands of words every day across chat apps, notes, browsers, emails, and editors—and most of those thoughts vanish into scattered silos.

KeyMemo quietly preserves **your own typed text** in a local, end-to-end encrypted vault so you can revisit your day, search past thoughts, or export clean Markdown/JSONL to your own AI assistant—**without** changing your input method, **without** taking screenshots or running OCR, and **without** uploading a single byte to the cloud.

## Highlights

- **Zero-Password Background Recording**  
  Set a master passphrase once (any non-empty string). KeyMemo generates an X25519 keypair and stores only the encrypted private key in `vault/vault.meta`. At login, the background daemon loads **only the public key** (`VaultWriter`)—it can seal new entries silently, yet cannot decrypt a single historical record while locked.
- **Passphrase-Gated Reading & Zeroized RAM**  
  Opening your timeline, searching, or exporting derives a key via **Argon2id** to unwrap the private key in RAM and build a sub-millisecond in-memory index. Closing the window, hitting the idle timeout, or locking/sleeping your Mac immediately wipes both the secret key and cached plaintext from memory (`zeroize`).
- **Zero Key Files & Conflict-Free Multi-Device Sync**  
  Migrating to a new machine requires only copying or syncing your `vault/` folder (iCloud Drive, Syncthing, Dropbox, etc.) and entering the same passphrase. Each device writes exclusively to its own shard (`YYYY-MM-DD.<device_id>.kmv2`) under OS file locks, and deletions append encrypted **Tombstones**—eliminating sync conflicts and write/delete races.
- **Instant Passphrase Rotation**  
  Changing your master passphrase re-wraps only the 32-byte private key in `vault.meta` in milliseconds—no historical ciphertext needs to be re-encrypted.
- **IME-Friendly, Zero Screenshots, Zero OCR**  
  On macOS, KeyMemo combines a read-only `CGEventTap` with a pluggable Accessibility candidate-bar adapter (`ImeCandidateAdapter` + `AXObserver`) to fuse mixed Chinese–English typing accurately while keeping your existing IME (such as WeType) untouched.
- **Hardened Privacy Boundaries by Default**
  - Unconditionally skips KeyMemo's own windows (even if cleared from user settings).
  - Skips OS secure input (`IsSecureEventInputEnabled`) **plus** an `AXSecureTextField` fallback check.
  - Excludes major password managers (1Password, Bitwarden, KeePassXC, Apple Passwords, Keychain Access) out of the box.
  - Never records clipboard paste contents unless explicitly opted in (logs `[⌘V]` marker only).
- **Native CLI & Read-Only MCP Server**  
  Query, search, and export your encrypted archive from the terminal (`keymemo`), or connect Claude Desktop / Cursor / any MCP-compatible AI client via the built-in read-only stdio MCP server (`keymemo mcp`).

## Security Architecture

```text
  ┌─────────────────────────────────────────────────────────────────────┐
  │  Background Capture (LOCKED — holds X25519 Public Key ONLY)         │
  │                                                                     │
  │  CGEventTap + ImeCandidateAdapter ──► Ephemeral X25519 + HKDF-SHA256│
  │  (skips self / password fields /       ──► XChaCha20-Poly1305       │
  │   password managers)                   ──► vault/YYYY-MM-DD.<id>.kmv2
  └─────────────────────────────────────────────────────────────────────┘

  ┌─────────────────────────────────────────────────────────────────────┐
  │  Interactive Read / Search / Export / MCP (UNLOCKED in RAM)         │
  │                                                                     │
  │  Passphrase ──► Argon2id ──► Unwrap X25519 Secret Key (vault.meta)  │
  │             ──► Decrypt Shards + Apply Tombstones ──► RAM Index     │
  │  Window Close / Idle / Screen Lock / Sleep ──► Zeroize & Drop RAM   │
  └─────────────────────────────────────────────────────────────────────┘
```

For the full cryptographic specification, AAD bindings, shard format, and threat model, see [`docs/CRYPTO.md`](docs/CRYPTO.md).

## Platform Support

| Platform | Encrypted Vault / UI / Search / CLI / MCP | Background Input Capture |
| --- | --- | --- |
| **macOS** (13+) | Full support | Implemented (`CGEventTap` + `AXObserver` + `ImeCandidateAdapter`) |
| **Windows** | Full support | Adapter scaffold ready (`crates/keymemo-core/src/capture/windows.rs`) |
| **Linux** | Full support | Adapter scaffold ready (`crates/keymemo-core/src/capture/linux.rs`) |
| **Android** (AOSP, no GMS) | `keymemo-core` ready | Deferred — technically feasible via public `AccessibilityService` (sideload-only; see [`docs/MOBILE_FEASIBILITY.md`](docs/MOBILE_FEASIBILITY.md)) |
| **iOS / HarmonyOS NEXT** | `keymemo-core` ready | Not viable without replacing your IME or violating zero-OCR / no-debug-bridge principles (see [`docs/MOBILE_FEASIBILITY.md`](docs/MOBILE_FEASIBILITY.md)) |

## Repository Layout

| Path | Description |
| --- | --- |
| `crates/keymemo-core` | Cross-platform Rust core: Argon2id/X25519/XChaCha20-Poly1305 sharded vault, tombstone deletes, input fusion state machine, pure-Rust polyphonic pinyin matcher, pluggable `ImeCandidateAdapter`, and `CaptureBackend` trait |
| `crates/keymemo-cli` | Standalone `keymemo` CLI and read-only stdio MCP server (`keymemo mcp`) |
| `apps/desktop` | Tauri v2 desktop app (single-instance guard, system tray, launch at login, sleep/screen-lock auto-lock, Warm Paper & Dusk Blue editorial journal UI) |
| `docs/CRYPTO.md` | Cryptographic protocol, storage layout, and security boundaries |
| `docs/MOBILE_FEASIBILITY.md` | Research conclusion on Android, iOS, and HarmonyOS NEXT platform constraints ([简体中文](docs/MOBILE_FEASIBILITY.zh-CN.md)) |
| `scripts/build-macos.sh` | Open-source-friendly macOS build & local code-signing helper |

## Building from Source

### Prerequisites

- Rust toolchain (stable)
- Node.js 22+ and `pnpm` 10+
- On macOS: Xcode Command Line Tools

### Test & Build

```bash
# Run the full Rust workspace test suite
cargo test --workspace

# Build the standalone CLI (includes read-only MCP server)
cargo build --release -p keymemo-cli

# Build the macOS desktop app
./scripts/build-macos.sh

# Or build cross-platform Tauri bundles manually
cd apps/desktop
pnpm install
pnpm tauri build
```

> **macOS Privacy Permissions (TCC) Tip:**  
> Ad-hoc signed rebuilds change the binary's CDHash, causing macOS to require re-granting Accessibility / Input Monitoring permissions after every build. To keep permissions persistent across local rebuilds, create a local self-signed Code Signing certificate named `KeyMemo Local Dev` in Keychain Access—`./scripts/build-macos.sh` automatically detects and uses it, and cleanly falls back to ad-hoc signing (`-`) when absent.

## CLI & AI (MCP) Integration

### CLI Examples

```bash
# Inspect vault status (no passphrase required)
keymemo status

# Read today's entries as Markdown (prompts securely on TTY)
keymemo show

# Full-text search and emit JSONL for scripts or AI pipelines
keymemo search "architecture" --jsonl

# Export a specific day to Markdown or JSONL
keymemo export --day 2026-12-23 --format markdown
```

### Read-Only MCP Server

`keymemo mcp` exposes four strictly read-only MCP tools over stdio JSON-RPC 2.0:

- `list_days` — List recorded days with entry counts, character counts, and active apps
- `read_day` — Read a specific day as Markdown or JSONL (optionally including pre-edit raw keystrokes)
- `search_entries` — Full-text cross-day search with optional app filtering
- `stats` — Overall archive statistics

Example configuration for Claude Desktop / Cursor / MCP clients:

```json
{
  "mcpServers": {
    "keymemo": {
      "command": "keymemo",
      "args": ["mcp"],
      "env": {
        "KEYMEMO_PASSPHRASE": "your-vault-passphrase"
      }
    }
  }
}
```

## Contributing

Contributions are very welcome! High-impact areas include:

- **IME Adapters**: Implementing `ImeCandidateAdapter` for Apple Pinyin, Squirrel/Rime, Sogou, or Japanese/Korean IMEs.
- **Windows & Linux Capture**: Implementing `CaptureBackend` in `crates/keymemo-core/src/capture/{windows,linux}.rs`.
- **Security Reviews**: Auditing [`docs/CRYPTO.md`](docs/CRYPTO.md) and `crates/keymemo-core/src/crypto.rs`.

## License

Licensed under the [MIT License](LICENSE).
