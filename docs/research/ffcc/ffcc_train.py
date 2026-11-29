"""FFCC (Barron and Tsai 2017) trained in numpy: P = softmax(B + sum_c N_c (*) F_c) on the torus, cross-entropy
against the true light splatted on the grid, smoothness and L2 on F and B, Adam on the full batch."""
import sys, os, json, struct, numpy as np
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import ffcc_features as ff

N = ff.N


def target(Y):
    T = np.zeros((len(Y), N, N))
    for i, (u, v) in enumerate(Y):
        T[i] = ff.splat(np.array([u]), np.array([v]), np.array([1.0]))
    return T


def lap(A):
    """Circular discrete Laplacian on the last two axes: the gradient of the squared differences, halved."""
    return 4 * A - np.roll(A, 1, -1) - np.roll(A, -1, -1) - np.roll(A, 1, -2) - np.roll(A, -1, -2)


def softmax(Z):
    Z = Z - Z.max(axis=(-1, -2), keepdims=True)
    E = np.exp(Z)
    return E / E.sum(axis=(-1, -2), keepdims=True)


def scores(Xh, F, B):
    Fh = np.fft.fft2(F).astype(np.complex64)
    return B + np.real(np.fft.ifft2((Xh * Fh[None]).sum(axis=1)))


def mean_uv(P):
    """The light: each axis's circular mean of P's marginal, back onto the grid's log chroma."""
    th = 2 * np.pi * np.arange(N) / N
    pu, pv = P.sum(axis=-1), P.sum(axis=-2)
    mu = np.arctan2(pu @ np.sin(th), pu @ np.cos(th)) % (2 * np.pi)
    mv = np.arctan2(pv @ np.sin(th), pv @ np.cos(th)) % (2 * np.pi)
    return np.stack([ff.U0 + mu / (2 * np.pi) * N * ff.BIN, ff.V0 + mv / (2 * np.pi) * N * ff.BIN], -1)


def unwrap(uv, ref):
    """The alias of each estimate nearest the reference's, the torus's period being its span."""
    span = N * ff.BIN
    return uv - span * np.round((uv - ref) / span)


def rgb(uv):
    r = np.stack([np.exp(-uv[..., 0]), np.ones(uv.shape[:-1]), np.exp(-uv[..., 1])], -1)
    return r / np.linalg.norm(r, axis=-1, keepdims=True)


def angular(a, b):
    a = a / np.linalg.norm(a, axis=-1, keepdims=True)
    b = b / np.linalg.norm(b, axis=-1, keepdims=True)
    return np.degrees(np.arccos(np.clip((a * b).sum(-1), -1, 1)))


def stats(e):
    e = np.sort(e)
    q1, q2, q3 = np.percentile(e, [25, 50, 75])
    return dict(mean=e.mean(), median=q2, trimean=(q1 + 2 * q2 + q3) / 4, best25=e[: len(e) // 4].mean(), worst25=e[-len(e) // 4:].mean())


def train(X, Y, lam_f, lam_b, l2, iters=800, lr=0.05, channels=2):
    Xh = np.fft.fft2(X[:, :channels]).astype(np.complex64)
    T = target(Y)
    F = np.zeros((channels, N, N))
    B = np.zeros((N, N))
    m = [np.zeros_like(F), np.zeros_like(B)]
    s = [np.zeros_like(F), np.zeros_like(B)]
    n = len(X)
    for k in range(1, iters + 1):
        Z = scores(Xh, F, B)
        P = softmax(Z)
        G = (P - T) / n
        Gh = np.fft.fft2(G)
        gF = np.real(np.fft.ifft2((np.conj(Xh) * Gh[:, None]).sum(axis=0))) + 2 * lam_f * lap(F) + 2 * l2 * F
        gB = G.sum(axis=0) + 2 * lam_b * lap(B) + 2 * l2 * B
        for j, (p, g) in enumerate(((F, gF), (B, gB))):
            m[j] = 0.9 * m[j] + 0.1 * g
            s[j] = 0.999 * s[j] + 0.001 * g * g
            p -= lr * (m[j] / (1 - 0.9 ** k)) / (np.sqrt(s[j] / (1 - 0.999 ** k)) + 1e-8)
    return F, B


def predict(X, F, B):
    Xh = np.fft.fft2(X[:, : F.shape[0]])
    return mean_uv(softmax(scores(Xh, F, B)))


def save(path, F, B):
    with open(path, "wb") as f:
        f.write(b"FFC2")
        f.write(struct.pack("<IIffff", N, F.shape[0], ff.BIN, ff.U0, ff.V0, ff.DARK))
        # Rec. 2020 to the model's own space, the camera it learned on.
        f.write(np.linalg.inv(ff.CAM_TO_2020).astype("<f4").tobytes())
        f.write(F.astype("<f4").tobytes())
        f.write(B.astype("<f4").tobytes())


if __name__ == "__main__":
    work = sys.argv[1]
    tr, te = np.load(os.path.join(work, "cam_train.npz")), np.load(os.path.join(work, "cam_test.npz"))
    span = N * ff.BIN
    inside = lambda Y: np.isfinite(Y).all(1) & (Y[:, 0] > ff.U0) & (Y[:, 0] < ff.U0 + span) & (Y[:, 1] > ff.V0) & (Y[:, 1] < ff.V0 + span)
    keep = inside(tr["Y"])
    X, Y = tr["X"][keep], tr["Y"][keep]
    kt = inside(te["Y"])
    print("train", len(X), "dropped", int((~keep).sum()), "test", int(kt.sum()), "dropped", int((~kt).sum()), flush=True)
    rng = np.random.default_rng(0)
    idx = rng.permutation(len(X))
    cut = int(len(X) * 0.85)
    a, b = idx[:cut], idx[cut:]
    best = None
    grid = [(1e-3, 1e-2, 1e-5), (1e-3, 1e-3, 1e-5), (1e-4, 1e-2, 1e-5)]
    for lf, lb, l2 in grid:
        F, B = train(X[a], Y[a], lf, lb, l2, iters=400)
        e = angular(rgb(unwrap(predict(X[b], F, B), Y[b])), rgb(Y[b]))
        print(f"lam_f {lf:g} lam_b {lb:g} l2 {l2:g}: mean {e.mean():.3f} median {np.median(e):.3f}", flush=True)
        if best is None or e.mean() < best[0]:
            best = (e.mean(), lf, lb, l2)
    _, lf, lb, l2 = best
    F, B = train(X, Y, lf, lb, l2)
    save(os.path.join(work, "ffcc_cam.bin"), F, B)
    F1, B1 = train(X, Y, lf, lb, l2, channels=1)
    Yt, Xt = te["Y"][kt], te["X"][kt]
    res = {"chosen": dict(lam_f=lf, lam_b=lb, l2=l2)}
    res["ffcc"] = stats(angular(rgb(unwrap(predict(Xt, F, B), Yt)), rgb(Yt)))
    res["ffcc_pixels_only"] = stats(angular(rgb(unwrap(predict(Xt, F1, B1), Yt)), rgb(Yt)))
    base = te["base"][kt]
    for k, name in enumerate(("grey_world", "shades_of_grey_p6", "white_patch")):
        res[name] = stats(angular(base[:, k], rgb(Yt)))
    print(json.dumps(res, indent=1, default=float))
    json.dump(res, open(os.path.join(work, "cam_results.json"), "w"), indent=1, default=float)
