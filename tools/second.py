"""Checks the reader by a second method: the pieces exactly as the logic gets them, against the STEP file's own surfaces.
  second.py [NAME...]      for files read by strangers.py; writes work/second/<name>.json
Volume and area by Gauss points on the pieces, against OpenCASCADE's own integrals; places by their distance from the STEP
surface; directions by stepping 0.002 mm out of and into the material, and 0.0002 mm where that says wrong (an edge or a thin
place can be nearer than the step); those still flagged are compared with the outward direction of the file's own face there. OpenCASCADE's volume integral is itself off on some bodies: where the two differ by more than
1e-5, the volume within the file's own faces is integrated point by point, and that counts. Both sides rest on OpenCASCADE to parse the file."""
import glob, json, math, os, re, subprocess, sys, tempfile, time
from multiprocessing import Pool
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import numpy as np
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); UNIT = 1e6; POINTS = 60
X, W = np.polynomial.legendre.leggauss(8); X, W = (X + 1) / 2, W / 2
# six points of a triangle, exact to degree 4
RULE = [(w, np.roll([1 - 2 * a, a, a], k)) for w, a in ((.223381589678011, .445948490915965), (.109951743655322, .091576213509771)) for k in range(3)]


def pieces(path):
    """[weight, stretch, x, y, z, nx, ny, nz] of each piece, as coefficients for u, v in [0, 1]."""
    out = []
    for m in re.finditer(r"^piece\d+ = record\n.*?\}\n", open(path).read(), re.S | re.M):
        t = m.group(0); box = int(re.search(r"box = by (\d+)", t).group(1)); part = []
        for line in re.findall(r"(?:weight = |stretch = |^      \()(.*)$", t, re.M):
            rows, row, depth = [], None, 0
            for x in re.finditer(r"\(num (\d+) (\d+)\)|cons|nil", line):
                if x.group(0) == "cons": depth += 1; continue
                if x.group(0) == "nil":
                    if row is not None: rows.append(row); row = None
                    continue
                row = (row or []) + [int(x.group(1)) - int(x.group(2))]
            n = max(map(len, rows)); part.append([[(r + [0] * n)[j] * box ** (i + j) for j in range(n)] for i, r in enumerate(rows)])
        def scaled(group):                # numbers of hundreds of digits: divide a group by one power of two
            k = max(0, max(abs(c).bit_length() for p in group for r in p for c in r) - 900); return [np.array([[float(c >> k) for c in r] for r in p]) for p in group]
        a, b = scaled([part[0], *part[2:5]]), scaled([part[1], *part[5:8]]); out.append([a[0], b[0], *a[1:], *b[1:]])
    return out


def at(p, u, v):
    f = [np.einsum("i...,ij,j...->...", np.array([u**i for i in range(q.shape[0])]), q, np.array([v**j for j in range(q.shape[1])])) for q in p]
    return np.array(f[2:5]) / f[0] / UNIT, np.array(f[5:8]) / f[1]


def body(job):
    import step
    from OCC.Core.BRep import BRep_Builder
    from OCC.Core.BRepBuilderAPI import BRepBuilderAPI_MakeVertex
    from OCC.Core.BRepClass3d import BRepClass3d_SolidClassifier
    from OCC.Core.BRepExtrema import BRepExtrema_DistShapeShape
    from OCC.Core.BRep import BRep_Tool
    from OCC.Core.BRepMesh import BRepMesh_IncrementalMesh
    from OCC.Core.TopLoc import TopLoc_Location
    from OCC.Core.BRepGProp import brepgprop
    from OCC.Core.GProp import GProp_GProps
    from OCC.Core.TopAbs import TopAbs_IN, TopAbs_ON, TopAbs_OUT, TopAbs_REVERSED
    from OCC.Core.BRepAdaptor import BRepAdaptor_Surface
    from OCC.Core.BRepClass import BRepClass_FaceClassifier
    from OCC.Core.BRepTools import breptools
    from OCC.Core.ShapeAnalysis import ShapeAnalysis_Surface
    from OCC.Core.ShapeAnalysis import ShapeAnalysis_ShapeTolerance
    from OCC.Core.TopoDS import TopoDS_Compound
    from OCC.Core.BRepBuilderAPI import BRepBuilderAPI_Transform
    from OCC.Core.gp import gp_Pnt, gp_Pnt2d, gp_Trsf, gp_Vec
    name, path, wanted = job; solids = step.solids(step.load(path)); out = []; blocks = ("\n" + open(f"{ROOT}/work/read/{name}.txt").read()).split("\nS\n")
    for i, n in wanted:
        s = solids[i]; r = {"body": i, "n": n}; out.append(r)
        def ask(text):
            with tempfile.TemporaryDirectory() as d:
                open(f"{d}/r", "w").write(text); open(f"{d}/t", "w").write("S\n" + blocks[n].rstrip() + "\n")       # this body alone
                cap = [sys.executable, f"{ROOT}/tools/capped.py", "4", "200"] if len(blocks[n]) > 2e6 else []        # large ones one at a time, under a memory limit
                q = subprocess.run(cap + [f"{ROOT}/target/release/geo", f"{d}/t", f"{d}/r", "20", f"{d}/o"], capture_output=True, text=True)
                return pieces(f"{d}/o") if q.returncode == 0 else r.update(error=(q.stdout + q.stderr)[-200:])
        # the logic gets pieces with a direction, and for totals pieces with the area they span
        ps, spans = ask(f"require every p: x(p) > -1000000 mm"), ask(f"require total V = dot(p, area(p)) over p: V > -1000000000000000 mm^3")
        if not ps or not spans: r.setdefault("error", "no pieces"); continue
        area = vol = 0.0; mid = np.mean([at(p, .5, .5)[0] for p in spans], 0); u, v = np.meshgrid(X, X, indexing="ij"); w = np.outer(W, W)
        for p in spans:
            x, a = at(p, u, v); area += (np.sqrt((a**2).sum(0)) * w).sum(); vol += (((x - mid[:, None, None]) * a).sum(0) * w).sum() / 3
        G, H = GProp_GProps(), GProp_GProps(); brepgprop.SurfaceProperties(s, G, 1e-7); T = gp_Trsf(); T.SetTranslation(gp_Vec(*map(float, -mid)))
        # about the same point as ours: where a file's faces miss each other, the integral depends on it
        brepgprop.VolumeProperties(BRepBuilderAPI_Transform(s, T, True).Shape(), H, 1e-7)
        skin, add = TopoDS_Compound(), BRep_Builder(); add.MakeCompound(skin)       # of a solid itself, inner points would be 0 away
        for f in step.faces(s): add.Add(skin, f)
        rng = np.random.default_rng(1); far = 0.0; wrong = unsure = flagged = 0; c = BRepClass3d_SolidClassifier(s)
        def where(x): c.Perform(gp_Pnt(*map(float, x)), 1e-7); return c.State()       # in, out, or on: within the file's own gap, so undecided
        def on_faces(x, reach):             # the file's own faces within reach of x: how far each is, and its outward direction there
            found = []
            for f in step.faces(s):
                q = ShapeAnalysis_Surface(BRep_Tool.Surface(f)); p = q.ValueOfUV(gp_Pnt(*map(float, x)), 1e-7)
                if q.Gap() > reach: continue
                # angles come round again: ask at every turn whether the place is in the face
                a = BRepAdaptor_Surface(f); u0, u1, v0, v1 = breptools.UVBounds(f)
                turns = lambda c, lo, hi, per: [c + k * per for k in range(math.floor((lo - c) / per), math.ceil((hi - c) / per) + 1)]        # a face can wind round many times
                us = turns(p.X(), u0, u1, a.UPeriod()) if a.IsUPeriodic() else [p.X()]; vs = turns(p.Y(), v0, v1, a.VPeriod()) if a.IsVPeriodic() else [p.Y()]
                at_ = next(((i, j) for i in us for j in vs if BRepClass_FaceClassifier(f, gp_Pnt2d(i, j), 1e-7).State() in (TopAbs_IN, TopAbs_ON)), None)
                if not at_: continue
                P, U, V = gp_Pnt(), gp_Vec(), gp_Vec(); a.D1(*at_, P, U, V); m = U.Crossed(V); k = m.Magnitude() * (-1 if f.Orientation() == TopAbs_REVERSED else 1)
                found.append((q.Gap(), [c / k for c in (m.X(), m.Y(), m.Z())] if abs(k) > 1e-12 else None))
            return found
        inside = lambda x: min((g for g, _ in on_faces(x, 1e9)), default=1e9)     # OpenCASCADE's distance forgets that angles come round again
        def on_the_faces(d):
            """The volume within the file's own faces, about the same point as ours. A mesh says only which part of a face is used; places and
            directions are asked of the face itself. The mesh's own corners would not do: along an edge they lie on the edge's curve, which
            misses the face by the file's gap, and on a large flat triangle that moves the whole face."""
            breptools.Clean(s); BRepMesh_IncrementalMesh(s, d, False, .05, True); total = 0.0; P, U, V = gp_Pnt(), gp_Vec(), gp_Vec()
            for f in step.faces(s):
                t = BRep_Tool.Triangulation(f, TopLoc_Location()); a = BRepAdaptor_Surface(f); part = 0.0
                q = np.array([t.UVNode(i).Coord() for i in range(1, t.NbNodes() + 1)])
                for i in range(1, t.NbTriangles() + 1):
                    A, B, C = q[np.array(t.Triangle(i).Get()) - 1]; size = abs((B[0] - A[0]) * (C[1] - A[1]) - (B[1] - A[1]) * (C[0] - A[0])) / 2
                    for w3, l in RULE:
                        a.D1(*map(float, l @ (A, B, C)), P, U, V); part += w3 * size * float(np.dot(np.array(P.Coord()) - mid, U.Crossed(V).Coord()))
                total += part * (-1 if f.Orientation() == TopAbs_REVERSED else 1) / 3
            return total
        mine, true = vol / UNIT**2, H.Mass()
        if abs(mine / true - 1) > 1e-5:        # is it ours or the integral that is off? The file's own faces decide
            d = max(2e-6 * float(np.ptp([at(p, .5, .5)[0] for p in spans], 0).max()), 2e-5); r.update(integral=true, coarse=on_the_faces(8 * d)); true = on_the_faces(d)
        for k in rng.integers(0, len(ps), POINTS):
            x, a = at(ps[k], *rng.random(2)); a /= max(np.linalg.norm(a), 1e-300)
            d = BRepExtrema_DistShapeShape(BRepBuilderAPI_MakeVertex(gp_Pnt(*map(float, x))).Vertex(), skin).Value(); far = max(far, d if d < 1e-4 else min(d, inside(x))); o, i_ = where(x + 2e-3 * a), where(x - 2e-3 * a)
            if o == TopAbs_IN or i_ == TopAbs_OUT: o, i_ = where(x + 2e-4 * a), where(x - 2e-4 * a)
            if o == TopAbs_IN or i_ == TopAbs_OUT:
                flagged += 1; m = [float(np.dot(n_, a)) for _, n_ in on_faces(x, 1e-4) if n_ is not None]; wrong += not m or max(m) < .999        # the last word is the file's own surface
            unsure += not (o == TopAbs_OUT and i_ == TopAbs_IN)
        r.update(pieces=len(ps), volume=vol / UNIT**2, true_volume=true, area=area / UNIT**2, true_area=G.Mass(), far=far, flagged=flagged, wrong=int(wrong), unsure=int(unsure - flagged), gap=ShapeAnalysis_ShapeTolerance().Tolerance(s, 1))       # gap: the widest its faces miss each other by, as the file is read
    return name, out


if __name__ == "__main__":
    os.makedirs(f"{ROOT}/work/second", exist_ok=True); jobs = []; got = {}
    for j in sorted(glob.glob(f"{ROOT}/work/read/*.json")):
        name = os.path.basename(j)[:-5]; r = json.load(open(j))
        if sys.argv[1:] and name not in sys.argv[1:]: continue
        w = [(i, b["n"]) for i, b in enumerate(r["bodies"]) if "n" in b]; jobs += [(name, r["file"], w[k:k + 40]) for k in range(0, len(w), 40)]
    with Pool(int(os.environ.get("W", 3))) as pool:
        for name, out in pool.imap_unordered(body, jobs):
            got.setdefault(name, []).extend(out); json.dump(got[name], open(f"{ROOT}/work/second/{name}.json", "w"))
            ok = [r for r in out if "error" not in r]; rel = lambda k: max((abs(r[k] / r["true_" + k] - 1) for r in ok), default=0)
            print(f"{name:28} {len(ok):4} of {len(out):4} bodies: volume off by {rel('volume'):.0e}, area {rel('area'):.0e}, points {max((r['far'] for r in ok), default=0):.1e} mm (the file's own gaps {max((r['gap'] for r in ok), default=0):.1e}), of {POINTS * len(ok)} directions {sum(r['flagged'] for r in ok)} flagged, {sum(r['wrong'] for r in ok)} wrong, {sum(r['unsure'] for r in ok)} undecided", next((r["error"] for r in out if "error" in r), "")[:120], flush=True)
