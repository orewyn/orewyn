#!/bin/bash
# Decides what a release is: its commit, its version and its notes.
#
#   release.sh next <version> <change> [<VERSION file>]
#       Prints the version after <version> (0.0.0 when there is none) for the
#       biggest change since: breaking, feature or other.
#   release.sh plan <folder> [<workflow>]
#       Writes <folder>/notes.md and prints `version` and `commit` as lines for
#       GITHUB_OUTPUT. Both are empty when nothing changed since the last release.
#       With a workflow, such as check.yml, it takes the newest commit of main that
#       passed its tests there, and else the commit that is checked out.
#
# The rules are in docs/guides/github-actions.md#releases.
set -euo pipefail

# GitHub refuses notes over 125,000 characters.
NOTES_LIMIT=120000

fail() {
    echo "release.sh: $1" >&2
    exit 1
}

next() { # <version> <change> [<VERSION file>]
    [[ "$1" =~ ^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$ ]] || fail "$1 is no version"
    local major=${BASH_REMATCH[1]} minor=${BASH_REMATCH[2]} patch=${BASH_REMATCH[3]}
    if [ "$major" = 0 ]; then
        # Only the file leaves v0. A change never does.
        case "${3:-}" in
        "") ;;
        1) echo 1.0.0 && return ;;
        *) fail "VERSION holds \"$3\", and only 1 is allowed" ;;
        esac
        case "$2" in
        breaking) echo "0.$((minor + 1)).0" ;;
        feature | other) echo "0.$minor.$((patch + 1))" ;;
        *) fail "$2 is no change" ;;
        esac
        return
    fi
    case "$2" in
    breaking) echo "$((major + 1)).0.0" ;;
    feature) echo "$major.$((minor + 1)).0" ;;
    other) echo "$major.$minor.$((patch + 1))" ;;
    *) fail "$2 is no change" ;;
    esac
}

# The newest commit of main whose run of the workflow passed and had tests: a run
# after a change to documents passes without them.
tested_commit() { # <workflow>
    local id commit
    while read -r id commit; do
        if gh api "repos/$GH_REPO/actions/runs/$id/jobs?per_page=100" --jq '.jobs[]
            | select(.conclusion == "success") | .name' |
            grep -xE 'Tests|Full suite|Build the tests' > /dev/null; then
            echo "$commit"
            return
        fi
    done < <(gh api "repos/$GH_REPO/actions/workflows/$1/runs?branch=main&status=success&per_page=50" \
        --jq '.workflow_runs[] | select(.event != "pull_request") | "\(.id) \(.head_sha)"')
    fail "no commit of main passed $1"
}

# One line for each pull request merged into main since a time: the commit, the
# number and the labels, with tabs between them.
merged_since() { # <time, in UTC>
    local page=1 pulls
    while :; do
        pulls=$(gh api "repos/$GH_REPO/pulls?state=closed&base=main&sort=updated&direction=desc&per_page=100&page=$page")
        jq -r '.[] | select(.merged_at)
            | [.merge_commit_sha, .number, ([.labels[].name] | join(","))] | @tsv' <<< "$pulls"
        # A pull request is updated when it merges, so older pages hold none.
        jq -e --arg since "$1" 'length == 100 and .[-1].updated_at >= $since' <<< "$pulls" > /dev/null || break
        page=$((page + 1))
    done
}

plan() { # <folder> [<workflow>]
    local commit last since range previous file version
    commit=$(git rev-parse HEAD)
    if [ -n "${2:-}" ]; then commit=$(tested_commit "$2"); fi

    last=$(git tag --list --sort=-v:refname 'v*' | grep -xE 'v[0-9]+\.[0-9]+\.[0-9]+' | sed 1q || true)
    since=1970-01-01T00:00:00Z
    range=$commit
    if [ -n "$last" ]; then
        range=$last..$commit
        since=$(TZ=UTC git log -1 --date=format-local:%Y-%m-%dT%H:%M:%SZ --format=%cd "$last")
    fi

    mkdir -p "$1"
    git log --first-parent --format='%H%x09%s' "$range" > "$1/commits"
    if [ ! -s "$1/commits" ]; then
        rm "$1/commits"
        echo "Nothing changed since $last." >&2
        printf 'version=\ncommit=\n'
        return
    fi
    merged_since "$since" > "$1/pulls"

    # A line for each commit, newest first: its title, and a link to its pull
    # request or else to itself. The biggest change goes to its own file.
    awk -F '\t' -v url="$GITHUB_SERVER_URL/$GH_REPO" -v change="$1/change" '
        BEGIN { biggest = "other" }
        FILENAME == ARGV[1] { number[$1] = $2; labels[$1] = "," $3 ","; next }
        {
            title = $2
            link = "[" substr($1, 1, 9) "](" url "/commit/" $1 ")"
            if ($1 in number) {
                link = "[#" number[$1] "](" url "/pull/" number[$1] ")"
                sub(" \\(#" number[$1] "\\)$", "", title)
                if (index(labels[$1], ",breaking,")) biggest = "breaking"
                else if (index(labels[$1], ",feature,") && biggest == "other") biggest = "feature"
            }
            # A title must not mention a person or hold HTML.
            gsub(/@/, "@\342\200\213", title)
            gsub(/</, "\\&lt;", title)
            print "- " title " (" link ")"
        }
        END { print biggest > change }
    ' "$1/pulls" "$1/commits" > "$1/lines"

    file=$(git show "$commit:VERSION" 2> /dev/null | tr -d '[:space:]' || true)
    previous=${last#v}
    version=$(next "${previous:-0.0.0}" "$(cat "$1/change")" "$file")

    # What does not fit is behind the link.
    awk -v limit="$NOTES_LIMIT" '
        { size += length($0) + 1 }
        size > limit { left++; next }
        { print }
        END { if (left) print "\nAnd " left " older changes." }
    ' "$1/lines" > "$1/notes.md"
    if [ -n "$last" ]; then
        printf '\nAll changes: %s\n' "$GITHUB_SERVER_URL/$GH_REPO/compare/$last...v$version" >> "$1/notes.md"
    else
        printf '\nAll changes: %s\n' "$GITHUB_SERVER_URL/$GH_REPO/commits/v$version" >> "$1/notes.md"
    fi
    rm "$1/commits" "$1/pulls" "$1/lines" "$1/change"
    printf 'version=%s\ncommit=%s\n' "$version" "$commit"
}

case "${1:-}" in
next) next "${@:2}" ;;
plan) plan "${@:2}" ;;
*) fail "say next or plan" ;;
esac
