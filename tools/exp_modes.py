"""Persistence swings + density modes with a random-walk null p-value, tuned on RELIANCE/HDFCBANK.
Question: does a mode's significance (p) predict bounce lift vs distance-matched random levels?"""
import sys; sys.path.insert(0, "tools")
import numpy as np, evaluate as ev, experiment as ex

def swings(h, l, theta_abs):
    """ATR-threshold zigzag == pivots with persistence >= theta (0-dim persistent homology of the series)."""
    pts = []; n = len(h); hi_i = lo_i = 0; dirn = 0
    for i in range(1, n):
        if h[i] > h[hi_i]: hi_i = i
        if l[i] < l[lo_i]: lo_i = i
        if dirn >= 0 and h[hi_i] - l[i] >= theta_abs and hi_i < i:
            pts.append((hi_i, h[hi_i], True)); dirn = -1; lo_i = i; hi_i = i
        elif dirn <= 0 and h[i] - l[lo_i] >= theta_abs and lo_i < i:
            pts.append((lo_i, l[lo_i], False)); dirn = 1; hi_i = i; lo_i = i
    return pts

def density_modes(prices, bw, grid_n=400):
    if len(prices) < 2: return np.array([]), np.array([]), np.array([])
    lo, hi = min(prices) - 3 * bw, max(prices) + 3 * bw; xs = np.linspace(lo, hi, grid_n)
    f = np.exp(-0.5 * ((xs[:, None] - np.asarray(prices)[None, :]) / bw) ** 2).sum(1)
    i = np.where((f[1:-1] > f[:-2]) & (f[1:-1] >= f[2:]))[0] + 1
    return xs, f, i

def null_max(c, h, l, a, theta, bw, rng, nsim, last_n):
    """Block-bootstrap returns -> synthetic OHLC path (same vol structure), return max density of its swing prices (relative to last close)."""
    r = np.diff(np.log(c[-last_n:])); rng_hl = (h[-last_n:] - l[-last_n:]) / c[-last_n:]
    out = []
    for _ in range(nsim):
        idx = np.concatenate([np.arange(s, s + 20) % len(r) for s in rng.integers(0, len(r), len(r) // 20 + 1)])[:len(r)]
        p = c[-1] * np.exp(np.cumsum(r[idx][::-1])[::-1] * 0 + np.cumsum(r[idx]) - np.cumsum(r[idx])[-1])  # path ending at last close
        hh, ll = p * (1 + rng_hl[1:][idx] / 2), p * (1 - rng_hl[1:][idx] / 2)
        pts = swings(hh, ll, theta)
        if len(pts) < 2: out.append(0.0); continue
        _, f, i = density_modes([q[1] for q in pts], bw)
        out.append(f.max())
    return np.array(out)

def modes_gen(theta_atr=2.0, bw_atr=0.5, last_n=500, nsim=30, alpha=None, want="sig", seed=0):
    rng = np.random.default_rng(seed)
    def g(h, l, c, a, v=None):
        n = min(last_n, len(h)); hh, ll, cc = h[-n:], l[-n:], c[-n:]
        pts = swings(hh, ll, theta_atr * a)
        if len(pts) < 4: return []
        xs, f, idx = density_modes([p[1] for p in pts], bw_atr * a)
        if not len(idx): return []
        nm = null_max(cc, hh, ll, a, theta_atr * a, bw_atr * a, rng, nsim, n)
        out = []
        for i in idx:
            p = (nm >= f[i]).mean()  # fraction of null paths whose strongest mode is at least this strong
            if (want == "sig" and p <= alpha) or (want == "nonsig" and p > alpha):
                out.append((xs[i] > c[-1], xs[i] - 0.5 * a, xs[i] + 0.5 * a))
        return out
    return g

if __name__ == "__main__":
    tf = sys.argv[1]; names = ["RELIANCE", "HDFCBANK"]
    uni = [(s, ev.load(s, tf)) for s in names]; cut = {"60minute": 6500, "1day": 950}[tf]; step = {"60minute": 60, "1day": 10}[tf]
    blk = {"60minute": 300, "1day": 60}[tf]
    for theta in (1.5, 3.0):
        for alpha, want in ((0.1, "sig"), (0.1, "nonsig")):
            g = modes_gen(theta, 0.5, 500, 25, alpha, want)
            for tag, kw in (("train", dict(stop=cut)), ("test", dict(start=cut))):
                r = ex.evaluate_gen(uni, g, step=step, boot=1000, block=blk, **kw)
                print(f"{tf} theta={theta} {want:6s} {tag:5s} n={r['n']:5d} real={r.get('real', float('nan')):.3f} null={r.get('null', float('nan')):.3f} lift={r['lift']:+.4f} [{r['lo']:+.4f},{r['hi']:+.4f}]", flush=True)
