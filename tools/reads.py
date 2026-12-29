"""Does every body of a file really become something the logic can be asked about? Asks one easy claim of each.
  reads.py [NAME...]      for files read by strangers.py; prints the bodies that fail, and why"""
import glob, os, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def one(job):
    name, n = job
    with tempfile.TemporaryDirectory() as d:
        open(f"{d}/r", "w").write(f"require every p on {n}: x(p) > -1000000 mm")
        try: q = subprocess.run([f"{ROOT}/target/release/geo", f"{ROOT}/work/read/{name}.txt", f"{d}/r", "20", f"{d}/o"], capture_output=True, text=True, timeout=200)
        except subprocess.TimeoutExpired: return name, n, "out of time"
        return name, n, None if q.returncode == 0 else (q.stderr.strip().splitlines() or q.stdout.splitlines() or ["?"])[0]


if __name__ == "__main__":
    names = sys.argv[1:] or sorted(os.path.basename(f)[:-4] for f in glob.glob(f"{ROOT}/work/read/*.txt")); jobs = []
    for x in names: jobs += [(x, n + 1) for n in range(sum(l.startswith("S") for l in open(f"{ROOT}/work/read/{x}.txt")))]
    with ThreadPoolExecutor(int(os.environ.get("W", 4))) as pool: bad = [r for r in pool.map(one, jobs) if r[2]]
    for r in bad: print(*r)
    print(len(jobs) - len(bad), "of", len(jobs), "bodies of", len(names), "files")
