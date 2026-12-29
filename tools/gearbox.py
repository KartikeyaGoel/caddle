"""Makes a small gearbox as a STEP file: two meshing gears on shafts, in a housing with a lid.
  gearbox.py OUT.step OUT.txt
Bodies: 1 pinion (20 teeth), 2 wheel (30 teeth), 3 and 4 their shafts, 5 housing, 6 lid.
Module 2 mm, axes along z at x = 0 and x = 50 mm. Each flank is set back by 0.05 mm."""
import math, sys
from OCC.Core.BRepAlgoAPI import BRepAlgoAPI_Cut
from OCC.Core.BRepBuilderAPI import BRepBuilderAPI_MakeEdge, BRepBuilderAPI_MakeFace, BRepBuilderAPI_MakeWire
from OCC.Core.BRepPrimAPI import BRepPrimAPI_MakeBox, BRepPrimAPI_MakeCylinder, BRepPrimAPI_MakePrism
from OCC.Core.BRep import BRep_Builder
from OCC.Core.GC import GC_MakeArcOfCircle
from OCC.Core.GeomAPI import GeomAPI_PointsToBSpline
from OCC.Core.STEPControl import STEPControl_AsIs, STEPControl_Writer
from OCC.Core.TColgp import TColgp_Array1OfPnt
from OCC.Core.TopoDS import TopoDS_Compound
from OCC.Core.gp import gp_Ax2, gp_Dir, gp_Pnt, gp_Vec
sys.path.insert(0, __file__.rsplit("/", 1)[0])
import step

M, PRESS, BACK = 2.0, math.radians(20), 0.05


def cyl(x, r, z0, z1): return BRepPrimAPI_MakeCylinder(gp_Ax2(gp_Pnt(x, 0, z0), gp_Dir(0, 0, 1)), r, z1 - z0).Shape()
def box(x0, y0, z0, x1, y1, z1): return BRepPrimAPI_MakeBox(gp_Pnt(x0, y0, z0), gp_Pnt(x1, y1, z1)).Shape()
def cut(a, *b):
    for x in b: a = BRepAlgoAPI_Cut(a, x).Shape()
    return a


def gear(n, x, z0, z1, bore, turn):
    r, tip, root = M * n / 2, M * (n + 2) / 2, M * (n - 2.5) / 2
    base = r * math.cos(PRESS)
    inv = lambda q: math.sqrt((q / base) ** 2 - 1) - math.acos(base / q)
    half = math.pi / (2 * n) - BACK / r + inv(r)  # half the tooth's angle at the base circle
    at = lambda q, a: gp_Pnt(x + q * math.cos(a), q * math.sin(a), z0)
    wire = BRepBuilderAPI_MakeWire()
    add = lambda c: wire.Add(BRepBuilderAPI_MakeEdge(c).Edge())
    for k in range(n):
        c = turn + 2 * math.pi * k / n
        qs = [base + (tip - base) * (i / 11) ** 2 for i in range(12)]
        for side in (-1, 1):
            p = TColgp_Array1OfPnt(1, 12)
            for i, q in enumerate(qs if side < 0 else qs[::-1]): p.SetValue(i + 1, at(q, c + side * (half - inv(q))))
            flank = GeomAPI_PointsToBSpline(p, 3, 5, 2, 1e-5).Curve()
            foot, end = at(root, c + side * half), at(base, c + side * half)
            line = BRepBuilderAPI_MakeEdge(foot, end) if side < 0 else BRepBuilderAPI_MakeEdge(end, foot)
            if side < 0: wire.Add(line.Edge()); add(flank); add(GC_MakeArcOfCircle(p.Value(12), at(tip, c), at(tip, c + half - inv(tip))).Value())
            else: add(flank); wire.Add(line.Edge())
        step_ = 2 * math.pi / n
        add(GC_MakeArcOfCircle(at(root, c + half), at(root, c + step_ / 2), at(root, c + step_ - half)).Value())
    solid = BRepPrimAPI_MakePrism(BRepBuilderAPI_MakeFace(wire.Wire()).Face(), gp_Vec(0, 0, z1 - z0)).Shape()
    return cut(solid, cyl(x, bore, z0 - 1, z1 + 1))


def parts():
    return [gear(20, 0, 5, 15, 5.015, 0), gear(30, 50, 5, 15, 6.015, math.pi + math.pi / 30),
            cyl(0, 5, -8, 28), cyl(50, 6, -8, 28),
            cut(box(-32, -42, -8, 92, 42, 20), box(-25, -35, 0, 85, 35, 21), cyl(0, 5.02, -9, 1), cyl(50, 6.02, -9, 1)),
            cut(box(-32, -42, 20.1, 92, 42, 28), cyl(0, 5.02, 19, 29), cyl(50, 6.02, 19, 29))]


if __name__ == "__main__":
    all_, b = TopoDS_Compound(), BRep_Builder()
    b.MakeCompound(all_)
    for p in parts(): b.Add(all_, p)
    w = STEPControl_Writer(); w.Transfer(all_, STEPControl_AsIs); w.Write(sys.argv[1])
    print("loose faces, edge gap:", step.export(step.load(sys.argv[1]), sys.argv[2]))
