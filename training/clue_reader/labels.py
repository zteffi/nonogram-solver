"""Two-head label encoding for a clue cell: a tens class and a units class."""

from collections.abc import Sequence

TENS_CLASSES = 6
UNITS_CLASSES = 11


def encode(number: int | None) -> tuple[int, int]:
    """Tens class 0 = none, k = digit k; units class 0 = blank, k + 1 = digit k."""
    if number is None:
        return (0, 0)
    if not 0 <= number <= 59:
        raise ValueError(f"clue out of range: {number}")
    return (number // 10, number % 10 + 1)


def _argmax(values: Sequence[float]) -> int:
    return max(range(len(values)), key=values.__getitem__)


def decode(tens: Sequence[float], units: Sequence[float]) -> tuple[int | None, float]:
    """Read the number and a confidence (product of the heads' top probabilities).

    A tens digit with a blank units reads as that digit alone with confidence 0.0.
    No tens with a units 0 can't be printed: it reads as an empty cell, confidence 0.0.
    """
    t = _argmax(tens)
    u = _argmax(units)
    if u == 0:
        if t == 0:
            return None, tens[t] * units[u]
        return t, 0.0
    if t == 0 and u == 1:
        return None, 0.0
    return t * 10 + u - 1, tens[t] * units[u]


def parse_label(text: str) -> int | None:
    return None if text == "-" else int(text)
