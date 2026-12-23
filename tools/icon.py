#!/usr/bin/env python3
"""从站标原图（tools/brand/coin-source.png：白底上一枚银币）做出站点的各个图标；标签页用线条版。

    python3 tools/icon.py

银币从白底里抠出来（从四边往里灌，连着边的近白色才算底，币面上的亮处不会被当成底），
按银币的外接方框裁成正方形，再缩成各个尺寸：
  web/icon.svg                浏览器标签页：币上的四段圆弧与山脊画成线条，深浅两色跟着系统走
  web/favicon.ico             同一个线条图，16、32、48 三层，给不认 svg 的浏览器；一种颜色，深浅底上都看得清
  web/icon-180.png            iPhone 主屏，白底（iOS 不认透明）
  web/icon-192.png、512.png   安卓主屏与应用清单，透明底
  web/icon-maskable-512.png   应用清单的可裁形状，白底，银币缩在安全区里
  tools/brand/coin-1024.png   大图，透明底（对外用图），不放进站点
  tools/brand/avatar-1024.png 线条图，深绿底（Telegram 机器人头像），不放进站点；图形居中留边，裁成圆形也完整
不写任何元数据。
"""
import math
import os
from PIL import Image, ImageChops, ImageDraw, ImageFilter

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


def size(n):
    return square.resize((n, n), Image.LANCZOS)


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


# 线条版：32 见方的格子，圆心 (16,16)。弧的起止是角度，自右起顺时针；山脊从左右两个缺口穿出去
R, STROKE = 13.4, 2.6
ARCS = [(28, 77), (103, 152), (193, 257), (283, 347)]
RIDGE = [(2.6, 18.2), (10.6, 15), (16, 8.6), (21.4, 15), (29.4, 18.2)]
LIGHT, DARK, BOTH = '#2c6a53', '#a5d3bf', '#4a9176'


def on_circle(a):
    return 16 + R * math.cos(math.radians(a)), 16 + R * math.sin(math.radians(a))


def line_svg():
    pt = lambda p: '%g %g' % (round(p[0], 2), round(p[1], 2))
    d = ''.join(f'M{pt(on_circle(a))}A{R} {R} 0 0 1 {pt(on_circle(b))}' for a, b in ARCS) + 'M' + 'L'.join(pt(p) for p in RIDGE)
    return ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32">'
            f'<style>path{{fill:none;stroke:{LIGHT};stroke-width:{STROKE};stroke-linecap:round;stroke-linejoin:round}}@media (prefers-color-scheme:dark){{path{{stroke:{DARK}}}}}</style>'
            f'<path d="{d}"/></svg>\n')


def line_mask(n, k=16, scale=1.0):
    """线条图的遮罩：先放大 k 倍画，再缩下来。scale 是图形占画面的比例，居中"""
    f = n * k * scale / 32
    o = n * k * (1 - scale) / 2
    mask = Image.new('L', (n * k, n * k), 0)
    dr = ImageDraw.Draw(mask)
    dots = [[on_circle(a + (b - a) * i / 60) for i in range(61)] for a, b in ARCS] + [RIDGE]
    for run in dots:
        dr.line([(o + x * f, o + y * f) for x, y in run], fill=255, width=round(STROKE * f))
        for x, y in run:
            q = STROKE * f / 2
            dr.ellipse((o + x * f - q, o + y * f - q, o + x * f + q, o + y * f + q), fill=255)
    return mask.resize((n, n), Image.BOX)


def line_png(n):
    im = Image.new('RGBA', (n, n), BOTH)
    im.putalpha(line_mask(n))
    return im


def avatar(n=1024):
    shade = Image.linear_gradient('L').resize((n, n), Image.BICUBIC)
    ground = Image.composite(Image.new('RGB', (n, n), '#1b382d'), Image.new('RGB', (n, n), '#2b5545'), shade)
    return Image.composite(Image.new('RGB', (n, n), '#dff0e7'), ground, line_mask(n, k=4, scale=0.69))


with open(os.path.join(WEB, 'icon.svg'), 'w', encoding='utf-8') as fh:
    fh.write(line_svg())
line = {n: line_png(n) for n in (16, 32, 48)}
ico = os.path.join(WEB, 'favicon.ico')
line[48].save(ico, sizes=[(16, 16), (32, 32), (48, 48)], append_images=[line[16], line[32]])
print('favicon.ico', os.path.getsize(ico), 'bytes')
save(on_white(size(180)), 'icon-180.png', colors=256)
save(size(192), 'icon-192.png', colors=256)
save(size(512), 'icon-512.png', colors=256)
save(on_white(size(512), scale=0.78), 'icon-maskable-512.png', colors=256)
save(size(1024), 'coin-1024.png', root=os.path.join(HERE, 'brand'))
save(avatar(), 'avatar-1024.png', root=os.path.join(HERE, 'brand'))
