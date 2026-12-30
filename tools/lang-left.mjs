#!/usr/bin/env node
// 漏译巡查：同一页在英文与另一种语言里各打开一次，列出两边一字不差的句子（按键、提示、占位文字都算）。商品、店名这类数据不算。
//   node tools/lang-left.mjs [--bin <服务器>]
import { start, REPO } from './buying-env.mjs'; import { demo } from './buying-demo.mjs'; import { browser } from './ui-tab.mjs'; import { join } from 'node:path'; import { tmpdir } from 'node:os'; import { mkdirSync } from 'node:fs';
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const log = console.log; console.log = () => { };
const env = await start({ port: 20000 + process.pid % 20000 * 2, bin: arg('--bin', join(REPO, 'target/debug/akhuzan-market')) }), who = await demo(env), dir = join(tmpdir(), 'akhuzan-left'); mkdirSync(dir, { recursive: true });
const { tab, kill } = browser(env.site, dir);
const PAGES = { buyer: ['', 'agents.html', 'request.html', 'category.html', 'list.html', 'orders.html', 'parcels.html', 'messages.html', 'me.html', 'me.html#account', 'me.html#notify', 'me.html#security', 'me.html#rules', 'me.html#privacy', 'me.html#fav', 'start.html', 'promote.html', 'fees.html', 'data.html', 'rulings.html', 'legal.html'],
  agent: ['seller.html', 'seller-items.html', 'seller-orders.html', 'seller-parcels.html', 'seller-messages.html', 'seller-shop.html', 'seller-agent.html', 'sell.html', 'seller-start.html'] };
const READ = `(() => { const out = new Set(), add = s => { s = (s || '').replace(/\\s+/g, ' ').trim(); if (/[A-Za-z]{3,}/.test(s)) out.add(s); };
  const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT); for (let n; n = w.nextNode();) if (!n.parentElement.closest('script,style,pre,code,.langsw')) add(n.data);
  for (const e of document.querySelectorAll('[placeholder],[title],[aria-label]')) for (const a of ['placeholder', 'title', 'aria-label']) add(e.getAttribute(a)); return [...out]; })()`;
const left = {}, LANGS = ['en', 'es', 'ar', 'fr', 'id'];
try {
  const got = {};
  await Promise.all(LANGS.flatMap(l => Object.entries(PAGES).map(async ([role, pages]) => { const t = await tab(); await t.go('/' + l + '/', 'true'); await t.ev(`localStorage.setItem('am.session', ${JSON.stringify(JSON.stringify(who[role].token))}); localStorage.setItem('am.buyers', ${JSON.stringify(JSON.stringify(['0x' + 'b2'.repeat(20)]))})`);
    for (const p of pages) { for (let k = 0; ; k++) try { await t.go(`/${l}/${p}`, `!document.querySelector('main .sk, main .skl')`); break; } catch (e) { if (k > 1) throw e; } await new Promise(r => setTimeout(r, 700)); got[l + role + p] = await t.ev(READ); } })));
  for (const l of LANGS.slice(1)) for (const [role, pages] of Object.entries(PAGES)) for (const p of pages) { const en = new Set(got['en' + role + p]); for (const s of got[l + role + p]) if (en.has(s)) (left[s] = left[s] || new Set()).add(l + ' ' + (p || 'index')); }
} finally { console.log = log; kill(); env.stop(); }
for (const [s, at] of Object.entries(left).sort((a, b) => b[1].size - a[1].size)) log(`${s.slice(0, 110)}  ·  ${[...at].slice(0, 3).join(', ')}${at.size > 3 ? ` +${at.size - 3}` : ''}`);
process.exit(0);
