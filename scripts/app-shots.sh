#!/bin/sh
# One screenshot run of the real app on a fresh demo profile, in one look.
#
#   scripts/app-shots.sh <work dir> <night|day> [scale]
#
# Needs the demo server running and serving <work dir>/remote:
#   target/debug/examples/demo_sshd 2222 --files <work dir>/remote
# Shots land in <work dir>/s<look><scale>/1440x900/, the log beside them
# (it lists any `misaligned`, `touching` or `overflow` finding). Then:
#   python3 scripts/export-shots.py <night dir> <day dir> docs/screens/final name=shot ...
set -eu
SP=${1:?work dir}; L=${2:?night or day}; S=${3:-2}
cd "$(dirname "$0")/.."
# Earlier runs' uploads would make the transfer a numbered copy.
rm -f "$SP"/remote/home/deploy/release*
rm -rf "$SP/d$L$S" "$SP/s$L$S"
sh scripts/demo-profile.sh "$SP/d$L$S" >/dev/null
mkdir -p "$SP/s$L$S"
# Trust the demo server's fixed key (see demo_sshd --trust).
echo '[127.0.0.1]:2222 ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIOpKbGPinFIKvvVQexMuxfmVR3auvr57kkIe6mkURtIs tero demo' > "$SP/d$L$S/known_hosts"
# Local terminals in shots run a demo shell: the real login shell's
# prompt would show this Mac's name.
printf '#!/bin/sh\nPS1="you@demo %% " exec /bin/sh -i\n' > "$SP/demo-shell"
chmod +x "$SP/demo-shell"
SHELL="$SP/demo-shell" HOME="$SP/d$L$S/home" TERO_SHOT_LOOK=$L TERO_SHOT_CONNECT=api-prod-01 \
  TERO_SHOT_SCALE=$S TERO_SHOT_SIZES=1440x900 TERO_HOME="$SP/d$L$S" \
  ./target/debug/tero --screenshot "$SP/s$L$S" > "$SP/s$L$S.log" 2>&1
echo "$L@$S: $(ls "$SP/s$L$S/1440x900" | wc -l | tr -d ' ') shots, $(grep -c misaligned "$SP/s$L$S.log" || true) misaligned"
