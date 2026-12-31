// 界面验收共用：一个无头 Chrome，每个 tab() 是一位各自登录的用户。
import { spawn } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { CHROME, temp } from './temp.mjs';

const J = JSON.stringify, sleep = ms => new Promise(r => setTimeout(r, ms));
export const step = m => console.log('·', m);
export const ok = (c, m) => { if (!c) { console.error('FAILED:', m); throw new Error(m); } console.log('  ✓', m); };

const TIDY = readFileSync(new URL('./ui-tidy.js', import.meta.url), 'utf8');

export function browser(SITE, SHOTS) {
  const rough = [];
  const cp = 9000 + process.pid % 900, chrome = spawn(CHROME, ['--headless=new', `--remote-debugging-port=${cp}`, `--user-data-dir=${temp('bk-')}`, '--no-first-run', '--no-default-browser-check', '--hide-scrollbars', '--disable-features=BackForwardCache', 'about:blank'], { stdio: 'ignore' });
  /* 中途被掐掉也把浏览器关掉 */
  process.on('exit', () => chrome.kill()); for (const s of ['SIGTERM', 'SIGINT', 'SIGHUP']) process.on(s, () => process.exit(1));
  async function tab() {
    let t; for (let i = 0; i < 200 && !t; i++) { try { t = await (await fetch(`http://127.0.0.1:${cp}/json/version`)).json(); } catch (e) { await sleep(150); } }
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
    const until = async (what, x, secs = 60) => { const at = Date.now(); for (;;) { const v = await ev(x).catch(() => null); if (v) return v; if (Date.now() - at > secs * 1000) { console.error(await ev(`(document.querySelector('.sheet') || document.querySelector('main')).innerText.slice(0, 1500)`).catch(() => ''), errs); throw new Error('等不到：' + what); } await sleep(80); } };
    const text = q => ev(`(document.querySelector(${J(q)}) || {}).innerText || ''`), has = (q, s, secs) => until(`${q} 里的「${s}」`, `((document.querySelector(${J(q)}) || {}).innerText || '').replace(/\\s+/g, ' ').includes(${J(s)})`, secs);
    // 页面还没画好时，等这枚键能点（至多十秒）
    const ready = async q => { for (let i = 0; i < 125 && !await ev(`(b => !!b && !b.disabled)(document.querySelector(${J(q)}))`).catch(() => false); i++) await sleep(80); };
    const click = async q => { await ready(q); return ev(`(() => { const b = document.querySelector(${J(q)}); if (!b || b.disabled) throw new Error('没有这枚键 ' + ${J(q)}); b.click(); })()`); };
    const press = (q, t) => ev(`(() => { const b = [...document.querySelectorAll(${J(q)})].find(x => x.textContent.trim() === ${J(t)}); if (!b || b.disabled) throw new Error('没有这枚键 ' + ${J(t)}); b.click(); })()`);
    const set = o => ev(`(() => { for (const [q, v] of Object.entries(${J(o)})) { const e = document.querySelector(q); if (!e) throw new Error('没有 ' + q); e.value = v; e.dispatchEvent(new Event('input', { bubbles: true })); e.dispatchEvent(new Event('change', { bubbles: true })); } })()`);
    const go = async (path, ready) => { await cdp('Page.navigate', { url: 'about:blank' }); await cdp('Page.navigate', { url: SITE + path }); await until(path, `location.origin === ${J(SITE)} && document.readyState === 'complete' && !!window.AM && !!document.body.innerText.trim() && document.fonts.status === 'loaded'${ready ? ` && (${ready})` : ''}`); };
    /* 截图之前先查一遍毛边：切字、不齐、重叠、出界；有就写出来，最后一并算不过 */
    const shot = async (name, w = 1280, h = 900) => { if (SHOTS) { await cdp('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: w < 500 }); await sleep(250); for (const m of await ev(TIDY)) { rough.push(`${name} ${w}: ${m}`); console.log('  ! ' + name + ' ' + w + ' ' + m); } } if (!SHOTS) return; mkdirSync(SHOTS, { recursive: true }); await cdp('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: w < 500 ? 2 : 1, mobile: w < 500 }); await sleep(350); ok(await ev(`document.documentElement.scrollWidth <= innerWidth + 1`), `${name} 宽 ${w} 不横向溢出`);
      const lm = (await cdp('Page.getLayoutMetrics')).result.cssContentSize, r = await cdp('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true, clip: { x: 0, y: 0, width: w, height: Math.min(lm.height, 2600), scale: 1 } }); writeFileSync(join(SHOTS, `${name}-${w}.png`), Buffer.from(r.result.data, 'base64')); await cdp('Emulation.setDeviceMetricsOverride', { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false }); };
    const api = (m, p, b) => ev(`fetch('/api${p}', { method: '${m}', headers: { 'content-type': 'application/json', authorization: 'Bearer ' + JSON.parse(localStorage.getItem('am.session')) }, body: ${b ? J(J(b)) : 'undefined'} }).then(async r => ({ status: r.status, body: await r.json().catch(() => null) }))`);
    const signUp = async name => { await go('/'); const a = await ev(`(async () => { const k = await AMKeys.generate(), j = (p, b) => fetch('/api' + p, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(b) }).then(r => r.json()), ch = await j('/auth/challenge', { address: k.address }), r = await j('/auth/login', { address: k.address, nonce: ch.nonce, signature: await AMKeys.signPersonal(k.priv, ch.message) }); localStorage.setItem('am.session', JSON.stringify(r.token)); return r.account.address; })()`); const { terms, ...said } = name || {}; await api('PUT', '/me', said);
      /* 卖东西先要有退货条例；要从没设过的走起，传 terms: false */
      if (terms !== false) await api('PUT', '/me/terms', { terms: { give: 3, send: 7, check: 3, days: 0, freight: 'buyer', fault: 'seller' } }); return a; };
    /* 点「下载商品包」，从页面里取出包：{ zip, doc }，doc 是 bundle.json。规格多的一件商品会分成几个包 */
    const packs = async (many = 1, key = '#dl') => {
      await ev(`(() => { window.__zips = []; if (!window.__make) { window.__make = URL.createObjectURL.bind(URL); URL.createObjectURL = b => { if (b && b.type === 'application/zip') window.__zips.push(b); return window.__make(b); }; } document.querySelector(${J(key)}).click(); })()`);
      const l = await until('商品包', `window.__zips.length >= ${many} && Promise.all(window.__zips.map(z => z.arrayBuffer().then(b => { let t = ''; new Uint8Array(b).forEach(x => { t += String.fromCharCode(x); }); return btoa(t); })))`, 12).catch(async e => { console.error('表单没过：', await ev(`[...document.querySelectorAll('.err.on')].map(e => e.dataset.for + ' ' + e.textContent).join(' | ')`)); throw e; });
      return l.map(b64 => { const z = Buffer.from(b64, 'base64'); if (z.readUInt32LE(0) !== 0x04034b50) throw new Error('不是 zip'); const n = z.readUInt32LE(18), at = 30 + z.readUInt16LE(26); return { zip: z, doc: JSON.parse(z.subarray(at, at + n).toString()) }; });
    };
    const pack = async () => { const d = (await packs())[0].doc.drafts[0], src = [...d.description.matchAll(/^source (\S+) (\S+)$/gm)].map(m => ({ platform: m[1], url: m[2] })); return src.length ? { ...d, source: { ...src[0], ...(src.length > 1 ? { more: src.slice(1) } : {}) } } : d; };
    /* 放几张图：页面里现画的 */
    const addImages = async colors => { const was = await ev(`document.querySelectorAll('#drop .thumb').length`); await ev(`(async () => { const dt = new DataTransfer(); for (const c of ${J(colors)}) { const v = document.createElement('canvas'); v.width = 600; v.height = 800; const x = v.getContext('2d'); x.fillStyle = c; x.fillRect(0, 0, 600, 800); x.fillStyle = 'rgba(255,255,255,.8)'; x.fillRect(150, 300, 300, 200); dt.items.add(new File([await new Promise(r => v.toBlob(r, 'image/png'))], c.slice(1) + '.png', { type: 'image/png' })); } const f = document.getElementById('f-img'); f.files = dt.files; f.onchange(); })()`); await until('图片', `document.querySelectorAll('#drop .thumb').length === ${was + colors.length}`); };
    /* 选国家：点开那枚按钮，按两位码搜到那一格点下；multi 时选完关掉 */
    const pick = async (key, ...ccs) => { await until('上一个收起', `!document.querySelector('.ppick')`); await click(key); await until('选国家', `!!document.querySelector('.ppick')`); for (const cc of ccs) { await set({ '#pl-q': cc.toLowerCase() }); await until('这一格 ' + cc, `!!document.querySelector('.ppick [data-cc="${cc}"]')`); await click(`.ppick [data-cc="${cc}"]`); } await ev(`(() => { const p = document.querySelector('.ppick'), b = p && p.closest('.sheet').querySelector('footer .btn.primary'); if (b) b.click(); })()`); await until('选好', `!document.querySelector('.ppick')`); };
    return { pick, cdp, ev, until, text, has, click, press, set, go, shot, api, signUp, pack, packs, addImages, errs };
  }
  return { tab, rough, kill: () => chrome.kill() };
}
