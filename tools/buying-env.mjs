#!/usr/bin/env node
// 代购流程的本机环境：一条模拟链（JSON-RPC，按真实时间出块）加一台读它的服务器，数据放在临时目录里。
// 模拟链认得公告板的上架、订单开案与各步事件，够 akhuzan-market 走完整条代购流程；不分叉、不联网、没有真钱真钥。
//
//   import { start } from './buying-env.mjs'      验收脚本用（tools/e2e-buying-ui.mjs）
//   node tools/buying-env.mjs [--port 8758] [--bin <程序>] [--demo]    起着不退，--demo 先放好一套例子，浏览器里看
import { spawn, execFileSync } from 'node:child_process';
import { createServer } from 'node:http';
import { createHash, randomBytes } from 'node:crypto';
import { writeFileSync, mkdirSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { temp } from './temp.mjs';
import '../web/keys.js';

export const REPO = dirname(dirname(fileURLToPath(import.meta.url)));
const BOARD = '0x62d4040839c4d4b9480f0fb60028b257acef6420', LOGIC = '0xaabe2b547b555d08c26ad09cec4d9436bd5c2f80';
const PCH = '0x231091139f91a9d0914d6e477cb7b93aaac3dc3bbffd0cf452fe6f1fd0cf5519';
const CODE = '0x363d3d373d3d3d363d73aabe2b547b555d08c26ad09cec4d9436bd5c2f805af43d82803e903d91602b57fd5bf3';
const REGISTRY = '0x5da2894fc5260832330305f50f948401b3c904d8', USDC = '0x833589fcd6edb6e08f4c7c32d4f71b54bda02913', GUILD = '0x86d87a330940576b3d33e09add32542412b45931', CHAIN = 8453;
export const SELLER = '0x' + 'a1'.repeat(20), BUYER = '0x' + 'b2'.repeat(20);
const sleep = ms => new Promise(r => setTimeout(r, ms));
const keccak = s => execFileSync('cast', ['keccak', s], { encoding: 'utf8' }).trim();
const sha = b => '0x' + createHash('sha256').update(b).digest('hex');
const pad = h => String(h).replace(/^0x/, '').toLowerCase().padStart(64, '0'), word = n => pad(BigInt(n).toString(16));
/* 订单实例的地址由案号推出（CREATE2，公共部署器，指向标准合约的代理），站上只认站在这个地址上的单；付款回执所指那张单的案号是订单各项的 EIP-712 结构哈希 */
const { keccak256, unhex, hex } = globalThis.AMKeys, kec = h => '0x' + hex(keccak256(unhex(h.replace(/^0x/, '')))), kecs = s => kec(Buffer.from(s).toString('hex'));
const PROXY = kec('3d602d80600a3d3981f3363d3d373d3d3d363d73' + LOGIC.slice(2) + '5af43d82803e903d91602b57fd5bf3');
const orderAt = id => '0x' + kec('ff4e59b44847b379578588920ca78fbf26c0b4956c' + id.slice(2) + PROXY.slice(2)).slice(26);
const OUTCOME = 'Outcome(uint16 buyerBps,uint16 sellerBps,uint8 feeBearer)', OFFER = 'Offer(address sellerKey,address judge,address guild,address sellerPayout,address sellerFund,address token,uint256 amount,uint32 deliveryWindow,uint32 confirmWindow,uint32 openWindow,bool buyerMayOpen,Outcome[] ladder,bytes32 termsHash,bytes32 amanahHash,bytes32 quoteHash,uint256 nonce,uint256 expiry)', ORDER = 'OrderTerms(Offer offer,address buyerKey,address buyerPayout,uint64 openBy,address prev)';
function caseOf(t, termsHash, receipt) {
  const r = JSON.parse(Buffer.from(receipt.slice('eravon-receipt:'.length), 'base64url')), g = t.guilds[r.candidate], enc = (...v) => kec(v.map(x => typeof x === 'string' ? pad(x) : word(x)).join(''));
  const rungs = kec(t.ladder.map(x => enc(kecs(OUTCOME), x.buyerBps, x.sellerBps, x.feeBearer).slice(2)).join(''));
  const offer = enc(kecs(OFFER + OUTCOME), t.sellerKey, '0x', g.pointer.split(':').pop(), t.sellerPayout, t.sellerFund, t.token, +t.amount, t.deliveryWindow, t.confirmWindow, t.openWindow, +t.buyerMayOpen, rungs, termsHash, g.amanahHash, g.quoteHash, t.nonce, t.expiry);
  return enc(kecs(ORDER + OFFER + OUTCOME), offer, r.buyerKey, r.buyerPayout, r.openBy, r.prev);
}
const canon = o => JSON.stringify(o, (k, v) => v && typeof v === 'object' && !Array.isArray(v) ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0)) : v);

/* 一张单的条款在交易入参里的样子：cancel 与 init 的第一个参数 OrderTerms，照 ABI 编码 */
function inputOf(t, termsHash, receipt) {
  const r = JSON.parse(Buffer.from(receipt.slice('eravon-receipt:'.length), 'base64url')), g = t.guilds[r.candidate], w = v => typeof v === 'string' ? pad(v) : word(v);
  return '0xf00dcafe' + [64, 0, 5 * 32, r.buyerKey, r.buyerPayout, r.openBy, r.prev, t.sellerKey, '0x', g.pointer.split(':').pop(), t.sellerPayout, t.sellerFund, t.token, +t.amount, t.deliveryWindow, t.confirmWindow, t.openWindow, +t.buyerMayOpen, 17 * 32, termsHash, g.amanahHash, g.quoteHash, t.nonce, t.expiry,
    t.ladder.length, ...t.ladder.flatMap(x => [x.buyerBps, x.sellerBps, x.feeBearer])].map(w).join('');
}

/* 模拟链：两秒一块，第 1000 块是此刻 */
function chain() {
  const T = { posted: keccak('Posted(address,bytes32,bytes32,bytes)'), opened: keccak('Opened(bytes32,address,address,address,uint256,bytes32)'), claimed: keccak('DeliveryClaimed(bytes32)'), revoked: keccak('Revoked(address,bytes32)'), closed: keccak('Closed(uint8,uint256,uint256,uint256,uint256)'), disputed: keccak('Disputed()'), committed: keccak('Committed(bytes32,address,bytes32)'), ruled: keccak('Ruled(uint64,bytes32)') };
  const t0 = Math.floor(Date.now() / 1000) - 2000, latest = () => Math.floor((Date.now() / 1000 - t0) / 2), timeOf = b => t0 + 2 * b;
  const logs = [], orders = new Map(), gone = new Set(), ended = new Map(), stagesOf = new Map(), held = new Map(), inputs = new Map(); let seq = 0, allowed = 500_000_000;
  const status = keccak('status()').slice(0, 10), seatOf = keccak('seatOf(bytes32,uint64)').slice(0, 10), bal = '0x70a08231', alw = '0xdd62ed3e';
  const push = (address, topics, data) => { const block = latest() + 1, tx = '0x' + pad((++seq).toString(16)); logs.push({ address, topics, data, block, i: logs.filter(l => l.block === block).length, tx }); return tx; };
  const q = n => '0x' + n.toString(16), many = v => v == null ? null : [].concat(v).map(x => x.toLowerCase());
  /* 继任簿：一把钥现在由哪一把接续；没换过的答它自己 */
  const BOOK = '0x3db7c505dd25361f1a66f6c5bd96b48df27f668c', heir = keccak('current(address)').slice(0, 10), heirs = new Map();
  const call = (to, data) => {
    if (to === BOOK && data.startsWith(heir)) { const k = '0x' + data.slice(-40); return '0x' + pad(heirs.get(k) || k); }
    const o = orders.get(to);
    if (ended.has(to) && data.startsWith(status)) return '0x' + [ended.get(to), ...Array(15).fill(0)].map(word).join('');
    if (data.startsWith(bal) && ended.has('0x' + data.slice(-40))) return '0x' + word(0);
    if (o && data.startsWith(status)) return '0x' + [o.claimed ? 2 : 1, 1, 0, 0, 0, 0, o.claimed || 0, ...Array(9).fill(0)].map(word).join('');
    if (!o && data.startsWith(status)) return '0x';
    if (o && data.startsWith(seatOf)) return '0x' + [word(32), ...Array.from({ length: 16 }, (_, i) => word(i === 6 ? o.at : i === 15 ? 512 : 0)), word(5), ...[BUYER, SELLER, SELLER, BUYER, SELLER].map(pad)].join('');
    if (to === LOGIC && data.startsWith('0xe46e3846')) return '0x' + word(gone.has('0x' + data.slice(-64)) ? 1 : 0);
    if (data.startsWith(alw)) return '0x' + word(allowed);
    if (data.startsWith(bal)) { const who = '0x' + data.slice(-40); return '0x' + word(held.has(who) ? held.get(who) : 500_000_000); }
    return null;
  };
  const rpc = ({ id, method, params: p }) => {
    const top = latest(), ok = result => ({ jsonrpc: '2.0', id, result });
    const show = l => ({ address: l.address, topics: l.topics, data: l.data, blockNumber: q(l.block), logIndex: q(l.i), transactionHash: l.tx, blockTimestamp: q(timeOf(l.block)), removed: false });
    switch (method) {
      case 'eth_chainId': return ok(q(CHAIN));
      case 'eth_blockNumber': return ok(q(top));
      case 'eth_maxPriorityFeePerGas': return ok(q(1_000_000));
      case 'eth_getBlockByNumber': { const b = p[0] === 'latest' ? top : parseInt(p[0], 16); return ok(b > top ? null : { number: q(b), timestamp: q(timeOf(b)), baseFeePerGas: q(5_000_000) }); }
      case 'eth_getCode': return ok(orders.has(p[0].toLowerCase()) || ended.has(p[0].toLowerCase()) ? CODE : '0x');
      case 'eth_getLogs': { const f = p[0], a = many(f.address), t = many((f.topics || [])[0]), from = parseInt(f.fromBlock, 16), to = f.toBlock === 'latest' ? top : parseInt(f.toBlock, 16); return ok(logs.filter(l => l.block >= from && l.block <= Math.min(to, top) && (!a || a.includes(l.address)) && (!t || t.includes(l.topics[0]))).map(show)); }
      case 'eth_getTransactionByHash': return ok(inputs.has(p[0]) ? { hash: p[0], input: inputs.get(p[0]) } : null);
      case 'eth_getTransactionReceipt': { const l = logs.filter(x => x.tx === p[0]); return ok(l.length ? { status: '0x1', transactionHash: p[0], logs: l.map(show) } : null); }
      case 'eth_call': { const r = call(p[0].to.toLowerCase(), p[0].data.toLowerCase()); return r ? ok(r) : { jsonrpc: '2.0', id, error: { code: 3, message: 'execution reverted' } }; }
      default: return { jsonrpc: '2.0', id, error: { code: -32601, message: 'method not found' } };
    }
  };
  return {
    T, rpc, latest,
    /* 商品包里的一份草稿 → 条款与上架文档 → 公告板的一条 Posted，与 Eravon 卖家席同形 */
    publish(p, { days = 90, seller = SELLER } = {}) {
      if (p.ladder) p = { ...p, deliveryDays: +p.t1 + (+(p.t1h || 0)) / 24 + (+(p.t1m || 0)) / 1440, confirmDays: +p.t2 + (+(p.t2h || 0)) / 24 + (+(p.t2m || 0)) / 1440, openWindowSeconds: p.openWindow, deliveryNotes: p.deliveryNote, tiers: p.ladder.map(t => ({ pct: +t.pct, when: t.name })), series: p.seriesId ? { id: p.seriesId, stage: +p.stage, stages: +p.stages } : null };
      /* 分期：后一期的开案期限由前一期推出，与 Eravon 同一条算式（行会轨；候选应答 1 天、裁决 7 天） */
      if (p.series) { const k = p.series.id, b = stagesOf.get(k); if (p.series.stage > 1 && b) p.openWindowSeconds = Math.max(p.openWindowSeconds, b.open + 3 * (2 * 86400 + b.t1) + b.t2 + 7 * 86400 + 1); stagesOf.set(k, { open: p.openWindowSeconds, t1: Math.round(p.deliveryDays * 86400), t2: Math.round(p.confirmDays * 86400) }); }
      const goods = [p.name, p.description, p.goodsRefs].filter(Boolean).join('\n\n'), amount = String(Math.round(p.price * 1e6)), now = Math.floor(Date.now() / 1000), nonce = Date.now() * 1000 + (++seq);
      const ladder = p.tiers.map(t => ({ buyerBps: Math.round(t.pct * 100), feeBearer: t.pct === 0 ? 0 : 1, note_md: t.when, sellerBps: 10000 - Math.round(t.pct * 100) }));
      const guilds = [{ amanahHash: sha('amanah'), pointer: `galeed:guild:${CHAIN}:${GUILD}`, quoteHash: sha('quote') }];
      const order = { amount, buyerMayOpen: false, confirmWindow: Math.round(p.confirmDays * 86400), deliveryWindow: Math.round(p.deliveryDays * 86400), expiry: now + days * 86400, ladder: ladder.map(({ note_md, ...r }) => r), nonce, openWindow: p.openWindowSeconds, sellerFund: seller, sellerKey: seller, sellerPayout: seller };
      const { ladder: _, ...plain } = order;
      const terms = { v: 'eravon.terms/1', chainId: CHAIN, logic: LOGIC, token: USDC, ...plain, ...(p.goodsPrivate ? { goodsHash: sha(goods) } : { goods_md: goods }), delivery_md: `${p.deliveryDays < 1 ? Math.round(p.deliveryDays * 24) + ' 小时' : p.deliveryDays + ' 天'}内交付 · 交付后 ${p.confirmDays} 天内确认` + (p.deliveryNotes ? '\n\n' + p.deliveryNotes : ''), ladder, judges: [], guilds, ...(p.series ? { series: p.series } : {}) };
      const md = '```eravon.terms/1\n' + canon(terms) + '\n```\n', hash = sha(md);
      const doc = Buffer.from(canon({ v: 'eravon.listing/1', chainId: CHAIN, token: USDC, logic: LOGIC, proxyCodeHash: PCH, terms: { hash, inline_md: md }, order, judges: [], guilds: guilds.map(g => ({ ...g, seq: 1, panelHash: sha('panel'), sig: '0x' })) }));
      const body = Buffer.alloc(Math.ceil(doc.length / 32) * 32); doc.copy(body);
      push(BOARD, [T.posted, '0x' + pad(seller), hash, sha(doc)], '0x' + word(32) + word(doc.length) + body.toString('hex'));
      return { termsHash: hash, amount, goodsSha: sha(goods), terms };
    },
    /* 某个地址上有多少 USDC（最小单位）；卖家授权给合约的押金 */
    hold(at, units) { held.set(at.toLowerCase(), units); },
    allow(units) { allowed = units; },
    /* 没开过案就了结的单：4 买家撤单，0 过了开案期限、货款已退 */
    end(at, phase) { ended.set(at.toLowerCase(), phase); },
    /* 买家付过款、没开案就撤了：链上有退款记录，条款在那笔交易的入参里 */
    withdraw({ termsHash, amount, terms }, receipt, cause = 4) {
      const a = orderAt(caseOf(terms, termsHash, receipt)), tx = push(a, [keccak('Refunded(uint8)')], '0x' + word(cause));
      push(USDC, [keccak('Transfer(address,address,uint256)'), '0x' + pad(a), '0x' + pad(BUYER)], '0x' + word(amount)); logs[logs.length - 1].tx = tx; inputs.set(tx, inputOf(terms, termsHash, receipt)); ended.set(a, 4);
      return a;
    },
    /* 买家付款、卖家开案；给了付款回执，开的就是回执所指的那张单 */
    open({ termsHash, amount, terms }, receipt) {
      const id = receipt ? caseOf(terms, termsHash, receipt) : '0x' + randomBytes(32).toString('hex'), a = orderAt(id);
      orders.set(a, { at: Math.floor(Date.now() / 1000) });
      push(a, [T.opened, id, '0x' + pad(SELLER), '0x' + pad(BUYER)], '0x' + pad('0') + word(amount) + termsHash.slice(2));
      return a;
    },
    /* 卖家在 Eravon 里发出和解：贴在公告板上，键是案号 */
    settle(a, bps, days = 5) {
      const id = logs.find(l => l.address === a && l.topics[0] === T.opened).topics[1], doc = Buffer.from(canon({ buyerBps: bps, chainId: CHAIN, expiry: Math.floor(Date.now() / 1000) + days * 86400, instance: a, sig: '0x', v: 'eravon.settle/1' })), body = Buffer.alloc(Math.ceil(doc.length / 32) * 32); doc.copy(body);
      push(BOARD, [T.posted, '0x' + pad(SELLER), id, sha(doc)], '0x' + word(32) + word(doc.length) + body.toString('hex'));
    },
    /* 在 Eravon 里换了钥 */
    succeed(old, next) { heirs.set(old.toLowerCase(), next.toLowerCase()); },
    /* 行会在 Galeed 登记合约上公布一份文书（分成声明、客户登记）：返回它的编号 */
    paper(v) { const doc = Buffer.from(JSON.stringify(v)), id = kec(doc.toString('hex')); push(REGISTRY, [keccak('Published(address,bytes32,bytes)'), '0x' + pad(GUILD), id], '0x' + word(32) + word(doc.length) + Buffer.concat([doc, Buffer.alloc((32 - doc.length % 32) % 32)]).toString('hex')); return id; },
    revoke(termsHash) { gone.add(termsHash); push(LOGIC, [T.revoked, '0x' + pad(SELLER), termsHash], '0x'); },
    /* 卖家提交交付 */
    deliver(a) { const o = orders.get(a); if (o) o.claimed = Math.floor(Date.now() / 1000); push(a, [T.claimed], '0x' + randomBytes(32).toString('hex')); },
    /* 买家申请退款；一方把证据的哈希留在链上；判官裁决 */
    dispute(a) { push(a, [T.disputed], '0x'); },
    commit(a, by) { push(a, [T.committed, '0x' + 'ca'.repeat(32), '0x' + pad(by)], '0x' + 'ab'.repeat(32)); },
    rule(a, rung) { push(a, [T.ruled], '0x' + word(rung) + '09'.repeat(32)); },
    close(a, amount, outcome = 1) { push(a, [T.closed], '0x' + [outcome, 0, amount, 0, 0].map(word).join('')); },
    /* 卖家全额退款 */
    refund(a, amount) { push(a, [T.closed], '0x' + [0, amount, 0, 0, 0].map(word).join('')); },
  };
}

/* origin 与 browserRpc：应用在手机里以正式站的地址打开这台服务器时用（android/tools/dev.mjs） */
export async function start({ port = 18760, bin = join(REPO, 'target/release/akhuzan-market'), log = false, origin = null, browserRpc = null, extra = '' } = {}) {
  const out = {}, c = chain(), nodePort = port + 1, dir = temp('akhuzan-buying-');
  const node = createServer((req, res) => {
    const h = { 'access-control-allow-origin': '*', 'access-control-allow-headers': '*', 'content-type': 'application/json' };
    if (req.method === 'OPTIONS') { res.writeHead(204, h); return res.end(); }
    if (req.method === 'GET') { res.writeHead(200, h); return res.end(JSON.stringify(out.who || null)); } // --demo 的两个账号，页面的控制台里取来登录
    let b = ''; req.on('data', d => { b += d; }); req.on('end', () => { let v; try { v = JSON.parse(b); } catch (e) { res.writeHead(400, h); return res.end(); } res.writeHead(200, h); res.end(JSON.stringify(Array.isArray(v) ? v.map(c.rpc) : c.rpc(v))); });
  }).listen(nodePort, '127.0.0.1');
  mkdirSync(join(dir, 'data'), { mode: 0o700 });
  const url = `http://127.0.0.1:${nodePort}/`, site = `http://127.0.0.1:${port}`;
  writeFileSync(join(dir, 'config.toml'), `data_dir = "${dir}/data"\nweb_dir = "${REPO}/web"\nlisten = "127.0.0.1:${port}"\nclient_ip_header = "x-visitor"\nsite_origin = "${origin || site}"\nsecret = "${randomBytes(32).toString('hex')}"\ntrading = true\nbuyer_proofs = true\neravon_login = true\neravon_open = true\neravon_update = true\n${process.env.FONTS ? `fonts_dir = "${process.env.FONTS}"\n` : ''}
[chains.base]\nid = ${CHAIN}\nname = "Base"\nname_zh = "Base"\nshort = "Base"\nshort_zh = "Base"\nexplorer = "https://basescan.org"\nusdc = "${USDC}"\nlogs = ["${url}"]\nrpc = ["${url}"]\nbrowser_rpc = ["${browserRpc || url}"]\nboard_from = 1\nlogic_from = 1\nconfirmations = 1\npoll_secs = 1\ntip_poll_ms = 500\nop_stack = true\n${extra}`);
  const srv = spawn(bin, ['--config', join(dir, 'config.toml'), 'run'], { stdio: log ? 'inherit' : ['ignore', 'ignore', 'pipe'] });
  let said = ''; if (srv.stderr) srv.stderr.on('data', d => { said += d; });
  const stop = () => { srv.kill(); node.close(); node.closeAllConnections && node.closeAllConnections(); };
  for (let i = 0; ; i++) { try { if ((await fetch(site + '/api/config')).ok) break; } catch (e) { } if (i > 240 || srv.exitCode != null) { stop(); throw new Error('服务器没起来\n' + said); } await sleep(150); }
  const cli = (...a) => execFileSync(bin, ['--config', join(dir, 'config.toml'), ...a], { encoding: 'utf8' });
  return Object.assign(out, { site, dir, chain: c, cli, stop, seller: SELLER, said: () => said });
}

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
  const env = await start({ port: +arg('--port', 8758), bin: arg('--bin'), log: false });
  console.log(env.site, env.dir);
  process.on('SIGTERM', () => { env.stop(); process.exit(0); });
  if (process.argv.includes('--demo')) { const { demo } = await import('./buying-demo.mjs'); env.who = await demo(env); console.log('例子放好了'); }
}
