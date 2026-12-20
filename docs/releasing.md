# Releasing

## Cut a release

1. Set the new version in `Cargo.toml` (`[workspace.package] version`).
2. In `CHANGELOG.md`, move the "Unreleased" entries under the new version and give it a date.
3. Commit, then tag and push:

   ```sh
   git tag v0.1.0
   git push origin main v0.1.0
   ```

The tag starts `.github/workflows/release.yml`.

- **Version check:** the tag must match the version in `Cargo.toml`, or the run stops before publishing.
- **Pre-releases:** a tag with a hyphen (`v0.2.0-beta.1`) is published as a pre-release.
- **Builds without publishing:** run the workflow by hand from the Actions tab (Run workflow). It builds every package as a workflow artifact and publishes nothing.

## What gets built

| Job | Runner | Files |
| --- | --- | --- |
| Linux x86_64 | ubuntu-22.04 | `tero_<v>-1_amd64.deb`, `tero-<v>-linux-x86_64.tar.gz` (binary, desktop entry, icons) |
| macOS aarch64 | macos-latest | `Tero-<v>-macos-aarch64.dmg`, `.zip` |
| macOS x86_64 | macos-latest (cross-compiled) | `Tero-<v>-macos-x86_64.dmg`, `.zip` |
| Windows x86_64 | windows-latest | `tero-<v>-windows-x86_64-setup.exe` (Inno Setup, per-user, Start menu entry, uninstaller, licence page; `packaging/windows/tero.iss`) and `tero-<v>-windows-x86_64.zip` |
| Publish | ubuntu-latest | `SHA256SUMS`, then the GitHub Release with every file; the notes are the version's CHANGELOG section plus install notes |

Ubuntu 22.04 is used for Linux so the binary runs on older glibc
versions too.

Only the publish job can write to the repository. Every other job has
read access only, and the workflow uses the built-in `GITHUB_TOKEN`, so
no personal token is needed.

## macOS signing (optional)

Without the secrets below, the app is signed ad hoc and not notarised.
It still runs, but macOS asks the user to confirm the first time
(right-click › Open), and the keychain asks for the login password again
after each update.

To sign and notarise, add these repository secrets (Settings › Secrets
and variables › Actions):

| Secret | What it is |
| --- | --- |
| `MACOS_CERT_P12` | A "Developer ID Application" certificate with its private key, exported as `.p12` and encoded with `base64 -i cert.p12`. |
| `MACOS_CERT_PASSWORD` | The password of that `.p12`. |
| `MACOS_SIGN_IDENTITY` | The certificate's name, such as `Developer ID Application: Your Name (TEAMID)`. |
| `APPLE_ID` | The Apple ID email of the developer account. Notarisation needs this one and the next two. |
| `APPLE_TEAM_ID` | The 10-character team ID. |
| `APPLE_APP_PASSWORD` | An app-specific password for that Apple ID (appleid.apple.com › Sign-In and Security). |

With the certificate secrets set, the workflow:

- imports the certificate into a temporary keychain;
- signs the app with the hardened runtime and a secure timestamp (`TERO_SIGN_HARDENED=1`);
- signs the disk image.

With the Apple ID secrets set as well, it also:

- submits the disk image to Apple's notary service and waits for the result;
- staples the ticket to the disk image and the app, then zips the stapled app again.

A Developer ID certificate needs a paid Apple Developer membership.

## Signing local builds

`scripts/bundle-macos.sh` signs with `TERO_SIGN_IDENTITY` when it is
set. Otherwise it uses the first of these the login keychain has: a
Developer ID Application certificate, an Apple Development certificate
(Xcode makes one for any Apple ID), or a certificate named "Tero Local".
With none of them it signs ad hoc.

The keychain trusts an app by its signature, so one lasting identity
keeps "Always Allow" working across rebuilds. To create a local
identity, open Keychain Access and choose Certificate Assistant ›
Create a Certificate…, with the name "Tero Local" and the type "Code
Signing".

Debug builds (`cargo run`) keep their secrets under their own keychain
service (`dev.tero.ssh.dev`), separate from the app's (`dev.tero.ssh`).

## Icons and fonts

Release builds use the committed outputs. Regenerate them only when
their sources change:

- **App icons:** `scripts/make-icons.py`, from `assets/brand/*.svg`. Needs `cairosvg` and `pillow`.
- **Interface font:** `scripts/subset-fonts.py`. Needs fontTools.
- **Icon font:** `scripts/build-icon-font.py`. Needs fontTools and skia-pathops.
- **OS-mark font:** `scripts/build-os-font.py`. Needs fontTools.
