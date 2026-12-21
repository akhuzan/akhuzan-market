#!/usr/bin/env python3
"""量出 Eravon 各步操作实际用了多少 gas、交易有多大，供 src/fees.rs 的那张表对照。

读一条链上标准合约的历史（公开数据）：公告板的发布、标准合约记下的开案，以及每个订单
实例自己的事件；逐笔取回执与交易本身，按「这笔交易做了什么」归类，报出每一类的笔数、
gas 用量的中位数与最大值、交易字节数的中位数。合约换代之后重跑一遍，把表改成新数。

    python3 tools/gas-measure.py --chain sepolia [--last 400000]

只发只读的 JSON-RPC 请求。
"""
import argparse, json, statistics, subprocess, time

BOARD = '0x62d4040839c4d4b9480f0fb60028b257acef6420'
LOGIC = '0x63c2c2a4b21ad15d68f2a42e746fedb1d8470875'
CHAINS = {
    'mainnet': ('https://logs.galeed.xyz/mainnet', 'https://ethereum-rpc.publicnode.com', 26_496_127),
    'optimism': ('https://logs.galeed.xyz/optimism', 'https://optimism-rpc.publicnode.com', 160_086_552),
    'base': ('https://logs.galeed.xyz/base', 'https://base-rpc.publicnode.com', 70_877_536),
    'sepolia': ('https://logs.galeed.xyz/sepolia', 'https://ethereum-sepolia-rpc.publicnode.com', 12_010_682),
}
# topic0 → 这笔交易算哪一步
EVENTS = {
    'Posted(address,bytes32,bytes32,bytes)': 'post',
    'Revoked(address,bytes32)': 'revoke',
    'Opened(bytes32,address,address,address,uint256,bytes32)': 'open',
    'DeliveryClaimed(bytes32)': 'claim',
    'Confirmed()': 'confirm',
    'Disputed()': 'dispute',
    'Settled(uint16)': 'settle',
    'Refunded(uint8)': 'refund',
}


def keccak(b):
    # 纯 Python 的 keccak-256：本工具不引第三方包
    RC = [0x0000000000000001, 0x0000000000008082, 0x800000000000808A, 0x8000000080008000, 0x000000000000808B, 0x0000000080000001,
          0x8000000080008081, 0x8000000000008009, 0x000000000000008A, 0x0000000000000088, 0x0000000080008009, 0x000000008000000A,
          0x000000008000808B, 0x800000000000008B, 0x8000000000008089, 0x8000000000008003, 0x8000000000008002, 0x8000000000000080,
          0x000000000000800A, 0x800000008000000A, 0x8000000080008081, 0x8000000000008080, 0x0000000080000001, 0x8000000080008008]
    ROT = [[0, 36, 3, 41, 18], [1, 44, 10, 45, 2], [62, 6, 43, 15, 61], [28, 55, 25, 21, 56], [27, 20, 39, 8, 14]]
    M = (1 << 64) - 1
    rol = lambda x, n: ((x << n) | (x >> (64 - n))) & M if n else x
    rate = 136
    p = bytearray(b) + b'\x01' + b'\x00' * ((-len(b) - 2) % rate) + b'\x80' if (len(b) + 1) % rate else bytearray(b) + b'\x81'
    s = [[0] * 5 for _ in range(5)]
    for off in range(0, len(p), rate):
        for i in range(rate // 8):
            s[i % 5][i // 5] ^= int.from_bytes(p[off + 8 * i: off + 8 * i + 8], 'little')
        for rnd in range(24):
            c = [s[x][0] ^ s[x][1] ^ s[x][2] ^ s[x][3] ^ s[x][4] for x in range(5)]
            d = [c[(x - 1) % 5] ^ rol(c[(x + 1) % 5], 1) for x in range(5)]
            s = [[s[x][y] ^ d[x] for y in range(5)] for x in range(5)]
            t = [[0] * 5 for _ in range(5)]
            for x in range(5):
                for y in range(5):
                    t[y][(2 * x + 3 * y) % 5] = rol(s[x][y], ROT[x][y])
            s = [[t[x][y] ^ ((~t[(x + 1) % 5][y]) & t[(x + 2) % 5][y]) for y in range(5)] for x in range(5)]
            s[0][0] ^= RC[rnd]
    return b''.join(s[i % 5][i // 5].to_bytes(8, 'little') for i in range(4))


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('--chain', default='sepolia', choices=sorted(CHAINS))
    ap.add_argument('--last', type=int, default=0, help='只看最近这么多个块；不给即从合约部署起')
    ap.add_argument('--sample', type=int, default=30, help='每一类取最近的多少笔（默认 30）')
    ap.add_argument('--usdc', default='', help='结算币的地址；给了才量付款那一笔')
    ap.add_argument('--json', action='store_true')
    a = ap.parse_args()
    logs_url, rpc_url, start = CHAINS[a.chain]

    def call(url, method, params):
        # 经 curl 发：系统自带的证书库它认得，不必给 Python 另配
        body = json.dumps({'jsonrpc': '2.0', 'id': 1, 'method': method, 'params': params})
        out = json.loads(subprocess.run(['curl', '-sS', '--max-time', '90', '-H', 'content-type: application/json', '-A', 'gas-measure', '--data', body, url],
                                        check=True, capture_output=True, text=True).stdout)
        if 'error' in out:
            raise SystemExit(f'{method}: {out["error"]}')
        return out['result']

    topic = {('0x' + keccak(sig.encode()).hex()): step for sig, step in EVENTS.items()}
    latest = int(call(rpc_url, 'eth_blockNumber', []), 16)
    lo = max(start, latest - a.last) if a.last else start
    rng = {'fromBlock': hex(lo), 'toBlock': hex(latest)}
    board = call(logs_url, 'eth_getLogs', [dict(rng, address=BOARD)])
    # 开案事件由各订单实例自己发，按主题在全链上找（日志索引答得了这种问法）
    t_open = next(t for t, st in topic.items() if st == 'open')
    opened = call(logs_url, 'eth_getLogs', [dict(rng, topics=[[t_open]])])
    # 订单实例：Opened 的第三个主题之后的数据里带着实例地址；稳妥起见从每条 Opened 的交易回执里找出发事件的合约
    # 每一类只取最近的若干笔：历史上有几千笔，逐笔取回执太慢，中位数用不着那么多
    def recent(logs, step):
        hs = []
        for lg in sorted(logs, key=lambda l: int(l['blockNumber'], 16), reverse=True):
            if topic.get(lg['topics'][0]) == step and lg['transactionHash'] not in hs:
                hs.append(lg['transactionHash'])
            if len(hs) >= a.sample:
                break
        return hs
    txs = {}
    for step in ('post', 'revoke'):
        for h in recent(board, step):
            txs.setdefault(h, set()).add(step)
    opens = recent(opened, 'open')
    for h in opens:
        txs.setdefault(h, set()).add('open')
    # 订单实例：发出开案事件的那个合约
    instances = {lg['address'].lower() for lg in opened if lg['transactionHash'] in opens}
    # 这些实例上的各步：按主题一次读回全链的实例事件，只留这些实例的
    step_topics = [t for t, st in topic.items() if st not in ('post', 'revoke', 'open')]
    for frm in range(lo, latest + 1, 150_000):  # 索引之外的主题，日志索引一次至多答 20 万块
        for lg in call(logs_url, 'eth_getLogs', [{'fromBlock': hex(frm), 'toBlock': hex(min(latest, frm + 149_999)), 'topics': [step_topics]}]):
            if lg['address'].lower() in instances:
                txs.setdefault(lg['transactionHash'], set()).add(topic[lg['topics'][0]])
    # 付款：结算币转进实例地址的那一笔，在开案之前不远处（实例部署之前就到账）。只量几单
    if a.usdc:
        t_transfer = '0x' + keccak(b'Transfer(address,address,uint256)').hex()
        at = {lg['address'].lower(): int(lg['blockNumber'], 16) for lg in opened}
        for inst in sorted(instances)[:8]:
            pad = '0x' + '0' * 24 + inst[2:]
            try:
                for lg in call(rpc_url, 'eth_getLogs', [{'fromBlock': hex(at[inst] - 3000), 'toBlock': hex(at[inst]), 'address': a.usdc, 'topics': [t_transfer, None, pad]}]):
                    txs.setdefault(lg['transactionHash'], set()).add('pay')
            except (SystemExit, subprocess.CalledProcessError):
                pass
    rows, missed = {}, 0
    for h, steps in txs.items():
        rc = tx = None
        for _ in range(3):  # 公共节点偶尔答空
            rc = rc or call(rpc_url, 'eth_getTransactionReceipt', [h])
            tx = tx or call(rpc_url, 'eth_getTransactionByHash', [h])
            if rc and tx:
                break
            time.sleep(1)
        if not (rc and tx):
            missed += 1
            continue
        name = '+'.join(sorted(steps))
        size = (len(tx['input']) - 2) // 2
        rows.setdefault(name, []).append((int(rc['gasUsed'], 16), size, int(rc.get('l1Fee', '0x0'), 16), h))
    out = {}
    for name, v in sorted(rows.items()):
        gas = sorted(x[0] for x in v)
        out[name] = {'n': len(v), 'gasMedian': int(statistics.median(gas)), 'gasMax': gas[-1], 'inputMedian': int(statistics.median(x[1] for x in v)), 'sample': v[-1][3]}
    if a.json:
        print(json.dumps({'chain': a.chain, 'from': lo, 'to': latest, 'instances': len(instances), 'steps': out}, indent=1))
    else:
        print(f'{a.chain}: blocks {lo}..{latest}, {len(instances)} order instances, {len(txs)} transactions' + (f', {missed} unread' if missed else ''))
        for name, r in out.items():
            print(f'  {name:22} n={r["n"]:4}  gas median {r["gasMedian"]:8}  max {r["gasMax"]:8}  input {r["inputMedian"]:6} bytes  e.g. {r["sample"]}')


if __name__ == '__main__':
    main()
