"""Each method's Temperature and Tint against the reference: Rémi's own on P1073620, the real neutrals' elsewhere; and the
chroma C*ab the real neutrals keep under each method's render."""
import sys, os, json, numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from oni_eval import load, patch_stats

folder, spec = sys.argv[1], json.load(open(sys.argv[2]))["neutrals"]
methods = sys.argv[3:]
summary = json.load(open(os.path.join(folder, "summary.json")))
extra = {}
for m in methods:
    p = os.path.join(folder, f"{m}.json")
    if os.path.exists(p):
        extra[m] = json.load(open(p))
grey = json.load(open(os.path.join(folder, "grey.json")))


def axes(f):
    return f[0] - f[2], (f[0] + f[2]) / 2 - f[1]


rows, dist = [], {m: [] for m in methods}
for name in spec:
    ref = summary[name]["own"] if name == "P1073620" else grey[name]
    rt, rn = axes(ref)
    line = [f"{name} ref T {rt:+.2f} N {rn:+.2f}"]
    for m in methods:
        f = summary[name].get(m) if m in summary[name] else extra.get(m, {}).get(name)
        if f is None:
            line.append(f"{m}: —")
            continue
        t, n = axes(f)
        d = float(np.hypot(t - rt, n - rn))
        dist[m].append((name, d))
        p = os.path.join(folder, f"{name}-{m}.f32")
        c = np.mean([patch_stats(load(p), b)["C"] for b in spec[name]]) if os.path.exists(p) else float("nan")
        line.append(f"{m}: T {t:+.2f} N {n:+.2f} d {d:.2f} C* {c:.1f}")
    rows.append(line)
for r in rows:
    print(" | ".join(r))
print()
for m, v in dist.items():
    if v:
        day = [d for n, d in v if n not in ("P1073628", "P1073625", "P1073620")]
        print(f"{m:<14} billard {dict(v).get('P1073620', float('nan')):.2f}  jour (4) {np.mean(day):.2f}  nuit (2) {np.mean([d for n, d in v if n in ('P1073628', 'P1073625')]):.2f}  toutes {np.mean([d for _, d in v]):.2f}")
