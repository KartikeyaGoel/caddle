"""Reads every body of many STEP files made by others, each file in its own process.
  strangers.py FOLDER SECONDS [NAME...]     FOLDER/<name>/<file>.st*p; writes work/read/<name>.txt and work/read/<name>.json
A body that is refused is counted with its reason, never left out in silence."""
import glob, io, json, os, sys, time
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import step
from OCC.Core.Bnd import Bnd_Box
from OCC.Core.BRepBndLib import brepbndlib
from OCC.Core.BRepGProp import brepgprop
from OCC.Core.GProp import GProp_GProps


def read(path, out):
    t = time.time(); r = {"file": path, "bodies": []}
    try: shape = step.load(path); bodies = step.solids(shape)
    except Exception as e: r["error"] = f"{type(e).__name__}: {e}"[:200]; return r
    r["load"] = time.time() - t; r["loose"] = len(list(step.faces(shape))) - sum(len(list(step.faces(b))) for b in bodies)
    with open(out, "w") as fh:
        for i, b in enumerate(bodies):
            t = time.time(); s = io.StringIO(); g, box = GProp_GProps(), Bnd_Box(); brepgprop.VolumeProperties(b, g, 1e-6); brepbndlib.AddOptimal(b, box, False, False)
            x = {"faces": len(list(step.faces(b))), "volume": g.Mass(), "centre": step.xyz(g.CentreOfMass()), "box": box.Get()}
            try: print("S", file=s); x["gap"] = step.export_solid(b, s); fh.write(s.getvalue()); x["n"] = 1 + sum("n" in y for y in r["bodies"])
            except Exception as e: x["refused"] = f"{type(e).__name__}: {e}"[:200]
            x["secs"] = round(time.time() - t, 2); r["bodies"].append(x)
            json.dump(r, open(out[:-3] + "json", "w"))
    r["done"] = True
    return r


if __name__ == "__main__":
    folder, limit, only = sys.argv[1], float(sys.argv[2]), sys.argv[3:]
    os.makedirs("work/read", exist_ok=True)
    todo = sorted((os.path.getsize(p), p) for p in glob.glob(folder + "/*/*") if p.lower().endswith((".stp", ".step", ".p21")) and (not only or p.split("/")[-2] in only))
    live, W = {}, int(os.environ.get("W", 4))
    while todo or live:
        while todo and len(live) < W:
            _, p = todo.pop(0); name = p.split("/")[-2]; out = f"work/read/{name}.txt"; pid = os.fork()
            if pid == 0:
                os.dup2(os.open(os.devnull, os.O_WRONLY), 1)
                r = read(p, out); json.dump(r, open(out[:-3] + "json", "w")); os._exit(0)
            live[pid] = (name, time.time())
        pid, st = os.waitpid(-1, os.WNOHANG)
        if pid:
            name, t = live.pop(pid)
            try: r = json.load(open(f"work/read/{name}.json"))
            except Exception: r = {"bodies": []}
            why = {}
            for b in r["bodies"]:
                if "refused" in b: why[b["refused"]] = why.get(b["refused"], 0) + 1
            print(f"{name:28} {sum('n' in b for b in r['bodies']):4} of {len(r['bodies']):4} bodies, {sum(b['faces'] for b in r['bodies']):6} faces, {time.time() - t:5.1f} s", "" if r.get("done") or "error" in r else "STOPPED" if st else "", r.get("error", ""), "loose %d" % r["loose"] if r.get("loose") else "", why or "", flush=True)
        for q, (name, t) in list(live.items()):
            if time.time() - t > limit: os.kill(q, 9); live[q] = (name, t)
        time.sleep(.05)
