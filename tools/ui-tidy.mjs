#!/usr/bin/env node
// 界面毛边巡查：把每一页在桌面、平板与手机宽度、六种语言各打开一次，跑 tools/ui-tidy.js，列出切字、不齐、重叠、贴边与出界。
//   node tools/ui-tidy.mjs [--site http://127.0.0.1:8758] [--shots <目录>]     没给 --site 时自己起一台带例子的（tools/buying-env.mjs --demo）
import { start, REPO } from './buying-env.mjs';
import { demo } from './buying-demo.mjs';
import { browser } from './ui-tab.mjs';
import { join } from 'node:path';
import { mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const given = arg('--site'), env = given ? { site: given, stop() { } } : await start({ extra: `[mail]\nsmtp = "smtp://127.0.0.1:9"\nuser = "u"\npassword = "p"\nfrom = "noreply@example.org"\n[support]\naccount = "0x${'5e'.repeat(20)}"\nemail = "support@akhuzanmarket.xyz"\n[ai]\nkey = "k"\napi = "http://127.0.0.1:9"\n`, port: 20000 + process.pid % 2000 * 10, bin: arg('--bin', join(REPO, 'target/debug/akhuzan-market')) });
const who = given ? null : await demo(env), shots = arg('--shots', join(tmpdir(), 'akhuzan-tidy')); mkdirSync(shots, { recursive: true });
const { tab, rough, kill } = browser(env.site, shots);
const PAGES = [['buyer', ['', 'agents.html', 'request.html', 'category.html', 'list.html', 'orders.html', 'parcels.html', 'messages.html', 'me.html', 'me.html#account', 'me.html#notify', 'me.html#security', 'me.html#rules', 'me.html#privacy', 'me.html#fav', 'wants.html', 'my-wants.html', 'want-new.html', 'connect-ai.html', 'start.html', 'promote.html', 'fees.html', 'data.html', 'rulings.html', 'legal.html', 'support.html', 'mail-off.html#t=' + '0'.repeat(40)]],
  ['agent', ['seller.html', 'seller-items.html', 'seller-orders.html', 'seller-parcels.html', 'seller-messages.html', 'seller-shop.html', 'seller-shop.html#terms', 'seller-shop.html#account', 'seller-agent.html', 'sell.html', 'seller-start.html', 'connect-ai.html?e=app', 'photos.html?k=00']]];
/* 弹窗与演练站的「复制链接」键：先在页面里走到那一步，再查。item 是第一件在售商品 */
const click = q => `(() => { const b = document.querySelector(${JSON.stringify(q)}); if (b) b.click(); return !!b; })()`;
const STEPS = [['buyer', 'wants.html', 'want-b', click('.card.want')], ['buyer', 'my-wants.html', 'offers', click('.wrow:last-child')], ['buyer', 'want-new.html?q=tea', 'cards', click('#w-card')], ['agent', 'seller.html', 'want', click('.card.want')], ['agent', 'seller.html?v=mine', 'mybids', `!!document.querySelector('.card.want')`],['buyer', '', 'places', click('#allplaces')], ['buyer', 'agents.html?to=SY', 'want', `!!document.querySelector('.wantbox')`], ['buyer', 'agents.html?to=JP', 'to', `!!document.querySelector('.ag')`], ['buyer', 'agents.html?to=', 'map', `!!document.querySelector('.wmap .land')`], ['buyer', 'start.html', 'install', `!!AM.pl.installSheet('eravon://launch?e=x')`],
  ['buyer', 'request.html#describe', 'describe', `!!document.querySelector('.reqitem')`], ['buyer', 'agents.html', 'agent-sheet', click('.ag')], ['buyer', 'orders.html', 'paste', click('#rc-paste')], ['buyer', 'fees.html', 'help', click('.hpkey')], ['buyer', 'fees.html', 'help-ai', `(() => { document.querySelector('.hpkey').click(); const b = document.querySelector('#hp-ai'); if (b) b.click(); return !!b; })()`], ['buyer', 'fees.html', 'help-man', `(() => { document.querySelector('.hpkey').click(); const b = document.querySelector('#hp-man'); if (b) b.click(); return !!b; })()`], ['buyer', 'messages.html', 'thread', click('.crow2[href^="#c="]')], ['buyer', 'messages.html#ai', 'ai', `!!document.querySelector('.cpane .composer')`], ['buyer', 'parcels.html', 'closed', click('.past summary')],
  ['agent', 'seller-messages.html', 'thread', click('.crow2')], ['agent', 'seller-parcels.html', 'progress', click('[data-upd]')], ['agent', 'seller-shop.html', 'terms', click('#shopterms .btn, #shopterms .linkbtn')], ['agent', 'seller-agent.html', 'rate', click('#ag-rates .btn')], ['agent', 'sell.html', 'places', click('#f-from')]];
const log = console.log; console.log = () => { };
try {
  await Promise.all(PAGES.flatMap(([role, pages]) => [['', [1280, 768, 375]], ['en/', [1280, 768, 375]], ...['es/', 'ar/', 'fr/', 'id/'].map(l => [l, [1280, 375]])].map(async ([lang, all]) => {
    const widths = arg('--lang') && arg('--lang') + '/' !== (lang || 'zh/') ? null : all; if (!widths) return;
    const t = await tab(); await t.go('/' + lang, 'true');
    if (who) await t.ev(`localStorage.setItem('am.session', ${JSON.stringify(JSON.stringify(who[role].token))}); localStorage.setItem('am.buyers', ${JSON.stringify(JSON.stringify(['0x' + 'b2'.repeat(20)]))})`);
    for (const p of pages) { try { await t.go('/' + lang + p, `!document.querySelector('main .sk, main .skl')`); await new Promise(r => setTimeout(r, 500)); for (const w of widths) await t.shot(`${lang.replace('/', '-')}${(p || 'index').replace(/[^a-z-]+/g, '_')}`, w, w < 500 ? 812 : 900); } catch (e) { rough.push(`${lang}${p}: ${String(e.message || e).slice(0, 160)}`); } }
    if (who) for (const [r, p, name, act] of STEPS.filter(s => s[0] === role)) {
      try { await t.go('/' + lang + p, `!document.querySelector('main .sk, main .skl')`); await new Promise(r => setTimeout(r, 900)); if (!await t.ev(act)) { if (process.argv.includes('--why')) log(`没走到 ${lang}${p} ${name}`); continue; } await new Promise(r => setTimeout(r, 700)); for (const w of widths) await t.shot(`${lang.replace('/', '-')}x-${name}-${role}`, w, w < 500 ? 812 : 800); } catch (e) { rough.push(`${lang}${p} ${name}: ${String(e.message || e).slice(0, 160)}`); }
    }
    if (who && role === 'buyer') { const id = await t.ev(`fetch('/data/catalog.json').then(r => r.json()).then(c => (c.items[0] || {}).id)`); if (id) { await t.go('/' + lang + 'item.html?id=' + id, `!!document.querySelector('.payslot')`); await t.ev(`AM.CONF.rehearsal = true; AM.rehearse()`); await new Promise(r => setTimeout(r, 600)); for (const w of widths) await t.shot(`${lang.replace('/', '-')}x-item`, w, w < 500 ? 812 : 900); } }
    if (t.errs.length) rough.push(`${role} ${lang} 页面报错 ${t.errs.join(' | ').slice(0, 300)}`);
  })));
} finally { console.log = log; [...new Set(rough)].forEach(r => log(r)); log(rough.length ? `${rough.length} 处` : '没有毛边'); kill(); env.stop(); process.exit(rough.length ? 1 : 0); }
