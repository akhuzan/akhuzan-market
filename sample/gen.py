"""生成样张用的示例目录 data/catalog.json 与样张订单 data/orders.json。商品图先由 sample/photos.py 裁好。

全部是示例数据。链上字段(交易哈希、条款哈希、地址)由字符串推出，形状与真数据相同，
在链上查不到。图片哈希是真算的：img/ 里每个文件的 SHA-256；图片出处与许可在 data/photos.json。
卖家撰写的文字(商品名称、说明、退款档位的情形、分期名称、店铺简介)按卖家自己写了中英两版处理；
品类是店面的固定枚举，由店面翻译。
"""
import shutil
import datetime, hashlib, json, os

HERE = os.path.dirname(os.path.abspath(__file__))
PHOTOS = os.path.join(HERE, 'photos')        # 裁好的样张照片 <商品号>-<序号>.jpg 与出处 sources.json
OUT = os.path.join(HERE, 'data')             # 生成的数据目录：服务器以样张模式把它当 data_dir
PUBLIC = os.path.join(OUT, 'public')
IMG = os.path.join(OUT, 'img')


def h(s, n=64):
    return '0x' + hashlib.sha256(s.encode()).hexdigest()[:n]


def addr(s):
    return '0x' + hashlib.sha256(('addr:' + s).encode()).hexdigest()[:40]


# ---------- 商品图 ----------
# 照片放在 sample/photos/<商品号>-<序号>.jpg。照服务器的做法出三份：原字节 <sha256>.jpg，宽 480 与 960 的 WebP(不放大)。
def item_imgs(iid):
    from PIL import Image
    out = []
    for n in range(1, 10):
        fn = os.path.join(PHOTOS, f'{iid}-{n}.jpg')
        if not os.path.exists(fn): break
        data = open(fn, 'rb').read()
        sha = hashlib.sha256(data).hexdigest()
        im = Image.open(fn).convert('RGB')
        dst = os.path.join(IMG, sha + '.jpg')
        if not os.path.exists(dst): open(dst, 'wb').write(data)
        for w in (480, 960):
            v = os.path.join(IMG, f'{sha}-{w}.webp')
            if not os.path.exists(v):
                c = im if im.width <= w else im.resize((w, round(im.height * w / im.width)), Image.LANCZOS)
                c.save(v, 'WEBP', quality=78, method=5)
        out.append({'sha256': sha, 'name': f'img-{n}.jpg', 'w': im.width, 'h': im.height})
    return out


# ---------- 卖家、中间人 ----------
SELLERS = [
    {'id': 'xiaolin', 'since': '2026-09', 'deposit': 1200, 'completed': 46, 'links': [{'kind': 'X', 'handle': '@xiaolin_dg'}, {'kind': 'GitHub', 'handle': '@xiaolin'}],
     'w': {'zh': {'name': '小林数码', 'city': '上海', 'bio': '国行数码与二手相机，收货当天发顺丰。'},
           'en': {'name': 'Xiaolin Digital', 'city': 'Shanghai', 'bio': 'Mainland-market electronics and used cameras, shipped by SF Express the day they arrive.'}}},
    {'id': 'chashi', 'since': '2026-10', 'deposit': 400, 'completed': 31, 'links': [{'kind': 'X', 'handle': '@chashi_wuyi'}],
     'w': {'zh': {'name': '茶事', 'city': '福建 武夷山', 'bio': '自家茶园的岩茶，另代购景德镇的白瓷与山里的干货。'},
           'en': {'name': 'Chashi Tea', 'city': 'Wuyishan, Fujian', 'bio': 'Rock tea from our own garden, plus Jingdezhen porcelain and dried goods from the hills.'}}},
    {'id': 'ali', 'since': '2026-11', 'deposit': 300, 'completed': 12, 'links': [],
     'w': {'zh': {'name': '阿梨的店', 'city': '杭州', 'bio': '国货彩妆、护肤、丝巾与帆布包，替你挑颜色。'},
           'en': {'name': "Ali's Shop", 'city': 'Hangzhou', 'bio': 'Chinese cosmetics, skincare, silk scarves and canvas bags. I pick the colours with you.'}}},
    {'id': 'yiye', 'since': '2026-10', 'deposit': 250, 'completed': 18, 'links': [{'kind': 'X', 'handle': '@yiye_books'}],
     'w': {'zh': {'name': '一页书房', 'city': '北京', 'bio': '新书与绝版书代购，藏书票可以按你的图定制。'},
           'en': {'name': 'Yiye Books', 'city': 'Beijing', 'bio': 'New and out-of-print books, and bookplates made from your own drawing.'}}},
    {'id': 'beichen', 'since': '2026-09', 'deposit': 900, 'completed': 7, 'links': [{'kind': 'GitHub', 'handle': '@beichen-studio'}, {'kind': 'X', 'handle': '@beichen_design'}],
     'w': {'zh': {'name': '北辰工作室', 'city': '成都', 'bio': '网站、品牌与插画，按期交付，每期验收后再开下一期。'},
           'en': {'name': 'Beichen Studio', 'city': 'Chengdu', 'bio': 'Websites, branding and illustration, delivered in phases; each phase opens after the last one is accepted.'}}},
    {'id': 'muwu', 'since': '2026-11', 'deposit': 350, 'completed': 9, 'links': [{'kind': 'X', 'handle': '@muwu_xm'}],
     'w': {'zh': {'name': '木屋杂货', 'city': '厦门', 'bio': '杯碗、漆器与香薰，都是自己用过才上架。'},
           'en': {'name': 'Muwu Goods', 'city': 'Xiamen', 'bio': 'Cups, lacquerware and candles. Everything here I have used myself first.'}}},
    {'id': 'qiao', 'since': '2026-10', 'deposit': 500, 'completed': 15, 'links': [{'kind': 'X', 'handle': '@qiaoqiao_gz'}],
     'w': {'zh': {'name': '乔乔鞋包', 'city': '广州', 'bio': '国产鞋服与配饰，尺码不确定可以先问。'},
           'en': {'name': 'Qiaoqiao Shoes & Bags', 'city': 'Guangzhou', 'bio': 'Chinese-made shoes, clothing and accessories. Ask about sizing before you order.'}}},
]
REFERRERS = [
    {'id': 'r1', 'w': {'zh': {'name': '中间人 甲'}, 'en': {'name': 'Referrer A'}}, 'bps': 2000, 'until': '2027-12-31', 'clientDays': 365},
    {'id': 'r2', 'w': {'zh': {'name': '中间人 乙'}, 'en': {'name': 'Referrer B'}}, 'bps': 1500, 'until': '2027-06-30', 'clientDays': 180},
]
SELLER_REF = {'xiaolin': 'r1', 'chashi': 'r1', 'beichen': 'r2', 'qiao': 'r2'}

# 两级分类：店面的固定枚举，由店面翻译。icon 指 app.js 里的分类图标。
CATEGORIES = [
    {'id': 'electronics', 'zh': '手机数码', 'en': 'Phones and electronics', 'icon': 'c_electronics', 'subs': [
        {'id': 'phones', 'zh': '手机平板与配件', 'en': 'Phones, tablets and accessories'}, {'id': 'computers', 'zh': '电脑与配件', 'en': 'Computers and accessories'},
        {'id': 'audio', 'zh': '耳机音频', 'en': 'Audio'}, {'id': 'camera', 'zh': '相机影像', 'en': 'Cameras'},
        {'id': 'wearables', 'zh': '智能穿戴', 'en': 'Wearables'}, {'id': 'gaming', 'zh': '游戏机', 'en': 'Game consoles'}]},
    {'id': 'home', 'zh': '家电家居', 'en': 'Home and appliances', 'icon': 'c_home', 'subs': [
        {'id': 'appliances', 'zh': '小家电', 'en': 'Small appliances'}, {'id': 'smarthome', 'zh': '智能家居', 'en': 'Smart home'},
        {'id': 'tableware', 'zh': '厨具餐具', 'en': 'Kitchen and tableware'}, {'id': 'daily', 'zh': '家纺日用', 'en': 'Household goods'},
        {'id': 'lighting', 'zh': '灯具', 'en': 'Lighting'}]},
    {'id': 'food', 'zh': '食品', 'en': 'Food', 'icon': 'c_food', 'subs': [
        {'id': 'snacks', 'zh': '零食', 'en': 'Snacks'}, {'id': 'tea', 'zh': '茶叶', 'en': 'Tea'}, {'id': 'drinks', 'zh': '咖啡冲饮', 'en': 'Coffee and drinks'},
        {'id': 'pantry', 'zh': '粮油干货', 'en': 'Pantry staples'}, {'id': 'produce', 'zh': '土特产', 'en': 'Local produce'}]},
    {'id': 'beauty', 'zh': '美妆个护', 'en': 'Beauty', 'icon': 'c_beauty', 'subs': [
        {'id': 'skincare', 'zh': '护肤', 'en': 'Skincare'}, {'id': 'makeup', 'zh': '彩妆', 'en': 'Makeup'}, {'id': 'perfume', 'zh': '香水', 'en': 'Perfume'},
        {'id': 'care', 'zh': '个护', 'en': 'Personal care'}]},
    {'id': 'apparel', 'zh': '服饰鞋包', 'en': 'Clothing and bags', 'icon': 'c_apparel', 'subs': [
        {'id': 'clothing', 'zh': '服装', 'en': 'Clothing'}, {'id': 'shoes', 'zh': '鞋', 'en': 'Shoes'},
        {'id': 'bags', 'zh': '包袋', 'en': 'Bags'}, {'id': 'accessories', 'zh': '配饰', 'en': 'Accessories'}]},
    {'id': 'outdoor', 'zh': '运动户外', 'en': 'Sports and outdoors', 'icon': 'c_outdoor', 'subs': [
        {'id': 'gear', 'zh': '户外装备', 'en': 'Outdoor gear'}, {'id': 'fitness', 'zh': '运动器材', 'en': 'Sports equipment'}, {'id': 'cycling', 'zh': '骑行', 'en': 'Cycling'}]},
    {'id': 'books', 'zh': '图书文创', 'en': 'Books and hobbies', 'icon': 'c_books', 'subs': [
        {'id': 'book', 'zh': '图书', 'en': 'Books'}, {'id': 'stationery', 'zh': '文具', 'en': 'Stationery'}, {'id': 'toys', 'zh': '潮玩手办', 'en': 'Toys and figures'}]},
    {'id': 'digital', 'zh': '数字商品', 'en': 'Digital goods', 'icon': 'c_digital', 'subs': [
        {'id': 'software', 'zh': '软件与工具', 'en': 'Software and tools'}, {'id': 'templates', 'zh': '模板与素材', 'en': 'Templates and assets'},
        {'id': 'courses', 'zh': '电子书与课程', 'en': 'E-books and courses'}]},
    {'id': 'services', 'zh': '服务', 'en': 'Services', 'icon': 'c_services', 'subs': [
        {'id': 'dev', 'zh': '开发', 'en': 'Development'}, {'id': 'design', 'zh': '设计', 'en': 'Design'}, {'id': 'writing', 'zh': '翻译写作', 'en': 'Translation and writing'},
        {'id': 'consulting', 'zh': '咨询', 'en': 'Consulting'}, {'id': 'handmade', 'zh': '手作定制', 'en': 'Made to order'}, {'id': 'shipping', 'zh': '国际寄送', 'en': 'International shipping'}]},
]

# 代购的来源平台：与 src/consts.rs 的 PLATFORMS 同一张表、同一顺序（先具体后笼统，other 在最后）
PLATFORMS = [
    ('xianyu', '闲鱼', 'Xianyu', ['goofish.com', '2.taobao.com'], False), ('jd', '京东', 'JD.com', ['jd.com', 'jd.hk', '3.cn'], True),
    ('tmall', '天猫', 'Tmall', ['tmall.com', 'tmall.hk'], True), ('taobao', '淘宝', 'Taobao', ['taobao.com', 'tb.cn'], True),
    ('pdd', '拼多多', 'Pinduoduo', ['pinduoduo.com', 'yangkeduo.com'], True), ('douyin', '抖音商城', 'Douyin', ['douyin.com', 'jinritemai.com', 'iesdouyin.com'], True),
    ('kuaishou', '快手小店', 'Kuaishou', ['kuaishou.com', 'kwaixiaodian.com'], True), ('xiaohongshu', '小红书', 'Xiaohongshu', ['xiaohongshu.com', 'xhslink.com'], True),
    ('weidian', '微店', 'Weidian', ['weidian.com', 'koudai.com'], False), ('dewu', '得物', 'Dewu', ['dewu.com', 'poizon.com'], True),
    ('vip', '唯品会', 'Vipshop', ['vip.com'], True), ('suning', '苏宁易购', 'Suning', ['suning.com'], True), ('dangdang', '当当', 'Dangdang', ['dangdang.com'], True),
    ('1688', '1688', '1688', ['1688.com'], True), ('zhuanzhuan', '转转', 'Zhuanzhuan', ['zhuanzhuan.com'], False), ('kongfz', '孔夫子旧书网', 'Kongfz', ['kongfz.com'], False),
    ('other', '其他平台', 'Other', [], False),
]
# 代购来的样张商品：平台、链接（样张，商品号是编的）、平台标价（元）、承诺的凭证
SOURCES = {
    'i01': ('jd', 'https://item.jd.com/100012043978.html', '1749', ['waybill', 'invoice', 'serial']),
    'i02': ('jd', 'https://item.jd.com/100038004375.html', '629', ['waybill', 'invoice']),
    'i24': ('tmall', 'https://detail.tmall.com/item.htm?id=718304450123', '559', ['waybill', 'invoice', 'serial']),
    'i23': ('pdd', 'https://mobile.yangkeduo.com/goods.html?goods_id=512300778421', '189', ['waybill', 'invoice']),
    'i31': ('jd', 'https://item.jd.com/100009077475.html', '159', ['waybill', 'invoice']),
    'i03': ('xianyu', 'https://www.goofish.com/item?id=781204453310', '3400', ['waybill', 'record']),
    'i10': ('kongfz', 'https://book.kongfz.com/417753/6625110498', '209', ['waybill', 'record']),
    'i28': ('weidian', 'https://weidian.com/item.html?itemID=4470129351', '169', ['waybill']),
}

def assurance(src):
    if not src: return 'own'
    if 'invoice' in src[3] or 'serial' in src[3]: return 'verifiable'
    return 'recorded' if 'record' in src[3] else 'sourced'

TIERS_GOODS = [(0, '照商品说明交付', 'Delivered as described'), (30, '轻微瑕疵，不影响使用', 'Minor flaw that does not affect use'),
               (60, '与说明不符，影响使用', 'Differs from the description and affects use'), (100, '未交付，或商品与描述不符', 'Not delivered, or not the item described')]
TIERS_FOOD = [(0, '照商品说明交付', 'Delivered as described'), (50, '包装破损或临近保质期', 'Damaged packaging, or close to expiry'), (100, '未交付，或变质', 'Not delivered, or spoiled')]
TIERS_SERVICE = [(0, '照本期验收标准交付', 'Delivered to this phase’s acceptance criteria'), (50, '本期交付部分达标', 'This phase partly meets the criteria'),
                 (100, '本期未交付', 'This phase not delivered')]

# id, 卖家, 分类/小类, 插图, 价格, 交付天数, 确认天数, 档位, (中文名, 中文说明), (英文名, 英文说明)
ITEMS = [
    ('i01', 'xiaolin', 'electronics/audio', 'headphones', 268, 7, 7, TIERS_GOODS,
     ('降噪耳机 国行全新 未拆封', '国行全新，未拆封，顺丰发出。\n发货前拍外包装六面与购买小票，照片随交付清单一起提交。\n保修在国内由品牌售后负责，海外不保修。'),
     ('Noise-cancelling headphones, new and sealed', 'New mainland-market unit, still sealed, shipped by SF Express.\nBefore shipping I photograph all six sides of the box and the receipt; the photos go into the delivery record.\nWarranty is handled by the brand in mainland China only.')),
    ('i02', 'xiaolin', 'electronics/computers', 'keyboard', 96, 7, 5, TIERS_GOODS,
     ('复古圆键机械键盘 背光 有线', '国产品牌，茶轴，圆形复古键帽，白色背光，有线连接。\n附原装线与拔键器。'),
     ('Retro round-key mechanical keyboard, backlit', 'Chinese brand, brown switches, round typewriter-style keycaps, white backlight, wired.\nComes with the original cable and a keycap puller.')),
    ('i03', 'xiaolin', 'electronics/camera', 'camera', 520, 5, 7, TIERS_GOODS,
     ('二手微单相机 带变焦镜头 快门约八千次', '自用二手，机身与镜头无磕碰。\n交付时附快门次数截图、传感器照片与四面外观照。\n附原装电池一块与充电器。'),
     ('Used mirrorless camera with zoom lens, about 8,000 actuations', 'Personally used; no dents on body or lens.\nDelivery includes a shutter-count screenshot, a sensor photo and four sides of the body.\nWith one original battery and the charger.')),
    ('i04', 'chashi', 'food/tea', 'tea', 58, 6, 5, TIERS_FOOD,
     ('武夷岩茶 肉桂 250 克', '2026 年春茶，中火，铁罐装。\n每罐 250 克，附冲泡说明。'),
     ('Wuyi rock tea, Rougui, 250 g', 'Spring 2026 harvest, medium roast, in a tin.\n250 g per tin, with brewing notes.')),
    ('i05', 'chashi', 'home/tableware', 'teaset', 42, 10, 7, TIERS_GOODS,
     ('手绘花卉瓷茶具 一壶一罐两杯', '景德镇手绘，一壶、一糖罐、两杯两碟。\n泡沫格加纸箱双层包装，运输破损以开箱照片为证。'),
     ('Hand-painted floral porcelain tea set', 'Hand-painted in Jingdezhen: one pot, one sugar bowl, two cups and saucers.\nPacked in a foam insert inside a carton; breakage in transit is shown by unboxing photos.')),
    ('i06', 'chashi', 'food/snacks', 'cookies', 18, 4, 3, TIERS_FOOD,
     ('手工黄油曲奇 铁盒 六种口味', '下单后现烤，铁盒装，保质期十五天。'),
     ('Handmade butter cookies in a tin, six flavours', 'Baked after you order, packed in a tin; keeps for fifteen days.')),
    ('i07', 'ali', 'beauty/makeup', 'lipstick', 35, 6, 5, TIERS_GOODS,
     ('国货口红 三支装 哑光', '三个常用色号，可以换色，下单时在条款私密文字里写明。'),
     ('Chinese matte lipsticks, set of three', 'Three popular shades. To swap shades, write them in the private note of the terms when you order.')),
    ('i08', 'ali', 'apparel/accessories', 'scarf', 62, 8, 7, TIERS_GOODS,
     ('真丝长巾 米白 180 厘米', '桑蚕丝，手工卷边，180 × 70 厘米。'),
     ('Silk long scarf, ivory, 180 cm', 'Mulberry silk, hand-rolled edges, 180 × 70 cm.')),
    ('i09', 'ali', 'apparel/bags', 'tote', 15, 6, 5, TIERS_GOODS,
     ('帆布托特包 加厚 带内袋', '十二安帆布，可装下 14 寸电脑。'),
     ('Heavy canvas tote with inner pocket', '12 oz canvas; fits a 14-inch laptop.')),
    ('i10', 'yiye', 'books/book', 'books', 32, 7, 5, TIERS_GOODS,
     ('经济学经典 精装 五册', '旧书，书脊有使用痕迹，内页干净无笔记。'),
     ('Economics classics, hardcover, five volumes', 'Used; the spines show wear, the pages are clean with no notes.')),
    ('i11', 'yiye', 'books/stationery', 'notebook', 9, 6, 5, TIERS_GOODS,
     ('硬壳笔记本 A5 方格内页', 'A5 大小，192 页，带书签带。'),
     ('Hardcover notebook, A5, grid pages', 'A5, 192 pages, with a ribbon marker.')),
    ('i12', 'yiye', 'services/handmade', 'bookplate', 40, 20, 7, TIERS_GOODS,
     ('藏书票定制 一套二十张', '按你给的图与名字刻版，先出样稿，定稿后印制。'),
     ('Custom bookplates, set of twenty', 'Cut from your drawing and name; you approve a proof before printing.')),
    ('i13', 'beichen', 'services/dev', 'website', 1200, 45, 7, TIERS_SERVICE,
     ('企业官网 设计开发上线 三期交付', '三期：设计稿、开发、上线。\n每期验收后再开下一期，验收标准写在每期的交付说明里。'),
     ('Company website, design to launch in three phases', 'Three phases: design, build, launch.\nEach phase opens after the previous one is accepted; acceptance criteria are in each phase’s delivery notes.')),
    ('i14', 'beichen', 'services/design', 'logo', 450, 21, 7, TIERS_SERVICE,
     ('品牌标志设计 两期交付', '两期：三套方向稿；定稿与源文件。'),
     ('Logo design in two phases', 'Two phases: three directions; final design and source files.')),
    ('i15', 'xiaolin', 'home/lighting', 'lamp', 39, 6, 5, TIERS_GOODS,
     ('护眼台灯 无频闪 可调色温', '国行，带三年保修卡。'),
     ('Flicker-free desk lamp, adjustable colour temperature', 'Mainland-market unit with a three-year warranty card.')),
    ('i16', 'chashi', 'home/daily', 'plant', 22, 5, 3, TIERS_GOODS,
     ('龟背竹 中株', '整株带土发货，包装带保湿，死株以照片为证。'),
     ('Monstera, medium plant', 'Shipped whole with its soil and moisture packing; a dead plant is shown by photos.')),
    ('i17', 'muwu', 'home/tableware', 'mug', 14, 6, 5, TIERS_GOODS,
     ('纯色马克杯 350 毫升 酒红', '高温釉，可进洗碗机与微波炉。'),
     ('Solid-colour mug, 350 ml, wine red', 'High-fired glaze; dishwasher and microwave safe.')),
    ('i18', 'qiao', 'apparel/shoes', 'sneakers', 45, 7, 7, TIERS_GOODS,
     ('帆布鞋 低帮 藏青', '国产老牌，硫化底，35 至 44 码。\n下单时在条款私密文字里写明码数。'),
     ('Low-top canvas sneakers, navy', 'Long-running Chinese brand, vulcanised soles, EU 35 to 44.\nWrite your size in the private note of the terms when you order.')),
    ('i19', 'qiao', 'apparel/accessories', 'watch', 160, 7, 7, TIERS_GOODS,
     ('国产机械手表 小三针 皮表带', '自动上链，蓝宝石镜面，日常防水。\n附保修卡与原装盒。'),
     ('Chinese automatic watch, leather strap', 'Self-winding, sapphire crystal, splash resistant.\nWith warranty card and original box.')),
    ('i20', 'ali', 'beauty/perfume', 'perfume', 48, 6, 5, TIERS_GOODS,
     ('国货香水 50 毫升 木质调', '雪松与白茶，留香约六小时。'),
     ('Chinese eau de parfum, 50 ml, woody', 'Cedar and white tea; lasts about six hours.')),
    ('i21', 'muwu', 'home/daily', 'candle', 16, 5, 5, TIERS_GOODS,
     ('大豆蜡香薰蜡烛 200 克', '无烟棉芯，燃烧约四十小时。'),
     ('Soy wax candle, 200 g', 'Smokeless cotton wick; burns about forty hours.')),
    ('i22', 'chashi', 'food/produce', 'honey', 20, 6, 5, TIERS_FOOD,
     ('武夷山土蜂蜜 500 克', '山里自家养的中蜂，一年只取一次。'),
     ('Wuyishan wild honey, 500 g', 'From our own Chinese honeybees in the hills, harvested once a year.')),
    ('i23', 'xiaolin', 'electronics/phones', 'powerbank', 29, 6, 5, TIERS_GOODS,
     ('充电宝 10000 毫安 快充', '国行，支持双向快充，可带上飞机。'),
     ('10,000 mAh power bank, fast charging', 'Mainland-market unit, two-way fast charging, carry-on safe.')),
    ('i24', 'xiaolin', 'electronics/audio', 'earbuds', 85, 7, 7, TIERS_GOODS,
     ('真无线耳机 主动降噪', '国行全新，未拆封。\n发货前拍外包装与序列号。'),
     ('True wireless earbuds, active noise cancelling', 'New mainland-market unit, still sealed.\nI photograph the box and serial number before shipping.')),
    ('i25', 'qiao', 'apparel/accessories', 'sunglasses', 38, 6, 5, TIERS_GOODS,
     ('圆框偏光太阳镜 玳瑁色', '偏光镜片，附眼镜盒与擦布。'),
     ('Round polarised sunglasses, tortoiseshell', 'Polarised lenses, with case and cloth.')),
    ('i26', 'qiao', 'apparel/clothing', 'tshirt', 19, 6, 5, TIERS_GOODS,
     ('纯棉渐变染 T 恤 宽松版', '240 克重棉，手工渐变染，S 至 XL。\n下单时在条款私密文字里写明尺码。'),
     ('Cotton dip-dyed T-shirt, relaxed fit', '240 gsm cotton, hand dip-dyed, S to XL.\nWrite your size in the private note of the terms when you order.')),
    ('i27', 'ali', 'beauty/skincare', 'skincare', 52, 6, 5, TIERS_GOODS,
     ('国货护肤礼盒 五件套', '洁面、水、乳、面霜与精华小样，专柜正品。'),
     ('Chinese skincare gift set, five pieces', 'Cleanser, toner, lotion, cream and a serum sample, bought at the brand counter.')),
    ('i28', 'yiye', 'books/stationery', 'pens', 26, 6, 5, TIERS_GOODS,
     ('钢笔三支装 细尖', '国产老牌，附一盒墨囊。'),
     ('Fountain pens, set of three, fine nib', 'Long-running Chinese brand, with a box of cartridges.')),
    ('i29', 'beichen', 'services/design', 'canvas', 300, 20, 7, TIERS_SERVICE,
     ('油画定制 一幅 两期交付', '两期：草图；上色定稿与高清扫描。\n原作随第二期寄出。'),
     ('Custom oil painting, one piece, two phases', 'Two phases: sketch; finished painting and a high-resolution scan.\nThe original ships with the second phase.')),
    ('i30', 'muwu', 'home/tableware', 'bowl', 55, 8, 7, TIERS_GOODS,
     ('福州脱胎漆碗 附筷子一双', '手工髹漆，不可进洗碗机。'),
     ('Fuzhou lacquer bowl with chopsticks', 'Hand-lacquered; not dishwasher safe.')),
    ('i31', 'xiaolin', 'electronics/computers', 'mouse', 24, 6, 5, TIERS_GOODS,
     ('无线静音鼠标 双模', '蓝牙与接收器双模，一节五号电池用半年。'),
     ('Silent wireless mouse, dual mode', 'Bluetooth or receiver; one AA battery lasts about six months.')),
    ('i32', 'chashi', 'food/produce', 'mushrooms', 17, 6, 5, TIERS_FOOD,
     ('香菇干 250 克 武夷山', '山里收的段木香菇，晒干后真空包装。'),
     ('Dried shiitake, 250 g, Wuyishan', 'Log-grown shiitake from the hills, sun-dried and vacuum packed.')),
]
PHASES = {
    'i13': [(300, 14, '设计稿', 'Design'), (600, 21, '开发', 'Build'), (300, 10, '上线', 'Launch')],
    'i14': [(200, 10, '三套方向稿', 'Three directions'), (250, 11, '定稿与源文件', 'Final design and source files')],
    'i29': [(100, 8, '草图', 'Sketch'), (200, 12, '定稿与扫描', 'Finished painting and scan')],
}
# 限单：卖家给商品设的单数上限，开满即在各链下架。left 由链上读出。
LIMITS = {'i03': (1, 1), 'i05': (10, 4), 'i06': (30, 12), 'i12': (8, 3), 'i19': (5, 0), 'i11': (20, 0)}
# 卖完后已下架、留在目录里标「无货」的
SOLD_OUT = {'i19'}
# 卖家在卖家区另设的库存：(剩余件数, 设的时候已开案几单)。之后照新开的案递减
STOCK = {'i05': (3, 6), 'i01': (2, 0)}
REVIEWS = {
    'i01': [('东西是真的，小票照片和实物对得上，四天到。', 'Genuine; the receipt photo matched what arrived. Four days.', '100–500', '2026-11', 1)],
    'i03': [('快门次数和截图一致，传感器干净。', 'Shutter count matched the screenshot and the sensor was clean.', '500+', '2026-11', 1),
            ('第二次在这家买了，照片拍得很全。', 'Second purchase here; the photos cover everything.', '500+', '2026-12', 2)],
    'i04': [('茶不错，铁罐有一点凹，卖家主动退了三成。', 'Good tea. The tin was slightly dented and the seller refunded 30% on their own.', '10–100', '2026-12', 1)],
    'i05': [('包装很严实，一个没碎。', 'Packed tightly; nothing broke.', '10–100', '2026-11', 1)],
    'i13': [('第一期设计稿改了两轮，验收后才开的第二期，节奏清楚。', 'Two rounds on the design phase; the build phase opened only after I accepted it. Clear pacing.', '500+', '2026-12', 1)],
    'i18': [('码数和说明一致，鞋底很厚实。', 'True to size, and the soles are solid.', '10–100', '2026-12', 1)],
    'i21': [('味道很淡，适合卧室。', 'A light scent, good for a bedroom.', '10–100', '2026-12', 1)],
    'i24': [('序列号和照片一致，降噪够用。', 'Serial number matched the photo; the noise cancelling does the job.', '10–100', '2026-12', 1)],
    'i30': [('漆面很亮，筷子是同一套的。', 'A deep shine, and the chopsticks match the bowl.', '10–100', '2026-11', 1)],
}
# 交付说明：每件商品一段；分期商品每一期各一段。DESC_FIX 把原来混进商品说明的交付内容挪出去。
# 只上摘要的商品(HASH_ONLY)：交付说明只有 SHA-256 上链，正文由卖家另交，目录里没有正文。
DELIVERY = {
    'i01': ('顺丰发出，提交运单号。\n发货前拍外包装六面与购买小票，照片随交付一并提交。', 'Shipped by SF Express; I submit the tracking number.\nBefore shipping I photograph all six sides of the box and the receipt, and submit the photos with the delivery.'),
    'i02': ('顺丰发出，提交运单号与发货前的通电测试视频。', 'Shipped by SF Express; I submit the tracking number and a power-on test video recorded before shipping.'),
    'i03': ('顺丰保价发出，提交运单号、快门次数截图、传感器照片与四面外观照。', 'Shipped insured by SF Express; I submit the tracking number, a shutter-count screenshot, a sensor photo and photos of all four sides.'),
    'i04': ('邮政发出，提交运单号与封罐照片。', 'Shipped by China Post; I submit the tracking number and a photo of the sealed tin.'),
    'i05': ('泡沫格加纸箱双层包装，提交打包照片与运单号。\n运输破损以开箱照片为证。', 'Packed in a foam insert inside a carton; I submit packing photos and the tracking number.\nBreakage in transit is shown by unboxing photos.'),
    'i06': ('下单后现烤，三天内冷链发出，提交生产日期照片与运单号。', 'Baked after you order and shipped chilled within three days; I submit a photo of the baking date and the tracking number.'),
    'i07': ('需要换色时，下单时在条款私密文字里写明。\n提交色号照片与运单号。', 'To swap shades, write them in the private note of the terms when you order.\nI submit a photo of the shades and the tracking number.'),
    'i08': ('提交实物照片与运单号。', 'I submit photos of the scarf and the tracking number.'),
    'i09': ('提交运单号。', 'I submit the tracking number.'),
    'i10': ('提交五册书脊与版权页照片、运单号。', 'I submit photos of all five spines and copyright pages, and the tracking number.'),
    'i11': ('提交运单号。', 'I submit the tracking number.'),
    'i12': None,
    'i13': ('每期验收后再开下一期。', 'Each phase opens after the previous one is accepted.'),
    'i14': ('每期验收后再开下一期。', 'Each phase opens after the previous one is accepted.'),
    'i15': ('提交运单号。', 'I submit the tracking number.'),
    'i16': ('整株带土发货，包装带保湿；提交打包照片与运单号。\n死株以收货照片为证。', 'Shipped whole with its soil and moisture packing; I submit packing photos and the tracking number.\nA dead plant is shown by photos on arrival.'),
    'i17': ('提交运单号。', 'I submit the tracking number.'),
    'i18': ('下单时在条款私密文字里写明码数。\n提交运单号。', 'Write your size in the private note of the terms when you order.\nI submit the tracking number.'),
    'i19': ('顺丰保价发出，提交表盘与序列号照片、运单号。', 'Shipped insured by SF Express; I submit photos of the dial and serial number, and the tracking number.'),
    'i20': ('提交批号照片与运单号。', 'I submit a photo of the batch number and the tracking number.'),
    'i21': ('提交运单号。', 'I submit the tracking number.'),
    'i22': ('玻璃瓶加泡沫包装，提交运单号。\n破损以开箱照片为证。', 'Glass jar in foam packing; I submit the tracking number.\nBreakage is shown by unboxing photos.'),
    'i23': ('提交运单号。', 'I submit the tracking number.'),
    'i24': ('发货前拍外包装与序列号，提交照片与运单号。', 'Before shipping I photograph the box and serial number, and submit the photos and the tracking number.'),
    'i25': ('提交运单号。', 'I submit the tracking number.'),
    'i26': ('下单时在条款私密文字里写明尺码。\n提交运单号。', 'Write your size in the private note of the terms when you order.\nI submit the tracking number.'),
    'i27': ('提交专柜小票照片与运单号。', 'I submit a photo of the counter receipt and the tracking number.'),
    'i28': ('提交运单号。', 'I submit the tracking number.'),
    'i29': ('每期验收后再开下一期。', 'Each phase opens after the previous one is accepted.'),
    'i30': ('提交打包照片与运单号。', 'I submit packing photos and the tracking number.'),
    'i31': ('提交运单号。', 'I submit the tracking number.'),
    'i32': ('提交运单号。', 'I submit the tracking number.'),
}
HASH_ONLY = {'i12'}
PHASE_NOTES = {
    'i13': [('首页与四个内页的设计稿，含手机版；交设计文件链接。', 'Designs for the home page and four inner pages, including mobile; I deliver a link to the design files.'),
            ('按定稿开发；交代码仓库与测试地址。', 'Built to the approved design; I deliver the code repository and a test URL.'),
            ('部署到买家的服务器与域名；交上线地址与部署说明。', 'Deployed to your server and domain; I deliver the live URL and deployment notes.')],
    'i14': [('三套方向稿；交 PDF。', 'Three directions; I deliver a PDF.'),
            ('定稿；交 AI、SVG、PNG 源文件与一页使用规范。', 'Final design; I deliver AI, SVG and PNG source files and a one-page usage guide.')],
    'i29': [('草图；交草图照片，买家确认构图。', 'Sketch; I deliver a photo of the sketch for you to approve the composition.'),
            ('定稿；交成品高清扫描，原作装箱寄出并提交运单号。', 'Finished painting; I deliver a high-resolution scan, ship the original and submit the tracking number.')],
}
DESC_FIX = {
    'i01': ('国行全新，未拆封。\n保修在国内由品牌售后负责，海外不保修。', 'New mainland-market unit, still sealed.\nWarranty is handled by the brand in mainland China only.'),
    'i03': ('自用二手，机身与镜头无磕碰。\n附原装电池一块与充电器。', 'Personally used; no dents on body or lens.\nWith one original battery and the charger.'),
    'i05': ('景德镇手绘，一壶、一糖罐、两杯两碟。', 'Hand-painted in Jingdezhen: one pot, one sugar bowl, two cups and saucers.'),
    'i06': ('铁盒装，六种口味，保质期十五天。', 'In a tin, six flavours; keeps for fifteen days.'),
    'i07': ('三个常用色号，哑光。', 'Three popular matte shades.'),
    'i12': ('按你给的图与名字刻版，一套二十张。\n先出样稿，定稿后印制。', 'Cut from your drawing and name, a set of twenty.\nYou approve a proof before printing.'),
    'i13': ('企业官网，从设计到上线，分三期：设计稿、开发、上线。', 'A company website from design to launch, in three phases: design, build, launch.'),
    'i14': ('品牌标志设计，分两期：方向稿、定稿与源文件。', 'Logo design in two phases: directions, then final design and source files.'),
    'i16': ('龟背竹中株，叶片完整。', 'A medium monstera with whole, undamaged leaves.'),
    'i18': ('国产老牌，硫化底，35 至 44 码。', 'Long-running Chinese brand, vulcanised soles, EU 35 to 44.'),
    'i22': ('山里自家养的中蜂，一年只取一次，500 克。', 'From our own Chinese honeybees in the hills, harvested once a year; 500 g.'),
    'i24': ('国行全新，未拆封，主动降噪。', 'New mainland-market unit, still sealed, with active noise cancelling.'),
    'i26': ('240 克重棉，手工渐变染，S 至 XL。', '240 gsm cotton, hand dip-dyed, S to XL.'),
    'i29': ('油画定制，一幅，40 × 50 厘米，分两期：草图、定稿与原作。', 'A custom oil painting, 40 × 50 cm, in two phases: sketch, then the finished painting.'),
}
# 卖家把交付说明另交买家时的正文(不进目录，只用来算摘要)
PRIVATE_DELIVERY = {'i12': '样稿电子版先交买家确认，定稿后手工印制，挂号寄出并提交运单号。'}


# 交易链。USDC 是各链的原生 USDC(真地址)；公告板、公共部署器与标准合约经 CREATE2 在各链同址(样张地址)。
CHAINS = [
    {'id': 8453, 'key': 'base', 'name': 'Base', 'short': {'zh': 'Base', 'en': 'Base'}, 'explorer': 'https://basescan.org', 'usdc': '0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913', 'block0': 23_800_000},
    {'id': 10, 'key': 'optimism', 'name': 'OP Mainnet', 'short': {'zh': 'OP', 'en': 'OP'}, 'explorer': 'https://optimistic.etherscan.io', 'usdc': '0x0b2C639c533813f4Aa9D7837CAf62653d097Ff85', 'block0': 144_200_000},
    {'id': 1, 'key': 'mainnet', 'name': 'Ethereum', 'short': {'zh': '以太坊', 'en': 'Ethereum'}, 'explorer': 'https://etherscan.io', 'usdc': '0xA0b86991c6218b36c1d19D4a2e9Eb0cE3606eB48', 'block0': 24_010_000},
]
for c in CHAINS: c['nameL'] = {'zh': {'Ethereum': '以太坊主网'}.get(c['name'], c['name']), 'en': c['name']}
# 每件商品发布在哪几条链：大额的三条都发，小额的不上以太坊主网(手续费高)，几件只发 Base
ALL3 = {'i01', 'i03', 'i13', 'i14', 'i19', 'i24', 'i29', 'i30'}
BASE_ONLY = {'i06', 'i11', 'i21', 'i32'}
def chains_of(iid):
    return [8453, 10, 1] if iid in ALL3 else [8453] if iid in BASE_ONLY else [8453, 10]

GUILD = {'w': {'zh': {'name': '圣山契约行会'}, 'en': {'name': 'The Akhuzan Covenant Guild'}}, 'address': addr('akhuzan')}


def ts(day, hour=10, minute=0):
    return f'2026-12-{day:02d}T{hour:02d}:{minute:02d}:00Z'


# 样张买家的订单。上线后订单从日志索引节点按买家地址读出，格式相同。
ORDERS = [
    ('i01', 'delivered', [('paid', ts(8, 9, 12)), ('opened', ts(8, 15, 40)), ('delivered', ts(13, 11, 5))], {'confirmBy': ts(20, 11, 5)}),
    ('i13', 'opened', [('paid', ts(1, 10, 2)), ('opened', ts(1, 18, 30)), ('phase1', ts(12, 16, 0)), ('accepted1', ts(14, 9, 20))], {'phase': 2, 'deliverBy': ts(35, 9, 20)}),
    ('i21', 'paid', [('paid', ts(16, 20, 41))], {'openBy': ts(19, 20, 41)}),
    ('i05', 'disputed', [('paid', ts(2, 12, 0)), ('opened', ts(2, 19, 10)), ('delivered', ts(10, 14, 30)), ('disputed', ts(12, 8, 45))], {'tier': 30}),
    ('i04', 'closed', [('paid', ts(3, 9, 0)), ('opened', ts(3, 13, 0)), ('delivered', ts(7, 10, 0)), ('confirmed', ts(8, 21, 15))], {'refundPct': 0}),
    ('i09', 'closed', [('paid', ts(1, 8, 0)), ('opened', ts(1, 11, 0)), ('delivered', ts(5, 17, 0)), ('disputed', ts(6, 9, 0)), ('ruled', ts(9, 15, 0))], {'refundPct': 30}),
]


ORDER_CHAIN = {'i13': 1, 'i05': 10}
# 数字交付的小类(网站、标志与画稿电子稿)
DIGITAL = {('services', 'dev'), ('services', 'design')}
# 过往裁决：(商品, 第几档, 退款万分比, 日)
RULINGS = [('i09', 1, 3000, 9), ('i18', 2, 10000, 4), ('i14', 0, 0, 2)]


REAL = {  # Eravon 各链同址的合约(真地址)与圣山行会的地址
    'board': '0x62d4040839c4d4b9480f0fb60028b257acef6420', 'logic': '0xaabe2b547b555d08c26ad09cec4d9436bd5c2f80',
    'verifier': '0x86e73507bb79c888c968fe7ef733688957af18af', 'registry': '0x5da2894fc5260832330305f50f948401b3c904d8',
    'deployer': '0x4e59b44847b379578588920ca78fbf26c0b4956c', 'proxyCodeHash': '0x231091139f91a9d0914d6e477cb7b93aaac3dc3bbffd0cf452fe6f1fd0cf5519',
}
GUILD_ADDR = '0x86d87a330940576b3d33e09add32542412b45931'
NOW = '2026-12-17T00:00:00Z'


def b64url(b):
    import base64
    return base64.urlsafe_b64encode(b).decode().rstrip('=')


def pay_link(chain, hash_, tx):
    doc = json.dumps({'chainId': chain, 'hash': hash_, 'tx': tx, 'v': 'eravon.link/1'}, separators=(',', ':'), sort_keys=True)
    return 'eravon://open?e=' + b64url(doc.encode())


# 样张里等着确认收货的那一单：从生成这一天起还有六天
SOON = (datetime.datetime.now(datetime.timezone.utc) + datetime.timedelta(days=6)).strftime('%Y-%m-%dT%H:00:00Z')


def sha(s):
    return '0x' + hashlib.sha256(s.encode()).hexdigest()


# 地名与服务器写公开条款时用的是同一张表
PLACES = {l.split('\t')[0]: l.rstrip('\n').split('\t')[1:] for l in open(os.path.join(os.path.dirname(os.path.abspath(__file__)), '..', 'src', 'place-names.tsv'), encoding='utf-8')}
PROOF = {'waybill': ('运单号', 'waybill number'), 'invoice': ('发票', 'invoice'), 'serial': ('序列号', 'serial number'), 'record': ('留证记录', 'evidence record')}


NOTE_ZH = '按成交价申报，含目的国关税、进口增值税与清关手续费，2026-12-30 查自各目的国海关'


def public_terms(frm, way, proofs, digital, food):
    """样张的公开条款，中英各一份；形状与 src/pledge.rs 写的相同。"""
    zh, en = [], []
    if way:
        rest, named = '*' in way[0], [c for c in way[0] if c != '*']
        z, e = '、'.join(PLACES[c][0] for c in named), ', '.join(PLACES[c][1] for c in named)
        if rest: z, e = z + '及其余所有地区', e + ' and everywhere else'
        zh.append('寄送：' + (f'从{PLACES[frm][0]}' if frm else '') + f'寄往{z}，包邮。' + ('其他地区先询价。' if way[1] == 'ask' else ''))
        en.append('Shipping: ' + (f'from {PLACES[frm][1]} ' if frm else '') + f'to {e}, free of charge.' + (' Ask first for other places.' if way[1] == 'ask' else ''))
        if way[2]:
            zh.append('进口税费：寄往境外的，目的国的关税、进口增值税与清关手续费' + ('已含在价格内，由卖家查询并支付。实际税费高于预估的，由卖家承担。' if way[2] == 'paid' else '由买家承担。税率与免税额度由买家自行向当地海关查询。'))
            en.append('Import taxes: outside the country of dispatch, the destination\'s customs duty, import VAT and clearance fees are ' + ('included in the price. The seller looks them up and pays them, and bears whatever they come to above the estimate.' if way[2] == 'paid' else 'paid by the buyer, who checks the rates and exemptions with the local customs.'))
        if way[2] == 'paid':
            zh.append(f'卖家的税费说明：{NOTE_ZH}。'); en.append(f'Seller\'s note on taxes: {NOTE_ZH}.')
    if proofs:
        zh.append('交付凭证：' + '、'.join(PROOF[k][0] for k in proofs) + '。'); en.append('Proof handed over: ' + ', '.join(PROOF[k][1] for k in proofs) + '.')
    if not digital:
        zh += ['退货：买家在确认期限内提出，卖家在 3 天内于案内消息中提供退货地址；买家收到地址后 7 天内寄出，卖家收到退货后 3 天内核对并退款。只退一部分的，卖家在 3 天内答复，双方同意后 3 天内发出和解。退回途中丢失或损坏的，由买家承担。进入争议后，退货的期限以圣山契约行会的约法为准。', '商品与描述不符：买家寄回后全额退款，寄回运费由卖家承担。'] + ([] if food else ['无理由退货：签收后 7 天内，寄回运费由买家承担。'])
        en += ['Returns: the buyer asks before the time to confirm runs out, and the seller gives a return address in the case messages within 3 days; the buyer sends the goods within 7 days of the address, and the seller checks and refunds within 3 days of receiving them. For a partial refund, the seller answers within 3 days and sends the settlement within 3 days of both agreeing. Loss or damage on the way back is the buyer’s. In a dispute, the times for a return are those of the Akhuzan covenant.', 'Goods not as described: refunded in full after the buyer sends them back; the seller pays the return freight.'] + ([] if food else ['Returns without a reason: within 7 days of delivery; the buyer pays the return freight.'])
    return ('【公开条款】\n' + '\n'.join(zh) if zh else ''), ('[Public terms]\n' + '\n'.join(en) if en else '')


def note_of(public, own, head):
    return '\n\n'.join(x for x in (public, f'{head}\n{own}' if own else '') if x)


def dump(name, obj):
    path = os.path.join(PUBLIC, name)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    open(path, 'w', encoding='utf-8').write(json.dumps(obj, ensure_ascii=False, indent=2, sort_keys=True) + '\n')


def main():
    os.makedirs(IMG, exist_ok=True); os.makedirs(PUBLIC, exist_ok=True)
    key = {s['id']: addr(s['id']) for s in SELLERS}                    # 卖家钥
    acct = {s['id']: addr('acct:' + s['id']) for s in SELLERS}         # 店铺的市场账号
    fund = {s['id']: addr('vault:' + s['id']) for s in SELLERS}        # 押金金库
    ref_addr = {r['id']: addr(r['id']) for r in REFERRERS}
    chain_ids = [c['id'] for c in CHAINS]
    item_id = lambda iid, sid: f'{key[sid][2:18]}-sample-{iid}'

    items, seller_chains, sources = [], {s['id']: set() for s in SELLERS}, json.load(open(os.path.join(PHOTOS, 'sources.json'), encoding='utf-8'))['items']
    photos, texts = {}, {}
    for n, (iid, sid, cat, art, price, dd, cd, tiers, zh, en) in enumerate(ITEMS):
        lim = LIMITS.get(iid)
        if lim and lim[1] == 0 and iid not in SOLD_OUT: continue        # 卖完下架的留在目录里标「无货」；这里跳过的是样张里不放的
        sw = next(s['w'] for s in SELLERS if s['id'] == sid)
        c, sub = cat.split('/')
        gid = item_id(iid, sid)
        posted = ts(1 + (n * 5) % 15, 8 + n % 10, (n * 7) % 60)
        desc_zh = DESC_FIX[iid][0] if iid in DESC_FIX else zh[1]
        desc_en = DESC_FIX[iid][1] if iid in DESC_FIX else en[1]
        chains = chains_of(iid)
        seller_chains[sid].update(chains)
        stages = PHASES.get(iid) or [(price, dd, zh[0], en[0])]
        digital = (c, sub) in DIGITAL  # 数字交付：没有发货地
        nofrom = digital or iid in SOURCES  # 代购的也不写发货地
        prov = {'上海': 'CN-SH', '福建 武夷山': 'CN-FJ', '杭州': 'CN-ZJ', '北京': 'CN-BJ', '成都': 'CN-SC', '厦门': 'CN-FJ', '广州': 'CN-GD'}[sw['zh']['city']]
        # 寄送：几件只寄境内，几件全球都寄，几件寄境内与邻近几国、别处先询价
        way = None if nofrom else [(['CN'], 'no', None), (['CN', '*'], 'no', 'paid'), (['CN', 'HK', 'ID', 'JP', 'MY', 'SG', 'VE'], 'ask', 'buyer')][n % 3]
        src = SOURCES.get(iid)
        public = public_terms(None if nofrom else prov, way, src[3] if src else [], digital, c == 'food')
        imgs = item_imgs(iid)

        def goods_text(k, name):
            """商品说明的全文：名称、正文、标记块，末尾是每张图片的 SHA-256。"""
            lines = [f'item sample-{iid}', f'category {cat}', None if nofrom else f'ship-from {prov}', 'delivery digital' if digital else None, f'account {acct[sid]}', f'title {zh[0]}' if len(stages) > 1 else None,
                     f'serves {" ".join(way[0])}' if way else None, 'elsewhere ask' if way and way[1] == 'ask' else None, f'duty {way[2]}' if way and way[2] else None, f'duty-note {NOTE_ZH}' if way and way[2] == 'paid' else None, f'limit {lim[0]}' if lim else None,
                     f'source {src[0]} {src[1]}' if src else None, f'source-price {src[2]}' if src else None, f'proof {" ".join(src[3])}' if src else None]
            block = '```akhuzan.market/1\n' + '\n'.join(x for x in lines if x) + '\n```'
            refs = '```eravon.goods-refs/1\n' + '\n'.join(f'image {im["sha256"]} img-{n_ + 1}.jpg' for n_, im in enumerate(imgs)) + '\n```'
            return '\n\n'.join([(f'{zh[0]} · {name}' if len(stages) > 1 else zh[0]), *([desc_zh] if k == 0 else []), block, *([refs] if k == 0 else [])])
        notes = PHASE_NOTES.get(iid)

        def phase(k, st):
            p, days, name_zh, name_en = st
            if notes: d_zh, d_en, on_board = notes[k][0], notes[k][1], True
            elif DELIVERY[iid]: d_zh, d_en, on_board = DELIVERY[iid][0], DELIVERY[iid][1], True
            else: d_zh, d_en, on_board = None, None, False
            d_text = f'{days} 天内交付 · 交付后 {cd} 天内确认\n\n' + note_of(public[0], d_zh or PRIVATE_DELIVERY[iid], '【补充说明】')
            g_text, d_sha = goods_text(k, name_zh), sha(d_text)
            if on_board: d_zh, d_en = d_text, f'Delivery within {days} days · confirmation within {cd} days of delivery\n\n' + note_of(public[1], d_en, '[Additional notes]')
            ph = {
                'stage': k + 1, 'title': name_zh, 'price': str(p), 'amount': str(p * 10**6),
                'deliveryWindow': days * 86400, 'confirmWindow': cd * 86400, 'openWindow': 86400, 'buyerMayOpen': False,
                'delivery': {'onBoard': on_board, 'sha256': d_sha, 'text': d_zh},
                'tiers': [{'buyerBps': t[0] * 100, 'feeBearer': 1 if t[0] else 0, 'note': t[1]} for t in tiers],
                'listings': [],
            }
            for j, cid in enumerate(chains):
                hash_, tx = h(f'listing:{iid}:{k}:{cid}'), h(f'board:{iid}:{k}:{cid}')
                terms = {'v': 'eravon.terms/1', 'chainId': cid, 'amount': ph['amount'], 'deliveryWindow': ph['deliveryWindow'], 'confirmWindow': ph['confirmWindow'], 'openWindow': ph['openWindow'], 'buyerMayOpen': False,
                         'token': next(x['usdc'] for x in CHAINS if x['id'] == cid).lower(), 'sellerKey': key[sid], 'sellerFund': fund[sid], 'sellerPayout': addr('payout:' + sid), 'expiry': 1805068800, 'nonce': 1,
                         'goods_md': g_text, **({'delivery_md': d_text} if on_board else {'deliveryHash': d_sha}), 'ladder': [{'buyerBps': t[0] * 100, 'sellerBps': 10000 - t[0] * 100, 'feeBearer': 1 if t[0] else 0, 'note_md': t[1]} for t in tiers]}
                terms_md = '```eravon.terms/1\n' + json.dumps(terms, ensure_ascii=False, separators=(',', ':'), sort_keys=True) + '\n```\n'
                texts[f'{cid}:{sha(terms_md)}'] = {'goods': g_text, 'delivery': d_text if on_board else None, 'terms': terms_md}
                ph['listings'].append({'chain': cid, 'termsHash': sha(terms_md), 'docs': {'goods': sha(g_text), 'delivery': d_sha}, 'hash': hash_, 'tx': tx,
                                       'block': next(x['block0'] for x in CHAINS if x['id'] == cid) + n * 3137 + j * 11 + k, 'logIndex': 3 + k,
                                       'postedAt': posted, 'expiry': '2027-03-15T00:00:00Z', 'fund': fund[sid], 'payLink': None if iid in SOLD_OUT else pay_link(cid, hash_, tx)})
            return ph, {'title': name_en, 'delivery': d_en, 'tiers': [t[2] for t in tiers]}
        built = [phase(k, st) for k, st in enumerate(stages)]
        photos[gid] = sources.get(iid, [])
        items.append({
            'freight': {'serves': way[0], 'postage': '0'} if way else None, 'elsewhere': way[1] if way else None, 'duty': way[2] if way else None, 'dutyNote': NOTE_ZH if way and way[2] == 'paid' else None,
            'id': gid, 'seller': key[sid], 'item': f'sample-{iid}', 'category': c, 'sub': sub,
            'title': zh[0], 'description': desc_zh, 'delivery': 'digital' if digital else 'physical', 'shipFrom': None if nofrom else prov,
            'source': ({'platform': SOURCES[iid][0], 'url': SOURCES[iid][1], 'price': SOURCES[iid][2]} if iid in SOURCES else None),
            'proofs': SOURCES[iid][3] if iid in SOURCES else [], 'assurance': assurance(SOURCES.get(iid)),
            'price': str(sum(st[0] for st in stages)), 'currency': 'USDC',
            'images': imgs, 'page': None,
            'docs': {'goods': {'onBoard': True, 'sha256': sha(goods_text(0, stages[0][2]))}},
            'limit': {'max': lim[0], 'opened': lim[0] - lim[1], 'left': lim[1]} if lim else None,
            'opened': lim[0] - lim[1] if lim else 0, 'soldOut': iid in SOLD_OUT,
            'postedAt': posted, 'phases': [b[0] for b in built], 'chains': chains,
            'review': {'result': 'pass', 'at': ts(min(16, 2 + (n * 5) % 15), 12)},
            'reviews': [{'order': addr(f'order:{iid}:{k}'), 'chain': chains[0], 'author': addr(f'buyer:{iid}:{k}'), 'text': a, 'at': m + '-1' + str(k) + 'T10:00:00Z',
                         'amount': str(price * 10**6), 'images': [imgs[-1]['sha256']] if k == 0 and len(imgs) > 1 else [], 'l10n': {'en': {'text': b}}} for k, (a, b, band, m, r) in enumerate(REVIEWS.get(iid, []))],
            'l10n': {'en': {'title': en[0], 'description': desc_en, 'phases': [b[1] for b in built]}},
        })
    by_iid = {it['item'][7:]: it for it in items}
    rulings = []
    for iid, rung, bps, day in RULINGS:
        it = by_iid[iid]; chain = ORDER_CHAIN.get(iid, it['chains'][0])
        rulings.append({'chain': chain, 'order': addr(f'order:{iid}:1:buyer') if iid == 'i09' else addr(f'order:{iid}:ruled'), 'caseId': h(f'case:{iid}:1'), 'item': it['id'], 'title': it['title'],
                        'seller': it['seller'], 'price': it['phases'][0]['price'], 'rung': rung, 'refundBps': bps, 'entryId': h(f'entry:{iid}'), 'tx': h(f'ev:{iid}:1:ruled'),
                        'block': next(x['block0'] for x in CHAINS if x['id'] == chain) + 9000 + day, 'at': ts(day, 15, 0), 'l10n': {'en': {'title': it['l10n']['en']['title']}}})
    rulings.sort(key=lambda r: r['at'], reverse=True)
    sellers = []
    for s in SELLERS:
        sid = s['id']
        disputes = [{'chain': 8453, 'order': addr('order:i04:d'), 'item': by_iid['i04']['id'], 'outcome': 'settled', 'refundBps': 3000, 'tx': h('dispute:i04')}] if sid == 'chashi' else []
        disputes += [{'chain': r['chain'], 'order': r['order'], 'item': r['item'], 'outcome': 'ruled', 'refundBps': r['refundBps'], 'tx': r['tx']} for r in rulings if r['seller'] == key[sid]]
        sellers.append({'address': key[sid], 'account': acct[sid], 'referrer': ref_addr.get(SELLER_REF.get(sid)), 'since': s['since'] + '-03T09:00:00Z',
                        'keys': [key[sid]], 'completed': s['completed'], 'funds': {str(c): fund[sid] for c in sorted(seller_chains[sid])}, 'disputes': disputes})
    chains_pub = [{'id': c['id'], 'key': c['key'], 'name': c['name'], 'nameZh': c['nameL']['zh'], 'short': c['short']['en'], 'shortZh': c['short']['zh'], 'explorer': c['explorer'], 'usdc': c['usdc'].lower()} for c in CHAINS]
    referrers = [{'address': ref_addr[r['id']], 'name': r['w']['zh']['name'], 'l10n': {'en': {'name': r['w']['en']['name']}},
                  'declarations': [{'chain': c, 'id': h(f'decl:{r["id"]}:{c}:{bps}'), 'bps': bps, 'clientDays': days, 'from': '2026-11-01T00:00:00Z', 'until': r['until'] + 'T00:00:00Z'}
                                   for c in chain_ids for bps, days in ((5000, 90), (1000, 36500))]} for r in REFERRERS]
    catalog = {
        'format': 'akhuzan.market.catalog/1', 'sample': True,
        'heads': {str(c['id']): {'block': c['block0'] + 120000, 'time': NOW} for c in CHAINS},
        'chains': chains_pub, 'contracts': REAL,
        'guild': {'address': GUILD_ADDR, 'name': GUILD['w']['zh']['name'], 'nameEn': GUILD['w']['en']['name']},
        'categories': [{k: v for k, v in c.items() if k != 'icon'} for c in CATEGORIES],
        'platforms': [{'id': i, 'zh': z, 'en': e, 'hosts': hs, 'shops': sh} for i, z, e, hs, sh in PLATFORMS],
        'referrers': referrers, 'sellers': sorted(sellers, key=lambda x: x['address']), 'items': sorted(items, key=lambda x: x['id']),
    }
    dump('catalog.json', catalog)
    dump('reviews.json', {'format': 'akhuzan.market.reviews/1', 'reviews': []})
    dump('profiles.json', {'format': 'akhuzan.market.profiles/1', 'accounts': {
        acct[s['id']]: {'nickname': s['w']['zh']['name'], 'bio': s['w']['zh']['bio'], 'city': s['w']['zh']['city'], 'avatar': None, 'sellers': [key[s['id']]], 'returns': {'give': 3, 'send': 7, 'check': 3, 'days': 7, 'freight': 'buyer', 'fault': 'seller', 'keep': None, 'platform': False, 'full': False, 'words': ''},
                        'l10n': {'en': {'nickname': s['w']['en']['name'], 'bio': s['w']['en']['bio'], 'city': s['w']['en']['city']}}} for s in SELLERS}})
    # 代购名单：几家样张店铺兼做代购，另有两位只做代购、目录里没有自己的货
    by_sid = {x['id']: x for x in SELLERS}
    disp = {x['address']: len(x['disputes']) for x in sellers}
    def agent(sid, platforms, rule, rule_en, proofs):
        w = by_sid[sid]['w']
        return {'account': acct[sid], 'nickname': w['zh']['name'], 'bio': w['zh']['bio'], 'city': w['zh']['city'], 'avatar': None,
                'platforms': platforms, 'rule': rule, 'proofs': proofs, 'sellers': [key[sid]], 'since': by_sid[sid]['since'] + '-03T09:00:00Z',
                'completed': by_sid[sid]['completed'], 'disputes': disp.get(key[sid], 0), 'funds': {str(c): fund[sid] for c in sorted(seller_chains[sid])},
                'reviewedAt': ts(3, 10), 'l10n': {'en': {'nickname': w['en']['name'], 'bio': w['en']['bio'], 'city': w['en']['city'], 'rule': rule_en}}}
    def solo(tag, zh, en, platforms, rule, rule_en, proofs, done, since):
        a_ = addr('acct:' + tag); k_ = addr(tag); f_ = addr('fund:' + tag)
        extra_funds[f_] = 300
        return {'account': a_, 'nickname': zh[0], 'bio': zh[2], 'city': zh[1], 'avatar': None, 'platforms': platforms, 'rule': rule, 'proofs': proofs,
                'sellers': [k_], 'since': since, 'completed': done, 'disputes': 0, 'funds': {'8453': f_}, 'reviewedAt': ts(5, 10),
                'l10n': {'en': {'nickname': en[0], 'bio': en[2], 'city': en[1], 'rule': rule_en}}}
    extra_funds = {}
    def abroad(a_, to, channels, forwarder, forwarder_en, merge, storage):
        a_['ship'] = {'to': sorted(to), 'channels': channels, 'forwarder': forwarder, 'merge': merge, 'storage': storage}
        if forwarder:
            a_['ship']['l10n'] = {'en': {'forwarder': forwarder_en}}
        return a_
    def capped(a_, yuan):
        a_['cap'] = yuan
        return a_
    agents = [
        capped(agent('xiaolin', ['jd', 'tmall', 'pdd'], '', '', ['waybill', 'invoice', 'serial']), 8000),
        abroad(agent('ali', ['jd', 'tmall', 'taobao', 'xiaohongshu', 'douyin'], '满 2000 元按 7%', '7% above ¥2,000', ['waybill', 'invoice']),
               ['US', 'CA', 'GB', 'AU', 'DE', 'JP', 'SG', 'VE', 'AR', 'MX'], ['express', 'line'], '杭州自营集运仓', 'Our own consolidation warehouse in Hangzhou', True, 30),
        capped(agent('yiye', ['dangdang', 'kongfz', 'jd'], '旧书每本另加 5 元', 'plus ¥5 a used book', ['waybill', 'record']), 2000),
        solo('jiuwu', ('旧物铺子', '广州', '闲鱼与转转上的二手数码、相机与周边，下单全程留证。'), ('Jiuwu Finds', 'Guangzhou', 'Used electronics, cameras and collectables from Xianyu and Zhuanzhuan, with a record kept of every order.'),
             ['xianyu', 'zhuanzhuan'], '按成交价计', 'on the price paid', ['waybill', 'record'], 37, '2026-10-12T09:00:00Z'),
        solo('souluo', ('小众搜罗', '成都', '微店、小红书与各家独立小店，大平台之外的都可以问。'), ('Souluo', 'Chengdu', 'Weidian, Xiaohongshu and independent shops: ask about anything outside the big platforms.'),
             ['weidian', 'xiaohongshu', 'other'], '', '', ['waybill', 'record'], 21, '2026-11-02T09:00:00Z'),
        solo('yueyang', ('越洋代买', '深圳', '只接海外收货的订单：京东、天猫与淘宝，深圳仓合箱直发。'), ('Yueyang Buys', 'Shenzhen', 'Orders delivered abroad only: JD, Tmall and Taobao, packed and sent from our Shenzhen warehouse.'),
             ['jd', 'tmall', 'taobao'], '国际运费照实', 'freight at cost', ['waybill', 'invoice'], 14, '2026-11-20T09:00:00Z'),
    ]
    # 小众搜罗两样都做；越洋代买只做跨境
    abroad(agents[-2], ['US', 'GB', 'DE', 'FR', 'AU', 'NZ', 'MY', 'EG', 'LB', 'NG', 'TR'], ['post', 'line'], '', '', True, 60)
    abroad(agents[-1], ['US', 'CA', 'GB', 'AU', 'DE', 'FR', 'JP', 'VE', 'NG', 'AE'], ['express', 'line'], '', '', True, 45)
    # 服务数字：加价、运费表、禁寄物品、回复时间
    def rate(to, ch, first, fp, step, sp, vol, days):
        return {'to': sorted(to), 'rate': {'channel': ch, 'first': first, 'firstPrice': fp, 'step': step, 'stepPrice': sp, 'volume': vol}, 'days': days}
    FEES = [(600, '10'), (800, '20'), (1000, None), (1200, None), (1000, '15'), (900, '20')]
    for (bps, least), a_ in zip(FEES, agents):
        a_.update({'fee': {'bps': bps, 'min': least}, 'paused': False, 'rates': [], 'banned': [], 'reply': '6h', 'returns': {'give': 3, 'send': 7, 'check': 3, 'days': 7, 'freight': 'buyer', 'fault': 'seller', 'keep': None, 'platform': True, 'full': False, 'words': ''}})
    agents[0]['reply'] = agents[1]['reply'] = '1h'
    agents[1]['rates'] = [rate(['JP', 'SG'], 'express', 500, '12', 500, '4.5', 6000, [4, 7]), rate(['US', 'CA', 'GB', 'AU', 'DE'], 'express', 500, '17', 500, '6.5', 5000, [6, 10]), rate(['US', 'GB', 'DE'], 'line', 1000, '15', 500, '4', None, [12, 20]), rate(['VE', 'AR', 'MX'], 'line', 500, '16', 500, '7', 6000, [15, 28])]
    agents[1]['banned'] = [{'to': [], 'text': '单独的锂电池与充电宝\n喷雾、香水与其他液体\n仿冒品牌的商品'}, {'to': ['AU'], 'text': '木制品、种子与未加工的食品'}]
    agents[4]['rates'] = [rate(['US', 'GB', 'DE', 'FR', 'AU', 'NZ', 'MY'], 'post', 500, '9', 500, '4', None, [15, 30]), rate(['EG', 'LB', 'NG', 'TR'], 'post', 500, '10', 500, '5', None, [20, 40])]
    agents[5]['rates'] = [rate(['US', 'CA', 'GB', 'AU', 'DE', 'FR', 'JP'], 'line', 1000, '14', 500, '4.5', 6000, [10, 18]), rate(['VE', 'NG'], 'line', 1000, '24', 500, '9', 6000, [18, 35])]
    agents[5]['banned'] = [{'to': [], 'text': '电池、液体与粉末\n肉制品与奶制品'}]
    for n_, a_ in enumerate(agents):
        a_['reviews'] = [{'order': addr(f'order:agent:{n_}'), 'chain': 8453, 'author': addr(f'buyer:agent:{n_}'), 'text': '链接发过去当天就报了价，京东下单的截图和运单号都在案内消息里，五天到。',
                          'at': '2026-12-06T10:00:00Z', 'amount': '283000000', 'images': [], 'l10n': {'en': {'text': 'Quoted the same day. The JD order screenshot and the tracking number came through the case messages; five days door to door.'}}}] if n_ == 1 else []
        a_['home'] = a_ is not agents[-1]
        a_.setdefault('ship', None)
        a_['scope'] = 'abroad' if not a_['home'] else 'both' if a_['ship'] else 'home'
    dump('agents.json', {'format': 'akhuzan.market.agents/1', 'agents': sorted(agents, key=lambda x: x['account'])})
    dump('stops.json', {'format': 'akhuzan.market.stops/1', 'stops': []})
    id_of_iid = {i['item'][len('sample-'):]: i['id'] for i in items}
    dump('stock.json', {'format': 'akhuzan.market.stock/1', 'stock': {id_of_iid[k]: {'left': v[0], 'opened': v[1], 'at': ts(15, 9)} for k, v in STOCK.items()}})
    dump('rulings.json', {'format': 'akhuzan.market.rulings/1', 'guild': 'https://akhuzan.xyz/rulings.html', 'rulings': rulings})
    dump('state.json', {'format': 'akhuzan.market.state/1', 'generated': NOW, 'deposit': {'premiumBps': 250, 'feeBps': 500, 'feeFixed': '0', 'feeMin': '0', 'feeMax': '0'},
                        'funds': {str(c): dict({fund[s['id']]: {'available': str(s['deposit'] * 10**6)} for s in SELLERS if c in seller_chains[s['id']]},
                                           **({f: {'available': str(v * 10**6)} for f, v in extra_funds.items()} if c == 8453 else {})) for c in chain_ids}})
    dump('photos.json', {'format': 'akhuzan.market.photos/1', 'note': 'Sample item photos from public-domain, CC0, CC BY and CC BY-SA libraries; cropped to 3:4. 样张商品图取自公有领域、CC0、CC BY 与 CC BY-SA 图库，裁成 3:4。', 'items': photos})

    buyer = addr('buyer:sample')
    def order(iid, stage, status, events, **extra):
        it = by_iid[iid]; ph = it['phases'][stage - 1]; chain = ORDER_CHAIN.get(iid, it['chains'][0]); l = next(x for x in ph['listings'] if x['chain'] == chain)
        nxt = it['phases'][stage] if stage < len(it['phases']) and extra.get('outcome') == 'released' else None
        o = {'order': addr(f'order:{iid}:{stage}:buyer'), 'chain': chain, 'caseId': h(f'case:{iid}:{stage}'), 'item': it['id'], 'title': it['title'], 'image': it['images'][0]['sha256'],
             'stage': stage, 'stages': len(it['phases']), 'seller': it['seller'], 'buyer': buyer, 'amount': ph['amount'], 'price': ph['price'], 'termsHash': l['termsHash'],
             'status': status, 'outcome': None, 'refundBps': None, 'deliverBy': None, 'confirmBy': None,
             'events': [{'k': k, 'at': at, 'tx': h(f'ev:{iid}:{stage}:{k}')} for k, at in events], 'reviewed': False, 'settling': False,
             'quote': False, 'source': it['source'], 'proofs': it['proofs'], 'assurance': it['assurance'],
             'nextStage': {'stage': stage + 1, 'payLink': next(x for x in nxt['listings'] if x['chain'] == chain)['payLink'], 'openWindow': nxt['openWindow']} if nxt else None,
             'l10n': {'en': {'title': it['l10n']['en']['title']}}}
        o.update(extra); o['asks'] = {'delivered': ['part'] if it['delivery'] == 'digital' else ['back', 'part'], 'disputed': ['part']}.get(status, []); return o
    orders = [
        order('i01', 1, 'delivered', [('opened', ts(8, 15, 40)), ('delivered', ts(13, 11, 5))], confirmBy=SOON),
        order('i13', 2, 'opened', [('opened', ts(15, 9, 20))], deliverBy='2027-01-05T09:20:00Z'),
        order('i13', 1, 'closed', [('opened', ts(1, 18, 30)), ('delivered', ts(12, 16, 0)), ('confirmed', ts(14, 9, 20)), ('closed', ts(14, 9, 20))], outcome='released', refundBps=0),
        order('i17', 1, 'opened', [('opened', ts(16, 20, 41))], deliverBy=ts(22, 20, 41)),
        order('i05', 1, 'disputed', [('opened', ts(2, 19, 10)), ('delivered', ts(10, 14, 30)), ('disputed', ts(12, 8, 45))]),
        order('i04', 1, 'closed', [('opened', ts(3, 13, 0)), ('delivered', ts(7, 10, 0)), ('confirmed', ts(8, 21, 15)), ('closed', ts(8, 21, 15))], outcome='released', refundBps=0),
        order('i09', 1, 'closed', [('opened', ts(1, 11, 0)), ('delivered', ts(5, 17, 0)), ('disputed', ts(6, 9, 0)), ('ruled', ts(9, 15, 0)), ('closed', ts(9, 15, 0))], outcome='ruled', refundBps=3000, ruling={'rung': 1, 'entryId': h('entry:i09'), 'tx': h('ev:i09:1:ruled'), 'at': ts(9, 15, 0)}),
    ]
    os.makedirs(os.path.join(OUT, 'sample'), exist_ok=True)
    open(os.path.join(OUT, 'sample', 'orders.json'), 'w', encoding='utf-8').write(json.dumps({'now': NOW, 'buyer': buyer, 'orders': orders}, ensure_ascii=False, indent=2, sort_keys=True) + '\n')
    open(os.path.join(OUT, 'sample', 'texts.json'), 'w', encoding='utf-8').write(json.dumps(texts, ensure_ascii=False, sort_keys=True) + '\n')
    # 求购：图用样张商品的照片，或发布页画的字卡（photos/w*.jpg）
    def want(n, title, country, budget, day, bids, note='', pic=None, **more):
        w = {'id': f'sample-{n}', 'title': title, 'country': country, 'digital': False, 'budget': budget, 'qty': 1, 'within': None, 'condition': 'any', 'similar': False,
             'proofs': [], 'note': note, 'lang': 'zh', 'links': [], 'images': item_imgs(pic) if pic else [], 'at': ts(day, 9), 'until': '2027-06-30T09:00:00Z', 'state': 'live', 'bids': bids, 'dealt': bids > 1}
        w.update(more); return w
    wants = [
        want('camera', '富士微单 X-T10 带 18-55 镜头', 'JP', '480', 16, 3, '机身成色 8 成新以上，快门 3 万次以内。镜头不要有霉，取景器不要有坏点。原装电池和充电器要齐，包装盒没有也可以。', 'i03', condition='used', within=15, proofs=['serial'],
             links=[{'url': 'https://www.goofish.com/item?id=835502117', 'platform': 'xianyu'}]),
        want('keyboard', '87 键机械键盘 茶轴', 'SG', '45', 16, 1, '有线无线都可以，要能换键帽。二手的请附实拍图。', 'w1', condition='used'),
        want('newborn', '新生儿用品 一次买齐', 'MY', '120', 15, 5, '棉柔巾 12 包、纱布浴巾 2 条、恒温水壶 1 个，合在一个包裹里寄。', 'w2', within=10, condition='new'),
        want('tintoy', '90 年代铁皮玩具 品相不限', 'FR', None, 15, 2, '小汽车、机器人、火车都要，发条能不能走都可以。', 'w3', condition='used', similar=True, qty=5),
        want('tea', '武夷岩茶 老枞水仙 半斤', 'HK', '90', 14, 2, '要今年的新茶，不要拼配。', 'w4', condition='new'),
        want('cat', '照照片给猫画一张油画肖像', 'CA', '200', 14, 1, '40 厘米见方，照片会发给你。', 'w5', within=45),
        want('novels', '旧版武侠小说 繁体竖排', 'US', None, 13, 3, '成套优先，缺一两册也可以报。', 'w6', condition='used', similar=True),
        want('guqin', '入门古琴 伏羲式', 'JP', '260', 12, 0, '带琴包，琴弦已上好。', 'w7'),
        want('site', '小店网站 五页 中英两种语言', '', '400', 12, 2, '文字与图片我来出，要能在手机上看。', None, digital=True, within=30),
    ]
    open(os.path.join(OUT, 'sample', 'wants.json'), 'w', encoding='utf-8').write(json.dumps({'wants': wants}, ensure_ascii=False, indent=2, sort_keys=True) + '\n')
    # 各链的实时读数：样张里用读好的一份（sample/live.json），服务器交回时把时间改成当下
    shutil.copyfile(os.path.join(os.path.dirname(os.path.abspath(__file__)), 'live.json'), os.path.join(OUT, 'sample', 'live.json'))
    print(len(items), 'items,', sum(len(x['images']) for x in items), 'images,', len(orders), 'orders;', 'sample buyer', buyer)


if __name__ == '__main__':
    main()
