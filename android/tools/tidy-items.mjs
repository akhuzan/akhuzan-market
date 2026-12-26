#!/usr/bin/env node
// 商品页、店铺页、代购页与列表的毛边巡查。这几页要有商品才看得到，用示例数据的服务器：
//   node tools/tidy-items.mjs --site-url http://localhost:8782     （dev.mjs 接在样张模式的服务器上）
import { browser } from '../../tools/ui-tab.mjs'; import { readFileSync } from 'node:fs'; import { tmpdir } from 'node:os'; import { fileURLToPath } from 'node:url';
const at = process.argv.indexOf('--site-url'), site = at > 0 ? process.argv[at + 1] : 'http://localhost:8782', { tab, kill } = browser(site, tmpdir()), sleep = ms => new Promise(r => setTimeout(r, ms));
const CHECK = readFileSync(fileURLToPath(new URL('../../tools/ui-tidy.js', import.meta.url)), 'utf8'), out = [];
const cat = await (await fetch(site + '/data/catalog.json')).json(), id = n => cat.items.find(i => i.item === 'sample-i' + n)?.id || cat.items[n].id, ag = (await (await fetch(site + '/data/agents.json')).json()).agents[0];
const PAGES = [`item.html?id=${id(12)}`, `item.html?id=${id(10)}`, `item.html?id=${(cat.items.find(i => i.phases && i.phases.length > 1) || cat.items[2]).id}`, `item.html?id=${(cat.items.find(i => i.parts && i.parts.length > 1) || cat.items[3]).id}`, `shop.html?s=${cat.items[0].seller}`, `agent.html?a=${ag.account || ag.address}`, 'list.html?c=electronics', 'index.html'];
await Promise.all(['', 'en/', 'es/', 'ar/', 'fr/', 'id/'].map(async l => { const t = await tab(); await t.cdp('Emulation.setUserAgentOverride', { userAgent: 'Mozilla/5.0 (Linux; Android 15) Chrome/131.0.0.0 Mobile AkhuzanApp/0.1.0' });
  for (const p of PAGES) { await t.cdp('Emulation.setDeviceMetricsOverride', { width: 392, height: 830, deviceScaleFactor: 1, mobile: true }); await t.cdp('Page.navigate', { url: `${site}/${l}${p}` }); for (let i = 0; i < 60 && !await t.ev(`document.documentElement.classList.contains('ready') && !document.querySelector('main .sk')`).catch(() => false); i++) await sleep(100); await sleep(700);
    for (const w of [392, 344]) { await t.cdp('Emulation.setDeviceMetricsOverride', { width: w, height: 830, deviceScaleFactor: 1, mobile: true }); await sleep(180); for (const r of await t.ev(CHECK)) out.push(`${l || 'zh/'}${p.replace(/=.*/, '')} ${w}: ${r}`); } }
  if (t.errs.length) out.push(l + ' 报错 ' + t.errs.slice(0, 2).join(' | ').slice(0, 200)); }));
const u = [...new Set(out)]; u.slice(0, 70).forEach(x => console.log(x.slice(0, 210))); console.log(u.length ? `${u.length} 处` : '没有毛边'); kill(); process.exit(u.length ? 1 : 0);
