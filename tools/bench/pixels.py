"""Find the coloured pixels of a region of a bench capture.

The bench takes the pictures of the game: this tool reads them and
prints where a colour is, so a click can be placed on the real thing
instead of on a number from an old run.
"""
import argparse
from pathlib import Path
from PIL import Image

parser = argparse.ArgumentParser()
parser.add_argument("image", type=Path)
parser.add_argument("--x0", type=int, default=0)
parser.add_argument("--y0", type=int, default=0)
parser.add_argument("--x1", type=int, default=0)
parser.add_argument("--y1", type=int, default=0)
parser.add_argument("--rgb", default="56,252,136", help="the colour to look for")
parser.add_argument("--tolerance", type=int, default=14)
args = parser.parse_args()

picture = Image.open(args.image).convert("RGB")
width, height = picture.size
x1 = args.x1 or width
y1 = args.y1 or height
wanted = tuple(int(part) for part in args.rgb.split(","))

spots = []
for y in range(max(0, args.y0), min(height, y1)):
    for x in range(max(0, args.x0), min(width, x1)):
        pixel = picture.getpixel((x, y))
        if all(abs(pixel[i] - wanted[i]) <= args.tolerance for i in range(3)):
            spots.append((x, y))

print(f"{args.image.name} {width}x{height} colour {wanted} tolerance {args.tolerance}: {len(spots)} pixels")
if spots:
    xs = [spot[0] for spot in spots]
    ys = [spot[1] for spot in spots]
    print(f"box x {min(xs)}..{max(xs)} y {min(ys)}..{max(ys)} centre ({(min(xs)+max(xs))//2}, {(min(ys)+max(ys))//2})")
    groups = {}
    for x, y in spots:
        groups.setdefault(y, []).append(x)
    for y in sorted(groups):
        row = groups[y]
        print(f"  row y={y}: x {min(row)}..{max(row)} ({len(row)} px)")
