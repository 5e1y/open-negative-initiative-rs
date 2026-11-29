"""FFCC features on SimpleCube++ (CC BY 4.0, Ershov et al. 2020): each image's two log-chroma histograms
(pixels, local absolute deviation) in linear Rec. 2020, and its ground-truth light in the same space."""
import csv, sys, os, numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from png16 import read

N = 64
BIN = 3.2 / N          # the histogram's span in log chroma
U0, V0 = -0.60, -0.80  # first bin centres: u = ln(g/r), v = ln(g/b), in the camera's own space
BLACK = 2048.0
SATURATED = 14000.0     # raw value past which a channel is taken as clipped
DARK = 0.01             # a pixel's channels must all exceed this share of the frame's 99th-percentile brightest channel

# Canon EOS 550D, XYZ (D65) to camera, LibRaw's adobe_coeff table.
CAM_XYZ = np.array([6941, -1164, -857, -3825, 11597, 2534, -416, 1540, 6039], float).reshape(3, 3) / 10000
XYZ_TO_2020 = np.array([[1.7166512, -0.3556708, -0.2533663], [-0.6666844, 1.6164812, 0.0157685], [0.0176399, -0.0427706, 0.9421031]])
CAM_TO_2020 = XYZ_TO_2020 @ np.linalg.inv(CAM_XYZ)
# A D65 white seen by the camera lands on equal Rec. 2020 channels.
D65 = np.array([0.95047, 1.0, 1.08883])
_w = CAM_TO_2020 @ (CAM_XYZ @ D65)
CAM_TO_2020 /= _w[:, None]


def splat(u, v, w):
    """Bilinear, wrapped histogram of (u, v) weighted by w, summing to 1."""
    h = np.zeros((N, N))
    if len(u) == 0:
        return h
    fu, fv = (u - U0) / BIN, (v - V0) / BIN
    iu, iv = np.floor(fu).astype(int), np.floor(fv).astype(int)
    du, dv = fu - iu, fv - iv
    for a, wa in ((0, 1 - du), (1, du)):
        for b, wb in ((0, 1 - dv), (1, dv)):
            np.add.at(h, ((iu + a) % N, (iv + b) % N), w * wa * wb)
    s = h.sum()
    return h / s if s > 0 else h


def features(rgb, valid):
    """The two histograms of a linear frame: its pixels and their local absolute deviation over the 3 x 3 around."""
    top = np.percentile(rgb[valid].max(axis=1), 99) if valid.any() else 1.0
    ok = valid & (rgb.min(axis=2) > DARK * top)
    hs = []
    p = rgb[ok]
    hs.append(splat(np.log(p[:, 1] / p[:, 0]), np.log(p[:, 1] / p[:, 2]), np.ones(len(p))))
    H, W, _ = rgb.shape
    dev = np.zeros((H - 2, W - 2, 3))
    allv = ok[1:-1, 1:-1].copy()
    for dy in (-1, 0, 1):
        for dx in (-1, 0, 1):
            if dy == 0 and dx == 0:
                continue
            dev += np.abs(rgb[1:-1, 1:-1] - rgb[1 + dy:H - 1 + dy, 1 + dx:W - 1 + dx])
            allv &= ok[1 + dy:H - 1 + dy, 1 + dx:W - 1 + dx]
    dev /= 8
    etop = np.percentile(dev[allv].max(axis=1), 99) if allv.any() else 1.0
    allv &= dev.min(axis=2) > DARK * etop
    e = dev[allv]
    hs.append(splat(np.log(e[:, 1] / e[:, 0]), np.log(e[:, 1] / e[:, 2]), np.ones(len(e))))
    return np.stack(hs)


def light_uv(rgb):
    return np.log(rgb[1] / rgb[0]), np.log(rgb[1] / rgb[2])


def cube(split, root):
    rows = list(csv.DictReader(open(os.path.join(root, split, "gt.csv"))))
    X, Y, names, raws = [], [], [], []
    for r in rows:
        raw = read(os.path.join(root, split, "PNG", r["image"] + ".png"))
        valid = (raw.max(axis=2) < SATURATED) & (raw.min(axis=2) > 0)
        cam = np.clip(raw - BLACK, 0, None)
        rgb = cam
        valid &= rgb.min(axis=2) > 0
        X.append(features(rgb, valid))
        L = np.array([float(r["mean_r"]), float(r["mean_g"]), float(r["mean_b"])])
        Y.append(light_uv(L))
        names.append(r["image"])
        # The grey-world family's inputs: each channel's sum of p-th powers over the valid pixels.
        p = rgb[valid]
        raws.append([np.mean(p, axis=0), np.mean(p.astype(np.float64) ** 6, axis=0) ** (1 / 6), p.max(axis=0)])
    return np.array(X, np.float32), np.array(Y), names, np.array(raws)


if __name__ == "__main__":
    root, out = sys.argv[1], sys.argv[2]
    for split in ("train", "test"):
        X, Y, names, base = cube(split, root)
        np.savez_compressed(os.path.join(out, f"cam_{split}.npz"), X=X, Y=Y, names=np.array(names), base=base)
        print(split, X.shape, "u", np.percentile(Y[:, 0], [0, 1, 50, 99, 100]).round(3), "v", np.percentile(Y[:, 1], [0, 1, 50, 99, 100]).round(3))
