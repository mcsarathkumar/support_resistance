"""Untried level types: volume profile (HVN/LVN), round numbers, weekly/monthly pivot clusters."""
import sys; sys.path.insert(0, "tools")
import numpy as np, evaluate as ev, experiment as ex


def volume_profile(kind, N=250, bin_atr=0.25, w=0.5, top=0.8):
    def g(h, l, c, a, v):
        n = min(N, len(h)); hh, ll, cc, vv = h[-n:], l[-n:], c[-n:], v[-n:]
        lo, hi = ll.min(), hh.max(); nb = max(10, int((hi - lo) / (bin_atr * a)))
        edges = np.linspace(lo, hi, nb + 1); prof = np.zeros(nb)
        tp = (hh + ll + cc) / 3; idx = np.clip(np.searchsorted(edges, tp) - 1, 0, nb - 1)
        np.add.at(prof, idx, vv)
        prof = np.convolve(prof, np.ones(3) / 3, mode="same"); ctr = (edges[:-1] + edges[1:]) / 2
        out = []; last = c[-1]
        thr = np.quantile(prof, top) if kind == "hvn" else np.quantile(prof, 1 - top)
        for i in range(1, nb - 1):
            if kind == "hvn" and prof[i] >= prof[i - 1] and prof[i] > prof[i + 1] and prof[i] >= thr: pass
            elif kind == "lvn" and prof[i] <= prof[i - 1] and prof[i] < prof[i + 1] and prof[i] <= thr: pass
            else: continue
            out.append((ctr[i] > last, ctr[i] - w * a, ctr[i] + w * a))
        return out
    return g


def round_numbers(div, maxd=5, w=0.5):
    def g(h, l, c, a, v):
        last = c[-1]; s = 10 ** (np.floor(np.log10(last)) - 1) * (10 / div)  # div=1 -> 10^(d-1)*10 ; div=2 -> half of that
        out = []
        for m in range(-int(maxd * a / s) - 1, int(maxd * a / s) + 2):
            p = round(last / s + m) * s
            if abs(p - last) <= maxd * a and abs(p - last) > 0.3 * a: out.append((p > last, p - w * a, p + w * a))
        return list({o[1]: o for o in out}.values())
    return g


def htf_cluster(block, k=2, width=1.0, touches=2, last_n=104):
    inner = ex.cluster(k, "both", width, touches, last_n)
    def g(h, l, c, a, v):
        n = len(h) // block * block
        if n < block * 20: return []
        H = h[-n:].reshape(-1, block).max(1); L = l[-n:].reshape(-1, block).min(1); C = c[-n:].reshape(-1, block)[:, -1]
        tr = np.maximum(H[1:] - L[1:], np.maximum(abs(H[1:] - C[:-1]), abs(L[1:] - C[:-1])))
        wa = tr[-14:].mean()
        res = inner(H, L, C, wa)
        # re-express in daily-ATR band widths so outcomes are comparable
        return [(up, (lo + hi) / 2 - 0.5 * a, (lo + hi) / 2 + 0.5 * a) for up, lo, hi in res]
    return g

if __name__ == "__main__":
    tf = "1day"; uni = ev.universe(40, seed=1, tf=tf)
    gens = {"hvn": volume_profile("hvn"), "lvn": volume_profile("lvn"), "round_s1": round_numbers(1), "round_s2": round_numbers(2),
            "weekly_cluster": htf_cluster(5), "monthly_cluster": htf_cluster(21, last_n=60), "daily_cluster_ref": ex.cluster(3, "both", 1.0, 3, 250)}
    for name, g in gens.items():
        r = ex.evaluate_gen(uni, g, step=15, stop=950, boot=500)
        print(f"{name:18s} n={r['n']:5d} real={r.get('real', float('nan')):.3f} null={r.get('null', float('nan')):.3f} lift={r['lift']:+.4f} [{r['lo']:+.4f},{r['hi']:+.4f}]", flush=True)
