"""Dose-response: bounce lift of Rust modes by null p-value bucket (monotone decreasing p -> increasing lift if significance matters)."""
import sys; sys.path.insert(0, "tools")
import numpy as np, evaluate as ev, experiment as ex, support_resistance as sr
from exp_modes_rust import show
def gen(lo, hi, nsim=100):
    def g(h, l, c, a, v=None):
        if len(h) < 60: return []
        m = sr.find_modes(h, l, c, 2.0, 0.5, 500, nsim, len(h))
        return [(p > c[-1], p - 0.5 * a, p + 0.5 * a) for p, pv in zip(m["price"], m["p"]) if lo <= pv <= hi]
    return g
if __name__ == "__main__":
  tr, te = ev.universe(100, seed=1), ev.universe(100, seed=2)
  for name, lo, hi in (("p<=0.3", 0, .3), ("0.3<p<=0.7", .31, .7), ("p>0.7", .71, 1.0)):
      show(f"daily {name} train", ex.evaluate_gen(tr, gen(lo, hi), step=15, stop=950, boot=1000))
      show(f"daily {name} test", ex.evaluate_gen(te, gen(lo, hi), step=15, start=950, boot=1000))
