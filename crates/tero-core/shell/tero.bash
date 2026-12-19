# Tero: read in place of bash's own start files, so that bash tells the
# terminal where each command begins and how it ends. It reads those files
# itself first. It changes nothing else, and only this session.
unset TERO_RC
if [ -n "$TERO_LOGIN" ]; then
  unset TERO_LOGIN
  [ -r /etc/profile ] && . /etc/profile
  if [ -r "$HOME/.bash_profile" ]; then . "$HOME/.bash_profile"
  elif [ -r "$HOME/.bash_login" ]; then . "$HOME/.bash_login"
  elif [ -r "$HOME/.profile" ]; then . "$HOME/.profile"
  fi
else
  [ -r "$HOME/.bashrc" ] && . "$HOME/.bashrc"
fi
if [ -n "$PS1" ] && [ -z "$__tero_on" ]; then
  __tero_on=1
  __tero_state=prompt
  __tero_before() {
    local __tero_exit=$?
    [ "$__tero_state" = running ] && printf '\033]133;D;%s\007' "$__tero_exit"
    __tero_state=prompt
    printf '\033]7;file://%s%s\007\033]133;A\007' "$HOSTNAME" "${PWD//%/%25}"
    return "$__tero_exit"
  }
  # Last of all, so a theme that sets the prompt each time has done so.
  __tero_after() {
    local __tero_exit=$?
    case "$PS1" in *133\;B*) ;; *) PS1="$PS1"'\[\e]133;B\a\]' ;; esac
    __tero_state=$__tero_next
    return "$__tero_exit"
  }
  if [ "${BASH_VERSINFO[0]}" -gt 4 ] || { [ "${BASH_VERSINFO[0]}" -eq 4 ] && [ "${BASH_VERSINFO[1]}" -ge 4 ]; }; then
    # Shown as a command starts. An end with no start before it is an
    # empty line, which the terminal passes over.
    __tero_next=running
    PS0="$PS0"'\e]133;C\a'
  else
    __tero_next=ready
    __tero_start() {
      [ "$__tero_state" = ready ] && [ -z "$COMP_LINE" ] || return 0
      case "$BASH_COMMAND" in __tero_*) return 0 ;; esac
      __tero_state=running
      printf '\033]133;C\007'
    }
    [ -z "$(trap -p DEBUG)" ] && trap '__tero_start' DEBUG
  fi
  if [ "${#PROMPT_COMMAND[@]}" -gt 1 ]; then
    PROMPT_COMMAND=(__tero_before "${PROMPT_COMMAND[@]}" __tero_after)
  else
    PROMPT_COMMAND="__tero_before${PROMPT_COMMAND:+; ${PROMPT_COMMAND%;}}; __tero_after"
  fi
fi
