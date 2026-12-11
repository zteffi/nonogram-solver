# Clue reader accuracy

Date: 2026-12-11

Training settings: 50 epochs, seed 0, batch size 64, Adam lr 1e-3, 20 synthesized two-digit patches per number per epoch, augmentation as in `train.py`.

Folds: leave-one-photo-out. Each fixture photo is held out in turn; a fresh model is trained (glyph bank included) on the other photos only and read on the held-out photo. A cell is correct when the read number equals the label (`-` for an empty cell). A number is a non-empty cell. A read is flagged when its confidence is below the threshold.

## Per held-out photo

| photo | cells correct | numbers correct | misreads |
|---|---|---|---|
| booklet-puzzle-01 | 220/220 | 143/143 | 0 |
| booklet-puzzle-05 | 409/410 | 271/272 | 1 |
| booklet-puzzle-14 | 450/450 | 297/297 | 0 |
| booklet-puzzle-31 | 340/340 | 179/179 | 0 |
| booklet-puzzle-32 | 239/240 | 146/147 | 1 |
| gray-booklet-puzzle-18 | 632/645 | 387/400 | 13 |
| magazine-puzzle-09 | 220/220 | 107/107 | 0 |
| magazine-puzzle-31 | 165/165 | 106/106 | 0 |
| all | 2675/2690 | 1636/1651 | 15 |

## Per true number

| number | count | correct |
|---|---|---|
| - | 1039 | 1039 |
| 1 | 420 | 415 |
| 2 | 408 | 407 |
| 3 | 297 | 296 |
| 4 | 161 | 159 |
| 5 | 108 | 108 |
| 6 | 58 | 57 |
| 7 | 65 | 65 |
| 8 | 32 | 30 |
| 9 | 31 | 30 |
| 10 | 17 | 17 |
| 11 | 8 | 8 |
| 12 | 7 | 7 |
| 13 | 12 | 12 |
| 14 | 5 | 5 |
| 15 | 4 | 4 |
| 16 | 8 | 7 |
| 17 | 2 | 2 |
| 18 | 4 | 3 |
| 19 | 1 | 1 |
| 22 | 1 | 1 |
| 24 | 2 | 2 |

## Misreads

| photo | patch | true | read | confidence |
|---|---|---|---|---|
| booklet-puzzle-05 | row-32-3.png | 1 | 4 | 0.699 |
| booklet-puzzle-32 | column-03-2.png | 16 | 10 | 0.539 |
| gray-booklet-puzzle-18 | column-25-10.png | 8 | 6 | 0.441 |
| gray-booklet-puzzle-18 | column-27-7.png | 18 | 16 | 0.672 |
| gray-booklet-puzzle-18 | column-27-8.png | 2 | 5 | 0.999 |
| gray-booklet-puzzle-18 | column-28-10.png | 1 | 15 | 0.692 |
| gray-booklet-puzzle-18 | column-28-4.png | 9 | 6 | 0.984 |
| gray-booklet-puzzle-18 | column-28-5.png | 1 | - | 0.693 |
| gray-booklet-puzzle-18 | column-28-6.png | 8 | 6 | 0.675 |
| gray-booklet-puzzle-18 | column-28-7.png | 4 | 5 | 0.737 |
| gray-booklet-puzzle-18 | column-28-8.png | 1 | 9 | 0.772 |
| gray-booklet-puzzle-18 | column-28-9.png | 3 | 5 | 0.693 |
| gray-booklet-puzzle-18 | column-29-10.png | 1 | 5 | 0.555 |
| gray-booklet-puzzle-18 | column-29-8.png | 6 | 2 | 0.745 |
| gray-booklet-puzzle-18 | column-29-9.png | 4 | 11 | 0.677 |

## Thresholds

| threshold | misreads flagged | correct reads flagged |
|---|---|---|
| 0.5 | 1/15 | 0/2675 |
| 0.7 | 10/15 | 8/2675 |
| 0.8 | 13/15 | 11/2675 |
| 0.9 | 13/15 | 17/2675 |
| 0.95 | 13/15 | 26/2675 |
| 0.99 | 14/15 | 57/2675 |

## Recommended threshold

0.99
