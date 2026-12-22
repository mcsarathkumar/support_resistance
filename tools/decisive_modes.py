"""Pre-declared single hypothesis: Rust modes with null p<=0.3 bounce more than distance-matched random levels. 300 symbols, daily, all bars, step 10."""
import sys; sys.path.insert(0, "tools")
import evaluate as ev, experiment as ex
from dose_modes import gen
from exp_modes_rust import show
uni = ev.universe(300, seed=3); print(len(uni), "symbols", flush=True)
show("DECISIVE daily p<=0.3 (300 sym, all bars)", ex.evaluate_gen(uni, gen(0, .3), step=10, boot=2000))
