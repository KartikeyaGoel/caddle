#!/bin/sh
# Installs everything Caddle needs into this folder and proves one small claim. Nothing outside the folder is changed: to uninstall, delete the folder.
set -e
cd "$(dirname "$0")"; mkdir -p work/five tools_ext; T="$PWD/tools_ext"
COMMIT=3237c1496bb7566637d2bacf51c67d8c984d4e56        # of AnTT
RUST=nightly-2026-08-15        # the version AnTT asks for
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64)  P=osx-arm64;     H=488515013ecdeb3756bb81439a58d612866abecd0b3f3bbbc69de5e31a04efff;;
  Darwin-x86_64) P=osx-64;        H=0d6a447ffb45a422089b10da0ee284a975e3c511e8445d561ce527626c542324;;
  Linux-x86_64)  P=linux-64;      H=73ffc9f5294c552c6abf3c647a014e3076a19e6dccd01286302e923a1cba9d1d;;
  Linux-aarch64) P=linux-aarch64; H=5f052d6b83c48b49cadd4a1819600835e8d9d33052879a9b68c9880de90e4b07;;
  *) echo "not supported: $(uname -sm). On Windows, use WSL"; exit 1;;
esac
for x in git curl cc; do command -v $x > /dev/null || { echo "missing: $x (macOS: xcode-select --install, Debian or Ubuntu: sudo apt install git curl build-essential)"; exit 1; }; done
sum() { if command -v sha256sum > /dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d" " -f1; }

if [ ! -x tools_ext/env/bin/jq ]; then
  echo "1 of 3: Python, OpenCASCADE and jq"
  curl -fsSL -o tools_ext/micromamba "https://github.com/mamba-org/micromamba-releases/releases/download/2.10.0-1/micromamba-$P"
  [ "$(sum tools_ext/micromamba)" = "$H" ] || { echo "the download of micromamba is not the expected file"; exit 1; }
  chmod +x tools_ext/micromamba; rm -rf tools_ext/env; mkdir -p tools_ext/home
  HOME="$T/home" tools_ext/micromamba create -y -q --no-rc -r "$T/mamba" -p "$T/env" -c conda-forge python=3.13 pythonocc-core=7.9.3 numpy jq
  rm -rf tools_ext/mamba tools_ext/home
fi
PATH="$T/env/bin:$PATH"

if [ ! -x tools_ext/antt/bin/antt ] || [ ! -x target/release/geo ]; then
  if ! command -v rustup > /dev/null; then
    export RUSTUP_HOME="$T/rust" CARGO_HOME="$T/cargo"; PATH="$CARGO_HOME/bin:$PATH"
    [ -x "$CARGO_HOME/bin/rustup" ] || curl -fsSL https://sh.rustup.rs | RUSTUP_INIT_SKIP_PATH_CHECK=yes sh -s -- -y -q --no-modify-path --profile minimal --default-toolchain $RUST > tools_ext/rust.log 2>&1 || { cat tools_ext/rust.log; exit 1; }
  fi
fi
if [ ! -x tools_ext/antt/bin/antt ]; then
  echo "2 of 3: AnTT, the proof checker (about 10 minutes)"
  mkdir -p tools_ext/src; cd tools_ext/src
  [ -d .git ] || { git init -q; git remote add origin https://github.com/anthropics/rattle.git; }
  git fetch -q --depth 1 origin $COMMIT; git checkout -q FETCH_HEAD
  (cd antt && cargo +$RUST build -q --release -p antt)
  mkdir -p ../antt/bin; cp antt/target/release/antt ../antt/bin/; cp -RL antt/lib antt/LICENSE antt/NOTICE.md ../antt/
  rm -rf antt/target; cd ../..
fi
echo "3 of 3: Caddle"; cargo +$RUST build -q --release
./caddle examples/block.step geo/req/volume.req && echo "installed. Try: ./caddle examples/planetary.step examples/sun-turns.req"
