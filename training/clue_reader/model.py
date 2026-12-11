"""The clue-reader CNN: one 32x32 patch in, tens and units logits out."""

import torch
from torch import nn

from clue_reader.labels import TENS_CLASSES, UNITS_CLASSES


def _block(cin: int, cout: int, pool: bool) -> list[nn.Module]:
    layers: list[nn.Module] = [
        nn.Conv2d(cin, cout, 3, padding=1),
        nn.BatchNorm2d(cout),
        nn.ReLU(),
    ]
    if pool:
        layers.append(nn.MaxPool2d(2))
    return layers


class ClueNet(nn.Module):
    def __init__(self) -> None:
        super().__init__()
        # No global pooling: the heads need the digit's position to tell tens from units.
        self.features = nn.Sequential(
            *_block(1, 16, False),
            *_block(16, 16, True),
            *_block(16, 32, False),
            *_block(32, 32, True),
            *_block(32, 48, True),
        )
        self.trunk = nn.Sequential(
            nn.Flatten(), nn.Dropout(0.3), nn.Linear(48 * 4 * 4, 32), nn.ReLU()
        )
        self.tens = nn.Linear(32, TENS_CLASSES)
        self.units = nn.Linear(32, UNITS_CLASSES)

    def forward(self, x: torch.Tensor) -> tuple[torch.Tensor, torch.Tensor]:
        h = self.trunk(self.features(x))
        return self.tens(h), self.units(h)
