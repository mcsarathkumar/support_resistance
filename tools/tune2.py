import sys, json, random; sys.path.insert(0, "tools")
import evaluate as ev, experiment as ex
if __name__ == "__main__":
    n, seed = int(sys.argv[1]), int(sys.argv[2]); rng = random.Random(seed)
    train, test = ev.universe(60, seed=1), ev.universe(60, seed=2); res = []
    for _ in range(n):
        p = dict(k=rng.choice([2, 3, 5, 8]), width=rng.choice([0.75, 1.0, 1.5, 2.0]), touches=rng.choice([2, 3, 4, 6]), last_n=rng.choice([120, 250, 500]))
        r = ex.evaluate_gen(train, ex.cluster(p["k"], "both", p["width"], p["touches"], p["last_n"]), step=15, stop=950, boot=300)
        res.append((p, r)); print("TRAIN", json.dumps(p), r["n"], round(r["lift"], 4), round(r["lo"], 4), flush=True)
    for p, r in sorted(res, key=lambda x: -x[1]["lo"])[:3]:
        t = ex.evaluate_gen(test, ex.cluster(p["k"], "both", p["width"], p["touches"], p["last_n"]), start=950, step=10, boot=1000)
        print("TEST", json.dumps(p), "train", round(r["lift"], 4), round(r["lo"], 4), "test", t["n"], round(t["lift"], 4), round(t["lo"], 4), round(t["hi"], 4), flush=True)
