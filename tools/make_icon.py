"""Створює assets/app.ico і assets/tray.png: голова Нацукі зі сніговою шапкою. Потрібен Pillow."""
import os, math
from PIL import Image, ImageDraw
A = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets")
im = Image.open(os.path.join(A, "natsuki_idle.png")).convert("RGBA").crop((50, 50, 290, 290)).resize((960, 960), Image.LANCZOS)
d = ImageDraw.Draw(im)
def cap(grow, col):
    pts = [(x, 250 - 170 * math.sin(math.pi * (x - 180) / 600) ** 0.6 - grow) for x in range(180, 781, 6)]
    low = [(x, 285 + 28 * math.sin(x / 42) + grow) for x in range(780, 179, -6)]
    d.polygon(pts + low, fill=col)
    for x, y in ((180, 262), (780, 262)): d.ellipse((x - 34 - grow, y - 34 - grow, x + 34 + grow, y + 34 + grow), fill=col)
cap(16, (120, 160, 228, 255)); cap(0, (250, 252, 255, 255))
for x, y, r in ((90, 120, 34), (880, 90, 42), (900, 760, 36), (70, 800, 44)):
    d.ellipse((x-r-12, y-r-12, x+r+12, y+r+12), fill=(120, 160, 228, 255)); d.ellipse((x-r, y-r, x+r, y+r), fill="white")
im.resize((32, 32), Image.LANCZOS).save(os.path.join(A, "tray.png"))
im.resize((256, 256), Image.LANCZOS).save(os.path.join(A, "app.ico"), sizes=[(16,16),(32,32),(48,48),(256,256)])
