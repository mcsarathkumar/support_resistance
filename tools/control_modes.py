"""Power curve of the mode-significance test: reflected walk with walls of varying width vs free random walk."""
import sys; sys.path.insert(0, "tools")
import numpy as np, exp_modes as em
rng = np.random.default_rng(11); SIG = 0.6
def series(width, n=1500):
    p = np.empty(n); p[0] = 100 + width / 2
    for i in range(1, n):
        x = p[i - 1] + rng.normal(0, SIG)
        if width:  # reflecting walls at 100 and 100+width
            while x < 100 or x > 100 + width: x = 200 - x if x < 100 else 2 * (100 + width) - x
        p[i] = x
    return p + 0.3, p - 0.3, p
def atr(h, l, c): return np.mean(np.maximum(h[1:] - l[1:], np.maximum(abs(h[1:] - c[:-1]), abs(l[1:] - c[:-1])))[-14:])
for width in (3, 5, 8, 0):
    reps = 10; hit = 0; nm = 0
    for r in range(reps):
        if width: h, l, c = series(width)
        else:
            c = 100 + np.cumsum(rng.normal(0, SIG, 1500)); h, l = c + .3, c - .3
        a = atr(h, l, c); s = em.modes_gen(2.0, 0.5, 500, 40, 0.1, "sig", seed=r)(h, l, c, a)
        hit += len(s) > 0; nm += len(s)
    print(f"wall width {width if width else 'FREE WALK':>9}: reps with >=1 significant mode = {hit}/{reps}  ({nm} modes)", flush=True)
