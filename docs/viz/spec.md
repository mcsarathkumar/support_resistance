# Chart spec (for `chart.html`)

`chart.html` is a viewer. It draws whatever a JSON spec describes, so a new visual is a new spec file, not new HTML.

Open a spec:
- `chart.html?spec=path/to/spec.json` (serve the folder over http, e.g. `python3 -m http.server`), or
- open `chart.html` and drag the JSON onto it / use the file picker (works from `file://`), or
- embed: `<script>window.CHART_SPEC = {...}</script>` before the viewer script.

## Shape

```jsonc
{
  "title": "HDFCBANK daily",
  "bars": [["2025-04-29", 960.1, 972.0, 955.3, 968.2, 1234567], ...],   // [time, open, high, low, close, (volume)]
  "note": "text shown under the chart",
  "layers": [ /* Layer, see below */ ],

  // OR several selectable views (dropdown). A view may override title / bars / layers / info / note.
  "views": [ { "name": "latest", "info": "...", "layers": [ ... ] }, { "name": "120 bars ago", "layers": [ ... ] } ]
}
```

`time` is `"YYYY-MM-DD"` (daily) or a Unix timestamp in seconds (intraday). A sixth bar value adds a volume histogram.

`focus` (optional number): initially show only the last N bars; scroll or zoom for the rest.

## Layers

Every layer has `id` (stable key; the checkbox state is kept per id across views), `name` (toggle label), `type`, `items`, and optional `default` (false = start hidden) and `swatch` (toggle colour).

| type | item fields |
|---|---|
| `zones` | `lo`, `hi`, `color` (rgba): horizontal band across the pane |
| `rects` | `t0`, `t1` (bar times), `lo`, `hi`, `fill`, `stroke`, `dash`, `label`, `labelBottom` (label on the bottom edge), `labelAbove` + `bold` (label just above the top edge, bold; used for accumulation/distribution): a rectangle between two times and two prices (zones, ranges, candidates) |
| `lines` | `points` `[[time, price], ...]`, `color`, `width`, `style` (`solid` / `dotted` / `dashed`). Lines never stretch the price axis |
| any item with a numeric `p` | the header shows a live **max p** slider; items with `p` above it are hidden (zones, lines, any layer). Spec-level `pmax` sets the starting value (default 1) |
| `lines` extras | `title` on an item shows a label on the price axis (e.g. the p-value) |
| `hlines` | `price`, `color`, `width`, `style`, `title` (shown on the price axis) |
| `markers` | `time`, `position` (`aboveBar` / `belowBar` / `inBar`), `shape` (`arrowUp`, `arrowDown`, `circle`, `square`), `color`, `text` |

Unknown layer types and bad items are reported in red above the chart; the rest still renders.

## Adding a new kind of layer

Add one function to the `LAYERS` table in `chart.html`: `(ctx, layer) => ...`, where `ctx = { chart, candle, extra, markers }`. Push any series you add onto `ctx.extra` (so they are cleaned up on redraw) and marker objects onto `ctx.markers`. Nothing else changes.

## Building a spec from the package

Package output maps directly onto layers. This is a sketch to adapt (it is documentation, not shipped code):

```python
import support_resistance as sr
t = len(close)                                   # "as of" bar count (use len(close) - 120 for a past cut-off)
lv = sr.find_levels(high[:t], low[:t], close[:t])
md = sr.find_modes(high[:t], low[:t], close[:t], 2.0, 0.5, 500, 100, t)
st = sr.find_structure(high[:t], low[:t], close[:t])
cp = sr.find_chart_patterns(high[:t], low[:t], close[:t])  # draw points / trigger as `lines`, break / retest as `markers`
tr = sr.find_traps(high[:t], low[:t], close[:t])  # level / stop / target as `lines`, bar as `markers`; day=int64 session ids for intraday
pt = sr.find_patterns(open[:t], high[:t], low[:t], close[:t])   # day=int64 session ids for intraday

candles = [{"time": dates[b], "position": "belowBar" if up else "aboveBar", "shape": "circle", "color": "#0277bd" if up else "#ad1457", "text": name}
           for b, name, up in zip(pt["bar"], pt["pattern"], pt["bullish"])]

zones = [{"lo": a, "hi": b, "color": {-1: "rgba(42,157,63,.2)", 0: "rgba(224,160,0,.22)", 1: "rgba(214,39,40,.2)"}[int(k)]}
         for a, b, k in zip(lv["zones"]["lo"], lv["zones"]["hi"], lv["zones"]["kind"])]
# trendline value at bar x: y_last + slope * (x - (t - 1)); draw from x0 to the last bar you want to show
lines = [{"points": [[dates[x0], y0], [dates[-1], y_last + slope * (len(close) - 1 - (t - 1))]],
          "color": "#1a7f2e" if k < 0 else "#a01010"}
         for k, x0, y0, y_last, slope in zip(lv["lines"]["kind"], lv["lines"]["x0"], lv["lines"]["y0"], lv["lines"]["y_last"], lv["lines"]["slope"])]
modes = [{"price": p, "title": f"mode p={pv:.2f}", "style": "solid" if pv <= .3 else "dotted"} for p, pv in zip(md["price"], md["p"])]
labels = [{"time": dates[b], "position": "aboveBar" if hi else "belowBar", "shape": "arrowDown" if hi else "arrowUp", "text": lab}
          for b, hi, lab in zip(st["bar"], st["is_high"], st["label"]) if lab != "First"]
# for a causal view place each label at dates[confirm] instead of dates[bar]
```

Then wrap them as `{"id": "zones", "name": "Zones", "type": "zones", "items": zones}` etc. and dump the spec as JSON.

## Extra rect options and layer groups

- Rect: `full: true` draws a full-height column (ignores `lo`/`hi`); `strip: true` draws a thin bar along the top of the pane with `label` inside; `hedges: true` draws only the top and bottom edges, `edgeWidth` sets their thickness; `stroke: null` draws no outline.
- Layers with the same `group` share one toggle named `groupName` (used for the A -> M -> D drawing, which mixes rects, lines and markers).
- Layer type `rsi` (`period`, default 14; `sma`, default 14, 0 = off; `items: []`): Wilder RSI of the closes in its own pane under the price, with an orange simple moving average of the RSI and dashed 30/50/70 lines. Computed in the browser from the spec's bars, value at each bar uses closes up to that bar only.
- Layer type `ema` (`period`, default 9; `items: []`): EMA of the closes on the price pane, seeded with the SMA of the first `period` closes. Causal: the value at a bar uses closes up to that bar only.
- Layer type `dmi` (`period`, default 14; `items: []`): Wilder directional index in its own pane under the price (and under RSI when on): green +DI, red -DI, dark ADX and a dashed 25 line. Computed in the browser; value at each bar uses bars up to that bar only. ADX first appears at bar 2 x period - 1.
- Layer type `oi`: option open interest by strike, drawn from the right edge (call bars above the strike, put bars below, the largest of each highlighted) as of the right-most visible candle, so it changes while scrolling. `items`: one per session `{expiry, t: [bar times], k: [strikes], ce: [bar][strike], pe: [bar][strike]}`; the value for a bar must be the OI known at that bar's close. Spec-level `rightPad` leaves that many empty bars at the right.
