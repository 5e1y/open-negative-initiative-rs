import sys, numpy as np
from PyQt6.QtGui import QImage
def read(path):
    im = QImage(path)
    assert not im.isNull(), path
    im = im.convertToFormat(QImage.Format.Format_RGBA64)
    w, h = im.width(), im.height()
    ptr = im.constBits(); ptr.setsize(im.sizeInBytes())
    a = np.frombuffer(ptr, np.uint16).reshape(h, im.bytesPerLine() // 2)[:, : w * 4].reshape(h, w, 4)
    return a[..., :3].astype(np.float32)
if __name__ == "__main__":
    a = read(sys.argv[1]); print(a.shape, a.min(axis=(0,1)), a.max(axis=(0,1)), np.percentile(a, [1, 50, 99]))
    from PIL import Image; im = Image.open(sys.argv[1]); print(im.mode, np.asarray(im).dtype, np.asarray(im).max())
