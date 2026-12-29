#!/bin/sh
# find a proof and have the logic check it: ./check.sh PART.txt REQUIREMENT.req [SECONDS]
# Prints what the finder says, then what the logic says.   KEEP=file keeps the proof.
G="$(cd "$(dirname "$0")" && pwd)"
D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
"$G/../target/release/geo" "$1" "$2" "${3:-10}" "$D/proof"
[ -f "$D/proof" ] || exit 3
[ -z "$KEEP" ] || cp "$D/proof" "$KEEP"
sh "$G/logic.sh" "$D/proof"
