"""Runs one heavy command at a time, and stops it if it and its children pass a memory limit.
  capped.py GB SECONDS COMMAND...     exit status 99: stopped for memory, 98: for time"""
import fcntl, os, signal, subprocess, sys, time
gb, secs = float(sys.argv[1]), float(sys.argv[2])
lock = open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "../target/capped.lock"), "w"); fcntl.flock(lock, fcntl.LOCK_EX)
p = subprocess.Popen(sys.argv[3:], start_new_session=True)
start, most, code = time.time(), 0, None
while code is None:
    rows = [l.split() for l in subprocess.run(["ps", "-axo", "pgid=,rss="], capture_output=True, text=True).stdout.splitlines()]
    now = sum(int(r) for g, r in rows if int(g) == p.pid) / 2**20; most = max(most, now)
    if now > gb or time.time() - start > secs:
        os.killpg(p.pid, signal.SIGKILL); p.wait(); code = 99 if now > gb else 98; break
    time.sleep(.05); code = p.poll()
print(f"[{time.time()-start:.1f} s, at most {most:.1f} GB{', STOPPED for memory' if code == 99 else ', STOPPED for time' if code == 98 else ''}]", file=sys.stderr)
sys.exit(code)
