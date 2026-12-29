#!/bin/sh
# damaged proofs have to be refused, and the good one accepted, also when the library's files are read-only: broken.sh
cd "$(dirname "$0")/../.."; D=$(mktemp -d); trap 'chmod -R u+w "$D"; rm -rf "$D"' EXIT; BAD=0
[ -f work/block.txt ] || { mkdir -p work; python3 -c "import sys; sys.path.insert(0, 'tools'); import strangers; strangers.read('examples/block.step', 'work/block.txt')" > /dev/null; }
is(){ W=$1; shift; S=$("$@" 2>&1 | grep "logic:"); case "$S" in *"$W"*) echo "ok    $T:$S";; *) echo "WRONG $T: wanted $W, got$S"; BAD=1;; esac; }
T="good proof"; export KEEP="$D/good"; is ACCEPTED sh geo/check.sh work/block.txt geo/req/volume.req; unset KEEP
[ -s "$D/good" ] || { echo "no proof to damage"; exit 1; }
echo "pub answer1 = nonsense" > "$D/a"; T="nonsense, no modules"; is REFUSED sh geo/logic.sh "$D/a"
awk '/^-- module /{k++} k!=2' "$D/good" > "$D/b"; T="one module missing"; is REFUSED sh geo/logic.sh "$D/b"
sed '/^claim1 = /s/lit 0 189/lit 0 190/' "$D/good" > "$D/c"; cmp -s "$D/good" "$D/c" && BAD=1; T="a false claim under the same proof"; is REFUSED sh geo/logic.sh "$D/c"
sed 's/weight = cons (cons (num 1/weight = cons (cons (num 2/' "$D/good" > "$D/d"; cmp -s "$D/good" "$D/d" && BAD=1; T="the part at another size"; is REFUSED sh geo/logic.sh "$D/d"
mkdir "$D/x"; cp -R geo tools "$D/x/"; mkdir "$D/x/tools_ext"; ln -s "$PWD/tools_ext/antt" "$D/x/tools_ext/antt"; chmod -R a-w "$D/x/geo"
T="good proof, read-only library"; is ACCEPTED sh "$D/x/geo/logic.sh" "$D/good"
T="nonsense, read-only library"; is REFUSED sh "$D/x/geo/logic.sh" "$D/a"
exit $BAD
