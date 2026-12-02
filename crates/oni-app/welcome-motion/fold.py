#!/usr/bin/env python3
"""`fold.py <frames> <out stem> [frames a second] [a passing frame's quality]`: a film's frames in the app's format
(`app/help/reels.rs`), identical ones merged and held longer, each a WebP, end to end, with a list of holds and bytes."""
import io
import pathlib
import sys

from PIL import Image, ImageChops

frames, stem = pathlib.Path(sys.argv[1]), sys.argv[2]
FPS = float(sys.argv[3]) if len(sys.argv) > 3 else 25
PASSING = int(sys.argv[4]) if len(sys.argv) > 4 else 65
kept, holds = [], []
for f in sorted(frames.glob('[0-9]*.png')):
    im = Image.open(f).convert('RGB')
    if kept and ImageChops.difference(im, kept[-1]).getbbox() is None:
        holds[-1] += 1 / FPS
    else:
        kept.append(im)
        holds.append(1 / FPS)
blobs = []
for im, hold in zip(kept, holds):
    out = io.BytesIO()
    im.save(out, 'WEBP', quality=82 if hold >= 0.3 else PASSING, method=6)
    blobs.append(out.getvalue())
w, h = kept[0].size
pathlib.Path(stem + '.webps').write_bytes(b''.join(blobs))
pathlib.Path(stem + '.txt').write_text(f"{w} {h}\n" + "".join(f"{x:.3f} {len(b)}\n" for x, b in zip(holds, blobs)))
total = sum(len(b) for b in blobs)
print(f"{pathlib.Path(stem).name}: {len(kept)} frames kept, {sum(holds):.2f} s, {total / 1e6:.2f} MB", file=sys.stderr)
