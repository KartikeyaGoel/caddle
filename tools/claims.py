"""Three claims on every single part of a folder that has been read (strangers.py): size, volume and wall, the same for all parts.
  claims.py OUT.jsonl [NAME...]        each: 60 s to find, 120 s to check, one at a time under a memory limit
Also false versions of size and volume. "settled" = proven, or the opposite proven, and accepted by the logic. A part done before is skipped."""
import json, os, re, subprocess, sys, tempfile
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__))); GB = os.environ.get("GB", "5")
# Surfaces within 0.01 mm of each other count as touching: a file's own faces miss each other by about that.
# A knife edge is still caught, where it is thicker than that.
WALL = """require every p q on {n}:
  let d = q - p:
  dot(d, d) > ({w} mm)^2
  or dot(d, d) < (0.01 mm)^2
  or dot(d, n(p)) > 0 mm
  or dot(cross(d, n(p)), cross(d, n(p))) > (0.0005 mm)^2 * dot(n(p), n(p))
  or dot(n(p), n(q)) > 0
  or dot(n(p), n(q))^2 < 0.2704 * dot(n(p), n(p)) * dot(n(q), n(q))
"""


def claims(b):
    n, box, v = b["n"], b["box"], b["volume"]; lo, hi = box[:3], box[3:]; most = max(h - l for l, h in zip(lo, hi))
    size = lambda pad: f"require every p on {n}: " + " and ".join(f"{l - pad:.6f} mm < {c}(p) < {h + pad:.6f} mm" for c, l, h in zip("xyz", lo, hi)) + "\n"
    mid = ", ".join(f"{(l + h) / 2:.3f} mm" for l, h in zip(lo, hi))        # any point will do; one in the part keeps the sums small
    vol = lambda a, c: f"require total V = dot(p - ({mid}), area(p)) / 3 over p on {n}: {a * v:.6f} mm^3 < V < {c * v:.6f} mm^3\n"
    return {"size": (size(1e-3 * most), True), "volume": (vol(.99, 1.01), True), "wall": (WALL.format(n=n, w=0.5), None),
            "size, false": (size(-1e-2 * most), False), "volume, false": (vol(1.02, 1.05), False)}


def run(cmd, secs, **env):
    p = subprocess.run([sys.executable, f"{ROOT}/tools/capped.py", GB, str(secs)] + cmd, capture_output=True, text=True, env={**os.environ, **env})
    m = re.search(r"\[([\d.]+) s, at most ([\d.]+) GB", p.stderr); return p.returncode, p.stdout + p.stderr, float(m.group(1)) if m else 0, float(m.group(2)) if m else 0


def one(part, text, find=60, check=120):
    with tempfile.TemporaryDirectory() as d:
        open(f"{d}/r", "w").write(text)
        code, said, t, g = run([os.environ.get("GEO", f"{ROOT}/target/release/geo"), part, f"{d}/r", str(find // 2), f"{d}/proof"], find)     # half for the claim, half for its opposite
        r = {"finder": {0: "proven", 2: "opposite proven", 3: "unproven", 98: "out of time", 99: "out of memory"}.get(code, "error"), "find": t, "find_gb": g}
        if code == 2 and not os.path.exists(f"{d}/proof"): r["finder"] = "false at a spot"        # seen, not proven: not settled
        elif code in (0, 2):
            r["mb"] = round(os.path.getsize(f"{d}/proof") / 1e6, 2)
            t = 0
            for j in ({}, {"J": "1"}):          # one module at a time if it takes too much memory
                code, said, more, g = run(["sh", f"{ROOT}/geo/logic.sh", f"{d}/proof"], check - t, **j); t = round(t + more, 1)
                if code != 99: break
            r.update(logic="accepted" if "ACCEPTED" in said else {98: "out of time", 99: "out of memory"}.get(code, "refused"), check=t, check_gb=g)
        if r["finder"] in ("error", "unproven", "false at a spot") or r.get("logic") == "refused": r["said"] = said[-400:]
        return r


if __name__ == "__main__":
    out, only = sys.argv[1], sys.argv[2:]; done = {(r["part"], r["claim"]) for r in map(json.loads, open(out))} if os.path.exists(out) else set()
    names = [l.split("\t")[0] for l in open(f"{ROOT}/work/{os.environ.get('SET', 'strangers')}/LIST.tsv") if l.split("\t")[1].startswith(("single", "multi"))]
    for name in only or names:
        try: bodies = [b for b in json.load(open(f"{ROOT}/work/read/{name}.json"))["bodies"] if "n" in b]
        except (OSError, KeyError): bodies = []
        if not bodies: print(name, "has no body that was read"); continue
        for k, (text, true) in claims(max(bodies, key=lambda b: b["volume"])).items():
            if (name, k) in done: continue
            r = {"part": name, "claim": k, "true": true, **one(f"{ROOT}/work/read/{name}.txt", text)}
            if r.get("logic") == "accepted" and true is not None and (r["finder"] == "proven") != true: r["WRONG"] = True
            with open(out, "a") as fh: fh.write(json.dumps(r) + "\n")
            print(f"{name:26} {k:14} {r['finder']:16} {r['find']:5} s {r.get('logic', ''):14} {r.get('check', '')} s, {max(r['find_gb'], r.get('check_gb', 0))} GB", "WRONG" if "WRONG" in r else "", (r.get("said") or "").strip().replace("\n", " | ")[-160:], flush=True)
