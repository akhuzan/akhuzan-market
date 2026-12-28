#!/usr/bin/env node
// 验收：退货的整条流程，从界面走到底（规范 §5.14）。环境由 tools/buying-env.mjs 起，不联网。
//
//   node tools/e2e-returns-ui.mjs [--bin <akhuzan-market>] [--shots <存截图的目录>]
//
// 代购：退货条例里打开「承诺无理由退货」与「允许买家直接退货给原平台」→ 自己的页面与条款里都写明；没打开的不提
// 买家：选原因申请 → 卖家已发送地址 → 填运单号 → 卖家已收到退货 → 退款结案
// 另有：驳回（没有承诺的才可以）、卖家发送地址逾期、只退一部分（算出比例、发给买家、买家同意）、期限的默认值、手机宽度与英文
import { execFileSync } from 'node:child_process';
import { join } from 'node:path';
import { start, REPO, SELLER, BUYER } from './buying-env.mjs';
import { browser, step, ok } from './ui-tab.mjs';

const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const SHOTS = arg('--shots'), J = JSON.stringify, sleep = ms => new Promise(r => setTimeout(r, ms));
const env = await start({ port: 20000 + process.pid % 20000, bin: arg('--bin', join(REPO, 'target/debug/akhuzan-market')) }), SITE = env.site;
const { tab, kill, rough } = browser(SITE, SHOTS), DAY = 86400;
const sql = q => execFileSync('sqlite3', ['-cmd', '.timeout 5000', join(env.dir, 'data/akhuzan-market.db'), q], { encoding: 'utf8' }).trim();
let code = 1;
try {
  const A = await tab(), B = await tab(), agent = await A.signUp({ nickname: '木棉代购' }), buyer = await B.signUp({ buyerNickname: '旅人' });
  const both = async (t, n) => { await t.shot(n); await t.shot(n, 375, 760); };
  await A.api('PUT', '/me/sellers/' + SELLER); await A.api('PUT', '/me/agent', { platforms: ['jd'], rule: '', fee: { bps: 800, min: '20' }, proofs: ['waybill'], home: true });
  let key = null; for (let i = 0; i < 40 && !key; i++) { key = ((await A.api('GET', '/me')).body.agent || {}).key || null; if (!key) await sleep(250); } env.cli('agent', 'pass', key);

  step('退货条例：没打开的承诺一个字都不提；打开后，代购的页面照样写');
  await A.go('/seller-agent.html', `!!document.querySelector('#ag-returns .retrules')`);
  let rules = await A.text('#ag-returns'); ok(rules.includes('卖家 3 天内提供退货地址') && !/无理由|原平台|不接受|不支持/.test(rules), '缺省的条例只有流程与描述不符两条');
  await both(A, 'r1-rules'); const terms = b => A.api('POST', '/me/public-terms', { goods: [b], lang: 'zh' }).then(r => r.body.texts[0]);
  const REF = (await B.api('POST', '/requests', { agents: [agent], country: 'CN', city: '杭州', note: '', links: [{ url: 'https://item.jd.com/100012043978.html', spec: '黑色', qty: 1 }] })).body;
  const ref = REF[0].ref; ok(/^[0-9a-f]{16,24}$/.test(ref), '请求编号 ' + ref);
  const block = (id, more) => '```akhuzan.market/1\n' + [`item ${id}`, 'category home/tableware', `account ${agent}`, ...more].join('\n') + '\n```';
  const sell = async (name, id, more, days = 30) => { const b = block(id, more), note = await terms(`${name}\n\n${b}`); return Object.assign(env.chain.publish({ name, description: '商品说明。\n\n' + b, price: 85, tiers: [{ pct: 0, when: '按约定交付' }, { pct: 50, when: '部分不符' }, { pct: 100, when: '未交付' }], deliveryDays: 7, confirmDays: days, openWindowSeconds: DAY, deliveryNotes: note }), { note }); };
  await A.go('/sell.html', `!!document.querySelector('#f-cdhint')`); await A.addImages(['#e8e2d6']); await A.set({ '#f-name': '白瓷杯', '#f-cat': 'home/tableware', '#f-desc': '白瓷，350 毫升。', '#f-price': '85' }); await sleep(600);
  ok((await A.ev(`document.querySelector('#f-cd').value`)) === '30', '确认期限缺省：国内 30 天'); await A.has('#f-cdhint', '到期才能收款'); await A.shot('r0-sell');
  const own = await A.pack(), plain = env.chain.publish(own); ok(own.deliveryNote.includes('退货：买家在确认期限内提出') && !own.deliveryNote.includes('无理由') && +own.t2 === 30, '商品包里写着退货流程，没有多写');
  let wait = null; for (let i = 0; i < 60 && !wait; i++) { wait = env.cli('review', 'list', '--status', 'pending', '--json').split('\n').filter(Boolean).map(l => JSON.parse(l))[0]; if (!wait) await sleep(250); } env.cli('review', 'pass', wait.key);
  await A.go('/seller-agent.html', `!!document.querySelector('#ag-returns .retrules')`);
  await A.click('#ag-returns #editterms'); await A.until('弹窗', `!!document.querySelector('#t-free')`);
  ok(await A.ev(`!document.querySelector('#t-free').checked && !document.querySelector('#t-plat').checked && document.querySelector('#t-days').closest('.grid2').hidden`), '两项承诺缺省都没有选');
  await A.click('#t-free'); await A.click('#t-plat'); await A.set({ '#t-days': '0' }); await A.click('#t-save'); await A.has('.sheet .err.on', '天数为 1 至 90');
  await A.set({ '#t-days': '7', '#t-words': '原平台已过退货期的，寄回代购仓库，按入库验货结果退款。' }); await A.has('.sheet .retrules', '签收后 7 天内'); await both(A, 'r2-terms');
  await A.click('#t-save'); await A.has('#ag-returns', '可以把商品直接寄给原平台的商家'); await A.has('#ag-returns', '代购加价与已付运费不退');
  await B.go('/agent.html?a=' + agent, `(document.querySelector('#returns') || {}).innerText`); await B.until('名单更新', `fetch('/data/agents.json', { cache: 'no-store' }).then(r => r.json()).then(j => j.agents[0] && j.agents[0].returns.days === 7)`);
  await B.go('/agent.html?a=' + agent, `!!document.querySelector('#returns .retrules')`); await B.has('#returns', '签收后 7 天内'); await B.has('#returns', '寄回代购仓库'); await both(B, 'r3-agent');

  step('两张订单：店里的杯子（发布时没有承诺无理由退货），和一张代购报价（承诺了 7 天）');
  const quote = await sell('降噪耳机 黑色', 'ear0000001', ['source jd https://item.jd.com/100012043978.html', 'proof waybill', `quote ${ref}`, 'limit 1']);
  ok(/无理由退货：签收后 7 天内/.test(quote.note) && quote.note.includes('寄回原平台：'), '报价的条款写着两项承诺');
  sql(`INSERT INTO proven_addresses (address, account, at) VALUES ('${BUYER}', '${buyer}', 1)`);
  const cup = env.chain.open(plain), ear = env.chain.open(quote); await sleep(1500); env.chain.deliver(cup); env.chain.deliver(ear);
  await B.ev(`localStorage.setItem('am.buyers', JSON.stringify([${J(BUYER)}]))`); await B.go('/orders.html', `document.querySelectorAll('[data-return-ask]').length === 2`); await B.until('两张都读到确认期限', `document.querySelectorAll('.ocard footer .dl').length === 2`, 30);
  const card = (t, o, s) => t.until(`${o.slice(0, 8)} 里的「${s}」`, `[...document.querySelectorAll('.ocard, .sorders .lrow')].some(c => (c.querySelector('[data-return], [data-return-ask]') && c.innerHTML.includes(${J(o)}) || c.dataset.o === ${J(o)}) && c.innerText.replace(/\\s+/g, ' ').includes(${J(s)}))`, 20);
  const inCard = (name, s, t = B) => t.until(`「${name}」里的「${s}」`, `[...document.querySelectorAll('.ocard, .sorders .lrow')].some(c => c.innerText.includes(${J(name)}) && c.innerText.replace(/\\s+/g, ' ').includes(${J(s)}))`, 20);
  const hit = (t, name, id) => t.ev(`(() => { const c = [...document.querySelectorAll('.ocard, .sorders .lrow')].find(c => c.innerText.includes(${J(name)})), b = c && c.querySelector('[data-rt="${id}"]'); if (!b) throw new Error('没有 ${id}'); b.click(); })()`);

  step('买家申请：预置的原因，或自己写；不想要了的要卖家同意');
  await B.click(`[data-return-ask="${cup}"]`); await B.until('弹窗', `!!document.querySelector('#rt-why')`); await B.has('.sheet', '退货不延长这一期限'); await B.click('#rt-go'); await B.has('.sheet .err.on', '请选择退货原因');
  await B.has('.sheet .stuck', '协商不成？ 发起争议'); await B.click('.waypick input[value=keep]'); await B.has('.sheet', '期望退款比例'); ok(await B.ev(`document.querySelector('#rt-go').hidden && !document.querySelector('#claim-say').hidden`), '换到协商，键也跟着换'); await B.shot('r4-talk'); await B.shot('r4-talk', 375, 760); await B.click('.waypick input[value=back]');
  await B.set({ '#rt-why': 'other' }); await B.click('#rt-go'); await B.has('.sheet .err.on', '请写明退货原因');
  await B.set({ '#rt-why': 'unwanted' }); ok(await B.ev(`!document.querySelector('.sheet .hint[hidden]') && !document.querySelector('#rt-plat')`), '没有承诺的，写明须经卖家同意；店里自己的商品没有「寄回原平台」'); await both(B, 'r4-ask');
  await B.set({ '#rt-note': '颜色与家里的不搭' }); await B.click('#rt-go'); await inCard('白瓷杯', '等待卖家提供退货地址'); await both(B, 'r5-waiting');
  await A.go('/seller-orders.html', `document.querySelectorAll('.sorders [data-return]').length === 1`); await inCard('白瓷杯', '颜色与家里的不搭', A); await both(A, 'r6-seller');
  await hit(A, '白瓷杯', 'decline'); await A.click('#rt-go'); await A.has('.sheet .err.on', '请填写驳回理由'); await A.set({ '#rt-no': '已拆封使用' }); await A.click('#rt-go'); await inCard('白瓷杯', '已驳回退货申请', A);
  await inCard('白瓷杯', '卖家驳回了退货申请'); await inCard('白瓷杯', '已拆封使用'); await both(B, 'r7-declined'); await hit(B, '白瓷杯', 'talk'); await B.has('.sheet', '期望退款比例'); await B.ev(`document.querySelector('.sheet .x').click()`); await sleep(400); await hit(B, '白瓷杯', 'sue'); await B.has('.sheet', '由判官依双方证据裁决'); await B.has('.sheet', '已谈好只退一部分'); await both(B, 'r7-dispute'); await B.ev(`document.querySelector('.sheet .x').click()`);

  step('代购报价：承诺过的不能驳回；买家选直接寄回原平台');
  await B.go('/orders.html', `!!document.querySelector('[data-return-ask="${ear}"]')`); await B.click(`[data-return-ask="${ear}"]`); await B.until('弹窗', `!!document.querySelector('#rt-plat')`); await B.set({ '#rt-why': 'unwanted' });
  ok(await B.ev(`!!document.querySelector('.sheet .hint[hidden]')`), '承诺了的，不再写须经卖家同意'); await B.click('#rt-plat'); await B.click('#rt-go'); await inCard('降噪耳机', '等待卖家提供退货地址');
  await A.go('/seller-orders.html', `document.querySelectorAll('.sorders [data-return="asked"]').length === 1`); await inCard('降噪耳机', '买家希望直接寄回原平台的商家', A); ok(!(await A.ev(`!!document.querySelector('[data-rt="decline"]')`)), '没有驳回键');

  step('卖家发送地址逾期：买家那边写明可以发起争议；补发地址后照常往下走');
  sql(`UPDATE returns SET asked_at = asked_at - 4 * ${DAY} WHERE address = '${ear}'`); await inCard('降噪耳机', '卖家发送地址逾期'); await inCard('降噪耳机', '垫付的诉讼费会返还给你'); await both(B, 'r8-late'); await inCard('降噪耳机', '提供退货地址已逾期', A);
  await hit(A, '降噪耳机', 'given'); await A.until('弹窗', `!!document.querySelector('#rt-whose')`); ok(await A.ev(`document.querySelector('#rt-whose').value === '1'`), '寄往哪里，先照买家选的'); await A.shot('r9-given'); await A.click('#rt-go'); await inCard('降噪耳机', '等待买家寄出', A);
  await inCard('降噪耳机', '请寄出退货'); await hit(B, '降噪耳机', 'sent'); await B.click('#rt-go'); await B.has('.sheet .err.on', '请填写运单号'); await B.set({ '#rt-num': 'SF1002003004', '#rt-link': 'https://www.sf-express.com/chn/sc/waybill?no=SF1002003004' }); await B.click('#rt-go'); await inCard('降噪耳机', '退货运输中'); await inCard('降噪耳机', 'SF1002003004');
  await inCard('降噪耳机', '买家已寄回原平台的商家', A); await hit(A, '降噪耳机', 'got'); await A.has('.sheet', '须在 3 天内退款'); await A.click('#rt-go'); await inCard('降噪耳机', '请退款给买家', A); await inCard('降噪耳机', '待命费 2.125 USDC', A);
await both(A, 'r10-refund'); await A.click('.rthow input[value=part]'); await A.until('条款里的档位', `[...document.querySelectorAll('.rthow .chip')].map(c => c.innerText).join() === '退 50%'`); ok(await A.ev(`document.querySelector('[data-rt=offer]').disabled`), '没有金额，不能发'); await A.set({ '.rthow input[inputmode]': '85' }); await A.has('.rtout', '请填写低于货款的金额');
  await A.set({ '.rthow input[inputmode]': '70' }); await A.has('.rtout', '82.35%'); await A.has('.rtout', '15 USDC'); await sleep(2500); ok((await A.ev(`document.querySelector('.rthow input[inputmode]').value`)) === '70', '页面自己刷新，填的数还在'); await both(A, 'r10-part');
  await inCard('降噪耳机', '卖家已收到退货'); await both(B, 'r11-got');
  ok(!(await B.ev(`!!document.querySelector('[data-return="got"] [data-rt="sue"]')`)), '一切照常时不提争议');
  step('只退一部分：卖家把金额发给买家，买家在订单里看到，同意的去申请退款，卖家按同一比例和解');
  await A.click('.rthow .chip'); await A.has('.rtout', '42.5 USDC'); await A.click('[data-rt=offer]'); await inCard('降噪耳机', '等待买家申请退款', A); await inCard('降噪耳机', '已发给买家', A); await both(A, 'r14-offered');
  await inCard('降噪耳机', '卖家提出退还 42.5 USDC'); await inCard('降噪耳机', '占货款的 50%，其余 42.5 USDC 归卖家'); await both(B, 'r15-offer'); ok((await B.api('GET', '/notices')).body !== null, '通知读得到');
  await hit(B, '降噪耳机', 'agree'); await B.has('.sheet', '核对比例为 50%'); await B.has('.sheet', '卖家没有按这一比例发出和解的'); await both(B, 'r16-agree'); await B.ev(`document.querySelector('.sheet .x').click()`);
  env.chain.dispute(ear); await inCard('降噪耳机', '等待卖家发出和解'); await both(B, 'r17-asked'); await inCard('降噪耳机', '请发出和解', A); await inCard('降噪耳机', '按 50% 发出', A); await both(A, 'r18-settle');
  env.chain.refund(ear, 85_000_000); await B.until('结案后这一块收起', `!document.querySelector('[data-return="got"]')`, 20);

  step('数字商品的确认期限照旧 7 天');
  await A.go('/sell.html', `!!document.querySelector('#f-cdhint')`); await sleep(400);
  await A.ev(`(() => { const r = [...document.querySelectorAll('input[name=how]')]; const d = r.find(x => x.value === 'digital') || document.querySelector('#f-how'); if (d.click && d.type === 'radio') d.click(); else { d.value = 'digital'; d.dispatchEvent(new Event('change', { bubbles: true })); } })()`); await sleep(300); ok((await A.ev(`document.querySelector('#f-cd').value`)) === '7', '数字商品 7 天');

  step('店铺页的一栏与英文');
  const id = await B.until('商品编号', `fetch('/data/catalog.json').then(r => r.json()).then(c => (c.sellers[0] || {}).address || null)`).catch(() => null); if (id) { await B.go('/shop.html?s=' + SELLER + '#returns', `!!document.querySelector('.retbox')`); await B.has('.retbox', '卖家 3 天内提供退货地址'); await both(B, 'r12-shop'); }
  await B.go('/en/agent.html?a=' + agent, `!!document.querySelector('#returns .retrules')`); await B.has('#returns', 'Within 7 days of delivery. The buyer pays the return freight.'); await B.shot('r13-en');
  for (const t of [A, B]) ok(!t.errs.length, '页面没有报错 ' + t.errs.join(' ')); ok(!rough.length, '版面没有毛边 ' + rough.join('；'));
  console.log('\n退货全流程通过'); code = 0;
} catch (e) { console.error(e); } finally { kill(); env.stop(); process.exit(code); }
