# >>> crumb post-checkout >>>
if [ "$3" = 1 ] && command -v crumb >/dev/null 2>&1; then
    crumb resume --quiet 2>/dev/null || :
fi
# <<< crumb post-checkout <<<
