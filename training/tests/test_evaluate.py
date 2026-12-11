import numpy as np

from clue_reader.dataset import Sample
from clue_reader.evaluate import Reading, leave_one_photo_out, recommend_threshold


def test_each_fold_trains_without_its_held_out_photo():
    samples = [Sample(p, f"{p}.png", np.zeros((32, 32), np.uint8), 1) for p in "abc"]
    seen = []

    def fake_train(training):
        seen.append(sorted({s.photo for s in training}))
        from clue_reader.model import ClueNet

        return ClueNet()

    readings = leave_one_photo_out(samples, fake_train)
    assert seen == [["b", "c"], ["a", "c"], ["a", "b"]]
    assert sorted(r.photo for r in readings) == ["a", "b", "c"]


def test_threshold_flags_every_misread():
    readings = [
        Reading("a", "x", 3, 8, 0.75),  # misread
        Reading("a", "y", 3, 3, 0.99),
        Reading("a", "z", None, 1, 0.6),  # misread
    ]
    assert recommend_threshold(readings) == 0.8


def test_threshold_falls_back_to_099():
    assert recommend_threshold([Reading("a", "x", 3, 8, 0.995)]) == 0.99
