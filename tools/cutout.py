"""Cut the character out of the reference sheet with a clean (de-fringed) alpha.
usage: python3 tools/cutout.py <sheet.png> <out_full.png>
"""
import sys
import numpy as np
from PIL import Image
from scipy import ndimage as ndi

src, out = sys.argv[1], sys.argv[2]
im = Image.open(src).convert("RGB").crop((60, 0, 575, 1254))
a = np.array(im).astype(int)
r, g, b = a[..., 0], a[..., 1], a[..., 2]
bg = (r > 236) & (g > 236) & (b > 236)
lav = (b > r + 7) & (b > g + 7) & (r > 165)
cand = ~(bg | lav)
lab, n = ndi.label(cand)
k = 1 + int(np.argmax(ndi.sum(cand, lab, range(1, n + 1))))
m0 = lab == k
filled = ndi.binary_fill_holes(m0)
# Enclosed holes are either artwork highlights (socks, hoodie) or background seen
# between strands of hair. Keep a hole transparent when it is mostly ringed by dark hair.
lum = 0.3 * r + 0.59 * g + 0.11 * b
hl, hn = ndi.label(filled & ~m0)
m = m0.copy()
for i in range(1, hn + 1):
    hole = hl == i
    ring = ndi.binary_dilation(hole, iterations=3) & ~hole & m0
    if ring.sum() == 0 or hole.sum() < 4:
        m |= hole
        continue
    dark = (lum[ring] < 120).mean()
    if dark < 0.45:
        m |= hole
m = ndi.binary_opening(m, iterations=1)
# Remove the light halo: shrink the mask one pixel and re-colour the rim from inside.
inner = ndi.binary_erosion(m, iterations=2)
idx = ndi.distance_transform_edt(~inner, return_distances=False, return_indices=True)
col = a.astype(np.uint8)[idx[0], idx[1]]
alpha = ndi.gaussian_filter(ndi.binary_erosion(m, iterations=1).astype(float), 0.7)
alpha = np.clip((alpha - 0.15) / 0.7, 0, 1)
rgba = np.dstack([col, (alpha * 255).astype(np.uint8)])
img = Image.fromarray(rgba, "RGBA")
bbox = img.getchannel("A").point(lambda v: 255 if v > 20 else 0).getbbox()
img = img.crop(bbox)
h = 900
w = round(img.width * h / img.height)
img = img.convert("RGBa").resize((w, h), Image.LANCZOS).convert("RGBA")
img.save(out)
print(img.size)
