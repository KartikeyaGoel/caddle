"""Writes the requirement that two spur gears never meet while they turn together: a moving zigzag line stays between them.
  rack.py MODULE TEETH_A TEETH_B A XA YA B K L WIDTH HIGH LOW [SHAVE]
Body A's centre is (XA, YA), body B's is straight to its right, at the usual distance. A turns by K f, B back by L f, K : L = TEETH_B : TEETH_A.
t = tan(f / 2) runs so far that one whole tooth passes. The zigzag is a rack's outline with flanks at 20 degrees: it moves up between the two at the
speed of their pitch circles, its gaps WIDTH mm wide there; it reaches from LOW to HIGH mm right of the pitch point. Every point of A,
shaved by SHAVE mm all over, stays left of it, every point of B right of it. (Shaved, the flat ends of A keep their outline, so only its walls are asked.) Any line would do: what is proven does not rest on how it was chosen."""
import sys
from fractions import Fraction as Q
from math import comb, tan, pi
m, za, zb = Q(sys.argv[1]), int(sys.argv[2]), int(sys.argv[3]); a, xa, ya, b, k, l = sys.argv[4], Q(sys.argv[5]), Q(sys.argv[6]), sys.argv[7], int(sys.argv[8]), int(sys.argv[9])
width, high, low = map(Q, sys.argv[10:13]); shave = sys.argv[13] if len(sys.argv) > 13 else "0"
ra, rb, step = m * za / 2, m * zb / 2, float(m) * pi; px = xa + ra
assert k * za == l * zb, "the gears do not turn at the same speed where they meet"
# polynomials in t, lowest first
mul = lambda a, b: [sum(a[i] * b[n - i] for i in range(len(a)) if 0 <= n - i < len(b)) for n in range(len(a) + len(b) - 1)]
plus = lambda a, b, s=1: [(a[i] if i < len(a) else 0) + s * (b[i] if i < len(b) else 0) for i in range(max(len(a), len(b)))]
dec = lambda x: f"{float(x):.9f}".rstrip("0").rstrip(".")
def show(p, unit=""):
    """in Horner form, in q = t^2"""
    odd = all(c == 0 for c in p[::2]); p = p[1::2] if odd else p[::2]
    assert any(p) or not odd
    first = next(i for i, c in enumerate(p) if c); s = None
    for c in reversed(p[first:]): s = dec(c) + unit if s is None else f"{dec(c)}{unit} + q * ({s})"
    return f"{'t * ' if odd else ''}{f'q^{first} * ' if first else ''}({s})"
def gear(v, body, n, r, d, x):
    turn = [Q((-1) ** (i // 2)) * comb(2 * n, i) for i in range(2 * n + 1)]
    c, s = [x if i % 2 == 0 else 0 for i, x in enumerate(turn)], [x if i % 2 else 0 for i, x in enumerate(turn)]
    w = [Q(comb(n, i // 2)) if i % 2 == 0 else Q(0) for i in range(2 * n + 1)]
    up = [0, 2 * n * r, 0, -2 * n * r / 3]             # how far the line has moved: the arc, to a millionth of a mm
    at = f"{v} - {shave} mm * unit({v})" if v == "p" and shave != "0" else v
    p, q = ("-", "+") if d > 0 else ("+", "-")
    return f"""  let r = {show(w)}: let c = {show(c)}: let s = {show(s)}:
  let a = x({at}) - {dec(px)} mm: let b = y({at}) - {dec(ya)} mm:
  let u = a * c {p} b * s + {show([d * r * x for x in plus(c, w, -1)], ' mm')}:
  let v = b * c {q} a * s + {show(plus([r * x for x in s], mul(up, w), -1), ' mm')}:"""
T = tan(pi / za / k / 2) * 1.02; h = width / 2; K = range(-2, 3); num = lambda x: dec(x) + " mm * r"
inside = lambda k: f"(v < {num(float(h) + k * step)} - 0.36397 * u and v > {num(k * step - float(h))} + 0.36397 * u)"
beside = lambda k: f"(v > {num(float(h) + k * step)} - 0.36397 * u or v < {num(k * step - float(h))} + 0.36397 * u)"
print(f"""# Body {a} ({za} teeth) turns by {k} f and body {b} ({zb} teeth) back by {l} f, through one whole tooth: a moving zigzag line stays between them.{f' Body {a} is shaved by {shave} mm all over.' if shave != '0' else ''}
require every t from -{T:.5f} to {T:.5f}: let q = t^2: (every p on {a}:
{gear("p", a, k, ra, 1, xa)}
  {"z(unit(p))^2 > 0.5 or " if shave != "0" else ""}u < {num(low)} or u < {num(high)} and ({" or ".join(map(inside, K))}))
and (every p on {b}:
{gear("q", b, l, rb, -1, xa + ra + rb).replace("(q)", "(p)")}
  u > {num(low)} and (u > {num(high)} or {" and ".join(map(beside, K))}))""")
