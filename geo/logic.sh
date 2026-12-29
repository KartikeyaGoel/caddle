#!/bin/sh
# have the logic check a proof that the finder wrote, with all it rests on: logic.sh PROOF
# If it refuses, it says why: the first few complaints (SHOW=n for more).
G="$(cd "$(dirname "$0")" && pwd)"
grep -q "^pub answer1 " "$1" || { echo "  logic: REFUSED, there is no proof in $1"; exit 3; }
D=$(mktemp -d) && mkdir "$D/src"
trap 'rm -rf "$D"' EXIT
sed "s#\.\./tools_ext#$G/../tools_ext#g" "$G/antt-project.json" > "$D/antt-project.json"
for f in Poly Box Shape Range Slant Prove Lib; do cp "$G/src/$f.antt" "$D/src/"; done
sh "$G/split.sh" "$1" "$D/src" Answer
# modules at a time: fewer for a large proof, so that it stays under about 4 GB
B=$(wc -c < "$1"); [ -n "$J" ] || { J=4; [ $B -le 45000000 ] || J=2; [ $B -le 150000000 ] || J=1; }
"$G/../tools_ext/antt/bin/antt" report -j $J --no-cache --memory-limit ${MEM:-4GiB} --step-limit ${STEPS:-20000000000} "$D" > "$D/out.json" 2> "$D/err"
jq -e '.verdict=="accepted"' "$D/out.json" >/dev/null || "$G/../tools_ext/antt/bin/antt" check -j 1 --memory-limit ${MEM:-4GiB} --step-limit ${STEPS:-20000000000} "$D" 2>&1 | grep -E "\.antt:[0-9]+:[0-9]+: |limit" | grep -v "warning:\|each task was allowed" | sed 's#^.*/src/#  #' | cut -c1-420 | head -${SHOW:-3}
jq -r '"  logic: \(if .verdict=="accepted" and (.trust.assumed|length)==0 then "ACCEPTED" else "REFUSED" end), \(.sums.modules) modules from scratch in \(.seconds*100|round/100) s"' "$D/out.json"
