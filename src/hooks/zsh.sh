if [[ -o interactive ]] && (( ! ${+_crumb_state_dir} )); then
    _crumb_state_dir=$(mktemp -d "${TMPDIR:-/tmp}/crumb.XXXXXXXX") || _crumb_state_dir=
    if [[ -n $_crumb_state_dir ]]; then
        export CRUMB_LAST_FAIL="$_crumb_state_dir/last-fail"
        autoload -Uz add-zsh-hook

        _crumb_preexec() {
            _crumb_command=$1
        }
        _crumb_precmd() {
            local result=$?
            if (( result )) && [[ -n ${_crumb_command-} ]]; then
                printf '%s\n%s' "$result" "$_crumb_command" >| "$CRUMB_LAST_FAIL"
            fi
            unset _crumb_command
            return 0
        }
        _crumb_zshexit() {
            command rm -f -- "$CRUMB_LAST_FAIL"
            command rmdir -- "$_crumb_state_dir"
        }

        # Observe the exit status before other prompt hooks can change it.
        add-zsh-hook preexec _crumb_preexec
        typeset -ga precmd_functions
        precmd_functions=(_crumb_precmd "${precmd_functions[@]}")
        add-zsh-hook zshexit _crumb_zshexit
    fi
fi
