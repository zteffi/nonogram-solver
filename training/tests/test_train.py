from pathlib import Path

import numpy as np
import onnx
import torch
from clue_reader.dataset import Sample
from clue_reader.labels import encode
from clue_reader.model import ClueNet
from clue_reader.train import augment, export_onnx, train

def test_augment_keeps_shape_and_range():
    out = augment(torch.rand(8, 1, 32, 32))
    assert out.shape == (8, 1, 32, 32)
    assert out.min() >= 0 and out.max() <= 1

def test_export_follows_the_model_file_contract(tmp_path):
    path = tmp_path / "model.onnx"
    export_onnx(ClueNet(), path)
    assert path.stat().st_size < 300_000
    assert [p.name for p in tmp_path.iterdir()] == ["model.onnx"]  # no external data file
    model = onnx.load(path)
    onnx.checker.check_model(model)
    assert [i.name for i in model.graph.input] == ["patch"]
    dims = [d.dim_value for d in model.graph.input[0].type.tensor_type.shape.dim]
    assert dims == [1, 1, 32, 32]
    assert [o.name for o in model.graph.output] == ["tens", "units"]

def test_export_leaves_out_the_paths_of_this_computer(tmp_path):
    path = tmp_path / "model.onnx"
    export_onnx(ClueNet(), path)

    assert str(Path(__file__).parents[1]).encode() not in path.read_bytes()


def test_learns_to_tell_a_digit_from_an_empty_cell():
    blank = np.full((32, 32), 220, np.uint8)
    bar = blank.copy()
    bar[8:24, 14:18] = 20
    samples = [Sample("p", "", blank, None), Sample("p", "", bar, 1)] * 32
    # BatchNorm running statistics need enough steps before eval mode matches train mode.
    model = train(samples, epochs=30, seed=0).eval()
    x = torch.tensor(np.stack([blank, bar]) / 255.0, dtype=torch.float32)[:, None]
    tens, units = model(x)
    assert units.argmax(1).tolist() == [encode(None)[1], encode(1)[1]]
