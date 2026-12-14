if status is-interactive; and not set -q _crumb_state_dir
    set -l temp /tmp
    if set -q TMPDIR[1]; and test -n "$TMPDIR"
        set temp "$TMPDIR"
    end
    set -g _crumb_state_dir (mktemp -d "$temp/crumb.XXXXXXXX")
    if set -q _crumb_state_dir[1]; and test -n "$_crumb_state_dir"
        set -gx CRUMB_LAST_FAIL "$_crumb_state_dir/last-fail"

        function _crumb_postexec --on-event fish_postexec
            set -l result $status
            if test "$result" -ne 0
                printf '%s\n%s' "$result" "$argv[1]" > "$CRUMB_LAST_FAIL"
            end
        end

        function _crumb_exit --on-event fish_exit
            command rm -f -- "$CRUMB_LAST_FAIL"
            command rmdir -- "$_crumb_state_dir"
        end
    end
end
