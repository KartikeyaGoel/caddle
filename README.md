# certcad

You write a requirement about a solid part. certcad reads the part's STEP file, looks for a proof that the requirement holds at **every** point
of its surfaces, and has a proof assistant ([AnTT](https://github.com/anthropics/rattle), the one beneath Rattle) check that proof. If the requirement
is false, it proves that instead and shows where.

    $ ./certcad examples/planetary.step examples/ring-turns.req 60
    claim 1: PROVEN, ...
      logic: ACCEPTED, ...

That example: while the ring gear and a planet turn through one tooth, no point of one comes within 0.02 mm of the other. Not sampled: proven for every
angle in the range and every pair of points.

## What is proven, and what is only trusted

- **Proven:** the requirement, for every point of the surfaces as certcad read them. The search that finds the proof is not trusted; AnTT checks the result.
- **Trusted, tested, not proven:** the step from the STEP file to those surfaces (`tools/step.py`, `read_part` in `src/bin/geo.rs`, and OpenCASCADE, which
  parses the file), the step from your text to the formula, and AnTT itself, which is a research preview.
- **To a tolerance:** outlines of faces are followed to within 0.0005 mm (closer on parts under 100 mm); surfaces of high degree are replaced by cubic
  ones within 0.0001 mm and 0.0001 radians. If the faces in your file miss each other by more than 0.001 mm, certcad says so.
- **Not covered:** strength, heat, wear, material. Notes and tolerances written in the file are not read: write them as requirements.
- **It can fail to decide.** `UNPROVEN` means the built-in search found no proof. It never means true. You, or an AI, can write the proof in AnTT
  instead: the checker does not care where a proof comes from, and refuses a wrong one ([examples](geo/TEST.md)).
- **Read what was proven.** AnTT refuses a wrong proof, and one that assumes something unproven. It cannot know what you meant. In a hand-written or AI-written
  file, read the statement under `THE CLAIM`: a correct proof of an easier statement is accepted.

## How it did on files it had never seen

The code was locked, then run once on 49 files by 49 authors. The bars were written down before the run.

- **Read:** 837 of 838 solids. The reader crashed on one, which OpenCASCADE calls invalid.
- **Settled:** 25 of 29 single parts, with size, volume and wall thickness all proven or disproven. The other four: two ran out of time, one stayed unproven, one is the crash.
- **False claims:** 56 tried, 56 disproven, none accepted.
- **One bar missed:** on one thin plate whose faces do not quite meet, our volume is 5 in 10,000 off a fine mesh of the same faces. So a volume claim is only as sharp as the file.
- **Speed:** half of the proofs were found within 0.5 s and checked within 1.4 s. The slowest search that succeeded took 20 s (limit 60 s).

Every miss, and what was cleared by hand afterwards: [the full result](geo/UNSEEN2_RESULT.md).

## Install

macOS or Linux (only macOS is tested so far). The first build takes a while and about 4 GB of memory. You need git, `jq`, [Rust](https://rustup.rs) and conda ([miniforge](https://github.com/conda-forge/miniforge)).

```bash
conda create -y -n certcad -c conda-forge python=3.13 pythonocc-core=7.9.3 numpy
```

```bash
conda activate certcad
```

```bash
sh install.sh
```

`install.sh` fetches AnTT at a fixed commit, builds it and the proof finder, and checks one small proof.

## Use

```bash
./certcad examples/block.step
```

lists the bodies with their numbers, names and sizes. Then write a requirement ([the language](geo/LANGUAGE.md)):

    # walls of examples/block.step: the part is 40 x 30 x 20 mm with a 10 mm hole. Its volume, to 2 mm^3:
    require total V = dot(p, area(p)) / 3 over p: 22428 mm^3 < V < 22431 mm^3

```bash
./certcad examples/block.step geo/req/volume.req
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

## Licence

Apache-2.0. The example parts were made for this project. The test files belong to their authors and are not included; `geo/UNSEEN_LIST.tsv` says where they are.
