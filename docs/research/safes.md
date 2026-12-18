# Safes

What the user saves (hosts with their port forwards, keys, snippets)
lives in **safes**: "Personal safe", "Work safe". Each is its own
encrypted file, so one can sit in a synced folder or a git repository and
be shared, while another stays on this computer.

Code: `tero-core/src/safe/` (`mod.rs` contents, `sealed.rs` file format,
`keys.rs` key storage, `shelf.rs` the list and every operation),
`tero-core/src/home.rs` (Tero's folder), `tero-app/src/app/safes.rs`
(the app side), `tero-app/src/screen/safes.rs` (drawing).

## The file

```json
{ "format": "tero-safe", "version": 1, "id": "…", "name": "Work",
  "nonce": "…", "data": "…",
  "password": { "salt": "…", "m_cost": 19456, "t_cost": 2, "p_cost": 1,
                "nonce": "…", "key": "…" } }
```

- `data` is the contents as JSON, sealed with AES-256-GCM under the safe's
  key (32 random bytes). A fresh random nonce every save. The safe's id is
  the associated data, so contents cannot be passed off under another
  safe's id.
- The name stays readable, so a locked safe can be listed.
- `password` (optional) is the safe's key sealed under a key stretched
  from the password with Argon2id (19 MiB, 2 passes, the crate's
  recommended cost). Only then does the file alone open on another
  computer.
- Files are written through a temp file and a rename (never half
  written), private to the user on Unix.
- A file from a newer Tero (higher `version`) is refused, not misread.

Crates: `aes-gcm`, `argon2`, `sha2`, `base64`, `getrandom`, all pure Rust
and already in the dependency tree through russh. No new downloads.

## Keys

- On the user's own computer each safe's key is in the system keychain,
  account `safe:<id>` of service `dev.tero.ssh` (the same service as saved
  passwords). Safes open without a password.
- A profile (`TERO_HOME`) keeps its keys in its own `keys.json`, so demos
  and tests never touch the keychain. A profile is not where real hosts
  live.
- A safe opened with its password can be remembered: its key is then
  saved like any other, and the password is not asked again here.
- Tero cannot recover a forgotten password; the password form says so.

## The list (shelf)

`settings.json` holds `shelf`: every safe this computer knows (id, name,
file, last opened) and the one in use. Files Tero makes go in
`<Tero folder>/safes/<name>.safe` and are stored relative to it; files
opened from elsewhere are stored by absolute path and stay where they
are.

- **New safe**: a name; an empty safe opens.
- **Open safe from file**: a path; a safe made elsewhere asks for its
  password once.
- **Rename**: the list and the file's name field.
- **Set / change / remove password**: only on the open safe (its key
  seals the password).
- **Remove from list**: a file Tero made moves to `safes/removed/` (its
  key is kept); a file from elsewhere is left where it is. Nothing is
  deleted. The last safe cannot be removed.
- **Move a host to another safe** (host menu, "Move to Work"): it is
  saved there first (its key goes along; a jump host left behind is
  dropped from the copy), then taken out of this safe.

## Two writers

- While a safe is open, Tero holds an OS lock on `<file>.lock`. A second
  Tero shows "Another Tero window has this safe open" with Try again.
- Tero remembers each file's size, time and SHA-256 when it reads or
  writes it, and checks every 2 s. Tero saves every change as it is made,
  so a change made elsewhere (a sync, a pull) is simply shown, with a
  toast.
- If a save finds the file changed since it was read, nothing is written:
  the user picks "Use the saved one" or "Keep mine".
- Lock files are left beside the safe (removing them on close would race
  a second Tero). Add `*.safe.lock` to `.gitignore` when sharing through
  git.

## Sessions across a switch

Switching safes never closes sessions. The hosts of open sessions (with
their jump hosts and keys) are kept in memory (`away`) and looked up
through `safe::Lookup`, so a session keeps its name, look, reconnect and
SFTP after the switch.

## Migration from before safes

The hosts used to live in a plain `vault.json`. On the first start with
no safes, its contents become the "Personal" safe; the new file is read
back and compared, then the plain file is erased (overwritten with
zeros, flushed, deleted). A toast says so. Version 0.1.0 kept the plain
file as `vault.json.migrated`; on start, once a safe file exists, such
copies are erased the same way. On an SSD or a copy-on-write file system
the old blocks may survive until the drive reuses them. The old
`TERO_VAULT` variable is still read, as `TERO_SAFE` is.

## Planned

- **Back up safe** and **Restore safe**: a copy of the sealed file with
  its password, from the switcher's list.
- A colour per safe on its tile, to tell them apart at a glance.
