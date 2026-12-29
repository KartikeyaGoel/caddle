# The second unseen test: result (49 files, 49 authors, run once on 2026-12-29)

The code was locked at 08:44 (geo/frozen2.sha). The rules were written first: UNSEEN2.md.

**The checking step was run twice, because the first time it checked nothing.** The script that hands a proof to AnTT (`geo/logic.sh`) did not notice when the
proof could not be loaded. Locking the files made one of them read-only, so no proof was loaded, and AnTT accepted the library alone. All 278 acceptances of that
run are void. The script now refuses unless every module of the proof was among those checked (`geo/test/broken.sh` tests that). Then every claim was found and
checked again. The script is the only file changed for that run (geo/frozen3.sha). The reader, the search and the theorems are as locked. The scores below are the second run's; they are lower.

| What | Score | Bar | |
|---|---|---|---|
| No false accept | 56 false claims on single parts: 0 accepted. 55 disproven; for one the disproof was found, but checking it ran out of time | 0 | pass |
| No surface the wrong way round | 0 backwards. 9 directions were flagged on 4 bodies, all cleared by hand (below) | 0 | pass, after a look by hand |
| No shape read wrongly | All 836 bodies measured are within 2 in 10^5 in volume (bar 1 in 10^4). By the yardstick used first, one was over: simulator-hull body 0, by 5 in 10^4 | 0 | **MISS** as first scored, pass with the corrected yardstick (below) |
| Read | 837 of 838 solids, 48 of 49 files | 90% | pass |
| Settled | 22 of 29 single parts (76%) with size, volume and wall all settled | 80% | **MISS** |
| Overlap | 138 of 147 pairs of neighbours settled, in 7 gear assemblies; 3 of the 7 in full: gear-and-pinion (1 pair), aircharge-gear-box (5), flydrive-worm (20) | 1 assembly | pass |

## The volume that looked wrong: simulator-hull body 0

As scored by the rules written before the run, this was a miss: a thin plate, 2.2 m long, where ours was 5 in 10^4 off a mesh of the same faces (225,115 mm^3
against 224,998). OpenCASCADE's integral gave a third number, 225,261.

The cause was found afterwards, and it is the yardstick. The plate's faces miss each other at their edges by up to 0.0048 mm. A mesh joins them by putting its corners on
the shared edge, which is not quite on the face, and on a large face with few triangles that moves the whole face. So `tools/second.py` now integrates over the file's own faces, point by
point, and that number alone counts wherever OpenCASCADE's integral and ours differ by more than 1 in 10^5. (Before, anything between the integral and the mesh passed. The new rule is the stricter one.)
It gives the known volumes of a block, a sphere and a torus to 3 in 10^6 or better. **It was changed after seeing the result, so judge it for yourself.** All the files were measured again with it:
836 bodies, all within 2 in 10^5; 830 are within 1 in 10^5. One small part of leader-arm occurs 43 times with the same volume; it was measured with the new method on two of them. The reader was not touched.

**A real weakness turned up on the way.** Where faces miss each other, the volume formula depends on the point it is measured from. For this plate it gives 225,115 from the
middle of the part, but 226,544, 0.6% more, from the file's origin 2.4 m away. The proof is right about the formula, but that is not the volume anyone means. The claims in this test
were all measured from the middle of the part. The examples now do so too, and the tool says so when a claim has a total and the file has gaps over 0.001 mm (geo/frozen4.sha; the proofs it writes are the same byte for byte
on four parts compared). Even from inside, two points 0.3 m apart differ by 1 in 1000 on this plate: that is how sharp the file is.

## Flagged, then cleared by hand

This was done after seeing the results, so judge it for yourself.

- **simulator-hull body 8**, a 5.5 m hull whose solid OpenCASCADE calls invalid: 4 of 60 directions flagged and points up to 0.012 mm off; in 750 more places up to 0.09 mm.
  Two of the file's faces (8 and 17) end 1.8 mm short of their own edges, by OpenCASCADE alone. Our reader carries the surface on to the edge, and tells the user about a
  gap of 2.06 mm. The flagged directions agree with the nearest face to 0.9996 or better, so none is backwards.
- **faulhaber-22gpt-2stage body 7 (3), nx-robot-444 bodies 14 and 28 (1 each):** the points lie 0.00002 to 0.00006 mm past the edge of a flat face, where the lookup finds no face. That face's
  direction agrees to 1.00000.

## The other misses

- **remix-socket-slider:** the reader crashes on it. OpenCASCADE calls its only solid invalid.
- **airnote-bottom-case, x-carriage-sheet:** the wall claim ran out of time (60 s).
- **speedboat-jet-impeller:** the wall claim came back unproven after 30 s.
- **sheet-pedalboard, reducing-tee** (wall) and **simulator-hull** (volume): the proof was found, but checking it did not finish within the 120 s allowed.
  Given more time afterwards, all four were accepted, in 129, 267, 288 and 288 s. That would make it 25 of 29 parts and 56 of 56 disproven, but it is not what the rules allowed.
- **Pairs in gear assemblies:** over 5 GB while checking for 3 pairs (osford 1-3, crane 2-3 and 4-6); out of time for 3 of 20 in crane-gearbox (body 3 against 4, 7 and 8), 1 of 24 in creo-sun-planet and 1 of 75 in
  cycloidal-compound. One more there has a computed spot where it fails, but no proof (OpenCASCADE agrees: 11.8 mm^3 shared). Of the 138 settled, 17 are proven to run into each other. OpenCASCADE's shared volume
  contradicts none of the 138. The eighth assembly, faulhaber-22gpt-2stage, has no two bodies that come close enough to ask.
- **osford-2phase-gearbox body 0:** the second method ran out of time. Its other two bodies are clean. Not measured, so not counted as right.

## Speed, on the 133 settled claims

Median 0.5 s to find and 2.2 s to check. 110 of them took under 10 s in all; the slowest search took 11 s and the slowest check 78 s. Mac with 24 GB, at most 5 GB for one job.

## The files

48 hold real solids that a strict check accepts, except two invalid ones (remix-socket-slider and simulator-hull body 8). In 20 of 49 the faces miss each other by more than 0.001 mm. That is normal for exported STEP.

The tool was called certcad when it was locked: in the .sha lists that is the file caddle. It, Cargo.toml and Cargo.lock differ from the locked ones in the name alone; geo/test/all.sh was rewritten for the example parts. Some files listed there were development tools and are not published.
