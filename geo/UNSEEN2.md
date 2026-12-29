# The second unseen test: rules, written before it is run (2026-12-29)

49 new files by 49 authors, none in either earlier set, in work/unseen2 (LIST.tsv; a quota sample by kind and exporter, not a random one). They were collected by a separate agent that was told not to
pick by difficulty. None has been read by our code. The code is frozen first (geo/frozen2.sha). The set is run once. Nothing is fixed
because of it before the score is written down, and this is the last round (LAUNCH.md, the stopping rule).

Stops the launch:

| What | Run | Bar |
|---|---|---|
| No false accept | every false claim in all runs here | 0 accepted |
| No surface the wrong way round | tools/second.py, 60 directions a body; every one flagged is compared with the file's own surface there | 0 that disagree with it |
| No shape read wrongly | tools/second.py: size of the volume, and points on the surface to 0.001 mm (or the file's own gap) | 0 bodies whose volume is off by more than 1 in 10^4, once the reference has been checked by a finer mesh |

Published as a limit, does not stop it:

| What | Run | Bar last time | |
|---|---|---|---|
| Read | tools/strangers.py, 200 s a file, then tools/reads.py | 90% of solid bodies | refused with a reason, too slow and crashes are each named |
| Settled | SET=unseen2 tools/claims.py | 80% of single parts with size, volume and wall all settled | |
| Overlap | tools/neighbours.py on every gear assembly read | 1 with every pair settled | |
| Fine volume | tools/second.py | 1 in 10^5 on bodies whose own faces meet to 0.0001 mm; the others are listed apart | |

- Why two volume bars: where a file's own faces miss each other, its volume has no fifth digit. On such files OpenCASCADE's integral and a mesh of the same
  faces already differ by 1 in 10^4 (flat-hex-screw 8 in 10^5, microduck-robot body 15 1.2 in 10^4).
- The references disagree with each other too, by up to 5 in 10^5 on clean files. So a volume counts as off by how far it lies outside both of them,
  the integral and a fine mesh of the same faces. (The fault found on microduck-robot body 10 lay outside both.) A mesh that is not closed (its areas do not add up to zero) is not used. Where a closed
  mesh and the integral differ by more than 1 in 10^3, the solid is not a valid one (harness-housing) and the mesh counts.
- A body that is refused or out of time is a miss for that row. It is not taken out. Files without a solid are listed and left out of the percentages.
- LAUNCH.md point 2 (90%), 3 (80%) and 4 still have to hold. If one fails, the claim is narrowed to what was measured or not made.
