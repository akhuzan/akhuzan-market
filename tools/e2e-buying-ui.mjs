#!/usr/bin/env node
// 验收：代购的整条链路，从界面走到底。环境由 tools/buying-env.mjs 起（本机模拟链加一台临时服务器），不联网。
//
//   node tools/e2e-buying-ui.mjs [--bin <akhuzan-market>] [--shots <存截图的目录>]
//
// 代购：声明（加价写成数字）→ 审核通过 → 运费表、禁寄物品、暂停接单
// 买家：两件商品的请求单（规格、数量、单价、截图）→ 估价与估运费 → 发出
// 代购：一件一张货款单，运价从运费表带出 → 买家付款开案 → 更新进度到入库
// 买家：我的包裹里勾两件申请合箱 → 代购开运费单（按约定运价算好）→ 付款 → 寄出、查物流、签收
// 另有：不接这次请求、运费高于约定的拦下与标出、付过的不能再付、再买一次、停用、手机宽度与英文
import { spawn } from 'node:child_process';
import { mkdtempSync, mkdirSync, writeFileSync } from 'node:fs';
import { inflateRawSync } from 'node:zlib';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { start, REPO, SELLER } from './buying-env.mjs';

const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const SHOTS = arg('--shots'), J = JSON.stringify, sleep = ms => new Promise(r => setTimeout(r, ms));
const CHROME = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const step = m => console.log('·', m), ok = (c, m) => { if (!c) { console.error('FAILED:', m); throw new Error(m); } console.log('  ✓', m); };
const env = await start({ port: 20000 + process.pid % 20000, bin: arg('--bin', join(REPO, 'target/debug/akhuzan-market')) }), SITE = env.site;
const cp = 9000 + process.pid % 900, chrome = spawn(CHROME, ['--headless=new', `--remote-debugging-port=${cp}`, `--user-data-dir=${mkdtempSync(join(tmpdir(), 'bk-'))}`, '--no-first-run', '--no-default-browser-check', '--hide-scrollbars', 'about:blank'], { stdio: 'ignore' });
let code = 1;
async function tab() {
  let t; for (let i = 0; i < 60 && !t; i++) { try { t = await (await fetch(`http://127.0.0.1:${cp}/json/version`)).json(); } catch (e) { await sleep(150); } }
  const ws = new WebSocket(t.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r);
  let id = 0, sid; const waiting = new Map(), errs = [];
  ws.onmessage = m => { const d = JSON.parse(m.data); if (d.id) { waiting.get(d.id)?.(d); waiting.delete(d.id); } else if (d.method === 'Runtime.exceptionThrown') errs.push(d.params.exceptionDetails.exception?.description?.slice(0, 300)); };
  const raw = (method, params = {}, s) => new Promise(r => { const i = ++id; waiting.set(i, r); ws.send(J({ id: i, method, params, ...(s ? { sessionId: s } : {}) })); });
  const ctx = (await raw('Target.createBrowserContext')).result.browserContextId, target = (await raw('Target.createTarget', { url: 'about:blank', browserContextId: ctx })).result.targetId;
  sid = (await raw('Target.attachToTarget', { targetId: target, flatten: true })).result.sessionId;
  const cdp = (m, p) => raw(m, p, sid), ev = async x => { const r = await cdp('Runtime.evaluate', { expression: x, awaitPromise: true, returnByValue: true }); if (r.result.exceptionDetails) throw new Error(x.slice(0, 120) + ' → ' + J(r.result.exceptionDetails.exception?.description || r.result.exceptionDetails).slice(0, 400)); return r.result.result.value; };
  for (const d of ['Page', 'Runtime']) await cdp(d + '.enable'); await cdp('Emulation.setFocusEmulationEnabled', { enabled: true });
  await cdp('Browser.setDownloadBehavior', { behavior: 'deny' });
  await cdp('Emulation.setDeviceMetricsOverride', { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false });
  const until = async (what, x, secs = 15) => { const at = Date.now(); for (;;) { const v = await ev(x).catch(() => null); if (v) return v; if (Date.now() - at > secs * 1000) { console.error(await ev(`(document.querySelector('.sheet') || document.querySelector('main')).innerText.slice(0, 1500)`).catch(() => ''), errs); throw new Error('等不到：' + what); } await sleep(80); } };
  const text = q => ev(`(document.querySelector(${J(q)}) || {}).innerText || ''`), has = (q, s, secs) => until(`${q} 里的「${s}」`, `((document.querySelector(${J(q)}) || {}).innerText || '').replace(/\\s+/g, ' ').includes(${J(s)})`, secs);
  const click = q => ev(`(() => { const b = document.querySelector(${J(q)}); if (!b || b.disabled) throw new Error('没有这枚键 ' + ${J(q)}); b.click(); })()`);
  const press = (q, t) => ev(`(() => { const b = [...document.querySelectorAll(${J(q)})].find(x => x.textContent.trim() === ${J(t)}); if (!b || b.disabled) throw new Error('没有这枚键 ' + ${J(t)}); b.click(); })()`);
  const set = o => ev(`(() => { for (const [q, v] of Object.entries(${J(o)})) { const e = document.querySelector(q); if (!e) throw new Error('没有 ' + q); e.value = v; e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); } })()`);
  const go = async (path, ready) => { await cdp('Page.navigate', { url: 'about:blank' }); await cdp('Page.navigate', { url: SITE + path }); await until(path, `location.origin === ${J(SITE)} && document.readyState === 'complete' && !!window.AM && !!document.body.innerText.trim() && document.fonts.status === 'loaded'${ready ? ` && (${ready})` : ''}`); };
  const shot = async (name, w = 1280, h = 900) => { if (!SHOTS) return; mkdirSync(SHOTS, { recursive: true }); await cdp('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: w < 500 ? 2 : 1, mobile: w < 500 }); await sleep(350); ok(await ev(`document.documentElement.scrollWidth <= innerWidth + 1`), `${name} 宽 ${w} 不横向溢出`);
    const lm = (await cdp('Page.getLayoutMetrics')).result.cssContentSize, r = await cdp('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true, clip: { x: 0, y: 0, width: w, height: Math.min(lm.height, 2600), scale: 1 } }); writeFileSync(join(SHOTS, `${name}-${w}.png`), Buffer.from(r.result.data, 'base64')); await cdp('Emulation.setDeviceMetricsOverride', { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false }); };
  const api = (m, p, b) => ev(`fetch('/api${p}', { method: '${m}', headers: { 'content-type': 'application/json', authorization: 'Bearer ' + JSON.parse(localStorage.getItem('am.session')) }, body: ${b ? J(J(b)) : 'undefined'} }).then(async r => ({ status: r.status, body: await r.json().catch(() => null) }))`);
  const signUp = async name => { await go('/'); const a = await ev(`(async () => { const k = await AMKeys.generate(), j = (p, b) => fetch('/api' + p, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(b) }).then(r => r.json()), ch = await j('/auth/challenge', { address: k.address }), r = await j('/auth/login', { address: k.address, nonce: ch.nonce, signature: await AMKeys.signPersonal(k.priv, ch.message) }); localStorage.setItem('am.session', JSON.stringify(r.token)); return r.account.address; })()`); await api('PUT', '/me', name); return a; };
  /* 点「下载商品包」，从页面里取出包的 product.json */
  const pack = async () => { await ev(`(() => { window.__zip = null; const make = URL.createObjectURL.bind(URL); URL.createObjectURL = b => { if (b && b.type === 'application/zip') window.__zip = b; return make(b); }; document.getElementById('dl').click(); })()`);
    const b64 = await until('商品包', `window.__zip && window.__zip.arrayBuffer().then(b => btoa(String.fromCharCode(...new Uint8Array(b))))`, 6).catch(async e => { console.error('表单没过：', await ev(`[...document.querySelectorAll('.err.on')].map(e => e.textContent).join(' | ')`)); throw e; });
    const z = Buffer.from(b64, 'base64'); if (z.readUInt32LE(0) !== 0x04034b50) throw new Error('不是 zip'); const m = z.readUInt16LE(8), n = z.readUInt32LE(18), at = 30 + z.readUInt16LE(26) + z.readUInt16LE(28), raw_ = z.subarray(at, at + n); return JSON.parse((m ? inflateRawSync(raw_) : raw_).toString()); };
  return { cdp, ev, until, text, has, click, press, set, go, shot, api, signUp, pack, errs };
}
try {
  const A = await tab(), B = await tab();
  const agent = await A.signUp({ nickname: '木棉代购' }), buyer = await B.signUp({ buyerNickname: '旅人' });
  await A.api('PUT', '/me/sellers/' + SELLER);

  step('代购：加价写成数字，不写补充说明也能提交；通过后填运费表与禁寄物品');
  await A.go('/seller-agent.html', `!!document.querySelector('#ag-fee')`);
  ok((await A.text('#sagent')).includes('暂无请求'), '还没有请求');
  await A.ev(`(() => { const b = document.getElementById('sagent'); b.querySelector('input[value=jd]').click(); b.querySelector('input[value=taobao]').click(); document.getElementById('ag-abroad').click(); b.querySelector('#ag-dests input[value=JP]').click(); b.querySelector('#ag-dests input[value=US]').click(); })()`);
  await A.press('#sagent .form .btn.primary', '提交声明'); await A.has('#sagent .err.on', '尚未填写加价');
  await A.set({ '#ag-fee': '8', '#ag-min': '20', '#ag-cap': '3000' }); await A.press('#sagent .form .btn.primary', '提交声明');
  await A.has('#sagent', '待审核'); const key = (await A.api('GET', '/me')).body.agent.key; env.cli('agent', 'pass', key);
  await A.go('/seller-agent.html', `!!document.querySelector('#ag-rates')`); await A.has('#sagent', '已通过'); ok((await A.ev(`document.getElementById('ag-fee').value + '|' + document.getElementById('ag-min').value`)) === '8|20', '加价读回来');
  await A.press('#ag-rates .btn', '添加运价'); await A.ev(`document.querySelector('.sheet input[value=JP]').click()`);
  await A.set({ '#rt-first': '0.5', '#rt-firstp': '12', '#rt-step': '0.5' }); await A.click('#rt-save'); await A.has('.sheet .err.on', '运价不完整');
  await A.shot('a1-rate-sheet'); await A.shot('a1-rate-sheet', 375, 760);
  await A.set({ '#rt-stepp': '4.5', '#rt-vol': '6000', '#rt-d1': '4', '#rt-d2': '7' }); await A.click('#rt-save'); await A.has('#ag-rates', '首重 0.5 kg 12 USDC，续重每 0.5 kg 4.5 USDC');
  await A.press('#ag-bans .btn', '添加说明'); await A.set({ '#bn-to': 'JP', '#bn-text': '含肉制品的食品\n喷雾与压力罐\n单独的锂电池' }); await A.click('#bn-save'); await A.has('#ag-bans', '喷雾与压力罐');
  ok((await A.api('GET', '/me')).body.agent.review.result === 'pass', '改这些不用重新审核');
  await A.shot('a2-agent'); await A.shot('a2-agent', 375, 760);

  step('暂停接单：名单里标明，请求页里不出现；再打开');
  await A.click('#ag-taking'); await A.has('#sagent .pagehead', '暂停接单');
  const pubs = f => A.until('名单更新', `fetch('/data/agents.json', { cache: 'no-store' }).then(r => r.json()).then(j => { const a = j.agents[0]; return !!a && (${f}); })`);
  await pubs('a.paused && a.rates.length === 1'); await B.go('/agents.html', `!!document.querySelector('.ag')`); await B.has('#agentspage', '暂停接单');
  await A.click('#ag-taking'); await A.has('#sagent .pagehead', '接单中'); await pubs('!a.paused');

  step('买家：一次两件，各写规格、数量、单价，附截图；页面先估价');
  await B.go('/'); await B.ev(`(() => { const i = document.querySelector('#dg input'); i.value = '【京东】https://item.jd.com/100012043978.html 降噪耳机'; document.querySelector('#dg form').requestSubmit(); })()`);
  await B.until('请求页', `!!document.querySelector('.reqitem')`);
  await B.ev(`(() => { const d = document.querySelector('.addlink'); d.open = true; d.querySelector('input').value = 'https://item.taobao.com/item.htm?id=7'; d.querySelector('form').requestSubmit(); })()`);
  ok(!(await B.ev('location.href')).includes('jd.com'), '链接不进网址');
  await B.until('两件', `document.querySelectorAll('.reqitem').length === 2`);
  await B.set({ '#rq-spec-0': '黑色 256GB', '#rq-qty-0': '1', '#rq-price-0': '1000', '#rq-spec-1': '樱花款，大号', '#rq-qty-1': '2', '#rq-price-1': '89.5' });
  await B.has('#rq-sum', '商品合计约 1,179 元');
  await B.set({ '#rq-dest': 'JP' }); await B.until('代购卡', `!!document.querySelector('#request .ag')`);
  await B.set({ '#rq-weight': '1.2', '#rq-city': '大阪' });
  await B.has('#request .agest', '约 1,273.32 元'); await B.has('#request .agest', '约 21 USDC');
  await B.set({ '#rq-price-0': '2900' }); await B.has('#request .ag', '超出该代购每单上限'); await B.set({ '#rq-price-0': '1000' });
  await B.ev(`(async () => { const cv = document.createElement('canvas'); cv.width = 900; cv.height = 1400; const x = cv.getContext('2d'); x.fillStyle = '#e9f0ec'; x.fillRect(0, 0, 900, 1400); x.fillStyle = '#2c6a53'; x.font = '90px sans-serif'; x.fillText('SKU 256GB', 180, 700); const b = await new Promise(r => cv.toBlob(r, 'image/png')), dt = new DataTransfer(); dt.items.add(new File([b], 's.png', { type: 'image/png' })); const f = document.querySelector('.reqitem .addshot input'); f.files = dt.files; f.dispatchEvent(new Event('change')); })()`);
  await B.until('截图缩略图', `document.querySelectorAll('.reqitem .bshot img').length === 1`);
  await B.click('#request .ag .banlink'); await B.has('.sheet', '禁寄物品 · 日本'); await B.has('.sheet', '单独的锂电池'); await B.shot('b1-ban'); await B.click('.sheet .x'); await B.until('弹层收起', `!document.querySelector('.mask')`);
  ok(!(await B.ev(`!!document.querySelector('#request .ag.on')`)), '点「查看清单」不会选中代购'); await B.click('#request .ag');
  await B.shot('b2-request'); await B.shot('b2-request', 375, 760);
  await B.set({ '#rq-qty-1': '0' }); await B.click('#request .btn.lg'); await B.has('#request .err.on', '数量无效'); await B.set({ '#rq-qty-1': '2' }); await B.click('#request .btn.lg');
  await B.until('进入会话', `/messages\\.html#c=\\d+/.test(location.href)`); await B.has('#messages', '樱花款，大号 × 2'); await B.until('截图读得到', `!!document.querySelector('.reqcard .bshot img[src^="blob:"]')`);
  const conv = +(await B.ev('location.hash')).match(/\d+/)[0], req = (await B.api('GET', '/conversations/' + conv)).body.messages[0].request; ok(!J(req).includes('1000"') && !J(req).includes('price'), '单价没有发出去');
  await B.shot('b3-conversation');

  step('另一次请求：代购不接，写明原因');
  const other = (await B.api('POST', '/requests', { agents: [agent], links: ['https://item.jd.com/2.html'], country: 'JP' })).body[0]; ok(other.id === conv, '同一位代购，仍是同一个会话');
  await A.go('/seller-agent.html', `document.querySelectorAll('[data-decline]').length === 2`); await A.shot('a3-requests');
  await A.click(`[data-decline="${other.ref}"]`); await A.press('.sheet .chip', '暂时买不到'); await A.shot('a4-decline'); await A.press('.sheet .btn', '不接'); await A.until('只剩一条', `document.querySelectorAll('[data-decline]').length === 1`);
  await B.go('/messages.html#c=' + conv); ok((await B.ev(`document.querySelectorAll('.crow2').length + '|' + document.querySelectorAll('.reqcard[data-ref]').length`)) === '1|2', '会话列表里一条，里面两次请求'); await B.has('#messages .log', '代购未接这次请求'); await B.has(`.reqcard[data-ref="${other.ref}"] .rfoot`, '未接'); await B.shot('b3-two-requests'); await B.has('#messages .log', '暂时买不到');

  step('代购报价：默认一件一张货款单，运价从运费表带出');
  const orders = [];
  const quote = async (n, price, srcprice) => {
    await A.set({ '#f-cat': n ? 'home/tableware' : 'electronics/audio', '#f-price': price, '#f-srcprice': srcprice }).catch(async () => A.set({ '#f-price': price, '#f-srcprice': srcprice }));
    const p = await A.pack(), q = env.chain.publish(p); orders.push(Object.assign(q, { p })); await A.has('.pubwatch', '核对无误', 20); return p;
  };
  await A.go('/seller-agent.html', `!!document.querySelector('[data-decline]')`); await A.press('#sagent .lrow .btn', '报价'); await A.until('报价页', `location.pathname.endsWith('/sell.html') && !!document.querySelector('#fw-cover')`);
  ok((await A.ev(`[...document.querySelectorAll('.coverrow input')].map(i => i.checked).join()`)) === 'true,false', '两件里先勾第一件');
  ok((await A.ev(`document.getElementById('f-stage').value + '|' + document.getElementById('f-store').value + '|' + document.getElementById('f-dd').value`)) === 'goods|30|90', '默认货款单，免费仓储 30 天，交付期限 90 天');
  ok((await A.text('#fw-rate')).includes('运价') && (await A.ev(`document.getElementById('f-ratesel').selectedOptions[0].textContent`)).includes('体积重 ÷ 6000'), '运价取自运费表');
  await A.set({ '#f-srcprice': '1000' }); await A.has('#f-feehint', '1,000 + 80 = 1,080 元'); ok((await A.ev(`document.getElementById('f-del').value`)).includes('享 30 天免费仓储'), '交付说明写好放款与仓储');
  await A.set({ '#f-store': '45' }); ok((await A.ev(`document.getElementById('f-del').value + document.getElementById('f-dd').value`)).includes('享 45 天免费仓储') && (await A.ev(`document.getElementById('f-dd').value`)) === '105', '天数改了，说明与交付期限跟着改'); await A.set({ '#f-store': '30' });
  await A.shot('a5-quote'); await A.shot('a5-quote', 375, 760);
  const p1 = await quote(0, '152', '1000'); ok(/rate express 500 12 500 4\.5\nrate-until \d{4}-\d\d-\d\d\nvolume 6000\nstorage 30/.test(p1.description) && p1.source.url.includes('jd.com') && !p1.source.more, '标记块写着运价、有效期、体积重与仓储，只含第一件');
  await A.has('#quotenext', '剩 1 件'); await A.click('#quotenext'); await A.until('下一件', `!!document.querySelector('#fw-cover') && [...document.querySelectorAll('.coverrow input')].map(i => i.checked).join() === 'false,true'`); await A.has('#fw-cover', '已报价');
  const p2 = await quote(1, '29.5', '179'); ok(p2.source.url.includes('taobao') && p2.description.includes('樱花款，大号 × 2'), '第二张是第二件，说明里带着规格与数量');

  step('买家：两张货款单，写明签收后放款、运价与仓储；付款开案');
  await B.go('/messages.html#c=' + conv); await B.until('两张报价卡', `document.querySelectorAll('.quote').length === 2`, 20);
  const card = (await B.text('.quote')).replace(/\s+/g, ' '); const lacks = ['货款单', '海外签收后', '首重 0.5 kg 12 USDC', '自入库起 30 天', '禁寄物品 查看清单', '链上手续费以 ETH 支付'].filter(x => !card.includes(x)); ok(!lacks.length, '报价卡各项 ' + lacks.join()); await B.shot('b4-quotes'); await B.shot('b4-quotes', 375, 760);
  await B.press('.quote .ethnote .linkbtn', '如何准备'); await B.has('.sheet', '免 Gas'); await B.click('.sheet .x');
  for (const o of orders) o.order = env.chain.open(o);
  const mine = f => B.until('代购订单', `fetch('/api/buying', { headers: { authorization: 'Bearer ' + JSON.parse(localStorage.getItem('am.session')) } }).then(r => r.json()).then(d => (${f}))`, 25);
  await mine('d.orders.length === 2');

  step('代购更新进度：已下单 → 已入库（要填重量）→ 已验货');
  await A.go('/seller-orders.html', `document.querySelectorAll('[data-upd]').length === 2`); const upd = async (o, fields, say) => { await A.click(`[data-upd="${o}"]`); await A.until('更新进度', `!!document.querySelector('#pg-save')`); await A.set(fields); await A.click('#pg-save'); if (say) { await A.has('.sheet .err.on', say); return; } await A.until('存好', `!document.querySelector('.mask')`); };
  await upd(orders[0].order, { '#pg-note': '京东自营，预计后天到仓' }); await A.has('.sorders', '京东自营，预计后天到仓');
  await upd(orders[0].order, { '#pg-note': '' }, '重量无效'); await A.shot('a6-update'); await A.set({ '#pg-w': '0.82' }); await A.click('#pg-save'); await A.until('存好', `!document.querySelector('.mask')`);
  await upd(orders[1].order, {}); await upd(orders[1].order, { '#pg-w': '0.6' }); await upd(orders[1].order, { '#pg-note': '两只都完好' });
  await A.click(`[data-upd="${orders[1].order}"]`); await A.until('最后一步可撤回', `!document.querySelector('#pg-back').hidden`); await A.click('#pg-back'); await A.until('撤回', `!document.querySelector('.mask')`); await A.shot('a7-orders');

  step('买家：我的包裹里两件一起申请合箱；与订单页左右对齐');
  await B.ev(`localStorage.setItem('am.buyers', JSON.stringify(['0x${'b2'.repeat(20)}']))`);
  await B.go('/orders.html', `document.querySelectorAll('.otrack').length === 2`); await B.has('#orders', '去合箱'); await B.ev(`document.querySelector('.ocard [aria-expanded]').click()`); await B.has('.otl', '订单信息'); await B.has('.otl', '尚未核对'); await B.shot('b5-details'); await B.shot('b5-details', 375, 760); await B.ev(`document.querySelector('.ocard [aria-expanded]').click()`); await B.shot('b5-orders'); await B.shot('b5-orders', 375, 760);
  await B.go('/parcels.html', `document.querySelectorAll('[data-pick]').length === 2`); await B.has('#p-ready', '免费仓储剩 30 天');
  const edge = `(async () => { await new Promise(r => setTimeout(r, 500)); const r = document.querySelector('.optabs').getBoundingClientRect(), h = document.querySelector('.pagehead h1').getBoundingClientRect(), a = document.querySelector('.oside').getBoundingClientRect(); return [r.x, r.y, r.width, h.x, a.x].map(Math.round).join() + '|' + Math.round(document.querySelector('.opage').children[0].getBoundingClientRect().width); })()`, pe = await B.ev(edge); await B.go('/orders.html', `!!document.querySelector('.oside')`); const oe = await B.ev(edge); ok(pe === oe, `两页的标题、页签、正文与侧栏同一位置 ${pe} / ${oe}`); await B.go('/parcels.html', `document.querySelectorAll('[data-pick]').length === 2`);
  await B.ev(`document.querySelectorAll('[data-pick]').forEach(x => x.click())`); await B.has('#p-ready .bfoot', '已选 2 件 · 1.42 kg'); await B.has('#p-ready .bfoot', '约 21 USDC'); await B.shot('b6-ready'); await B.shot('b6-ready', 375, 760);
  await B.press('#p-ready .btn', '申请合箱寄出'); await B.has('#p-parcels', '等待代购报运费');

  step('代购：开运费单，按约定运价算好；高于约定的不让发');
  await A.go('/seller-parcels.html', `!!document.querySelector('[data-freight]')`); await A.has('#p-parcels', '待开运费单'); await A.shot('a8-parcels'); await A.click('[data-freight]');
  await A.until('运费单', `!!document.querySelector('#f-pw') && document.querySelector('#f-price').value === '21'`); ok((await A.ev(`document.getElementById('f-pw').value + '|' + document.getElementById('f-cat').value`)) === '1.42|services/shipping', '实际重量是两件之和，分类是国际寄送');
  await A.set({ '#f-pw': '1.6', '#f-box0': '40', '#f-box1': '30', '#f-box2': '10' }); await A.has('#f-charge', '计费重量 2 kg · 按约定运价 25.5 USDC'); await A.shot('a9-freight'); await A.shot('a9-freight', 375, 760);
  await A.set({ '#f-price': '40' }); await A.ev(`document.getElementById('dl').click()`); await A.has('#sellform .err.on', '价格高于约定运价'); await A.set({ '#f-price': '25.5' });
  const pf = await A.pack(); ok(/stage freight\nweight 2000\nparcel [0-9a-f]{20}\n/.test(pf.description), '标记块写着计费重量与包裹编号');
  const dear = env.chain.publish({ ...pf, price: 60 }); await sleep(2600); const f = env.chain.publish(pf); await A.has('.pubwatch', '买家可在会话里付款', 20);
  await B.go('/parcels.html', `!!document.querySelector('#p-parcels .btn.primary')`); await B.has('#p-parcels', '待付运费'); await B.click('#p-parcels .btn.primary'); await B.has('.log', '国际运费 · 寄往日本', 20);
  await B.until('约定运价对照', `(() => { const t = [...document.querySelectorAll('.quote')].map(q => q.innerText.replace(/\\s+/g, ' ')); return t.some(x => x.includes('25.5 USDC · 与约定一致') && x.includes('2 单')) && t.some(x => x.includes('高出 34.5 USDC')); })()`, 20); ok(true, '照约定的写「与约定一致」，高出的标出差额'); await B.shot('b7-freight');

  step('寄出：一次更新，箱里两张单一起走；查物流、清关、签收');
  const fo = env.chain.open(f); await A.go('/seller-parcels.html', `!!document.querySelector('[data-upd="${fo}"]')`);
  await upd(fo, { '#pg-link': 'https://t.17track.net/zh-cn#nums=EA123456789CN', '#pg-num': 'EA123456789CN' }); await A.has('#p-parcels', 'EA123456789CN');
  await B.go('/parcels.html', `!!document.querySelector('#p-parcels .btrack .ship a')`); ok((await B.ev(`document.querySelector('#p-parcels .btrack .ship a').href`)).startsWith('https://t.17track.net/'), '查物流的链接'); await B.shot('b8-sent'); await B.shot('b8-sent', 375, 760);
  await B.go('/orders.html', `document.querySelectorAll('.otrack').length === 3`); ok((await B.ev(`[...document.querySelectorAll('.otrack .cur b')].map(x => x.innerText.trim()).join()`)) === '已寄出,已寄出,已寄出', '两张货款单与运费单都是「已寄出」');
  await upd(fo, {}); await upd(fo, {}); await B.go('/parcels.html', `/已签收/.test((document.querySelector('#p-parcels .cur') || {}).innerText || '')`);
  for (const o of [...orders, f]) env.chain.close(o === f ? fo : o.order, o.amount); await B.has('#parcels .past summary', '已结案 1', 25);

  step('付过的报价不能再付');
  await B.go('/messages.html#c=' + conv); await B.until('付过的写明已开案', `[...document.querySelectorAll('.quote')].filter(q => q.innerText.includes('已付款 · 已开案')).length === 3`, 20); ok(await B.ev(`!document.querySelector('.quote a.btn.primary') && [...document.querySelectorAll('.log>.msg')].at(-1).innerText.includes('国际运费')`), '没有付款键了：付过的写明，被新版替下的运费单已失效；最新的排在最下面');
  ok(!env.cli('review', 'list', '--status', 'pending').includes('京东'), '报价不进待审清单');
  step('再买一次：带着原来的商品、规格、数量、收货地与代购');
  await B.go('/orders.html', `!!document.querySelector('[data-again="${orders[1].order}"]')`); await B.click(`[data-again="${orders[1].order}"]`); await B.until('请求页', `!!document.querySelector('#rq-spec-0') && !!document.querySelector('#request .ag.on')`);
  ok((await B.ev(`[document.querySelectorAll('.reqitem').length, document.getElementById('rq-spec-0').value, document.getElementById('rq-qty-0').value, document.getElementById('rq-dest').value].join('|')`)) === '1|樱花款，大号|2|JP', '只带这一张单的商品');

  step('手机上滚动：底栏贴着屏幕底，顶栏贴着屏幕顶');
  await B.cdp('Emulation.setDeviceMetricsOverride', { width: 375, height: 700, deviceScaleFactor: 2, mobile: true }); await B.cdp('Emulation.setTouchEmulationEnabled', { enabled: true }); await B.go('/orders.html', `document.querySelectorAll('.otrack').length === 3`);
  const bars = () => B.ev(`(() => { const t = document.querySelector('.tabbar').getBoundingClientRect(), h = document.querySelector('.top').getBoundingClientRect(); return [Math.round(scrollY), Math.round(h.top), Math.round(innerHeight - t.bottom)].join(); })()`), seen = [await bars()];
  for (const y of [-500, -900, -4000, 5000]) { await B.cdp('Input.synthesizeScrollGesture', { x: 180, y: 350, yDistance: y, speed: 6000, gestureSourceType: 'touch' }); seen.push(await bars()); }
  ok(seen.every(v => v.split(',').slice(1).join() === '0,0') && new Set(seen.map(v => v.split(',')[0])).size > 2, '拉到哪里两栏都不动：' + seen.join(' | ')); await B.cdp('Emulation.setTouchEmulationEnabled', { enabled: false }); await B.cdp('Emulation.setDeviceMetricsOverride', { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false });
  step('英文与代购页');
  await B.go('/en/parcels.html', `!!document.querySelector('.optabs')`); await B.has('#parcels', 'Closed 1'); await B.go('/en/agent.html?a=' + agent, `!!document.querySelector('.svc')`); await B.has('#agentpage', '8% markup, at least ¥20 an order'); await B.has('#agentpage', 'first 0.5 kg 12 USDC'); await B.shot('b9-agent-en'); await B.go('/agent.html?a=' + agent, `!!document.querySelector('.svc')`); await B.shot('b9-agent', 375, 760);
  await B.go('/start.html', `!!document.querySelector('.guide')`); await B.has('main', '准备 USDC 与少量 ETH');
  step('停掉卖家地址：报价不能再付，名单里没有了');
  env.cli('stop', 'add', SELLER, '--note', '验收'); await B.go('/messages.html#c=' + conv); await B.has('.log', '该代购已停用 · 不能付款', 30); await B.go('/agents.html', `!!document.querySelector('#agentspage .empty')`); ok(true, '停用生效');
  ok(!A.errs.length && !B.errs.length, '页面没有报错 ' + J([A.errs, B.errs]));
  console.log('\n代购链路全检通过'); code = 0;
} catch (e) { console.error(String(e && e.stack || e)); } finally { chrome.kill(); env.stop(); process.exit(code); }
