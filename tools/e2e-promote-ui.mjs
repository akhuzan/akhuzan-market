#!/usr/bin/env node
// 验收：「帮助推广」的小面板，从锁着走到绑定、得到链接、更换、撤回。
//
//   node tools/e2e-promote-ui.mjs [--site http://localhost:8750] [--shots <文件夹>]
//
// 用本机 Chrome 的无头模式。外部钱包是页面里的假钱包，Eravon 是本脚本照协议签名后回到 signin.html；
// 站上没有开 eravon_login 的（样张模式即是），跳过 Eravon 那一段。
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { mkdtempSync, writeFileSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const SITE = arg('--site', 'http://localhost:8750'), SHOTS = arg('--shots');
const CHROME = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const sleep = ms => new Promise(r => setTimeout(r, ms));
const step = m => console.log('·', m);
const ok = (c, m) => { if (!c) { console.error('FAILED:', m); throw new Error(m); } console.log('  ✓', m); };
const J = JSON.stringify;

const port = 9400 + Math.floor(Math.random() * 400);
const chrome = spawn(CHROME, ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${mkdtempSync(join(tmpdir(), 'akhuzan-ui-'))}`, '--no-first-run', '--no-default-browser-check', '--hide-scrollbars', 'about:blank'], { stdio: 'ignore' });
let code = 1;
async function tab(url) {
  let t; for (let i = 0; i < 50 && !t; i++) { try { t = url ? await (await fetch(`http://127.0.0.1:${port}/json/new?${encodeURIComponent(url)}`, { method: 'PUT' })).json() : (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find(x => x.type === 'page'); } catch (e) { } if (!t) await sleep(150); }
  const ws = new WebSocket(t.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r);
  let id = 0; const waiting = new Map(), errs = [];
  ws.onmessage = m => { const d = JSON.parse(m.data); if (d.id) { waiting.get(d.id)?.(d); waiting.delete(d.id); } else if (d.method === 'Runtime.exceptionThrown') errs.push(d.params.exceptionDetails.exception?.description?.slice(0, 200)); };
  const cdp = (method, params = {}) => new Promise(r => { const i = ++id; waiting.set(i, r); ws.send(J({ id: i, method, params })); });
  const ev = async x => { const r = await cdp('Runtime.evaluate', { expression: x, awaitPromise: true, returnByValue: true }); if (r.result.exceptionDetails) throw new Error(J(r.result.exceptionDetails).slice(0, 400)); return r.result.result.value; };
  await cdp('Page.enable'); await cdp('Runtime.enable'); await cdp('Emulation.setFocusEmulationEnabled', { enabled: true });
  const until = async (what, x, secs = 12) => { const at = Date.now(); for (;;) { const v = await ev(x).catch(() => null); if (v) return v; if (Date.now() - at > secs * 1000) { console.error(await ev(`document.querySelector('.sheet,#rf-card,main')?.innerText`)); throw new Error('等不到：' + what); } await sleep(100); } };
  const shot = async (name, w = 1280, h = 900) => { if (!SHOTS) return; mkdirSync(SHOTS, { recursive: true }); await cdp('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 2, mobile: w < 500 }); await sleep(300); writeFileSync(join(SHOTS, `${name}-${w}.png`), Buffer.from((await cdp('Page.captureScreenshot', { format: 'png' })).result.data, 'base64')); };
  return { cdp, ev, until, shot, errs, close: () => cdp('Page.close') };
}
try {
  const p = await tab();
  const go = async (path, ready) => { await p.cdp('Page.navigate', { url: SITE + path }); await sleep(200); await p.until(path, ready); };
  /* 收起中的上一张窗口还在页面里：等它走了再点，免得点到它里面 */
  const click = async q => { await p.until('上一张收起', `!document.querySelector('.mask.bye')`); return p.ev(`(() => { const b = document.querySelector(${J(q)}); if (!b || b.disabled) throw new Error('没有这枚键 ' + ${J(q)}); b.click(); })()`); };
  const text = q => p.ev(`document.querySelector(${J(q)})?.innerText.replace(/\\s+/g, ' ') || ''`);
  const mine = () => p.ev(`AM.api('GET', '/me/promoter').then(r => r.promoter)`);
  const page = (en = '') => go(`${en}/promote.html`, `!!document.querySelector('#rf-card h2')`);
  // 一个用户名账号：钥由页面造，与登录框新建的一样
  const newUser = () => p.ev(`(async () => { const k = await AMKeys.generate(), c = await AM.api('POST', '/auth/challenge', { address: k.address }), h = n => AMKeys.hex(crypto.getRandomValues(new Uint8Array(n)));
    const r = await AM.api('POST', '/auth/vault/create', { address: k.address, nonce: c.nonce, signature: await AMKeys.signPersonal(k.priv, c.message), username: 'p' + h(6), auth: h(32), boxNonce: h(12), sealed: h(32) });
    localStorage.setItem('am.session', JSON.stringify(r.token)); return k.address; })()`);
  // 假钱包：换页后还在，记下签了什么；no 为真时拒签
  await p.cdp('Page.addScriptToEvaluateOnNewDocument', { source: `window.ethereum = { request: async ({ method, params }) => { const w = JSON.parse(localStorage.getItem('fake') || 'null'); if (method === 'eth_requestAccounts') return [w.address]; if (window.fakeNo) throw { code: 4001 }; const m = new TextDecoder().decode(AMKeys.unhex(params[0])); window.fakeSaid = m; return AMKeys.signPersonal(w.priv, m); } };` });
  const wallet = () => p.ev(`(async () => { const k = await AMKeys.generate(); localStorage.setItem('fake', JSON.stringify({ address: k.address, priv: k.priv })); return k.address; })()`);

  step('未登录：锁着');
  await page();
  await p.until('锁着的样子', `document.querySelector('#rf-card').classList.contains('locked') && document.querySelector('#rf-card').innerText.includes('登录后得到推广链接')`); ok(true, '写明登录后得到链接');
  await p.shot('out');

  step('只有本站账号：锁着，要先绑定');
  const user = await newUser(); await page();
  ok((await text('#rf-bind')) === '绑定钱包或 Eravon' && !(await p.ev(`document.querySelector('#rf-link')`)), '只有「绑定钱包或 Eravon」');
  ok(await p.ev(`AM.api('PUT', '/me/promoter', { address: ${J(user)} }).then(() => false, e => e.code === 'E_FORBIDDEN')`), '绕过页面直接登记，服务器也不收');
  await p.shot('lock'); await p.shot('lock', 375, 812);

  step('外部钱包：拒签可重试，签名后得到链接');
  const w1 = await wallet();
  await click('#rf-bind'); await p.until('绑定弹层', `!!document.querySelector('#bind-wallet')`); await p.shot('bind');
  await p.ev(`window.fakeNo = true`); await click('#bind-wallet');
  await p.until('拒签的说明', `document.querySelector('#bind .err.on')?.textContent.includes('钱包未签名')`);
  ok(await p.ev(`!document.querySelector('#bind-wallet').disabled`), '拒签后可以再点');
  await p.ev(`window.fakeNo = false`); await click('#bind-wallet');
  await p.until('推广链接', `!!document.querySelector('#rf-link')`);
  const said = await p.ev(`window.fakeSaid`);
  ok(said.toLowerCase().includes(w1) && said.toLowerCase().includes(user) && said.includes('moves no funds'), '签的话写明地址与账号');
  let m = await mine(); ok(m.address === w1 && m.bound, '收款地址就是这个钱包');
  const code_ = (await p.ev(`document.querySelector('#rf-link').dataset.url`)).split('?by=')[1]; ok(/^[0-9a-f]{8}$/.test(code_) && await p.ev(`document.querySelector('#rf-link').dataset.url`) === `${SITE}/join.html?by=${code_}`, '链接是短码，不带地址');
  await p.shot('open'); await p.shot('open', 375, 812);
  await p.cdp('Browser.grantPermissions', { permissions: ['clipboardReadWrite', 'clipboardSanitizedWrite'] });
  const size = () => p.ev(`(() => { const b = document.querySelector('#rf-copy').getBoundingClientRect(); return [b.top, b.width, b.height].map(Math.round).join() })()`), s0 = await size();
  await click('#rf-copy'); await p.until('已复制', `document.querySelector('#rf-copy').innerText.trim() === '已复制'`);
  ok(await p.ev(`navigator.clipboard.readText()`) === `${SITE}/join.html?by=${code_}`, '复制到的是完整链接');
  ok(await size() === s0, '键的大小与位置不动');

  if (await p.ev(`fetch('/api/config').then(r => r.json()).then(c => c.eravonLogin)`)) {
    step('Eravon：在 Eravon 里选身份，另一个标签页带回签名，本页自动接着做');
    const e = await p.ev(`(async () => { window.ek = await AMKeys.generate(); return ek.address; })()`);
    await click('#rf-change-go'); await click('#rf-other'); await p.until('Eravon', `!!document.querySelector('#bind-eravon')`);
    await click('#bind-eravon');
    const link = await p.until('Eravon 链接', `document.querySelector('#bind-open')?.href`); await p.shot('eravon');
    const q = new URLSearchParams(link.split('?')[1]), back = Buffer.from(q.get('back'), 'base64url').toString();
    const said = `eravon.login/1\nsite:${new URL(SITE).hostname}\naddress:${e}\nnonce:${q.get('n')}\nexpires:${q.get('x')}\nback:${createHash('sha256').update(back).digest('hex')}`;
    const sig = await p.ev(`AMKeys.signPersonal(ek.priv, ${J(said)})`);
    await tab(`${back}&eravon_proof=${sig}&eravon_address=${e}&eravon_seat=seller`);
    await p.until('换成 Eravon 地址', `document.querySelector('#rf-address')?.title === ${J(e)}`);
    m = await mine(); ok(m.address === e && m.bound, '收款地址换成这个 Eravon 身份');
    ok(await p.ev(`AM.me().then(a => a.address)`) === user, '登录的仍是原来的账号');
    const left = async () => (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).filter(x => x.type === 'page').length;
    for (let i = 0; i < 30 && await left() > 1; i++) await sleep(100);
    ok(await left() === 1, '回来的那一页办完自己关掉');
    await click('#rf-change-go'); await p.shot('change');
    await p.ev(`[...document.querySelectorAll('#rf-change .opt')].find(b => b.querySelector('.mono')?.title === ${J(w1)}).click()`);
    await p.until('换回钱包', `document.querySelector('#rf-address')?.title === ${J(w1)}`);
    ok((await mine()).address === w1, '绑定过的地址点一下就换');
  } else step('本站没有开 Eravon 登录，跳过');

  step('「我的 › 安全」列出绑定的地址；移除后小面板重新锁上');
  await go('/me.html#security', `!!document.querySelector('#linked .addr')`);
  ok((await text('#linked')).includes('绑定的地址') && !(await p.ev(`document.querySelector('#linked input')`)), '列得出，且不用手填'); await p.shot('security');
  await p.ev(`[...document.querySelectorAll('#linked .addr button')].reduce((q, b) => q, 0)`);
  for (let i = 0; i < 3; i++) { const has = await p.ev(`(() => { const b = document.querySelector('#linked .addr button'); if (b) b.click(); return !!b; })()`); if (!has) break; await sleep(600); }
  await page(); ok((await mine()).bound === false && !!(await p.ev(`document.querySelector('#rf-bind')`)), '地址移除后要重新绑定');

  step('已是别人账号的钱包：绑不走');
  const taken = await wallet(), mineTok = await p.ev(`localStorage.getItem('am.session')`);
  await p.ev(`(async () => { const w = JSON.parse(localStorage.getItem('fake')), c = await AM.api('POST', '/auth/challenge', { address: w.address }); const r = await AM.api('POST', '/auth/login', { address: w.address, nonce: c.nonce, signature: await AMKeys.signPersonal(w.priv, c.message) }); localStorage.setItem('other', JSON.stringify(r.token)); })()`);
  await click('#rf-bind'); await p.until('弹层', `!!document.querySelector('#bind-wallet')`); await click('#bind-wallet');
  ok(await p.until('已有账号', `document.querySelector('#bind .err.on')?.textContent`), '说明：' + await text('#bind .err'));

  step('用钱包登录的账号：不用再绑，一键得到链接，也能撤回');
  await p.ev(`localStorage.setItem('am.session', localStorage.getItem('other'))`); await page();
  ok((await text('#rf-go')) === '生成推广链接' && (await text('#rf-card')).includes('收款地址'), '直接给「生成推广链接」'); await p.shot('ready');
  await click('#rf-go'); await p.until('链接', `!!document.querySelector('#rf-link')`);
  ok((await mine()).address === taken, '收款地址就是登录的钱包');
  await click('#rf-change-go'); await click('#rf-withdraw'); ok((await text('#rf-withdraw')) === '再点一次撤回', '撤回要点两次'); await click('#rf-withdraw');
  await p.until('撤回', `!!document.querySelector('#rf-go')`); ok((await mine()) === null, '已撤回');

  step('英文版');
  await page('/en'); ok((await text('#rf-go')) === 'Get my link', '英文字样'); await click('#rf-go'); await p.until('链接', `!!document.querySelector('#rf-link')`); await p.shot('en'); await p.shot('en', 375, 812);
  ok(await p.ev(`document.documentElement.scrollWidth <= innerWidth`), '手机宽度不溢出');
  ok(!p.errs.length, '页面没有报错 ' + p.errs.join());
  console.log('全部通过'); code = 0;
} catch (e) { console.error(e.message); } finally { chrome.kill(); process.exit(code); }
