#!/usr/bin/env node
// 验收：用 Eravon 或钱包登录的账号设用户名和密码，从界面走到底。
//
//   node tools/e2e-password-ui.mjs --bin <akhuzan-market> [--shots <文件夹>]
//
// 自己起一个临时的服务器（开 Eravon 登录，不读链），用本机 Chrome 的无头模式。Eravon 由本脚本照协议签名后回到 signin.html。
// 每一步换一个访客地址，所以不用等登录接口的限速。
import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { writeFileSync, mkdirSync, rmSync, existsSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { CHROME, temp } from './temp.mjs';

const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const ROOT = fileURLToPath(new URL('..', import.meta.url)), BIN = arg('--bin', join(ROOT, 'target/debug/akhuzan-market')), SHOTS = arg('--shots');
const J = JSON.stringify;
const sleep = ms => new Promise(r => setTimeout(r, ms)), step = m => console.log('·', m);
const ok = (c, m) => { if (!c) { console.error('FAILED:', m); throw new Error(m); } console.log('  ✓', m); };
const dir = temp('akhuzan-pw-'), port = 20000 + process.pid % 20000 * 2, SITE = `http://localhost:${port}`;
writeFileSync(join(dir, 'config.toml'), `listen = "127.0.0.1:${port}"\ndata_dir = ${J(join(dir, 'data'))}\nweb_dir = ${J(join(ROOT, 'web'))}\nsite_origin = "${SITE}"\nsecret = "${'ab'.repeat(32)}"\nclient_ip_header = "X-Visitor"\nbuyer_proofs = true\neravon_login = true\n`);
// 页面要有一份目录才打得开；不读链的服务器没有，给它一份空的
const pub = join(dir, 'data', 'public'); mkdirSync(pub, { recursive: true });
const put = (f, v) => { if (!existsSync(join(pub, f))) writeFileSync(join(pub, f), J(v)); };
put('catalog.json', { format: 'akhuzan.market.catalog/1', categories: [], platforms: [], chains: [{ id: 1, key: 'mainnet', name: 'Ethereum', nameZh: '以太坊主网', short: 'Ethereum', shortZh: '以太坊', explorer: 'https://etherscan.io', usdc: '0x' + '0'.repeat(40) }], contracts: {}, guild: { address: '0x' + '1'.repeat(40), name: '示例行会', nameEn: 'Sample guild' }, heads: {}, items: [], referrers: [], sellers: [] });
put('profiles.json', { profiles: [] }); put('state.json', { funds: {} }); put('stock.json', {});
let log = ''; const srv = spawn(BIN, ['--config', join(dir, 'config.toml'), 'run'], { stdio: ['ignore', 'pipe', 'pipe'] }); srv.stdout.on('data', x => log += x); srv.stderr.on('data', x => log += x);
const cp = port + 1, chrome = spawn(CHROME, ['--headless=new', `--remote-debugging-port=${cp}`, `--user-data-dir=${join(dir, 'chrome')}`, '--no-first-run', '--no-default-browser-check', '--hide-scrollbars', 'about:blank'], { stdio: 'ignore' });
let code = 1, visitor = 0;
async function tab(ctx, url, ua) {
  let t; for (let i = 0; i < 200 && !t; i++) { try { t = await (await fetch(`http://127.0.0.1:${cp}/json/version`)).json(); } catch (e) { await sleep(150); } }
  const ws = new WebSocket(t.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r);
  let id = 0, sid; const waiting = new Map(), errs = [];
  ws.onmessage = m => { const d = JSON.parse(m.data); if (d.id) { waiting.get(d.id)?.(d); waiting.delete(d.id); } else if (d.method === 'Runtime.exceptionThrown') errs.push(d.params.exceptionDetails.exception?.description?.slice(0, 240)); };
  const raw = (method, params = {}, s) => new Promise(r => { const i = ++id; waiting.set(i, r); ws.send(J({ id: i, method, params, ...(s ? { sessionId: s } : {}) })); });
  if (ctx === 'new') ctx = (await raw('Target.createBrowserContext')).result.browserContextId;
  const target = (await raw('Target.createTarget', { url: 'about:blank', ...(ctx ? { browserContextId: ctx } : {}) })).result.targetId; sid = (await raw('Target.attachToTarget', { targetId: target, flatten: true })).result.sessionId;
  const cdp = (m, p) => raw(m, p, sid), ev = async x => { const r = await cdp('Runtime.evaluate', { expression: x, awaitPromise: true, returnByValue: true }); if (r.error && /navigated|context/i.test(r.error.message)) return undefined; /* 这一下点得页面换了：没有回值 */ if (r.result.exceptionDetails) throw new Error(x.slice(0, 80) + J(r.result.exceptionDetails).slice(0, 400)); return r.result.result.value; };
  for (const d of ['Page', 'Runtime', 'Network']) await cdp(d + '.enable'); await cdp('Emulation.setFocusEmulationEnabled', { enabled: true }); if (ua) await cdp('Emulation.setUserAgentOverride', { userAgent: ua, platform: 'iPhone' });
  const fresh = () => cdp('Network.setExtraHTTPHeaders', { headers: { 'X-Visitor': `198.51.100.${++visitor}` } }); await fresh();
  const until = async (what, x, secs = 12) => { const at = Date.now(); for (;;) { const v = await ev(x).catch(() => null); if (v) return v; if (Date.now() - at > secs * 1000) { console.error(await ev(`document.querySelector('.sheet,main')?.innerText`), errs); throw new Error('等不到：' + what); } await sleep(80); } };
  const click = q => ev(`(() => { const b = document.querySelector(${J(q)}); if (!b || b.disabled) throw new Error('没有这枚键 ' + ${J(q)}); b.click(); })()`), text = q => ev(`document.querySelector(${J(q)})?.innerText.replace(/\\s+/g, ' ') || ''`);
  const fill = vs => ev(`(() => { const I = [...document.querySelectorAll('.sheet .mask, .sheet input')]; ${J(vs)}.forEach((v, i) => { I[i].value = v; I[i].dispatchEvent(new Event('input', { bubbles: true })); }); })()`);
  const go = async (path, ready) => { await cdp('Page.navigate', { url: path.startsWith('http') ? path : SITE + path }); await sleep(250); await until(path, ready || `!!window.AM`); };
  const shot = async (name, w = 1280, h = 860) => { if (!SHOTS) return; mkdirSync(SHOTS, { recursive: true }); await cdp('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 2, mobile: w < 500 }); await sleep(450); ok(await ev(`document.documentElement.scrollWidth <= innerWidth`), `${name} ${w} 不溢出`); writeFileSync(join(SHOTS, `${name}-${w}.png`), Buffer.from((await cdp('Page.captureScreenshot', { format: 'png' })).result.data, 'base64')); };
  /* 登录之后页面会自己重载，正赶上时读不到：再读一次 */
  const me1 = () => ev(`(async () => { const t = JSON.parse(localStorage.getItem('am.session') || 'null'); if (!t) return null; const r = await fetch('/api/me', { headers: { authorization: 'Bearer ' + t } }); return r.ok ? r.json() : null; })()`);
  const me = async () => { for (let i = 0; ; i++) { const v = await me1().catch(() => undefined); if (v !== undefined || i > 20) return v; await new Promise(r => setTimeout(r, 200)); } };
  return { cdp, ev, until, click, text, fill, go, shot, errs, me, fresh, ctx, close: () => cdp('Page.close') };
}
try {
  for (let i = 0; i < 60; i++) { try { if ((await fetch(SITE + '/api/config')).ok) break; } catch (e) { await sleep(100); } }
  const p = await tab(); await p.go('/');
  const E = await p.ev(`AMKeys.generate().then(k => ({ priv: k.priv, address: k.address }))`);
  // 照 Eravon 的做法：读登录链接，签名，在另一个标签页打开回跳地址
  const eravon = async (from, ready, who = E, at = '#lg-open') => { const link = await from.until('Eravon 链接', `document.querySelector('${at}')?.href`), q = new URLSearchParams(link.split('?')[1]), back = Buffer.from(q.get('back'), 'base64url').toString();
    const said = `eravon.login/1\nsite:localhost\naddress:${who.address}\nnonce:${q.get('n')}\nexpires:${q.get('x')}\nback:${createHash('sha256').update(back).digest('hex')}`, sig = await from.ev(`AMKeys.signPersonal(${J(who.priv)}, ${J(said)})`), t = await tab(from.ctx);
    await t.go(`${back}&eravon_proof=${sig}&eravon_address=${who.address}&eravon_seat=buyer`, ready); return t; };
  const login = async t => { await t.fresh(); await t.ev(`AM.openLogin()`); await t.until('登录框', `!!document.querySelector('.sheet .form input')`); }, FORM = `!!document.querySelector('#pw-form')`, title = t => t.text('.mask:last-of-type .sheet header b'), titled = (t, want) => t.until('标题「' + want + '」', `[...document.querySelectorAll('.mask:not(.bye) .sheet header b')].at(-1)?.innerText.trim() === ${J(want)}`);
  const byPass = async (t, u, w) => { await login(t); await t.fill([u, w]); await t.ev(`[...document.querySelectorAll('.sheet .btn.primary')].at(-1).click()`); };

  step('第一次用 Eravon 登录：回来的那一页把结果交给原来的一页，由原来的一页接着问');
  await login(p); await p.shot('login'); await p.click('#lg-eravon'); await p.until('等 Eravon 的一屏', `!!document.querySelector('#lg-wait .evq')`); await p.click('#lg-wait .evq'); ok(await p.ev(`(() => { const r = document.querySelector('.evpop').getBoundingClientRect(), e = document.elementFromPoint(r.left + r.width / 2, r.top + 20); return !!e.closest('.evpop'); })()`), '登录窗口里也能看 Eravon 是什么，说明浮在窗口上面'); await p.shot('login-evq'); await p.ev(`dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))`); ok(await p.ev(`!document.querySelector('.evpop') && !!document.querySelector('#lg-wait')`), '收起说明，登录窗口还在'); await p.click('#lg-open'); await p.until('没装的，出安装说明', `!!document.querySelector('.appsheet')`, 6); await p.shot('login-install'); await p.ev(`[...document.querySelectorAll('.sheet .x')].at(-1).click()`); await p.until('关掉安装说明，登录还在等', `!document.querySelector('.appsheet') && !!document.querySelector('#lg-wait')`); const DONE = `!!document.querySelector('#tabdone')`; let t2 = await eravon(p, DONE); ok((await t2.text('#tabdone')).includes('可以关闭本页') && !await t2.ev(FORM), '回来的一页交出去了，写明可以关（脚本开的测试页自己关不掉）'); ok(!t2.errs.length, '没有报错 ' + t2.errs); await t2.shot('handed'); await t2.close();
  await p.until('原来的一页问', FORM); await titled(p, '设置用户名和密码'); await p.shot('ask'); await p.shot('ask', 375, 760); ok((await p.text('#pw-form')).includes('用于在其他设备上登录') && (await p.text('#pw-skip')) === '暂不设置', '说明与「暂不设置」');
  await p.fill(['ab', 'password-1', 'password-1']); await p.click('#pw-save'); await p.until('用户名太短', `document.querySelector('#pw-form .err.on')?.innerText.includes('用户名格式无效')`);
  await p.fill(['Eve_1', 'short', 'short']); await p.click('#pw-save'); await p.until('密码太短', `document.querySelector('#pw-form .err.on')?.innerText.includes('密码太短')`);
  await p.fill(['Eve_1', 'password-1', 'password-2']); await p.click('#pw-save'); await p.until('两遍不同', `document.querySelector('#pw-form .err.on')?.innerText.includes('不一致')`);
  const guessed = await p.ev(`document.querySelector('#lg-place').dataset.v`); ok(guessed === (await p.ev(`AM.pl.guess()`)), '所在地先按时区填好');
  await p.fill(['Eve_1', 'password-1', 'password-1']); await p.click('#pw-save'); await p.until('设好', `!document.querySelector('.mask.on')`, 20);
  await p.until('所在地随之记下', `fetch('/api/me/records', { headers: { authorization: 'Bearer ' + JSON.parse(localStorage.getItem('am.session')) } }).then(r => r.json()).then(r => r.place === ${JSON.stringify(guessed)})`);
  let m = await p.me(); ok(m.username === 'eve_1' && m.address === E.address && !m.made, '账号仍是这个 Eravon 地址，多了用户名'); await p.until('原来的一页接着做', `!document.querySelector('.mask.on') && !!window.AM`);
  ok(!/"am\.key"/.test(await p.ev('JSON.stringify(localStorage)')), '本机没有留下钥'); 

  step('另一台设备（iPhone，没有 Eravon）：凭用户名和密码进同一个账号');
  const phone = await tab('new', null, 'Mozilla/5.0 (iPhone; CPU iPhone OS 19_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/19.0 Mobile/15E148 Safari/604.1'); await phone.go('/');
  await byPass(phone, 'EVE_1', 'password-1'); for (let i = 0; i < 100 && !(m = await phone.me()); i++) await sleep(100); ok(m && m.address === E.address, '同一个账号'); await phone.until('登录框收起', `!document.querySelector('.mask.on') && !!window.AM`); ok(!await phone.ev(FORM), '有密码的不再问');

  step('「安全」：列出用户名，能改、能移除；没有助记词这一行');
  await p.go('/me.html#security', `!!document.querySelector('#pw-now')`); ok((await p.text('#pw-now')) === 'eve_1' && !(await p.text('#me')).includes('助记词') && (await p.text('#me')).includes('Eravon 或外部钱包'), '登录方式仍是 Eravon'); await p.shot('security'); await p.shot('security', 375, 760);
  ok(!(await p.ev(`AM.ownAddrs(AM.session.account).length`) !== 1), '归本账号的地址只有 Eravon 那一个');

  step('忘了用户名和密码：用 Eravon 登录，随即重新设置，不问旧的');
  await p.ev('AM.logout()'); await p.go('/'); await login(p); await p.ev(`[...document.querySelectorAll('.sheet .linkbtn')].find(b => b.textContent === '忘记了？').click()`); await p.until('忘记了', `document.querySelector('.sheet').innerText.includes('忘记用户名或密码')`); ok(await p.ev(`(() => { const b = [...document.querySelectorAll('.sheet .acts .btn')].at(-1).getBoundingClientRect(), s = document.querySelector('.sheet').getBoundingClientRect(); return b.left - s.left < 40; })()`), '「返回」在左下'); await p.shot('forgot'); await p.shot('forgot', 375, 760);
  await p.click('#lg-eravon'); t2 = await eravon(p, DONE); await t2.close(); await p.until('重设', FORM); ok(await title(p) === '重新设置用户名和密码' && await p.ev(`document.querySelector('#pw-form input').value`) === 'eve_1', '写着原来的用户名，没有要旧密码'); await p.shot('reset');
  await p.fill(['eve_new', 'password-3', 'password-3']); await p.click('#pw-save'); await p.until('设好', `!document.querySelector('.mask.on') && !!window.AM`, 20);
  step('原来那一页已经不在等了：回来的一页自己做完');
  await p.ev(`AM.logout()`); await p.go('/'); await login(p); await p.click('#lg-eravon'); t2 = await eravon({ ...p, until: async (...a) => { const l = await p.until(...a); await p.click('.sheet .x'); await p.until('框收起', `!document.querySelector('.sheet')`); return l; } }, `/已登录/.test(document.querySelector('.paid h1')?.innerText || '')`); ok(!await t2.ev(DONE), '照旧写已登录，给继续的键'); await t2.close();
  ok((await p.me()).username === 'eve_new' && (await phone.me()) === null, '用户名与密码都换了，别的设备退出');
  await phone.go('/'); await byPass(phone, 'eve_1', 'password-1'); await phone.until('旧的不能用', `document.querySelector('.sheet .err.on')?.innerText.includes('用户名或密码错误')`); await phone.fill(['eve_new', 'password-3']); await phone.ev(`[...document.querySelectorAll('.sheet .btn.primary')].at(-1).click()`); await phone.until('新的能用', `!document.querySelector('.mask.on') && !!window.AM`, 20); ok((await phone.me()).address === E.address, '旧的作废，新的能用');
  await phone.ev('AM.logout()'); await phone.go('/'); await login(phone); await phone.ev(`[...document.querySelectorAll('.sheet .linkbtn')].find(b => b.textContent === '忘记了？').click()`); await phone.until('iPhone 上', `document.querySelector('.sheet').innerText.includes('请在装有 Eravon 的设备上重新设置')`); ok(!await phone.ev(`!!document.querySelector('#lg-eravon')`), 'iPhone 上写明去哪里重设');

  step('移除：点两次；密码随之作废，也不再问');
  await p.go('/me.html#security', `!!document.querySelector('#pw-off')`); await p.click('#pw-off'); ok((await p.text('#pw-off')) === '再点一次移除', '点一次先确认'); await p.click('#pw-off'); await p.until('已移除', `document.querySelector('#pw-now')?.innerText === '未设置'`); m = await p.me(); ok(m.username === null && !m.askPassword, '已移除');
  await phone.go('/'); await byPass(phone, 'eve_new', 'password-3'); await phone.until('不能登录', `document.querySelector('.sheet .err.on')?.innerText.includes('用户名或密码错误')`);
  await p.click('#pw-set'); await p.until('再设', FORM); ok(await title(p) === '设置用户名和密码' && (await p.text('#pw-skip')) === '取消', '在这里随时能再设'); await p.click('#pw-skip'); await p.until('收起', `!document.querySelector('.mask.on')`);

  step('用外部钱包登录的也问；用叉离开算没答，下次再问；「暂不设置」以后不问');
  const w = await tab('new'); await w.cdp('Page.addScriptToEvaluateOnNewDocument', { source: `window.ethereum = { request: async ({ method, params }) => { window.wk ??= JSON.parse(localStorage.getItem('fake') || 'null'); if (method === 'eth_requestAccounts') return [wk.address]; return AMKeys.signPersonal(wk.priv, new TextDecoder().decode(AMKeys.unhex(params[0]))); } };` });
  await w.go('/'); await w.ev(`AMKeys.generate().then(k => localStorage.setItem('fake', JSON.stringify({ address: k.address, priv: k.priv })))`); await w.go('/');
  // 登录完成后页面会重开：先在旧页上留个记号，记号没了、AM 又在，才算重开好了
  await login(w); await w.click('#lg-wallet'); await w.until('钱包登录后问', FORM); await w.ev(`window.before = 1; document.querySelector('.sheet header .x').click()`); await w.until('用叉离开也已登录', `!window.before && !!window.AM`); ok((await w.me()).askPassword === true, '没答，下次再问');
  await w.ev('AM.logout()'); await w.go('/'); await login(w); await w.click('#lg-wallet'); await w.until('又问', FORM); await w.ev('window.before = 1'); await w.click('#pw-skip'); await w.until('收起', `!window.before && !!window.AM`); ok((await w.me()).askPassword === false, '记住了');
  await w.ev('AM.logout()'); await w.go('/'); await login(w); await w.ev('window.before = 1'); await w.click('#lg-wallet'); for (let i = 0; i < 50 && !(await w.me()); i++) await sleep(100); await w.until('直接登录', `!window.before && !!window.AM`); ok((await w.me()) && !await w.ev(FORM), '不再问');

  step('绑定新地址：不替他预选旧的；选到绑过的写明没有新增，选新的才算');
  const fresh = await p.ev(`AMKeys.generate()`);
  await p.go('/me.html#security', `!!document.querySelector('#linked-add')`); const n0 = await p.ev(`document.querySelectorAll('#linked .addr').length`); await p.click('#linked-add'); await p.until('选项', `!!document.querySelector('#bind-eravon')`); await p.click('#bind-eravon');
  ok(!/[?&]a=/.test(await p.until('链接', `document.querySelector('#bind-open')?.getAttribute('href')`)), '链接不点名上次的地址');
  const b1 = await eravon(p, `!!document.querySelector('#signin h1')`, E, '#bind-open'); await p.until('原页写明没有新增', `document.querySelector('#bind .err.on')?.textContent.includes('本次未新增地址')`, 20); ok(await p.ev(`!!document.querySelector('#bind-eravon')`), '回到选择，可以再来'); await p.shot('bind-again'); await b1.close?.();
  await p.click('#bind-eravon'); const b2 = await eravon(p, `!!document.querySelector('#signin h1')`, fresh, '#bind-open'); await p.until('多了一个', `!document.querySelector('.mask.on') && document.querySelectorAll('#linked .addr').length === ${n0 + 1}`, 20); ok(true, '新地址绑好'); await b2.close?.();

  step('直接打开登录页：不说失败；在别处登录好了，这一页跟上');
  const d = await tab('new'); await d.go('/signin.html', `!!document.querySelector('#signin h1')`); ok((await d.text('#signin h1')) === '登录' && !(await d.text('#signin')).includes('失效'), '还没有开始登录，不写失败'); await d.shot('signin-bare');
  await d.ev(`localStorage.setItem('am.session', ${J(await p.ev(`localStorage.getItem('am.session')`))}); document.dispatchEvent(new Event('visibilitychange'))`); await d.until('跟上', `!!document.querySelector('#signin .pmark.ok')`); await d.close();

  step('英文');
  await p.go('/en/me.html#security', `!!document.querySelector('#pw-set')`); await p.click('#pw-set'); await p.until('表单', FORM); ok(await title(p) === 'Set a user name and password', '标题'); await p.shot('en'); await p.shot('en', 320, 640);
  for (const [n, t] of Object.entries({ p, phone, w })) ok(!t.errs.length, `${n} 没有报错 ${t.errs}`);
  console.log('\n全部通过'); code = 0;
} catch (e) { console.error(String(e && e.stack || e)); console.error(log.split('\n').filter(x => /ERROR|panick/.test(x)).slice(-5).join('\n')); }
chrome.kill(); srv.kill(); await sleep(300); try { rmSync(dir, { recursive: true, force: true }); } catch (e) { }
process.exit(code);
