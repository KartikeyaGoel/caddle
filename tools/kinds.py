"""Many kinds of requirement on parts by strangers, each in a true and a false version.
  kinds.py OUT.jsonl [WORD...]      60 s to find and 120 s to check each; only the kinds with one of the WORDs in their name"""
import json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from claims import ROOT, one
from neighbours import claim as apart
hole = lambda x, y, a, b, far: f"""require every p:
  let r2 = (x(p) - {x} mm)^2 + (y(p) - {y} mm)^2:
  r2 > ({a} mm)^2 and (r2 < ({b} mm)^2 or r2 > ({far} mm)^2 or z(n(p))^2 > 0.4 * dot(n(p), n(p)))
"""
six = lambda big, r, turn: "require every p:\n  " + " and ".join(f"(y(p) - {big * c:.4f} mm)^2 + (z(p) - {big * s:.4f} mm)^2 > ({r} mm)^2" for c, s in
    [(__import__("math").cos(__import__("math").radians(30 + 60 * k + turn)), __import__("math").sin(__import__("math").radians(30 + 60 * k + turn))) for k in range(6)]) + "\n"
print_ = lambda c: f"require every p: z(p) < 0.001 mm or z(n(p)) > 0 or z(n(p))^2 < {c} * dot(n(p), n(p))\n"
reach = lambda axis, a, b: f"""require every p q:
  {axis}(n(p)) > 0 and {axis}(n(p))^2 > 0.0001 * dot(n(p), n(p)) and {axis}(n(q)) < 0 and {axis}(n(q))^2 > 0.0001 * dot(n(q), n(q)) implies
  ({a}(q) - {a}(p))^2 + ({b}(q) - {b}(p))^2 > (0.001 mm)^2 or {axis}(q) < {axis}(p) + 0.01 mm
"""
centre = lambda a, b: f"require total M = x(p)^2 * x(area(p)) / 2 over p: total V = dot(p, area(p)) / 3 over p: M > {a} mm * V and M < {b} mm * V\n"
spin = lambda c: f"require total A = x(p)^3 * x(area(p)) / 3 over p: total B = y(p)^3 * y(area(p)) / 3 over p: A < {c} * B and B < {c} * A\n"
ball = lambda r: f"require every t from -20 mm to 30 mm: every p: let d = p - (0 mm, 0 mm, t): dot(d, d) > ({r} mm)^2\n"
feet = lambda r: f"""require some p: some q: some r:
  z(p) < 0.001 mm and z(q) < 0.001 mm and z(r) < 0.001 mm and x(p) > {r} mm
  and x(q) < -{r / 2} mm and y(q) > {r * .866:.3f} mm and x(r) < -{r / 2} mm and y(r) < -{r * .866:.3f} mm
"""
driver = lambda r: f"require every p: z(p) < 7.001 mm or (x(p) - 20 mm)^2 + y(p)^2 > ({r} mm)^2\n"
cutter = lambda r: f"""require every p q:
  let c = p + {r} mm * unit(p):
  z(n(p))^2 > 0.0001 * dot(n(p), n(p)) or (x(q) - x(c))^2 + (y(q) - y(c))^2 > ({r - .02:.3f} mm)^2
"""
gap = lambda a, b, g: f"require every p on {a}: every q on {b}: dot(q - p, q - p) > ({g} mm)^2\n"
turning = lambda r: f"require every p: x(p)^2 + y(p)^2 < ({r} mm)^2\n"
bends = lambda c: f"require every p: z(n(p))^2 > {c} * dot(n(p), n(p)) or z(n(p))^2 < 0.0001 * dot(n(p), n(p))\n"
MESH = open(f"{ROOT}/geo/req/strangers/gm100-mesh.req").read()      # the false one: the pinion 0.2 mm out of place
KINDS = [
    ("hole size", "trefoil-flange", hole("20", "0", 7.49, 7.51, 8.6), hole("20", "0", 7.55, 7.6, 8.6)),
    ("hole pattern", "cax-io1-cocreate", six(37.5, 3.49, 0), six(37.5, 3.49, 0.5)),
    ("overhang when printed", "trefoil-flange", print_(.51), print_(.49)),
    ("tool reach from above", "trefoil-flange", reach("z", "x", "y"), None),
    ("tool reach from the side", "trefoil-flange", None, reach("x", "y", "z")),
    ("centre of gravity", "trefoil-flange", centre(-0.1, 0.1), centre(0.1, 0.5)),
    ("moments of inertia alike", "trefoil-flange", spin(1.01), None),
    ("moments of inertia alike, on another", "tabbed-corner-bracket", None, spin(1.002)),
    ("a ball slides through", "trefoil-flange", ball(7.45), ball(7.55)),
    ("stands on three feet", "trefoil-flange", feet(18), feet(32)),
    ("room for the driver", "trefoil-flange", driver(9), None),
    ("cutter fits every corner", "trefoil-flange", cutter(2), cutter(12)),
    ("clears a housing as it turns", "hd17-flexspline", turning(16.61), turning(16.5)),
    ("only flat or upright faces", "tab-washer-din463", bends(.9999), None),
    ("only flat or upright faces, on another", "trefoil-flange", None, bends(.9999)),
    ("two parts keep apart", "gm100-gearmotor", gap(1, 11, 0.02), gap(1, 9, 0.02)),
    ("gears mesh through a tooth", "gm100-gearmotor", MESH, MESH.replace("mm * unit(p)) - 0 mm:\n", "mm * unit(p)) - 0.2 mm:\n", 1)),
    ("two parts share no space", "gm100-gearmotor", apart(1, 9), apart(1, 12)),
]
if __name__ == "__main__":
    out, words = sys.argv[1], sys.argv[2:]
    for kind, part, yes, no in KINDS:
        if words and not any(w in kind for w in words): continue
        for text, true in ((yes, True), (no, False)):
            if not text: continue
            r = {"kind": kind, "part": part, "true": true, **one(f"{ROOT}/work/read/{part}.txt", text)}
            if r.get("logic") == "accepted" and (r["finder"] == "proven") != true: r["WRONG"] = True
            with open(out, "a") as f: f.write(json.dumps(r) + "\n")
            print(f"{kind:38} {part:22} {str(true):5} {r['finder']:16} {r['find']:5} s {r.get('logic', ''):12} {r.get('check', '')} s", "WRONG" if "WRONG" in r else "", (r.get("said") or "").strip().replace("\n", " | ")[-230:], flush=True)
