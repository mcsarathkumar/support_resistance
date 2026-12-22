"""Random search over find_levels params; score on train symbols/period, report held-out test for the best."""
import sys, json, random; sys.path.insert(0, "tools")
import evaluate as ev

SPACE = dict(k=[2, 3, 5, 8, 13], zone_width=[0.5, 1.0, 1.5, 2.5], zone_touches=[2, 3, 5, 8], max_age=[60, 120, 250, 600],
             tol=[0.25, 0.5, 1.0], min_touches=[3, 4, 5], min_span=[20, 50, 100], max_dist=[3.0, 5.0, 10.0], max_levels=[3, 6])
if __name__ == "__main__":
    n_cfg, seed = int(sys.argv[1]), int(sys.argv[2])
    train, test = ev.universe(60, seed=1), ev.universe(60, seed=2)
    rng = random.Random(seed)
    res = []
    for i in range(n_cfg):
        p = {k: rng.choice(v) for k, v in SPACE.items()}
        o = ev.evaluate(train, p, start=250, stop=950, step=20, boot=300)
        if o is None: continue
        rec = dict(p=p, **{k: (round(o[k]["lift"], 4), round(o[k]["lo"], 4), o[k]["n"]) for k in ("zone", "line")})
        res.append(rec); print(json.dumps(rec), flush=True)
    for kind in ("zone", "line"):
        top = sorted([r for r in res if r[kind][2] > 300], key=lambda r: -r[kind][1])[:3]
        for r in top:
            o = ev.evaluate(test, r["p"], start=950, stop=10**9, step=10, boot=500)
            print("TEST", kind, json.dumps(r["p"]), "train", r[kind], "test", round(o[kind]["lift"], 4), round(o[kind]["lo"], 4), round(o[kind]["hi"], 4), o[kind]["n"], flush=True)
