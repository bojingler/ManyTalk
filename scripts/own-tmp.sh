# Sourced, not run: a temporary directory of a run's own (docs/maintain/development.md, "Where the
# tests write").
#
#   . scripts/own-tmp.sh
#   own_tmp NAME     makes it, mtt<process id>.XXXX in the system's temporary directory, and names it
#                    in TMPDIR, TMP and TEMP to everything that starts from here on. NAME is the
#                    script's, for what it says
#   own_tmp_end 0    removes it: the run has passed. Says first how much was left in it, and the first
#                    names, so that a test that forgets its directory shows
#
# However else the script ends, the directory stays for whoever looks for the cause, and a last line says
# where (own_tmp sets the EXIT trap for this). A signal may end a shell without that line, so own_tmp says
# it at the start too.
#
# So a run of thousands of tests leaves nothing in the system's directory, whatever a test forgets and
# whichever process is killed. What stays of a run that failed, or that was killed before its end, goes
# when own_tmp runs here again: a directory of this name and of this user, a day old, whose process has
# ended, and nothing else.
#
# The name is short since a Unix socket's path has 103 characters at most on macOS. The system's directory
# has 49 of them, and a browser's own below it 40: that leaves 13 and a slash. A script that another one of these has started makes none: it
# finds itself in the other's (MT_OWN_TMP), which removes it.
own_tmp_dir=
own_tmp_name=
own_tmp() {
    local base=${TMPDIR:-/tmp} old pid removed=0
    own_tmp_name=$1
    if [[ -n ${MT_OWN_TMP:-} && ${TMPDIR:-} == "$MT_OWN_TMP" && -d $MT_OWN_TMP ]]; then
        return 0
    fi
    if command -v cygpath > /dev/null 2>&1; then
        # Windows: the directory that a native program takes, written C:/…, which Git Bash's own
        # programs understand as well.
        base=$(cygpath -m "${TMP:-${TEMP:-/tmp}}")
    fi
    base=${base%/}
    for old in "$base"/mtt*.????; do
        # A link is not followed, and another user's is not ours to remove.
        [[ -d $old && ! -L $old && -O $old && ${old##*/} =~ ^mtt([0-9]+)\.[A-Za-z0-9]{4}$ ]] || continue
        pid=${BASH_REMATCH[1]}
        ! kill -0 "$pid" 2> /dev/null || continue
        [[ -n $(find "$old" -maxdepth 0 -mmin +1440 2> /dev/null) ]] || continue
        own_tmp_remove "$old" && removed=$((removed + 1))
    done
    if [[ $removed -gt 0 ]]; then
        echo "$own_tmp_name: removed the temporary directories of $removed earlier runs that left theirs"
    fi
    own_tmp_dir=$(mktemp -d "$base/mtt$$.XXXX") || return 1
    export TMPDIR=$own_tmp_dir TMP=$own_tmp_dir TEMP=$own_tmp_dir MT_OWN_TMP=$own_tmp_dir
    trap 'own_tmp_end 1' EXIT
    echo "$own_tmp_name: what the tests write goes into $own_tmp_dir, removed when they have passed"
}
# own_tmp_remove DIR: what a test has made unwritable too. On Windows a process that has just been
# stopped may hold a file there for a moment.
own_tmp_remove() {
    local try
    for try in 1 2 3 4 5; do
        rm -rf "$1" 2> /dev/null && return 0
        chmod -R u+rwX "$1" 2> /dev/null
        [[ $try -eq 1 ]] || sleep 1
    done
    echo "$own_tmp_name: cannot remove $1" >&2
    return 1
}
own_tmp_end() {
    local dir=$own_tmp_dir left
    [[ -n $dir ]] || return 0
    own_tmp_dir=
    if [[ $1 -eq 0 ]]; then
        left=$(ls -A "$dir" | awk 'NR <= 5 { names = names " " $0 } END { if (NR) print NR ":" names (NR > 5 ? " …" : "") }')
        [[ -z $left ]] || echo "$own_tmp_name: left in the temporary directory, removed with it: $left"
        own_tmp_remove "$dir" || true
    else
        echo "$own_tmp_name: what the tests wrote stays in $dir; a run after a day removes it" >&2 || true
    fi
}
