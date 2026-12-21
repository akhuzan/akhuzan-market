#!/usr/bin/env node
// 验收：代购的整条链路，从界面走到底。
//
// 先起环境：python3 tools/e2e-fork.py --keep --no-revoke   （留下 anvil 分叉链与读它的服务器，末尾打印 kept: <目录>）
// 再跑：    node tools/e2e-agent-ui.mjs --work <那个目录>
//
// 两个账号在同一个无头 Chrome 里轮流登录（各自一把只用于这次验收的登录钥）：
//   代购：在卖家区「做代购」提交声明 → 运营方审核通过 → 绑定卖家地址
//   买家：首页粘贴一段分享文字 → 认出平台 → 选这位代购 → 发出请求 → 会话里看到请求卡
//   代购：「做代购」页看到请求 → 点「报价」→ 上架表单带着链接与凭证 → 下载商品包
//         （下载被拦下，包的字节从页面里取出，由 tools/publish-package.py 代替 Eravon 发上分叉链的公告板）
//   买家：会话里出现报价卡，两个价并排，付款键指向 Eravon
//   运营方停掉这位代购的卖家地址：报价卡不能再付款，名单里不再有它
import { spawn, execFileSync } from 'node:child_process';
import { mkdtempSync, writeFileSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const REPO = dirname(dirname(fileURLToPath(import.meta.url)));
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const WORK = arg('--work'), SITE = arg('--site', 'http://127.0.0.1:8760');
const BIN = arg('--bin', join(REPO, 'target/release/akhuzan-market')), SHOTS = arg('--shots');
const CHROME = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
if (!WORK) { console.error('用法：node tools/e2e-agent-ui.mjs --work <e2e-fork.py --keep 留下的目录> [--shots <存截图的目录>]'); process.exit(2); }
const sleep = ms => new Promise(r => setTimeout(r, ms));
const step = m => console.log('·', m);
const ok = (c, m) => { if (!c) { console.error('FAILED:', m); throw new Error(m); } console.log('  ✓', m); };
const cli = (...a) => execFileSync(BIN, ['--config', join(WORK, 'config.toml'), ...a], { encoding: 'utf8' });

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
  const text = sel => ev(`(document.querySelector(${JSON.stringify(sel)}) || {}).innerText || ''`);
  const until = async (what, sel, pred, secs = 40) => { const t = Date.now(); for (;;) { const s = await text(sel); if (pred(s)) return (Date.now() - t) / 1000; if (Date.now() - t > secs * 1000) { console.error(s); throw new Error('等不到：' + what); } await sleep(250); } };
  await cdp('Page.enable'); await cdp('Runtime.enable');
  await cdp('Browser.setDownloadBehavior', { behavior: 'deny' });
  await cdp('Emulation.setDeviceMetricsOverride', { width: 1280, height: 1000, deviceScaleFactor: 1, mobile: false });

  // 两个账号：各自的登录钥与登录状态记在这里，轮到谁就把谁的放进页面的本机存储
  await go('/');
  const signUp = () => ev(`(async () => {
    const k = await AMKeys.generate();
    const j = (m, p, b) => fetch('/api' + p, { method: m, headers: { 'content-type': 'application/json' }, body: JSON.stringify(b) }).then(r => r.json());
    const ch = await j('POST', '/auth/challenge', { address: k.address });
    const r = await j('POST', '/auth/login', { address: k.address, nonce: ch.nonce, signature: await AMKeys.signPersonal(k.priv, ch.message) });
    return { key: JSON.stringify(k), session: JSON.stringify(r.token), address: r.account.address };
  })()`);
  const be = who => ev(`(() => { localStorage.setItem('am.session', ${JSON.stringify(who.session)}); })()`);
  const api = (method, path, body) => ev(`fetch('/api${path}', { method: '${method}', headers: { 'content-type': 'application/json', authorization: 'Bearer ' + JSON.parse(localStorage.getItem('am.session')) }, body: ${body ? JSON.stringify(JSON.stringify(body)) : 'undefined'} }).then(async r => ({ status: r.status, body: await r.json().catch(() => null) }))`);
  const agent = await signUp(), buyer = await signUp();
  const seller = execFileSync('cast', ['wallet', 'address', '0x59c6995e998f97a5a0044966f0945389dc9e86dae88c7a8412f4603b6b78690d'], { encoding: 'utf8' }).trim().toLowerCase();

  step('代购：在卖家区「做代购」提交声明');
  await be(agent);
  await api('PUT', '/me', { nickname: '验收代购' });
  await go('/seller-agent.html');
  ok((await text('.top.work')).includes('做代购') && (await text('.top.work')).includes('上架商品'), '卖家区顶栏并排有「做代购」与「上架商品」');
  await ev(`(() => { const b = document.getElementById('sagent'); b.querySelector('input[value=jd]').click(); b.querySelector('input[value=weidian]').click(); b.querySelector('input[value=invoice]').click();
    const r = b.querySelector('#ag-rule'); r.value = '标价的 8% 起'; b.querySelector('#ag-cap').value = '5千'; b.querySelector('.form .btn.primary').click(); })()`);
  await sleep(400);
  ok((await text('#sagent .err.on')).includes('每单金额上限无效'), '上限写成「5千」时不提交，提示「每单金额上限无效。请填 1 至 9,999,999 的整数，或留空。」');
  await ev(`(() => { const b = document.getElementById('sagent'); b.querySelector('#ag-cap').value = '5,000'; b.querySelector('.form .btn.primary').click(); })()`);
  await until('待审核', '#sagent', s => s.includes('待审核 · 通过后出现在代购名单'));
  ok(true, '声明已提交：「待审核 · 通过后出现在代购名单」');
  ok((await api('GET', '/me')).body.agent.cap === 5000 && (await ev(`document.getElementById('ag-cap').value`)) === '5000', '每单金额上限记作 5000 元，表单里读回来');
  const key = (await api('GET', '/me')).body.agent.key;
  step('运营方审核通过；代购绑定卖家地址');
  ok(cli('agent', 'list', '--status', 'pending').includes(key), '待审清单里有这份声明');
  cli('agent', 'pass', key);
  ok((await api('PUT', '/me/sellers/' + seller)).status === 200, '绑定卖家地址');
  await go('/seller-agent.html');
  await until('已通过', '#sagent', s => s.includes('已通过 · 已在代购名单'));
  ok((await ev(`document.getElementById('ag-scope-now').textContent`)) === '国内代购 · 每单上限 5,000 元', '「已通过 · 已在代购名单」，范围是国内代购，每单上限 5,000 元');

  step('买家：首页粘贴一段分享文字，找代购');
  await be(buyer);
  await api('PUT', '/me', { buyerNickname: '验收买家' });
  await go('/');
  ok((await text('#dg')).includes('发一个链接，找人代购'), '首页一开始就是代购入口');
  await ev(`(() => { const i = document.querySelector('#dg input'); i.value = '【京东】https://item.jd.com/100012043978.html 「无线降噪耳机」点击链接直接打开'; i.dispatchEvent(new Event('input', { bubbles: true })); document.querySelector('#dg form').requestSubmit(); })()`);
  await sleep(1500);
  ok((await ev('location.pathname')).endsWith('/request.html'), '认出链接，进入「代购请求」页');
  await until('接京东的代购', '#request', s => s.includes('京东') && s.includes('验收代购'), 60);
  ok((await ev('location.href')).indexOf('jd.com') < 0, '链接不进网址');
  ok(true, '平台认作京东，名单里有这位接京东的代购');
  ok((await ev(`[...document.querySelectorAll('#request .ag')].find(x => x.innerText.includes('验收代购')).querySelector('.agcap').innerText.replace(/\\s+/g, ' ')`)) === '每单上限 5,000 元', '代购卡上写着「每单上限 5,000 元」');
  await ev(`(() => { [...document.querySelectorAll('#request .ag')].find(x => x.innerText.includes('验收代购')).click();
    document.getElementById('rq-spec').value = '黑色 256GB，1 件'; document.getElementById('rq-city').value = '成都'; document.getElementById('rq-note').value = '要京东自营发货，开电子发票'; })()`);
  ok((await text('#request .btn.lg')).includes('发给 1 位代购'), '选中后按钮是「发给 1 位代购」');
  await shot('a1-request');
  await ev(`document.querySelector('#request .btn.lg').click()`);
  await sleep(2000);
  ok(/messages\.html#c=\d+/.test(await ev('location.href')), '发出后进入会话');
  await until('请求卡', '#messages', s => s.includes('代购请求') && s.includes('item.jd.com') && s.includes('黑色 256GB') && s.includes('等待代购报价'));
  ok(true, '会话里是一张请求卡：链接、规格、收货城市；下面写着「等待代购报价」');
  const conv = (await ev('location.hash')).match(/c=(\d+)/)[1];

  step('代购：「做代购」页看到请求，点「报价」');
  await be(agent);
  await go('/seller-agent.html');
  await until('收到的请求', '#sagent', s => s.includes('收到的请求') && s.includes('验收买家'));
  ok(true, '「收到的请求」里有这位买家');
  await ev(`[...document.querySelectorAll('#sagent .lrow .btn.primary')][0].click()`);
  await sleep(2500);
  ok((await ev('location.pathname')).endsWith('/sell.html'), '进入上架页');
  await until('报价页首', '#sellform', s => s.includes('正在为一条代购请求报价') && s.includes('黑色 256GB'));
  ok(true, '页首写着「正在为一条代购请求报价」和买家要的规格');
  ok((await ev(`[document.getElementById('f-kind').value, document.getElementById('f-src').value, document.querySelector('.plattag').textContent, document.getElementById('f-limit').value, [...document.querySelectorAll('#f-proofs input:checked')].map(i => i.value).join()].join('|')`)) === 'buy|https://item.jd.com/100012043978.html|京东|1|waybill,invoice', '货源、链接、平台、限购一件、凭证都已带上');
  ok((await ev(`[document.getElementById('fw-from').hidden, document.getElementById('f-how').closest('.field').hidden, document.getElementById('f-buykind').value].join('|')`)) === 'true|true|国内代购', '代购不填交付方式与发货地，这一栏写着「国内代购」');
  const name = '无线降噪耳机 黑色 256GB ' + Date.now().toString(36);
  await ev(`(() => {
    const set = (id, v) => { const e = document.getElementById(id); e.value = v; e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); };
    set('f-name', ${JSON.stringify(name)}); set('f-desc', '京东自营下单，原封转寄。'); set('f-del', '提交运单号与电子发票。'); set('f-srcprice', '1899');
    set('f-price', '283'); set('f-dd', '3'); set('f-cd', '5');
    window.__zip = null; const make = URL.createObjectURL.bind(URL);
    URL.createObjectURL = b => { if (b && b.type === 'application/zip') window.__zip = b; return make(b); };
    document.getElementById('dl').click();
  })()`);
  let b64 = null;
  for (let i = 0; i < 40 && !b64; i++) { await sleep(250); b64 = await ev(`window.__zip ? window.__zip.arrayBuffer().then(b => { let s = ''; const u = new Uint8Array(b); for (let i = 0; i < u.length; i += 8192) s += String.fromCharCode(...u.subarray(i, i + 8192)); return btoa(s); }) : null`); }
  if (!b64) console.error(await ev(`JSON.stringify([...document.querySelectorAll('.err.on')].map(e => e.dataset.for + ': ' + e.textContent))`));
  ok(!!b64, '没有图片也能生成报价的商品包');
  const zip = join(prof, 'quote.zip'); writeFileSync(zip, Buffer.from(b64, 'base64'));
  await until('等待面板', '.pubwatch', s => s.includes('等待在 Eravon 中发布'));

  step('代替 Eravon 把报价发上分叉链的公告板');
  execFileSync('python3', ['-P', join(REPO, 'tools/publish-package.py'), zip], { encoding: 'utf8' });
  let t = await until('已上链', '.pubwatch', s => s.includes('已上链') && /核对无误 · \d+ 项/.test(s));
  ok(true, `发布后 ${t.toFixed(1)} 秒读到链上：` + (await text('.pubwatch')).match(/核对无误 · \d+ 项/)[0]);
  await until('报价可付', '.pubwatch', s => s.includes('报价 · 不进目录') && s.includes('买家可在会话里付款') && s.includes('返回会话'));
  ok(true, '面板：「报价 · 不进目录」「已上链 · 买家可在会话里付款」，带「返回会话」');
  await shot('a2-quoted');
  ok(!cli('review', 'list', '--status', 'pending').includes(name), '报价不进待审清单');

  step('买家：会话里出现报价卡');
  await be(buyer);
  await go('/messages.html#c=' + conv);
  t = await until('报价卡', '#messages .quotes', s => s.includes(name) && s.includes('283') && s.includes('1,899'));
  const card = await text('#messages .quote');
  ok(card.includes('京东标价') && card.includes('报价') && card.includes('可核对') && card.includes('运单号 · 发票'), '两个价并排，标「可核对」，凭证是运单号与发票');
  const href = await ev(`(document.querySelector('#messages .quote a.btn.primary') || {}).href || ''`);
  ok(href.startsWith('eravon://'), '付款键指向 Eravon：' + href.slice(0, 24) + '…');
  ok(!(await ev(`fetch('/data/catalog.json').then(r => r.json()).then(c => c.items.some(i => i.title === ${JSON.stringify(name)}))`)), '报价不在公开目录里');
  await shot('a3-quote-card');

  /* ---------- 寄往海外：声明可寄往美国 → 海外买家两条链接 → 货款单 → 运费单 ---------- */
  step('代购：声明也接海外订单，寄往美国');
  await be(agent);
  await go('/seller-agent.html');
  await ev(`(() => { const a = document.getElementById('ag-abroad'); a.click(); document.querySelector('#ag-dests input[value=US]').click(); document.getElementById('ag-fwd').value = '验收集运仓';
    document.querySelector('#sagent .form .btn.primary').click(); })()`);
  await until('重新待审', '#sagent', s => s.includes('待审核 · 通过后出现在代购名单'));
  const key2 = (await api('GET', '/me')).body.agent.key;
  ok(key2 !== key, '改了寄往的地方，声明换了键，重新待审');
  cli('agent', 'pass', key2);
  await go('/seller-agent.html');
  await until('再次通过', '#sagent', s => s.includes('已通过 · 已在代购名单'));
  ok((await ev(`document.getElementById('ag-scope-now').textContent`)).startsWith('国内 · 跨境'), '审核通过，状态写着「国内 · 跨境」');
  await shot('b0-declared');

  step('海外买家：两条链接，收货地美国');
  await be(buyer);
  await go('/');
  await ev(`(() => { const i = document.querySelector('#dg input'); i.value = 'https://item.jd.com/100012043978.html'; i.dispatchEvent(new Event('input', { bubbles: true })); document.querySelector('#dg form').requestSubmit(); })()`);
  await sleep(1500);
  await ev(`(() => { const d = document.querySelector('.addlink'); d.open = true; const i = d.querySelector('input'); i.value = '【微店】https://weidian.com/item.html?itemID=7 好物推荐'; d.querySelector('form').requestSubmit(); })()`);
  await sleep(500);
  await ev(`(() => { const d = document.getElementById('rq-dest'); d.value = 'FR'; d.dispatchEvent(new Event('change')); })()`);
  await until('法国无人', '#request', s => s.includes('暂无接京东 · 微店并寄往法国的代购'));
  ok(true, '寄往法国：名单里没有人');
  await ev(`(() => { const d = document.getElementById('rq-dest'); d.value = 'US'; d.dispatchEvent(new Event('change')); })()`);
  await until('寄往美国的代购', '#request', s => s.includes('验收代购') && s.includes('美国'), 60);
  ok((await text('#request .links')).includes('weidian.com') && (await text('#request')).includes('关税由买家承担'), '两条链接各一行，收货地美国，提示关税买家自付');
  await ev(`(() => { [...document.querySelectorAll('#request .ag')].find(x => x.innerText.includes('验收代购')).click(); document.getElementById('rq-spec').value = '耳机与支架各 1 件'; document.getElementById('rq-city').value = 'Austin'; })()`);
  await shot('b1-request-abroad');
  await ev(`document.querySelector('#request .btn.lg').click()`);
  await sleep(2000);
  const conv2 = (await ev('location.hash')).match(/c=(\d+)/)[1];
  await until('请求卡', '#messages', s => s.includes('寄往') && s.includes('美国') && s.includes('weidian.com') && s.includes('item.jd.com'));
  ok(true, '请求卡上两条链接，写着寄往美国');

  /* 代购从「做代购」页点这条请求的「报价」；填好上架表单，下载包，由 publish-package.py 代替 Eravon 发上链 */
  const quoteFrom = async () => {
    await be(agent);
    await go('/seller-agent.html');
    await until('收到的请求', '#sagent', s => s.includes('收到的请求'));
    await ev(`(async () => { const rows = [...document.querySelectorAll('#sagent .lrow')]; const r = rows.find(x => x.querySelector('a[href$="c=${conv2}"]')); r.querySelector('.btn.primary').click(); })()`);
    await sleep(2500);
    await until('报价页首', '#sellform', s => s.includes('正在为一条代购请求报价') && s.includes('寄往美国'));
  };
  const publish = async (fill, file) => {
    await ev(`(() => {
      const set = (id, v) => { const e = document.getElementById(id); e.value = v; e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); };
      ${fill}
      window.__zip = null; const make = URL.createObjectURL.bind(URL);
      URL.createObjectURL = b => { if (b && b.type === 'application/zip') window.__zip = b; return make(b); };
      document.getElementById('dl').click();
    })()`);
    let z = null;
    for (let i = 0; i < 40 && !z; i++) { await sleep(250); z = await ev(`window.__zip ? window.__zip.arrayBuffer().then(b => { let s = ''; const u = new Uint8Array(b); for (let i = 0; i < u.length; i += 8192) s += String.fromCharCode(...u.subarray(i, i + 8192)); return btoa(s); }) : null`); }
    if (!z) console.error(await ev(`JSON.stringify([...document.querySelectorAll('.err.on')].map(e => e.dataset.for + ': ' + e.textContent))`));
    const path = join(prof, file); writeFileSync(path, Buffer.from(z, 'base64'));
    await until('等待面板', '.pubwatch', s => s.includes('等待在 Eravon 中发布'));
    execFileSync('python3', ['-P', join(REPO, 'tools/publish-package.py'), path], { encoding: 'utf8' });
    await until('已上链', '.pubwatch', s => s.includes('已上链') && /核对无误 · \d+ 项/.test(s));
    return (await text('.pubwatch')).match(/核对无误 · \d+ 项/)[0];
  };

  step('代购：货款单（两条链接，货到仓库）');
  await quoteFrom();
  ok(await ev(`document.getElementById('f-stage').value === 'goods' && document.getElementById('f-freight').closest('.field').hidden && document.getElementById('f-duty').closest('label').offsetParent === null`), '两条链接默认货款单；运费、重量、含税不出现');
  ok((await text('#f-more')).includes('weidian.com') && (await ev(`[...document.querySelectorAll('.tierrow')].map(r => r.querySelectorAll('input')[1].value).join('|')`)).includes('未入库'), '另一条链接列在「同单的其他链接」，退款档位是货款单的一套');
  ok((await ev(`[document.getElementById('fw-from').hidden, document.getElementById('f-buykind').value].join('|')`)) === 'true|跨境代购 · 寄往美国', '代购类型写着「跨境代购 · 寄往美国」，没有发货地一栏');
  const goodsName = '耳机与支架 ' + Date.now().toString(36);
  const g = await publish(`set('f-name', ${JSON.stringify(goodsName)}); set('f-desc', '两件，入库后合箱寄美国。'); set('f-del', '入库后在案内消息里发验货照片。'); set('f-srcprice', '2199'); set('f-price', '330'); set('f-cd', '5');`, 'goods.zip');
  ok(true, '货款单上链：' + g);

  step('代购：运费单（合箱称重后）');
  await quoteFrom();
  await ev(`(() => { const s = document.getElementById('f-stage'); s.value = 'freight'; s.dispatchEvent(new Event('change')); })()`);
  ok(await ev(`document.getElementById('f-cat').value === 'services/shipping' && document.getElementById('f-kind').hidden && [...document.querySelectorAll('#f-proofs input:checked')].map(i => i.value).join() === 'waybill'`), '运费单：分类国际寄送，没有来源链接，凭证默认运单号');
  const f = await publish(`set('f-freight', '260'); set('f-weight', '2.4'); set('f-desc', '国际快递，约 7 个工作日。'); set('f-del', '提交国际运单号。'); set('f-price', '38'); set('f-cd', '5');`, 'freight.zip');
  ok(true, '运费单上链：' + f);

  step('海外买家：会话里一张货款单、一张运费单');
  await be(buyer);
  await go('/messages.html#c=' + conv2);
  await until('两张报价卡', '#messages .quotes', s => s.includes(goodsName) && s.includes('国际运费 · 寄往美国'));
  const cards = await ev(`[...document.querySelectorAll('#messages .quote')].map(q => q.innerText)`);
  const goodsCard = cards.find(c => c.includes(goodsName)), freightCard = cards.find(c => c.includes('国际运费 · 寄往美国'));
  ok(goodsCard.includes('货款单') && goodsCard.includes('weidian.com') && goodsCard.includes('美国') && !goodsCard.includes('关税'), '货款单：两条链接，寄往美国，不谈关税');
  ok(freightCard.includes('运费单') && freightCard.includes('260 元') && freightCard.includes('2.4 kg') && freightCard.includes('买家自付'), '运费单：国际运费 260 元，计费重量 2.4 kg，关税买家自付');
  ok(await ev(`[...document.querySelectorAll('#messages .quote a.btn.primary')].length === 2`), '两张都可付款');
  await shot('b2-quotes-abroad');

  step('运营方停掉这位代购的卖家地址');
  cli('stop', 'add', seller, '--note', '验收：购货资金来路不法');
  await until('不能付款', '#messages .quotes', s => s.includes('该代购已停用 · 不能付款'), 30);
  ok(!(await ev(`!!document.querySelector('#messages .quote a.btn.primary')`)), '报价卡写明「该代购已停用 · 不能付款」，付款键没有了');
  await go('/agents.html');
  await sleep(1500);
  ok(!(await text('#agentspage')).includes('验收代购'), '代购名单里不再有它');
  ok((await ev(`fetch('/data/stops.json').then(r => r.json()).then(s => s.stops.map(x => x.address).join())`)).includes(seller), '停用名单公开在 stops.json');
  cli('stop', 'remove', seller);
  console.log('\n代购全链路通过');
  code = 0;
} catch (e) {
  console.error(String(e && e.stack || e));
} finally {
  chrome.kill();
  process.exit(code);
}
