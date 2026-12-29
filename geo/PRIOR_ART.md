# Prior art: what already exists, and what could honestly be called "first"

Search closed 2026-12-29 (two more searches that day found nothing nearer). "Read" means I opened the paper, README or docs. I built and ran nobody else's proofs.

## Verdict

No broad "first" survives. Every ingredient has been done: a real CAD model taken into a proof assistant (2009), a language
of "for every point" requirements with clearance at every rotation angle (2019), searched subdivision proofs replayed by a
proof assistant (2013), a machine-checked gear clearance (Dec 2026), a STEP file to a Lean clearance verdict (Dec 2026), and a
STEP-reading CAD kernel in Rattle (Dec 2026). What I did not find is the combination: requirements the user writes, over
every boundary point of the curved surfaces in a STEP file, with proofs found by search and checked by a general-purpose
proof assistant. That is a claim about a combination, and it is only "we found none". Several of the closest projects are
weeks old, so it can expire any week.

## Closest works

### Would kill a loosely worded claim

| Work | What it proves | Input | What checks it | How this project differs |
|---|---|---|---|---|
| [Kohlhase, Lemburg, Schröder, Schulz, Formal Management of CAD/CAM Processes](https://kwarc.info/kohlhase/papers/fm09.pdf), 2009. Read | A CAD design (extruded circle) implements an abstract cylinder, as point sets in R^3 | SolidWorks model, through a plug-in | Isabelle/HOL, via HasCASL and Hets; semi-automatic | Theirs is one simple shape, not STEP and not free-form surfaces. Ours searches for the proof per part |
| [Sherman, Michel, Carbin, Sound and Robust Solid Modeling (StoneWorks)](https://people.csail.mit.edu/sherman/papers/icfp19.pdf), ICFP 2019. Read | Requirements with "for all" and "exists" over points of shapes; minimum clearance of a cam and piston from their enclosure over **all** angles | Shapes coded by hand in its language | Its own exact-real-arithmetic implementation; no separate proof | Ours reads STEP and leaves a proof that another program checks |
| [eng-cert-lean](https://github.com/test1card/eng-cert-lean), Dec 2026. Read | PROVED / REFUTED / INDETERMINATE on a working clearance of a part | STEP files | Lean 4 kernel, on numbers measured by FreeCAD/OCCT and CalculiX | Lean there checks that measured numbers meet the rule, not that the surfaces do. Ours quantifies over the surface points |
| [Noperthedron in Lean](https://github.com/jcreedcmu/Noperthedron), 2025-26, after [arXiv 2508.18475](https://arxiv.org/abs/2508.18475). README read | A polyhedron cannot pass through itself, for **all** rotations | One polyhedron, coded in | Lean 4 with its three standard axioms; an untrusted search writes the subdivision tree | Same method. Not CAD, one shape, flat faces |
| [cadrt](https://github.com/rvdende/cadrt), Dec 2026. Read | A B-rep kernel has no undefined behaviour and its solids and meshes are closed | Reads and writes STEP, has NURBS | Rattle, with AnTT underneath; no axioms | It says where the faces lie "is tested, not proved". That is the part ours proves |
| [axial_strainwave](https://github.com/asingleoat/axial_strainwave), Dec 2026. Read | Gear-tooth gap is never negative over the full phase range | Ideal formulas for the teeth | Lean 4 and Mathlib. Its author warns that it is machine-written and unwarranted | Ours starts from the surfaces in the file. Theirs covers a full cycle; ours covers about one tooth |
| [Correct-by-construction G-code](https://arxiv.org/html/2605.10568), 2026. Read | Proposal: the tool's swept volume avoids obstacles, in separation logic | STEP through OpenCASCADE, turned into padded voxels | No named kernel and no experiments | STEP, logic and swept collision were already proposed together. Ours runs, and keeps the curved surfaces |
| [geomsolver / cad-kernel](https://github.com/bmander/geomsolver/releases/tag/cad-kernel-v0.44.0), 2026. Release notes read | A gap that no two solids' faces are nearer than | STEP, splines, offsets, gears | Its own error bounds in code; no proof assistant | The nearest "proved gap on real CAD surfaces". The function is not public yet. No proof object |

### The method is not new

| Work | What it proves | What checks it |
|---|---|---|
| [Muñoz, Narkawicz, Bernstein polynomials in PVS](https://link.springer.com/article/10.1007/s10817-012-9256-3), 2013. [README read](https://github.com/nasa/pvslib/blob/master/Bernstein/README.md) | "For all" and "exists" polynomial inequalities on boxes, automatically | PVS |
| [NASA conflict detection for polynomial trajectories](https://shemesh.larc.nasa.gov/fm/papers/Infotech-2015-0795.pdf), 2015. First page read | Sound and complete detection of lost separation; aircraft are points | PVS |
| [Solovyev, Hales, nonlinear inequalities](https://arxiv.org/abs/1301.1702), 2013. Read | Searched subdivision certificates, for the Kepler proof | HOL Light |
| [NLCertify](https://arxiv.org/abs/1405.5668), 2014, and [sums of squares in Coq](https://arxiv.org/abs/1404.7282). Snippets only | Polynomial and wider real inequalities | Coq |
| [C-IRIS](https://arxiv.org/abs/2302.12219), 2022-24. Read | Whole regions of robot joint angles are collision-free (convex links) | Numerical sums-of-squares certificates; no proof assistant |
| Active corners: [method](https://arxiv.org/abs/2207.07259), [PVS](https://jeannin.github.io/papers/kheterpal2022formalization.pdf) (read), [automatic certificates, 2026](https://link.springer.com/chapter/10.1007/978-3-032-28079-4_25) (**unverified**, abstract only) | A moving polygon misses obstacles; planar | PVS, a certificate per case |

### Verified CAD kernels and shape operations

| Work | What it proves | Limit |
|---|---|---|
| [leancad](https://github.com/netrondev/leancad), Dec 2026. Read | Lean 4: enclosures, some intersections, volume bounds for every recipe | Writes STEP, does not read it. Splines and trimming not proved; proofs not tied to the kernel's code |
| [verified-3d-mesh-intersection](https://github.com/schildep/verified-3d-mesh-intersection), 2026. Read | Lean 4: the mesh returned is the true intersection of the two solids | Triangle meshes. The author claims the first verified 3D CSG operation |
| [rcad](https://github.com/mattiasgronlund/rcad), 2026. README read | Gappa: the error bounds of nine sign filters | Reads and writes STEP. Bounds on arithmetic, not requirements on parts |
| [Veltrix](https://github.com/xiaokaizhou/veltrix), [RattleWorks](https://github.com/xiaokaizhou/rattleworks), Dec 2026. Read | CAD on Rattle; in Veltrix AnTT proves face and edge counts | Topology, not where surfaces are |
| [Anthropic's ray tracer example](https://github.com/anthropics/rattle/tree/main/rattle/examples/ray_tracer). Read | Solids as point sets in Rattle | Not CAD, no files |
| [sdf-kernel](https://github.com/sunderlabs-ug/sdf-kernel), 2026. Read | Lean: distance fields of combined shapes are 1-Lipschitz; tile signs certified | Distance fields, not B-rep |
| [ReIncarnate](https://homes.cs.washington.edu/~ztatlock/pubs/reincarnate-nandi-icfp18.pdf), ICFP 2018. Read | A CAD language compiles correctly to meshes | Proof on paper, not machine-checked |
| [Szalinski](https://arxiv.org/abs/1909.12252), PLDI 2020. Abstract read | Shrinks CSG programs by equality rewriting | Program synthesis; the abstract claims no machine-checked proof |

### Tolerances, dimensions, robots

| Work | What it proves | Limit |
|---|---|---|
| [tolstack / plumbcert](https://github.com/ASM-21/plumbcert), 2026. Read | Lean 4: worst-case tolerance stacks, position tolerances; untrusted search, kernel checks | Dimensions, not surfaces |
| [spec-to-ci-hardware-lean](https://github.com/BenFrohman/spec-to-ci-hardware-lean), Dec 2026. Read | Lean 4: ten clearance theorems on an OpenSCAD actuator, over its full travel | Parameters, not surfaces |
| [FluxKernal](https://github.com/DataFlux-Robot/FluxKernal), 2026. Read | Lean: exact design requirements; a four-bar linkage over the unit circle | Solids themselves validated by OpenCASCADE |
| [platonic-packing](https://github.com/alejandrozu/platonic-packing/pull/95), 2026. Read | Lean: clearance of convex hulls under any small perturbation | Convex and flat-faced |
| [Täubig et al., Guaranteeing functional safety](https://link.springer.com/article/10.1007/s10514-011-9271-y), 2012. **Unverified**, abstract only | Isabelle: area swept by a braking vehicle | Planar safety zone |
| [Dual-arm robot in HOL4](https://ieeexplore.ieee.org/document/6907032/), 2014. **Unverified**, page empty | Collision-free motion planning | Not read |
| [Bezier robot trajectories in Coq](https://inria.hal.science/hal-04312815v2). **Unverified**, blocked | Point robot, straight obstacles (snippet) | Not read |
| [Verified RS-274 interpreter](https://www.osti.gov/servlets/purl/2440340). Snippet only | Why3 and Coq: tool stays in a bounding box | Tool path, not part |

### Companies and checkers without proofs

- [Godela](https://www.trygodela.ai/): AI physics and CAD. Its site claims no proofs, formal verification or guarantees.
- [Spectral Labs Quartz](https://www.spectrallabs.ai/), [cadverify](https://glama.ai/mcp/servers/zachkepe/cadverify) (says "not a proof"),
  [cad-verifier](https://github.com/taxpayer123/cad-verifier), [Roshera-CAD](https://github.com/varun29ankuS/Roshera-CAD): ordinary computed or sampled checks.
- The formal-verification startups I found work on software or mathematics. I found none on mechanical geometry.
- STEP quality (ISO 10303-59, NIST STEP File Analyzer, CADIQ; snippets only) checks files and translations. It proves nothing about a part.

## Claims, one by one

| Claim | Verdict | Because |
|---|---|---|
| First formal verification of CAD, or first proof-assistant proof about a CAD model | False | Kohlhase et al. 2009 |
| First language for requirements over the points of a shape | False | StoneWorks 2019 |
| First guaranteed clearance at every angle | False | StoneWorks 2019; Noperthedron |
| First machine-checked gear clearance | False | axial_strainwave |
| First STEP file to proof-assistant verdict | False | eng-cert-lean |
| First CAD, B-rep or STEP work on Rattle or AnTT | False | cadrt, Veltrix, RattleWorks |
| First verified CAD kernel or boolean | False, and not what this is | leancad, verified-3d-mesh-intersection |
| First searched polynomial certificates checked by a prover | False | PVS Bernstein, Flyspeck |
| First formal tolerance proof | False | tolstack |
| First machine-checked volume bounds of a solid | False | leancad |
| First kernel-checked, user-written requirements over all surface points of a STEP file | No counterexample found | The combination above |

## Wording

**Strongest I would defend:**

> We found no earlier tool (search of 29 December 2026) that reads a STEP file, lets you write your own geometric
> requirements over every point of its surfaces, curved ones included, and has a general-purpose proof assistant check the
> proof with no axioms. The step from STEP to polynomial surfaces is tested, not proven.

"To our knowledge, the first ..." is the same claim. Use it only with both the date and the last sentence.

**Also false or misleading, whoever was first:**

- "Every face becomes *exact* polynomial pieces." In `tools/step.py` offset surfaces are matched to within 0.000001 mm, and
  trim edges are followed by straight pieces to within 0.0005 mm. Say "within a stated tolerance".
- "Arbitrary requirements." The language has comparisons, and/or, every/some point, and totals. `TEST.md` lists claims it
  could not say, such as a way through the part; those were written directly in AnTT.
- "Any true requirement gets proven." The search can give up. Unproven does not mean false.
- "The STEP file is proven" or "verified CAD". The translator is trusted.
- "The gears never touch, at any angle." The tooth proof in `TEST.md` covers 18.5 degrees. Only gears against housing covers every angle.
- "The AI proves it unattended." `TEST.md` says a long session with many corrections.

## What would make the claim count

1. Prove a full turn of the gears, from the one-tooth result plus a proven symmetry of the teeth in the file.
2. Run it on STEP parts made by other people, with requirements written by other people, and publish the refusals too.
3. Shrink the trusted step: have the proof assistant check the match between STEP surfaces and pieces.
4. Ask the authors of StoneWorks, eng-cert-lean, cadrt and geomsolver whether they know of anything closer.
5. Read the unverified items above, and repeat this search the day before release.

## Searches run

**Web, about 50 queries.** Formal verification of CAD, B-rep and STEP; Isabelle, Coq, Lean, PVS, HOL and ACL2 with solid geometry,
SolidWorks, FreeCAD and OpenSCAD; NURBS, Bezier and Bernstein formalisation; Lean Bernstein tactics; Flyspeck, NLCertify, sums of
squares; SMT and dReal for CAD; verified CSG and solid-modelling kernels; certified collision detection for Bezier and NURBS;
swept volumes, rotating bodies, gears, cams, braking robots, dual-arm robots, motion planning, aircraft; Noperthedron, packing and containment;
GD&T and tolerance formalisation; ReIncarnate and CAD compilers; G-code and slicers; STEP quality and validation; volume and centre of mass;
wall thickness; railway, building, nuclear, turbine and stellarator clearance; Godela and startups for hardware proofs; AI-written CAD
with Lean; Rattle and AnTT geometry; "STEP file" with "every point" (twice, the second at the close).

**GitHub, about 30 queries.** CAD, STEP, B-rep, NURBS, Bezier, Bernstein, gear, clearance, collision, tolerance, manufacturing, mechanism,
swept volume, OpenSCAD and CadQuery, each with proof, Lean, Coq/Rocq, Isabelle, AnTT or Rattle. Also three Rattle project indexes.

**arXiv.** "proof assistant" with CAD gave zero results in both the API and the site. The other arXiv queries came back empty without a
clear "no results" message, so they count as inconclusive.

**Not covered.** Patents, non-English work, paywalled full texts, theses, closed commercial tools. ACL2 only inside combined queries.
Not finding something here is weak evidence that it does not exist.
