"""Loading the crops written by `nonogram export-crops`."""

import csv
from dataclasses import dataclass
from pathlib import Path

import numpy as np
from PIL import Image

from clue_reader.labels import parse_label


@dataclass(frozen=True)
class Sample:
    photo: str
    path: str
    image: np.ndarray  # uint8, shape (32, 32)
    number: int | None


def load_dataset(root: Path) -> list[Sample]:
    samples: list[Sample] = []
    for folder in sorted(p for p in root.iterdir() if (p / "labels.csv").is_file()):
        with open(folder / "labels.csv", newline="") as f:
            for row in csv.DictReader(f):
                with Image.open(folder / row["path"]) as img:
                    image = np.asarray(img.convert("L"), dtype=np.uint8)
                samples.append(Sample(folder.name, row["path"], image, parse_label(row["label"])))
    return samples
