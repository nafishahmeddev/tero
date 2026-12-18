#!/bin/sh
# Make a demo profile for design review and QA: hosts that point at the
# local demo SSH server, a demo key, tags, groups, a jump host, tunnels and
# snippets. Nothing in the real safes is touched.
#
# The hosts are written as the plain file Tero used before safes
# (vault.json); the first start moves them into an encrypted "Personal"
# safe, so every new profile also runs that migration. Its key goes to the
# profile's keys.json, never the system keychain.
#
#   scripts/demo-profile.sh <dir>
#   cargo run -p tero-core --example demo_sshd &        # 127.0.0.1:2222
#   TERO_HOME=<dir> target/release/tero                 # or --screenshot
#   (screenshot runs also set HOME=<dir>/home)
set -eu
dir=${1:?usage: demo-profile.sh <dir>}
mkdir -p "$dir"
key="$dir/demo_ed25519"
[ -f "$key" ] || ssh-keygen -q -t ed25519 -N "" -C "tero demo" -f "$key"

key_id=6f1c2a40-0000-4000-8000-000000000001
# Hosts the screenshot runs connect to reach the demo server on this
# computer; the others carry example addresses (RFC 2606), never real ones.
host() { # id label user group tags(json) extra(json fields)
  printf '{"id":"6f1c2a40-0000-4000-8000-0000000001%s","label":"%s","hostname":"127.0.0.1","port":2222,"username":"%s","auth":{"kind":"key","identity":"%s"},"group":"%s","tags":%s%s}' \
    "$1" "$2" "$3" "$key_id" "$4" "$5" "$6"
}
example() { # id label user group tags(json) extra(json fields)
  printf '{"id":"6f1c2a40-0000-4000-8000-0000000001%s","label":"%s","hostname":"%s.example.com","port":22,"username":"%s","auth":{"kind":"key","identity":"%s"},"group":"%s","tags":%s%s}' \
    "$1" "$2" "$2" "$3" "$key_id" "$4" "$5" "$6"
}
bastion=6f1c2a40-0000-4000-8000-000000000110
cat > "$dir/vault.json" <<JSON
{
  "hosts": [
    $(host 10 bastion ops Production '["edge"]' ',"os":"debian"'),
    $(host 11 api-prod-01 deploy Production '["production","api"]' ",\"jump_via\":\"$bastion\",\"os\":\"ubuntu\",\"tunnels\":[{\"kind\":\"local\",\"bind\":\"127.0.0.1\",\"bind_port\":15432,\"dest_host\":\"db.internal\",\"dest_port\":5432}]"),
    $(example 12 postgres-primary postgres Production '["production","db"]' ",\"jump_via\":\"$bastion\",\"os\":\"rocky\""),
    $(example 13 staging-web ubuntu Staging '["staging"]' ',"os":"ubuntu"'),
    $(example 14 gpu-box ml Personal '[]' ',"os":"arch"'),
    $(example 15 home-nas admin Personal '[]' ''),
    $(example 16 build-mac ci Personal '["ci"]' ',"os":"mac-os"')
  ],
  "identities": [
    {"id":"$key_id","label":"demo_ed25519","private_key_path":"$key","has_passphrase":false}
  ],
  "snippets": [
    {"id":"6f1c2a40-0000-4000-8000-000000000201","label":"Disk usage","command":"df -h"},
    {"id":"6f1c2a40-0000-4000-8000-000000000202","label":"Tail app log","command":"tail -f logs/app.log"},
    {"id":"6f1c2a40-0000-4000-8000-000000000203","label":"Restart service","command":"sudo systemctl restart app"},
    {"id":"6f1c2a40-0000-4000-8000-000000000204","label":"Git status","command":"git status"}
  ]
}
JSON
# A home folder for the file browser's local side: screenshot runs set
# HOME to it, so no real files show.
home="$dir/home"
mkdir -p "$home/Documents" "$home/Downloads" "$home/Projects/api" "$home/Projects/site" "$home/Desktop"
printf '# Notes\n' > "$home/Documents/notes.md"
printf 'demo\n' > "$home/Projects/api/README.md"
[ -f "$home/release.tar.gz" ] || head -c 3000000 /dev/zero > "$home/release.tar.gz"
printf 'Host *\n  ServerAliveInterval 30\n' > "$home/ssh_config.sample"

echo "demo profile in $dir"
