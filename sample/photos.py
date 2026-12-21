"""把挑好的图库照片裁成商品图：每张原图出 3:4 的封面与一张近景；同一商品有多张原图时各出一张封面。
运行：python3 sample/photos.py <原图目录>   原图目录里有 full/*.jpg 与 meta.json(出处与许可)。
图片取自 Wikimedia Commons 与 Openverse，只用公有领域、CC0、CC BY 与 CC BY-SA；出处写进 data/photos.json。"""
import json, os, sys
from PIL import Image

ROOT = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), 'web')
# 取景中心(横, 纵，0 至 1)与近景放大倍数；没写的取正中、1.6 倍
FOCUS = {'i01': (.42, .5, 1.5), 'i10': (.7, .5, 1.5), 'i24': (.45, .5, 1.5), 'i13': (.55, .5, 1.5)}


def crop34(im, fx=.5, fy=.5, zoom=1.0):
    w, h = im.size
    cw = min(w, h * 3 / 4) / zoom
    ch = cw * 4 / 3
    x = min(max(fx * w - cw / 2, 0), w - cw)
    y = min(max(fy * h - ch / 2, 0), h - ch)
    return im.crop((round(x), round(y), round(x + cw), round(y + ch))).resize((750, 1000), Image.LANCZOS)


def main(src):
    meta = json.load(open(os.path.join(src, 'meta.json')))
    out_dir = os.path.join(ROOT, 'img')
    os.makedirs(out_dir, exist_ok=True)
    for f in os.listdir(out_dir):
        if f.endswith(('.svg', '.jpg')): os.remove(os.path.join(out_dir, f))
    photos = {}
    for iid, lst in sorted(meta.items()):
        fx, fy, z = FOCUS.get(iid, (.5, .5, 1.6))
        shots = []
        for m in lst:
            im = Image.open(os.path.join(src, m['file'])).convert('RGB')
            shots.append(crop34(im, fx, fy))
            if len(lst) == 1: shots.append(crop34(im, fx, fy, z))
        for n, im in enumerate(shots):
            im.save(os.path.join(out_dir, f'{iid}-{n + 1}.jpg'), quality=82, optimize=True, progressive=True)
        photos[iid] = [{'title': m['title'], 'license': m['license'], 'artist': m['artist'], 'page': m['page'], 'via': m['src']} for m in lst]
    json.dump({'format': 'akhuzan.market.photos/0', 'note': 'Sample item photos from public-domain, CC0, CC BY and CC BY-SA libraries; cropped to 3:4. 样张商品图取自公有领域、CC0、CC BY 与 CC BY-SA 图库，裁成 3:4。', 'items': photos},
              open(os.path.join(ROOT, 'data', 'photos.json'), 'w', encoding='utf-8'), ensure_ascii=False, indent=1)
    print(len(photos), 'items')


if __name__ == '__main__':
    main(sys.argv[1])
