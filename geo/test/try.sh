#!/bin/sh
# have the logic check a hand-written proof, with all it rests on, in one run:
#   try.sh NAME PROOF.antt FACTS.antt...    (facts: files made by geo/check.sh with KEEP; they become modules Facts1, Facts2, ...)
# The full report is left in work/five/NAME.json. SHOW=n prints n lines of what AnTT says.
G="$(cd "$(dirname "$0")/.." && pwd)"
N=$1; P=$2; shift 2
D=$(mktemp -d) && mkdir "$D/src"
trap 'rm -rf "$D"' EXIT
sed "s#\.\./tools_ext#$G/../tools_ext#g" "$G/antt-project.json" > "$D/antt-project.json"
for f in Poly Box Shape Range Slant Prove; do cp "$G/src/$f.antt" "$D/src/"; done
cat "$G/src/Lib.antt" > "$D/src/Lib.antt"
i=0; for f in "$@"; do i=$((i+1)); sh "$G/split.sh" "$f" "$D/src" Facts$i; done
for f in $USES; do cp "$f" "$D/src/"; echo "pub mod $(basename "$f" .antt)" >> "$D/src/Lib.antt"; done
cp "$P" "$D/src/Test.antt"; echo "pub mod Test" >> "$D/src/Lib.antt"
"$G/../tools_ext/antt/bin/antt" report -j ${J:-2} --no-cache --memory-limit ${MEM:-6GiB} --step-limit ${STEPS:-20000000000} "$D" > "$G/../work/five/$N.json" 2> "$D/err"
[ -z "$SHOW" ] || jq -e '.verdict=="accepted"' "$G/../work/five/$N.json" >/dev/null || "$G/../tools_ext/antt/bin/antt" check -j 1 --step-limit ${STEPS:-20000000000} --memory-limit ${MEM:-6GiB} "$D/src/Test.antt" 2>&1 | grep -v "^antt: cache" | sed "s#^/[^ ]*/src/##" | cut -c1-${WIDE:-420} | head -$SHOW
jq -r --arg d "$D" '"  '$N': \(if .verdict=="accepted" then "ACCEPTED" else "REFUSED" end), all \(.sums.modules) modules checked from scratch in \(.seconds) s; refused \(.sums.not_admitted), at a limit \(.sums.modules_at_a_limit), assumed: \(.trust.assumed|length)"' "$G/../work/five/$N.json"
