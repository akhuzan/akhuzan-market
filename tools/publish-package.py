#!/usr/bin/env python3
"""验收用：在本机分叉链上代替 Eravon 卖家席，把上架页下载的商品包发上公告板。

读包里的 product.json，照 Eravon 的形制拼出条款与上架文档（商品说明 = 名称 + 说明正文（带市场标记块）+ 图片引用块），
用 anvil 出厂的测试账户发一笔公告板交易。只在 tools/e2e-fork.py 起的那条分叉链上用；不分期的商品。

用法：python3 tools/publish-package.py akhuzan-xxxxxxxx.zip [--set price=13] [--key <测试私钥>] [--rpc http://127.0.0.1:8546]
--set 在发布前改掉 product.json 里的一项（值按 JSON 读），用来看「与商品包不符」是什么样。
"""
import argparse, importlib.util, json, os, sys, time, zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
spec = importlib.util.spec_from_file_location('e2e_fork', os.path.join(HERE, 'e2e-fork.py'))
E = importlib.util.module_from_spec(spec)
spec.loader.exec_module(E)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('zip')
    ap.add_argument('--set', action='append', default=[], metavar='KEY=JSON')
    ap.add_argument('--key', default=E.SELLER_KEY)
    ap.add_argument('--rpc', default=E.ANVIL)
    a = ap.parse_args()
    with zipfile.ZipFile(a.zip) as z:
        p = json.loads(z.read('product.json'))
    if p.get('format') != 'akhuzan.market.package/1': sys.exit('不是 akhuzan.market.package/1 的商品包')
    if p.get('phases'): sys.exit('这个脚本只发不分期的商品')
    if E.CHAIN not in p['chains']: sys.exit(f'商品包没有选链号 {E.CHAIN}')
    for kv in a.set:
        k, v = kv.split('=', 1)
        p[k] = json.loads(v)
    seller = E.sh('cast', 'wallet', 'address', a.key).lower()
    goods = p['name'] + '\n\n' + p['description'] + '\n\n' + p['goodsRefs']
    head = f'{p["deliveryDays"]} 天内交付 · 交付后 {p["confirmDays"]} 天内确认'
    ladder = [{'buyerBps': round(t['pct'] * 100), 'feeBearer': 0 if t['pct'] == 0 else 1, 'note_md': t['when'], 'sellerBps': 10000 - round(t['pct'] * 100)} for t in p['tiers']]
    guilds = [{'amanahHash': E.sha(b'amanah'), 'pointer': f'galeed:guild:{E.CHAIN}:{E.GUILD}', 'quoteHash': E.sha(b'quote')}]
    now = int(time.time())
    order = {'amount': str(round(p['price'] * 1_000_000)), 'buyerMayOpen': False, 'confirmWindow': p['confirmDays'] * 86400, 'deliveryWindow': p['deliveryDays'] * 86400, 'expiry': now + 90 * 86400,
             'ladder': [{k: r[k] for k in ('buyerBps', 'feeBearer', 'sellerBps')} for r in ladder], 'nonce': time.time_ns() // 1000, 'openWindow': p.get('openWindowSeconds') or 86400, 'sellerFund': seller, 'sellerKey': seller, 'sellerPayout': seller}
    terms = {'v': 'eravon.terms/1', 'chainId': E.CHAIN, 'logic': E.LOGIC, 'token': E.USDC, 'sellerKey': seller, 'sellerPayout': seller, 'sellerFund': seller, 'amount': order['amount'],
             'deliveryWindow': order['deliveryWindow'], 'confirmWindow': order['confirmWindow'], 'openWindow': order['openWindow'], 'buyerMayOpen': False,
             'goods_md': goods, 'delivery_md': head + ('\n\n' + p['deliveryNotes'] if p.get('deliveryNotes') else ''), 'ladder': ladder, 'judges': [], 'guilds': guilds, 'nonce': order['nonce'], 'expiry': order['expiry']}
    md = '```eravon.terms/1\n' + E.canon(terms) + '\n```\n'
    terms_hash = E.sha(md.encode())
    listing = {'v': 'eravon.listing/1', 'chainId': E.CHAIN, 'token': E.USDC, 'logic': E.LOGIC, 'proxyCodeHash': E.PCH, 'terms': {'hash': terms_hash, 'inline_md': md}, 'order': order, 'judges': [],
               'guilds': [dict(g, seq=1, panelHash=E.sha(b'panel'), sig='0x') for g in guilds]}
    doc = E.canon(listing).encode()
    tx = json.loads(E.sh('cast', 'send', E.BOARD, 'post(bytes32,bytes)', terms_hash, '0x' + doc.hex(), '--private-key', a.key, '--rpc-url', a.rpc, '--json'))
    if tx['status'] not in ('0x1', 1): sys.exit('公告板交易失败')
    print(json.dumps({'seller': seller, 'termsHash': terms_hash, 'tx': tx['transactionHash'], 'block': int(tx['blockNumber'], 16)}))


if __name__ == '__main__':
    main()
