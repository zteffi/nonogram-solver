"""Leave-one-photo-out accuracy report and confidence threshold."""

import argparse
from collections import defaultdict
from collections.abc import Callable
from dataclasses import dataclass
from datetime import date
from pathlib import Path

import numpy as np
import torch

from clue_reader.dataset import Sample, load_dataset
from clue_reader.labels import decode
from clue_reader.model import ClueNet
from clue_reader.train import BATCH_SIZE, DEFAULT_EPOCHS, LEARNING_RATE, SYNTH_PER_NUMBER, train

THRESHOLDS = (0.5, 0.7, 0.8, 0.9, 0.95, 0.99)
EPOCHS = DEFAULT_EPOCHS
SEED = 0


@dataclass(frozen=True)
class Reading:
    photo: str
    path: str
    truth: int | None
    number: int | None
    confidence: float

    @property
    def correct(self) -> bool:
        return self.number == self.truth


def predict(model: ClueNet, samples: list[Sample]) -> list[Reading]:
    model.eval()
    x = torch.tensor(np.stack([s.image for s in samples]) / 255.0, dtype=torch.float32)[:, None]
    with torch.no_grad():
        tens_logits, units_logits = model(x)
    tens = tens_logits.softmax(1).tolist()
    units = units_logits.softmax(1).tolist()
    readings = []
    for s, t, u in zip(samples, tens, units):
        number, confidence = decode(t, u)
        readings.append(Reading(s.photo, s.path, s.number, number, confidence))
    return readings


def leave_one_photo_out(
    samples: list[Sample], train_fn: Callable[[list[Sample]], ClueNet]
) -> list[Reading]:
    readings: list[Reading] = []
    for photo in sorted({s.photo for s in samples}):
        training = [s for s in samples if s.photo != photo]
        held_out = [s for s in samples if s.photo == photo]
        print(f"fold {photo}: {len(training)} train, {len(held_out)} held out", flush=True)
        readings += predict(train_fn(training), held_out)
    return readings


def recommend_threshold(readings: list[Reading]) -> float:
    worst = max((r.confidence for r in readings if not r.correct), default=0.0)
    return next((t for t in THRESHOLDS if worst < t), 0.99)


def _label(n: int | None) -> str:
    return "-" if n is None else str(n)


def write_report(readings: list[Reading], path: Path) -> None:
    misreads = [r for r in readings if not r.correct]
    lines = [
        "# Clue reader accuracy",
        "",
        f"Date: {date.today().isoformat()}",
        "",
        f"Training settings: {EPOCHS} epochs, seed {SEED}, batch size {BATCH_SIZE}, Adam lr {LEARNING_RATE:g}, "
        f"{SYNTH_PER_NUMBER} synthesized two-digit patches per number per epoch, augmentation as in `train.py`.",
        "",
        "Folds: leave-one-photo-out. Each fixture photo is held out in turn; a fresh model is "
        "trained (glyph bank included) on the other photos only and read on the held-out photo. "
        "A cell is correct when the read number equals the label (`-` for an empty cell). "
        "A number is a non-empty cell. A read is flagged when its confidence is below the threshold.",
        "",
        "## Per held-out photo",
        "",
        "| photo | cells correct | numbers correct | misreads |",
        "|---|---|---|---|",
    ]
    by_photo: dict[str, list[Reading]] = defaultdict(list)
    for r in readings:
        by_photo[r.photo].append(r)
    for photo in sorted(by_photo):
        rs = by_photo[photo]
        nums = [r for r in rs if r.truth is not None]
        lines.append(
            f"| {photo} | {sum(r.correct for r in rs)}/{len(rs)} "
            f"| {sum(r.correct for r in nums)}/{len(nums)} | {sum(not r.correct for r in rs)} |"
        )
    total_nums = [r for r in readings if r.truth is not None]
    lines.append(
        f"| all | {sum(r.correct for r in readings)}/{len(readings)} "
        f"| {sum(r.correct for r in total_nums)}/{len(total_nums)} | {len(misreads)} |"
    )

    by_truth: dict[int | None, list[Reading]] = defaultdict(list)
    for r in readings:
        by_truth[r.truth].append(r)
    lines += ["", "## Per true number", "", "| number | count | correct |", "|---|---|---|"]
    for truth in sorted(by_truth, key=lambda n: -1 if n is None else n):
        rs = by_truth[truth]
        lines.append(f"| {_label(truth)} | {len(rs)} | {sum(r.correct for r in rs)} |")

    lines += [
        "",
        "## Misreads",
        "",
        "| photo | patch | true | read | confidence |",
        "|---|---|---|---|---|",
    ]
    for r in sorted(misreads, key=lambda r: (r.photo, r.path)):
        lines.append(
            f"| {r.photo} | {r.path} | {_label(r.truth)} | {_label(r.number)} | {r.confidence:.3f} |"
        )

    correct = [r for r in readings if r.correct]
    lines += [
        "",
        "## Thresholds",
        "",
        "| threshold | misreads flagged | correct reads flagged |",
        "|---|---|---|",
    ]
    for t in THRESHOLDS:
        lines.append(
            f"| {t} | {sum(r.confidence < t for r in misreads)}/{len(misreads)} "
            f"| {sum(r.confidence < t for r in correct)}/{len(correct)} |"
        )
    lines += ["", "## Recommended threshold", "", f"{recommend_threshold(readings)}", ""]
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text("\n".join(lines))


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dataset", type=Path, required=True)
    parser.add_argument("--report", type=Path, required=True)
    args = parser.parse_args()
    samples = load_dataset(args.dataset)
    readings = leave_one_photo_out(samples, lambda s: train(s, epochs=EPOCHS, seed=SEED))
    write_report(readings, args.report)
    print(f"wrote {args.report}")


if __name__ == "__main__":
    main()
