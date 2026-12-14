#!/usr/bin/env bash
# Launch Longhand on a project, open one item per run, and screenshot the
# window. See SKILL.md.
#
#   run.sh [ITEM ...]
#
# ITEM is a binder id: scene:<id>, entity:<id>, type:<id> (default
# scene:untitled-scene). Environment:
#   OUT      where screenshots go (default: a new temp dir)
#   PROJECT  an existing project folder (default: a fresh copy of the sample)
#   VIEW     source | preview | rendered (default source)
#   WAIT     seconds to let the window settle before the shot (default 4)
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../.." && pwd)
out=${OUT:-$(mktemp -d -t longhand-run.XXXXXX)}
view=${VIEW:-source}
wait=${WAIT:-4}
mkdir -p "$out"

command -v spectacle >/dev/null || { echo "spectacle (KDE) is needed for screenshots" >&2; exit 1; }

cd "$repo"
cargo build -q -p longhand

# A project: the given one, or a fresh sample with a few entities and a
# scene that mentions them (an ambiguous "Hale" included).
if [[ -n ${PROJECT:-} ]]; then
    project=$(cd "$PROJECT" && pwd)
else
    project="$out/Harbour"
    rm -rf "$project"
    cargo run -q -p longhand-core --example create_project -- "$project" Harbour >/dev/null
    cp -r "$here/sample/." "$project/"
fi

# UI state lives under XDG_STATE_HOME, keyed by the project's uuid. A
# private state dir leaves the writer's own state alone, and its ui.toml
# decides what the app opens: that's how each run picks its item.
state="$out/state"
uuid=$(sed -n 's/^id = "\(.*\)"/\1/p' "$project/longhand.toml")
ui="$state/longhand/$uuid/ui.toml"
mkdir -p "$(dirname "$ui")"

items=("$@")
[[ ${#items[@]} -eq 0 ]] && items=("scene:untitled-scene")

for item in "${items[@]}"; do
    printf 'item = "%s"\ncursor = 0\nview = "%s"\nhide_binder = false\nhide_inspector = false\n' \
        "$item" "$view" >"$ui"
    XDG_STATE_HOME="$state" ./target/debug/longhand "$project" >"$out/app.log" 2>&1 &
    pid=$!
    sleep "$wait"
    if ! kill -0 "$pid" 2>/dev/null; then
        echo "longhand exited early; see $out/app.log" >&2
        cat "$out/app.log" >&2
        exit 1
    fi
    shot="$out/${item//:/-}.png"
    # The new window has focus; -a takes the active window.
    spectacle -b -n -a -o "$shot"
    kill "$pid"
    wait "$pid" 2>/dev/null || true
    echo "$shot"
done
echo "project: $project" >&2
