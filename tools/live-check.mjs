#!/usr/bin/env node
// 对着一台在跑的正式服务器做一遍接口全检：公开数据、安全头、两个钱包账号的登录与资料、图片、
// 代购声明（运营方审核通过）、代购请求与会话、未读数、代理令牌、MCP、举报与管理口、清理。
// 不发任何链上交易。审核与停用走服务器上的命令行（经 ssh）。
//
//   ssh -N -L 18750:127.0.0.1:8750 -L 18751:127.0.0.1:8751 <主机> &
//   node tools/live-check.mjs --site http://127.0.0.1:18750 --admin http://127.0.0.1:18751 --ssh <主机>
//
// 管理口令牌经 ssh 从服务器的环境文件里读，只放在内存里。跑完把建过的账号、声明、会话一并删掉。
import { execFileSync, spawn } from 'node:child_process';
import { readFileSync, writeFileSync, mkdtempSync, rmSync } from 'node:fs';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import * as secp from '../web/vendor/noble-secp256k1.js';

const REPO = dirname(dirname(fileURLToPath(import.meta.url)));
const require = createRequire(import.meta.url);
require('../web/keys.js');
const K = globalThis.AMKeys; K._use(secp);
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const SITE = arg('--site', 'http://127.0.0.1:18750'), ADMIN = arg('--admin', 'http://127.0.0.1:18751'), HOST = arg('--ssh');
const BIN = arg('--bin', join(REPO, 'target/release/akhuzan-market'));
if (!HOST) { console.error('用法：node tools/live-check.mjs --site <经隧道的站点> --admin <经隧道的管理口> --ssh <主机>'); process.exit(2); }
const sleep = ms => new Promise(r => setTimeout(r, ms));
const step = m => console.log('·', m);
const ok = (c, m) => { if (!c) { console.error('FAILED:', m); throw new Error(m); } console.log('  ✓', m); };
const remote = (...a) => execFileSync('ssh', [HOST, ...a], { encoding: 'utf8' });
// 服务器上的运营命令，经安装脚本装好的 akhuzan-market-admin（带上服务的配置、机密与用户）
const cli = (...a) => remote(`akhuzan-market-admin ${a.map(x => `'${x}'`).join(' ')}`);

async function http(method, path, { body, token, raw, type, base = SITE, headers = {} } = {}) {
  const h = Object.assign({}, headers);
  if (token) h.authorization = 'Bearer ' + token;
  let b;
  if (raw) { b = raw; h['content-type'] = type; } else if (body !== undefined) { b = JSON.stringify(body); h['content-type'] = 'application/json'; }
  const r = await fetch(base + path, { method, headers: h, body: b });
  const t = await r.text();
  let j = null; try { j = JSON.parse(t); } catch (e) { }
  return { status: r.status, body: j, text: t, headers: r.headers };
}
async function wallet(label) {
  const k = await K.generate();
  const c = await http('POST', '/api/auth/challenge', { body: { address: k.address } });
  const sig = await K.signPersonal(k.priv, c.body.message);
  const l = await http('POST', '/api/auth/login', { body: { address: k.address, nonce: c.body.nonce, signature: sig } });
  ok(l.status === 200 && l.body.token, `${label}：钱包签名登录 ${k.address.slice(0, 10)}…`);
  return { address: k.address, token: l.body.token };
}
async function until(what, f, secs = 60) { const t = Date.now(); for (;;) { const v = await f(); if (v) return v; if (Date.now() - t > secs * 1000) throw new Error('等不到：' + what); await sleep(1000); } }

const made = { accounts: [], addresses: [], agentKey: null };
function wipe() {
  // 删账号之后，对方那边的会话、举报、审核结论仍在库里：按这次的地址与键删掉。
  // 上传的那张图片不再被引用，服务器的例行清理会在九十天后删掉它的文件。
  const addrs = made.addresses.map(x => x.toLowerCase());
  if (!addrs.length) return;
  remote(`setpriv --reuid=akhuzan-market --regid=akhuzan-market --clear-groups python3 - <<'PY'
import sqlite3
c = sqlite3.connect('/var/lib/akhuzan-market/akhuzan-market.db', timeout=10)
a = ${JSON.stringify(addrs)}
q = ','.join('?' * len(a))
with c:
    ids = [r[0] for r in c.execute(f'SELECT id FROM conversations WHERE lower(buyer) IN ({q}) OR lower(seller) IN ({q})', a + a)]
    for i in ids:
        for t in ('messages', 'requests', 'shot_links'):
            c.execute(f'DELETE FROM {t} WHERE conversation = ?', (i,))
        c.execute('DELETE FROM conversations WHERE id = ?', (i,))
    c.execute(f'DELETE FROM reports WHERE lower(reporter) IN ({q})', a)
    c.execute('DELETE FROM agent_reviews WHERE key = ?', (${JSON.stringify(made.agentKey || '')},))
PY`);
}
let code = 1;
try {
  step('公开的页面、数据与安全头');
  const home = await http('GET', '/');
  const csp = home.headers.get('content-security-policy') || '';
  ok(home.status === 200 && /default-src 'self'/.test(csp) && /frame-ancestors 'none'/.test(csp), '首页 200，带内容安全策略');
  ok(home.headers.get('x-content-type-options') === 'nosniff' && home.headers.get('referrer-policy') === 'same-origin' && !!home.headers.get('permissions-policy'), 'nosniff、同源引用、权限策略都在');
  ok(/og:title/.test(home.text) && /og:image/.test(home.text), '分享预览标签');
  ok(/og:image" content="[^"]+\/og\.png\?v=[0-9a-f]{16}"/.test(home.text), '分享图的地址带内容摘要');
  for (const p of ['/en/', '/item.html', '/agents.html', '/start.html', '/seller-start.html', '/sell.html', '/legal.html', '/rulings.html', '/orders.html', '/me.html', '/llms.txt', '/manifest.webmanifest', '/sw.js', '/og.png', '/data.html', '/api/rank/source'])
    ok((await http('GET', p)).status === 200, `${p} 200`);
  const cfg = (await http('GET', '/api/config')).body;
  ok(cfg.sample === false && cfg.siteOrigin.startsWith('https://') && Object.keys(cfg.rpc).sort().join() === '1,10,8453', `正式模式，站点 ${cfg.siteOrigin}，三条链给浏览器的节点都在`);
  const h = (await http('GET', '/api/health')).body;
  for (const id of ['1', '10', '8453']) ok(h.chains[id] && h.chains[id].behind <= 40 && h.chains[id].tip >= h.chains[id].latest - 5, `链 ${id}：已落定到 ${h.chains[id].head}，落后 ${h.chains[id].behind} 块，链头层读到 ${h.chains[id].tip}`);
  const live = (await http('GET', '/api/chains/live')).body;
  ok(live.chains.length === 3 && live.chains.every(c => ['pay', 'confirm', 'post', 'open', 'claim'].every(k => /^\d+\.\d{6}$/.test(c.steps[k].usd || ''))), '三条链的实时费用都有，美元六位小数：' + live.chains.map(c => `${c.chain} 付款 $${c.steps.pay.usd}`).join('，'));
  for (const f of ['catalog', 'agents', 'stops', 'rulings', 'state', 'stock', 'reviews']) {
    const r = await http('GET', `/data/${f}.json`);
    ok(r.status === 200 && r.body && (r.body.format || '').startsWith('akhuzan.market.'), `/data/${f}.json：${r.body.format}`);
  }
  const cat = (await http('GET', '/data/catalog.json')).body;
  ok(!cat.sample && Array.isArray(cat.items), `目录：${cat.items.length} 件商品，不是样张`);
  const nf = await http('GET', '/api/nope');
  ok(nf.status === 404 && nf.body && nf.body.error, '未知接口 404，答 JSON');

  step('两个钱包账号：资料、头像、图片');
  const A = await wallet('代购'); made.accounts.push(A); made.addresses.push(A.address);
  const B = await wallet('买家'); made.accounts.push(B); made.addresses.push(B.address);
  const me = await http('PUT', '/api/me', { token: A.token, body: { nickname: '验收代购', bio: '正式服务器验收用，稍后删除', city: '杭州' } });
  ok(me.status === 200 && me.body.nickname === '验收代购', '改店铺资料');
  const jpg = readFileSync(join(REPO, 'sample/photos/i17-1.jpg'));
  const up = await http('POST', '/api/images', { token: A.token, raw: jpg, type: 'image/jpeg' });
  ok(up.status === 200 && /^[0-9a-f]{64}$/.test(up.body.sha256), '上传商品图片');
  const big = (await http('GET', `/img/${up.body.sha256}-960.webp`)).status, orig = (await http('GET', `/img/${up.body.sha256}.jpg`)).status;
  ok(big === 200 && orig === 200, '图片的原图与缩图都能取到');
  const av = await http('PUT', '/api/me/avatar', { token: A.token, raw: jpg, type: 'image/jpeg' });
  ok(av.status === 200 && av.body.avatar, '设店铺头像');
  const bav = await http('PUT', '/api/me/buyer-avatar', { token: B.token, raw: jpg, type: 'image/jpeg' });
  ok(bav.status === 200, '设买家头像');
  ok((await http('POST', '/api/images', { token: A.token, raw: Buffer.from('not a picture'), type: 'image/jpeg' })).status === 400, '不是 JPEG 的拒收');

  step('代购声明：提交、运营方审核通过、进代购名单');
  const d = await http('PUT', '/api/me/agent', { token: A.token, body: { platforms: ['jd'], rule: '标价的 8% 起', proofs: ['waybill'], cap: 3000 } });
  ok(d.status === 200 && d.body.agent.review.result === 'pending' && d.body.agent.cap === 3000, '声明待审，每单上限 3000 元');
  made.agentKey = d.body.agent.key;
  ok(cli('agent', 'list', '--status', 'pending').includes(made.agentKey), '服务器命令行的待审清单里有它');
  cli('agent', 'pass', made.agentKey);
  const listed = await until('代购名单', async () => ((await http('GET', '/data/agents.json')).body.agents || []).find(a => a.account === A.address));
  ok(listed.cap === 3000 && listed.nickname === '验收代购', '审核通过后进了公开的代购名单');

  step('账号的记录与排序');
  const rk = await http('POST', '/api/rank', { body: {} });
  ok(rk.status === 200 && Array.isArray(rk.body.ids) && rk.body.now > 0 && /^\d{4}-\d\d-\d\d$/.test(rk.body.day), '访客拿得到商品的次序');
  const ra = await http('POST', '/api/rank/agents', { token: B.token, body: { platforms: ['jd'] } });
  ok(ra.status === 200 && ra.body.accounts.includes(A.address), '代购名单的次序里有刚通过的那位');
  ok((await http('POST', '/api/rank/agents', { body: { platforms: ['no-such-platform'] } })).body.accounts.length === 0, '不接的平台筛掉');
  const src = await http('GET', '/api/rank/source');
  ok(src.status === 200 && /akhuzan\.rank\/1/.test(src.text), '排序源码公开可读');
  const r0 = await http('GET', '/api/me/records', { token: B.token });
  ok(r0.status === 200 && r0.body.account === B.address && r0.body.local === false && r0.body.fav.length === 0, '新账号的记录是空的，由服务器排');
  const seller = '0x' + '12'.repeat(20);
  ok((await http('PUT', '/api/me/follow/' + seller, { token: B.token })).body.follow[0] === seller, '关注记在账号上');
  const r1 = await http('PUT', '/api/me/records', { token: B.token, body: { local: true, tz: 'Asia/Shanghai' } });
  ok(r1.body.local === true && r1.body.hist.length === 0 && r1.body.follow.length === 1 && r1.body.tz === 'Asia/Shanghai', '改用自定义排序：服务器不留浏览记录，关注与时区照旧');
  ok((await http('PUT', '/api/me/records', { token: B.token, body: { local: false } })).body.local === false, '改回服务器推荐');
  ok((await http('DELETE', '/api/me/follow/' + seller, { token: B.token })).body.follow.length === 0, '取消关注');
  const ru = await http('PUT', '/api/me/rules', { token: B.token, body: { format: 'akhuzan.rules/1', name: '验收', items: { priceMax: 100, hideSellers: [seller.toUpperCase().replace('0X', '0x')] }, standard: { depositMin: 500 } } });
  ok(ru.status === 200 && ru.body.rules.items.hideSellers[0] === seller && ru.body.rules.standard.onFail === 'mark', '我的规则存成规范形');
  ok((await http('PUT', '/api/me/rules', { token: B.token, body: { format: 'akhuzan.rules/1', code: 'x' } })).status === 400, '规则里放不进别的东西');
  ok((await http('GET', '/api/me/records', { token: B.token })).body.rules.name === '验收', '规则跟着账号的记录');
  ok((await http('DELETE', '/api/me/rules', { token: B.token })).body.rules === null, '恢复默认');
  ok((await http('GET', '/api/me/records')).status === 401, '不登录读不到记录');

  step('推广登记');
  const rfAddr = B.address, rfOther = '0x' + '34'.repeat(20);
  ok((await http('PUT', '/api/me/promoter', { token: B.token, body: { address: rfOther } })).status === 403, '没有证明归自己的地址登记不了');
  const rf = await http('PUT', '/api/me/promoter', { token: B.token, body: { address: rfAddr } });
  ok(rf.status === 200 && rf.body.promoter.address === rfAddr && rf.body.promoter.bound === true && rf.body.promoter.declarations.length === 0 && rf.body.promoter.sellers === 0, '登记后有自己的记录，尚无声明');
  ok(rf.body.promoter.accounts === 0 && rf.body.promoter.orders === 0 && rf.body.promoter.due === '0', '卡片上的数字：账号、订单、应得分成都从零起');
  ok((await http('PUT', '/api/me/promoter', { token: A.token, body: { address: rfAddr } })).status === 403, '别人的地址登记不了');
  ok(cli('referrer', 'list', '--status', 'pending').split('\n').some(l => l.includes(rfAddr) && l.includes('promoter')), '服务器命令行的清单里有它，标为推广人');
  ok(!JSON.stringify((await http('GET', '/data/catalog.json')).body).includes(rfAddr.slice(2)), '推广人的地址不进公开目录');
  ok((await http('DELETE', '/api/me/promoter', { token: B.token })).body.promoter === null, '撤回登记');
  const rb = await http('PUT', '/api/me/records', { token: B.token, body: { referredBy: rfOther } });
  ok(rb.body.referredBy === rfOther && (await http('PUT', '/api/me/records', { token: B.token, body: { referredBy: '0x' + '56'.repeat(20) } })).body.referredBy === rfOther, '账号记下带它来的推广人，只记第一个');
  for (const p of ['/fees.html', '/promote.html', '/en/fees.html', '/en/promote.html']) ok((await http('GET', p)).status === 200, `${p} 200`);

  step('代购请求与会话');
  const figures = await http('PUT', '/api/me/agent/terms', { token: A.token, body: { paused: true, fee: { bps: 800, min: '20' } } });
  ok(figures.status === 200 && figures.body.agent.review.result === 'pass', '代购改加价、暂停接单，不用重新审核');
  const send = () => http('POST', '/api/requests', { token: B.token, body: { agents: [A.address], links: [{ url: 'https://item.jd.com/100012043978.html', spec: '黑色', qty: 2 }], city: '成都', note: '验收' } });
  ok((await send()).status === 400, '暂停接单时请求发不过去'); await http('PUT', '/api/me/agent/terms', { token: A.token, body: { paused: false } });
  const rq = await send(), rq2 = await send();
  ok(rq.status === 200 && rq2.status === 200 && rq.body[0].id === rq2.body[0].id && rq.body[0].ref !== rq2.body[0].ref, '买家发出两次代购请求，进同一个会话');
  const convA = await until('代购看到请求', async () => ((await http('GET', '/api/conversations', { token: A.token })).body || []).find(c => c.agent === A.address));
  const got = (await http('GET', '/api/requests', { token: A.token })).body;
  ok(!!convA && got.length === 2 && got[0].request.links[0].qty === 2 && !got[0].declined, '代购看到两条请求，规格与数量都在');
  ok((await http('POST', `/api/requests/${rq2.body[0].ref}/decline`, { token: A.token, body: { note: '验收' } })).status === 200 && (await http('GET', '/api/requests', { token: B.token })).body.find(r => r.ref === rq2.body[0].ref).declined, '代购不接其中一条，买家看得到');
  const bu = await http('GET', '/api/buying', { token: B.token }); ok(bu.status === 200 && bu.body.orders.length === 0 && bu.body.parcels.length === 0, '代购订单与包裹读得到（链上还没有，答空）');
  const unreadA = (await http('GET', '/api/unread', { token: A.token })).body;
  ok(unreadA && JSON.stringify(unreadA).match(/[1-9]/), '代购有未读');
  const sent = await http('POST', `/api/conversations/${convA.id}/messages`, { token: A.token, body: { text: '收到，稍后报价。' } });
  ok(sent.status === 200, '代购回一句');
  const readB = await until('买家读到回复', async () => {
    const list = (await http('GET', '/api/conversations', { token: B.token })).body || [];
    for (const c of list) { const r = await http('GET', `/api/conversations/${c.id}`, { token: B.token }); if ((r.body.messages || []).some(m => m.text === '收到，稍后报价。')) return r.body; }
    return null;
  });
  ok(!!readB, '买家在会话里读到回复');
  const C = await wallet('旁人'); made.accounts.push(C); made.addresses.push(C.address);
  ok([403, 404].includes((await http('GET', `/api/conversations/${convA.id}`, { token: C.token })).status), '会话只给双方，旁人读不到');
  const q = await http('GET', `/api/quotes?ref=${rq.body[0].ref},${rq2.body[0].ref}`);
  ok(q.status === 200 && Array.isArray(q.body.quotes), '按请求编号读报价（链上还没有，答空）');

  step('会话导出为证据');
  const V = require('../web/verify.js');
  const signer = (await http('GET', '/api/config')).body.transcriptSigner;
  const tr = await http('GET', `/api/conversations/${convA.id}/transcript`, { token: B.token });
  ok(tr.status === 200 && tr.body.signer === signer && tr.body.about.kind === 'agent' && tr.body.timeline.some(e => e.type === 'request')
    && tr.body.timeline.some(e => e.type === 'message' && e.from === 'seller' && e.text === '收到，稍后报价。'), '买家导出整段会话：请求、回复与签名地址');
  ok((await V.transcript(tr.body, K)).ok === true, '与浏览器同一份 verify.js 核得过');
  const edited = structuredClone(tr.body); edited.timeline.at(-1).text += '。';
  ok((await V.transcript(edited, K)).why === 'digest', '改一个字即核不过');
  ok([403, 404].includes((await http('GET', `/api/conversations/${convA.id}/transcript`, { token: C.token })).status), '旁人导不出');
  const said = execFileSync('ssh', [HOST, 'f=$(mktemp) && cat > $f && chmod 644 $f && akhuzan-market-admin evidence verify $f; rm -f $f'], { encoding: 'utf8', input: JSON.stringify(tr.body) });
  ok(said.startsWith('VERIFIED') && !said.includes('稍后报价'), '服务器上的命令行核得过，不印消息');

  step('代理令牌与 MCP');
  const tk = await http('POST', '/api/me/tokens', { token: B.token, body: { label: '验收' } });
  ok(tk.status === 200 && /^amk_[0-9a-f]{64}$/.test(tk.body.token), '建一枚代理令牌');
  ok((await http('GET', '/api/me', { token: tk.body.token })).status === 200, '令牌能读账号');
  ok([401, 403].includes((await http('PUT', '/api/me', { token: tk.body.token, body: { nickname: 'x' } })).status), '令牌改不了资料');
  const dir = mkdtempSync(join(tmpdir(), 'akhuzan-live-')), tf = join(dir, 'token');
  writeFileSync(tf, tk.body.token, { mode: 0o600 });
  const mcp = spawn(BIN, ['mcp', '--site', SITE, '--token-file', tf]);
  let buf = ''; const answers = [];
  mcp.stdout.on('data', c => { buf += c; let i; while ((i = buf.indexOf('\n')) >= 0) { const l = buf.slice(0, i); buf = buf.slice(i + 1); if (l.trim()) answers.push(JSON.parse(l)); } });
  const ask = (id, method, params) => mcp.stdin.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n');
  ask(1, 'initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'live-check', version: '1' } });
  ask(2, 'tools/list', {});
  ask(3, 'tools/call', { name: 'market_info', arguments: {} });
  ask(4, 'tools/call', { name: 'list_agents', arguments: { platforms: ['jd'] } });
  ask(5, 'tools/call', { name: 'my_account', arguments: {} });
  await until('MCP 的五个答复', async () => answers.length >= 5, 30);
  mcp.kill(); rmSync(dir, { recursive: true, force: true });
  const by = id => answers.find(a => a.id === id);
  ok(by(2).result.tools.length === 31, 'MCP：31 个工具');
  ok(!by(3).result.isError && by(4).result.content[0].text.includes(A.address), 'MCP：读到站点信息，代购名单里有这位代购');
  ok(by(5).result.content[0].text.includes(B.address), 'MCP：凭令牌读到自己的账号');
  ok((await http('DELETE', `/api/me/tokens/${tk.body.id}`, { token: B.token })).status === 200, '吊销令牌');
  ok([401, 403].includes((await http('GET', '/api/me', { token: tk.body.token })).status), '吊销后令牌失效');

  step('举报与管理口');
  const adminToken = remote(`grep '^AKHUZAN_MARKET_ADMIN_TOKEN=' /etc/akhuzan-market/akhuzan-market.env | cut -d= -f2`).trim();
  const rp = await http('POST', '/api/reports', { token: B.token, body: { kind: 'shop', target: A.address, reason: 'other', note: '验收用举报' } });
  ok(rp.status === 200, '买家举报一家店铺');
  ok((await http('GET', '/admin/health', { base: ADMIN })).status === 401, '管理口不带令牌拒绝');
  const rl = await http('GET', '/admin/reports', { base: ADMIN, token: adminToken });
  const mine = (rl.body || []).find(r => r.target.toLowerCase() === A.address.toLowerCase());
  ok(rl.status === 200 && mine, '管理口读到这条举报');
  ok((await http('POST', `/admin/reports/${mine.id}`, { base: ADMIN, token: adminToken, body: { status: 'closed' } })).status === 200, '管理口结掉这条举报');
  const bk = await http('POST', '/admin/backup', { base: ADMIN, token: adminToken });
  ok(bk.status === 200, '管理口立即备份一份');

  step('停用名单');
  cli('stop', 'add', A.address, '--note', '验收');
  await until('停用后离开代购名单', async () => !((await http('GET', '/data/agents.json')).body.agents || []).some(a => a.account === A.address));
  ok(((await http('GET', '/data/stops.json')).body.stops || []).some(s => s.address === A.address), '停用后离开代购名单，进了公开的停用名单');
  cli('stop', 'remove', A.address);
  await until('撤销停用', async () => !((await http('GET', '/data/stops.json')).body.stops || []).some(s => s.address === A.address));
  ok(true, '撤销停用');

  step('清理：撤回声明，删掉两个账号');
  ok((await http('DELETE', '/api/me/agent', { token: A.token })).status === 200, '撤回代购声明');
  for (const x of made.accounts) ok((await http('DELETE', '/api/me', { token: x.token })).status === 200, `删掉账号 ${x.address.slice(0, 10)}…`);
  made.accounts = [];
  ok(!((await http('GET', '/data/agents.json')).body.agents || []).some(a => a.account === A.address), '代购名单里不再有它');
  wipe();
  ok(true, '库里这次留下的会话、举报与审核结论一并删掉');
  console.log('\n正式服务器接口全检通过');
  code = 0;
} catch (e) {
  console.error(e.message);
  for (const x of made.accounts) { try { await http('DELETE', '/api/me', { token: x.token }); } catch (e2) { } }
  try { wipe(); } catch (e2) { console.error('清理没做完：', e2.message); }
}
process.exit(code);
