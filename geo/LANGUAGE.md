# Writing requirements

A requirement is a formula over the points of the surface of the solids in a STEP file. A file of them (`.req`) holds one or more,
each starting with `require`. `#` starts a comment.

    # The two bodies stay at least 0.05 mm apart.
    require every p on 1: every q on 2: dot(q - p, q - p) > (0.05 mm)^2

`caddle PART.step` lists the bodies with their numbers, names and sizes. Coordinates are those of the file, in mm.

## Words

| Write | Meaning |
|---|---|
| `every p on 2: ...` | for every point p of the surface of body 2. Without `on`, body 1. `every p q: ...` brings in several |
| `some p on 2: ...` | there is such a point |
| `every t from 0 mm to 30 mm: ...` | for every number in a range (with or without `mm`). `some t from ...` too |
| `total V = E over p on 2: ...` | V is the integral of E over the surface; E has to contain `area(p)` |
| `let d = q - p: ...` | a name for a number or a vector |
| `and` `or` `not` `implies` `( )` | as usual |
| `<` `<=` `>` `>=` `=` | also in chains: `0 mm < x(p) < 40 mm` |
| `+` `-` `*` `^` | on numbers; `+ -` and number times vector on vectors. `/` only by a plain number: multiply the rest to the other side |
| `x(v)` `y(v)` `z(v)` `(a, b, c)` | coordinates of a vector; a vector from three numbers |
| `dot(v, w)` `cross(v, w)` | products of vectors |
| `n(p)` | the outward direction at p. Its length is close to 1 but not exactly 1: compare with `dot(n(p), n(p))` |
| `unit(p)` | n(p) as a vector to step along: `p + 2 mm * unit(p)` is 2 mm outside p (to about 1 in 10000) |
| `area(p)` | the outward area at p, for totals only |

Units are checked: `x(p) > 5` is refused, `x(p) > 5 mm` is right, a volume is in `mm^3`. There are no square roots, sines or angles: square both
sides, and write the cosine or sine as a number.

## Patterns

    # fits in a box
    require every p: -0.001 mm < x(p) < 40.001 mm and -0.001 mm < y(p) < 30.001 mm

    # at most 12.05 mm high, wherever it lies. For an outside diameter about z, compare (x(p) - x(q))^2 + (y(p) - y(q))^2 in the same way
    require every p q: z(p) - z(q) < 12.05 mm

    # volume (divergence theorem), measured from a point inside the part, here (20, 15, 10)
    require total V = dot(p - (20 mm, 15 mm, 10 mm), area(p)) / 3 over p: 22428 mm^3 < V < 22431 mm^3
    # Always take a point inside. In many files the faces miss each other slightly at the edges, and then the total depends on that point: from far
    # away it can be off by 1 in 100. From inside, leave 1 in 1000 on either side for a thin part with such gaps (the tool notes them)

    # a hole along z at (20, 7) is between 9.99 and 10.02 mm wide
    require every p:
      let r2 = (x(p) - 20 mm)^2 + (y(p) - 7 mm)^2:
      r2 > (4.995 mm)^2
      and (r2 < (5.01 mm)^2 or r2 > (6.5 mm)^2 or z(n(p))^2 > 0.5 * dot(n(p), n(p)))

    # a shaft of 9.98 mm diameter along z at (20, 7) goes through and touches nothing
    require every p: (x(p) - 20 mm)^2 + (y(p) - 7 mm)^2 > (4.99 mm)^2

    # every wall leans at least 1 degree off the pull direction z: sin(1 degree)^2 = 0.0003046
    require every p: z(n(p))^2 > 0.0003046 * dot(n(p), n(p))

    # no wall thinner than 2 mm: no two points of the surface face each other through less material
    # (0.2704 = cos(58.7 degrees)^2: surfaces closer to a right angle than that are a corner, not a wall)
    require every p q:
      let d = q - p:
      dot(d, d) > (1.999 mm)^2
      or dot(d, n(p)) > 0 mm
      or dot(cross(d, n(p)), cross(d, n(p))) > (0.0005 mm)^2 * dot(n(p), n(p))
      or dot(n(p), n(q)) > 0
      or dot(n(p), n(q))^2 < 0.2704 * dot(n(p), n(p)) * dot(n(q), n(q))

    # a 4 mm ball slides along a hole without touching
    require every t from -10 mm to 30 mm: every p: let d = p - (20 mm, 7 mm, t): dot(d, d) > (4 mm)^2

Gears that turn together: asking about every pair of points at every angle is slow. `tools/rack.py` writes a requirement with a moving zigzag line between
the teeth instead, which settles in seconds (`examples/gears-turn.req`). If that one is false, it only means that this line does not separate them.

More in `geo/req`.

## Answers

- `PROVEN` and `logic: ACCEPTED`: AnTT accepted a proof of the requirement for these surfaces. Only this line counts, not the finder's word.
- `FAIL, the opposite is proven` and `logic: ACCEPTED`: it is false, with a proof, and the spot is shown. For a total there is no spot,
  so nothing follows `at`. A number from a range without `mm` is shown scaled, not as you wrote it.
- `FAIL, by a spot only`: a spot where it does not hold was computed, but no proof was found. Treat it as false and look there.
- `UNPROVEN`: not settled. The place where it got stuck is shown. Often the requirement is true with no room to spare: a face that lies exactly on
  the limit cannot be separated from it. Leave 0.001 mm. Or give it more seconds.

## When the language is not enough

Any statement about the shapes can be written in AnTT itself, and a proof of it checked against the same surfaces: a way through a part, any
rotation, any manufacturing error, gears through a tooth, all in one piece. See `geo/TEST.md` and `geo/test/*.antt`; `geo/src/Shape.antt` says what a
shape is to the logic.
