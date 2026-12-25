#!/usr/bin/env node
// 界面毛边巡查：把每一页在桌面、平板与手机宽度、中英两版各打开一次，跑 tools/ui-tidy.js，列出切字、不齐、重叠、贴边与出界。
//   node tools/ui-tidy.mjs [--site http://127.0.0.1:8758] [--shots <目录>]     没给 --site 时自己起一台带例子的（tools/buying-env.mjs --demo）
import { start, REPO } from './buying-env.mjs';
import { demo } from './buying-demo.mjs';
import { browser } from './ui-tab.mjs';
import { join } from 'node:path';
import { mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const given = arg('--site'), env = given ? { site: given, stop() { } } : await start({ port: 20000 + process.pid % 20000, bin: arg('--bin', join(REPO, 'target/debug/akhuzan-market')) });
const who = given ? null : await demo(env), shots = arg('--shots', join(tmpdir(), 'akhuzan-tidy')); mkdirSync(shots, { recursive: true });
const { tab, rough, kill } = browser(env.site, shots);
const PAGES = [['buyer', ['', 'agents.html', 'request.html', 'category.html', 'list.html', 'orders.html', 'parcels.html', 'messages.html', 'me.html', 'me.html#account', 'me.html#notify', 'me.html#security', 'me.html#rules', 'me.html#privacy', 'me.html#fav', 'start.html', 'promote.html', 'fees.html', 'data.html', 'rulings.html', 'legal.html']],
  ['agent', ['seller.html', 'seller-orders.html', 'seller-parcels.html', 'seller-messages.html', 'seller-shop.html', 'seller-agent.html', 'sell.html', 'seller-start.html']]];
const log = console.log; console.log = () => { };
try {
  await Promise.all(PAGES.flatMap(([role, pages]) => [['', [1280, 375]], ['en/', [1280, 375]]].map(async ([lang, widths]) => {
    const t = await tab(); await t.go('/' + lang, 'true');
    if (who) await t.ev(`localStorage.setItem('am.session', ${JSON.stringify(JSON.stringify(who[role].token))}); localStorage.setItem('am.buyers', ${JSON.stringify(JSON.stringify(['0x' + 'b2'.repeat(20)]))})`);
    for (const p of pages) { try { await t.go('/' + lang + p, `!document.querySelector('main .sk, main .skl')`); await new Promise(r => setTimeout(r, 500)); for (const w of widths) await t.shot(`${lang ? 'en-' : ''}${(p || 'index').replace(/[^a-z-]+/g, '_')}`, w, w < 500 ? 812 : 900); } catch (e) { rough.push(`${lang}${p}: ${String(e.message || e).slice(0, 160)}`); } }
    if (t.errs.length) rough.push(`${role} ${lang} 页面报错 ${t.errs.join(' | ').slice(0, 300)}`);
  })));
} finally { console.log = log; [...new Set(rough)].forEach(r => log(r)); log(rough.length ? `${rough.length} 处` : '没有毛边'); kill(); env.stop(); process.exit(rough.length ? 1 : 0); }
