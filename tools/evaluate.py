"""Walk-forward evaluation of find_levels against matched random levels.

Per cut-off t (only data[:t] visible) every level is scored on bars t..t+H:
  touch  : support: low <= hi (resistance: high >= lo)
  bounce : after touch, price moves R ATR away before a close R_BREAK ATR beyond the far edge
  break  : the opposite
Null level = same width/slope, random price on the same side of the last close (within the lookback range).
Metric  = P(bounce | decided) real - null, averaged per symbol, bootstrap CI across symbols.
"""
import glob, os, sys, random, pickle, numpy as np, pandas as pd
import support_resistance as sr

ROOT = "/Users/mcsarathkumar/Workspace/indian-market-data/data/NSE"
CACHE = os.environ.get("SR_CACHE", "/tmp/sr_eval_cache.pkl")
H, M, R = 40, 20, 1.0


def load(sym, tf="1day"):
    fs = sorted(glob.glob(f"{ROOT}/{sym}-EQ/{tf}/**/*.parquet", recursive=True))  # daily: year.parquet; intraday: year/month.parquet
    if not fs:
        return None
    d = pd.concat(pd.read_parquet(f) for f in fs)
    return tuple(d[k].to_numpy(float) for k in ("high", "low", "close")) + (d.timestamp.to_numpy(), d.volume.to_numpy(float))


def universe(n, seed, tf="1day"):
    syms = sorted(os.path.basename(p)[:-3] for p in glob.glob(f"{ROOT}/*-EQ"))
    random.Random(seed).shuffle(syms)
    out = []
    for s in syms:
        d = load(s, tf)
        if d is not None and len(d[2]) >= 700 and np.all(d[0] >= d[1]) and np.all(np.isfinite(d[2])):
            out.append((s, d))
        if len(out) == n:
            break
    return out


def atr_at(h, l, c, t, n=14):
    s = max(1, t - n + 1)
    tr = np.maximum(h[s:t + 1] - l[s:t + 1], np.maximum(abs(h[s:t + 1] - c[s - 1:t]), abs(l[s:t + 1] - c[s - 1:t])))
    return tr.mean()


def outcome(h, l, c, t, band, support, a):
    """band(j) -> (lo, hi) at bar j. Symmetric first passage: from the touched edge, +/-R ATR away/through."""
    end = min(len(c), t + H)
    for j in range(t, end):
        lo, hi = band(j)
        if support and l[j] <= hi or (not support) and h[j] >= lo:
            for k in range(j + 1, min(len(c), j + 1 + M)):
                lo, hi = band(k)
                e = hi if support else lo
                up, dn = h[k] >= e + R * a, l[k] <= e - R * a
                if up and dn: return 1, None  # ambiguous bar
                if up or dn:
                    away = up if support else dn
                    return 1, int(away)
            return 1, None
    return 0, None


def run_symbol(d, params, start, stop, step, rng, n_null=4):
    h, l, c, *_ = d
    rows = []  # (kind 'zone'/'line', real?, touched, bounce)
    for t in range(max(start, 250), min(stop, len(c) - H), step):
        r = sr.find_levels(h[:t], l[:t], c[:t], **params)
        a = atr_at(h, l, c, t - 1)
        lo_r, hi_r = l[max(0, t - 250):t].min(), h[max(0, t - 250):t].max()
        last = c[t - 1]
        items = []
        z = r["zones"]
        for lo, hi in zip(z["lo"], z["hi"]):
            items.append(("zone", (lo + hi) / 2 >= last, lambda j, lo=lo, hi=hi: (lo, hi), hi - lo, 0.0, dict(touches=int(z["touches"][len(items)]), age=t - 1 - int(z["last"][len(items)]), dist=abs((lo + hi) / 2 - last) / a, wid=(hi - lo) / a)))
        ln = r["lines"]
        for k, y, s_ in zip(ln["kind"], ln["y_last"], ln["slope"]):
            # slope is per-bar in fit space; use finite difference on price scale for the log case
            sl = s_ if not params.get("log") else y * s_
            i = len(items) - len(z["lo"])
            items.append(("line", k > 0, lambda j, y=y, sl=sl: (y + sl * (j - (t - 1)) - 0.5 * a, y + sl * (j - (t - 1)) + 0.5 * a), a, sl, dict(touches=int(ln["touches"][i]), age=t - 1 - int(ln["x1"][i]), dist=abs(y - last) / a, wid=abs(sl) / a * 100)))
        for kind, up, band, width, sl, ft in items:
            tch, b = outcome(h, l, c, t, band, not up, a)
            rows.append((kind, 1, tch, b, ft['touches'], ft['age'], ft['dist'], ft['wid']))
            for _ in range(n_null):
                # random level, same side of last close, same width and slope
                # matched on distance from price (same side, +/-0.5 ATR jitter) so momentum near price is controlled
                dd = max(0.0, ft["dist"] + rng.uniform(-0.5, 0.5)) * a
                p = last + dd if up else last - dd
                if kind == "zone":
                    nb = lambda j, p=p, w=width: (p - w / 2, p + w / 2)
                else:
                    nb = lambda j, p=p, sl=sl: (p + sl * (j - (t - 1)) - 0.5 * a, p + sl * (j - (t - 1)) + 0.5 * a)
                tch, b = outcome(h, l, c, t, nb, not up, a)
                rows.append((kind, 0, tch, b, ft['touches'], ft['age'], ft['dist'], ft['wid']))  # null carries the real level's features
    return pd.DataFrame(rows, columns=["kind", "real", "touched", "bounce", "touches", "age", "dist", "wid"])


def evaluate(uni, params, start=250, stop=10**9, step=15, seed=0, boot=2000):
    rng = random.Random(seed)
    per = []
    for s, d in uni:
        df = run_symbol(d, params, start, stop, step, rng)
        if len(df):
            per.append(df.assign(sym=s))
    if not per:
        return None
    df = pd.concat(per)
    out = {}
    for kind in ("zone", "line", "all"):
        sub = df if kind == "all" else df[df.kind == kind]
        dec = sub.dropna(subset=["bounce"])
        # per-symbol lift (real - null bounce rate), then bootstrap across symbols
        lifts, w = [], []
        for s, g in dec.groupby("sym"):
            a, b = g[g.real == 1].bounce, g[g.real == 0].bounce
            if len(a) >= 5 and len(b) >= 5:
                lifts.append(a.mean() - b.mean()); w.append(len(a))
        if not lifts:
            out[kind] = dict(n=0, lift=np.nan, lo=np.nan, hi=np.nan, real=np.nan, null=np.nan, touch=np.nan); continue
        lifts, w = np.array(lifts), np.array(w, float)
        brng = np.random.default_rng(seed)
        bs = [np.average(lifts[i], weights=w[i]) for i in (brng.integers(0, len(lifts), len(lifts)) for _ in range(boot))]
        out[kind] = dict(n=int((dec.real == 1).sum()), lift=float(np.average(lifts, weights=w)),
                         lo=float(np.percentile(bs, 2.5)), hi=float(np.percentile(bs, 97.5)),
                         real=float(dec[dec.real == 1].bounce.mean()), null=float(dec[dec.real == 0].bounce.mean()),
                         touch=float(sub[sub.real == 1].touched.mean() / max(sub[sub.real == 0].touched.mean(), 1e-9)))
    out['df'] = df
    return out


def fmt(o):
    return " | ".join(f"{k}: n={v['n']} real={v['real']:.3f} null={v['null']:.3f} lift={v['lift']:+.3f} [{v['lo']:+.3f},{v['hi']:+.3f}] touchx={v['touch']:.2f}" for k, v in o.items() if k != 'df')


if __name__ == "__main__":
    uni = universe(int(sys.argv[1]) if len(sys.argv) > 1 else 30, seed=1)
    print(len(uni), "symbols;", fmt(evaluate(uni, {})))
