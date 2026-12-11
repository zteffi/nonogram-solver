import numpy as np
from PIL import Image
from clue_reader.dataset import load_dataset

def test_loads_every_photo_folder(tmp_path):
    for photo, rows in {"b": [("row-00-0.png", "-")], "a": [("column-00-0.png", "12")]}.items():
        folder = tmp_path / photo
        folder.mkdir()
        lines = ["path,label"]
        for name, label in rows:
            Image.fromarray(np.full((32, 32), 200, np.uint8)).save(folder / name)
            lines.append(f"{name},{label}")
        (folder / "labels.csv").write_text("\n".join(lines) + "\n")
    samples = load_dataset(tmp_path)
    assert [(s.photo, s.path, s.number) for s in samples] == [
        ("a", "column-00-0.png", 12),
        ("b", "row-00-0.png", None),
    ]
    assert samples[0].image.shape == (32, 32)
    assert samples[0].image.dtype == np.uint8
