# The unseen test: result (run once on 2026-12-28, code frozen at 21:21, nothing fixed since; last file measured 2026-12-29)

| What | Score | Bar | |
|---|---|---|---|
| Read | 1005 of 1006 bodies; 43 of 44 files with geometry in full. lumia-camera-grip body 1 crashes (below) | 90% | pass |
| Settled | 26 of 28 single parts (93%); all five claims on each. Missed: crane-hook, fx3-side-grip (too slow) | 80% | pass |
| False accepts | 0 of 56 false claims on single parts | 0 | pass |
| Overlap | 3 of 5 assemblies with every pair settled: crap-cycloidal-gearbox (705 pairs), so101-gear-gripper (6), tt-motor-gearbox (2) | 1 assembly | pass |
| Second method | 33 of 44 files as run; 38 of 44 once finer meshes cleared five (below) | every file | MISS |

The rule written before the run: "a checker for any STEP part" is claimed only if every row passes. It does not, so it is not claimed.

## Second method: the six files that miss

- **lumia-camera-grip**, body 1: a CRASH. "cannot tell which side of a spline face is out". No claim can be made about this body. The read run had
  counted it as read, because the crash comes only when the first claim is asked. That was wrong and is corrected in the table.
- **harness-housing**: some of our outward directions point INTO the material (3 of 60 sampled, all near (-1.8, 5.7, 2.5), on faces 53 and 83).
  The file's own faces, OpenCASCADE's in/out test and a mesh all say so. Volume is off by about 1 in 10^4. The file is broken there (OpenCASCADE calls the solid
  invalid; our reader measured a 0.49 mm gap in it), but our reader should have refused it and did not. A claim that leans on
  those directions could be decided wrongly.
- **microduck-robot**: volume of body 10 off by 6 in 10^5 (mesh and integral agree against us), of body 15 by up to 1.5 in 10^4 (they differ).
- **joint-actuator-sg**: volume of body 14 off by about 3 in 10^5 (converged mesh). Body 12 by 2 in 10^5 against the integral; its mesh is broken, so undecided.
- **flat-hex-screw**: volume off by 2 in 10^5.
- **fx3-side-grip**: no result, out of time (60 s).

So a volume claim is only as good as about 1.5 in 10^4 on these files, not 1 in 10^5.

## Flagged, then cleared (the first reference was wrong, not ours)

- Points off the surface: lens-clamp, crane-hook, roller-conveyor (body 8), and the bolts and nuts of joint-actuator-sg. OpenCASCADE's distance said up to 0.15 mm;
  a mesh of the same faces passes within 0.0006 mm of every point looked at.
- Volume: crap-cycloidal-gearbox (24 equal bodies) and deathwatcher-rc-car (11 bodies). One of each kind was meshed finer: ours is within 6 in 10^6 of
  the finest mesh. For rc-car 120 to 123 that needs extrapolating the meshes.
- crane-hook's size. OpenCASCADE's box ends at x = 26.000; a point of the STEP surface is at 29.133, and two meshes agree. The proof is right.
- Directions: 15 of 60240 flagged, 39 undecided. 12 of the 15 agree with the nearest mesh normal (edges and thin places). The other 3 are harness-housing's, above.

## Overlap

- Neighbours in the gear assemblies: 1098 pairs, 1088 settled, 10 out of time (planetary-10p is one body, so it has none):
  - crap-cycloidal-gearbox: 705 of 705
  - cycloidal-actuator-n35: 202 of 203 (2-17 out of time)
  - joint-actuator-sg: 173 of 182 (5-9, 9-13, 13-16 to 13-20, 29-37, 29-39 out of time); 53 of the 173 are proven to overlap
  - so101-gear-gripper: 6 of 6, one proven to overlap
  - tt-motor-gearbox: 2 of 2, one proven to overlap
  - "Does not overlap" here means by no more than about 0.05 mm. A body wholly inside the other's material is not caught.
- joint-actuator-sg pairs that disagree with OpenCASCADE, both looked into: 1-9 really overlaps, by about 0.02 mm, less than the 0.05 mm the claim
  is about, so the proof is right. 3-13: we proved an overlap where OpenCASCADE's shared shape is empty; its own in/out test finds about 3.4 mm^3
  inside both bodies (31 of 20000 points), so the proof is right.
  28-31 to 28-34: OpenCASCADE finds 0.3 mm^3 shared, a skin about 0.005 mm thick (a press fit), again under the 0.05 mm of the claim.
