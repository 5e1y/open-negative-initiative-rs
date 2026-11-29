"""A local vision model, through Ollama, asked two ways on each zero-filter render: the Temperature and Tint it would
set, and the box of something neutral in the scene (the key then greys that box)."""
import sys, os, json, time, base64, io, re, urllib.request, numpy as np
from PIL import Image
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from oni_eval import load, srgb

HOST = "http://127.0.0.1:11535"
W, H = 812, 532

DIRECT = ("This photo comes from a scanned film negative and may have a colour cast. Estimate the white-balance correction "
          "that makes neutral objects (white, grey) look neutral. Reply with JSON only: {\"temperature\": t, \"tint\": n}, "
          "t from -2 to 2 (positive makes the photo warmer and more yellow, negative cooler and more blue), "
          "n from -1.5 to 1.5 (positive makes it more magenta, negative more green). 0 means no change.")
GROUND = ("Find one object in this photo that is white or neutral grey in reality, such as white paint, white paper, a white wall, "
          "grey asphalt or concrete, or a white ball. Reply with JSON only: {\"label\": name, \"bbox_2d\": [x1, y1, x2, y2]} "
          f"in pixel coordinates of this {W} x {H} image.")


def ask(model, prompt, jpeg):
    body = json.dumps({"model": model, "prompt": prompt, "images": [jpeg], "stream": False, "format": "json",
                       "options": {"temperature": 0, "seed": 1, "num_ctx": 4096}}).encode()
    t = time.time()
    with urllib.request.urlopen(urllib.request.Request(HOST + "/api/generate", body, {"Content-Type": "application/json"}), timeout=600) as r:
        out = json.loads(r.read())
    return out.get("response", ""), time.time() - t, out


def jpeg_of(path):
    im = Image.fromarray((srgb(load(path)[..., :3]) * 255 + 0.5).astype(np.uint8)).resize((W, H), Image.LANCZOS)
    b = io.BytesIO()
    im.save(b, "JPEG", quality=92)
    return base64.b64encode(b.getvalue()).decode()


if __name__ == "__main__":
    folder, model, names = sys.argv[1], sys.argv[2], sys.argv[3:]
    tag = re.sub(r"[^a-z0-9]+", "", model.lower())
    results, direct_lines, box_lines = {}, [], []
    for name in names:
        jpeg = jpeg_of(os.path.join(folder, f"{name}-none.f32"))
        d, td, _ = ask(model, DIRECT, jpeg)
        g, tg, raw = ask(model, GROUND, jpeg)
        results[name] = dict(direct=d, direct_s=td, ground=g, ground_s=tg, load_s=raw.get("load_duration", 0) / 1e9,
                             prompt_s=raw.get("prompt_eval_duration", 0) / 1e9, eval_s=raw.get("eval_duration", 0) / 1e9)
        print(name, f"{td:.1f}s", d.strip()[:120], "|", f"{tg:.1f}s", g.strip()[:160], flush=True)
        try:
            j = json.loads(d)
            direct_lines.append(f"{name} {float(j['temperature'])} {float(j['tint'])}")
        except Exception:
            pass
        try:
            j = json.loads(g)
            b = j["bbox_2d"]
            box_lines.append(f"{name} {b[0] / W:.4f} {b[1] / H:.4f} {b[2] / W:.4f} {b[3] / H:.4f}")
        except Exception:
            pass
    json.dump(results, open(os.path.join(folder, f"vlm-{tag}.json"), "w"), indent=1)
    open(os.path.join(folder, f"vlm-{tag}-direct.txt"), "w").write("\n".join(direct_lines) + "\n")
    open(os.path.join(folder, f"vlm-{tag}-boxes.txt"), "w").write("\n".join(box_lines) + "\n")
