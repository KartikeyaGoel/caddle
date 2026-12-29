"""Writes the certificate that a part is one piece: a list of steps, each from a piece already reached to one close by.
  hook.py FACTS.antt OUT.antt     (FACTS: made by geo/check.sh with KEEP; its body0 is the part)"""
import re, sys
import numpy as np
sys.setrecursionlimit(100000)
GAP = 400.0                      # in millionths of a mm, for each of x, y, z (the check asks for 500)
def tree(s):
    t = re.findall(r"[()]|[^\s()]+", s); i = 0
    def p():
        nonlocal i
        i += 1
        if t[i-1] == "(":
            r = []
            while t[i] != ")": r.append(p())
            i += 1
            return r[0] if len(r) == 1 else r
        return t[i-1]
    r = []
    while i < len(t): r.append(p())
    return r[0] if len(r) == 1 else r
def poly(e):                     # coefficients [i][j] of u^i v^j
    rows = []
    while e != "nil":
        row, q = [], e[1]
        while q != "nil": row.append(int(q[1][1]) - int(q[1][2])); q = q[2]
        rows.append(row); e = e[2]
    return rows
def value(p, u, v): return sum(sum(c * v**j for j, c in enumerate(r)) * u**i for i, r in enumerate(p))
def read(path):
    s = open(path).read(); out = {}
    for m in re.finditer(r"abbrev pub (piece\d+) : Piece\n\1 = record\n(.*?) \}\n", s, re.S):
        b = m[2]; box = [int(n) for n in re.findall(r"by (\d+)", b)]
        w = poly(tree(re.search(r"weight = (.*)", b)[1])); six = tree("(" + b.split("part_of = six")[1] + ")")
        out[m[1]] = box, w, [poly(q) for q in six[:3]]
    # the part is written in groups: put them back into one tree
    groups = {m[1]: tree(m[2]) for m in re.finditer(r"^((?:body|tree)_?\d+) = (.*)$", s, re.M)}
    whole = lambda t: whole(groups[t]) if isinstance(t, str) else t if t[0] == "leaf" else [t[0], whole(t[1]), whole(t[2])]
    return out, whole("body0")
def nearest(piece, at):          # a place of the piece within GAP of the point, by Newton's method from a few starts
    (a, b), w, q = piece
    f = lambda u, v: np.array([value(c, u, v) / value(w, u, v) for c in q])
    for s in ((.5, .5), (0, 0), (1, 0), (0, 1), (1, 1)):
        u, v = s[0] * a, s[1] * b; h = max(a, b) * 1e-4
        for _ in range(8):
            e = f(u, v) - at
            J = np.array([(f(u + h, v) - f(u - h, v)) / (2 * h), (f(u, v + h) - f(u, v - h)) / (2 * h)]).T
            d = np.linalg.lstsq(J, -e, rcond=1e-9)[0]; u, v = min(max(u + d[0], 0), a), min(max(v + d[1], 0), b)
        u, v = round(u), round(v)
        if np.abs(np.array([float(value(c, u, v) / value(w, u, v)) for c in q]) - at).max() < GAP: return u, v
def main(facts, out):
    P, body = read(facts); names = list(P)
    N = 4; who, par, xyz = [], [], []
    for k, n in enumerate(names):
        (a, b), w, q = P[n]
        g = [(a * i // N, b * j // N) for i in range(N + 1) for j in range(N + 1) if i in (0, N) or j in (0, N)]
        for u, v in g:
            d = value(w, u, v); who.append(k); par.append((u, v)); xyz.append([value(c, u, v) / d for c in q])
    xyz, who = np.array(xyz), np.array(who); up = list(range(len(names)))
    def top(i):
        while up[i] != i: i = up[i]
        return i
    ties = {k: [] for k in range(len(names))}
    def tie(i, k, uv):           # sample i is close to place uv of piece k
        a, b = top(who[i]), top(k)
        if a != b: up[b] = a; ties[who[i]].append((par[i], k, uv)); ties[k].append((uv, who[i], par[i]))
    lo = np.array([xyz[who == k].min(0) for k in range(len(names))]) - 1000; hi = np.array([xyz[who == k].max(0) for k in range(len(names))]) + 1000
    for i in range(len(xyz)):    # the nearest place of each other piece that may be near
        for k in np.nonzero(((lo <= xyz[i]) & (xyz[i] <= hi)).all(1))[0]:
            if top(who[i]) == top(k): continue
            uv = nearest(P[names[k]], xyz[i])
            if uv: tie(i, k, uv)
    where = {}                   # the way to each piece in the tree
    def walk(t, w):
        if t[0] == "leaf": where[names.index(t[1])] = w
        else: walk(t[1], w + ["false"]); walk(t[2], w + ["true"])
    walk(body, [])
    first = min(where, key=where.get); seen, todo, steps = {first}, [first], []
    for a in todo:
        for g, b, h in ties[a]:
            if b not in seen: seen.add(b); todo.append(b); steps.append((where[a], g, where[b], h))
    print(f"{len(where)} pieces, {len(set(map(top, where)))} group(s), {len(steps)} steps")
    show = lambda w: "(" + " ∷ ".join(w + ["[]"]) + ")"
    grid = lambda g: f"(on_ {g[0]} (on_ {g[1]} end))"
    names = re.findall(r"^body_(\d+) = ", open(facts).read(), re.M)
    uses = "".join(f"from geo.Facts1_{n} use body_{n}\n" for n in names); open_ = " ".join(f"body_{n}" for n in names)
    open(out, "w").write(HEAD.replace("@USES\n", uses) + "steps =\n    " + "\n      ∷ ".join([f"step {show(v)} {grid(g)} {show(w)} {grid(h)}" for v, g, w, h in steps] + ["[]"]) + TAIL.replace("@OPEN", open_))
HEAD = """-- made by tools/hook.py
from geo.Box use low, shift, shift₀, under
from geo.Facts1_Parts use body0
@USES
from geo.One use OnePiece, Step, all_solid, close, close_on, end, everywhere, hangs, in_grid, leaf_at, left_of, mark, on_, one_piece, reached, right_of, solid, spreads, step, worth_at
from geo.Poly use add, minus, mul, scale
from geo.Prove use atleast1
from geo.Range use less
from geo.Shape use six
from reals.Field.CompleteField use OrderedField
from std.Bool use false, true
from std.List use List, [], ◌∷◌
from std.Path use refl, ◌≡◌

steps : List Step
"""
TAIL = """

checked : hangs steps body0 ≡ true
unfolding steps @OPEN six hangs all_solid solid atleast1 less low under shift shift₀ spreads reached close close_on in_grid worth_at leaf_at mark left_of right_of everywhere add minus mul scale
checked = refl

-- THE PART IS ONE PIECE
answer {ℓ} : (R : Type ℓ) ⦃𝓕 : OrderedField R⦄ → OnePiece R body0
answer R = one_piece R steps body0 checked
"""
if __name__ == "__main__": main(*sys.argv[1:3])
