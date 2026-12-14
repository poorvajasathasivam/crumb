if [[ $- == *i* && -z ${_crumb_state_dir+x} ]]; then
    _crumb_state_dir=$(mktemp -d "${TMPDIR:-/tmp}/crumb.XXXXXXXX") || _crumb_state_dir=
    if [[ -n $_crumb_state_dir ]]; then
        export CRUMB_LAST_FAIL="$_crumb_state_dir/last-fail"
        _crumb_history=$(HISTTIMEFORMAT= builtin history 1)

        _crumb_precmd() {
            local result=$? entry command_text
            entry=$(HISTTIMEFORMAT= builtin history 1)
            if (( result )) && [[ -n $entry && $entry != "$_crumb_history" ]]; then
                # Bash prints the history number and two spaces before the command.
                # Skip the leading padding before the history number.
                if [[ $entry =~ ^[[:blank:]]*[0-9]+[\*\ ][\ ] ]]; then
                    command_text=${entry#"${BASH_REMATCH[0]}"}
                    printf '%s\n%s' "$result" "$command_text" >| "$CRUMB_LAST_FAIL"
                fi
            fi
            _crumb_history=$entry
            return "$result"
        }

        if [[ $(declare -p PROMPT_COMMAND 2>/dev/null) == 'declare -a '* ]]; then
            PROMPT_COMMAND=(_crumb_precmd "${PROMPT_COMMAND[@]}")
        else
            PROMPT_COMMAND="_crumb_precmd${PROMPT_COMMAND:+"; $PROMPT_COMMAND"}"
        fi
        if [[ -z $(trap -p EXIT) ]]; then
            trap 'command rm -f -- "$CRUMB_LAST_FAIL"; command rmdir -- "$_crumb_state_dir"' EXIT
        fi
    fi
fi
