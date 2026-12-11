"""Writes the Rust/Python parity fixture: one real patch and the model's probabilities on it.

Run from `training/`: `uv run python make_parity_fixture.py`.
"""

import shutil
from pathlib import Path

import numpy as np
import onnx
from onnx.reference import ReferenceEvaluator
from PIL import Image

PATCH = Path("../dataset/magazine-puzzle-09/column-00-3.png")  # label 2
MODEL = Path("../models/clue-reader.onnx")
OUT = Path("../fixtures/parity")


def main() -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    shutil.copyfile(PATCH, OUT / "patch.png")
    pixels = np.asarray(Image.open(OUT / "patch.png").convert("L"), dtype=np.float32)
    batch = (pixels / 255.0).reshape(1, 1, *pixels.shape).astype(np.float32)
    session = ReferenceEvaluator(onnx.load(MODEL))
    tens, units = session.run(None, {session.input_names[0]: batch})
    lines = [" ".join(repr(float(v)) for v in out.reshape(-1)) for out in (tens, units)]
    (OUT / "expected.txt").write_text("\n".join(lines) + "\n")


if __name__ == "__main__":
    main()
