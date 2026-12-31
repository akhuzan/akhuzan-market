#!/usr/bin/env node
// 验收：推广链接打开的开店页。环境同 tools/e2e-buying-ui.mjs（本机模拟链加一台临时服务器），不联网。
//
//   node tools/e2e-join-ui.mjs [--bin <akhuzan-market>] [--shots <存截图的目录>]
//
// 推广人有短链接 → 没登录的人点开，看得到谁邀请的 → 当场注册，推广人随即记进账号，换别人的链接改不了 → 填店铺、选经营方式 → 开张清单逐步打勾
// → 助记词事后备份 → 「我的」与办事的几页都回得到清单 → 做完了收起 → 旧链接照样能用，已经开店的不会被算走
import { createRequire } from 'node:module';
import { join } from 'node:path';
import * as secp from '../web/vendor/noble-secp256k1.js';
import { start, REPO, SELLER } from './buying-env.mjs';
import { browser, step, ok } from './ui-tab.mjs';
createRequire(import.meta.url)('../web/keys.js'); const K = globalThis.AMKeys; K._use(secp);
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; }, J = JSON.stringify, sleep = ms => new Promise(r => setTimeout(r, ms));
const who = await K.generate(), env = await start({ port: 20000 + process.pid % 20000 * 2, bin: arg('--bin', join(REPO, 'target/debug/akhuzan-market')) }), { tab, rough, kill } = browser(env.site, arg('--shots'));
let code = 1;
try {
  const P = await tab(), A = await tab(), B = await tab(), both = async (t, n) => { await t.ev('scrollTo(0, 0)'); await t.shot(n); await t.shot(n, 375, 812); };
  const signed = async (t, k) => { const sig = await (async () => { const ch = await t.ev(`fetch('/api/auth/challenge', { method: 'POST', headers: { 'content-type': 'application/json' }, body: ${J(J({ address: k.address }))} }).then(r => r.json())`); return { ch, s: await K.signPersonal(k.priv, ch.message) }; })(); await t.ev(`fetch('/api/auth/login', { method: 'POST', headers: { 'content-type': 'application/json' }, body: ${J(J({ address: k.address, nonce: sig.ch.nonce, signature: sig.s }))} }).then(r => r.json()).then(r => localStorage.setItem('am.session', JSON.stringify(r.token)))`); };

  step('推广人：链接是一段短码，不带钱包地址');
  await P.go('/'); await signed(P, who); await P.go('/'); await P.api('PUT', '/me', { nickname: '阿明' }); const mine = (await P.api('PUT', '/me/promoter', { address: who.address })).body.promoter; ok(/^[0-9a-f]{8}$/.test(mine.code), '短码 ' + mine.code);
  await P.go('/promote.html', `!!document.querySelector('#rf-link')`); ok((await P.ev(`document.querySelector('#rf-link').dataset.url`)) === `${env.site}/join.html?by=${mine.code}`, '复制的就是开店页');

  step('没登录的人点开：写着谁邀请的，下面直接注册');
  const link = '/join.html?by=' + mine.code; await A.go(link, `!!document.querySelector('.opform')`); await A.has('#op-inv', '阿明'); await A.has('#op-inv', '邀请你开店'); ok(!(await A.ev(`document.documentElement.outerHTML`)).toLowerCase().includes(who.address.slice(2, 20)), '页面里没有推广人的地址');
  ok(await A.ev(`!document.querySelector('.search, .tabbar, .foot, .zone')`) && await A.ev(`document.querySelector('.brand b').textContent === '圣山市场' && document.querySelector('.brand').offsetParent !== null`), '题头是原来的字标，没有别的去处'); await both(A, 'j1-in');
  await A.click('#op-make'); await A.has('.opform .err.on', ''); await A.set({ '#op-user': 'mumian', '#op-pass': '123' }); await A.click('#op-make'); await A.has('.opform .err.on', '8'); await A.set({ '#op-pass': 'correct horse 9' }); await A.click('#op-make');

  step('注册那一刻推广人就写进账号，之后改不了');
  await A.until('到店铺那一步', `!!document.querySelector('#op-shop')`, 20); const rec = async t => (await t.api('GET', '/me/records')).body.referredBy; ok((await rec(A)) === who.address.toLowerCase(), '已写进账号'); await A.api('PUT', '/me/records', { referredBy: '0x' + '77'.repeat(20) }); ok((await rec(A)) === who.address.toLowerCase(), '换不掉');

  step('填店铺，选经营方式');
  await both(A, 'j2-shop'); await A.click('#op-cont'); await A.has('#op-shop .err.on', '请填写店名'); await A.set({ '#op-name': '木棉小店', '#op-city': '广州' }); await A.click('[data-kind=agent]'); ok(await A.ev(`document.querySelector('[data-kind=agent]').getAttribute('aria-checked') === 'true'`), '能改选'); await A.click('[data-kind=sell]'); await A.click('#op-cont');
  await A.until('到清单', `!!document.querySelector('#op-list')`); await A.has('#op-list h1', '还差 3 步开张'); ok(await A.ev(`[...document.querySelectorAll('.oplist .ok')].map(x => x.dataset.step).join()`) === 'acct,shop', '做完的打勾'); await A.has('.oplist .now', '绑定卖家地址'); await both(A, 'j3-list');

  step('助记词：凭密码看，抄下，验两个词');
  await A.has('#op-words', '备份助记词'); await A.click('#op-backup'); await A.set({ '.sheet input[type=password]': 'wrong wrong 1' }); await A.click('#bw-open'); await A.until('密码不对', `!!document.querySelector('.sheet .err.on')`, 20); await A.set({ '.sheet input[type=password]': 'correct horse 9' }); await A.click('#bw-open'); await A.until('看得到', `!!document.querySelector('.wbox')`, 20); await A.ev(`document.querySelector('.wtool').click()`); const words = await A.ev(`[...document.querySelectorAll('.words .w')].map(x => x.textContent)`); ok(words.length === 12 && words.every(w => /^[a-z]+$/.test(w)), '十二个词');
  await A.click('#bw-wrote'); await A.until('验词', `document.querySelectorAll('.wordin input').length === 2`); await A.ev(`(() => { const w = ${J(words)}; document.querySelectorAll('.wordin li').forEach(li => { const i = li.querySelector('input'); i.value = w[+li.dataset.n - 1]; i.dispatchEvent(new Event('input', { bubbles: true })); }); })()`); await A.click('#bw-done'); await A.until('备份好了，提醒收起', `!document.querySelector('#op-words') && !document.querySelector('.sheet')`); ok((await A.api('GET', '/me')).body.wordsKept === true, '服务器也记下了');

  step('中途离开：「我的」里一张卡接着做，办事的页顶上回得去；上架页没有「中间人」一栏');
  await A.go('/seller-shop.html', `!!document.querySelector('#op-card')`); await A.has('#op-card', '还差 3 步开张'); await A.has('#op-card', '下一步：绑定卖家地址'); await A.shot('j4-me'); await A.cdp('Emulation.setDeviceMetricsOverride', { width: 375, height: 812, deviceScaleFactor: 1, mobile: true }); await A.go('/seller-shop.html', `!!document.querySelector('#op-card')`); await A.has('#my-by', '阿明'); await A.shot('j4-me', 375, 812); await A.go('/seller-shop.html#shop', `!!document.querySelector('#p-nick')`); await A.set({ '#p-nick': '改到一半' }); await A.until('卡片到了', `!!document.querySelector('.opslot > *')`); await sleep(500); ok(await A.ev(`document.querySelector('#p-nick').value === '改到一半'`), '正在填的字不被冲掉'); await A.go('/seller-shop.html#account', `!!document.querySelector('#mykeys')`); await A.has('.acctmain', '阿明');
  await A.api('PUT', '/me/sellers/' + SELLER); await A.go('/sell.html', `!!document.querySelector('#op-slim')`); await A.has('#op-slim', '还差 2 步开张'); ok(await A.ev(`document.querySelector('#f-ref').offsetParent === null`), '不出中间人'); await A.shot('j5-sell'); await A.click('#op-slim'); await A.until('回到清单', `location.pathname === '/join.html' && !!document.querySelector('#op-list')`); await A.has('.oplist .now', '退货条例'); ok(await A.ev(`!!document.querySelector('[data-step=bind].ok')`), '绑过的打勾');

  step('做代购的：最后一步是代购声明，全做完就收起；旧链接照样能用');
  await B.go('/seller-start.html?ref=' + who.address, `location.pathname === '/join.html' && !!document.querySelector('#op-inv')`); await B.has('#op-inv', '阿明'); await B.set({ '#op-user': 'daigou1', '#op-pass': 'correct horse 9' }); await B.click('#op-make'); await B.until('店铺', `!!document.querySelector('#op-shop')`, 20); ok((await rec(B)) === who.address.toLowerCase(), '旧链接也记下'); await B.set({ '#op-name': '小满代购' }); await B.click('[data-kind=agent]'); await B.click('#op-cont'); await B.until('清单', `!!document.querySelector('[data-step=agent]')`); await B.has('#op-list', '提交代购声明');
  await B.api('PUT', '/me/sellers/' + '0x' + '5e'.repeat(20)); ok((await B.api('PUT', '/me/terms', { terms: { give: 3, send: 7, check: 3, days: 0, freight: 'buyer', fault: 'seller' } })).status < 500, '条例');
  ok((await B.api('PUT', '/me/agent', { platforms: ['jd'], rule: '', fee: { bps: 800 }, proofs: ['waybill'], home: true, ship: { to: ['JP'], channels: ['express'], forwarder: '', merge: true, storage: 30 }, cap: null })).status === 200, '声明');
  const terms = (await B.api('GET', '/me')).body.terms; await B.go('/join.html#list', `!!document.querySelector('#op-list')`); if (terms) { await B.has('#op-list h1', '都准备好了'); await both(B, 'j6-all'); } else await B.has('#op-list h1', '还差 1 步开张');

  step('已经在做代购的点了别人的链接：不会被算走');
  const C = await tab(); await C.signUp({ nickname: '老店' }); await C.api('PUT', '/me/agent', { platforms: ['jd'], rule: '', fee: { bps: 800 }, proofs: ['waybill'], home: true, ship: null, cap: null }); await C.go(link, `!!document.querySelector('#join').innerText`); await sleep(400); ok(!(await rec(C)), '老店没有推广人'); await C.api('PUT', '/me/records', { referredBy: mine.code }); ok(!(await rec(C)), '硬写也不收'); ok((await P.api('PUT', '/me/records', { referredBy: mine.code })).status === 200 && !(await rec(P)), '自己也不能是自己的推广人');
  await C.go('/join.html?by=00000000', `!!document.querySelector('#join').innerText`);

  step('链接失效仍能注册；另外五种语言');
  const D = await tab(); await D.go('/join.html?by=00000000', `!!document.querySelector('.opform')`); await D.has('#op-gone', '邀请链接已失效'); for (const g of ['en', 'es', 'ar', 'fr', 'id']) { await D.go(`/${g}${link}`, `!!document.querySelector('#op-inv')`); await both(D, 'l1-' + g); await A.go(`/${g}/join.html#list`, `!!document.querySelector('#op-list')`); await A.shot('l3-' + g, 375, 812); await A.go(`/${g}/join.html#shop`, `!!document.querySelector('#op-shop')`); await A.shot('l2-' + g, 375, 812); }
  for (const t of [P, A, B, C, D]) ok(!t.errs.length, '页面没有报错 ' + (t.errs[0] || '')); ok(!rough.length, '排版 ' + rough.slice(0, 3).join('；'));
  console.log('开店页全检通过'); code = 0;
} catch (e) { console.error(e.message); } finally { kill(); env.stop(); process.exit(code); }
