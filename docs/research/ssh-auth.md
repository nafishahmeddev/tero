# SSH sign-in methods: OpenSSH, russh, Tero

What each sign-in method needs, who supports it, and what Tero does about
it. Sources: OpenSSH manuals (ssh(1), ssh_config(5),
ssh-keygen(1)), and the russh 0.66.2 / ssh-key 0.7.0 source in the cargo
registry (function names below are from there).

Legend: ✓ supported, ✗ not supported, ~ partly (see note), — not
applicable.

| Method | OpenSSH | russh 0.66 | Tero now | Tero plan |
|---|---|---|---|---|
| Password | ✓ | ✓ `authenticate_password` | ✓ keychain-saved | — |
| Ed25519 key | ✓ | ✓ | ✓ | — |
| ECDSA P-256/384/521 | ✓ | ✓ feature `key-ecdsa` | ✓ | — |
| RSA, SHA-2 256/512 | ✓ (ssh-rsa SHA-1 off by default) | ✓ `best_supported_rsa_hash` picks SHA-2 | ✓ | keep SHA-1 off unless the server offers nothing else |
| Encrypted OpenSSH key | ✓ | ✓ `key-encryption` (bcrypt-pbkdf) | ✓ inline passphrase card | — |
| PKCS#8 (encrypted) | ✓ | ✓ `pkcs8/encryption` | ✓ (same loader) | — |
| PuTTY .ppk | ✗ | ✓ `ssh-key/ppk` | ✗ not offered in UI | accept .ppk in "New key" |
| OpenSSH user certificate | ✓ `-cert.pub` beside the key | ✓ `authenticate_openssh_cert` | ✗ | pair `<key>-cert.pub` automatically; show principals and validity |
| FIDO2 sk keys (sk-ssh-ed25519, sk-ecdsa) | ✓ via libfido2 | key types ✓ (ssh-key `sk`), no CTAP | through an agent only | sign through ssh-agent (OpenSSH agent with sk keys, Secretive); direct CTAP needs a new crate (see below, ask first) |
| SSH agent (system) | ✓ `SSH_AUTH_SOCK` | ✓ `AgentClient::connect_env` | ✓ | — |
| 1Password / Secretive / Bitwarden agents | ✓ `IdentityAgent` | ✓ `connect_uds(path)` | ✗ only `SSH_AUTH_SOCK` | per-host or app-wide agent socket path, detect the known ones |
| Windows OpenSSH agent / Pageant | ✓ | ✓ `connect_named_pipe`, `connect_pageant` | ✗ | use them on Windows |
| Agent forwarding | ✓ `-A` | ✓ `Channel::agent_forward`, `server_channel_open_agent_forward` | ✗ | per-host toggle |
| Keyboard-interactive (OTP, 2FA) | ✓ | ✓ `authenticate_keyboard_interactive_start/respond` | ✗ | inline prompt card, one field per prompt, echo flag respected |
| Multi-factor (publickey then OTP) | ✓ `AuthenticationMethods` | ✓ `AuthResult::Failure { partial_success, remaining_methods }` | ✗ (first failure ends) | follow `remaining_methods` after a partial success |
| PKCS#11 smartcard, YubiKey PIV | ✓ `PKCS11Provider` | agent only (`add_smartcard_key`) | ✗ | through the agent; direct needs `cryptoki` (native lib at run time), ask first |
| GSSAPI / Kerberos | ✓ | ✓ `authenticate_gssapi_with_mic` + own authenticator | ✗ | later: needs a GSS library binding |
| Host-based | ✓ | ✗ client side | ✗ | not planned (server admins' feature) |
| Credentials per jump hop | ✓ | — | ✓ each hop signs in with its own host's method | — |
| Generate key in app | ✓ ssh-keygen | ✓ `PrivateKey::random` (ssh-key) | ✗ | "Generate key": Ed25519 (default), ECDSA P-256, RSA 4096; optional passphrase |
| Export public key / copy to server | ✓ ssh-copy-id | — (an SFTP/exec job) | ✗ | "Copy public key" and "Export to host" (exec over a connection) |

## Crate options for the native-device parts (not added)

Adding any of these needs the maintainer's yes first (native library or more than
~300 KB):

- **Direct FIDO2 (CTAP2 over USB HID)**: `ctap-hid-fido2` (pure Rust over
  `hidapi`, which links IOKit/hidraw/hid.dll; several hundred KB with its
  crypto), or `authenticator` (Mozilla, larger). Either brings `hidapi`'s C
  code. Until then, security keys work through an agent that holds them
  (OpenSSH's own agent after `ssh-add -K`, or Secretive on the Mac).
- **PKCS#11**: `cryptoki` (Rust bindings; loads the vendor `.so`/`.dylib`
  at run time, e.g. OpenSC or YubiKey's `libykcs11`). Small crate, but a
  native module the user must install.
- **GSSAPI**: `libgssapi` (links the system Kerberos library). Later.
