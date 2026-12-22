#!/usr/bin/env bash
set -eu
cargo build --release --locked
for view in rear side front; do
    target/release/driftroads3d "--match-$view"
    cp target/preview.ppm "target/fastback-$view.ppm"
done
magick concepts/06-fastback-tuner.png target/fastback-rear.ppm \
    \( target/fastback-side.ppm target/fastback-front.ppm +append \) \
    -append -quality 95 target/fastback-comparison.jpg
