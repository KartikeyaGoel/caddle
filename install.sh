#!/bin/sh
# fetches AnTT at a fixed commit, builds it and the proof finder, and checks one small proof
set -e
cd "$(dirname "$0")"; mkdir -p work/five
COMMIT=3237c1496bb7566637d2bacf51c67d8c984d4e56
for x in git jq cargo python3; do command -v $x > /dev/null || { echo "missing: $x (see README.md)"; exit 1; }; done
python3 -c "import OCC, numpy" 2> /dev/null || { echo "python3 has no pythonocc-core: run  conda activate caddle  first (see README.md)"; exit 1; }
if [ ! -x tools_ext/antt/bin/antt ]; then
  mkdir -p tools_ext/src && cd tools_ext/src
  [ -d .git ] || { git init -q; git remote add origin https://github.com/anthropics/rattle.git; }
  git fetch -q --depth 1 origin $COMMIT && git checkout -q FETCH_HEAD
  (cd antt && cargo build --release -p antt)
  mkdir -p ../antt/bin && cp antt/target/release/antt ../antt/bin/ && cp -RL antt/lib antt/LICENSE antt/NOTICE.md ../antt/
  cd ../..
fi
cargo build --release
./caddle examples/block.step geo/req/volume.req && echo "installed"
