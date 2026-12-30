#!/usr/bin/env node
// 验收：上架页下载商品包后的等待与核对面板，从界面走到底。
//
// 先起环境：python3 tools/e2e-fork.py --keep --no-revoke   （留下 anvil 分叉链与读它的服务器，末尾打印 kept: <目录>）
// 再跑：    node tools/e2e-publish-ui.mjs --work <那个目录>
//
// 用本机 Chrome 的无头模式（临时资料夹，不碰日常的浏览器）：登录、填上架表单、点「下载商品包」（下载被拦下，
// 包的字节从页面里取出），再用 tools/publish-package.py 代替 Eravon 把这份包发上分叉链的公告板，然后只看面板上的字：
// 已上链 · 确认中 → 核对无误 → 待审核 → 已通过 → 已上架；最后发一版改了价的，看「与商品包不符」。
import { spawn, execFileSync } from 'node:child_process';
import { mkdtempSync, writeFileSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const REPO = dirname(dirname(fileURLToPath(import.meta.url)));
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const WORK = arg('--work'), SITE = arg('--site', 'http://127.0.0.1:8760'), ANVIL = arg('--anvil', 'http://127.0.0.1:8546');
const BIN = arg('--bin', join(REPO, 'target/release/akhuzan-market')), SHOTS = arg('--shots');
const CHROME = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
if (!WORK) { console.error('用法：node tools/e2e-publish-ui.mjs --work <e2e-fork.py --keep 留下的目录> [--shots <存截图的目录>]'); process.exit(2); }
const sleep = ms => new Promise(r => setTimeout(r, ms));
const step = m => console.log('·', m);
const ok = (c, m) => { if (!c) { console.error('FAILED:', m); throw new Error(m); } console.log('  ✓', m); };
const anvil = async (method, params) => (await (await fetch(ANVIL, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ jsonrpc: '2.0', id: 1, method, params }) })).json()).result;

const prof = mkdtempSync(join(tmpdir(), 'akhuzan-ui-'));
const port = 9400 + Math.floor(Math.random() * 400);
const chrome = spawn(CHROME, ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${prof}`, '--no-first-run', '--no-default-browser-check', '--window-size=1280,1000', 'about:blank'], { stdio: 'ignore' });
let code = 1;
try {
  let list = null;
  for (let i = 0; i < 50 && !list; i++) { await sleep(200); try { list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json(); } catch (e) { } }
  const ws = new WebSocket(list.find(t => t.type === 'page').webSocketDebuggerUrl);
  await new Promise(r => ws.onopen = r);
  let id = 0; const waiting = new Map();
  ws.onmessage = m => { const d = JSON.parse(m.data); if (d.id && waiting.has(d.id)) { waiting.get(d.id)(d); waiting.delete(d.id); } };
  const cdp = (method, params = {}) => new Promise(r => { const i = ++id; waiting.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
  const ev = async expr => { const r = await cdp('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true }); if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 600)); return r.result.result.value; };
  const go = async path => { await cdp('Page.navigate', { url: SITE + path }); await sleep(1500); };
  const shot = async name => { if (!SHOTS) return; mkdirSync(SHOTS, { recursive: true }); const lm = (await cdp('Page.getLayoutMetrics')).result.cssContentSize; const s = await cdp('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true, clip: { x: 0, y: 0, width: 1280, height: Math.min(lm.height, 3000), scale: 1 } }); writeFileSync(join(SHOTS, name + '.png'), Buffer.from(s.result.data, 'base64')); };
  const panel = () => ev(`(document.querySelector('.pubwatch') || {}).innerText || ''`);
  const until = async (what, pred, secs = 40) => { const t = Date.now(); for (;;) { const s = await panel(); if (pred(s)) return (Date.now() - t) / 1000; if (Date.now() - t > secs * 1000) { console.error(s); throw new Error('等不到：' + what); } await sleep(250); } };
  await cdp('Page.enable'); await cdp('Runtime.enable');
  await cdp('Browser.setDownloadBehavior', { behavior: 'deny' });
  await cdp('Emulation.setDeviceMetricsOverride', { width: 1280, height: 1000, deviceScaleFactor: 1, mobile: false });

  step('登录（页面里新建一把只用于这次验收的登录钥）');
  await go('/');
  const account = await ev(`(async () => {
    const k = await AMKeys.generate();
    const j = (m, p, b) => fetch('/api' + p, { method: m, headers: { 'content-type': 'application/json' }, body: JSON.stringify(b) }).then(r => r.json());
    const ch = await j('POST', '/auth/challenge', { address: k.address });
    const r = await j('POST', '/auth/login', { address: k.address, nonce: ch.nonce, signature: await AMKeys.signPersonal(k.priv, ch.message) });
    localStorage.setItem('am.session', JSON.stringify(r.token));
    return r.account.address;
  })()`);
  ok(/^0x[0-9a-f]{40}$/.test(account), '已登录 ' + account.slice(0, 10) + '…');
  /* 实物上架之前先要有退货条例 */
  ok(await ev(`fetch('/api/me/terms', { method: 'PUT', headers: { 'content-type': 'application/json', authorization: 'Bearer ' + JSON.parse(localStorage.getItem('am.session')) }, body: JSON.stringify({ terms: { give: 3, send: 7, check: 3, days: 0, freight: 'buyer', fault: 'seller' } }) }).then(r => r.ok)`), '设好退货条例');

  step('上架页：填表、选图、点「下载商品包」');
  await go('/sell.html');
  const doc = (await cdp('DOM.getDocument')).result.root.nodeId;
  const file = (await cdp('DOM.querySelector', { nodeId: doc, selector: '#f-img' })).result.nodeId;
  await cdp('DOM.setFileInputFiles', { nodeId: file, files: [join(REPO, 'sample/photos/i17-1.jpg')] });
  await sleep(1500);
  {
    /* 发布网络是每条链一张卡：卖家要付的三步各多少美元（小数点后六位）与最快确认时间，读自分叉链 */
    const t0 = Date.now(); let card = '';
    for (;;) { card = await ev(`(document.querySelector('#f-nets .ccard .cfees:not([hidden])') || { parentNode: { innerText: '' } }).parentNode.innerText`); if (card.includes('$') || Date.now() - t0 > 30000) break; await sleep(500); }
    ok(/发布一次\s*\$\d+\.\d{6}/.test(card) && /每单开案\s*\$\d+\.\d{6}/.test(card) && /提交交付\s*\$\d+\.\d{6}/.test(card) && /最快确认 约 [\d.]+ 秒/.test(card), '发布网络的卡片：发布一次、每单开案、提交交付各有美元费用（六位小数），带最快确认时间');
  }
  const name = '界面验收用茶杯 ' + Date.now().toString(36);
  await ev(`(() => {
    const set = (id, v) => { const e = document.getElementById(id); e.value = v; e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); };
    set('f-name', ${JSON.stringify(name)}); set('f-desc', '白瓷，容量 200 毫升。\\n\\n可进洗碗机。'); set('f-del', '顺丰寄出，提交运单号。');
    set('f-price', '18.5'); set('f-dd', '6'); set('f-cd', '4');
    set('f-kind', 'buy'); set('f-src', '【京东】https://item.jd.com/100012043978.html 「白瓷茶杯」点击链接直接打开'); set('f-srcprice', '119');
    document.querySelector('#f-proofs input[value=serial]').click();
    window.__zip = null; const make = URL.createObjectURL.bind(URL);
    URL.createObjectURL = b => { if (b && b.type === 'application/zip') window.__zip = b; return make(b); };
    document.getElementById('dl').click();
  })()`);
  let b64 = null;
  for (let i = 0; i < 40 && !b64; i++) { await sleep(250); b64 = await ev(`window.__zip ? window.__zip.arrayBuffer().then(b => { let s = ''; const u = new Uint8Array(b); for (let i = 0; i < u.length; i += 8192) s += String.fromCharCode(...u.subarray(i, i + 8192)); return btoa(s); }) : null`); }
  if (!b64) console.error(await ev(`JSON.stringify({ errs: [...document.querySelectorAll('.err.on')].map(e => e.dataset.for + ': ' + e.textContent), status: document.getElementById('zipname').textContent, imgs: document.querySelectorAll('#drop .thumb').length, sheet: (document.querySelector('.sheet') || {}).innerText })`));
  ok(!!b64, '商品包已生成');
  const zip = join(prof, 'package.zip'); writeFileSync(zip, Buffer.from(b64, 'base64'));
  await until('面板出现', s => s.includes('等待在 Eravon 中发布'));
  ok(true, '页面进入等待面板：「等待在 Eravon 中发布」');
  const rec = JSON.parse(await ev(`localStorage.getItem('am.publishing')`))[0];
  await shot('1-waiting');

  step('代替 Eravon 把这份包发上分叉链的公告板');
  const posted = JSON.parse(execFileSync('python3', ['-P', join(REPO, 'tools/publish-package.py'), zip], { encoding: 'utf8' }));
  let t = await until('已上链 · 确认中', s => s.includes('已上链 · 确认中'));
  ok(true, `发布后 ${t.toFixed(1)} 秒，面板显示「已上链 · 确认中」`);
  t = await until('核对无误', s => /核对无误 · \d+ 项/.test(s), 10);
  ok(/核对无误 · 15 项/.test(await panel()), '逐项对照：' + (await panel()).match(/核对无误 · \d+ 项/)[0] + '（含来源链接、平台标价、交付凭证）');
  ok((await panel()).includes('待审核'), '审核一步是「待审核」');
  await shot('2-posted-settling');

  step('块沉下去');
  await anvil('anvil_mine', ['0x5']);
  await until('不再确认中', s => s.includes('已上链') && !s.includes('确认中'));
  ok(true, '「已上链」，不再标确认中');

  step('运营方审核通过');
  const cfg = join(WORK, 'config.toml');
  const rows = execFileSync(BIN, ['--config', cfg, 'review', 'list', '--status', 'pending', '--json'], { encoding: 'utf8' }).split('\n').filter(Boolean).map(x => JSON.parse(x));
  const row = rows.find(r => r.item.endsWith('-' + rec.item));
  ok(!!row, '待审清单里有这件商品');
  const passedAt = Date.now();
  execFileSync(BIN, ['--config', cfg, 'review', 'pass', row.key]);
  await until('已通过', s => s.includes('已通过'));
  await until('已上架', s => s.includes('已上架') && s.includes('查看商品'), 60);
  t = (Date.now() - passedAt) / 1000;
  ok(true, `审核通过后 ${t.toFixed(1)} 秒，面板显示「已上架」并给出商品链接`);
  const href = await ev(`document.querySelector('.pubwatch .pwl a.linkbtn').getAttribute('href')`);
  await shot('3-listed');
  await go('/' + href);
  ok((await ev(`document.title`)).includes(name), '商品页打得开：' + name);

  step('卖家区「商品」页也有这块面板');
  await ev(`fetch('/api/me/sellers/${posted.seller}', { method: 'PUT', headers: { authorization: 'Bearer ' + JSON.parse(localStorage.getItem('am.session')) } }).then(r => r.status)`);
  await go('/seller-items.html');
  await until('卖家区的面板', s => s.includes('已上架'));
  ok((await ev(`document.querySelector('#seller').innerText`)).includes('发布中'), '「发布中」一组在卖家区');
  ok((await ev(`document.querySelector('#seller').innerText`)).includes('已绑定 · 店铺已生效'), '绑定这个卖家地址后：「已绑定 · 店铺已生效」');
  await shot('4-seller-centre');

  step('卖家区「库存」：改剩余件数，Eravon 里也改好、勾了确认才提交');
  const wait = async (what, f, secs = 30) => { const t = Date.now(); for (;;) { if (await f()) return; if (Date.now() - t > secs * 1000) throw new Error('等不到：' + what); await sleep(250); } };
  const txt = sel => ev(`(document.querySelector(${JSON.stringify(sel)}) || {}).innerText || ''`);
  // 商品按编号排，编号是随机的：认准这一件的那一行，不取第一行
  const itemId = href.split('id=')[1], key = `#stock [data-stock="${itemId}"]`, rowText = () => ev(`(document.querySelector('${key}') || { closest: () => ({}) }).closest('.goodsr').innerText || ''`);
  await wait('库存一栏', async () => (await rowText()).includes(name));
  ok((await rowText()).includes('不限'), '这件商品起初「不限」');
  await ev(`document.querySelector('${key}').click()`);
  await wait('改库存面板', () => ev(`!!document.getElementById('st-left')`));
  ok((await txt('.sheet')).includes('请先在 Eravon 中将该商品的剩余件数改为相同数值'), '面板写明：Eravon 里也要改成同一个数');
  await ev(`(() => { const i = document.getElementById('st-left'); i.value = '5'; document.getElementById('st-save').click(); })()`);
  await wait('拦下', async () => (await txt('.sheet .err.on')).includes('请先在 Eravon 中改好并勾选确认'));
  ok(true, '没勾「Eravon 中已改好」时不提交');
  await ev(`(() => { document.getElementById('st-ok').click(); document.getElementById('st-save').click(); })()`);
  await wait('剩 5 件', async () => (await rowText()).includes('剩 5 件'));
  await wait('stock.json', () => ev(`fetch('/data/stock.json', { cache: 'no-store' }).then(r => r.json()).then(j => (j.stock[${JSON.stringify(itemId)}] || {}).left === 5)`));
  ok(true, '提交后这一行写着「剩 5 件」，公开的 stock.json 里也是 5');
  await ev(`localStorage.setItem('am.place', JSON.stringify('CN-GD'))`); /* 收货地选过一次就记着 */
  await go('/' + href);
  await wait('商品页的库存', async () => (await txt('.keyfacts')).includes('剩 5 件'));
  ok((await txt('#qty')).includes('至多 5 件') && (await txt('.keyfacts')).includes('付款后 1 天内开案'), '商品页：库存「剩 5 件」，数量至多 5，开案期限 1 天');
  await wait('商品页的网络卡', async () => (await txt('.netpick .ccard')).includes('$'));
  const one = await ev(`document.getElementById('payfee').textContent`);
  ok(/付款\s*\$\d+\.\d{6}/.test(await txt('.netpick .ccard')) && /确认收货\s*\$\d+\.\d{6}/.test(await txt('.netpick .ccard')) && /^\$\d+\.\d{6}$/.test(one), '商品页的网络卡：付款与确认收货各有美元费用；购买卡写着付款手续费 ' + one);
  await ev(`document.querySelectorAll('#qty button')[1].click()`); await sleep(300);
  const two = await ev(`document.getElementById('payfee').textContent`);
  ok(Math.abs(Number(two.slice(1)) - 2 * Number(one.slice(1))) < 0.000002, '买 2 件，付款手续费是两笔：' + two);
  await go('/seller-items.html');
  await until('卖家区的面板', s => s.includes('已上架'));

  step('再发一版改了价的：面板报与商品包不符');
  execFileSync('python3', ['-P', join(REPO, 'tools/publish-package.py'), zip, '--set', 'price="21"'], { encoding: 'utf8' });
  await until('与商品包不符', s => /1 项与商品包不符/.test(s) && s.includes('18.5 USDC') && s.includes('21 USDC'));
  ok(true, '「1 项与商品包不符」：价格，商品包 18.5 USDC，链上 21 USDC');
  await wait('商品一行跟上新的一版', async () => (await rowText()).includes('确认中'));
  ok(true, '「我的商品」里这一行自己跟上，标着确认中');
  await shot('5-mismatch');
  console.log('\n界面全流程通过');
  code = 0;
} catch (e) {
  console.error(String(e && e.stack || e));
} finally {
  chrome.kill();
  process.exit(code);
}
