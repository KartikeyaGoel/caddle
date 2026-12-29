# Can any requirement be stated and proven? (rules written before the proofs, 2026-12-28)

Setup: requirements are written directly as AnTT statements about the shapes in the STEP file, not in our
formula language. The proofs are written by the AI. `Poly, Box, Range, Shape, Prove` stay frozen: a test that needs
them changed counts as failed. One job at a time, 4 GB memory.

None of these can be said in the formula language. In brackets: my guess that the proof gets accepted.

1. **A way through** (95%): there is a path, any function of time, from above the part to below it that never touches it.
2. **Any rotation** (90%): turned by every angle (every c, s with c^2 + s^2 = 1), the part stays inside its housing's bore.
3. **Any manufacturing error** (85%): however each surface point of two real bodies is moved, by up to 0.02 mm, they stay apart.
4. **One piece** (60%): the surface of a real part hangs together: no loose bits. (Global, not about pairs of points.)
5. **Gears** (45%): the teeth never touch while the gears turn. The search needed 3.6 million boxes and was refused.

Pass: all five accepted, each in under 60 s of checking. 1-3 and either of 4 and 5: the idea holds, with a named limit.
Any of 1-3 refused: the idea fails.
Also: false versions of the claims, pushed through the same proofs, must be refused.

## Results (2026-12-28)

Full pass: all five accepted. Everything, libraries included, checked from scratch; no axioms; frozen files unchanged.

| Claim | Guess | Result | Check | Memory |
|---|---|---|---|---|
| 1 way through (part c, 4 mm ball) | 95% | accepted | 1.2 s | 0.3 GB |
| 2 any rotation (both gears, 2.9 mm from the housing) | 90% | accepted | 15.0 s | 6.9 GB |
| 3 any manufacturing error (new14026) | 85% | accepted | 10.5 s | 4.6 GB |
| 4 one piece (c, dev101, dev103, dev81, dev79: 186-378 pieces) | 60% | accepted | 1.1 s each | 0.3 GB |
| 4 one piece (h01100: 3396 pieces) | - | accepted | 5.5 s | 2.3 GB |
| 5 gears, through 18.5 degrees (one tooth is 18) | 45% | accepted | 5.2 s | 3.3 GB |

Refused, as they should be: a 5.1 mm ball; 3.0 mm to the housing; errors of 0.03 mm; gears turning the same way;
a real part with a loose scrap 100 mm away; one joining left out; one joining forged; "true by assumption".
Control: with the scrap 0.0001 mm away instead of 100 mm, the same certificate is accepted.
A refusal says that this proof does not prove the claim, not that the claim is false.

Changed from the plan:
- Memory limit 8 GB, not 4: the facts for 2 and 3 need 6.9 and 4.6 GB.
- 2 was stated as a distance from every point of the housing, not as "inside the bore".
- 4 lets gaps of up to 0.001 mm be stepped over, because faces in a STEP file do not meet exactly.

What this does not show:
- The proofs were written by an AI in a long session with many corrections, not by an unattended loop.
- Times are for checking. Finding the proofs took far longer.
- Part c and the gearbox were made for testing.
- Gears: one tooth's worth of turning, not a whole turn (not proven that one follows from the other).
- The translator from STEP to equations is trusted, not proven. How it did on strangers' files: UNSEEN2_RESULT.md.
- AnTT is a research preview.
- Nothing can find a proof of every true claim. For claims in polynomials over the geometry there is always a method,
  but it can take impractically long; for claims about arbitrary functions, as in 1 and 3, there is none in general.

Run: `python3 tools/capped.py 8 200 sh geo/test/try.sh NAME PROOF FACTS...`; for 4, `tools/hook.py FACTS OUT` writes the certificate
and `USES=geo/test/One.antt` adds the general proof.
