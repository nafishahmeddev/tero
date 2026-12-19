# Tero: what a server is asked to run instead of its plain login shell.
# $1 and $2 are tero.bash and tero.fish. Nothing is written on the server.
# First of all, that it runs: without this the terminal asks for the plain
# login shell after all.
printf '\033]133;T\007'
# What sshd prints for a plain login, it leaves out for a command.
if [ -t 1 ] && [ ! -e "$HOME/.hushlogin" ]; then
  cat /run/motd.dynamic /etc/motd /run/motd.d/* /etc/motd.d/* 2>/dev/null
fi
case "${SHELL##*/}" in
  bash) TERO_LOGIN=1 TERO_RC=$1 exec "$SHELL" -c 'exec "$0" --rcfile <(printf %s "$TERO_RC") -i' "$SHELL" ;;
  fish) exec "$SHELL" -l -i -C "$2" ;;
  *) exec "${SHELL:-/bin/sh}" -l ;;
esac
