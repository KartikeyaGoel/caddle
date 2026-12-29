"""Do the parts of an assembly run into each other? One claim for every two bodies whose boxes come within 0.05 mm.
  neighbours.py NAME OUT.jsonl [A-B...]     60 s to find and 120 s to check each, one at a time under a memory limit
The claim: the one body, shaved by DEPTH all over, does not run into the other. For every place on its skin, moved DEPTH inwards, no place
of the other's skin within REACH has it behind itself by more than 0.01 mm, unless another place there has it in front, or nearly (at an edge
that sticks out). A body that lies wholly inside the other's material is not caught by this. OpenCASCADE's volume of what two bodies share
is noted beside it, as a second opinion."""
import itertools, json, os, sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from claims import ROOT, one
DEPTH, REACH = os.environ.get("DEPTH", "0.05"), os.environ.get("REACH", "0.04")
claim = lambda a, b: f"""require every p on {a}: every q on {b}:
    let e = p - {DEPTH} mm * unit(p) - q:
    dot(e, e) > ({REACH} mm)^2
    or dot(e, unit(q)) > -0.01 mm
    or some r on {b}:
        let g = p - {DEPTH} mm * unit(p) - r:
        dot(g, g) < ({REACH} mm)^2 and dot(g, unit(r)) > -0.005 mm
"""


def shared(solids, i, j):
    from OCC.Core.BRepAlgoAPI import BRepAlgoAPI_Common
    from OCC.Core.BRepGProp import brepgprop
    from OCC.Core.GProp import GProp_GProps
    g = GProp_GProps(); brepgprop.VolumeProperties(BRepAlgoAPI_Common(solids[i], solids[j]).Shape(), g); return round(g.Mass(), 5)


if __name__ == "__main__":
    import step
    name, out, only = sys.argv[1], sys.argv[2], sys.argv[3:]
    r = json.load(open(f"{ROOT}/work/read/{name}.json")); solids = step.solids(step.load(r["file"])); done = {json.loads(l)["pair"] for l in open(out)} if os.path.exists(out) else set()
    B = [(i, b) for i, b in enumerate(r["bodies"]) if "n" in b]
    for (i, a), (j, b) in itertools.combinations(B, 2):
        pair = f"{a['n']}-{b['n']}"
        if pair in done or only and pair not in only or not all(a["box"][k] < b["box"][k + 3] + .05 and b["box"][k] < a["box"][k + 3] + .05 for k in range(3)): continue
        x = {"name": name, "pair": pair, "shared": shared(solids, i, j)}
        for m, k in ((a["n"], b["n"]), (b["n"], a["n"])):      # either way round will do
            if x.get("logic") != "accepted": x.update(one(f"{ROOT}/work/read/{name}.txt", claim(m, k)), shaved=m)
        with open(out, "a") as f: f.write(json.dumps(x) + "\n")
        print(f"{pair:8} {x['finder']:16} {x['find']:5} s {x.get('logic', ''):14} {x.get('check', '')} s, {max(x['find_gb'], x.get('check_gb', 0))} GB, shared {x['shared']} mm^3", (x.get("said") or "").strip().replace("\n", " | ")[-200:], flush=True)
