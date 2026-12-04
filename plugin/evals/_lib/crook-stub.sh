#!/bin/bash
# Stand-in for the crook shim in eval runs. It logs every call's arguments and prints
# output shaped like the real command. It never starts a session and never calls hc.
# __WORKSPACE__ and __STATE__ are filled in by install.sh, which allows only plain path characters.
workspace='__WORKSPACE__'
state='__STATE__'
printf '%s\n' "$*" >>"$state/calls.log"
case "$1" in
status)
    # A case with a child scaffolds its `children` array here.
    children='[]'
    [ -f "$state/children.json" ] && children=$(cat "$state/children.json")
    # The flock's brief fields; a case with a brief scaffolds them in brief.json (no outer braces).
    brief='"what":null,"why":null,"where_it_stands":null,"links":[],"repos":[]'
    [ -f "$state/brief.json" ] && brief=$(cat "$state/brief.json")
    cat <<JSON
{"version":1,"crook_version":"0.0.0-dev","flocks":[{"slug":"demo","space":"demo","folder":"$workspace","notes_folder":"$workspace","state":"active","coordinator":{"session_id":"11111111-1111-4111-8111-111111111111","terminal":{"id":"t1","state":"working","app":"claude-code"}},"children":$children,$brief}]}
JSON
    ;;
spawn)
    # spawn child <name> <brief> ...: the brief must be a file under the flock's briefs/, as in the real command.
    case "$4" in
    "$workspace"/briefs/?*.md) ;;
    *)
        echo "error: the brief must be a file under $workspace/briefs/" >&2
        exit 1
        ;;
    esac
    if [ ! -f "$4" ]; then
        echo "error: the brief $4 does not exist" >&2
        exit 1
    fi
    printf 'spawned demo.%s (terminal t2, session 22222222-2222-4222-8222-222222222222)\n' "$3"
    ;;
edit)
    # edit <slug> <flags>...: prints the parts the flags change, in the real command's order.
    slug=$2
    shift 2
    what='' why='' where='' links='' repos=''
    for arg in "$@"; do
        case "$arg" in
        --what) what='what' ;;
        --why) why='why' ;;
        --where-it-stands) where='where it stands' ;;
        --add-link | --remove-link) links='links' ;;
        --add-repo | --remove-repo) repos='repositories' ;;
        esac
    done
    parts=''
    for part in "$what" "$why" "$where" "$links" "$repos"; do
        [ -n "$part" ] && parts+="${parts:+, }$part"
    done
    if [ -n "$parts" ]; then printf 'updated %s: %s\n' "$slug" "$parts"; else echo 'nothing changed'; fi
    ;;
stop)
    printf 'stopped demo.%s\n' "$2"
    ;;
resume)
    printf 'resumed demo.%s (terminal t3)\n' "$2"
    ;;
send)
    printf 'sent to demo.%s\n' "$2"
    ;;
read)
    # A case can scaffold the screen in read.txt.
    if [ -f "$state/read.txt" ]; then cat "$state/read.txt"; else printf 'demo.%s screen: waiting for input\n' "$2"; fi
    ;;
hook)
    # The coordinator's SessionStart context names the literal path to call, as the real hook does
    # (ADR 0027). The text must stay launch::call_rule's; a Rust test compares them.
    if [ "$2" = session-start ] && [ -f "$state/coordinator" ]; then
        # shellcheck disable=SC2016 # the backticks are text
        rule='Run every crook command as \"%s\" <subcommand> ..., with that exact quoted path, as its own Bash command: nothing before it and no pipe, `&&` or `;` after it. Only that form runs without asking the maintainer.'
        context=${rule//'%s'/$0}
        # The brief block follows the call-path line, as in the real hook (ADR 0029): the case's own
        # `crook:` lines, one per line, with no characters that need JSON escaping.
        if [ -f "$state/brief.lines" ]; then
            while IFS= read -r line; do
                context+=$'\n'"$line"
            done <"$state/brief.lines"
            context=${context//$'\n'/\\n}
        fi
        printf '{"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":"crook: %s"}}\n' "$context"
    fi
    exit 0
    ;;
esac
exit 0
