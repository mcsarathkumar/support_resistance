import numpy as np
import pandas as pd
import support_resistance as sr


def frame(n=200, drift=0.0):
    x = np.arange(n)
    c = 100 + drift * x + 5 * np.sin(2 * np.pi * x / 20)
    return pd.DataFrame({"high": c + 1, "low": c - 1, "close": c})


def test_flat_range_zones():
    df = frame()
    z = pd.DataFrame(sr.find_levels(df.high.to_numpy(), df.low.to_numpy(), df.close.to_numpy())["zones"])
    assert ((z.lo < 106) & (z.hi > 106) & (z.touches >= 5)).any()
    assert ((z.lo < 94) & (z.hi > 94) & (z.touches >= 5)).any()


def test_rising_channel_lines():
    df = frame(drift=0.2)
    r = sr.find_levels(df.high.to_numpy(), df.low.to_numpy(), df.close.to_numpy())
    ln = pd.DataFrame(r["lines"])
    assert ((ln.kind == -1) & ((ln.slope - 0.2).abs() < 0.02)).any()


def test_bad_input_raises():
    import pytest
    with pytest.raises(ValueError):
        sr.find_levels(np.array([1.0]), np.array([2.0]), np.array([1.0]))


def test_zone_reaction_fields_and_reference_levels():
    df = frame()
    c = df.close.to_numpy()
    z = pd.DataFrame(sr.find_levels(df.high.to_numpy(), df.low.to_numpy(), c, structure=True, timeframe="5m")["zones"])
    assert {"rejection", "core_lo", "status", "class", "source", "reversal"} <= set(z.columns)
    assert (z.timeframe == "5m").all()
    day = (np.arange(len(c)) // 50).astype("int64")
    r = sr.find_reference_levels(c, df.high.to_numpy(), df.low.to_numpy(), c, np.ones(len(c)), day)
    assert "PDH" in r["kind"] and len(r["vwap"]) == len(c)


def test_candle_count_contract():
    import pytest
    assert sr.recommended_bars("1m") == {"min": 200, "detect": 375, "context": 1125}
    assert sr.recommended_bars("Daily")["detect"] == 250
    with pytest.raises(ValueError):
        sr.recommended_bars("3w")
    df = frame(n=100)
    a = (df.high.to_numpy(), df.low.to_numpy(), df.close.to_numpy())
    with pytest.raises(ValueError, match="candles supplied"):
        sr.find_levels(*a)                     # 100 < default minimum of 120
    with pytest.raises(ValueError, match="candles supplied"):
        sr.find_levels(*a, timeframe="15m")    # 100 < 200 for 15m
    sr.find_levels(*a, min_bars=0)             # explicit override works


def test_bad_parameters_and_prices_raise():
    import pytest
    df = frame(300)
    h, l, c = (df[k].to_numpy() for k in ("high", "low", "close"))
    for bad in ({"atr_n": 0}, {"nsim": 0}):
        with pytest.raises(ValueError):
            sr.find_levels(h, l, c, **bad)
    with pytest.raises(ValueError):  # a series crossing zero (spread) would give NaN null paths and fake significance
        sr.find_levels(h - 100, l - 100, c - 100)
    with pytest.raises(ValueError):
        sr.find_reference_levels(c, h, l, c, np.ones(300), (np.arange(300) // 30).astype("int64"), round_step=0.001)


def test_candlestick_patterns():
    o = np.array([100 - 2.0 * i for i in range(7)] + [85.0])
    c = np.r_[o[:7] - 2, 85.5]
    h = np.r_[o[:7] + 0.2, 85.6]
    l = np.r_[c[:7] - 0.2, 82.0]
    r = sr.find_patterns(o, h, l, c, np.zeros(8, dtype="int64"))
    assert list(r["bar"]) == [7] and r["pattern"] == ["Hammer"] and list(r["bullish"]) == [True]


def test_chart_patterns():
    turns = [100, 120, 110, 120, 95]  # double top, neckline 110
    close = np.concatenate([[100.0]] + [np.linspace(a, b, 11)[1:] for a, b in zip(turns, turns[1:])])
    r = sr.find_chart_patterns(close + 0.2, close - 0.2, close)
    i = r["pattern"].index("DoubleTop")
    assert r["up"][i] == -1 and r["break"][i] >= r["known"][i]
    assert r["target"][i] < close[r["break"][i]] < r["stop"][i]


def test_traps():
    h, l, c = np.full(30, 101.0), np.full(30, 99.0), np.full(30, 100.0)
    h[25], h[29] = 105, 106                    # a 20-bar high, four bars later a poke above it that closes back
    r = sr.find_traps(h, l, c)
    i = [k for k, s in enumerate(r["source"]) if s == "Extreme20" and r["bar"][k] == 29][0]
    assert (r["event"][i], r["bullish"][i], r["level"][i], r["stop"][i], r["target"][i]) == ("Fail", False, 105, 106, 88)
    day = (np.arange(30) // 15).astype("int64")
    assert "PDH" in sr.find_traps(h, l, c, day=day, or_bars=3)["source"]
