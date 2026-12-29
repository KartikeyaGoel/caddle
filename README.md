# Caddle

You write a requirement about a solid part. Caddle reads the part's STEP file, looks for a proof that the requirement holds at **every** point
of its surfaces, and has a proof assistant ([AnTT](https://github.com/anthropics/rattle), the one beneath Rattle) check that proof. If the requirement
is false, it proves that instead and shows where.

    $ ./caddle examples/planetary.step examples/sun-turns.req
    claim 1: PROVEN, 9791 steps, 0.133 s
      logic: ACCEPTED, 295 modules from scratch in 3.18 s

That example: in a planetary gearbox, the sun and a planet turn through one whole tooth and never touch. Not sampled: proven for every
angle in the range and every point of both gears. With the planet turning the wrong way against the ring, it proves that they collide, and shows where:

    $ ./caddle examples/planetary.step geo/req/planetary/wrongway.req
    claim 1: FAIL, the opposite is proven, 8.667 s; 160500 steps, not true at ...
      logic: ACCEPTED, 281 modules from scratch in 2.07 s

## What is proven, and what is only trusted

- **Proven:** the requirement, for every point of the surfaces as Caddle read them. The search that finds the proof is not trusted; AnTT checks the result.
- **Trusted, tested, not proven:** the step from the STEP file to those surfaces (`tools/step.py`, `read_part` in `src/bin/geo.rs`, and OpenCASCADE, which
  parses the file), the step from your text to the formula, and AnTT itself, which is a research preview.
- **To a tolerance:** outlines of faces are followed to within 0.0005 mm (closer on parts under 100 mm); surfaces of high degree are replaced by cubic
  ones within 0.0001 mm and 0.0001 radians. If the faces in your file miss each other by more than 0.001 mm, Caddle says so.
- **Not covered:** strength, heat, wear, material. Notes and tolerances written in the file are not read: write them as requirements.
- **It can fail to decide.** `UNPROVEN` means the built-in search found no proof. It never means true. You, or an AI, can write the proof in AnTT
  instead: the checker does not care where a proof comes from, and refuses a wrong one ([examples](geo/TEST.md)).
- **Read what was proven.** AnTT refuses a wrong proof, and one that assumes something unproven. It cannot know what you meant. In a hand-written or AI-written
  file, read the statement under `THE CLAIM`: a correct proof of an easier statement is accepted.
  And make the facts it rests on yourself, from your own STEP file ([how](geo/TEST.md)): they hold the part.

## How it did on files it had never seen

The code was locked, then run on 49 files by 49 authors, with the bars written down before. The step where AnTT checks the proofs had to be run a second
time, after a fault in a script ([what happened](geo/UNSEEN2_RESULT.md)). These are the second run's numbers.

- **Read:** 837 of 838 solids. The reader crashed on one, which OpenCASCADE calls invalid.
- **Settled:** 22 of 29 single parts, with size, volume and wall thickness all proven or disproven. The bar was 80%, this is 76%. Of the other seven, five ran out of time
  (60 s to find, 120 s to check), one stayed unproven, one is the crash.
  With 5 minutes for a check instead of 2, it is 25 of 29.
- **False claims:** 56 tried, none accepted. 55 were disproven; for one the check ran out of time.
- **Shapes:** checked by a second method, every volume measured is within 1 in 10,000 of the file's own surfaces. One failed that bar at first; the fault was in the second method,
  which was then corrected ([how](geo/UNSEEN2_RESULT.md)).
- **Speed:** half of the proofs were found within 0.5 s and checked within 2.2 s. The slowest took 11 s to find and 78 s to check.

Every miss, and what was cleared by hand afterwards: [the full result](geo/UNSEEN2_RESULT.md).

## Install

```bash
git clone https://github.com/KartikeyaGoel/caddle && cd caddle && sh install.sh
```

That fetches everything it needs into this folder and proves one small claim. It takes about 15 minutes and 4 GB of disk. It changes nothing outside the folder; to uninstall,
delete it. macOS and Linux (only an Apple silicon Mac is tested so far). You need git and a C compiler: `xcode-select --install` on a Mac.

## Use

```bash
./caddle examples/block.step
```

lists the bodies with their numbers, names and sizes. Then write a requirement ([the language](geo/LANGUAGE.md)):

    # walls of examples/block.step: the part is 40 x 30 x 20 mm with a 10 mm hole. Its volume, to 2 mm^3,
    # measured from a point inside it:
    require total V = dot(p - (20 mm, 15 mm, 10 mm), area(p)) / 3 over p: 22428 mm^3 < V < 22431 mm^3

```bash
./caddle examples/block.step geo/req/volume.req
```

The answer counts only with `logic: ACCEPTED`. Exit status: 0 proven, 2 the opposite proven, 3 not settled.

What the language cannot say can be stated in AnTT directly, over the same surfaces: a way through a part, any rotation, any manufacturing error within a
bound ([examples and results](geo/TEST.md)).

## How it works

1. `tools/step.py` turns every face of the STEP file into patches (ratios of polynomials) with outlines. All surface kinds end up in this one form.
2. `src/bin/geo.rs` cuts them along the outlines into pieces, reads the requirement as a formula, and searches: it halves pieces until ranges of
   polynomials settle every case. It writes down the cuts, not the arithmetic.
3. `geo/src/*.antt` holds the theorem, proven once: if that record of cuts checks out, the formula holds for every point. AnTT runs the check.

The method, searched subdivision checked by a proof assistant, is not new: see [prior art](geo/PRIOR_ART.md).

## Use it with an AI

Any AI that writes CAD code and can run commands can use this: have it export STEP, write the requirements after [the language](geo/LANGUAGE.md) for you to approve, and run `./caddle`.
When a claim is false it gets the spot, and can change the part and try again.

## Talk to me

Using Caddle at work, or have a part it can't prove? I'd like to hear about it: [LinkedIn](https://www.linkedin.com/in/kartgoel), [X](https://x.com/kartgoel0225), or open an issue with the STEP file.

## Licence

Apache-2.0. The example parts were made for this project. The test files belong to their authors and are not included; `geo/UNSEEN_LIST.tsv` says where they are.
