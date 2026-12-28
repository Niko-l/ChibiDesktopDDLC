"""Готує спрайти: python make_assets.py <папка з картинками> <папка assets>
Потрібні: pillow numpy scipy opencv-python-headless"""
import sys, os
import numpy as np, cv2
from PIL import Image
from scipy import ndimage as nd

SRC, OUT = sys.argv[1], sys.argv[2]
# ім'я, файл спокою, ряд і колонка пози стрибка в holst.png
CH = [("sayori", "dsitwa1t78ga1.png", 0, 0), ("natsuki", "adtkvkxxms811.png", 1, 1),
      ("yuri", "92l0fozyyxa11.png", 2, 2), ("monika", "136lhknu78ga1.png", 3, 0)]
W, H, AX, FOOT = 340, 340, 170, 330   # полотно, центр і рівень ніг

def load(n): return np.asarray(Image.open(os.path.join(SRC, n)).convert("RGBA")).astype(np.float32) / 255
def premul(a): b = a.copy(); b[..., :3] *= b[..., 3:]; return b
def over(top, bot): return top + bot * (1 - top[..., 3:])

holst = load("holst.png")
lab, n = nd.label(holst[..., 3] > 0.5, structure=np.ones((3, 3)))
objs = [(i + 1, s) for i, s in enumerate(nd.find_objects(lab)) if (s[0].stop - s[0].start) > 150]
assert len(objs) == 16, len(objs)
objs.sort(key=lambda o: o[1][0].start + o[1][0].stop)
grid = [sorted(objs[r*4:r*4+4], key=lambda o: o[1][1].start) for r in range(4)]

sheet = np.ones((H * 2, W * 4, 3), np.float32) * [0.45, 0.6, 0.5]
for k, (name, f, r, c) in enumerate(CH):
    idx, s = grid[r][c]
    near = nd.binary_dilation(lab == idx, iterations=5) & ((lab == idx) | (lab == 0))
    j = holst.copy(); j[..., 3] *= near
    P = 60
    y0, y1, x0, x1 = s[0].start, s[0].stop, s[1].start, s[1].stop
    j = np.pad(premul(j), ((P, P), (P, P), (0, 0)))[y0:y1 + 2*P, x0:x1 + 2*P]
    idle = premul(load(f))
    ys, xs = np.nonzero(idle[..., 3] > 0.5)
    idle = idle[ys.min():ys.max()+1, xs.min():xs.max()+1]
    best = None
    def score(h):
        w = round(idle.shape[1] * h / idle.shape[0])
        t = cv2.resize(idle, (w, h), interpolation=cv2.INTER_AREA)
        top = t[:int(h * 0.36)]
        m = np.repeat((top[..., 3:] > 0.98).astype(np.float32), 3, 2)
        res = cv2.matchTemplate(j[..., :3].astype(np.float32), top[..., :3].astype(np.float32), cv2.TM_SQDIFF, mask=m)
        v, _, loc, _ = cv2.minMaxLoc(res)
        return v / m.sum(), h, loc, t
    for h in range(200, 311, 2):
        q = score(h)
        if best is None or q[0] < best[0]: best = q
    err, h, (ox, oy), t = best
    # контур наліпки й тінь
    big = np.zeros_like(j); hh = max(j.shape[0], oy + t.shape[0] + 30); ww = max(j.shape[1], ox + t.shape[1] + 30)
    big = np.zeros((hh, ww, 4), np.float32); big[oy:oy+t.shape[0], ox:ox+t.shape[1]] = t
    d = nd.distance_transform_edt(big[..., 3] < 0.5)
    ol = np.clip(9.5 - d, 0, 1)
    sh = nd.gaussian_filter(nd.shift(ol, (2, 2), order=1), 1.5) * 0.35
    white = np.repeat(ol[..., None], 4, 2); shadow = np.dstack([sh*0, sh*0, sh*0, sh])
    idle_out = over(big, over(white, shadow))
    foot = np.nonzero((ol > 0.5).any(1))[0].max() + 1
    cols = np.nonzero((ol > 0.5).any(0))[0]; cx = (cols.min() + cols.max()) // 2
    jj = np.zeros((hh, ww, 4), np.float32); jj[:j.shape[0], :j.shape[1]] = j
    print(name, "масштаб h=%d похибка=%.4f зріст=%d" % (h, err, foot - np.nonzero((ol > .5).any(1))[0].min()))
    for q, (kind, im) in enumerate((("idle", idle_out), ("jump", jj))):
        cv = np.zeros((H, W, 4), np.float32)
        for yy in range(hh):
            Y = yy - foot + FOOT
            if 0 <= Y < H:
                a = max(0, cx - AX); b = min(ww, cx - AX + W)
                cv[Y, a - cx + AX:b - cx + AX] = im[yy, a:b]
        lost = im[..., 3].sum() - cv[..., 3].sum()
        if lost > 1: print("  обрізано", kind, lost)
        al = cv[..., 3:]; st = np.where(al > 0, cv / np.maximum(al, 1e-6), 0); st[..., 3:] = al
        Image.fromarray((np.clip(st, 0, 1) * 255 + .5).astype(np.uint8), "RGBA").save(os.path.join(OUT, f"{name}_{kind}.png"), optimize=True)
        sheet[q*H:(q+1)*H, k*W:(k+1)*W] = cv[..., :3] + sheet[q*H:(q+1)*H, k*W:(k+1)*W] * (1 - al)
        if name == "sayori" and kind == "idle":
            head = Image.fromarray((np.clip(st, 0, 1) * 255 + .5).astype(np.uint8), "RGBA")
            a = head.crop((60, 40, 280, 260))
            a.resize((32, 32), Image.LANCZOS).save(os.path.join(OUT, "tray.png"))
            a.resize((256, 256), Image.LANCZOS).save(os.path.join(OUT, "app.ico"), sizes=[(16,16),(32,32),(48,48),(256,256)])
if len(sys.argv) > 3: Image.fromarray((np.clip(sheet, 0, 1) * 255).astype(np.uint8)).save(sys.argv[3])