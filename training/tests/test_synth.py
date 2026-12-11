import numpy as np
from clue_reader.dataset import Sample
from clue_reader.synth import build_bank, compose, ink_box, split_pair, synthesize

def blank():
    return np.full((32, 32), 220, np.uint8)

def with_bars(*spans):
    """A blank patch with a dark vertical bar over each (x0, x1) span, rows 8 to 23."""
    patch = blank()
    for x0, x1 in spans:
        patch[8:24, x0:x1] = 20
    return patch

def test_ink_box_ignores_the_border_lines():
    patch = with_bars((12, 18))
    patch[:, 0:2] = 0  # a cell border
    assert ink_box(patch) == (12, 8, 18, 24)
    assert ink_box(blank()) is None

def test_split_pair_finds_both_digits():
    left, right = split_pair(with_bars((8, 14), (18, 24)))
    assert left.shape == (16, 6)
    assert right.shape == (16, 6)

def test_compose_puts_the_tens_digit_left_of_center():
    glyph = np.full((16, 6), 20, np.uint8)
    patch = compose(blank(), glyph, glyph)
    assert patch.shape == (32, 32)
    dark = patch < 100
    assert dark[:, :16].any() and dark[:, 16:].any()
    assert not dark[:, 15:17].all()  # the gap between the glyphs

def test_compose_condenses_wide_pairs():
    glyph = np.full((16, 16), 20, np.uint8)
    xs = np.nonzero((compose(blank(), glyph, glyph) < 100).any(axis=0))[0]
    assert xs.max() - xs.min() + 1 <= 24

def test_synthesize_covers_10_to_45():
    samples = [
        Sample("p", "a", with_bars((12, 18)), 1),
        Sample("p", "b", with_bars((10, 20)), 4),
        Sample("q", "c", with_bars((8, 14), (18, 24)), 10),
        Sample("p", "d", blank(), None),
    ]
    out = synthesize(build_bank(samples), per_number=2, rng=np.random.default_rng(0))
    numbers = {s.number for s in out}
    assert {10, 11, 14, 40, 41, 44} <= numbers
    assert numbers <= set(range(10, 46))
    assert all(s.photo == "synthetic" and s.image.shape == (32, 32) for s in out)
