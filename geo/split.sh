#!/bin/sh
# puts the modules of a proof made by the finder into a folder: split.sh PROOF.antt FOLDER NAME   (Answer becomes NAME)
awk -v d="$2" -v n="$3" -v l="$2/Lib.antt" '/^-- module /{ if (f) close(f); m=$3; sub(/^Answer/, n, m); f=d "/" m ".antt"; print "pub mod " m >> l; next } { gsub(/geo\.Answer/, "geo." n); print > f }' "$1"
