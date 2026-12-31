#!/usr/bin/env python3
"""全流程验收：在本机分叉的 Sepolia 上真发一条带市场标记块的上架记录，走完
登录 → 传图 → 发上公告板 → 待审 → 审核通过 → 进目录 → 核对(与浏览器同一份 verify.js) → 咨询 → 会话导出为证据 → MCP 核对 →
中间人注记排队与签发脚本(用一个假的 galeed 代替真的) → 管理口 → 加密备份与恢复 → 链上下架 → 目录里消失。

需要：Foundry 的 anvil 与 cast、node、已构建的 akhuzan-market。分叉出来的链上，公告板与标准合约是真合约，
发帖的是 anvil 的测试账户；不动任何真钱、真钥。

用法：python3 tools/e2e-fork.py [--bin target/release/akhuzan-market] [--fork-url <Sepolia 节点>] [--keep]
"""
import argparse, atexit, base64, hashlib, json, os, shutil, signal, subprocess, sys, tempfile, time, urllib.request

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BOARD = '0x62d4040839c4d4b9480f0fb60028b257acef6420'
LOGIC = '0xaabe2b547b555d08c26ad09cec4d9436bd5c2f80'
PCH = '0x231091139f91a9d0914d6e477cb7b93aaac3dc3bbffd0cf452fe6f1fd0cf5519'
USDC = '0x1c7d4b196cb0c7b01d743fbc6116a902379c7238'
GUILD = '0x86d87a330940576b3d33e09add32542412b45931'
CHAIN = 11155111
# anvil 出厂的测试账户(公开的测试私钥，只在本机分叉链上有余额)
SELLER_KEY = '0x59c6995e998f97a5a0044966f0945389dc9e86dae88c7a8412f4603b6b78690d'
ACCOUNT_KEY = '0x5de4111afa1a4b94908f83103eb1f1706367c2e68ca870fc3fb9a804cdab365a'
REFERRER_KEY = '0x47e179ec197488593b187f80a00eb0da91f1b9d0b13f8733639f19c30a34926a'
# 三个端口由 E2E_PORT 起连着取，缺省 8760
PORT = int(os.environ.get('E2E_PORT', 8760))
ANVIL, SITE, ADMIN = 'http://127.0.0.1:8546' if PORT == 8760 else f'http://127.0.0.1:{PORT + 2}', f'http://127.0.0.1:{PORT}', f'http://127.0.0.1:{PORT + 1}'


def sh(*a, **k):
    r = subprocess.run(a, capture_output=True, text=True, **k)
    if r.returncode: sys.exit(f'FAILED {" ".join(a[:3])}…\n{r.stdout}\n{r.stderr}')
    return r.stdout.strip()


def http(method, path, body=None, token=None, raw=None, base=SITE):
    h = {}
    if token: h['Authorization'] = 'Bearer ' + token
    data = None
    if raw is not None: data, h['Content-Type'] = raw[0], raw[1]
    elif body is not None: data, h['Content-Type'] = json.dumps(body).encode(), 'application/json'
    req = urllib.request.Request(base + path, data=data, headers=h, method=method)
    try:
        with urllib.request.urlopen(req, timeout=30) as r: return r.status, json.loads(r.read() or b'null')
    except urllib.error.HTTPError as e:
        try: return e.code, json.loads(e.read() or b'null')
        except ValueError: return e.code, None


def rpc(method, params):
    req = urllib.request.Request(ANVIL, data=json.dumps({'jsonrpc': '2.0', 'id': 1, 'method': method, 'params': params}).encode(), headers={'Content-Type': 'application/json'})
    return json.loads(urllib.request.urlopen(req, timeout=30).read())['result']


def canon(o): return json.dumps(o, sort_keys=True, separators=(',', ':'), ensure_ascii=False)
def sha(b): return '0x' + hashlib.sha256(b).hexdigest()
def step(msg): print('·', msg, flush=True)
def ok(cond, msg):
    if not cond: sys.exit('FAILED: ' + msg)
    print('  ✓', msg, flush=True)


def wait(pred, what, secs=60):
    t = time.time()
    while time.time() - t < secs:
        v = pred()
        if v: return v
        time.sleep(1)
    sys.exit('FAILED: timed out waiting for ' + what)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--bin', default=os.path.join(REPO, 'target/release/akhuzan-market'))
    ap.add_argument('--fork-url', default='https://ethereum-sepolia-rpc.publicnode.com')
    ap.add_argument('--keep', action='store_true', help='keep the data directory and leave anvil and the server running')
    ap.add_argument('--no-revoke', action='store_true', help='stop before the seller takes the item down (use with --keep to look at it in a browser)')
    a = ap.parse_args()
    work = tempfile.mkdtemp(prefix='akhuzan-e2e-')
    atexit.register(shutil.rmtree, work, ignore_errors=True)
    procs = []
    def cleanup():
        if a.keep:
            print(f'kept: {work}  (anvil {ANVIL}, site {SITE}; pids {[p.pid for p in procs]})'); return
        for p in procs:
            p.send_signal(signal.SIGTERM)
        shutil.rmtree(work, ignore_errors=True)
    try:
        step('分叉 Sepolia')
        procs.append(subprocess.Popen(['anvil', '--fork-url', a.fork_url, '--port', ANVIL.rsplit(':', 1)[1], '--silent'], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL))
        wait(lambda: _try(lambda: rpc('eth_chainId', [])), 'anvil')
        ok(int(rpc('eth_chainId', []), 16) == CHAIN, '链号 11155111')
        ok(len(rpc('eth_getCode', [BOARD, 'latest'])) > 4 and len(rpc('eth_getCode', [LOGIC, 'latest'])) > 4, '公告板与标准合约在分叉链上')
        fork_block = int(rpc('eth_blockNumber', []), 16)
        rpc('anvil_mine', ['0x5'])  # 服务器把链头以下 3 块当作已确定：先出几块，起始块才在已确定的一侧
        seller = sh('cast', 'wallet', 'address', SELLER_KEY).lower()
        account = sh('cast', 'wallet', 'address', ACCOUNT_KEY).lower()
        referrer = sh('cast', 'wallet', 'address', REFERRER_KEY).lower()
        admin_token = hashlib.sha256(os.urandom(32)).hexdigest()
        decl_hi, decl_lo = sha(b'declaration 50%'), sha(b'declaration 10%')

        step('起服务器，只读分叉链')
        cfg = os.path.join(work, 'config.toml')
        secret = hashlib.sha256(os.urandom(32)).hexdigest()
        open(cfg, 'w').write(f'''listen = "127.0.0.1:{PORT}"
data_dir = "{work}/data"
web_dir = "{REPO}/web"
site_origin = "{SITE}"
secret = "{secret}"
admin_token = "{admin_token}"
admin_listen = "127.0.0.1:{PORT + 1}"

[backup]
key = "{hashlib.sha256(os.urandom(32)).hexdigest()}"
every_hours = 0
keep = 2

[[referrers]]
address = "{referrer}"
name = "验收中间人"
[[referrers.declarations]]
chain = {CHAIN}
id = "{decl_lo}"
bps = 1000
client_days = 36500
from = "2026-01-01T00:00:00Z"
until = "2030-01-01T00:00:00Z"
[[referrers.declarations]]
chain = {CHAIN}
id = "{decl_hi}"
bps = 5000
client_days = 90
from = "2026-01-01T00:00:00Z"
until = "2030-01-01T00:00:00Z"

[chains.sepolia]
id = {CHAIN}
name = "Sepolia"
name_zh = "Sepolia 测试网"
short = "Sepolia"
short_zh = "Sepolia"
explorer = "https://sepolia.etherscan.io"
logs = ["{ANVIL}"]
rpc = ["{ANVIL}"]
browser_rpc = ["{ANVIL}"]
board_from = {fork_block}
logic_from = {fork_block}
confirmations = 3
poll_secs = 2
''')
        os.makedirs(f'{work}/data')
        procs.append(subprocess.Popen([a.bin, '--config', cfg, 'run'], stdout=open(f'{work}/server.log', 'w'), stderr=subprocess.STDOUT))
        wait(lambda: _try(lambda: http('GET', '/api/health')[0] == 200), 'server')

        step('店铺账号登录(签一段话)，填资料，传图')
        _, ch = http('POST', '/api/auth/challenge', {'address': account})
        sig = sh('cast', 'wallet', 'sign', '--private-key', ACCOUNT_KEY, ch['message'])
        st, login = http('POST', '/api/auth/login', {'address': account, 'nonce': ch['nonce'], 'signature': sig})
        ok(st == 200 and login['account']['address'] == account, '登录')
        tok = login['token']
        ok(http('PUT', '/api/me', {'nickname': '验收小店', 'city': '杭州', 'bio': '全流程验收用'}, tok)[0] == 200, '资料')
        jpg = open(os.path.join(REPO, 'sample/photos/i17-1.jpg'), 'rb').read()
        st, up = http('POST', '/api/images', token=tok, raw=(jpg, 'image/jpeg'))
        img = hashlib.sha256(jpg).hexdigest()
        ok(st == 200 and up['sha256'] == img, '图片上传，哈希相符')

        step('卖家钥把上架文档发上公告板')
        item = 'e2e' + hashlib.sha256(os.urandom(8)).hexdigest()[:9]
        goods = ('验收用马克杯 350 毫升\n\n高温釉，可进洗碗机。\n\n```akhuzan.market/1\n' f'item {item}\ncategory home/tableware\nship-from CN-ZJ\naccount {account}\nreferrer {referrer}\nlimit 5\n```\n\n'
                 '```eravon.goods-refs/1\n' f'image {img} img-1.jpg\n```')
        ladder = [{'buyerBps': 0, 'feeBearer': 0, 'note_md': '照商品说明交付', 'sellerBps': 10000}, {'buyerBps': 3000, 'feeBearer': 1, 'note_md': '轻微瑕疵', 'sellerBps': 7000},
                  {'buyerBps': 10000, 'feeBearer': 1, 'note_md': '未交付或商品与描述不符', 'sellerBps': 0}]
        guilds = [{'amanahHash': sha(b'amanah'), 'pointer': f'galeed:guild:{CHAIN}:{GUILD}', 'quoteHash': sha(b'quote')}]
        order = {'amount': '12500000', 'buyerMayOpen': False, 'confirmWindow': 432000, 'deliveryWindow': 518400, 'expiry': int(time.time()) + 90 * 86400, 'ladder': [{k: r[k] for k in ('buyerBps', 'feeBearer', 'sellerBps')} for r in ladder],
                 'nonce': int(time.time()), 'openWindow': 259200, 'sellerFund': seller, 'sellerKey': seller, 'sellerPayout': seller}
        terms = {'v': 'eravon.terms/1', 'chainId': CHAIN, 'logic': LOGIC, 'token': USDC, 'sellerKey': seller, 'sellerPayout': seller, 'sellerFund': seller, 'amount': order['amount'],
                 'deliveryWindow': order['deliveryWindow'], 'confirmWindow': order['confirmWindow'], 'openWindow': order['openWindow'], 'buyerMayOpen': False,
                 'goods_md': goods, 'delivery_md': '6 天内交付 · 交付后 5 天内确认\n\n提交运单号。', 'ladder': ladder, 'judges': [], 'guilds': guilds, 'nonce': order['nonce'], 'expiry': order['expiry']}
        md = '```eravon.terms/1\n' + canon(terms) + '\n```\n'
        terms_hash = sha(md.encode())
        listing = {'v': 'eravon.listing/1', 'chainId': CHAIN, 'token': USDC, 'logic': LOGIC, 'proxyCodeHash': PCH, 'terms': {'hash': terms_hash, 'inline_md': md}, 'order': order, 'judges': [],
                   'guilds': [dict(g, seq=1, panelHash=sha(b'panel'), sig='0x') for g in guilds]}
        doc = canon(listing).encode()
        tx = json.loads(sh('cast', 'send', BOARD, 'post(bytes32,bytes)', terms_hash, '0x' + doc.hex(), '--private-key', SELLER_KEY, '--rpc-url', ANVIL, '--json'))
        ok(tx['status'] in ('0x1', 1), f'公告板交易 {tx["transactionHash"][:12]}…')

        step('链头层：块还没沉下去，这条发布已经读到，标着确认中')
        t0 = time.time()
        def posted():
            st, r = http('GET', f'/api/postings?account={account}&item={item}')
            return r['postings'] if st == 200 and r['postings'] else None
        ps = wait(posted, 'the posting above the settled head', 20)
        d = ps[0]['detail']
        ok(ps[0]['settling'] is True and ps[0]['tx'] == tx['transactionHash'] and ps[0]['review']['result'] == 'pending', f'发布后 {time.time() - t0:.1f} 秒读到，确认中、待审')
        ok(d['title'] == '验收用马克杯 350 毫升' and d['images'] == [img] and d['amount'] == '12500000' and d['block']['account'] == account and d['deliveryWindow'] == 518400, '带回的各项与发上去的一致')
        _, cat = http('GET', '/data/catalog.json')
        ok(cat is None or not any(i['item'] == item for i in cat.get('items', [])), '目录只认沉下去的块：这时不在目录里')
        rpc('anvil_mine', ['0x5'])
        wait(lambda: (posted() or [{'settling': True}])[0]['settling'] is False, 'the posting to settle', 30)
        ok(True, '块沉下去之后不再标确认中')

        step('索引器读到它：待审')
        def pending():
            st, ls = http('GET', f'/api/seller/{seller}/listings')
            return next((l for l in ls if l['termsHash'] == terms_hash), None) if st == 200 else None
        l = wait(pending, 'the listing in the seller listings', 90)
        ok(l['review']['result'] == 'pending', f'卖家中心里是待审：{l["title"]}')
        _, cat = http('GET', '/data/catalog.json')
        ok(cat is None or not any(i['item'] == item for i in cat.get('items', [])), '审核前不在公开目录里')

        step('运营方审核通过')
        rows = [json.loads(x) for x in sh(a.bin, '--config', cfg, 'review', 'list', '--status', 'pending', '--json').splitlines() if x.strip()]
        key = next(r['key'] for r in rows if r['item'].endswith('-' + item))
        sh(a.bin, '--config', cfg, 'review', 'pass', key)
        def listed():
            st, c = http('GET', '/data/catalog.json')
            return next((i for i in c['items'] if i['item'] == item), None) if st == 200 and c else None
        it = wait(listed, 'the item in catalog.json', 60)
        _, cat = http('GET', '/data/catalog.json')
        ph = it['phases'][0]; lg = ph['listings'][0]
        ok(it['id'] == f'{seller[2:18]}-{item}' and it['title'] == '验收用马克杯 350 毫升' and it['description'] == '高温釉，可进洗碗机。', '商品号、商品名、说明正文')
        ok(it['category'] == 'home' and it['sub'] == 'tableware' and it['shipFrom'] == 'CN-ZJ' and it['delivery'] == 'physical', '分类、交付方式与发货地')
        ok(it['price'] == '12.5' and ph['amount'] == '12500000' and ph['deliveryWindow'] == 518400 and ph['confirmWindow'] == 432000, '价格与期限')
        ok([t['buyerBps'] for t in ph['tiers']] == [0, 3000, 10000] and ph['tiers'][1]['note'] == '轻微瑕疵', '退款档位')
        ok(it['images'] and it['images'][0]['sha256'] == img, '图片')
        ok(it['limit'] == {'max': 5, 'opened': 0, 'left': 5}, '限单')
        ok(lg['tx'] == tx['transactionHash'] and lg['termsHash'] == terms_hash and lg['hash'] == sha(doc), '上架记录的交易、条款哈希、文档哈希')
        link = json.loads(base64.urlsafe_b64decode(lg['payLink'].split('?e=')[1] + '=='))
        ok(link == {'chainId': CHAIN, 'hash': sha(doc), 'tx': tx['transactionHash'], 'v': 'eravon.link/1'}, '付款链接解出来是这条记录')
        s = next(x for x in cat['sellers'] if x['address'] == seller)
        ok(s['account'] == account and s['referrer'] == referrer, '店铺账号与中间人取自标记块')
        st, one = http('GET', f'/data/items/{it["id"]}.json')
        ok(st == 200 and one['item']['id'] == it['id'], '单件商品文件')
        _, srch = http('GET', '/data/search.json')
        ok(any(r['id'] == it['id'] for r in srch['items']), '搜索索引')

        step('核对：与浏览器同一份 verify.js，直接读链')
        open(f'{work}/verify.mjs', 'w').write(f'''import {{ createRequire }} from 'node:module';
const V = createRequire(import.meta.url)('{REPO}/web/verify.js');
const cat = await (await fetch('{SITE}/data/catalog.json')).json(), conf = await (await fetch('{SITE}/api/config')).json();
const it = cat.items.find(i => i.item === '{item}');
const r = await V.item(cat, conf, it, it.phases[0].listings[0], '{SITE}/');
const bad = structuredClone(it); bad.phases[0].amount = '1';
const r2 = await V.item(cat, conf, bad, bad.phases[0].listings[0], '{SITE}/');
console.log(JSON.stringify({{ r, r2 }}));
''')
        v = json.loads(sh('node', f'{work}/verify.mjs'))
        checks = {c['k']: c['ok'] for c in v['r']['checks']}
        ok(all(checks[k] is True for k in ('posted', 'doc', 'terms', 'fields', 'text', 'block', 'images', 'live')), f'八项全部相符：{checks}')
        ok(checks['fund'] is False, '测试账户没有押金：押金一项报 0')
        ok({c['k']: c['ok'] for c in v['r2']['checks']}['fields'] is False, '把目录里的金额改掉，「价格、期限与退款档位」即报不符')
        out = subprocess.run([a.bin, '--config', cfg, 'verify', '--catalog', f'{SITE}/data/catalog.json', '--images'], capture_output=True, text=True)
        ok(out.returncode == 0, 'akhuzan-market verify：从链上重建，逐字节一致，图片哈希相符')

        step('买家向店铺发咨询；库里读不到明文')
        buyer_key = '0x7c852118294e51e653712a81e05800f419141751be58f605c371e15141b007a6'
        buyer = sh('cast', 'wallet', 'address', buyer_key).lower()
        _, ch = http('POST', '/api/auth/challenge', {'address': buyer})
        _, bl = http('POST', '/api/auth/login', {'address': buyer, 'nonce': ch['nonce'], 'signature': sh('cast', 'wallet', 'sign', '--private-key', buyer_key, ch['message'])})
        ok(http('POST', '/api/conversations', {'item': it['id']}, bl['token'])[0] == 400, '账号还没认这把卖家钥：没有店铺收件箱')
        prof = json.load(open(f'{work}/data/public/profiles.json'))
        ok(account not in prof['accounts'], '也没有店铺资料')
        st, me = http('PUT', f'/api/me/sellers/{seller}', {}, tok)
        ok(st == 200 and me['sellers'] == [seller], '账号绑定这个卖家地址（卖家区的「绑定 Eravon 卖家地址」）')
        wait(lambda: seller in json.load(open(f'{work}/data/public/profiles.json'))['accounts'].get(account, {}).get('sellers', []), '店铺资料进 profiles.json')
        ok(http('GET', '/data/profiles.json')[1]['accounts'][account]['nickname'] == '验收小店', '店铺资料公开')
        st, conv = http('POST', '/api/conversations', {'item': it['id']}, bl['token'])
        ok(st == 200, '开会话')
        secret_text = '验收暗号-' + hashlib.sha256(os.urandom(8)).hexdigest()[:12]
        ok(http('POST', f'/api/conversations/{conv["id"]}/messages', {'text': secret_text}, bl['token'])[0] == 200, '买家发消息')
        _, th = http('GET', f'/api/conversations/{conv["id"]}', token=tok)
        ok(th['messages'][-1]['text'] == secret_text and http('GET', '/api/unread', token=tok)[1]['count'] == 0, '店铺账号读到明文，读后未读清零')
        blob = b''.join(open(os.path.join(f'{work}/data', f), 'rb').read() for f in os.listdir(f'{work}/data') if f.startswith('akhuzan-market.db'))
        ok(secret_text.encode() not in blob, '库文件里没有明文')

        step('会话导出为证据：整段记录带本站签名，命令行与浏览器同一份 verify.js 都核得过，改一个字即核不过')
        st, tr = http('GET', f'/api/conversations/{conv["id"]}/transcript', token=bl['token'])
        signer = http('GET', '/api/config')[1]['transcriptSigner']
        ok(st == 200 and tr['signer'] == signer and tr['timeline'][-1]['text'] == secret_text and tr['about'] == {'kind': 'item', 'id': it['id']}, '买家导出：全部消息、商品与签名地址')
        ok(http('GET', f'/api/conversations/{conv["id"]}/transcript', token=tok)[1]['timeline'] == tr['timeline'], '店铺账号导出的是同一段')
        ok(http('GET', f'/api/conversations/{conv["id"]}/transcript')[0] == 401, '不登录导不出')
        json.dump(tr, open(f'{work}/transcript.json', 'w'), ensure_ascii=False, indent=2)
        edited = json.loads(json.dumps(tr)); edited['timeline'][-1]['text'] += '。'
        json.dump(edited, open(f'{work}/transcript-edited.json', 'w'), ensure_ascii=False)
        out = subprocess.run([a.bin, '--config', cfg, 'evidence', 'verify', f'{work}/transcript.json'], capture_output=True, text=True)
        ok(out.returncode == 0 and out.stdout.startswith('VERIFIED') and secret_text not in out.stdout, '命令行核得过，不印消息')
        ok(subprocess.run([a.bin, '--config', cfg, 'evidence', 'verify', f'{work}/transcript-edited.json'], capture_output=True).returncode != 0, '改过的文件命令行核不过')
        open(f'{work}/transcript.mjs', 'w').write(f'''import {{ createRequire }} from 'node:module';
import {{ readFileSync }} from 'node:fs';
import * as secp from '{REPO}/web/vendor/noble-secp256k1.js';
const require = createRequire(import.meta.url);
require('{REPO}/web/keys.js'); const K = globalThis.AMKeys; K._use(secp);
const V = require('{REPO}/web/verify.js');
const read = f => JSON.parse(readFileSync('{work}/' + f, 'utf8'));
console.log(JSON.stringify([await V.transcript(read('transcript.json'), K), await V.transcript(read('transcript-edited.json'), K)]));
''')
        v = json.loads(sh('node', f'{work}/transcript.mjs'))
        ok(v[0] == {'ok': True, 'signer': signer} and v[1] == {'ok': False, 'why': 'digest'}, f'浏览器那份代码结论相同：{v}')

        step('MCP：AI 代理经标准输入输出读目录并核对')
        reqs = [{'jsonrpc': '2.0', 'id': 1, 'method': 'initialize', 'params': {'protocolVersion': '2024-11-05', 'capabilities': {}, 'clientInfo': {'name': 'e2e', 'version': '0'}}},
                {'jsonrpc': '2.0', 'method': 'notifications/initialized'},
                {'jsonrpc': '2.0', 'id': 2, 'method': 'tools/list'},
                {'jsonrpc': '2.0', 'id': 3, 'method': 'tools/call', 'params': {'name': 'search_items', 'arguments': {'query': '马克杯'}}},
                {'jsonrpc': '2.0', 'id': 4, 'method': 'tools/call', 'params': {'name': 'verify_item', 'arguments': {'id': it['id']}}}]
        mp = subprocess.run([a.bin, 'mcp', '--site', SITE, '--rpc', f'{CHAIN}={ANVIL}'], input='\n'.join(json.dumps(r) for r in reqs) + '\n', capture_output=True, text=True, timeout=120)
        ans = {r['id']: r for r in (json.loads(x) for x in mp.stdout.splitlines() if x.strip()) if 'id' in r}
        names = [t['name'] for t in ans[2]['result']['tools']]
        ok(len(names) == len(set(names)) and {'get_item', 'list_orders', 'search_items', 'verify_item', 'list_agents', 'get_quotes', 'make_listing_block', 'send_request'} <= set(names), f'{len(names)} 个工具，读目录、核对与替账号办事的都在')
        ok(it['id'] in ans[3]['result']['content'][0]['text'], 'search_items 找到这件商品')
        vt = json.loads(ans[4]['result']['content'][0]['text'])
        res = {c['check']: c['result'] for c in vt['checks']}
        ok(all(res[k] == 'ok' for k in ('posted', 'doc', 'terms', 'fields', 'text', 'block', 'images', 'live')), f'verify_item：{res}')

        step('中间人：审核通过后排出客户注记，签发脚本照比例高的先发')
        st, _ = http('GET', '/admin/referrals?status=queued', base=ADMIN)
        ok(st == 401, '管理口不带令牌即拒')
        ok(http('GET', '/admin/referrals?status=queued', token=admin_token)[0] == 404, '公开监听口上没有管理路由')
        st, q = http('GET', '/admin/referrals?status=queued', token=admin_token, base=ADMIN)
        ok(st == 200 and sorted((n['declaration'], n['client'], n['bps']) for n in q) == sorted([(decl_hi, seller, 5000), (decl_lo, seller, 1000)]), '两档声明各排一条，客户是卖家钥')
        tokf = f'{work}/admin-token'; open(tokf, 'w').write(admin_token); os.chmod(tokf, 0o600)
        signer = [sys.executable, os.path.join(REPO, 'tools/referral-signer'), '--server', ADMIN, '--token-file', tokf, '--data', f'{work}/guild-home', '--journal', f'{work}/journal.jsonl']
        dry = sh(*signer, '--galeed', 'galeed', '--dry-run').splitlines()
        ok(len(dry) == 2 and decl_hi in dry[0] and decl_lo in dry[1] and all('referral-client-add' in x and seller in x for x in dry), f'试跑只打印命令，50% 的在前：{dry[0][:60]}…')
        ok(len(http('GET', '/admin/referrals?status=queued', token=admin_token, base=ADMIN)[1]) == 2, '试跑不改队列')
        stub = f'{work}/galeed-stub'
        open(stub, 'w').write(f"""#!/bin/sh
# 代替真的 galeed：第一条链上还没有，发出去；第二条链上已经有了，没给交易
echo "$@" >> {work}/galeed-argv.log
case "$*" in
  referral-list*{decl_hi}*) echo '{{"ok":true,"clients":[],"unreadOn":[]}}' ;;
  referral-list*) echo '{{"ok":true,"clients":[{{"client":"{seller}","chain":{CHAIN},"id":"0x01","tx":null,"status":"live"}}],"unreadOn":[]}}' ;;
  *) echo '{{"ok":true,"txHash":"{sha(b"note tx")}"}}' ;;
esac
""")
        os.chmod(stub, 0o755)
        sr = subprocess.run(signer + ['--galeed', stub, '--once'], capture_output=True, text=True)
        ok(sr.returncode == 0, '签发脚本跑完一轮')
        _, done = http('GET', '/admin/referrals?status=done', token=admin_token, base=ADMIN)
        by = {n['declaration']: n for n in done}
        ok(by[decl_hi]['tx'] == sha(b'note tx') and by[decl_lo]['tx'] is None and len(done) == 2, '第一条记下交易哈希，第二条链上已有，不再发')
        ok(open(f'{work}/galeed-argv.log').read().splitlines()[1].startswith(f'referral-client-add --data {work}/guild-home --declaration {decl_hi} --client {seller}'), '传给 galeed 的参数')
        ok(http('GET', '/admin/referrals?status=queued', token=admin_token, base=ADMIN)[1] == [], '队列已空，再跑不会重发')

        step('加密备份：做一份、验证、恢复到新目录')
        st, bk = http('POST', '/admin/backup', body={}, token=admin_token, base=ADMIN)
        ok(st == 200 and bk.get('file') and bk.get('sha256'), f'备份 {bk.get("file")}')
        bfile = os.path.join(f'{work}/data/backups', os.path.basename(bk['file']))
        ok(hashlib.sha256(open(bfile, 'rb').read()).hexdigest() == bk['sha256'] and oct(os.stat(bfile).st_mode & 0o777) == '0o600', '校验和相符，文件只有本人可读')
        ok(secret_text.encode() not in open(bfile, 'rb').read() and b'SQLite format' not in open(bfile, 'rb').read(), '备份文件是密文')
        sh(a.bin, '--config', cfg, 'backup', 'verify', bfile)
        sh(a.bin, '--config', cfg, 'backup', 'restore', bfile, '--into', f'{work}/restored')
        ok(os.path.exists(f'{work}/restored/akhuzan-market.db') and os.path.exists(f'{work}/restored/img/{img}.jpg'), '恢复出库与图片')
        bad = bytearray(open(bfile, 'rb').read()); bad[len(bad) // 2] ^= 1; open(f'{work}/tampered.bak', 'wb').write(bad)
        ok(subprocess.run([a.bin, '--config', cfg, 'backup', 'verify', f'{work}/tampered.bak'], capture_output=True).returncode != 0, '改动一个字节，验证即失败')

        if a.no_revoke:
            print(f'\n停在下架之前：{SITE}/item.html?id={it["id"]}'); return
        step('卖家在链上下架，目录里随之消失')
        sh('cast', 'send', LOGIC, 'revoke(address,bytes32)', seller, terms_hash, '--private-key', SELLER_KEY, '--rpc-url', ANVIL)
        def off_now():
            st, ls = http('GET', f'/api/seller/{seller}/listings')
            x = next((x for x in ls if x['termsHash'] == terms_hash), None) if st == 200 else None
            return x if x and x['onSale'] is False and x['settling'] is True else None
        wait(off_now, 'the revocation above the settled head', 20)
        ok(True, '卖家中心当即显示未在售、确认中')
        rpc('anvil_mine', ['0x5'])
        wait(lambda: not listed(), 'the item to leave catalog.json', 60)
        ok(True, '已从目录里消失')
        st, ls = http('GET', f'/api/seller/{seller}/listings')
        ok(next(x for x in ls if x['termsHash'] == terms_hash)['onSale'] is False, '卖家中心显示未在售')
        print('\n全流程通过')
    finally:
        cleanup()


def _try(f):
    try: return f()
    except Exception: return None


if __name__ == '__main__':
    main()
