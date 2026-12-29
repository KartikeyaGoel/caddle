"""False versions of the hand-written claims and forged certificates: each must be refused, and for being false.
  false.py [NAME...]      after all.sh, whose facts it uses. Every one is made from the true proof as it stands, by one change."""
import os, re, subprocess, sys
sys.path.insert(0, "tools"); W = "work/split"; T = "geo/test"; OUT = "work/five/false"; read = lambda p: open(p).read()


def swap(path, *pairs):
    s = read(path)
    for a, b in pairs: assert a in s, (path, a); s = s.replace(a, b)
    return s


def hook():
    import hook as h; s = read(f"{W}/hook-c.antt"); m = re.search(r"(steps =\n)(.*?)(\n\n)", s, re.S); steps = re.split(r"\n\s*∷ (?=step )", m[2].strip())
    ends = re.match(r"(.*\S)\s*(∷ \[\])\s*$", steps[-1], re.S); steps[-1] = ends[1]; tail = ends[2]
    def put(steps, s=s): return s.replace(m[0], m[1] + "    " + "\n      ∷ ".join(steps) + "\n      " + tail + m[3])
    leaf = lambda t, p=(): [p] if t == ["leaf", "piece0"] else [] if t[0] == "leaf" else leaf(t[1], p + ("false",)) + leaf(t[2], p + ("true",))
    path = lambda p: "(" + " ∷ ".join([*p, "[]"]) + ")"; home = leaf(h.read(f"{W}/one-c.antt")[1])[0]
    def scrap(off):         # one more piece, `off` millionths of a mm from the first
        more = [re.sub(r"\((true|false) ∷", r"(false ∷ \1 ∷", x) for x in steps] + [f"step {path(('false', *home))} (on_ 0 (on_ 0 end)) {path(('true',))} (on_ 0 (on_ 0 end))"]; t = put(more)
        t = t.replace("steps : List", f"""abbrev scrap : Piece
scrap = record {{ box = piece0.box; weight = piece0.weight; stretch = piece0.stretch
  ; part_of = six (add (piece0.part_of x) (scale {off} piece0.weight)) (piece0.part_of y) (piece0.part_of z) (piece0.part_of nx) (piece0.part_of ny) (piece0.part_of nz) }}

abbrev whole_part : Tree
whole_part = fork body0 (leaf scrap)

steps : List""", 1)
        t = re.sub(r"(hangs steps|OnePiece R|one_piece R steps) body0", r"\1 whole_part", t)
        return re.sub(r"(from geo.Facts1_0 use body_0)", r"\1, piece0", t).replace("from geo.Shape use six", "from geo.Shape use six, Piece, Tree, fork, leaf, x, y, z, nx, ny, nz")
    k = len(steps) // 2; bent = re.sub(r"on_ (\d+)", lambda x: f"on_ {(int(x[1]) + 8388608) % 16777217}", steps[k], count=1)
    return {"drop": put(steps[:k] + steps[k + 1:]), "forge": put(steps[:k] + [bent] + steps[k + 1:]), "scrap": scrap(100000000), "touching": scrap(100)}


MADE = {
    "Way": lambda: swap(f"{T}/Way.antt", ("whole 16000000000000", "whole 26010000000000")),                      # a ball of 5.1 mm, not 4
    "Errors": lambda: swap(f"{T}/Errors.antt", ("whole 400000000", "whole 900000000")),                          # errors of 0.03 mm, not 0.02
    "Turn": lambda: swap(f"{T}/Turn.antt", ("whole 8410000000000", "whole 9000000000000")),                      # 3 mm away, not 2.9
    "Gears": lambda: swap(f"{T}/Gears.antt", ("turned (whole 50000000) c (neg s) (turned (whole 50000000) c (neg s) q)", "turned (whole 50000000) c s (turned (whole 50000000) c s q)")),    # both turn the same way
    "axiom": lambda: "from reals.Field.CompleteField use OrderedField\naxiom cheat : ⊥\n",
}
FACTS = {"Way": ["way"], "Errors": ["apart"], "Turn": ["room"], "Gears": ["pinion", "wheel"]}
bad = 0; os.makedirs(OUT, exist_ok=True)
for n in sys.argv[1:] or [*MADE, "drop", "forge", "scrap", "touching"]:
    text = MADE[n]() if n in MADE else hook()[n]; open(f"{OUT}/{n}.antt", "w").write(text); one = n not in FACTS
    q = subprocess.run(["python3", "tools/capped.py", "5", "200", "sh", f"{T}/try.sh", f"f-{n}", f"{OUT}/{n}.antt", *[f"{W}/{f}.antt" for f in (["one-c"] if one else FACTS[n])]], capture_output=True, text=True, env=dict(os.environ, SHOW="40", **({"USES": f"{T}/One.antt"} if one else {})))
    said = q.stdout + q.stderr; ok = "ACCEPTED" in said; stale = re.search(r": (Scope|Parse|Syntax)", said)
    fine = ok if n == "touching" else ("REFUSED" in said and not stale); bad += not fine          # `touching` is true: it shows that `scrap` fails by its place alone
    why = [l for l in said.splitlines() if re.search(r"^Test.antt:\d+:\d+: ", l)]
    print(f"{n:9} {'as it should be' if fine else 'NOT AS IT SHOULD BE'}: {'accepted' if ok else 'refused'}  {re.search(r'assumed: \d+', said).group(0) if 'assumed' in said else said[-300:]}\n            " + "\n            ".join(l[:230] for l in why[:2]), flush=True)
sys.exit(bad > 0)
