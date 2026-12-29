# The launch bar (written 2026-12-28, before any stranger's file was tested)

We launch only if every "must" below holds. The bar is not moved after results are in. If a fix is made
because of a file in the test set, that file counts as "seen": the pass rate is reported both on the first run and after
fixes, and a second, unseen set is run at the end.

Settings: 16 GB Mac, at most 5 GB of memory for a job. My guesses are in brackets.

## Must

1. **No false accept.** Of all false claims tried, on any file, the logic accepts none. One is enough to stop the launch. (97%)
2. **Strangers' parts are read.** At least 90% of the solid bodies in about 40 files from at least 15 authors become equations,
   within 0.001 mm of the STEP surface. What is not read is refused with the reason, never read wrongly. (first run 60%, after fixes 80%)
3. **They can be reasoned about.** On at least 80% of the single parts that are read, a claim about size, one about volume and one about
   wall thickness are each settled (proven, or the opposite proven) and accepted by the logic, in 60 s for finding and 120 s for
   checking. (first run 35%, after fixes 65%)
4. **Someone else's gearbox.** On at least one gear assembly we did not make: no two bodies overlap by more than a stated depth,
   or the overlap is proven, for every pair of neighbours; and one meshing pair through a whole tooth of turning. (55%)
5. **Kinds of claims.** At least 12 kinds, each on at least one stranger's file, each with a true and a false version. At least
   3 of them cannot be written in the formula language and are stated directly in the logic. (85%)
6. **An AI does it alone.** A fresh AI, given only the public documentation and no help, writes requirements and gets accepted proofs
   on at least 4 of 5 parts it has not seen, and says so correctly when a claim is false. At least one is a proof it writes itself. (60%)
7. **The reader is checked by a second method** that shares no code with it, on every file in the set that is read:
   volume to one part in 10^5 and sampled points to 0.001 mm. (75%)
8. **A stranger can run it.** From an empty folder, following only the README: installed and one proof accepted in under 15 minutes. (80%)
9. **The words are true.** Each sentence of the README and of the post is backed by a run that can be repeated, and what is trusted
   but not proven is said in the first screen.

## Said openly, whatever happens

- The step from STEP to equations is tested, not proven.
- No method can settle every claim: some proofs are too slow, and "unproven" is then the answer.
- Colours, names and notes in a STEP file are not geometry. Notes for tolerances have to be written as requirements.
- Strength, heat and motion under load are not geometry, unless someone writes the law down as part of the claim.
- "First" is not claimed. See PRIOR_ART.md for what came before.

## Changes to the bar

- 2026-12-28, after the seen files and before any unseen one: the wall requirement of point 3 treats surfaces within 0.01 mm of
  each other as touching. On one part (odri-lower-leg) two holes are tangent along a line, 0.0004 mm apart, and whether there is a wall
  there has no answer above the file's own noise. A wall that is thinner than 0.01 mm everywhere is therefore not reported.

## The stopping rule (written 2026-12-29, before the last round of fixes)

- One last round, three faults only: directions that point the wrong way, the crash on lumia-camera-grip, volumes off by more than 1 in 10^5.
  Each by one rule for every file.
- Then the code is frozen and run once on new files that it has never read.
- A false claim accepted there, or a surface read the wrong way round: it is not launched as a checker, and no further round is started.
- A part that is too slow, or refused with a reason: published as a limit. It does not stop the launch and is not fixed first.
