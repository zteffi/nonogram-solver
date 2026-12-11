import torch
from clue_reader.model import ClueNet

def test_heads_have_6_and_11_classes():
    tens, units = ClueNet()(torch.zeros(4, 1, 32, 32))
    assert tens.shape == (4, 6)
    assert units.shape == (4, 11)

def test_model_is_under_300_kb():
    assert sum(p.numel() for p in ClueNet().parameters()) * 4 < 300_000
