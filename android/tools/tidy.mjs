#!/usr/bin/env node
// 应用各页的毛边巡查：六种语言、窄屏与常见宽度各开一次，跑 tools/ui-tidy.js，列出切字、不齐、重叠、贴边、溢字与出界。
//   node tools/tidy.mjs --site <build-site.mjs 做好的 site 目录> --bin <服务器> [--lang zh] [--shots <目录>] [--dark]
import { start } from '../../tools/buying-env.mjs'; import { demo } from '../../tools/buying-demo.mjs'; import { browser } from '../../tools/ui-tab.mjs';
import { spawn } from 'node:child_process'; import { readFileSync, writeFileSync, mkdirSync } from 'node:fs'; import { join, dirname } from 'node:path'; import { fileURLToPath } from 'node:url'; import { tmpdir } from 'node:os';
const here = dirname(fileURLToPath(import.meta.url)), arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; }, only = arg('--lang'), shots = arg('--shots', join(tmpdir(), 'akhuzan-app-tidy')); mkdirSync(shots, { recursive: true });
const port = 21000 + process.pid % 15000, log = console.log; console.log = () => { };
const env = await start({ port, bin: arg('--bin') }), who = await demo(env), srv = spawn('node', [join(here, 'dev.mjs'), '--site', arg('--site'), '--api', env.site, '--port', String(port + 5)], { stdio: 'ignore' }), site = 'http://localhost:' + (port + 5);
const CHECK = readFileSync(join(here, '../../tools/ui-tidy.js'), 'utf8'), { tab, kill } = browser(site, shots), rough = [], sleep = ms => new Promise(r => setTimeout(r, ms));
const click = q => `(() => { const b = document.querySelector(${JSON.stringify(q)}); if (b) b.click(); return !!b; })()`;
const PAGES = { buyer: ['index', 'agents', 'request', 'category', 'list', 'orders', 'parcels', 'messages', 'messages.html#c=1', 'me', 'me.html#account', 'me.html#notify', 'me.html#security', 'me.html#rules', 'me.html#privacy', 'me.html#fav', 'start', 'start.html#faq', 'promote', 'fees', 'data', 'rulings', 'legal', 'about', 'hello', 'list.html?find=1',
    ['request.html#describe', 'true', 'describe'], ['me', 'AM.openLogin(), true', 'login'], ['index', 'AMX.installSheet(null), true', 'install'], ['index', click('#allplaces'), 'places'], ['about', 'document.querySelectorAll(".mrow")[document.querySelectorAll(".mrow").length-4].click(), true', 'lang']],
  agent: ['seller', 'seller-orders', 'seller-parcels', 'seller-messages', 'seller-shop', 'seller-agent', 'seller-start', 'sell', ...[1, 2, 3, 4].map(i => ['sell', `AMX.post.wizard.go(${i}), true`, 'sell' + i]), ['seller-orders', click('[data-upd]'), 'progress'], ['seller-agent', click('.fh'), 'decl']] };
try {
  await Promise.all(Object.entries(PAGES).flatMap(([role, pages]) => ['', 'en/', 'es/', 'ar/', 'fr/', 'id/'].filter(l => !only || only + '/' === (l || 'zh/')).map(async l => {
    const t = await tab(); await t.cdp('Emulation.setUserAgentOverride', { userAgent: 'Mozilla/5.0 (Linux; Android 15) Chrome/131.0.0.0 Mobile AkhuzanApp/0.1.0' }); await t.cdp('Emulation.setTouchEmulationEnabled', { enabled: true }); if (process.argv.includes('--dark')) await t.cdp('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: 'dark' }] });
    await t.cdp('Page.navigate', { url: `${site}/${l}legal.html` }); await sleep(500); await t.ev(`localStorage.setItem('am.session', ${JSON.stringify(JSON.stringify(who[role].token))}); localStorage.setItem('am.buyers', ${JSON.stringify(JSON.stringify(['0x' + 'b2'.repeat(20)]))})`);
    for (const x of pages) { const [p, act, as] = Array.isArray(x) ? x : [x], name = `${(l || 'zh/').slice(0, 2)}-${role}-${(as || p).replace(/[^a-z0-9-]+/g, '_')}`; try {
      await t.cdp('Emulation.setDeviceMetricsOverride', { width: 392, height: 830, deviceScaleFactor: 2, mobile: true }); await t.cdp('Page.navigate', { url: 'about:blank' }); await t.cdp('Page.navigate', { url: `${site}/${l}${p.includes('.html') ? p : p + '.html'}` });
      for (let i = 0; i < 60 && !await t.ev(`!!window.AMApp && document.documentElement.classList.contains('ready') && !document.querySelector('main .sk, main .skl')`).catch(() => false); i++) await sleep(100); await sleep(450); if (act) { await t.ev(act); await sleep(600); }
      for (const w of [392, 344]) { await t.cdp('Emulation.setDeviceMetricsOverride', { width: w, height: 830, deviceScaleFactor: 2, mobile: true }); await sleep(160); for (const r of await t.ev(CHECK)) rough.push(`${name} ${w}: ${r}`); const over = await t.ev('document.documentElement.scrollWidth - innerWidth'); if (over > 1) rough.push(`${name} ${w}: 整页横着多出 ${over}`); if (w === 392) { const s = await t.cdp('Page.captureScreenshot', { format: 'png' }); writeFileSync(join(shots, name + '.png'), Buffer.from((s.result || s).data, 'base64')); } }
    } catch (e) { rough.push(`${name}: ${String(e.message || e).slice(0, 160)}`); } }
    if (t.errs.length) rough.push(`${l}${role} 页面报错 ${[...new Set(t.errs)].join(' | ').slice(0, 300)}`);
  })));
} finally { console.log = log; [...new Set(rough)].forEach(r => log(r)); log(rough.length ? `${rough.length} 处` : '没有毛边'); srv.kill(); kill(); env.stop(); process.exit(rough.length ? 1 : 0); }
