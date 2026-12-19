# Tero: zsh is started with ZDOTDIR here, so this is read first. It gives
# ZDOTDIR back and reads the .zshenv zsh would have, then has zsh tell the
# terminal where each command begins and how it ends.
if [[ -n "${TERO_ZDOTDIR+x}" ]]; then
  builtin export ZDOTDIR="$TERO_ZDOTDIR"
  builtin unset TERO_ZDOTDIR
else
  builtin unset ZDOTDIR
fi
[[ -r "${ZDOTDIR:-$HOME}/.zshenv" ]] && builtin source -- "${ZDOTDIR:-$HOME}/.zshenv"
if [[ -o interactive && -z "$__tero_on" ]]; then
  typeset -g __tero_on=1 __tero_state=prompt
  __tero_precmd() {
    local e=$?
    # Last of all, so a theme that sets the prompt each time has done so.
    if [[ "${precmd_functions[-1]}" != __tero_precmd ]]; then
      precmd_functions=(${precmd_functions:#__tero_precmd} __tero_precmd)
      __tero_status=$e
      [[ -n "$__tero_moved" ]] || { __tero_moved=1; return $e }
    fi
    [[ -n "$__tero_status" ]] && e=$__tero_status
    unset __tero_status
    [[ $__tero_state == running ]] && builtin print -n "\e]133;D;$e\a"
    __tero_state=prompt
    builtin print -n "\e]7;file://$HOST${PWD//\%/%25}\a\e]133;A\a"
    [[ "$PS1" == *$'133;B'* ]] || PS1="$PS1%{"$'\e]133;B\a'"%}"
    return $e
  }
  __tero_preexec() {
    __tero_state=running
    builtin print -n "\e]133;C\a"
  }
  precmd_functions+=(__tero_precmd)
  preexec_functions+=(__tero_preexec)
fi
