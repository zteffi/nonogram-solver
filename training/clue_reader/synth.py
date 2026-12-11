"""Synthetic two-digit patches built from glyphs cut out of real clue-cell crops."""

from collections.abc import Iterable
from dataclasses import dataclass, field

import numpy as np
from PIL import Image

from clue_reader.dataset import Sample

MARGIN = 4  # skips the cell's border lines
SIZE = 32
MAX_WIDTH = SIZE - 2 * MARGIN
MIN_INK = 8


def _ink_mask(patch: np.ndarray) -> np.ndarray | None:
    """Full-size boolean mask of the ink in the inner region, or None if too little."""
    inner = patch[MARGIN:-MARGIN, MARGIN:-MARGIN].astype(np.float32)
    threshold = (inner.min() + np.median(inner)) / 2
    mask = np.zeros(patch.shape, bool)
    mask[MARGIN:-MARGIN, MARGIN:-MARGIN] = inner < threshold
    return mask if mask.sum() >= MIN_INK else None


def _box(mask: np.ndarray) -> tuple[int, int, int, int]:
    ys, xs = np.nonzero(mask)
    return int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1


def ink_box(patch: np.ndarray) -> tuple[int, int, int, int] | None:
    mask = _ink_mask(patch)
    return None if mask is None else _box(mask)


def _crop(patch: np.ndarray, mask: np.ndarray) -> np.ndarray | None:
    if mask.sum() == 0:
        return None
    x0, y0, x1, y1 = _box(mask)
    return patch[y0:y1, x0:x1]


def split_pair(patch: np.ndarray) -> tuple[np.ndarray, np.ndarray] | None:
    mask = _ink_mask(patch)
    if mask is None:
        return None
    x0, _, x1, _ = _box(mask)
    width = x1 - x0
    columns = mask[:, x0:x1].sum(axis=0)
    lo, hi = width // 3, width - width // 3
    if hi <= lo:
        return None
    cut = x0 + lo + int(np.argmin(columns[lo:hi]))
    left_mask, right_mask = mask.copy(), mask.copy()
    left_mask[:, cut:] = False
    right_mask[:, :cut] = False
    left, right = _crop(patch, left_mask), _crop(patch, right_mask)
    return None if left is None or right is None else (left, right)


@dataclass
class GlyphBank:
    glyphs: dict[str, dict[int, list[np.ndarray]]] = field(default_factory=dict)
    backgrounds: dict[str, list[np.ndarray]] = field(default_factory=dict)


def build_bank(samples: Iterable[Sample]) -> GlyphBank:
    bank = GlyphBank()

    def add(photo: str, digit: int, glyph: np.ndarray) -> None:
        bank.glyphs.setdefault(photo, {}).setdefault(digit, []).append(glyph)

    for s in samples:
        if s.number is None:
            bank.backgrounds.setdefault(s.photo, []).append(s.image)
        elif s.number < 10:
            mask = _ink_mask(s.image)
            glyph = None if mask is None else _crop(s.image, mask)
            if glyph is not None:
                add(s.photo, s.number, glyph)
        else:
            pair = split_pair(s.image)
            if pair is not None:
                add(s.photo, s.number // 10, pair[0])
                add(s.photo, s.number % 10, pair[1])
    return bank


def _resize_width(glyph: np.ndarray, width: int) -> np.ndarray:
    img = Image.fromarray(glyph).resize((width, glyph.shape[0]), Image.BILINEAR)
    return np.asarray(img, dtype=np.uint8)


def compose(background: np.ndarray, left: np.ndarray, right: np.ndarray) -> np.ndarray:
    total = left.shape[1] + 1 + right.shape[1]
    if total > MAX_WIDTH:
        scale = (MAX_WIDTH - 1) / (left.shape[1] + right.shape[1])
        left = _resize_width(left, max(1, int(left.shape[1] * scale)))
        right = _resize_width(right, max(1, int(right.shape[1] * scale)))
        total = left.shape[1] + 1 + right.shape[1]
    patch = background.copy()
    x = (SIZE - total) // 2
    for glyph, gx in ((left, x), (right, x + left.shape[1] + 1)):
        h, w = glyph.shape
        y = (SIZE - h) // 2
        region = patch[y : y + h, gx : gx + w]
        patch[y : y + h, gx : gx + w] = np.minimum(region, glyph)
    return patch


def _pick(rng: np.random.Generator, items: list):
    return items[int(rng.integers(len(items)))]


def synthesize(bank: GlyphBank, per_number: int, rng: np.random.Generator) -> list[Sample]:
    photos = sorted(bank.glyphs.keys() | bank.backgrounds.keys())
    out: list[Sample] = []
    for number in range(10, 46):
        tens, units = number // 10, number % 10
        having = lambda d: [p for p in photos if bank.glyphs.get(p, {}).get(d)]  # noqa: E731
        if not having(tens) or not having(units):
            continue
        both = [p for p in having(tens) if p in having(units) and bank.backgrounds.get(p)]
        for _ in range(per_number):
            if both:
                tens_photo = units_photo = bg_photo = _pick(rng, both)
            else:
                tens_photo = _pick(rng, having(tens))
                units_photo = _pick(rng, having(units))
                bg_photo = tens_photo if bank.backgrounds.get(tens_photo) else None
            if bg_photo is None:
                pool = [p for p in photos if bank.backgrounds.get(p)]
                if not pool:
                    continue
                bg_photo = _pick(rng, pool)
            image = compose(
                _pick(rng, bank.backgrounds[bg_photo]),
                _pick(rng, bank.glyphs[tens_photo][tens]),
                _pick(rng, bank.glyphs[units_photo][units]),
            )
            out.append(Sample("synthetic", "", image, number))
    return out
