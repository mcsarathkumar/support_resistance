"""HDFCBANK: (1) levels on full history, (2) levels computed at a past cut-off with price drawn after it (the evaluation view)."""
import sys, base64, io, numpy as np, pandas as pd
sys.path.insert(0, "tools")
import matplotlib; matplotlib.use("Agg"); import matplotlib.pyplot as plt
import evaluate as ev, support_resistance as sr
SYM = sys.argv[2] if len(sys.argv) > 2 else "HDFCBANK"; CUT_BACK = 120
h, l, c, ts, _ = ev.load(SYM, "1day"); n = len(c); d = pd.to_datetime(ts)

def draw(ax, t_end, upto, title):
    r = sr.find_levels(h[:t_end], l[:t_end], c[:t_end]); m = sr.find_modes(h[:t_end], l[:t_end], c[:t_end], 2.0, 0.5, 500, 100, t_end)
    x0 = max(0, t_end - 400); x = np.arange(x0, upto)
    ax.vlines(x, l[x0:upto], h[x0:upto], color="#999", lw=.7); ax.plot(x, c[x0:upto], color="k", lw=.9)
    for lo, hi, k in zip(r["zones"]["lo"], r["zones"]["hi"], r["zones"]["kind"]):
        ax.axhspan(lo, hi, xmin=0, xmax=1, color="#2a9d3f" if k < 0 else "#d62728" if k > 0 else "#e0a000", alpha=.20)
    for k, xa, ya, yl, sl in zip(r["lines"]["kind"], r["lines"]["x0"], r["lines"]["y0"], r["lines"]["y_last"], r["lines"]["slope"]):
        xs = np.array([max(xa, x0), upto - 1]); ys = yl + sl * (xs - (t_end - 1))
        ax.plot(xs, ys, color="#1a7f2e" if k < 0 else "#a01010", lw=2)
    for p, pv in zip(m["price"], m["p"]):
        ax.axhline(p, color="#1f4fd8", lw=1.2 if pv <= .3 else .6, ls="-" if pv <= .3 else ":", alpha=.9 if pv <= .3 else .6)
    if upto > t_end: ax.axvline(t_end - 1, color="#7b1fa2", lw=2); ax.text(t_end, ax.get_ylim()[1], " cut-off: levels known up to here", color="#7b1fa2", va="top", fontsize=10)
    ax.set_ylim(l[x0:upto].min() * .97, h[x0:upto].max() * 1.03)
    ax.set_xticks(x[::40]); ax.set_xticklabels(d[x[::40]].strftime("%Y-%m-%d"), fontsize=8)
    ax.set_title(f"{SYM} {title} | green=support zone red=resistance zone, orange=price inside | lines=trendlines | blue=swing-density modes (solid p<=0.3, dotted otherwise)", fontsize=9)

fig, axs = plt.subplots(2, 1, figsize=(16, 12))
draw(axs[0], n, n, "VIEW 1: output on full history (as a user would see it today)")
draw(axs[1], n - CUT_BACK, n, f"VIEW 2: levels computed {CUT_BACK} bars ago, price after")
b = io.BytesIO(); fig.savefig(b, format="png", dpi=100, bbox_inches="tight")
open(sys.argv[1], "w").write(f"<body style='margin:0;background:#fff'><img style='width:100%' src='data:image/png;base64,{base64.b64encode(b.getvalue()).decode()}'></body>")
r = sr.find_levels(h, l, c); print("zones", len(r["zones"]["lo"]), "lines", len(r["lines"]["kind"]), "last close", round(c[-1], 1))
