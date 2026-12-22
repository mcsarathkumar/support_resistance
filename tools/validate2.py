import sys; sys.path.insert(0, "tools")
import evaluate as ev, experiment as ex, experiment2 as e2
test = ev.universe(60, seed=2); hour_tr = ev.universe(40, seed=1, tf="60minute"); hour_te = ev.universe(40, seed=2, tf="60minute")
def show(tag, r): print(f"{tag:34s} n={r['n']:6d} real={r['real']:.3f} null={r['null']:.3f} lift={r['lift']:+.4f} [{r['lo']:+.4f},{r['hi']:+.4f}]", flush=True)
for name, g in {"round_s1": e2.round_numbers(1), "round_s2": e2.round_numbers(2), "hvn": e2.volume_profile("hvn")}.items():
    show(f"daily TEST {name}", ex.evaluate_gen(test, g, start=950, step=10, boot=1000))
for name, g in {"round_s1": e2.round_numbers(1), "hvn": e2.volume_profile("hvn")}.items():
    show(f"hourly TRAIN {name}", ex.evaluate_gen(hour_tr, g, step=40, stop=6500, boot=500))
    show(f"hourly TEST {name}", ex.evaluate_gen(hour_te, g, start=6500, step=40, boot=500))
