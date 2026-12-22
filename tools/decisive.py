"""Pre-declared single hypothesis: round-number levels (step 10^(d-1)) beat distance-matched random levels. 300 symbols, daily, all bars."""
import sys; sys.path.insert(0, "tools")
import evaluate as ev, experiment as ex, experiment2 as e2
uni = ev.universe(300, seed=3)
print(len(uni), "symbols", flush=True)
for name, g in {"round_s1": e2.round_numbers(1), "round_s2": e2.round_numbers(2)}.items():
    r = ex.evaluate_gen(uni, g, step=10, boot=2000)
    print(f"{name} n={r['n']} real={r['real']:.3f} null={r['null']:.3f} lift={r['lift']:+.4f} [{r['lo']:+.4f},{r['hi']:+.4f}]", flush=True)
