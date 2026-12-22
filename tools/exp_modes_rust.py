"""Evaluate the RUST find_modes (significant vs non-significant modes) with the walk-forward matched-null metric."""
import sys; sys.path.insert(0, "tools")
import numpy as np, evaluate as ev, experiment as ex, support_resistance as sr

def gen(alpha, want, theta=2.0, bw=0.5, last_n=500, nsim=100):
    def g(h, l, c, a, v=None):
        if len(h) < 60: return []
        m = sr.find_modes(h, l, c, theta, bw, last_n, nsim, len(h))
        out = []
        for p, pv in zip(m["price"], m["p"]):
            if (pv <= alpha) == (want == "sig"): out.append((p > c[-1], p - 0.5 * a, p + 0.5 * a))
        return out
    return g

def show(tag, r):
    print(f"{tag:42s} n={r['n']:6d} real={r.get('real', float('nan')):.3f} null={r.get('null', float('nan')):.3f} lift={r['lift']:+.4f} [{r['lo']:+.4f},{r['hi']:+.4f}]", flush=True)

if __name__ == "__main__":
    which = sys.argv[1]
    if which == "two":
        uni = [(s, ev.load(s, "60minute")) for s in ("RELIANCE", "HDFCBANK")]
        for want in ("sig", "nonsig"):
            show(f"RUST hourly 2stk {want} train", ex.evaluate_gen(uni, gen(0.1, want), step=60, stop=6500, block=300, boot=1000))
            show(f"RUST hourly 2stk {want} test", ex.evaluate_gen(uni, gen(0.1, want), step=60, start=6500, block=300, boot=1000))
    else:
        tr, te = ev.universe(100, seed=1), ev.universe(100, seed=2)
        for want in ("sig", "nonsig"):
            show(f"RUST daily 100sym {want} train", ex.evaluate_gen(tr, gen(0.1, want), step=15, stop=950, boot=1000))
            show(f"RUST daily 100sym {want} test", ex.evaluate_gen(te, gen(0.1, want), step=15, start=950, boot=1000))
