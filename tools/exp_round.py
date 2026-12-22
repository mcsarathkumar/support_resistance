"""Decimal-grid roundness classes on RELIANCE/HDFCBANK: which roundness (if any) carries a bounce lift?"""
import sys, math; sys.path.insert(0, "tools")
import numpy as np, evaluate as ev, experiment as ex

BLOCK = {"60minute": 300, "15minute": 1200}
CLASSES = [(1000, None), (500, 1000), (100, 500), (50, 100), (10, 50), (5, 10), (1, 5)]  # (divisor, excluded-if-divisible-by)

def roundness(div, excl, maxd=6, w=0.5):
    def g(h, l, c, a, v=None):
        last = c[-1]; out = []
        for q in range(int(math.floor(last - maxd * a)), int(math.ceil(last + maxd * a)) + 1):
            if q % div or (excl and q % excl == 0): continue
            if abs(q - last) > 0.3 * a: out.append((q > last, q - w * a, q + w * a))
        return out
    return g

if __name__ == "__main__":
    tf = sys.argv[1]; names = ["RELIANCE", "HDFCBANK"]
    uni = [(s, ev.load(s, tf)) for s in names]
    cut = {"60minute": 6500, "15minute": 25000}[tf]; step = {"60minute": 20, "15minute": 100}[tf]
    for div, excl in CLASSES:
        for tag, kw in (("train", dict(stop=cut)), ("test", dict(start=cut))):
            r = ex.evaluate_gen(uni, roundness(div, excl), step=step, boot=1000, block=BLOCK[tf], **kw)
            print(f"{tf} x{div:<5d}(not x{excl}) {tag:5s} n={r['n']:6d} real={r.get('real', float('nan')):.3f} null={r.get('null', float('nan')):.3f} lift={r['lift']:+.4f} [{r['lo']:+.4f},{r['hi']:+.4f}]", flush=True)
