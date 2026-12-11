import pytest
from clue_reader.labels import decode, encode, parse_label

def test_encode():
    assert encode(None) == (0, 0)
    assert encode(7) == (0, 8)
    assert encode(10) == (1, 1)
    assert encode(24) == (2, 5)
    with pytest.raises(ValueError):
        encode(60)

def test_decode_a_two_digit_number():
    tens = [0.1, 0.9, 0, 0, 0, 0]
    units = [0, 0, 0, 0, 0, 0.8, 0, 0, 0, 0, 0.2]  # class 5 is digit 4
    number, confidence = decode(tens, units)
    assert number == 14
    assert confidence == pytest.approx(0.72)

def test_decode_an_empty_cell():
    assert decode([0.9, 0.1, 0, 0, 0, 0], [0.95] + [0.005] * 10) == (None, pytest.approx(0.855))

def test_tens_without_units_reads_as_the_digit_with_zero_confidence():
    assert decode([0, 0, 0.9, 0, 0, 0.1], [0.9] + [0.01] * 10) == (2, 0.0)

def test_no_tens_with_units_zero_reads_as_an_empty_cell_with_zero_confidence():
    assert decode([0.9, 0.1, 0, 0, 0, 0], [0.0, 0.9] + [0.01] * 9) == (None, 0.0)

def test_parse_label():
    assert parse_label("-") is None
    assert parse_label("17") == 17
