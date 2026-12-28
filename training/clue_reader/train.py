"""Training and ONNX export of the clue reader."""

import argparse
import random
from pathlib import Path

import numpy as np
import onnx
import torch
from torch import nn
from torchvision.transforms import v2

from clue_reader.dataset import Sample, load_dataset
from clue_reader.labels import encode
from clue_reader.model import ClueNet
from clue_reader.synth import build_bank, synthesize

BATCH_SIZE = 64
SYNTH_PER_NUMBER = 20
LEARNING_RATE = 1e-3
DEFAULT_EPOCHS = 50

_AUGMENT = v2.Compose(
    [
        v2.RandomAffine(degrees=3, translate=(2 / 32, 2 / 32), scale=(0.9, 1.1), fill=1.0),
        v2.RandomApply([v2.GaussianBlur(3, sigma=(0.1, 1.0))], p=0.5),
        v2.ColorJitter(brightness=0.3, contrast=0.3),
    ]
)


def augment(batch: torch.Tensor) -> torch.Tensor:
    """Random affine, blur and jitter per sample, plus noise; values stay in [0, 1]."""
    out = torch.stack([_AUGMENT(img) for img in batch])
    return (out + 0.02 * torch.randn_like(out)).clamp(0, 1)


def _tensors(samples: list[Sample]) -> tuple[torch.Tensor, torch.Tensor, torch.Tensor]:
    x = torch.tensor(np.stack([s.image for s in samples]) / 255.0, dtype=torch.float32)[:, None]
    labels = [encode(s.number) for s in samples]
    tens = torch.tensor([t for t, _ in labels])
    units = torch.tensor([u for _, u in labels])
    return x, tens, units


def train(
    samples: list[Sample],
    *,
    epochs: int = DEFAULT_EPOCHS,
    seed: int = 0,
    log=lambda epoch, loss: None,
) -> ClueNet:
    random.seed(seed)
    np.random.seed(seed)
    torch.manual_seed(seed)
    rng = np.random.default_rng(seed)
    bank = build_bank(samples)
    model = ClueNet()
    optimizer = torch.optim.Adam(model.parameters(), lr=LEARNING_RATE)
    loss_fn = nn.CrossEntropyLoss()
    for epoch in range(1, epochs + 1):
        model.train()
        epoch_samples = samples + synthesize(bank, SYNTH_PER_NUMBER, rng)
        x, tens, units = _tensors(epoch_samples)
        order = torch.randperm(len(x))
        total = 0.0
        for start in range(0, len(x), BATCH_SIZE):
            idx = order[start : start + BATCH_SIZE]
            tens_logits, units_logits = model(augment(x[idx]))
            loss = loss_fn(tens_logits, tens[idx]) + loss_fn(units_logits, units[idx])
            optimizer.zero_grad()
            loss.backward()
            optimizer.step()
            total += loss.item() * len(idx)
        log(epoch, total / len(x))
    return model


class _Exported(nn.Module):
    def __init__(self, model: ClueNet) -> None:
        super().__init__()
        self.model = model

    def forward(self, patch: torch.Tensor) -> tuple[torch.Tensor, torch.Tensor]:
        tens, units = self.model(patch)
        return tens.softmax(1), units.softmax(1)


def export_onnx(model: ClueNet, path: Path) -> None:
    """Writes the model file contract: `patch` [1,1,32,32] in; `tens`, `units` probabilities out."""
    wrapper = _Exported(model).eval()
    torch.onnx.export(
        wrapper,
        (torch.zeros(1, 1, 32, 32),),
        path,
        input_names=["patch"],
        output_names=["tens", "units"],
        opset_version=18,
        dynamo=True,
        external_data=False,
    )
    exported = onnx.load(path)
    _drop_notes(exported)
    onnx.save(exported, path)


def _drop_notes(model: onnx.ModelProto) -> None:
    """Drops the exporter's notes, whose stack traces hold paths of this computer."""
    graph = model.graph
    for part in [model, graph, *graph.node, *graph.input, *graph.output, *graph.value_info, *graph.initializer]:
        part.ClearField("metadata_props")
        part.ClearField("doc_string")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dataset", type=Path, required=True)
    parser.add_argument("--out", type=Path, required=True)
    parser.add_argument("--epochs", type=int, default=DEFAULT_EPOCHS)
    parser.add_argument("--seed", type=int, default=0)
    args = parser.parse_args()
    samples = load_dataset(args.dataset)
    print(f"{len(samples)} real samples")
    model = train(
        samples,
        epochs=args.epochs,
        seed=args.seed,
        log=lambda epoch, loss: print(f"epoch {epoch}: loss {loss:.4f}", flush=True),
    )
    export_onnx(model, args.out)
    print(f"wrote {args.out} ({args.out.stat().st_size / 1000:.1f} KB)")


if __name__ == "__main__":
    main()
