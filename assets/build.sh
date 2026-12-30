#!/usr/bin/env bash
# Regenera el arte ASCII a partir de los SVG. Pisa los retoques hechos a mano en esos archivos.
set -euo pipefail
cd "$(dirname "$0")/.."
convert() { cargo run --quiet -p ascii-convert -- "assets/svg/$1.svg" "assets/ascii/$2.txt" "$3" "$4"; }
# Los mismos tamaños están en `night!`, en game/src/night.rs.
for cols in $(seq 80 10 240); do
  rows=$((cols * 225 / 1000))
  convert night_scene "night_scene_$cols" "$cols" "$rows"
  for pose in night_man night_man_back night_man_door; do
    convert "$pose" "${pose}_$cols" "$cols" "$rows"
  done
done
convert street street_80 80 20
convert street street_120 120 30
convert street street_160 160 40
