# The second unseen test: result (49 files, 49 authors, run once on 2026-12-29)

The code was locked at 08:44 (geo/frozen2.sha) and has not changed since. The rules were written first: UNSEEN2.md.

| What | Score | Bar | |
|---|---|---|---|
| No false accept | 56 false claims on single parts: all 56 disproven, 0 accepted | 0 | pass |
| No surface the wrong way round | 0 backwards. 9 directions were flagged on 4 bodies, all cleared by hand (below) | 0 | pass, after a look by hand |
| No shape read wrongly | 1 body of the 836 measured is over the volume bar: simulator-hull body 0, by 5 in 10^4 | 0 | **MISS** |
| Read | 837 of 838 solids, 48 of 49 files | 90% | pass |
| Settled | 25 of 29 single parts (86%) with size, volume and wall all settled | 80% | pass |
| Overlap | 141 of 147 pairs of neighbours settled, in 7 gear assemblies; 4 of the 7 in full: gear-and-pinion (1 pair), aircharge-gear-box (5), osford-2phase-gearbox (2), flydrive-worm (20) | 1 assembly | pass |

## The miss: simulator-hull body 0

A thin plate, about 106,000 mm^2 of surface. Ours says 225,115 mm^3. OpenCASCADE's integral says 225,261, a converged mesh of the same faces 224,998.
Ours lies between them. The two references differ by 1.2 in 10^3, and for that case the rule written before the run says: the mesh counts. Against the
mesh we are 5 in 10^4 off, and the bar is 1 in 10^4. So it is a miss.

What is behind it: the plate's faces miss each other at their edges by up to 0.0048 mm. The difference to the mesh is what a shift of the whole
surface by 0.0011 mm would make. At 60 sampled places our surface is within 0.00001 mm of the file's. No method here can say which volume is the right one.
What it means for a user: a claim about volume is only as sharp as the file. On a thin part with gaps, one closer than about 1 in 10^3 can be decided wrongly.
Of the 835 other bodies measured, none is over 1 in 10^4 once checked with a finer mesh; 790 are within 1 in 10^5.

## Flagged, then cleared by hand

This was done after seeing the results, so judge it for yourself.

- **simulator-hull body 8**, a 5.5 m hull whose solid OpenCASCADE calls invalid: 4 of 60 directions flagged and points up to 0.012 mm off; in 750 more places up to 0.09 mm.
  Two of the file's faces (8 and 17) end 1.8 mm short of their own edges, by OpenCASCADE alone. Our reader carries the surface on to the edge, and tells the user about a
  gap of 2.06 mm. The flagged directions agree with the nearest face to 0.9996 or better, so none is backwards.
- **faulhaber-22gpt-2stage body 7 (3), nx-robot-444 bodies 14 and 28 (1 each):** the points lie 0.00002 to 0.00006 mm past the edge of a flat face, where the lookup finds no face. That face's
  direction agrees to 1.00000.
- **dust-separator-impeller:** the first mesh was too coarse. With a finer one ours is within 0.6 in 10^4 of the integral. The file's own faces miss each other by 0.07 mm.

## The other misses

- **remix-socket-slider:** the reader crashes on it. OpenCASCADE calls its only solid invalid.
- **airnote-bottom-case, x-carriage-sheet:** the wall claim ran out of time (60 s).
- **speedboat-jet-impeller:** the wall claim came back unproven after 30 s.
- **Pairs in gear assemblies:** out of time for 3 of 20 in crane-gearbox (body 3 against 4, 7 and 8), 1 of 24 in creo-sun-planet and 1 of 75 in
  cycloidal-compound. One more there has a computed spot where it fails, but no proof (OpenCASCADE agrees: 11.8 mm^3 shared). Of the 141 settled, 17 are proven to run into each other. OpenCASCADE's shared volume
  contradicts none of the 141. The eighth assembly, faulhaber-22gpt-2stage, has no two bodies that come close enough to ask.
- **leader-arm** (volume 6 in 10^5) and **airnote-bottom-case** (3 in 10^5): inside the bar for launch, outside the finer one of 1 in 10^5. Their faces miss each other by 0.015 and 0.036 mm.
- **osford-2phase-gearbox body 0:** the second method ran out of time. Its other two bodies are clean. Not measured, so not counted as right.

## Speed, on the 137 settled claims

Median 0.5 s to find and 1.4 s to check. 127 of them took under 10 s in all; the slowest search was 20 s. Mac with 24 GB, at most 5 GB for one job.

## The files

48 hold real solids that a strict check accepts, except two invalid ones (remix-socket-slider and simulator-hull body 8). In 20 of 49 the faces miss each other by more than 0.001 mm. That is normal for exported STEP.

The tool was called certcad when it was locked: in geo/frozen2.sha that is the file caddle, and its text differs from the locked one in the name alone. Some files listed there were development tools and are not published.
