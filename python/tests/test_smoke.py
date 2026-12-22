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
