"""Reads ffcc_probe's renders (linear Rec. 2020), measures the real neutrals of each scene under every balance, and
lays the before / after board."""
import sys, os, json, numpy as np
from PIL import Image, ImageDraw, ImageFont

REC2020_TO_XYZ = np.array([[0.636958, 0.144617, 0.168881], [0.262700, 0.677998, 0.059302], [0.000000, 0.028073, 1.060985]])
XYZ_TO_SRGB = np.array([[3.2404542, -1.5371385, -0.4985314], [-0.9692660, 1.8760108, 0.0415560], [0.0556434, -0.2040259, 1.0572252]])
D65 = np.array([0.95047, 1.0, 1.08883])


def load(path):
    with open(path, "rb") as f:
        w, h = map(int, f.readline().split())
        a = np.frombuffer(f.read(), "<f4")
    return a.reshape(h, w, -1)


def srgb(lin):
    x = np.clip(lin @ (XYZ_TO_SRGB @ REC2020_TO_XYZ).T, 0, 1)
    return np.where(x <= 0.0031308, 12.92 * x, 1.055 * x ** (1 / 2.4) - 0.055)


def lab(rgb2020):
    xyz = rgb2020 @ REC2020_TO_XYZ.T / D65
    f = np.where(xyz > (6 / 29) ** 3, np.cbrt(xyz), xyz / (3 * (6 / 29) ** 2) + 4 / 29)
    return np.stack([116 * f[..., 1] - 16, 500 * (f[..., 0] - f[..., 1]), 200 * (f[..., 1] - f[..., 2])], -1)


def patch_stats(img, box):
    """Mean of a neutral patch, box in fractions (x0, y0, x1, y1) of the frame: its a*, b*, chroma and angle to grey."""
    h, w, _ = img.shape
    x0, y0, x1, y1 = box
    p = img[int(y0 * h):int(y1 * h), int(x0 * w):int(x1 * w), :3].reshape(-1, 3)
    p = p[(p.max(axis=1) < 1.0) & (p.min(axis=1) > 0)]
    m = p.mean(axis=0)
    L, a, b = lab(m)
    cos = m.sum() / (np.sqrt(3) * np.linalg.norm(m))
    return dict(L=float(L), a=float(a), b=float(b), C=float(np.hypot(a, b)), angle=float(np.degrees(np.arccos(min(cos, 1.0)))))


def board(out_path, rows, labels, folder, width=420, boxes=None):
    font = ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial.ttf", 15)
    big = ImageFont.truetype("/System/Library/Fonts/Supplemental/Arial Bold.ttf", 22)
    tiles = []
    for name, caption in rows:
        line = []
        for key, label in labels:
            p = os.path.join(folder, f"{name}-{key}.f32")
            if not os.path.exists(p):
                line.append(None)
                continue
            im = Image.fromarray((srgb(load(p)[..., :3]) * 255 + 0.5).astype(np.uint8))
            im = im.resize((width, int(im.height * width / im.width)), Image.LANCZOS)
            if boxes and name in boxes:
                d = ImageDraw.Draw(im)
                for b in boxes[name]:
                    d.rectangle([b[0] * im.width, b[1] * im.height, b[2] * im.width, b[3] * im.height], outline=(255, 0, 255), width=2)
            line.append((im, f"{name} · {label}", caption.get(key, "") if caption else ""))
        tiles.append(line)
    gap, head = 10, 44
    rh = max(t[0].height for line in tiles for t in line if t) + head
    W = len(labels) * (width + gap) + gap
    H = 44 + len(tiles) * (rh + gap)
    sheet = Image.new("RGB", (W, H), (18, 18, 18))
    d = ImageDraw.Draw(sheet)
    d.text((gap, 10), "Balance automatique : FFCC contre l'auto actuelle (inversion pure, sans papier)", fill=(235, 235, 235), font=big)
    for r, line in enumerate(tiles):
        for c, t in enumerate(line):
            if t is None:
                continue
            x, y = gap + c * (width + gap), 44 + r * (rh + gap)
            d.text((x, y + 4), t[1], fill=(220, 220, 220), font=font)
            d.text((x, y + 22), t[2], fill=(170, 170, 170), font=font)
            sheet.paste(t[0], (x, y + head))
    sheet.save(out_path, quality=90)


if __name__ == "__main__":
    folder, spec_path = sys.argv[1], sys.argv[2]
    spec = json.load(open(spec_path))
    summary = json.load(open(os.path.join(folder, "summary.json")))
    res = {}
    for name, boxes in spec["neutrals"].items():
        res[name] = {}
        for key in ("none", "own", "auto", "auto50", "ffcc"):
            p = os.path.join(folder, f"{name}-{key}.f32")
            if os.path.exists(p):
                img = load(p)
                res[name][key] = [patch_stats(img, b) for b in boxes]
    json.dump(res, open(os.path.join(folder, "neutrals.json"), "w"), indent=1)
    for name, by in res.items():
        print(name)
        for key, st in by.items():
            print(f"  {key:<7}", "  ".join(f"a {s['a']:+5.1f} b {s['b']:+5.1f} C {s['C']:4.1f} ({s['angle']:.1f}°)" for s in st))
