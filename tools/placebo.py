"""Evaluator calibration: 'real' levels are themselves random (same side, uniform distance 0.3..6 ATR). True lift = 0."""
import sys; sys.path.insert(0, "tools")
import numpy as np, evaluate as ev, experiment as ex
rng = np.random.default_rng(5)
def placebo(n_levels=20, lo=0.3, hi=6.0, w=0.5):
    def g(h, l, c, a, v=None):
        out = []
        for _ in range(n_levels):
            d = rng.uniform(lo, hi) * a; up = rng.random() < 0.5; p = c[-1] + d if up else c[-1] - d
            out.append((up, p - w * a, p + w * a))
        return out
    return g
if __name__ == "__main__":
    uni = ev.universe(40, seed=1)
    r = ex.evaluate_gen(uni, placebo(), step=15, stop=950, boot=1000)
    print(f"daily 40sym  PLACEBO n={r['n']} real={r['real']:.3f} null={r['null']:.3f} lift={r['lift']:+.4f} [{r['lo']:+.4f},{r['hi']:+.4f}]", flush=True)
    two = [(s, ev.load(s, "60minute")) for s in ("RELIANCE", "HDFCBANK")]
    r = ex.evaluate_gen(two, placebo(), step=60, boot=1000, block=300)
    print(f"hourly 2sym  PLACEBO n={r['n']} real={r['real']:.3f} null={r['null']:.3f} lift={r['lift']:+.4f} [{r['lo']:+.4f},{r['hi']:+.4f}]", flush=True)
