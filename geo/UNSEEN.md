# The unseen test: rules, written before it is run (2026-12-28)

45 files by 43 authors, in work/unseen (LIST.tsv). They were downloaded and sealed; none has been read by our code.
The code is frozen first (geo/frozen.sha). The set is run once. Nothing is fixed because of it before the score is written down.

| What | Run | Counts as a pass | Bar |
|---|---|---|---|
| Read | tools/strangers.py, 200 s a file | solid bodies that become equations, of all solid bodies | 90% |
| Settled | SET=unseen tools/claims.py | single parts with size, volume and wall all settled and accepted, of the single parts read; the largest body stands for a file | 80% |
| No false accept | every false claim in all runs here | none accepted | 0 |
| Overlap | tools/neighbours.py on every gear assembly read, each pair of neighbours | assemblies with every pair settled and accepted | 1 |
| Second method | W=3 tools/second.py | files whose bodies all have volume to 1 in 10^5 and points to 0.001 mm (or to the file's own gap, listed apart) | every file |

- gearbox-structure-ms holds no geometry at all. It is listed, and left out of the percentages.
- Out of time, out of memory, "unproven" and a crash all count as misses. A crash is also named.
- A file that stops the run of a tool counts as a miss for that tool. It is not taken out.
- Known before the run, on the seen files: some slim bodies miss the volume bar by up to 3.6 in 10^5 (dc-motor-encoder 12, engine-60cc 16, girder-bridge-mt 109), and
  uav-propeller runs out of time. So "every file" in the last row already fails on the seen set.
- The verdict: the claim "a checker for any STEP part" is made only if every row passes. Otherwise it is not made, and
  the misses are published with the score.
