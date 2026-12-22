# support_resistance

Fast, deterministic, purely mathematical support/resistance zones and trendlines for price-action trading. Rust core, Python package (pandas/numpy in, numpy/DataFrame out).

```python
import pandas as pd, support_resistance as sr
res = sr.find_levels(df["high"].to_numpy(), df["low"].to_numpy(), df["close"].to_numpy())
zones, lines = pd.DataFrame(res["zones"]), pd.DataFrame(res["lines"])
```

`find_structure` labels confirmed swings HH / LH / EH / HL / LL / EL and gives the trend state (Up, Down, Expanding, Contracting, Range). `find_modes` returns density modes of swing prices with a random-walk p-value.

Design notes, taxonomy and roadmap: see [docs/](docs/).

Not investment advice.
