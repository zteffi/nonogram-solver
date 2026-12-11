#!/usr/bin/env bash
# Exports every fixture photo that has a clues file into dataset/.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --release -p nonogram-cli
for photo in fixtures/photos/*.jpg; do
  name=$(basename "$photo" .jpg)
  clues=fixtures/clues/$name.txt
  if [[ ! -f $clues ]]; then
    echo "skipping $name: no clues file"
    continue
  fi
  target/release/nonogram export-crops "$photo" "$clues" --out dataset
done
