#!/usr/bin/env node
// 样机里把每一页上看得见的站内链接逐个真点一遍：点完露在最上面的那一屏须是要去的那一页，退回来须还是原来那一屏。
//   node tools/links.mjs --phone http://localhost:8781/__phone [--as buyer|agent]
// 露在最上面的是哪一屏，按屏幕中间那一点实际落在谁身上算，不听程序自己怎么说。
import { browser } from '../../tools/ui-tab.mjs'; import { tmpdir } from 'node:os';
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; }, phone = arg('--phone', 'http://localhost:8781/__phone'), sleep = ms => new Promise(r => setTimeout(r, ms));
const { tab, kill } = browser(new URL(phone).origin, tmpdir()), bad = []; let tried = 0;
/* 屏幕中间与靠下各取一点，两处都得是同一屏 */
const TOP = `(() => { const b = ph.getBoundingClientRect(), at = y => document.elementFromPoint(b.left + b.width / 2, b.top + b.height * y), a = at(.4), c = at(.86); return JSON.stringify({ same: a === c, url: a && a.tagName === 'IFRAME' ? a.contentWindow.location.pathname + a.contentWindow.location.search + a.contentWindow.location.hash : String(a && a.tagName), tab: !!(a && a.dataset && a.dataset.tab), stack: stack.length, role }); })()`;
async function run(as, sides) {
  const t = await tab(); await t.cdp('Emulation.setDeviceMetricsOverride', { width: 460, height: 880, deviceScaleFactor: 1, mobile: false });
  await t.cdp('Page.navigate', { url: `${phone}?as=${as}` }); await sleep(6500); const top = async () => JSON.parse(await t.ev(TOP));
  const until = async f => { for (let i = 0; i < 40; i++) { const v = await top(); if (f(v)) return v; await sleep(60); } return top(); };
  for (const [side, n] of sides) for (let i = 0; i < n; i++) {
    await t.ev(`drop(); go('${side}', ${i}); 1`); await sleep(650); const home = await top();
    const links = JSON.parse(await t.ev(`JSON.stringify((() => { const d = shown.contentDocument, seen = new Set(), out = []; [...d.querySelectorAll('main a[href], .aacts a[href], #a-search')].forEach((a, k) => { if (!a.checkVisibility() || a.closest('[hidden]')) return; const h = a.getAttribute('href') || '#' + a.id; if (/^(eravon:|mailto:|blob:)/.test(h) || a.hasAttribute('download')) return; if (a.href && new URL(a.href).origin !== location.origin) return; const key = h.replace(/([?&](id|a|s|c)=)[^&#]*/, '$1'); if (seen.has(key)) return; seen.add(key); a.dataset.k = 'k' + k; out.push(['k' + k, a.href || h, a.textContent.trim().slice(0, 14)]); }); return out; })())`));
    for (const [k, href, word] of links) {
      tried++;
      if (!await t.ev(`(() => { const a = shown.contentDocument.querySelector('[data-k="${k}"]'); if (!a) return false; a.click(); return true; })()`)) continue;
      const want = href.startsWith('#') ? '/list.html?find=1' : new URL(href).pathname + new URL(href).search + new URL(href).hash, name = `${as} ${home.url} 点「${word}」`;
      const page = x => /^\/(en\/|es\/|ar\/|fr\/|id\/)?me\.html#/.test(x) ? x : x.split(/[?#]/)[0], got = await until(v => v.same && page(v.url) === page(want)); await sleep(330); const now = await top();
      if (!now.same || page(now.url) !== page(want)) bad.push(`${name}：要去 ${want}，露着的是 ${now.url}${now.same ? '' : '（两屏叠着）'}`);
      /* 退回：点进来的一屏退掉；换到别的页签或另一半的，点回原来那一个 */
      if (now.stack || now.role !== side) { await t.ev('PHONE.back(); 1'); await sleep(420); } else await t.ev(`go('${side}', ${i}); 1`).then(() => sleep(420));
      if (page((await top()).url) !== page(home.url)) { await t.ev(`shown.contentWindow.location.href = ${JSON.stringify(home.url)}`); await sleep(900); }
      const back = await until(v => page(v.url) === page(home.url)); if (page(back.url) !== page(home.url) || !back.same || back.stack) bad.push(`${name}：退回后露着的是 ${back.url}`);
    }
  }
  if (t.errs.length) bad.push(`${as} 页面报错 ${[...new Set(t.errs)].join(' | ').slice(0, 300)}`);
}
await Promise.all([run('buyer', [['buyer', 5], ['promote', 1]]), run('agent', [['seller', 5]])].map(p => p.catch(e => bad.push(String(e.message).slice(0, 300)))));
bad.forEach(b => console.log(b)); console.log(bad.length ? `${bad.length} 处不对，共点 ${tried} 个` : `点了 ${tried} 个，都对`); kill(); process.exit(bad.length ? 1 : 0);
