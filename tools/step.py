"""STEP file -> kernel input, plus an independent ray-shooting measurement.

What the kernel gets is patches (rational Bezier) and outlines. A surface moved along its normal is matched
by such patches too (`pushed`). Three rules make the reader answer for itself. A file that
breaks one is refused, never passed on:
1. Same shape: `same` bounds the distance between each patch and the STEP surface everywhere.
2. Right outline: `outline` bounds how far each straight piece is from the true edge curve.
3. Nothing missing: `export_solid` checks that patches tile each face's range, outlines
   close, and every edge is used by exactly two faces, in opposite directions. The outline
   of a face fixes the face, so the faces then form a closed skin. How far two faces
   disagree about a shared edge is measured and passed on as the file's own gap: no wall
   thinner than that can be proven.
   No face may be left over, and exactly one skin may enclose material, the rest voids."""
import bisect, math, random
import numpy as np
from OCC.Core.Bnd import Bnd_Box
from OCC.Core.BRepBndLib import brepbndlib
from OCC.Core.BRep import BRep_Builder, BRep_Tool
from OCC.Core.BRepAdaptor import BRepAdaptor_Curve2d, BRepAdaptor_Surface
from OCC.Core.BRepClass import BRepClass_FaceClassifier
from OCC.Core.BRepBuilderAPI import BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon, BRepBuilderAPI_MakeSolid, BRepBuilderAPI_MakeVertex, BRepBuilderAPI_Sewing
from OCC.Core.BRepCheck import BRepCheck_NoError, BRepCheck_Shell
from OCC.Core.BRepLib import breplib
from OCC.Core.BRepGProp import brepgprop
from OCC.Core.GProp import GProp_GProps
from OCC.Core.BRepExtrema import BRepExtrema_DistShapeShape
from OCC.Core.BRepTools import BRepTools_WireExplorer, breptools
from OCC.Core.Geom import Geom_BezierSurface, Geom_OffsetSurface, Geom_RectangularTrimmedSurface
from OCC.Core.GeomAbs import GeomAbs_CN
from OCC.Core.GeomAdaptor import GeomAdaptor_Surface
from OCC.Core.GeomConvert import GeomConvert_BSplineSurfaceToBezierSurface, geomconvert
from OCC.Core.IntCurvesFace import IntCurvesFace_ShapeIntersector
from OCC.Core.ShapeUpgrade import ShapeUpgrade_UnifySameDomain
from OCC.Core.TColgp import TColgp_Array2OfPnt
from OCC.Core.STEPCAFControl import STEPCAFControl_Reader
from OCC.Core.STEPControl import STEPControl_Reader
from OCC.Core.TDF import TDF_Label, TDF_LabelSequence
from OCC.Core.TDocStd import TDocStd_Document
from OCC.Core.TopLoc import TopLoc_Location
from OCC.Core.XCAFDoc import XCAFDoc_DocumentTool
from OCC.Core.TColStd import TColStd_Array1OfReal
from OCC.Core.TopAbs import TopAbs_EDGE, TopAbs_FACE, TopAbs_IN, TopAbs_REVERSED, TopAbs_SHELL, TopAbs_SOLID, TopAbs_WIRE
from OCC.Core.TopExp import TopExp_Explorer, topexp
from OCC.Core.TopTools import TopTools_IndexedMapOfShape
from OCC.Core.TopoDS import TopoDS_Compound, topods
from OCC.Core.gp import gp_Ax2, gp_Dir, gp_Lin, gp_Pnt, gp_Pnt2d, gp_Vec

TRIM = 0.0005  # mm; export_solid follows outlines closer than this, by the size of the part
EDGE = 0.01  # mm
SLACK = 4  # for the rare outline curve that is no polynomial: arcs of at most 1/8 of it, degree 8
SAME = 1e-6  # mm, allowed distance between a STEP surface and its patches


def load(path):
    r = STEPControl_Reader()
    if r.ReadFile(path) != 1:
        raise ValueError("unreadable STEP file: " + path)
    r.TransferRoots()
    return facets(r.OneShape())


def facets(shape):
    """A body may also be stored as triangles. Each becomes a flat face, so that it is a body like any other."""
    if all(BRep_Tool.Surface(f) is not None for f in faces(shape)): return shape
    out, add, e = TopoDS_Compound(), BRep_Builder(), TopExp_Explorer(shape, TopAbs_SOLID); add.MakeCompound(out)
    def body(x):
        if all(BRep_Tool.Surface(f) is not None for f in faces(x)): return x
        sew = BRepBuilderAPI_Sewing(1e-6)
        for f in faces(x):
            at = TopLoc_Location(); mesh = BRep_Tool.Triangulation(f, at)
            if BRep_Tool.Surface(f) is not None: sew.Add(f); continue
            if mesh is None: raise ValueError("a face has neither a surface nor triangles")
            for i in range(1, mesh.NbTriangles() + 1):
                p = [mesh.Node(k).Transformed(at.Transformation()) for k in mesh.Triangle(i).Get()]
                if gp_Vec(p[0], p[1]).Crossed(gp_Vec(p[0], p[2])).Magnitude() < 1e-12: continue
                sew.Add(BRepBuilderAPI_MakeFace(BRepBuilderAPI_MakePolygon(*p, True).Wire(), True).Face())
        sew.Perform(); same_ = ShapeUpgrade_UnifySameDomain(sew.SewedShape(), True, True, False); same_.Build(); return same_.Shape()
    while e.More(): add.Add(out, body(e.Current())); e.Next()
    e = TopExp_Explorer(shape, TopAbs_SHELL, TopAbs_SOLID)
    while e.More(): add.Add(out, body(e.Current())); e.Next()
    return out


def solids(shape):
    """Each body is its own part: a joint between two bodies is not a wall.
    A closed surface that the file does not mark as a solid is one all the same."""
    out = []
    e = TopExp_Explorer(shape, TopAbs_SOLID)
    while e.More(): out.append(topods.Solid(e.Current())); e.Next()
    e = TopExp_Explorer(shape, TopAbs_SHELL, TopAbs_SOLID)
    while e.More():
        s = topods.Shell(e.Current())
        if BRep_Tool.IsClosed(s) and BRepCheck_Shell(s).Closed() == BRepCheck_NoError:
            x = BRepBuilderAPI_MakeSolid(s).Solid(); breplib.OrientClosedSolid(x); out.append(x)
        e.Next()
    # A body holds a finite amount of material: one with a negative volume was written inside out.
    for i, x in enumerate(out):
        g = GProp_GProps(); brepgprop.VolumeProperties(x, g)
        if g.Mass() < 0: out[i] = topods.Solid(x.Reversed())
    if not out:
        raise ValueError("holds no solid: only open surfaces or curves, which enclose nothing")
    return out


def names(path):
    """What each body is called: the way down to it through the assemblies. In the order of `solids`."""
    doc, r = TDocStd_Document("XmlOcaf"), STEPCAFControl_Reader(); r.SetNameMode(True)
    if r.ReadFile(path) != 1 or not r.Transfer(doc): raise ValueError("unreadable STEP file: " + path)
    tool, out, roots = XCAFDoc_DocumentTool.ShapeTool(doc.Main()), [], TDF_LabelSequence()
    def walk(label, at, way):
        what, at = TDF_Label(), at.Multiplied(tool.GetLocation(label))
        if tool.GetReferredShape(label, what): way = way + [label.GetLabelName()]; label = what
        parts = TDF_LabelSequence()
        if tool.GetComponents(label, parts) and parts.Length():
            for i in range(1, parts.Length() + 1): walk(parts.Value(i), at, way)
        else:
            for x in solids(tool.GetShape(label)): out.append(("/".join(way or [label.GetLabelName()]), topods.Solid(x.Moved(at))))
    tool.GetFreeShapes(roots)
    for i in range(1, roots.Length() + 1): walk(roots.Value(i), TopLoc_Location(), [])
    def kind(x): g = GProp_GProps(); brepgprop.VolumeProperties(x, g); return (g.Mass(),) + xyz(g.CentreOfMass())
    known, named = [kind(x) for x in solids(load(path))], []
    for k in known:                     # two bodies in one place are alike: either name will do
        i = min(range(len(out)), key=lambda i: math.dist(kind(out[i][1])[1:], k[1:]) + abs(kind(out[i][1])[0] - k[0]) / (1 + abs(k[0])), default=None)
        if i is None or math.dist(kind(out[i][1])[1:], k[1:]) > 1e-5: raise ValueError("the names do not match the bodies")
        named.append(out.pop(i)[0])
    return named


def faces(shape):
    e = TopExp_Explorer(shape, TopAbs_FACE)
    while e.More():
        yield topods.Face(e.Current())
        e.Next()


def outward(face, s, u, v):
    p, a, b = gp_Pnt(), gp_Vec(), gp_Vec()
    s.D1(u, v, p, a, b)
    n = a.Crossed(b)
    if n.Magnitude() < 1e-12:
        return p, None
    n.Normalize()
    if face.Orientation() == TopAbs_REVERSED:
        n.Reverse()
    return p, n


def xyz(p):
    return (p.X(), p.Y(), p.Z())


def analytic(s):
    """Surface kind and parameters, from which the kernel derives normals."""
    k = int(s.GetType())
    if k == 0:
        return "plane", xyz(s.Plane().Axis().Direction())
    if k == 1:
        a = s.Cylinder().Axis()
        return "cyl", xyz(a.Location()) + xyz(a.Direction())
    if k == 2:
        c = s.Cone(); a = c.Axis()
        return "cone", xyz(a.Location()) + xyz(a.Direction()) + (c.SemiAngle(),)
    if k == 3:
        return "sphere", xyz(s.Sphere().Location())
    if k == 4:
        t = s.Torus(); a = t.Axis()
        return "torus", xyz(a.Location()) + xyz(a.Direction()) + (t.MajorRadius(),)
    return "spline", ()


def nodes(n):
    """n Chebyshev points on 0..1, ends included, and a bound for how much larger a
    polynomial of degree < n can be between them than at them (its Lebesgue constant)."""
    if n < 2: return [0.5], 1.0
    return [(1 - math.cos(math.pi * i / (n - 1))) / 2 for i in range(n)], 1 + 2 / math.pi * math.log(n)


def curved(knots, tan=math.tan, atan=math.atan, sign=1):
    """STEP angle -> parameter of the standard rational arc on each knot span, and back, and
    (slope, bend): how much a range is stretched at most, and how far from straight it maps.
    With tanh the same formula serves hyperbolas. Outside the knots nothing changes."""
    def span(x):
        i = min(max(bisect.bisect_right(knots, x) - 1, 0), len(knots) - 2)
        return knots[i], (knots[i + 1] - knots[i]) / 2
    def there(x):
        if not knots[0] < x < knots[-1]: return x
        a, h = span(x); return a + h * (1 + tan((x - a - h) / 2) / tan(h / 2))
    def back(x):
        if not knots[0] < x < knots[-1]: return x
        a, h = span(x); return a + h + 2 * atan(tan(h / 2) * ((x - a) / h - 1))
    def rate(x, a, h):
        t = tan((x - a - h) / 2); d = 1 + sign * t * t; k = h / (2 * tan(h / 2)); return k * d, abs(k * t * d)
    def stretch(x, y):
        cuts = [x] + [k for k in knots if x < k < y] + [y]; slope, bend, last, jump = 0.0, 0.0, None, 0.0
        for p, q in zip(cuts, cuts[1:]):
            m = (p + q) / 2
            if knots[0] < m < knots[-1]:
                a, h = span(m); e = [rate(z, a, h) for z in (p, q, min(max(a + h, p), q))]
            else: e = [(1.0, 0.0)] * 3
            slope = max(slope, *(z[0] for z in e)); bend = max(bend, *(z[1] for z in e))
            if last is not None: jump += abs(e[0][0] - last)
            last = e[1][0]
        return slope, bend * (y - x) ** 2 / 8 + jump * (y - x) / 4
    return there, back, stretch


STRAIGHT = (lambda x: x, lambda x: x, lambda x, y: (1.0, 0.0))


def outline(c, s, fu, fv):
    """An edge as straight pieces in patch parameters, each with a bound on its distance in
    parameters from the true edge, and short enough that this is within about TRIM mm.
    On one smooth piece the edge minus its chord is a polynomial (or a ratio of them) of
    known degree, so its values at that many points bound it everywhere."""
    k = c.NbIntervals(GeomAbs_CN); br = TColStd_Array1OfReal(1, k + 1); c.Intervals(br, GeomAbs_CN)
    kind = c.GetType(); deg = 1 if kind == 0 else c.Degree() * (1 + c.IsRational()) if kind in (5, 6) else 8
    x, lam = nodes(deg + 1); lam *= SLACK if kind not in (0, 5, 6) else 1
    if kind == 6 and c.IsRational() or kind == 5 and c.IsRational():
        w = c.BSpline() if kind == 6 else c.Bezier(); w = [w.Weight(i) for i in range(1, w.NbPoles() + 1)]; lam *= max(w) / min(w)
    # A circle or ellipse of (larger) radius R leaves a chord by at most R angle^2 / 8.
    round_ = c.Circle().Radius() if kind == 1 else c.Ellipse().MajorRadius() if kind == 2 else 0; x = [0.0, 0.5, 1.0] if round_ else x
    p = c.Value(br.Value(1)); out, dev, ts = [(fu[0](p.X()), fv[0](p.Y()))], [], [br.Value(1)]
    todo = [(br.Value(i), br.Value(i + 1)) for i in range(k, 0, -1)]
    if kind not in (0, 1, 2, 5, 6): todo = [(a + (b - a) * i / 8, a + (b - a) * (i + 1) / 8) for a, b in todo for i in range(7, -1, -1)]
    P, U, V = gp_Pnt(), gp_Vec(), gp_Vec()
    while todo:
        a, b = todo.pop(); q = [c.Value(a + (b - a) * i) for i in x]; g, h = q[0], q[-1]; lo, hi = g.Coord(), h.Coord()
        e = [round_ * (b - a) ** 2 / 8] * 2 if round_ else [lam * max(abs(z.Coord(i + 1) - lo[i] - (hi[i] - lo[i]) * t) for z, t in zip(q, x)) for i in (0, 1)]
        (r, bu), (k_, bv) = [f[2](min(lo[i], hi[i]) - e[i], max(lo[i], hi[i]) + e[i]) for i, f in ((0, fu), (1, fv))]
        m, n = (fu[0](h.X()), fv[0](h.Y())), out[-1]; m, n = abs(m[0] - n[0]), abs(m[1] - n[1])
        # Sliding along the chord is no error: compare at equal v or at equal u, whichever is closer.
        far = [(r * e[0] + x, k_ * e[1] + y) for x, y in ([(bu + bv * m / n, 0.0)] if n else []) + ([(0.0, bv + bu * n / m)] if m else [])] or [(r * e[0] + bu, k_ * e[1] + bv)]
        size, dv = 0.0, max(far[0])
        if any(map(any, far)):
            L = []
            for z in (g, q[len(q) // 2], h):
                s.D1(z.X(), z.Y(), P, U, V); L.append((U.Magnitude() / r, V.Magnitude() / k_))
            size, dv = min((max(x * a_ + y * b_ for a_, b_ in L), max(x, y)) for x, y in far)
        if size < TRIM: out.append((fu[0](h.X()), fv[0](h.Y()))); dev.append(dv); ts.append(b); continue
        if b - a < (br.Value(k + 1) - br.Value(1)) * 2.0 ** -40 or len(out) > 200000: raise ValueError("a trim edge is too intricate to follow within tolerance")
        n = min(max(math.ceil(math.sqrt(size / TRIM)), 2), 64); todo += [(a + (b - a) * i / n, a + (b - a) * (i + 1) / n if i < n - 1 else b) for i in range(n - 1, -1, -1)]
    return out, dev, ts


def trims(face, s, fu, fv, uses, edges, name=0):
    """Outlines of a face. Adds each edge's two sides to `uses`. Returns them with the
    largest step in mm between the end of one edge and the start of the next."""
    loops, step_, w = [], 0.0, TopExp_Explorer(face, TopAbs_WIRE)
    while w.More():
        wire = topods.Wire(w.Current()); w.Next(); pts, ends, n = [], [], 0
        e = BRepTools_WireExplorer(wire, face)
        while e.More():
            ed = e.Current(); c = BRepAdaptor_Curve2d(ed, face); back = ed.Orientation() == TopAbs_REVERSED; n += 1
            q, d, ts = outline(c, s, fu, fv)
            if not BRep_Tool.Degenerated(ed): uses.setdefault(edges.Add(ed), []).append((ed, back, c, s, ts, name))
            a, b = c.Value(ts[0]), c.Value(ts[-1]); ends.append((b, a) if back else (a, b))
            if back: q.reverse(); d.reverse()
            pts += [(u, v, x) for (u, v), x in zip(q, d)]; pts.append((*q[-1], 0.0))
            e.Next()
        m, x = 0, TopExp_Explorer(wire, TopAbs_EDGE)
        while x.More(): m += 1; x.Next()
        if m != n: raise ValueError("an outline does not run through all its edges")
        for (_, a), (b, _) in zip(ends, ends[1:] + ends[:1]):
            z = [s.Value(a.X() + (b.X() - a.X()) * i / 8, a.Y() + (b.Y() - a.Y()) * i / 8) for i in range(9)]
            step_ = max(step_, sum(p.Distance(q) for p, q in zip(z, z[1:])))
        if pts: loops.append(pts)
    return loops, step_


def cuts(a, b, angle, turn):
    """Pieces of at most 2 radians, or half a turn of any other closed surface."""
    n = math.ceil((b - a) / 2) if angle else max(1, math.ceil((b - a) / turn * 2 - 1e-9)) if turn else 1
    return [a + (b - a) * i / n for i in range(n)] + [b]


def grid(s, u):
    """Where the STEP surface changes formula."""
    n = (s.NbUIntervals if u else s.NbVIntervals)(GeomAbs_CN); a = TColStd_Array1OfReal(1, n + 1)
    (s.UIntervals if u else s.VIntervals)(a, GeomAbs_CN); return [a.Value(i) for i in range(1, n + 2)]


def same(s, out, fu, fv, stop=math.inf):
    """Bound in mm for the distance between patches and STEP surface, everywhere.
    In patch parameters both are ratios of polynomials with the patch's degrees p, q. So is
    their difference, with degrees 2p, 2q, and values at (2p+1)(2q+1) points bound it.
    That needs every change of formula in the STEP surface to be a patch border."""
    worst = 0.0
    for a, b, c, d, z in out:
        x, k = nodes(2 * z.UDegree() + 1); y, l = nodes(2 * z.VDegree() + 1)
        w = [z.Weight(i, j) for i in range(1, z.NbUPoles() + 1) for j in range(1, z.NbVPoles() + 1)]; k *= l * (max(w) / min(w)) ** 2
        us, vs = [fu[1](a + (b - a) * i) for i in x], [fv[1](c + (d - c) * j) for j in y]
        worst = max(worst, k * max(s.Value(u, v).Distance(z.Value(i, j)) for u, i in zip(us, x) for v, j in zip(vs, y)))
        if worst > stop: break
    return worst


def patches(face, raw, s):
    """Patches covering all the face uses of surface `raw`, maps between STEP and patch
    parameters, and the proved distance between the two."""
    kind = int(s.GetType()); (u0, u1, v0, v1), a = breptools.UVBounds(face), raw.Bounds()
    # A face may use more than one turn of a closed surface: cover all of what it uses.
    if not raw.IsUPeriodic(): u0, u1 = max(u0, a[0]), min(u1, a[1])
    if not raw.IsVPeriodic(): v0, v1 = max(v0, a[2]), min(v1, a[3])
    # A face without any area still has to be there: the skin closes through it.
    if u1 - u0 < 1e-7: u0, u1 = max(u0 - 1e-4, a[0]), min(u1 + 1e-4, a[1])
    if v1 - v0 < 1e-7: v0, v1 = max(v0 - 1e-4, a[2]), min(v1 + 1e-4, a[3])
    # An end that is a border of formulas but for rounding: no sliver beyond it (`widen` measures what that leaves out).
    def snap(a, b, u, t):
        k = [x + t * i for x in grid(s, u) for i in (range(math.floor((a - x) / t), math.ceil((b - x) / t) + 1) if t else (0,))]
        return [min([x for x in k if abs(x - y) < 1e-7 * (b - a)], key=lambda x: abs(x - y), default=y) for y in (a, b)]
    if kind > 4: (u0, u1), (v0, v1) = snap(u0, u1, True, raw.IsUPeriodic() and raw.UPeriod()), snap(v0, v1, False, raw.IsVPeriodic() and raw.VPeriod())
    us, vs = cuts(u0, u1, raw.IsUPeriodic() and kind != 6, raw.IsUPeriodic() and raw.UPeriod()), cuts(v0, v1, (raw.IsVPeriodic() and kind != 6) or kind == 3, raw.IsVPeriodic() and raw.VPeriod())
    out, ku, kv = [], {u1}, {v1}
    for ua, ub in zip(us, us[1:]):
        for va, vb in zip(vs, vs[1:]):
            g = geomconvert.SurfaceToBSplineSurface(Geom_RectangularTrimmedSurface(raw, ua, ub, va, vb))
            if g.IsUPeriodic(): g.SetUNotPeriodic()
            if g.IsVPeriodic(): g.SetVNotPeriodic()
            b = g.Bounds()
            c = GeomConvert_BSplineSurfaceToBezierSurface(g)
            x, y = TColStd_Array1OfReal(1, c.NbUPatches() + 1), TColStd_Array1OfReal(1, c.NbVPatches() + 1)
            c.UKnots(x); c.VKnots(y)
            # The converter may add a whole turn; take it off again.
            x = [ua + (x.Value(i) - b[0]) for i in range(1, x.Length())] + [ub]
            y = [va + (y.Value(i) - b[2]) for i in range(1, y.Length())] + [vb]
            ku.update(x[:-1]); kv.update(y[:-1])
            out += [(x[i], x[i + 1], y[j], y[j + 1], c.Patch(i + 1, j + 1)) for i in range(len(x) - 1) for j in range(len(y) - 1)]
    ku, kv = sorted(ku), sorted(kv)
    if len(out) != (len(ku) - 1) * (len(kv) - 1): raise ValueError("a surface's patches do not tile it")
    for u, k in ((True, ku), (False, kv)):
        if kind < 5 or kind == 7 and u: continue  # plane, cylinder, cone, sphere, torus, a turn: one formula
        t = (raw.UPeriod() if raw.IsUPeriodic() else 0) if u else (raw.VPeriod() if raw.IsVPeriodic() else 0)
        for x in grid(s, u):
            for y in [x + t * i for i in range(math.floor((k[0] - x) / t), math.ceil((k[-1] - x) / t) + 1)] if t else [x]:
                if k[0] < y < k[-1] and min(abs(y - z) for z in k) > 1e-9 * max(1, k[-1] - k[0]):
                    # Only a border the surface itself does not need (smooth across it) may be missing.
                    raise ValueError("a surface changes formula inside a patch")
    # Which formula turns STEP parameters into patch parameters is settled by the proof.
    how = lambda k: (STRAIGHT, curved(k), curved(k, math.tanh, lambda x: math.atanh(min(max(x, -1 + 1e-16), 1 - 1e-16)), -1))
    best = math.inf
    for fu in how(ku):
        for fv in how(kv):
            e = same(s, out, fu, fv, min(best, SAME))
            if e < best: best, maps = e, (fu, fv)
            if best < SAME: return out, *maps, best
    raise ValueError(f"a surface could not be converted exactly (off by up to {best:.2g} mm)")


def facing(s, n, u, v):
    """Does n point against the surface's own normal, du x dv?"""
    p, a, b = gp_Pnt(), gp_Vec(), gp_Vec(); s.D1(u, v, p, a, b); return a.Crossed(b).Dot(gp_Vec(*xyz(n))) < 0


def times(a, b):
    """Product of two polynomials in Bernstein form (last two axes: u and v)."""
    c = lambda n: np.array([math.comb(n, i) for i in range(n + 1)], float)
    if a.shape[-2] * a.shape[-1] < b.shape[-2] * b.shape[-1]: a, b = b, a
    (p, q), (r, s) = (x.shape[-2] - 1 for x in (a, b)), (x.shape[-1] - 1 for x in (a, b))
    a, b = a * np.outer(c(p), c(r)), b * np.outer(c(q), c(s)); out = np.zeros((*np.broadcast_shapes(a.shape[:-2], b.shape[:-2]), p + q + 1, r + s + 1))
    for i in range(q + 1):
        for j in range(s + 1): out[..., i:i + p + 1, j:j + r + 1] += a * b[..., i:i + 1, j:j + 1]
    return out / np.outer(c(p + q), c(r + s))


def bare(f):
    """f without the factors u, 1 - u, v, 1 - v that it has: normals vanish where a surface closes to a point."""
    for axis in (-2, -1):
        for end in (0, -1):
            f = np.moveaxis(f, axis, 0)[::1 if end == 0 else -1]
            while len(f) > 1 and abs(f[0]).max() <= 1e-10 * abs(f).max(): f = f[1:] * ((len(f) - 1) / np.arange(1, len(f))).reshape(-1, *[1] * (f.ndim - 1))
            f = np.moveaxis(f[::1 if end == 0 else -1], 0, axis)
    return f


def pushed(z, d, most=SAME, deg=7, used=lambda *_: True):
    """Patch z moved by d along its normal, as patches again: [(a, b, c, d, patch)] over parts of [0, 1]^2.
    The moved surface has a square root in it, so it is matched by polynomials. How well is proved, not sampled: with
    E = match - z and N the normal, |E x N| <= e |N| and ||E| - |d|| <= f put the match within e + f + e^2 / |d| of the
    moved surface. Cleared of fractions both are polynomials, and their Bernstein coefficients bound them.
    Pushed out further than it is curved, a surface folds over: then the normal of the match turns against N. Parts
    that the face does not use (`used`) are left out."""
    p, q = z.UDegree(), z.VDegree(); n = deg + 1
    net = np.array([[[z.Weight(i, j) * x for x in xyz(z.Pole(i, j))] + [z.Weight(i, j)] for j in range(1, q + 2)] for i in range(1, p + 2)]).transpose(2, 0, 1)
    B = lambda k, x: np.array([[math.comb(k, i) * t**i * (1 - t)**(k - i) for i in range(k + 1)] for t in x])
    x = (1 - np.cos(np.pi * (np.arange(n) + .5) / n)) / 2; back = np.linalg.inv(B(deg, x)); y_ = (x[1:] + x[:-1]) / 2
    def slope(h, axis):
        k = h.shape[axis] - 1
        return times(np.diff(h, axis=axis) * k, np.ones((2, 1) if axis == 1 else (1, 2))) if k else 0 * h
    cross = lambda f, g: np.stack([times(f[i - 2], g[i - 1]) - times(f[i - 1], g[i - 2]) for i in range(3)])
    def part(h, axis, right):                    # half of a net, along u (1) or v (2)
        h = np.moveaxis(h, axis, 0).copy(); k = len(h); o = h.copy()
        for i in range(k): o[k - 1 - i if right else i] = h[k - 1 - i] if right else h[0]; h[:k - 1 - i] = (h[:k - 1 - i] + h[1:k - i]) / 2
        return np.moveaxis(o, 0, axis)
    todo, out, ways = [(0.0, 1.0, 0.0, 1.0, net)], [], set()
    while todo:
        a, b, c, e, h = todo.pop()
        if not used(a, b, c, e): continue
        hu, hv, y, w = slope(h, 1), slope(h, 2), h[:3], h[3]
        N = bare(times(cross(hu[:3], hv[:3]), w) - times(cross(y, hv[:3]), hu[3]) - times(cross(hu[:3], y), hv[3]))   # along S_u x S_v
        at = lambda f, x=x: np.einsum('ia,...ab,jb->...ij', B(f.shape[-2] - 1, x), f, B(f.shape[-1] - 1, x))
        size = np.sqrt((at(N) ** 2).sum(0)); err, bend = math.inf, y / w
        if size.min() > 0:
            Q = np.einsum('ai,kij,bj->kab', back, at(y) / at(w) + d * at(N) / size, back)
            for l in (np.s_[:, 0], np.s_[:, -1], np.s_[:, :, 0], np.s_[:, :, -1]):    # an edge that is a point stays one
                if np.ptp(Q[l], axis=1).max() < most / 10: Q[l] = Q[l].mean(1, keepdims=True)
            bend = Q; miss = np.sqrt(((at(Q, y_) - at(y, y_) / at(w, y_) - d * at(N, y_) / np.sqrt((at(N, y_) ** 2).sum(0))) ** 2).sum(0)).max()
            E = times(Q, w) - times(y, np.ones((n, n))); low, wl = times(N, N).sum(0).min() if miss < most else 0, w.min()
            if low > 0 and (d * times(E, N).sum(0)).min() > 0:
                side = np.sqrt((abs(cross(E, N)).max((1, 2)) ** 2).sum()) / (wl * math.sqrt(low))
                g = times(E, E).sum(0) - d * d * times(times(w, w), np.ones((2 * n - 1, 2 * n - 1)))
                err = side + abs(g).max() / (wl * wl * abs(d)) + side**2 / abs(d)
        if err < most:
            J = bare(times(cross(slope(Q, 1), slope(Q, 2)), N).sum(0)); ends = J[[0, 0, -1, -1], [0, -1, 0, -1]]
            fold = ends.min() < 0 < ends.max(); way = 0 if fold else 1 if J.min() > 0 else -1 if J.max() < 0 else 0
            if fold and min(b - a, e - c) < 2.0 ** -8: raise ValueError("an offset surface folds over itself")
            if not fold: ways.add(way or 1 - 2 * (ends.max() < 0))
            if len(ways) > 1: raise ValueError("an offset surface folds over itself")
        if err < most and way:
            r = TColgp_Array2OfPnt(1, n, 1, n)
            for i in range(n):
                for j in range(n): r.SetValue(i + 1, j + 1, gp_Pnt(*map(float, Q[:, i, j])))
            out.append((a, b, c, e, Geom_BezierSurface(r))); continue
        if len(out) + len(todo) > 4000 or min(b - a, e - c) < 2.0 ** -14: raise ValueError("an offset surface is too sharp to follow within tolerance")
        # Halve the way the match runs out of degree: its highest coefficient (or how it bends, if there is no match).
        k = deg if size.min() > 0 else 2
        along = [np.linalg.norm(np.diff(bend, k, axis=i), axis=0).max() if bend.shape[i] > k else 0 for i in (1, 2)]
        if along[0] >= along[1]: m = (a + b) / 2; todo += [(a, m, c, e, part(h, 1, 0)), (m, b, c, e, part(h, 1, 1))]
        else: m = (c + e) / 2; todo += [(a, b, c, m, part(h, 2, 0)), (a, b, m, e, part(h, 2, 1))]
    return out


def widen(out, loops, raw, s):
    """Edges may run a little past the end of a surface. The STEP surface does not exist
    there, so its outer patches simply go on. Where it does exist nothing may stick out.
    Returns the patches and by how many mm they went on."""
    old = [g(x[i] for x in out) for g, i in ((min, 0), (max, 1), (min, 2), (max, 3))]
    q = [p for l in loops for p in l]; new = [g(old[k], g(p[i] for p in q)) for k, (g, i) in enumerate(((min, 0), (max, 0), (min, 1), (max, 1)))]
    if new == old: return out, 0.0
    P, U, V = gp_Pnt(), gp_Vec(), gp_Vec(); b = raw.Bounds()
    free = [abs(x - y) < 1e-9 and not t for x, y, t in zip(old, b, (raw.IsUPeriodic(),) * 2 + (raw.IsVPeriodic(),) * 2)]
    most = 0.0
    for u, v, _ in q:
        far = [max(old[0] - u, 0), max(u - old[1], 0), max(old[2] - v, 0), max(v - old[3], 0)]
        if any(far):
            s.D1(min(max(u, old[0]), old[1]), min(max(v, old[2]), old[3]), P, U, V)
            far = [x * (U if i < 2 else V).Magnitude() for i, x in enumerate(far)]; most = max(most, *far)
            if any(x > 0.0005 and not f for x, f in zip(far, free)): raise ValueError("a face reaches outside its converted surface")
    wide = []
    for a, b, c, d, z in out:
        e = [n if x == o else x for x, o, n in zip((a, b, c, d), old, new)]
        if e != [a, b, c, d]:
            z = Geom_BezierSurface.DownCast(z.Copy()); z.Segment((e[0] - a) / (b - a), (e[1] - a) / (b - a), (e[2] - c) / (d - c), (e[3] - c) / (d - c))
        wide.append((*e, z))
    return wide, most


def export(shape, out):
    """Returns (faces that belong to no body, the file's own largest gap at an edge in mm).
    Loose faces enclose nothing and are not checked; whoever shows the verdict must say so."""
    bodies, gap = solids(shape), 0.0
    with open(out, "w") as fh:
        for solid in bodies:
            print("S", file=fh)
            gap = max(gap, export_solid(solid, fh))
    return len(list(faces(shape))) - sum(len(list(faces(x))) for x in bodies), gap


def export_solid(shape, fh):
    global TRIM
    box = Bnd_Box(); brepbndlib.Add(shape, box, False); c = box.Get(); TRIM = min(max(5e-6 * max(c[i + 3] - c[i] for i in range(3)), 0.00002), 0.0002)
    uses, edges, gap, skin = {}, TopTools_IndexedMapOfShape(), 0.0, []
    for f in faces(shape):
        s = BRepAdaptor_Surface(f); kind, par = analytic(s); raw, off = BRep_Tool.Surface(f), 0.0
        while raw.DynamicType().Name() in ("Geom_OffsetSurface", "Geom_RectangularTrimmedSurface"):
            if raw.DynamicType().Name() == "Geom_OffsetSurface": raw = Geom_OffsetSurface.DownCast(raw); off += raw.Offset()
            else: raw = Geom_RectangularTrimmedSurface.DownCast(raw)
            raw = raw.BasisSurface()
        base = moved = GeomAdaptor_Surface(raw)
        if off:
            kind, par, moved = "spline", (), GeomAdaptor_Surface(BRep_Tool.Surface(f)); plain = Geom_OffsetSurface(raw, off).Surface()
            if plain is not None: raw, off = plain, 0.0; base = GeomAdaptor_Surface(raw)
        out, fu, fv, _ = patches(f, raw, base)
        if moved is not base and not off and same(moved, out, fu, fv) > SAME: raise ValueError("a moved surface is not what it was taken for")
        loops, e = trims(f, s, fu, fv, uses, edges, len(skin)); out, m = widen(out, loops, raw, base); gap = max(gap, e, m)
        if off:
            net = [np.array(l)[:, :2] for l in loops]; g, h = np.concatenate(net), np.concatenate([np.roll(l, -1, 0) for l in net]); lo, hi = np.minimum(g, h), np.maximum(g, h)
            def used(a, b, c, d):                # does an outline touch this rectangle, or go around it?
                if ((lo[:, 0] <= b) & (hi[:, 0] >= a) & (lo[:, 1] <= d) & (hi[:, 1] >= c)).any(): return True
                u, v = (a + b) / 2, (c + d) / 2; k = (g[:, 1] > v) != (h[:, 1] > v)
                return bool((g[k, 0] + (v - g[k, 1]) / (h[k, 1] - g[k, 1]) * (h[k, 0] - g[k, 0]) > u).sum() % 2)
            at = lambda a, b, c, d: lambda i, j, k, l: used(a + (b - a) * i, a + (b - a) * j, c + (d - c) * k, c + (d - c) * l)
            out = [(a + (b - a) * i, a + (b - a) * j, c + (d - c) * k, c + (d - c) * l, y) for a, b, c, d, z in out for i, j, k, l, y in pushed(z, off, used=at(a, b, c, d))]
            if not out: raise ValueError("an offset face without any area")
        a, b, c, d, _ = out[len(out) // 2]
        uv = fu[1](a + (b - a) * .513), fv[1](c + (d - c) * .517); p, n = outward(f, s, *uv)
        if n is None:
            raise ValueError("no normal on a face")
        skin.append(f)
        rev = facing(moved, n, *uv)
        print("F", kind, *map(repr, par), "|", *map(repr, xyz(p) + xyz(n)), int(rev), "0.0", file=fh)
        for pts in loops:
            print("L", *(repr(c) for q in pts for c in q), file=fh)
        for a, b, c, d, z in out:
            nu, nv = z.NbUPoles(), z.NbVPoles()
            net = [q for x in range(1, nu + 1) for y in range(1, nv + 1) for q in xyz(z.Pole(x, y)) + (z.Weight(x, y),)]
            print("P", nu, nv, *map(repr, (a, b, c, d)), *map(repr, net), file=fh)
    link = list(range(len(skin)))
    def top(i):
        while link[i] != i: i = link[i]
        return i
    for x in uses.values():                      # closed: every edge is run through as often one way as the other
        if 2 * sum(b for _, b, *_ in x) != len(x): raise ValueError("the skin is not closed: an edge is not run through once each way")
        _, _, c, s, t, i = x[0]
        for _, _, d, r, _, j in x[1:]:
            link[top(i)] = top(j)
            for a in t + [(i + j) / 2 for i, j in zip(t, t[1:])]:
                p, q = c.Value(a), d.Value(a); gap = max(gap, s.Value(p.X(), p.Y()).Distance(r.Value(q.X(), q.Y())))
    every = TopTools_IndexedMapOfShape(); topexp.MapShapes(shape, TopAbs_FACE, every)
    if every.Size() != len(skin): raise ValueError("not every face was converted")
    # Within one closed skin all faces now agree which side is out, so its volume has a sign:
    # a body is one skin around material (plus) and any number around voids (minus).
    size, whole, add = [], {}, BRep_Builder()
    for i, f in enumerate(skin):
        if top(i) not in whole: whole[top(i)] = TopoDS_Compound(); add.MakeCompound(whole[top(i)])
        add.Add(whole[top(i)], f)
    for x in whole.values():
        g = GProp_GProps(); brepgprop.VolumeProperties(x, g); size.append(g.Mass())
    if sum(x > 0 for x in size) != 1 or sum(size) <= 0: raise ValueError("a skin is inside out")
    print("G", repr(gap), file=fh)
    return gap


class Rays:
    """Measures walls on the original STEP faces; shares nothing with the kernel."""

    def __init__(self, shape):
        self.fs = list(faces(shape))
        self.hit = IntCurvesFace_ShapeIntersector()
        self.hit.Load(shape, 1e-7)

    def edge(self, face, p):
        """Distance from p to the boundary of the given face."""
        v, e, best = BRepBuilderAPI_MakeVertex(gp_Pnt(*p)).Vertex(), TopExp_Explorer(face, TopAbs_EDGE), math.inf
        while e.More():
            if not BRep_Tool.Degenerated(topods.Edge(e.Current())):
                best = min(best, BRepExtrema_DistShapeShape(v, e.Current()).Value())
            e.Next()
        return best

    def at(self, p, n, far=1e9):
        """Distance along the inward normal to the first opposing face."""
        try: self.hit.Perform(gp_Lin(gp_Pnt(*p), gp_Dir(-n[0], -n[1], -n[2])), 1e-5, far)
        except Exception: return None  # the engine cannot shoot this ray
        for i in sorted(range(1, self.hit.NbPnt() + 1), key=self.hit.WParameter):
            f = self.hit.Face(i)
            _, m = outward(f, BRepAdaptor_Surface(f), self.hit.UParameter(i), self.hit.VParameter(i))
            if m is None:
                continue
            c = m.X() * n[0] + m.Y() * n[1] + m.Z() * n[2]
            if c < -0.52:
                self.last = f, xyz(self.hit.Pnt(i))
                return self.hit.WParameter(i)
            if c < -1e-6:
                return None  # leaves the part through a slanted face first
        return None

    def near(self, p, n, r=0.05):
        """Thinnest wall seen from p or within r mm of it, looking along n."""
        x = gp_Dir(*n); a = gp_Ax2(gp_Pnt(*p), x); c, d = xyz(a.XDirection()), xyz(a.YDirection())
        best = self.at(p, n) or math.inf
        for e in (r / 50, r / 10, r / 3, r):
            for k in range(16):
                i, j = e * math.cos(k * math.pi / 8), e * math.sin(k * math.pi / 8)
                w = self.at([p[q] + i * c[q] + j * d[q] + r * n[q] / 50 for q in range(3)], n)
                if w and w > r / 50: best = min(best, w - r / 50)
        return best

    def thinnest(self, total, seed=0):
        rng, best, n = random.Random(seed), (math.inf, None, None), 0
        per = max(6, total // len(self.fs))
        for f in self.fs:
            s = BRepAdaptor_Surface(f); u0, u1, v0, v1 = breptools.UVBounds(f)
            for _ in range(per):
                u, v = rng.uniform(u0, u1), rng.uniform(v0, v1)
                if BRepClass_FaceClassifier(f, gp_Pnt2d(u, v), 1e-7).State() != TopAbs_IN:
                    continue
                p, m = outward(f, s, u, v)
                if m is None:
                    continue
                n += 1; d = self.at(xyz(p), xyz(m))
                # The definition leaves out points within EDGE of the edge of their own face.
                if d is not None and d < best[0] and self.edge(f, xyz(p)) > EDGE and self.edge(*self.last) > EDGE:
                    best = (d, xyz(p), xyz(m))
        return best[0], best[1], n
