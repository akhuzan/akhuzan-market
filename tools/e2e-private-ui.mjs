#!/usr/bin/env node
// 验收：隐私模式，从界面走到底。环境由 tools/buying-env.mjs 起（本机模拟链加一台临时服务器），不联网。
//
//   node tools/e2e-private-ui.mjs [--bin <akhuzan-market>] [--shots <存截图的目录>] [--part 1|2]
//
// 两段互不依赖，可以同时跑；不写 --part 就接着跑完两段。
// 买家：设置里开「默认勾选」→ 请求单两项自动勾上 → 发出
// 代购：报价页写明买家的要求 → 商品包里商品说明只以哈希上链、交付说明只有隐私条款 → 原件存到本站
// 买家：报价卡的哈希由浏览器重算，与链上一致才给付款键；下载的原件与它同一个哈希
// 旁人：订单、上架记录与报价里都看不到买了什么
// 争议：判官后台（judge.html）列出订单与原件，与链上对照；只有判官账号打得开。导入后改动过的包，代购看得到提醒
// 只要判决书隐私的：条款写明；公开商品：商品页勾选，争议时送到判官后台
import { join } from 'node:path';
import { createHash } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { createServer } from 'node:net'; import { createServer as httpServer } from 'node:http'; import { createRequire } from 'node:module'; import * as secp from '../web/vendor/noble-secp256k1.js';
import { start, REPO, SELLER, BUYER } from './buying-env.mjs';
import { browser, step, ok } from './ui-tab.mjs';

const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
createRequire(import.meta.url)('../web/keys.js'); const K = globalThis.AMKeys; K._use(secp);
const who = await K.generate();
const PART = arg('--part'), SHOTS = arg('--shots'), J = JSON.stringify, sleep = ms => new Promise(r => setTimeout(r, ms)), sha = t => '0x' + createHash('sha256').update(t).digest('hex');
const env = await start({ port: 20000 + process.pid * 2 % 20000, bin: arg('--bin', join(REPO, 'target/debug/akhuzan-market')), extra: `[judge]\naccount = "${who.address}"\n` }), SITE = env.site;
const { tab, rough, kill } = browser(SITE, SHOTS);
let code = 1;
try {
  const A = await tab(), B = await tab(), C = await tab(), J_ = await tab();
  const agent = await A.signUp({ nickname: '木棉代购' }); const buyer = await B.signUp({ buyerNickname: '旅人' });
  if (PART !== '1') await A.api('PUT', '/me/sellers/' + SELLER);
  const key = (await A.api('PUT', '/me/agent', { platforms: ['jd', 'taobao'], rule: '标价的 8%', proofs: ['waybill'] })).body.agent.key; env.cli('agent', 'pass', key);
  await A.until('进名单', `fetch('/data/agents.json', { cache: 'no-store' }).then(r => r.json()).then(j => j.agents.length === 1)`);
  const judging = async () => { await J_.go('/'); await J_.ev(`(async () => { const j = (p, b) => fetch('/api' + p, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(b) }).then(r => r.json()), ch = await j('/auth/challenge', { address: '${who.address}' }), r = await j('/auth/login', { address: '${who.address}', nonce: ch.nonce, signature: await AMKeys.signPersonal('${who.priv}', ch.message) }); localStorage.setItem('am.session', JSON.stringify(r.token)); })()`); await J_.go('/judge.html#disputes', `!!document.querySelector('.jdlist')`); };
  const both = async (t, name) => { await t.shot(name); await t.shot(name, 375, 760); };

  let conv = null;
  const toQuote = async r => { await A.go('/seller-messages.html#c=' + conv, `!!document.querySelector('[data-quote="${r}"]')`); await A.has(`.reqcard[data-ref="${r}"]`, '隐私'); await A.click(`[data-quote="${r}"]`); await A.until('报价页', `location.pathname.endsWith('/sell.html') && !!document.querySelector('#f-srcprice') && !!document.querySelector('.pvnote')`); };
  if (PART !== '2') {
  step('请求单：两项都不勾；勾了商品信息，判决书的一项随之勾上');
  const fresh = async () => { await B.go('/'); await B.ev(`(() => { const i = document.querySelector('#dg input'); i.value = 'https://item.jd.com/100012043978.html'; document.querySelector('#dg form').requestSubmit(); })()`); await B.until('请求页', `!!document.querySelector('.reqitem') && !!document.getElementById('pv-goods')`); };
  const ticks = () => B.ev(`['pv-goods', 'pv-ruling'].map(i => { const e = document.getElementById(i); return +e.checked + (e.disabled ? 'x' : ''); }).join()`);
  await fresh(); ok(await ticks() === '0,0', '默认都不勾');
  await B.click('#pv-goods'); ok(await ticks() === '1,1x', '商品信息带上判决书'); await B.click('#pv-goods'); ok(await ticks() === '0,0', '取消后回到原样');

  step('设置里开「默认勾选隐私模式」：请求单自动勾上');
  await B.go('/me.html#privacy', `!!document.getElementById('pv-default')`); await B.click('#pv-default'); await B.until('存到账号', `fetch('/api/me/records', { headers: { authorization: 'Bearer ' + JSON.parse(localStorage.getItem('am.session')) } }).then(r => r.json()).then(r => r.private === true)`);
  await both(B, 'p1-setting'); await B.ev(`localStorage.removeItem('am.private'); sessionStorage.clear()`); await fresh(); await B.until('账号的设置', `!!window.AM.REC`);
  if (await ticks() !== '1,1x') await fresh();
  ok(await ticks() === '1,1x', '两项自动勾上');
  await B.set({ '#rq-spec-0': '黑色 256GB', '#rq-city': '成都' }); await B.pick('#rq-dest', 'CN'); await B.until('代购卡', `!!document.querySelector('#request .ag')`); await B.click('#request .ag');
  await both(B, 'p2-request'); await B.click('#request .btn.lg'); await B.until('进入会话', `/messages\\.html#c=\\d+/.test(location.href)`); await B.has('.reqcard', '商品信息不公开'); await B.has('.reqcard', '判决书只公布哈希摘要');
  conv = +(await B.ev('location.hash')).match(/\d+/)[0]; const msg = async () => (await B.api('GET', '/conversations/' + conv)).body.messages.filter(m => m.request).map(m => m.request);
  const ref = (await msg())[0].ref; ok(J((await msg())[0].private) === '{"goods":true,"ruling":true}', '两边存的是同一份');

  step('代购：报价页写明要求；商品包只让哈希上链');
  await toQuote(ref); await A.has('.pvnote', '交付说明只写固定的隐私条款'); await A.has('#sellform', '约定条款');
  await A.set({ '#f-name': '降噪耳机 黑色 256GB', '#f-cat': 'electronics/audio', '#f-desc': '京东自营，未拆封。', '#f-price': '152', '#f-srcprice': '1000', '#f-del': '周末不发货' }); await A.has('#pubterms', '运单号').catch(() => {});
  await both(A, 'p3-sell');
  const p = await A.pack(), whole = p.name + '\n\n' + p.description;
  ok(p.goodsPrivate === true && p.deliveryNote.startsWith('【隐私条款】') && p.deliveryNote.includes('原件由圣山市场保存'), '商品说明不公开，交付说明是隐私条款');
  ok(!/耳机|jd\.com|周末|152|1000/.test(p.deliveryNote + J(p.ladder)), '会上链的文字里没有商品');
  ok(p.description.includes('【约定条款】') && p.description.includes('周末不发货') && p.description.indexOf('【约定条款】') < p.description.indexOf('```akhuzan.market/1'), '条款与补充说明在商品说明里');
  const q = env.chain.publish(p); ok(q.goodsSha === sha(whole), '原样导入，哈希就是网页算的这一个'); await A.has('.pubwatch', '核对无误', 20);
  await A.has('.pubwatch', '卖家地址未绑定到你的账号'); ok(!(await A.text('.pubwatch')).includes('买家可在会话里付款'), '地址没绑定时，不说买家可以付款'); await A.shot('p4-unlinked'); await A.click('.pubwatch a[href*="seller-items.html?k="]'); await A.until('地址已填好', `(document.querySelector('.bindform input') || {}).value === ${J(SELLER)}`); await A.shot('p4-bind');
  await A.click('.bindform .btn.primary'); await A.until('绑好了', `!document.querySelector('.bindform')`); await A.go('/seller-messages.html#c=' + conv); await both(A, 'p4-watch');

  step('买家：浏览器重算哈希，一致才给付款键；下载的原件同一个哈希');
  await B.go('/messages.html#c=' + conv, `!!document.querySelector('.quote .pvsum code')`); await B.has('.quote', '降噪耳机 黑色 256GB'); await B.has('.quote', '商品说明摘要');
  ok((await B.ev(`document.querySelector('.quote .pvsum code').textContent`)) === q.goodsSha, '卡上的就是链上的哈希'); await B.until('付款键', `!!document.querySelector('.quote [data-check]')`);
  const onchain = (await B.api('GET', '/quotes?ref=' + ref)).body.quotes[0].delivery;
  await B.ev(`(() => { const make = URL.createObjectURL.bind(URL); window.__txt = []; URL.createObjectURL = b => { if (b.type.startsWith('text/plain')) window.__txt.push(b); return make(b); }; document.querySelector('.quote [data-save]').click(); })()`);
  ok(sha(await B.ev(`window.__txt[0].text()`)) === q.goodsSha, '下载的原件与链上同一个哈希'); await both(B, 'p5-quote');
  await B.click('.quote [data-check]'); await B.has('.sheet', '付款前核对'); ok((await B.ev(`document.querySelector('.sheet .pvsum code').textContent`)) === q.goodsSha && (await B.ev(`document.querySelector('.sheet .pvnotebox p').textContent`)) === onchain, '付款前的窗口列着商品说明的摘要与交付说明的全文'); ok(await B.ev(`!!document.querySelector('.sheet a.btn.primary[href^="eravon:"]')`), '付款键在窗口里'); await both(B, 'p5-check'); await B.click('.sheet .x'); await B.until('窗口收起', `!document.querySelector('.mask')`); await B.click('.quote [data-read]'); await B.has('.sheet', '未拆封'); await B.shot('p6-original'); await B.click('.sheet .x');

  step('旁人：看不到买了什么');
  const at = env.chain.open(q); await sleep(4500);
  await C.go('/'); const pub = async path => J(await C.ev(`fetch(${J(path)}, { cache: 'no-store' }).then(r => r.json())`));
  await C.until('订单上了链', `fetch('/api/orders?order=${at}').then(r => r.json()).then(j => j.orders.length === 1)`);
  for (const path of [`/api/orders?order=${at}`, `/api/seller/${SELLER}/listings`, `/api/quotes?ref=${ref}`, `/api/postings?account=${agent}&item=${/item (\S+)/.exec(p.description)[1]}`, '/data/rulings.json']) ok(!/耳机|jd\.com|周末/.test(await pub(path)), path.replace(/0x[0-9a-f]{38,}/g, '…'));
  ok(JSON.parse(await pub('/data/catalog.json')).items.length === 0, '不进目录');
  await C.ev(`localStorage.setItem('am.buyers', ${J(J([BUYER]))})`); await C.go('/orders.html', `!!document.querySelector('.ocard')`); await C.has('.ocard', '隐私订单'); ok(!(await C.text('.ocard')).includes('耳机'), '订单页只写隐私订单'); await C.shot('p7-stranger');

  step('买家的订单页写着商品；申请退款后给出原件、步骤与截止时间');
  env.chain.deliver(at); await B.ev(`localStorage.setItem('am.buyers', ${J(J([BUYER]))})`); await B.go('/orders.html', `!!document.querySelector('[data-return-ask]')`); await B.has('.ocard', '降噪耳机 黑色 256GB'); await C.go('/orders.html', `!!document.querySelector('.otrack .cur')`); await C.has('.otrack .cur', '已发货', 20);
  await judging(); await J_.has('#judge', '没有待裁决的订单'); await B.click('.ocard footer [aria-expanded]'); await B.has('.pvdetail', q.goodsSha); await B.has('.pvdetail', '下载原件'); await both(B, 'p8-detail');
  env.chain.dispute(at); await B.has('.ocard', '争议中', 20); await both(B, 'p9-dispute');
  await A.go('/seller-orders.html', `!!document.querySelector('.sorders')`); await A.has('.sorders', '降噪耳机', 20); await both(A, 'p10-seller');

  step('判官后台：争议一开始就列出来，原件与链上对照；别的账号打不开');
  await J_.until('列出这张订单', `!!document.querySelector('[data-order="${at}"]')`, 20); await J_.has('.jd', '原件与链上一致'); await J_.has('.jd', '只公布哈希摘要'); await J_.has('.jd', '降噪耳机 黑色 256GB');
  await J_.ev(`(() => { const make = URL.createObjectURL.bind(URL); window.__txt = []; URL.createObjectURL = b => { window.__txt.push(b); return make(b); }; document.querySelector('.jd [data-save]').click(); })()`); ok(sha(await J_.ev(`window.__txt[0].text()`)) === q.goodsSha, '判官下载的原件与链上同一个哈希');
  await both(J_, 'p11-judge'); await J_.click('.jd [data-read]'); await J_.has('.sheet', '周末不发货'); await J_.click('.sheet .x');
  for (const [n, x] of [['买家', B], ['代购', A]]) { const r = await x.api('GET', '/judge'); ok(r.status === 404, n + '打不开判官后台'); }
  await C.go('/judge.html', `!!document.querySelector('#judge .empty')`); await C.has('#judge', '请登录判官账号');

  step('裁决：公开的判决记录不写商品');
  env.chain.rule(at, 1); env.chain.close(at, Number(q.amount), 3); await C.until('判决记录', `fetch('/data/rulings.json', { cache: 'no-store' }).then(r => r.json()).then(j => j.rulings.length === 1)`, 20);
  await C.go('/rulings.html', `!!document.querySelector('.rul')`); await C.has('.rul', '隐私订单'); await C.has('.rul', '裁决记录编号'); await C.shot('p12-rulings');
  await C.go('/orders.html#closed', `!!document.querySelector('.ocard')`); await C.has('.ocard', '裁决'); await C.shot('p12-order'); await C.until('已裁决的单不留着停在半路的进度', `!document.querySelector('.otrack')`);
  await J_.has('#judge', '没有待裁决的订单', 20); await J_.press('#judge .seg button', '已结案'); await J_.has('.jd', '降噪耳机');

  step('手机宽度与六种语言');
  for (const lang of ['en', 'es', 'ar', 'fr', 'id']) { await B.go(`/${lang}/messages.html#c=${conv}`, `!!document.querySelector('.quote .pvsum code')`); await B.shot('p18-' + lang, 375, 760); await B.go(`/${lang}/me.html#privacy`, `!!document.getElementById('pv-default')`); await B.shot('p19-' + lang, 375, 760); }
  }

  if (PART !== '1') {
  if (!conv) { conv = (await B.api('POST', '/requests', { agents: [agent], links: ['https://item.jd.com/1.html'], private: { goods: true } })).body[0].id; await B.api('PUT', '/me/records', { private: true }); await C.go('/'); await C.ev(`localStorage.setItem('am.buyers', ${J(J([BUYER]))})`); }
  step('导入后改动过的包：代购看得到提醒，买家没有这条报价');
  const two = (await B.api('POST', '/requests', { agents: [agent], links: ['https://item.jd.com/2.html'], private: { goods: true } })).body[0].ref;
  await toQuote(two); await A.set({ '#f-name': '机械键盘', '#f-cat': 'electronics/audio', '#f-price': '60', '#f-srcprice': '400' }); const k = await A.pack(); env.chain.publish({ ...k, description: k.description.replace('机械', '静音') + ' ' });
  await A.has('.pubwatch', '与原件不一致', 25); await A.shot('p13-stray'); ok((await B.api('GET', '/quotes?ref=' + two)).body.quotes.length === 0, '买家看不到认不出的一条');

  step('只勾判决书：报价公开，条款写明只公布哈希摘要；代购没写明的标出来');
  const three = (await B.api('POST', '/requests', { agents: [agent], links: ['https://item.jd.com/3.html'], private: { ruling: true } })).body[0].ref;
  await toQuote(three); await A.has('.pvnote', '公开条款会写明'); await A.has('#pubterms', '只公布哈希摘要'); await A.set({ '#f-name': '台灯', '#f-cat': 'home/tableware', '#f-price': '20', '#f-srcprice': '100' });
  const l = await A.pack(); ok(!l.goodsPrivate && /\nruling digest\n/.test(l.description) && l.deliveryNote.includes('只公布哈希摘要，买卖双方开案即为同意'), '标记块与条款都写明'); env.chain.publish(l); await A.has('.pubwatch', '核对无误', 20);
  await B.go('/messages.html#c=' + conv, `[...document.querySelectorAll('.quote')].some(q => q.innerText.includes('台灯'))`); ok(await B.ev(`[...document.querySelectorAll('.quote')].some(q => q.innerText.includes('台灯') && q.innerText.replace(/\\s+/g, '').includes('判决书只公布哈希摘要'))`), '报价卡写着判决书');
  const four = (await B.api('POST', '/requests', { agents: [agent], links: ['https://item.jd.com/4.html'], private: { goods: true } })).body[0].ref;
  env.chain.publish({ ...l, name: '露馅的报价', description: l.description.replace(three, four).replace(/item \S+/, 'item leak00000001') }); await B.until('标出没有隐藏', `[...document.querySelectorAll('.quote')].some(q => q.innerText.includes('露馅的报价') && q.innerText.includes('没有隐藏商品信息'))`, 20); await B.shot('p14-open');

  step('公开商品：卖家同意后，商品页可以勾；到争议时送到判官后台');
  await A.go('/sell.html', `!!document.querySelector('#f-ruling')`); ok(await A.ev(`document.getElementById('f-ruling').checked`), '上架页默认同意'); await A.addImages(['#8fb3a4']);
  await A.set({ '#f-name': '白瓷杯', '#f-cat': 'home/tableware', '#f-price': '9', '#f-desc': '白瓷。' }); await A.shot('p15-own');
  const own = await A.pack(); ok(/\nruling ask\n/.test(own.description) && own.deliveryNote.includes('买家在裁决前提出的，只公布哈希摘要，卖家同意'), '条款写明买家提出即可'); const cup = env.chain.publish(own);
  await A.has('.pubwatch', '核对无误', 20); const id = SELLER.slice(2, 18) + '-' + /item (\S+)/.exec(own.description)[1];
  let rk = null; for (let i = 0; i < 80 && !rk; i++) { rk = (env.cli('review', 'list', '--status', 'pending', '--json').split('\n').filter(Boolean).map(l => JSON.parse(l)).find(x => x.item === id) || {}).key; if (!rk) await sleep(150); }
  env.cli('review', 'pass', rk);
  await C.until('上架', `fetch('/data/items/${id}.json', { cache: 'no-store' }).then(r => r.ok)`, 20); await C.go('/item.html?id=' + id, `!!document.querySelector('[data-digest]')`);
  ok(!(await C.ev(`document.querySelector('[data-digest]').checked`)), '没有设置默认的，不勾'); await C.click('[data-digest]'); await both(C, 'p16-item');
  await B.go('/item.html?id=' + id, `!!document.querySelector('[data-digest]')`); ok(await B.ev(`document.querySelector('[data-digest]').checked`), '开了默认勾选的，已勾上');
  const cupAt = env.chain.open(cup); env.chain.deliver(cupAt); await sleep(4500);
  await B.ev(`localStorage.setItem('am.buyers', ${J(J([BUYER]))})`); await B.go('/orders.html', `[...document.querySelectorAll('.ocard')].some(o => o.innerText.includes('白瓷杯') && o.innerText.includes('请先验证这张订单的买家地址'))`); ok(true, '申请退款之前就写明要求送到没有'); await both(B, 'p17-early');
  env.chain.dispute(cupAt); await C.go('/orders.html', `[...document.querySelectorAll('.ocard')].some(o => o.innerText.includes('白瓷杯'))`);
  await C.until('没登录的', `[...document.querySelectorAll('.ocard')].some(o => o.innerText.includes('白瓷杯') && o.innerText.includes('登录后可以提出要求'))`, 20); await both(C, 'p17-signin');
  await judging(); await J_.until('判官看到这张', `!!document.querySelector('[data-order="${cupAt}"]')`, 20); await J_.has(`[data-order="${cupAt}"]`, '目前没有要求');
  await B.ev(`localStorage.setItem('am.buyers', ${J(J([BUYER]))})`); const cupCard = s => `[...document.querySelectorAll('.ocard')].some(o => o.innerText.includes('白瓷杯') && o.innerText.includes('${s}'))`;
  await B.go('/orders.html', cupCard('请先验证这张订单的买家地址')); ok((await B.api('PUT', `/digest/8453/${cupAt}`)).status === 403, '认不出是买家的，不收'); await both(B, 'p17-prove');
  execFileSync('sqlite3', ['-cmd', '.timeout 5000', join(env.dir, 'data/akhuzan-market.db'), `INSERT INTO proven_addresses (address, account, at) VALUES ('${BUYER}', '${buyer}', 1)`]);
  await B.go('/orders.html', cupCard('判官已收到这项要求')); ok(await B.ev(`document.querySelector('.ocard [data-digest]').checked`), '购买时的勾选自动送到'); await both(B, 'p17-asked');
  await J_.has(`[data-order="${cupAt}"]`, '买家要求只公布哈希摘要', 20); await both(J_, 'p17-judge');
  await B.click('.ocard [data-digest]'); await J_.has(`[data-order="${cupAt}"]`, '目前没有要求', 20);
  const cup2 = env.chain.open(cup); env.chain.deliver(cup2); env.chain.dispute(cup2); await B.go('/orders.html', cupCard('判官已收到这项要求')); await J_.has(`[data-order="${cup2}"]`, '买家要求只公布哈希摘要', 20); await sleep(2500);
  await J_.has(`[data-order="${cupAt}"]`, '目前没有要求'); ok(await B.ev(`[...document.querySelectorAll('.ocard [data-digest]')].map(i => i.checked).sort().join()`) === 'false,true', '一张单上去掉的勾只管那一张：同一件商品的另一张照买时的勾，刷新后也不变');
  }

  for (const [n, t] of [['代购', A], ['买家', B], ['旁人', C], ['判官', J_]]) ok(!t.errs.length, `${n}的页面没有脚本错误 ${t.errs[0] || ''}`);
  ok(!rough.length, '版面没有毛边 ' + rough.join('；'));
  console.log('通过'); code = 0;
} catch (e) { console.error(e.message); } finally { kill(); env.stop(); process.exit(code); }
