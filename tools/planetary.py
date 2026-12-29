"""Makes a planetary gearbox (4 to 1) as a STEP assembly, the way a CAD program would: each part is drawn once and placed
where it is used, in assemblies inside assemblies.   planetary.py OUT.step [MM|INCH]
Module 1.5 mm; sun 18 teeth, three planets of 18, ring of 54; planet axes 27 mm from the middle; all axes along z.
Each flank is set back by 0.05 mm."""
import math, sys
from OCC.Core.BRepAlgoAPI import BRepAlgoAPI_Cut, BRepAlgoAPI_Fuse
from OCC.Core.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakePolygon, BRepBuilderAPI_MakeWire
from OCC.Core.BRepPrimAPI import BRepPrimAPI_MakeCylinder, BRepPrimAPI_MakePrism
from OCC.Core.GC import GC_MakeArcOfCircle
from OCC.Core.GeomAPI import GeomAPI_PointsToBSpline
from OCC.Core.Interface import Interface_Static
from OCC.Core.STEPCAFControl import STEPCAFControl_Writer
from OCC.Core.STEPControl import STEPControl_AsIs
from OCC.Core.TColgp import TColgp_Array1OfPnt
from OCC.Core.TDataStd import TDataStd_Name
from OCC.Core.TDocStd import TDocStd_Document
from OCC.Core.TopLoc import TopLoc_Location
from OCC.Core.XCAFDoc import XCAFDoc_DocumentTool
from OCC.Core.gp import gp_Ax1, gp_Ax2, gp_Dir, gp_Pnt, gp_Trsf, gp_Vec

M, PRESS, BACK, FAR = 1.5, math.radians(20), 0.05, 27.0


def cyl(r, z0, z1, x=0.0, y=0.0): return BRepPrimAPI_MakeCylinder(gp_Ax2(gp_Pnt(x, y, z0), gp_Dir(0, 0, 1)), r, z1 - z0).Shape()
def cut(a, *b):
    for x in b: a = BRepAlgoAPI_Cut(a, x).Shape()
    return a
def fuse(a, *b):
    for x in b: a = BRepAlgoAPI_Fuse(a, x).Shape()
    return a
def around(r, k, n): return r * math.cos(2 * math.pi * k / n), r * math.sin(2 * math.pi * k / n)


def toothed(n, z0, z1, turn=0.0, over=1.0, under=1.25, back=BACK):
    """A toothed bar with involute flanks. The ring's inside is cut with one: its teeth are the ring's gaps."""
    r = M * n / 2; tip, root, base = r + over * M, r - under * M, r * math.cos(PRESS)
    inv = lambda q: math.sqrt(max((q / base) ** 2 - 1, 0)) - math.acos(min(base / q, 1))
    half = math.pi / (2 * n) - back / r + inv(r)
    at = lambda q, a: gp_Pnt(q * math.cos(a), q * math.sin(a), z0)
    wire = BRepBuilderAPI_MakeWire(); add = lambda c: wire.Add(BRepBuilderAPI_MakeEdge(c).Edge())
    low = max(base, root); foot = half - inv(low)
    for k in range(n):
        c = turn + 2 * math.pi * k / n
        qs = [low + (tip - low) * (i / 11) ** 2 for i in range(12)]
        for side in (-1, 1):
            p = TColgp_Array1OfPnt(1, 12)
            for i, q in enumerate(qs if side < 0 else qs[::-1]): p.SetValue(i + 1, at(q, c + side * (half - inv(q))))
            flank = GeomAPI_PointsToBSpline(p, 3, 5, 2, 1e-5).Curve()
            line = root < base and (at(root, c + side * foot), at(base, c + side * foot))
            if side < 0:
                if line: wire.Add(BRepBuilderAPI_MakeEdge(*line).Edge())
                add(flank); add(GC_MakeArcOfCircle(p.Value(12), at(tip, c), at(tip, c + half - inv(tip))).Value())
            else:
                add(flank)
                if line: wire.Add(BRepBuilderAPI_MakeEdge(*line[::-1]).Edge())
        pitch = 2 * math.pi / n
        add(GC_MakeArcOfCircle(at(root, c + foot), at(root, c + pitch / 2), at(root, c + pitch - foot)).Value())
    return BRepPrimAPI_MakePrism(BRepBuilderAPI_MakeFace(wire.Wire()).Face(), gp_Vec(0, 0, z1 - z0)).Shape()


def hexagon(r, z0, z1):
    p = BRepBuilderAPI_MakePolygon()
    for k in range(6): p.Add(gp_Pnt(*around(r, k, 6), z0))
    p.Close()
    return BRepPrimAPI_MakePrism(BRepBuilderAPI_MakeFace(p.Wire()).Face(), gp_Vec(0, 0, z1 - z0)).Shape()


def parts():
    holes = [cyl(2.75, -13, 18, *around(50, k, 6)) for k in range(6)]
    return {
        "sun": fuse(toothed(18, 0, 12), cyl(6, 12, 32)),
        "planet": cut(toothed(18, 0, 12, math.pi / 18), cyl(4.02, -1, 13)),               # drawn about its own axis
        "carrier": fuse(cyl(35, -7, -1), cyl(8, -30, -7), *[cyl(4, -1, 12.5, *around(FAR, k, 3)) for k in range(3)]),
        "ring": cut(cyl(56, 0, 12), toothed(54, -1, 13, math.pi / 54, 1.25, 1.0, -BACK), *holes),
        "rear": cut(cyl(56, -12, 0), cyl(44, -9, 1), cyl(8.03, -13, 0), *holes),
        "front": cut(cyl(56, 12, 17), cyl(44, 11, 14), cyl(6.03, 13, 18), *holes),
        "bolt": fuse(cyl(2.5, -16, 17), hexagon(4.6, 17, 21)),
        "nut": cut(hexagon(4.6, -15, -12), cyl(2.52, -16, -11))}


def place(x=0.0, y=0.0, turn=0.0):
    t = gp_Trsf(); t.SetRotation(gp_Ax1(gp_Pnt(0, 0, 0), gp_Dir(0, 0, 1)), turn); m = gp_Trsf(); m.SetTranslation(gp_Vec(x, y, 0))
    return m.Multiplied(t)


# What is where. An entry is (name, part or list of entries, places); a place is where in the assembly above it.
THREE = [place(*around(FAR, k, 3), 2 * math.pi * k / 3) for k in range(3)]
SIX = [place(*around(50, k, 6), 0.3 * k) for k in range(6)]
HERE = [place()]
ALL = ("planetary gearbox", [
    ("gear train", [("sun", "sun", HERE), ("ring", "ring", HERE), ("planet carrier", [("carrier", "carrier", HERE), ("planet", "planet", THREE)], HERE)], HERE),
    ("housing", [("rear cover", "rear", HERE), ("front cover", "front", HERE), ("fasteners", [("bolt", "bolt", SIX), ("nut", "nut", SIX)], HERE)], HERE)], HERE)


def flat(entry=ALL, at=None, way=""):
    """Every body: its name, its part, its place."""
    name, what, places = entry
    for k, p in enumerate(places):
        q = p if at is None else at.Multiplied(p); w = way + "/" + name + (f" {k + 1}" if len(places) > 1 else "")
        if isinstance(what, str): yield w[1:], what, q
        else:
            for e in what: yield from flat(e, q, w)


def write(path, unit="MM"):
    doc = TDocStd_Document("XmlOcaf"); tool = XCAFDoc_DocumentTool.ShapeTool(doc.Main()); P = parts(); known = {}
    def label(name, what):
        if name in known: return known[name]
        if isinstance(what, str): l = tool.AddShape(P[what], False)
        else:
            l = tool.NewShape()
            for n, w, places in what:
                inner = label(n, w)
                for k, p in enumerate(places): TDataStd_Name.Set(tool.AddComponent(l, inner, TopLoc_Location(p)), n + (f" {k + 1}" if len(places) > 1 else ""))
        TDataStd_Name.Set(l, name); known[name] = l
        return l
    label(*ALL[:2]); tool.UpdateAssemblies()
    w = STEPCAFControl_Writer(); Interface_Static.SetCVal("write.step.unit", unit); w.Transfer(doc, STEPControl_AsIs); w.Write(path)


if __name__ == "__main__": write(*sys.argv[1:])
