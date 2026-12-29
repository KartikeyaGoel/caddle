#!/bin/sh
# the hand-written proofs, facts included, each from scratch: all.sh [way turn gears one]
cd "$(dirname "$0")/../.."; W=work/split; mkdir -p $W work/five target
C="python3 tools/capped.py ${GB:-8} 300"
read_(){ [ -f work/$1.txt ] || python3 -c "import sys; sys.path.insert(0, 'tools'); import strangers; strangers.read('examples/$1.step', 'work/$1.txt')" > /dev/null; }
facts(){ read_ $2; rm -f $W/$1.antt; KEEP=$W/$1.antt $C sh geo/check.sh work/$2.txt $3 60 | tail -1; }
try(){ SHOW=${SHOW:-6} $C sh geo/test/try.sh "$@"; }
for t in ${*:-way turn gears one}; do case $t in
  way) facts way block geo/test/way.req; try way geo/test/Way.antt $W/way.antt;;
  turn) facts room gearbox geo/req/gearbox/room.req; try turn geo/test/Turn.antt $W/room.antt;;
  gears) facts pinion gearbox geo/test/pinion.req; facts wheel gearbox geo/test/wheel.req; try gears geo/test/Gears.antt $W/pinion.antt $W/wheel.antt;;
  one) facts one block geo/test/plain.req; python3 tools/hook.py $W/one.antt $W/hook.antt; USES=geo/test/One.antt try one $W/hook.antt $W/one.antt;;
esac; done
