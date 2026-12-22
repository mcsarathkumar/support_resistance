"""Evaluate arbitrary level generators with the same walk-forward / matched-null metric as evaluate.py."""
import sys, random, numpy as np, pandas as pd
sys.path.insert(0, "tools")
import evaluate as ev
from evaluate import outcome, atr_at


def evaluate_gen(uni, gen, start=250, stop=10**9, step=15, n_null=4, seed=0, boot=1000, min_bars=250, block=None):
    """block: bars per resampling cluster (None = one cluster per symbol). Use it when there are few symbols."""
    rng = random.Random(seed); rows = []
    for s, (h, l, c, _, v) in uni:
        for t in range(max(start, min_bars), min(stop, len(c) - ev.H), step):
            a = atr_at(h, l, c, t - 1); last = c[t - 1]
            for up, lo, hi in gen(h[:t], l[:t], c[:t], a, v[:t]):
                band = lambda j, lo=lo, hi=hi: (lo, hi)
                tch, b = outcome(h, l, c, t, band, not up, a)
                rows.append((s if block is None else f"{s}:{t // block}", 1, b))
                d = abs((lo + hi) / 2 - last) / a
                for _ in range(n_null):
                    dd = max(0.0, d + rng.uniform(-0.5, 0.5)) * a; p = last + dd if up else last - dd
                    w = hi - lo
                    tch, b = outcome(h, l, c, t, lambda j, p=p, w=w: (p - w / 2, p + w / 2), not up, a)
                    rows.append((s if block is None else f"{s}:{t // block}", 0, b))
    df = pd.DataFrame(rows, columns=["sym", "real", "bounce"]).dropna()
    ls, w = [], []
    for s, g in df.groupby("sym"):
        r, n = g[g.real == 1].bounce, g[g.real == 0].bounce
        if len(r) >= 5 and len(n) >= 5: ls.append(r.mean() - n.mean()); w.append(len(r))
    if not ls: return dict(n=0, lift=np.nan, lo=np.nan, hi=np.nan)
    ls, w = np.array(ls), np.array(w, float); g = np.random.default_rng(seed)
    bs = [np.average(ls[i], weights=w[i]) for i in (g.integers(0, len(ls), len(ls)) for _ in range(boot))]
    return dict(n=int((df.real == 1).sum()), real=df[df.real == 1].bounce.mean(), null=df[df.real == 0].bounce.mean(),
                lift=np.average(ls, weights=w), lo=np.percentile(bs, 2.5), hi=np.percentile(bs, 97.5))


# ---- generators: (h, l, c, atr) -> [(is_resistance, lo, hi)] ----
def donchian(N, w=0.5):
    def g(h, l, c, a, v=None):
        if len(h) < N: return []
        return [(True, h[-N:].max() - w * a, h[-N:].max() + w * a), (False, l[-N:].min() - w * a, l[-N:].min() + w * a)]
    return g

def single_pivots(k, last_n=250, w=0.5):
    def g(h, l, c, a, v=None):
        out = []; n = len(h)
        for i in range(max(k, n - last_n), n - k):
            if h[i] == h[i - k:i + k + 1].max() and h[i] > c[-1]: out.append((True, h[i] - w * a, h[i] + w * a))
            if l[i] == l[i - k:i + k + 1].min() and l[i] < c[-1]: out.append((False, l[i] - w * a, l[i] + w * a))
        return out
    return g

def cluster(k, side, width=1.0, touches=3, last_n=250):
    """clusters of pivot highs only (resistance) / lows only (support) / close density."""
    def g(h, l, c, a, v=None):
        n = len(h); last = c[-1]; pts = []
        for i in range(max(k, n - last_n), n - k):
            if side in ("hi", "both") and h[i] == h[i - k:i + k + 1].max(): pts.append(h[i])
            if side in ("lo", "both") and l[i] == l[i - k:i + k + 1].min(): pts.append(l[i])
        pts.sort(); out = []; i = 0
        while i < len(pts):
            j = i + 1
            while j < len(pts) and pts[j] - pts[i] <= width * a: j += 1
            if j - i >= touches:
                lo, hi = pts[i] - .25 * a, pts[j - 1] + .25 * a; mid = (lo + hi) / 2
                if side == "hi" and mid > last: out.append((True, lo, hi))
                elif side == "lo" and mid < last: out.append((False, lo, hi))
                elif side == "both": out.append((mid > last, lo, hi))
            i = j
        return out
    return g

if __name__ == "__main__":
    tf = sys.argv[1] if len(sys.argv) > 1 else "1day"
    uni = ev.universe(40, seed=1, tf=tf)
    gens = {f"donchian{N}": donchian(N) for N in (20, 50, 100, 250)}
    gens.update({f"pivot_k{k}": single_pivots(k) for k in (3, 8)})
    gens.update({f"cluster_{s}_k{k}": cluster(k, s) for s in ("hi_lo_split", "both") for k in (3,) if s == "both"})
    gens.update({"cluster_hi_k3": cluster(3, "hi"), "cluster_lo_k3": cluster(3, "lo")})
    for name, g in gens.items():
        r = evaluate_gen(uni, g, step=15 if tf == "1day" else 40, stop=950 if tf == "1day" else 6500)
        print(f"{tf} {name:16s} n={r['n']:5d} real={r.get('real', float('nan')):.3f} null={r.get('null', float('nan')):.3f} lift={r['lift']:+.3f} [{r['lo']:+.3f},{r['hi']:+.3f}]", flush=True)
