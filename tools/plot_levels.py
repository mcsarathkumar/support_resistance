import sys, glob, base64, io, numpy as np, pandas as pd
import matplotlib; matplotlib.use("Agg")
import matplotlib.pyplot as plt
import support_resistance as sr
ROOT = "/Users/mcsarathkumar/Workspace/indian-market-data/data/NSE"  # local NSE parquet store; edit if moved
OUT = sys.argv[1]; syms = sys.argv[2].split(","); tf = sys.argv[3] if len(sys.argv) > 3 else "1day"
kw = eval(sys.argv[4]) if len(sys.argv) > 4 else {}
html = ["<body style='background:#fff;font-family:sans-serif'><h2>%s %s %s</h2>" % (tf, kw, "")]
for s in syms:
    df = pd.concat(pd.read_parquet(f) for f in sorted(glob.glob(f"{ROOT}/{s}-EQ/{tf}/*.parquet")))
    h, l, c = (df[k].to_numpy(float) for k in ("high", "low", "close"))
    r = sr.find_levels(h, l, c, **kw); z = pd.DataFrame(r["zones"]); ln = pd.DataFrame(r["lines"])
    n = len(c); fig, ax = plt.subplots(figsize=(16, 7)); x = np.arange(n)
    ax.vlines(x, l, h, color="#888", lw=.6); ax.plot(x, c, color="k", lw=.8)
    for _, q in z.iterrows():
        col = "#2a9d3f" if q.kind < 0 else "#d62728" if q.kind > 0 else "#e0a000"
        ax.axhspan(q.lo, q.hi, color=col, alpha=.22)
    for _, q in ln.iterrows():
        col = "#2a9d3f" if q.kind < 0 else "#d62728"
        ax.plot([q.x0, n - 1], [q.y0, q.y_last], color=col, lw=1.6, ls="-")
        ax.plot([q.x0, q.x1], [q.y0, q.y1], color=col, lw=3)
    ax.set_ylim(l.min()*.95, h.max()*1.05); ax.set_title(f"{s} {tf} n={n} zones={len(z)} lines={len(ln)}"); ax.margins(x=.01)
    ax.set_xticks(x[::max(1, n // 10)]); ax.set_xticklabels(df.timestamp.dt.strftime("%Y-%m-%d").iloc[::max(1, n // 10)], fontsize=8)
    b = io.BytesIO(); fig.savefig(b, format="png", dpi=100, bbox_inches="tight"); plt.close(fig)
    html.append(f"<h3>{s}</h3><img src='data:image/png;base64,{base64.b64encode(b.getvalue()).decode()}'>")
    print(s, n, "zones", len(z), "lines", len(ln))
open(OUT, "w").write("".join(html))
