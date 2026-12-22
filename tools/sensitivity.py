import sys; sys.path.insert(0, "tools")
import evaluate as ev, experiment as ex
train = ev.universe(60, seed=1)
for R, M in [(0.25, 5), (0.5, 10), (1.0, 10), (2.0, 40)]:
    ev.R, ev.M = R, M
    r = ex.evaluate_gen(train, ex.cluster(3, "both", 1.0, 3, 250), step=15, stop=950, boot=500)
    print(f"R={R} M={M} n={r['n']} real={r['real']:.3f} null={r['null']:.3f} lift={r['lift']:+.4f} [{r['lo']:+.4f},{r['hi']:+.4f}]", flush=True)
