#!/bin/sh
# Lets cargo reuse a target folder from the cache. Cargo compiles again what is
# newer than its last build, and a checkout makes every file new. So this gives
# each file that did not change the time it had, which the target folder holds in
# a list, and the others the time of now. The list travels in the cache with what
# was built, so a file that changed is newer than every build from before. Folders
# are in the list too: where a build script names one, cargo also looks at its
# time, and a new one compiles the crate and all that uses it again.
set -eu

# Cargo never deletes what no build needs any more. Past this size, in MB, the
# build starts from nothing. It says the size, so that a limit that a fresh build
# of main already passes shows in the log: such a limit deletes every build.
size=$(du -cm target test/plugins/target 2>/dev/null | tail -n 1 | cut -f 1)
echo "the build from the cache is $size MB"
df -h . | tail -n 1
if [ "$size" -gt 10000 ]; then
    echo "which is too large, so this build starts from nothing"
    rm -rf target test/plugins/target
fi

list=target/file-times
now=$(date +%s)
mkdir -p target
touch "$list"

# A line is the time, the mode and hash of the file or folder, and its path. The
# hash of a folder changes when anything under it does.
{
    git -c core.quotePath=false ls-files --stage
    git -c core.quotePath=false ls-tree -r -d HEAD
} |
    awk -F '\t' -v now="$now" -v list="$list" '
        FILENAME == list { time[$2 FS $3] = $1; next }
        { print (($0 in time) ? time[$0] : now) FS $0 }
    ' "$list" - > "$list.new"
mv "$list.new" "$list"

cut -f 1 "$list" | sort -u | while read -r time; do
    awk -F '\t' -v time="$time" '$1 == time { print $3 }' "$list" |
        xargs -d '\n' touch --no-dereference --date="@$time"
done
echo "$(awk -F '\t' -v now="$now" '$1 == now' "$list" | wc -l) of $(wc -l < "$list") files and folders are new to the build"
