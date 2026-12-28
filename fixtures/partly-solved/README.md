# Partly solved photos

Photos of booklet puzzles partly solved in pen, for Plan 5 (`docs/superpowers/plans/2026-12-15-plan-5-partly-solved-pages.md`). All were taken on a Pixel 9a, except puzzle 3. GPS is stripped and the orientation tag is kept.

A photo's clues and solution are in `fixtures/clues/`, under the puzzle's name without the letter suffix. For example, `booklet-puzzle-31-c.jpg` uses `booklet-puzzle-31.txt`. Letters follow the order the photos were taken in, so a later letter is a later stage of the same puzzle.

| File | Puzzle | Grid | What's on the page | Wrong cells |
|---|---|---|---|---|
| `booklet-puzzle-03.jpg` | Booklet 3 | 20×15 | Black pen: a 14-cell fill along a row that touches the right frame, several column fills, a few dots. Puzzle 4 shows below | None reported |
| `booklet-puzzle-25.jpg` | Booklet 25 | 20×20 | Solved in black marker, with large streaked fills and small dots. Puzzle 24 is cut off at the top. Sent from the app, which couldn't read it | None |
| `booklet-puzzle-31.jpg` | Booklet 31 | 20×30 | Blue pen, hatched: the bottom four rows mostly filled, scattered short fills, dots down the first column | (27,18), (27,19), (27,20), (29,17), (29,18), (29,19) |
| `booklet-puzzle-31-b.jpg` | Booklet 31 | 20×30 | The same page as `booklet-puzzle-31.jpg`, from a slightly different angle, with a pen tip beside the grid | (27,18), (27,19), (27,20), (29,17), (29,18), (29,19) |
| `booklet-puzzle-31-c.jpg` | Booklet 31 | 20×30 | About half filled | (27,18), (27,19), (27,20), (29,17), (29,18), (29,19) |
| `booklet-puzzle-31-d.jpg` | Booklet 31 | 20×30 | The same page as `booklet-puzzle-31-c.jpg`, a little further on and wider: puzzle 32 is cut off at the right edge | (5,10), (5,11), (27,18), (27,19), (27,20), (29,17), (29,18), (29,19) |
| `booklet-puzzle-32.jpg` | Booklet 32 | 25×35 | Almost nothing filled: one row fill and one column fill | None visible yet |
| `booklet-puzzle-32-b.jpg` | Booklet 32 | 25×35 | A few fills | None visible yet |
| `booklet-puzzle-32-c.jpg` | Booklet 32 | 25×35 | More fills and a column of dots | None visible yet |
| `booklet-puzzle-32-d.jpg` | Booklet 32 | 25×35 | Large hatched fills on the left and right | (5,3), (7,4), (8,5), (9,5), (10,6), (11,6), (12,7) |
| `booklet-puzzle-32-e.jpg` | Booklet 32 | 25×35 | A little further on | (5,3), (7,4), (8,5), (9,5), (10,6), (11,6), (12,7) |
| `booklet-puzzle-32-f.jpg` | Booklet 32 | 25×35 | Wider: puzzle 31, partly solved, is cut off at the left edge, and a pen lies beside the page | (5,3), (7,4), (8,5), (9,5), (10,6), (11,6), (12,7); dotted: (21,3) |
| `booklet-puzzle-32-g.jpg` | Booklet 32 | 25×35 | About half filled | (5,3), (7,4), (8,5), (9,5), (10,6), (11,6), (12,7), (27,11); dotted: (21,3), (27,6) |
| `booklet-puzzle-36.jpg` | Booklet 36 | 20×20 | Blue pen: a few fills and a column of dots. Another puzzle is cut off at the top | None reported |

Wrong cells are the owner's mistakes, as (row, column), 1-based from the grid's top-left: cells filled where the solution leaves them empty, and, marked "dotted", cells dotted where the solution fills them. The owner reported that puzzles 31 and 32 have some, without knowing which cells; Plan 5's Task 7 located them as marks that disagree with the solution, each confirmed in a zoomed crop of the photo. The owner checked the list on 2026-12-16 and agrees with it. A mistake stays on the page, so it appears in every later photo of that puzzle. Plan 6's corrections are tested against them.

Each photo that detection finds has a marks file beside it, `<name>.marks.txt`: one line per grid row, `#` filled, `x` dotted or crossed, `.` blank, as the pen left the paper, mistakes included. `booklet-puzzle-31.jpg`, `booklet-puzzle-31-b.jpg`, `booklet-puzzle-31-c.jpg` and `booklet-puzzle-32-g.jpg` have no marks file until detection finds them.

`fixtures/photos/booklet-puzzle-36.jpg` is the same puzzle 36, photographed blank.
