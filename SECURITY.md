# Security

## Reporting a vulnerability

Please do not open a public issue for a security problem. Report it
privately through GitHub instead:

1. Go to the repository's **Security** tab.
2. Choose **Report a vulnerability**. This opens a private security advisory.

Include what is affected, the steps to reproduce it, and the impact as
you see it. You will get a reply within a week. A fix and an advisory
will follow as soon as the issue is confirmed.

## Supported versions

Tero is in early development. Security fixes go into the latest
release only.

## How Tero protects your data

### Safes

Hosts, keys and snippets are stored in **safes**. Each safe is its own
file in `safes/` inside Tero's folder.

- **Encryption:** the contents are sealed with AES-256-GCM under the
  safe's own random 256-bit key, with a new random nonce on every save.
  The safe's id is bound to the contents as associated data, so the
  contents of one safe cannot be passed off as another's.
- **Visible:** only the safe's name, so a locked safe can be listed.
- **Key:** kept in the system keychain on your computer (macOS
  Keychain, Windows Credential Manager, or Secret Service on Linux), so
  the safe opens without a password there.
- **Password (optional):**
  - The key is also sealed under a key derived from your password with
    Argon2id (19 MiB of memory, 2 passes), so the file alone opens on
    another computer.
  - A password must be at least 12 characters.
  - Tero cannot recover a forgotten password.
- **Writing:** files go through a temporary file and a rename, so they
  are never half written. On Unix they are readable by you only.
- **Never kept:** Tero never logs a password, and never keeps one in
  memory after sealing.

The full design is in [docs/research/safes.md](docs/research/safes.md).

### SSH

- Tero uses [russh](https://github.com/Eugeny/russh) with the `ring`
  crypto backend. It links no OpenSSL.
- **New servers:** Tero shows the fingerprint of an unknown host key and
  asks before trusting it. It keeps its own `known_hosts` and also reads
  OpenSSH's.
- **Changed keys:** a changed key comes with a warning, and Tero trusts it only if you accept it.
- **Saved secrets:** passwords and key passphrases are saved in the
  system keychain, never in plain files.

### What is not encrypted

- `settings.json`: preferences and the list of safes (names and file paths).
- `history.json`: the connection log (host label, user, address and times). It holds no passwords or keys.
- `known_hosts`: server addresses and their public keys, as in OpenSSH.

### What Tero does not protect against

- Malware running as your user. It can read the keychain entries Tero
  can read.
- Someone who can unlock your computer's account, while the safe's key
  is in its keychain.
- A weak safe password on a file someone else has a copy of.
