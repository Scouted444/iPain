# Draws the icons of the demos.
import sys
from PIL import Image, ImageDraw
n, k = 180, 4
def save(im, name): im.resize((n, n), Image.LANCZOS).convert("RGB").save(f"{sys.argv[1]}/{name}.png")
im = Image.new("RGB", (n * k, n * k), (38, 38, 47)); d = ImageDraw.Draw(im); P = lambda *p: [(x * k, y * k) for x, y in p]
d.polygon(P((90, 28), (144, 58), (90, 88), (36, 58)), fill=(236, 128, 94)); d.polygon(P((36, 58), (90, 88), (90, 152), (36, 122)), fill=(110, 52, 34)); d.polygon(P((144, 58), (90, 88), (90, 152), (144, 122)), fill=(186, 92, 66)); d.line(P((36, 58), (90, 88), (144, 58)), fill=(250, 222, 60), width=5 * k); d.line(P((90, 88), (90, 152)), fill=(250, 222, 60), width=5 * k); save(im, "cubes")
im = Image.new("RGB", (n * k, n * k), (225, 223, 216)); d = ImageDraw.Draw(im)
for y, x, c in ((52, 118, (43, 95, 168)), (90, 62, (54, 107, 50)), (128, 96, (190, 84, 48))):
    d.rounded_rectangle((28 * k, (y - 4) * k, 152 * k, (y + 4) * k), 4 * k, fill=(178, 174, 165)); d.rounded_rectangle((28 * k, (y - 4) * k, x * k, (y + 4) * k), 4 * k, fill=c); d.ellipse(((x - 14) * k, (y - 14) * k, (x + 14) * k, (y + 14) * k), fill=(255, 255, 255), outline=(150, 146, 138), width=k)
save(im, "controls")
im = Image.new("RGB", (n * k, n * k), (12, 14, 22)); d = ImageDraw.Draw(im)
import math
for i in range(420):
    a = i * 0.31; r = 8 + i * 0.17; s = 1.0 + i % 3 * 0.7; x, y = 90 + math.cos(a) * r + math.sin(i * 1.7) * 6, 90 + math.sin(a) * r * 0.8 + math.cos(i * 2.3) * 6; m = i / 420
    d.ellipse(((x - s) * k, (y - s) * k, (x + s) * k, (y + s) * k), fill=(int(250 - 200 * m), int(170 - 60 * m), int(80 + 130 * m)))
save(im, "swarm")
im = Image.new("RGB", (n * k, n * k), (237, 227, 204)); d = ImageDraw.Draw(im)
for i in range(9):
    x, y = i % 3 * 50 + 21, i // 3 * 50 + 21; s = (0, 5, 2, 6, 1, 4, 3, 0, 5)[i]
    d.rounded_rectangle(((x + s) * k, (y + s) * k, (x + 38 - s) * k, (y + 38 - s) * k), 5 * k, fill=((216, 95, 63), (240, 168, 74), (106, 179, 107), (60, 128, 160))[(i * 7 + i // 3) % 4])
save(im, "tiles")
