#!/usr/bin/env python3
"""从站标原图（tools/brand/coin-source.png：白底上一枚银币）做出站点的各个图标。

    python3 tools/icon.py

银币从白底里抠出来（从四边往里灌，连着边的近白色才算底，币面上的亮处不会被当成底），
按银币的外接方框裁成正方形，再缩成各个尺寸：
  web/favicon.ico             16、32、48 三层，浏览器标签页
  web/icon-32.png             标签页（png 形式）
  web/icon-180.png            iPhone 主屏，白底（iOS 不认透明）
  web/icon-192.png、512.png   安卓主屏与应用清单，透明底
  web/icon-maskable-512.png   应用清单的可裁形状，白底，银币缩在安全区里
  tools/brand/coin-1024.png   大图，透明底（Telegram 头像、对外用图），不放进站点
小尺寸先缩后略加锐化，缩到 16 像素时山与缺口仍看得出来。不写任何元数据。
"""
import os
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageEnhance

HERE = os.path.dirname(os.path.abspath(__file__))
WEB = os.path.join(HERE, '..', 'web')
src = Image.open(os.path.join(HERE, 'brand', 'coin-source.png')).convert('RGB')
src.info = {}

# 底：连着四边的近白色像素
w, h = src.size
near_white = src.convert('L').point(lambda v: 255 if v >= 240 else 0)
seed = near_white.copy()
for xy in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)]:
    ImageDraw.floodfill(seed, xy, 128, thresh=0)
bg = seed.point(lambda v: 255 if v == 128 else 0)
alpha = ImageChops.invert(bg).filter(ImageFilter.GaussianBlur(1.2))
coin = src.copy()
coin.putalpha(alpha)
box = alpha.point(lambda v: 255 if v > 32 else 0).getbbox()
x0, y0, x1, y1 = box
side = max(x1 - x0, y1 - y0)
cx, cy = (x0 + x1) // 2, (y0 + y1) // 2
pad = side * 2 // 100
half = side // 2 + pad
square = coin.crop((cx - half, cy - half, cx + half, cy + half))


def size(n, sharpen=False):
    im = square.resize((n, n), Image.LANCZOS)
    if sharpen:
        rgb = ImageEnhance.Contrast(im.convert('RGB')).enhance(1.25).filter(ImageFilter.UnsharpMask(radius=1, percent=90, threshold=0))
        rgb.putalpha(im.getchannel('A'))
        im = rgb
    return im


def on_white(im, scale=1.0):
    n = im.size[0]
    base = Image.new('RGBA', (n, n), (255, 255, 255, 255))
    inner = im.resize((round(n * scale), round(n * scale)), Image.LANCZOS) if scale != 1.0 else im
    off = (n - inner.size[0]) // 2
    base.alpha_composite(inner, (off, off))
    return base.convert('RGB')


def save(im, name, colors=None, root=WEB):
    path = os.path.join(root, name)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    if colors:  # 照片质感的银币按 256 色存，体积小一个数量级，看不出差别
        im = im.quantize(colors=colors, method=Image.Quantize.FASTOCTREE) if im.mode == 'RGBA' else im.quantize(colors=colors)
    im.info = {}
    im.save(path, optimize=True)
    print(name, im.size, os.path.getsize(path), 'bytes')


small = {n: size(n, sharpen=True) for n in (16, 32, 48)}
ico = os.path.join(WEB, 'favicon.ico')
small[48].save(ico, sizes=[(16, 16), (32, 32), (48, 48)], append_images=[small[16], small[32]])
print('favicon.ico', os.path.getsize(ico), 'bytes')
save(small[32], 'icon-32.png')
save(on_white(size(180, sharpen=False)), 'icon-180.png', colors=256)
save(size(192), 'icon-192.png', colors=256)
save(size(512), 'icon-512.png', colors=256)
save(on_white(size(512), scale=0.78), 'icon-maskable-512.png', colors=256)
save(size(1024), 'coin-1024.png', root=os.path.join(HERE, 'brand'))
