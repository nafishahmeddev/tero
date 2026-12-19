# Tero: given to fish with `-C`, after fish's own start files, so that it
# tells the terminal where each command begins and how it ends.
if status is-interactive; and not set -q __tero_on
    set -g __tero_on 1
    functions -c fish_prompt __tero_prompt
    function fish_prompt
        __tero_prompt
        printf '\e]133;B\a'
    end
    if test (string split . $version)[1] -lt 4
        function __tero_start --on-event fish_preexec
            printf '\e]133;C;cmdline_url=%s\a' (string escape --style=url -- $argv[1])
        end
        function __tero_end --on-event fish_postexec
            printf '\e]133;D;%s\a' $status
        end
    end
end
