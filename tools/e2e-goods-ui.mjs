#!/usr/bin/env node
// 验收：卖家自己的商品，从界面走到底。环境由 tools/buying-env.mjs 起（本机模拟链加一台临时服务器），不联网。
//
//   node tools/e2e-goods-ui.mjs [--bin <akhuzan-market>] [--shots <存截图的目录>] [--zips <存商品包的目录>]
//
// 卖家：退货条例 → 上架（两组规格、两档运费）→ 商品包 → 发布、核对、审核
// 买家：选规格与收货地，价格、库存与付款链接随之变化；不寄的地方可先询价；浏览器直接读链核对
// 卖家：改价不重新审核；改说明要；复制一件；续期；按规格改库存
// 数字商品：交付内容、按小时的期限，付款后引导去消息
import { createHash } from 'node:crypto';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { start, REPO, SELLER, BUYER } from './buying-env.mjs';
import { browser, step, ok } from './ui-tab.mjs';

const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const J = JSON.stringify, sleep = ms => new Promise(r => setTimeout(r, ms)), ZIPS = arg('--zips');
const env = await start({ port: 20000 + process.pid % 20000 * 2, bin: arg('--bin', join(REPO, 'target/debug/akhuzan-market')) }), SITE = env.site, { chain } = env;
const { tab, kill } = browser(SITE, arg('--shots'));
const keep = (l, name) => { if (ZIPS) { mkdirSync(ZIPS, { recursive: true }); l.forEach((p, i) => writeFileSync(join(ZIPS, `${name}-${i + 1}.zip`), p.zip)); } return l.flatMap(p => p.doc.drafts); };
let code = 1;
try {
  const A = await tab(), B = await tab();
  await A.signUp({ nickname: '南山杂货' }); await B.signUp({ buyerNickname: '旅人' });
  await A.api('PUT', '/me/sellers/' + SELLER);
  const pending = () => env.cli('review', 'list', '--status', 'pending', '--json').split('\n').filter(Boolean).map(l => JSON.parse(l));
  const pass = async id => { for (let i = 0; i < 80; i++) { const p = pending().find(x => x.item === id); if (p) return env.cli('review', 'pass', p.key); await sleep(150); } throw new Error('没有待审 ' + id); };
  const catalog = (what, f) => A.until(what, `fetch('/data/catalog.json', { cache: 'no-store' }).then(r => r.json()).then(c => { const it = c.items; return ${f}; })`, 25);

  const priced = async (want, m) => { const got = (await B.text('#ipr')).replace(/\s+/g, ' ').replace(' USDC', 'USDC').trim(); ok(got === want, `${m}（${got}）`); };

  step('退货条例：填一次，写进之后发布的每件商品');
  await A.go('/seller-shop.html#terms', `!!document.querySelector('#shopterms')`); await A.has('#shopterms', '退货流程');
  await A.click('#editterms'); await A.click('#t-free'); ok(!(await A.ev(`!!document.querySelector('#t-plat')`)), '不是代购的，没有「退货给原平台」'); await A.set({ '#t-days': '99' }); await A.click('#t-save'); await A.has('.sheet .err.on', '天数为 1 至 90');
  await A.set({ '#t-days': '7', '#t-freight': 'buyer', '#t-fault': 'seller', '#t-keep': '20', '#t-words': '保修一年，凭订单号联系。' }); await A.has('.sheet .gterms', '无理由退货 签收后 7 天内，寄回运费由买家承担。');
  await A.shot('s1-terms'); await A.shot('s1-terms', 375, 760); await A.click('#t-save'); await A.has('#shopterms', '免寄回 价格低于 20 USDC 的商品。');

  step('上架：两组规格、两档运费，填错的各说各的');
  await A.go('/sell.html', `!!document.querySelector('#fw-variants') && !!document.querySelector('#pubterms')`);
  await A.addImages(['#2b2f33', '#e9e4da']);
  await A.set({ '#f-name': '帆布鞋', '#f-cat': 'apparel/shoes', '#f-desc': '鞋面为 12 安帆布，尺码偏大半码。', '#f-del': '顺丰发货，交付时提供运单号。' });
  await A.click('#f-from'); await A.ev(`document.querySelector('.pickrow[data-v=CN-GD]').click()`);
  await A.click('#f-addopt'); await A.click('#dl'); await A.has('[data-for=variants]', '请填写规格名');
  const vals = async (i, name, l) => { await A.set({ ['#f-opt' + i]: name }); for (const v of l) await A.ev(`(() => { const x = document.getElementById('f-val${i}'); x.value = ${J(v)}; x.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true })); })()`); };
  await vals(0, '颜色', ['黑色', '米白']); await A.click('#f-addopt'); await vals(1, '尺码', ['41', '42']);
  ok(await A.ev(`document.querySelectorAll('[data-combo]').length`) === 4, '四个组合'); ok(await A.ev(`document.querySelector('#f-price').closest('.field').hidden`), '有规格时不再另填价格');
  await A.click('#dl'); await A.has('[data-for=variants]', '大于 0 的价格');
  await A.set({ '[data-fill=price]': '30', '[data-fill=stock]': '5' }); await A.set({ '[data-combo="米白 / 41"] [data-k=price]': '28.5' });
  await A.ev(`document.querySelector('[data-combo="米白 / 42"] input[role=switch]').click()`);
  await A.ev(`document.querySelector('[data-combo="米白 / 41"] .gpic').click()`); await A.ev(`document.querySelectorAll('.gpics button')[1].click()`);
  await A.click('#f-addserve'); ok((await A.text('[data-tier="1"] .dests')).includes('其余所有地区'), '第二档默认其余所有地区'); await A.click('#dl'); await A.has('[data-for=freight2]', '请填写每一档的运费');
  await A.ev(`document.querySelector('[data-tier="1"] .gchip button').click()`); await A.click('#dl'); await A.has('[data-for=freight2]', '请为每一档选择寄往的地区');
  ok(await A.ev(`document.querySelector('#fw-duty2').hidden`), '只寄本国时不问关税');
  await A.click('#f-serve1-add'); await A.click('.pregs [data-r=as]'); await A.click('#pl-all'); await A.press('.sheet footer .btn', '完成'); await A.until('选择器收起', `!document.querySelector('.ppick')`); await A.has('[data-tier="1"] .dests', '亚洲全部'); ok(!(await A.ev(`document.querySelector('.ppick [data-cc=KP]')`)), '受制裁的国家不在里面');
  await A.click('[data-tier="1"] .dests .gchip > button:last-child'); await A.click('#f-serve1-add'); for (const c of ['HK', 'JP', 'KR']) { await A.set({ '#pl-q': c.toLowerCase() }); await A.click(`.ppick [data-cc=${c}]`); } await A.press('.sheet footer .btn', '完成'); await A.until('选择器收起', `!document.querySelector('.ppick')`);
  await A.has('#f-far', '距日本约 3,000 公里，建议交付 25 天、确认 90 天'); ok((await A.ev(`[document.querySelector('#f-dd').value, document.querySelector('#f-cd').value].join()`)) === '25,90', '期限按最远一处的路程给默认值');
  await A.set({ '#f-dd': '20' }); await A.has('#f-far', '采用建议'); await A.click('#f-faruse'); ok((await A.ev(`document.querySelector('#f-dd').value`)) === '25', '改过的随时能换回建议'); await A.set({ '#f-dd': '20' });
  ok(!(await A.ev(`document.querySelector('#fw-duty2').hidden`)), '寄往境外时写明关税谁付'); await A.set({ '#f-post1': '6', '#f-elsewhere': 'ask' });
  await A.shot('s2-sell'); await A.shot('s2-sell', 375, 760);
  /* 进口税费：自付的写明由买家自己查；含税的必须写税费说明，原样写进条款 */
  await A.has('#fw-freight', '包括目的国的关税、进口增值税与清关手续费。'); ok(await A.ev(`document.querySelector('#f-dutynote-w').hidden`), '买家自付时没有税费说明'); await A.has('#pubterms', '由买家承担。税率与免税额度由买家自行向当地海关查询。');
  await A.set({ '#f-duty2': 'paid' }); ok(!(await A.ev(`document.querySelector('#f-dutynote-w').hidden`)), '选了含税，出现税费说明'); await A.has('#f-dutynote-w', '本站不提供税率，也不核对。'); await A.click('#dl'); await A.has('[data-for=dutynote]', '请填写税费说明'); await A.set({ '#f-dutynote': '寄往日本与韩国，按成交价申报，含关税与消费税，2026-12-31 查自两国海关' }); await A.has('#pubterms', '由卖家查询并支付。实际税费高于预估的，由卖家承担。'); await A.has('#pubterms', '寄往日本与韩国，按成交价申报，含关税与消费税，2026-12-31 查自两国海关'); await A.shot('s2b-taxed'); await A.shot('s2b-taxed', 375, 760);
  { const d = (await A.packs())[0].doc.drafts; ok(/duty paid\nduty-note 寄往日本与韩国/.test(d[5].description) && d[5].deliveryNote.includes('\n卖家的税费说明：寄往日本与韩国，按成交价申报，含关税与消费税，2026-12-31 查自两国海关。\n') && !d[0].deliveryNote.includes('税费说明'), '商品包里写着说明，只寄本国的那一档不提'); }
  await A.set({ '#f-duty2': 'buyer' });
  await A.has('#pubterms', '寄送：从广东寄往中国境内，包邮。其他地区先询价。'); await A.has('#pubterms', '寄往香港、日本、韩国，运费 6 USDC 已含在价格内'); await A.has('#pubterms', '其他条款：保修一年，凭订单号联系。'); ok(true, '公开条款随填随变，两档运费各写一行');
  const l1 = keep(await A.packs(), 'variants'); ok(l1[0].deliveryNote.includes('寄往中国境内，包邮。') && l1[5].deliveryNote.includes('寄往香港、日本、韩国，运费 6 USDC') && l1[5].deliveryNote.includes('\n进口税费：寄往境外的，目的国的关税、进口增值税与清关手续费由买家承担。') && !l1[0].deliveryNote.includes('进口税费'), '每一份只写自己那一档的寄送；只寄本国的不提税费');
  ok(l1.length === 6 && l1[0].name === '帆布鞋 · 黑色 / 41' && l1[5].name === '帆布鞋 · 米白 / 41 · 含运费 6 USDC' && l1[5].price === '34.5', '三个组合乘两档运费，六份草稿，运费已算进价格');
  ok(l1.every(d => d.deliveryNote.startsWith('【公开条款】\n寄送：从广东寄往') && d.deliveryNote.includes('\n无理由退货：签收后 7 天内') && d.deliveryNote.endsWith('\n\n【补充说明】\n顺丰发货，交付时提供运单号。') && d.t1 === '20' && d.t2 === '90' && d.maxOrders === 5 && d.buyerMayOpen === false), '条款写进每一份，库存写成限单');
  ok(/title 帆布鞋\noption 颜色=黑色\|米白\noption 尺码=41\|42\npart 2.1-2\nparts 1.1-1 1.2-1 2.1-1 1.1-2 1.2-2 2.1-2\npic 2\nserves HK JP KR\npostage 6\nelsewhere ask\nduty buyer\nlimit 5\n/.test(l1[5].description), '标记块写明是哪一份');
  const p1 = l1.map(d => chain.publish(d)); await A.has('.pubwatch', '6/6', 25); await A.has('.pubwatch', '6 条均与商品包一致', 25); await A.shot('s3-watch');
  const id = await A.until('商品号', `fetch('/api/seller/${SELLER}/listings').then(r => r.json()).then(l => l[0] && l[0].item)`);
  await pass(id); await catalog('进目录', `it.some(i => i.id === ${J(id)} && i.parts.length === 6)`); ok(!pending().length, '六条只审一次'); await A.has('.pubwatch', '已上架', 25);

  step('买家：选规格与收货地，价格与付款键随之变化');
  await B.go('/item.html?id=' + id, `!!document.querySelector('#choose')`);
  await priced('28.5USDC 起', '没选全时写最低价起'); await B.has('.payslot', '选择规格'); await B.shot('b1-item');
  const pick = t => B.ev(`[...document.querySelectorAll('.gsel')].find(b => b.textContent === ${J(t)}).click()`);
  await pick('米白'); ok(await B.ev(`[...document.querySelectorAll('.gsel')].find(b => b.textContent === '42').disabled`), '没有出售的组合选不了');
  await pick('41'); await B.has('.payslot', '选择收货地'); await B.click('#c-place'); await B.ev(`document.querySelector('.pickpop:not([hidden]) .pickrow[data-v="CN-ZJ"]').click()`);
  await priced('28.5USDC', '寄往浙江：包邮'); await B.has('.gfnote', '包邮');
  const href = () => B.ev(`(document.querySelector('.payslot a') || {}).href || ''`), h1 = await href(); ok(h1.startsWith('eravon://'), '付款键是这一份的链接'); ok(h1.endsWith('&ship=1'), '实物的付款链接写明要寄送'); await B.ev(`document.querySelectorAll('#qty button')[1].click()`); ok((await href()).endsWith('&n=2&ship=1'), '数量选 2，付款链接带上件数'); await B.ev(`document.querySelectorAll('#qty button')[0].click()`);
  await B.click('#c-place'); await B.ev(`document.querySelector('.pickpop:not([hidden]) .pickrow[data-v=JP]').click()`);
  await priced('34.5USDC', '寄往日本：含运费'); ok((await href()) !== h1, '换成另一条链接'); await B.has('.gfnote', '含运费 6 USDC · 进口税费自付');
  await B.has('.payslot', '付款'); await B.shot('b2-chosen'); await B.shot('b2-chosen', 375, 760);
  await B.ev(`[...document.querySelectorAll('#chain h2 button')][0].click()`); await B.until('核对', `document.querySelectorAll('.vrow.ok').length === 9 && !document.querySelector('.vrow.bad')`, 15).catch(async e => { console.error(await B.text('.vout')); throw e; }); ok(true, '浏览器直接读链，九项都相符');
  await B.click('#c-place'); await B.ev(`document.querySelector('.pickpop:not([hidden]) .pickrow[data-v=BR]').click()`); await B.has('.payslot', '询问能否寄送'); ok(!(await href()), '不寄的地方没有付款键');

  step('所在地：商品按它筛，价格写寄到那里的；寄不到的收起来，点一下看全部');
  const live = async r => { await B.api('PUT', '/me/records', { place: r }); await B.ev(`localStorage.removeItem('am.place')`); }, list = () => B.go('/list.html', `!!document.querySelector('.lhead h1')`), cardOf = `document.querySelector('.card[href$="${id}"]')`;
  await live('JP'); await list(); await B.until('写寄到日本的最低价', `${cardOf} && ${cardOf}.querySelector('.price b').textContent === '34.5'`); await live('BR'); await list(); await B.has('.card', '需先询价'); await B.shot('b3-ask');

  await live('CN');

  step('卖出一件：只扣这一种规格的库存');
  const o = chain.open(p1[5]); await catalog('订单计入', `it.find(i => i.id === ${J(id)}).opened === 1`);
  /* 每份摘要旁的原文：本机重算相符；交付说明分段；换了规格，摘要跟着那一条走 */
  const raw = async k => { await B.ev(`document.querySelector('.chainbody [data-raw=${k}]').click()`); await B.has('.rawstate.ok', '与摘要相符'); const t = await B.text('.rawtext'); await B.ev(`document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))`); await B.until('原文关上', `!document.querySelector('.rawdoc')`); return t; };
  await B.go('/item.html?id=' + id, `!!document.querySelector('#choose')`); await B.has('#notehost', '公开条款');
  const g0 = await raw('goods'); ok(g0.includes('```akhuzan.market/1') && /image [0-9a-f]{64} /.test(g0), '商品说明原文带标记块与每张图片的摘要，本机重算相符');
  ok(/【公开条款】/.test(await raw('delivery')) && /goods_md/.test(await raw('terms')), '交付说明与条款的原文也与摘要相符');
  const SHAS = `[...document.querySelectorAll('.chainbody .longk .v')].map(x => x.title).join()`, h0 = await B.ev(SHAS); await pick('黑色'); await pick('42'); await B.until('摘要换成这一条的', `${SHAS} !== ${J(h0)}`); ok((await raw('goods')).split('\n')[0].includes('42'), '选了规格，原文是这一种的');
  await B.go('/item.html?id=' + id, `!!document.querySelector('#choose')`); await pick('米白'); await pick('41'); await B.has('#leftrow', '4'); await pick('黑色'); await B.has('#leftrow', '5'); ok(true, '米白 41 剩 4 件，黑色 41 仍是 5 件');

  step('改价：带出原内容，不用重新审核；改说明要');
  await A.go('/seller-items.html', `!!document.querySelector('.goodsr')`); await A.shot('s4-goods'); await A.shot('s4-goods', 375, 760);
  await A.go('/sell.html?edit=' + id, `document.querySelectorAll('#drop .thumb').length === 2`); ok((await A.text('.pagehead h1')) === '修改商品', '修改');
  ok(await A.ev(`document.querySelector('[data-combo="米白 / 41"] [data-k=price]').value + '|' + document.querySelector('[data-combo="米白 / 41"] [data-k=stock]').value + '|' + document.querySelector('#f-del').value + '|' + document.querySelector('#f-post1').value + '|' + document.querySelector('[data-combo="米白 / 42"] input[role=switch]').checked`) === '28.5|4|顺丰发货，交付时提供运单号。|6|false', '价格、余量、说明、运费都带出来');
  await A.has('#f-again', '无需重新审核'); await A.set({ '[data-combo="米白 / 41"] [data-k=price]': '25' }); await A.has('#f-again', '无需重新审核');
  await A.set({ '#f-desc': '鞋面为 12 安帆布，尺码偏大一码。' }); await A.has('#f-again', '需重新审核'); await A.set({ '#f-desc': '鞋面为 12 安帆布，尺码偏大半码。' });
  await A.shot('s5-edit'); const l2 = keep(await A.packs(), 'edited'); ok(/item [a-z0-9]{10}\n/.exec(l2[0].description)[0] === /item [a-z0-9]{10}\n/.exec(l1[0].description)[0] && l2[2].price === '25' && /limit 5\n/.test(l2[2].description) && l2[2].maxOrders === 4, '商品号不变；限单数是已卖一件加还能卖四件');
  l2.forEach(d => chain.publish(d)); await catalog('新价', `it.find(i => i.id === ${J(id)}).price === '25'`);
  await live('BR'); await list(); await B.ev(`(async () => { AM.CAT.items.forEach(i => { i.elsewhere = 'no'; }); AM.feedInto(document.querySelector('.feed') || document.querySelector('main'), await AM.order(AM.CAT.items, {})); })()`); await B.has('#nearnote', '可寄到巴西的商品，另有 1 件寄不到');
  await B.press('#nearnote .linkbtn', '看全部'); await B.until('看全部', `!!document.querySelector('.card') && document.querySelector('#nearnote') && document.querySelector('#nearnote').innerText.includes('正在显示全部商品')`); await B.press('#nearnote .linkbtn', '只看可寄到巴西的'); await B.until('换回来', `!sessionStorage.getItem('am.wide') && !!document.querySelector('.lhead h1')`); await live('CN');
  ok(!pending().length, '没有新的待审'); await A.has('.pubwatch', '已上架', 25);

  step('普通订单的进度：付款与开案从链上读，发货由卖家填；没验证地址的只看得到日期');
  await A.go('/seller-orders.html', `!!document.querySelector('[data-upd]')`); await A.has('#seller', '已开案'); await A.shot('o1-seller-orders'); await A.click('[data-upd]'); await A.shot('o2-update');
  await A.set({ '#pg-link': 'https://www.sf-express.com/chn/sc/waybill/SF1234567890', '#pg-num': 'SF1234567890' }); await A.click('#pg-save'); await A.has('.btrack', 'SF1234567890', 20); await A.shot('o1-seller-orders', 375, 760);
  await B.go('/orders.html', `!!document.querySelector('.addin input')`); await B.set({ '.addin input': '0x' + 'b2'.repeat(20) }); await B.click('.addin .btn'); await B.has('.btrack', '已发货', 20); ok(!(await B.text('.olist')).includes('SF1234567890'), '没验证这个地址的看不到运单号'); await B.has('.prove', '验证这个买家地址后可查看运单号');
  await B.shot('o3-orders'); await B.shot('o3-orders', 375, 760);

  step('咨询里单独报价：两双寄浙江，一口价，只有这位买家看得到');
  const conv = (await B.api('POST', '/conversations', { item: id })).body.id; await B.api('POST', `/conversations/${conv}/messages`, { text: '要两双米白 41，能便宜些吗？' });
  await A.go('/seller-messages.html#c=' + conv, `!!document.querySelector('#offer')`); await A.click('#offer'); await A.until('报价面板', `!!document.querySelector('#of-go')`); await A.click('#of-go'); await A.has('.sheet .err.on', '请选择规格');
  await A.set({ '#of-opt0': '米白', '#of-opt1': '41', '#of-qty': '2' }); await A.click('#of-place'); const pop = JSON.parse(await A.ev(`(() => { const q = document.querySelector('.pickpop:not([hidden])'), p = q.getBoundingClientRect(), at = document.elementFromPoint(p.left + 30, p.bottom - 14); return JSON.stringify({ top: Math.round(p.top), bottom: Math.round(p.bottom), h: Math.round(p.height), screen: innerHeight, seen: !!at && !!at.closest('.pickpop'), style: q.style.cssText }); })()`)); await A.shot('u2-places');
  ok(pop.top >= 0 && pop.bottom <= pop.screen && pop.h > 200 && pop.seen, '清单浮在弹窗之上，没有被裁 ' + J(pop)); await A.shot('u2-places'); await A.shot('u2-places', 375, 760);
  await A.ev(`document.querySelector('.pickpop:not([hidden]) .pickrow[data-v="CN-ZJ"]').click()`);
  ok(await A.ev(`document.querySelector('#of-total').value`) === '50', '先按单价算出 50'); await A.set({ '#of-total': '46', '#of-note': '两双同寄' }); await A.shot('q1-offer'); await A.shot('q1-offer', 375, 760);
  const [od] = keep(await (async () => { await A.click('#of-go'); await A.until('交法', `!!document.querySelector('#ho-zip')`); return A.packs(1, '#ho-zip'); })(), 'offer'); ok(od.name === '帆布鞋 · 米白 / 41 × 2' && od.price === '46' && od.maxOrders === 1 && /serves CN-ZJ\nlimit 1\nruling ask\nquote [0-9a-f]{20}\n/.test(od.description), '包里一份草稿，写着报价编号');
  await A.has('.sheet', '请在 Eravon 中导入并发布'); const odp = chain.publish(od); await A.has('.sheet .pubwatch', '买家可在会话里付款', 25); ok(!(await A.text('.sheet .pubwatch')).includes('审核'), '单独报价的进度里没有审核'); await A.shot('q2-offer-done');
  await B.go('/messages.html#c=' + conv, `!!document.querySelector('.reqcard.offer')`); await B.has('.quote', '帆布鞋 · 米白 / 41 × 2', 20); await B.has('.quote', '付款'); await B.shot('q3-buyer'); await B.shot('q3-buyer', 375, 760);
  ok(await B.ev(`fetch('/data/catalog.json').then(r => r.json()).then(c => !c.items.some(i => i.title.includes('× 2')))`), '不进目录');

  step('键盘选规格不丢焦点；演练站的「复制链接」与付款键同高，不伸出卡片');
  await B.go('/item.html?id=' + id, `!!document.querySelector('#choose')`);
  await B.ev(`[...document.querySelectorAll('.gsel')].find(b => b.textContent === '米白').focus()`); await B.ev(`document.activeElement.click()`); ok((await B.ev(`document.activeElement.textContent`)) === '米白', '焦点留在刚按的那一格'); await pick('41');
  await B.click('#c-place'); await B.ev(`document.querySelector('#c-place-q').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }))`); ok(await B.ev(`document.activeElement.classList.contains('pickrow')`), '收货地清单能用方向键'); await B.ev(`document.querySelector('.pickrow[data-v="CN-ZJ"]').click()`);
  await B.ev(`AM.CONF.rehearsal = true; AM.rehearse()`); await B.until('复制链接', `!!document.querySelector('.actions .rlink') && !!document.querySelector('#buycard .rlink')`);
  const row = JSON.parse(await B.ev(`(() => { const r = e => e.getBoundingClientRect(), p = r(document.querySelector('.actions .paylink')), c = r(document.querySelector('.actions .rlink')), card = r(document.querySelector('#buycard')); return JSON.stringify({ same: Math.abs(p.height - c.height) < 1.5 && Math.abs(p.top - c.top) < 1.5, gap: Math.round(c.left - p.right), inside: [...document.querySelectorAll('#buycard .btn, #buycard .pk')].every(e => r(e).right <= card.right - 8) }); })()`));
  ok(row.same && row.gap >= 8 && row.inside, '同高、有间隔、都在卡片里 ' + J(row)); await B.shot('u1-pay'); await B.shot('u1-pay', 375, 760);

  step('提醒内容：五类各有开关，关期限提醒前再问一次');
  await A.go('/me.html#notify', `!!document.querySelector('#nt-kinds input')`); await A.click('[data-kind=watch]'); await A.until('存好', `fetch('/api/me/notify', { headers: { authorization: 'Bearer ' + JSON.parse(localStorage.getItem('am.session')) } }).then(r => r.json()).then(v => v.off.join() === 'watch')`); await A.shot('n1-notify'); await A.shot('n1-notify', 375, 760);
  await A.click('[data-kind=due]'); await A.until('先说明后果', `!!document.querySelector('.sheet #nt-due-off')`); ok(await A.ev(`document.querySelector('[data-kind=due]').checked`), '没确认以前还开着'); await A.shot('n2-due', 375, 760); await A.click('#nt-due-off'); await A.until('关了期限提醒', `!document.querySelector('[data-kind=due]').checked && fetch('/api/me/notify', { headers: { authorization: 'Bearer ' + JSON.parse(localStorage.getItem('am.session')) } }).then(r => r.json()).then(v => v.off.join() === 'due,watch')`);

  step('Telegram 机器人给的链接：代购请求页自动填好，地址栏里不留');
  await B.go('/request.html#link=' + encodeURIComponent('https://item.jd.com/100012043978.html') + '&to=DE', `!!document.querySelector('.reqitem')`); ok(await B.ev(`document.querySelector('.reqitem .ih a').href === 'https://item.jd.com/100012043978.html' && document.querySelector('#rq-dest').textContent.includes('德国') && !location.hash`), '链接与收货地都填好了'); await B.shot('n3-request'); await B.shot('n3-request', 375, 760); await B.ev(`localStorage.removeItem('am.place')`);

  step('按规格改库存');
  await A.go('/seller-items.html', `!!document.querySelector('.goodsr')`); await A.click('[data-stock]'); ok(await A.ev(`document.querySelectorAll('.stkrows label').length`) === 3, '三种规格各一格'); await A.shot('s6-stock');
  await A.set({ '#st-left-1\\.1': '0' }); await A.click('#st-ok'); await A.click('#st-save'); await A.until('存好', `!document.querySelector('.sheet')`); await A.until('stock.json', `fetch('/data/stock.json', { cache: 'no-store' }).then(r => r.json()).then(s => s.stock[${J(id + '#1.1')}] && s.stock[${J(id + '#1.1')}].left === 0)`);
  await B.go('/item.html?id=' + id, `!!document.querySelector('#choose')`); await pick('41'); ok(await B.ev(`[...document.querySelectorAll('.gsel')].find(b => b.textContent === '黑色').disabled`), '黑色 41 无货，选不了');

  step('卖完的规格：修改时写 0，不出它的新版，买家那边仍是无货');
  await A.go('/sell.html?edit=' + id, `document.querySelectorAll('#drop .thumb').length === 2`); ok(await A.ev(`document.querySelector('[data-combo="黑色 / 41"] [data-k=stock]').value + '|' + document.querySelector('[data-combo="米白 / 41"] [data-k=stock]').value`) === '0|4', '卖家另设的库存带进来：黑色 41 为 0');
  await A.set({ '[data-combo="米白 / 41"] [data-k=stock]': '0' }); await A.click('#dl'); await A.has('[data-for=variants]', '库存须为不小于 1 的整数'); await A.set({ '[data-combo="米白 / 41"] [data-k=stock]': '4', '[data-combo="米白 / 41"] [data-k=price]': '24' }); await A.has('#f-again', '无需重新审核'); await A.shot('s6-soldout');
  const l6 = keep(await A.packs(), 'soldout'); ok(l6.length === 4 && !l6.some(d => /\npart 1\.1-/.test(d.description)) && l6.every(d => /\nparts 1\.1-1 /.test(d.description) && (d.limitOrders || !/\n米白 \/ 41/.test(d.name))), '四份草稿，没有黑色 41，商品里仍列着它');
  const moved = l6.filter(d => /米白 \/ 41/.test(d.name)); ok(moved.length === 2, '只有米白 41 的两份改了价 ' + J(l6.map(d => [d.name, d.price]))); moved.forEach(d => chain.publish(d)); await A.has('.pubwatch', '4/4', 25); ok(true, '只动两份：没动的两份仍算数，进度走到头'); await catalog('又一版新价', `it.find(i => i.id === ${J(id)}).price === '24'`); ok(!pending().length, '没有新的待审'); await A.has('.pubwatch', '已上架', 25);
  await B.go('/item.html?id=' + id, `!!document.querySelector('#choose')`); await pick('41'); ok(await B.ev(`[...document.querySelectorAll('.gsel')].find(b => b.textContent === '黑色').disabled`), '黑色 41 仍无货');

  step('复制一件：另取商品号；只有一种卖法的商品');
  await A.go('/sell.html?copy=' + id, `document.querySelectorAll('#drop .thumb').length === 2`); const cell = v => `document.querySelector('[data-combo="${v}"] [data-k=stock]').value + '|' + document.querySelector('[data-combo="${v}"] input[role=switch]').checked`;
  ok(await A.ev(cell('黑色 / 41')) === '0|false' && await A.ev(cell('米白 / 41')) === '4|true', '卖完的那一种先关着、件数写 0，不会变成不限');
  await A.ev(`document.querySelector('[data-combo="黑色 / 41"] input[role=switch]').click()`); await A.click('#dl'); await A.has('[data-for=variants]', '库存须为不小于 1 的整数'); await A.ev(`document.querySelectorAll('.gopt .grm')[1].click()`); await A.ev(`document.querySelectorAll('.gopt .grm')[0].click()`); await A.ev(`document.querySelectorAll('.gtier .grm')[1].click()`);
  await A.set({ '#f-name': '帆布包', '#f-price': '12', '#f-limit': '0' }); await A.click('#dl'); await A.has('[data-for=limit]', '已无货'); await A.set({ '#f-limit': '3' }); const l3 = keep(await A.packs(), 'plain'); ok(l3.length === 1 && l3[0].name === '帆布包' && !/\npart /.test(l3[0].description) && /serves CN\n/.test(l3[0].description), '一份草稿，不写规格');
  chain.publish(l3[0], { days: 5 }); await A.has('.pubwatch', '核对无误', 25);
  const id2 = await A.until('第二件', `fetch('/api/seller/${SELLER}/listings').then(r => r.json()).then(l => (l.find(x => x.title === '帆布包') || {}).item)`); await pass(id2); await catalog('第二件进目录', `it.some(i => i.id === ${J(id2)})`);

  step('快到期的：提示续期，带出原内容，不用重新审核');
  await A.go('/seller-items.html', `!!document.querySelector('[data-goods=${J(id2)}]')`); await A.has(`[data-goods=${J(id2)}]`, '天后到期'); await A.has(`[data-goods=${J(id2)}]`, '续期');
  await A.go('/sell.html?renew=' + id2, `document.querySelectorAll('#drop .thumb').length === 2`); await A.has('#f-again', '无需重新审核'); const l4 = await A.packs(); chain.publish(l4[0].doc.drafts[0]); await catalog('续上', `Date.parse(it.find(i => i.id === ${J(id2)}).phases[0].listings[0].expiry) > Date.now() + 60 * 864e5`); ok(!pending().length, '续期没有新的待审');

  step('数字商品：写明收到什么，按小时交付，没有收货地');
  await A.go('/sell.html', `!!document.querySelector('#fw-variants')`); await A.ev(`document.querySelector('input[name=how][value=digital]').click()`); ok(await A.ev(`document.querySelector('#f-freightslot').hidden && document.querySelector('#fw-from').hidden && !document.querySelector('#fw-digital').hidden`), '不问发货地与运费');
  await A.addImages(['#345678']); await A.set({ '#f-name': '水彩笔刷', '#f-cat': 'digital/templates', '#f-desc': '三组水彩笔刷。', '#f-price': '9', '#f-dd': '6' }); await A.click('#dl'); await A.has('[data-for=what]', '请写明买家会收到什么');
  await A.set({ '#f-what': '3 组笔刷，共 48 支', '#f-form': 'ABR、ZIP', '#f-lic': '可商用，不得转售' }); await A.shot('s7-digital'); await A.shot('s7-digital', 375, 760);
  const [d5] = keep(await A.packs(), 'digital'); ok(d5.t1h === '6' && d5.t1 === '0' && d5.deliveryNote.startsWith('【公开条款】\n其他条款：保修一年') && d5.deliveryNote.includes('【补充说明】\n内容：3 组笔刷') && !d5.deliveryNote.includes('退货') && d5.deliveryNote.includes('保修一年') && /delivery digital\n/.test(d5.description), '六小时内交付；只带条款里自己写的那段');
  const d5p = chain.publish(d5); await A.has('.pubwatch', '核对无误', 25); const id3 = await A.until('第三件', `fetch('/api/seller/${SELLER}/listings').then(r => r.json()).then(l => (l.find(x => x.title === '水彩笔刷') || {}).item)`); await pass(id3); await catalog('第三件进目录', `it.some(i => i.id === ${J(id3)})`);
  await B.go('/item.html?id=' + id3, `!!document.querySelector('.payslot a')`); ok((await B.ev(`document.querySelector('.payslot a').href`)).endsWith('&ship=0'), '数字商品的付款链接写明不用寄送'); ok(!(await B.text('.info')).includes('寄往') && (await B.text('.info')).includes('6 小时'), '商品页写 6 小时交付，不问收货地'); await B.shot('b3-digital');

  await B.ev(`localStorage.setItem('am.paying', JSON.stringify({ item: ${J(id3)}, count: 1, price: '9' }))`); const t = await B.ev(`AM.payToken()`); await B.go(`/paid.html?id=${id3}&t=${t}&eravon_status=paid&eravon_chain=8453&eravon_order=0x${'e1'.repeat(20)}`, `!!document.querySelector('#digstep')`); await B.has('#digstep', '在 Eravon 消息中收取'); await B.shot('b4-paid');
  await A.go('/seller-items.html', `!!document.querySelector('[data-auto]')`); await A.ev(`(() => { window.__copied = []; navigator.clipboard.writeText = async t => { window.__copied.push(t); }; })()`); await A.click('[data-auto]'); ok((await A.until('复制的', `window.__copied[0]`)).includes('seller-message-send-file'), '自动交付：发给 AI 助手'); await A.shot('s8-auto');

  step('付款回执：回跳即交给卖家，卖家在待开案里复制');
  const rc = (o, by) => 'eravon-receipt:' + Buffer.from(J({ buyerKey: BUYER, buyerPayout: BUYER, candidate: 0, openBy: Math.floor(Date.now() / 1000) + by, prev: '0x' + '0'.repeat(40), sig: '0x' + '33'.repeat(65), termsHash: o.termsHash, v: 'eravon.receipt/1' })).toString('base64url');
  const r1 = rc(d5p, 3600), r2 = rc(d5p, 7200), r3 = rc(d5p, 10800), at = await B.ev(`fetch('/api/receipts', { method: 'POST', headers: { 'content-type': 'application/json' }, body: ${J(J({ receipt: r1 }))} }).then(r => r.json()).then(d => d.orders[0].order)`);
  await B.ev(`localStorage.setItem('am.pending', '[]'); localStorage.setItem('am.paying', JSON.stringify({ item: ${J(id3)}, count: 1, price: '9' }))`); await B.go(`/paid.html?id=${id3}&t=${t}&eravon_status=paid&eravon_chain=8453&eravon_order=${at}&eravon_receipt=${r1}`, `!!document.querySelector('.rcline.ok')`);
  await B.has('.rcline', '已通知卖家开案'); ok(!(await B.ev(`location.href`)).includes('eravon_receipt'), '回执不留在地址栏里'); await B.shot('b5-told'); await B.shot('b5-told', 375, 760);
  await B.go('/orders.html', `!!document.querySelector('.ocard .rcline')`); await B.has('.ocard .rcline', '已通知卖家开案');
  await B.click('#rc-paste'); await B.set({ '#rc-text': 'eravon-receipt:xx' }); await B.click('#rc-go'); await B.has('.sheet .err', '回执格式无效'); await B.shot('b6-paste');
  await B.set({ '#rc-text': r2 }); await B.click('#rc-go'); await B.until('贴入的也交到', `document.querySelectorAll('.ocard .rcline.ok').length === 2`); await B.shot('b7-orders'); await B.shot('b7-orders', 375, 760);
  await B.ev(`fetch('/api/receipts', { method: 'POST', headers: { 'content-type': 'application/json' }, body: ${J(J({ receipt: r3 }))} })`);
  const a3 = await B.ev(`fetch('/api/receipts', { method: 'POST', headers: { 'content-type': 'application/json' }, body: ${J(J({ receipt: r3 }))} }).then(r => r.json()).then(d => d.orders[0].order)`);
  await B.ev(`localStorage.setItem('am.pending', JSON.stringify([${J(a3)}, '0x' + 'e2'.repeat(20)].map(order => ({ order, chain: 8453, item: ${J(id3)}, title: '水彩笔刷', seller: ${J(SELLER)}, price: '9', at: new Date().toISOString() }))))`);
  await B.go('/orders.html', `document.querySelectorAll('.ocard .rcline:not([hidden])').length === 2`); ok(await B.ev(`document.querySelectorAll('.ocard .rcline.ok').length === 1 && document.querySelectorAll('.ocard .rcline.bad').length === 1`), '别处交的回执，买家页写已通知；没交的写尚未收到'); await B.has('.ocard .rcline.bad', '卖家尚未收到回执'); await B.shot('b8-elsewhere');
  await B.go(`/paid.html?id=${id3}&t=${t}&eravon_status=paid&eravon_chain=8453&eravon_order=${a3}`, `!!document.querySelector('.rcline.ok')`); await B.has('.rcline', '已通知卖家开案');
  await A.go('/seller-orders.html', `document.querySelectorAll('[data-rc]').length === 3`); await A.has('#toopen', '水彩笔刷'); await A.has('#toopen', '开案期限'); await A.shot('s9-toopen'); await A.shot('s9-toopen', 375, 760);
  await A.ev(`(() => { window.__copied = []; navigator.clipboard.writeText = async t => { window.__copied.push(t); }; })()`); await A.press('#toopen button', '复制全部回执（3）'); const all = await A.until('复制的', `window.__copied[0]`);
  const back = JSON.parse(Buffer.from(all.slice('eravon-receipts:'.length), 'base64url')); ok(all.startsWith('eravon-receipts:') && back.each.length === 3 && [r1, r2, r3].includes('eravon-receipt:' + Buffer.from(J(back.each[0])).toString('base64url')), '三单合成一段');
  const hrefs = JSON.parse(await A.ev(`JSON.stringify([...document.querySelectorAll('#toopen [data-open], #toopen [data-openall]')].map(a => a.getAttribute('href')))`));
  ok(hrefs.length === 4 && hrefs.every(h => /^eravon:\/\/receipt\?r=eravon-receipts?:[\w-]+$/.test(h) && h.length <= 4096), '「在 Eravon 中开案」：回执原样放进链接，三单各一条、合起来一条');
  await A.click('#rc-pk'); const byAI = await A.until('发给 AI 的', `window.__copied[1]`); ok(byAI.includes('seller-receipt-paste') && byAI.includes('/api/me/receipts'), '待开案：发给 AI 助手');
  ok(chain.open(d5p, r1) === at, '开出的单就在回执推出的地址上'); await A.until('开案后从待开案里消失', `document.querySelectorAll('[data-rc]').length === 2`, 20);

  step('报价用复制的链接付款：付款结果页按报价的价核，报价卡撤下付款键');
  const hand = r => B.ev(`fetch('/api/receipts', { method: 'POST', headers: { 'content-type': 'application/json' }, body: ${J(J({ receipt: r }))} }).then(r => r.json()).then(d => d.orders[0])`);
  await B.go('/messages.html#c=' + conv, `!!document.querySelector('.quote .btn.primary')`);
  const rq = rc(odp, 3600), qo = await hand(rq); await B.has('.quote', '已付款 · 等待卖家开案', 15); ok(!(await B.ev(`!!document.querySelector('.quote a.btn.primary')`)), '付款键撤下'); await B.shot('q4-paid'); await B.shot('q4-paid', 375, 760);
  await B.ev(`localStorage.removeItem('am.paying'); localStorage.setItem('am.pending', '[]')`); await B.go(`/paid.html?id=${qo.item}&t=${t}&eravon_status=paid&eravon_chain=8453&eravon_order=${qo.order}&eravon_receipt=${rq}`, `!!document.querySelector('.rcline.ok')`);
  await B.has('.paid .hint', '链上已到账', 15); await B.has('.paid h1', '已付款 · 等待卖家开案'); await B.has('.paid .oitem', '46'); await B.shot('q5-paidpage'); await B.go('/orders.html', `!!document.querySelector('.ocard')`); await B.has('.ocard', '帆布鞋 · 米白 / 41 × 2');

  step('一次付三单：结果页写三单的合计；付款结果交回等着的那一页，新开的标签自己关');
  const three = [10, 20, 30].map(m => JSON.parse(Buffer.from(rc(d5p, m * 600).slice('eravon-receipt:'.length), 'base64url'))), pack3 = 'eravon-receipts:' + Buffer.from(J({ base: {}, each: three, v: 'eravon.receipts/1' })).toString('base64url');
  const l3o = await B.ev(`fetch('/api/receipts', { method: 'POST', headers: { 'content-type': 'application/json' }, body: ${J(J({ receipt: pack3 }))} }).then(r => r.json()).then(d => d.orders.map(o => o.order))`); ok(l3o.length === 3, '三单都认得'); l3o.forEach(o => chain.hold(o, 9_000_000));
  await B.go('/item.html?id=' + id3, `!!document.querySelector('.payslot a')`); await B.ev(`localStorage.setItem('am.pending', '[]'); localStorage.setItem('am.paying', JSON.stringify({ item: ${J(id3)}, count: 3, price: '9' })); AM.waitFor('pay:' + ${J(id3)}, u => { location.href = u; })`);
  const tabs_ = async () => (await (await fetch(`http://127.0.0.1:${9000 + process.pid % 900}/json/list`)).json()).filter(x => x.type === 'page').length, before = await tabs_();
  await B.cdp('Runtime.evaluate', { userGesture: true, expression: `void window.open('/paid.html?id=${id3}&t=${t}&eravon_status=paid&eravon_chain=8453&eravon_order=${l3o[0]}&eravon_orders=${l3o.join(',')}&eravon_receipt=${pack3}')` });
  await B.until('原页转到付款结果', `/paid\\.html/.test(location.pathname) && !location.href.includes('eravon_receipt')`); await B.has('.paid h1', '已付款 · 等待卖家开案'); for (let i = 0; i < 40 && await tabs_() > before; i++) await sleep(100); ok(await tabs_() === before, '新开的标签自己关了'); await B.has('.paid .oitem', '9 USDC × 3'); await B.has('.paid .oitem .price', '27'); await B.has('.paid .hint', '27 USDC'); await B.has('.rcline', '已通知卖家开案'); await B.shot('b11-three'); await B.shot('b11-three', 375, 760);

  step('只付了一部分：订单与结果页都写还差多少，不写已付款');
  const part = '0x' + 'e6'.repeat(20); chain.hold(part, 4_000_000);
  await B.ev(`localStorage.setItem('am.pending', JSON.stringify([{ order: ${J(part)}, chain: 8453, item: ${J(id3)}, title: '水彩笔刷', seller: ${J(SELLER)}, price: '9', at: new Date().toISOString() }])); localStorage.removeItem('am.buyers')`); await B.go('/orders.html', `!!document.querySelector('.ocard')`);
  await B.has('.ocard .ost', '已到账 4 USDC，还差 5 USDC'); ok(!(await B.text('.ocard')).includes('已付款 · 等待卖家开案'), '不写已付款'); ok(!(await B.ev(`!!document.querySelector('.ocard .btrack li.on')`)) && !(await B.text('.ocard')).includes('链上未见款项'), '进度条一格不亮，也不写没见到款'); await B.shot('b12-part');
  await B.go(`/paid.html?id=${id3}&t=${t}&eravon_status=paid&eravon_chain=8453&eravon_order=${part}`, `!!document.querySelector('.paid h1')`); await B.has('.paid h1', '尚未付款'); await B.has('.paid .hint', '还差 5 USDC'); ok(await B.ev(`[...document.querySelectorAll('.nextstep')].every(x => x.hidden)`), '没付齐不写下一步');

  step('卖家押金不够：不给付款键，写明原因；补足后付款键自己回来');
  chain.allow(0); await B.until('读到押金不足', `fetch('/data/state.json', { cache: 'no-store' }).then(r => r.json()).then(s => Object.values(s.funds['8453'])[0].available === '0')`, 80); await B.go('/item.html?id=' + id3, `!!document.querySelector('.payslot button')`);
  await A.go('/seller-orders.html', `!!document.querySelector('[data-rc]')`); await A.has('[data-rc] [data-low]', '押金不足 · 该订单需要', 20); ok(true, '待开案里写明押金不足'); await A.shot('s9-low'); await A.shot('s9-low', 375, 760);
  await B.has('.payslot', '卖家押金不足'); await B.has('#dephint', '不足以开案'); ok(!(await B.ev(`!!document.querySelector('a[href^="eravon://launch"], a[href^="eravon://open"]')`)), '整页没有付款链接'); await B.shot('b13-deposit'); await B.shot('b13-deposit', 375, 760);
  chain.allow(500_000_000); await B.until('付款键回来', `!!document.querySelector('.payslot a')`, 90);

  step('没开案就了结的单：撤单与过期退回都落成结案');
  const e4 = '0x' + 'e4'.repeat(20), e0 = '0x' + 'e5'.repeat(20); chain.end(e4, 4); chain.end(e0, 0);
  await B.ev(`localStorage.setItem('am.pending', JSON.stringify([${J(e4)}, ${J(e0)}].map(order => ({ order, chain: 8453, item: ${J(id3)}, title: '水彩笔刷', seller: ${J(SELLER)}, price: '9', told: true, at: new Date().toISOString() }))))`); await B.go('/orders.html', `!!document.querySelector('.ocard')`);
  await B.until('分栏', `!!document.querySelector('.ordtabs .past')`, 20); await B.click('.ordtabs .past'); await B.until('两单都结案', `document.querySelectorAll('.ocard .st-closed').length === 2`, 25); await B.has('.olist', '买家取消，全额退款'); await B.has('.olist', '订单过期，全额退款'); ok(!(await B.text('.olist')).includes('已通知卖家') && !(await B.text('.olist')).includes('确认中') && !(await B.text('.olist')).includes('链上未见款项'), '不再写已通知、确认中'); await B.shot('b10-ended'); await B.shot('b10-ended', 375, 760);
  await B.go('/orders.html#pending', `!!document.querySelector('.empty-s')`); await B.go(`/paid.html?id=${id3}&t=${t}&eravon_status=paid&eravon_chain=8453&eravon_order=${e0}`, `!!document.querySelector('.paid h1')`); await B.has('.paid h1', '订单过期，全额退款', 20);

  step('没开案就撤的单：这台浏览器没记过它，买家的订单页也列出来');
  await B.ev(`localStorage.setItem('am.pending', '[]'); localStorage.setItem('am.buyers', JSON.stringify([${J(BUYER)}]))`); const w1 = chain.withdraw(d5p, rc(d5p, 14400));
  await B.go('/orders.html#closed', `!!document.querySelector('.ordtabs')`); const wc = `[...document.querySelectorAll('.ocard')].find(c => c.innerText.includes('买家取消，全额退款'))`; await B.until('列在已结案', `!!${wc}`, 30);
  ok(await B.ev(`(c => c.innerText.includes('水彩笔刷') && !/写评价|支付第|申请/.test(c.innerText))(${wc})`), '写着买的是什么，没有评价与申请的键'); await B.shot('b11-withdrawn'); await B.shot('b11-withdrawn', 375, 760);
  ok((await B.ev(`fetch('/api/orders?order=${w1}').then(r => r.json()).then(d => d.orders[0].unopened.paid)`)) === true && (await B.ev(`fetch('/api/orders?seller=${SELLER}').then(r => r.json()).then(d => d.orders.some(o => o.order === '${w1}'))`)) === false, '卖家那边没有这张单');

  step('分期商品：第 2 期的开案期限由 Eravon 推算，照样核对无误、过审、上架；页面写明最久等多久');
  await A.go('/sell.html', `!!document.querySelector('#fw-variants')`); await A.addImages(['#8a6']); await A.set({ '#f-name': '样品设计', '#f-cat': 'services/design', '#f-desc': '两期：初稿与定稿。' });
  await A.click('#f-phased'); await A.until('两期', `document.querySelectorAll('.phaserow').length === 2`); await A.has('#f-open ~ *, .field:has(#f-open)', '其后各期由 Eravon 按上一期推算');
  await A.ev(`document.querySelectorAll('.phaserow').forEach((r, i) => { const v = r.querySelectorAll('input'); [['初稿', '1', '3', '发来初稿'], ['定稿', '2', '4', '发来定稿']][i].forEach((x, k) => { v[k].value = x; v[k].dispatchEvent(new Event('input', { bubbles: true })); }); })`);
  await A.shot('p1-phases'); await A.shot('p1-phases', 375, 760); const lp = keep(await A.packs(), 'phases'); ok(lp.length === 2 && lp[1].stage === '2' && lp[0].seriesId === lp[1].seriesId && lp[0].name === '样品设计 · 初稿' && lp[1].name === '样品设计 · 定稿' && lp.every(d => /\ntitle 样品设计\n/.test(d.description)), '两份草稿，同一组分期，都带着商品名');
  const lpp = lp.map(d => chain.publish(d)); await A.until('两期都核对无误', `(() => { const t = document.querySelector('.pubwatch').innerText; return (t.match(/核对无误/g) || []).length === 2 && !/不符|格式无效/.test(t); })()`, 25); await A.shot('p2-watch');
  const idp = await A.until('分期商品', `fetch('/api/seller/${SELLER}/listings').then(r => r.json()).then(l => (l.find(x => x.itemTitle === '样品设计') || {}).item)`); for (let i = 0; i < 80 && pending().length < 2; i++) await sleep(250); ok(pending().length === 2, '两期都在待审清单'); pending().forEach(p => env.cli('review', 'pass', p.key));
  await catalog('两期一起进目录', `it.some(i => i.id === ${J(idp)} && i.phases.length === 2)`); await B.go('/item.html?id=' + idp, `!!document.querySelector('.phlist')`);
  await B.has('.phlist', '上一期结束后开案。付款后最久等'); ok(/最久等 \d+ 天/.test(await B.text('.phlist li:nth-child(2)')) && !(await B.text('.phlist li:nth-child(1)')).includes('最久等'), '只有第 2 期写：' + (await B.text('.phlist li:nth-child(2) .hint'))); ok((await B.text('.info h1')) === '样品设计' && (await B.text('.phlist')).includes('初稿') && !(await B.text('.phlist')).includes('样品设计'), '商品页用商品的名字，各期用各期的名字'); await B.shot('p3-item'); await B.shot('p3-item', 375, 760);

  step('分期第 1 期付清：结果页按这一期的价核，写已付款');
  ok((await B.ev(`(() => { document.querySelector('.paylink').onpay(); const p = JSON.parse(localStorage.getItem('am.paying')); return p.price + '|' + p.stage + '|' + p.stages; })()`)) === '1|1|2', '记下的是第 1 期的价'); const f0 = '0x' + 'e7'.repeat(20); chain.hold(f0, 1_000_000);
  await B.go(`/paid.html?id=${idp}&t=${t}&eravon_status=paid&eravon_chain=8453&eravon_order=${f0}`, `!!document.querySelector('.paid h1')`); await B.has('.paid h1', '已付款', 20); ok(!(await B.text('.paid')).includes('还差') && (await B.text('.paid')).includes('第 1 期，共 2 期'), '不写还差'); await B.shot('p3-paid');

  step('分期的下一期：付过的不再给付款键，开过案又退回的也不给');
  await B.ev(`localStorage.setItem('am.pending', '[]'); localStorage.setItem('am.buyers', JSON.stringify([${J(BUYER)}]))`); const f1 = chain.open(lpp[0]); chain.close(f1, lpp[0].amount);
  const mineP = t_ => `[...document.querySelectorAll('.ocard')].find(c => c.textContent.includes('第 1 期，共 2 期') && ${t_})`; await B.go('/orders.html', `!!document.querySelector('.ocard')`); await B.until('给第 2 期的付款键', mineP(`/支付第 2 期/.test(c.textContent)`), 25);
  const f2 = chain.open(lpp[1]); await B.until('第 2 期在走，第 1 期归入已结案', `![...document.querySelectorAll('.ocard')].some(c => c.textContent.includes('第 1 期，共 2 期')) && [...document.querySelectorAll('.ocard')].some(c => c.textContent.includes('第 2 期，共 2 期'))`, 25); await B.click('.ordtabs .past'); await B.until('键撤下', mineP(`!/支付第 2 期/.test(c.textContent)`), 25); await B.click('.ordtabs a[href="#all"]'); chain.refund(f2, lpp[1].amount); await B.click('.ordtabs .past'); await B.until('退回之后', `[...document.querySelectorAll('.ocard')].some(c => c.textContent.includes('第 2 期，共 2 期'))`, 25); ok(await B.ev(`!!${mineP(`!/支付第 2 期/.test(c.textContent)`)}`), '两期都在已结案，没有付款键'); await B.shot('p4-next');

  step('令牌：建好之后「复制」只复制；店铺资料：换头像不清掉填好的字');
  await A.go('/connect-ai.html', `!!document.querySelector('#tk-new')`); await A.ev(`navigator.clipboard.writeText = async () => { }`); await A.click('#tk-new'); await A.set({ '#tk-label': '办公室' }); await A.click('#tk-make'); await A.until('建好', `!!document.querySelector('.tkv.open') && !document.querySelector('.sheet')`); const tok = (await A.text('.tkv.open')).trim(); await sleep(600);
  ok((await A.api('GET', '/me/tokens')).body.tokens.length === 1 && (await A.text('.tkv.open')).trim() === tok, '只建了这一枚，列表里就是它');
  await A.go('/seller-shop.html#shop', `!!document.querySelector('#p-nick')`); await A.set({ '#p-nick': '南山小铺', '#p-bio': '只卖自家的货' }); await A.ev(`(async () => { const v = document.createElement('canvas'); v.width = v.height = 200; v.getContext('2d').fillRect(0, 0, 200, 200); const dt = new DataTransfer(); dt.items.add(new File([await new Promise(r => v.toBlob(r, 'image/png'))], 'a.png', { type: 'image/png' })); const f = document.querySelector('.avrow input[type=file]'); f.files = dt.files; await f.onchange(); })()`); await A.has('.toast', '已保存');
  ok(await A.ev(`document.querySelector('#p-nick').value + '|' + document.querySelector('#p-bio').value + '|' + !!document.querySelector('.avslot img')`) === '南山小铺|只卖自家的货|true', '填好的还在，头像换了'); await A.shot('s11-shop'); await A.shot('s11-shop', 375, 760); await A.click('.acctnav [data-sec=account]'); await A.has('#keylogin', '换钥后');

  step('进度条只画真走过的；余量只算还在卖的规格');
  ok((await B.ev(`(() => { const e = (...l) => l.map(k => ({ k, at: '2026-12-01T00:00:00Z' })), names = x => x ? [...x.querySelectorAll('li b')].map(b => b.textContent).join() : '', T = AM.bu, lost = s => T.track({ kind: 'all', status: s, outcome: s === 'closed' ? 'ruled' : null, steps: ['ordered', 'sent', 'lost'].map(step => ({ step, at: '2026-12-01T00:00:00Z' })) }, { orders: [], parcels: [] });
    return [names(T.ownTrack({ status: 'closed', outcome: 'released', events: e('opened', 'delivered', 'closed'), steps: [{ step: 'shipped', at: '2026-12-01T00:00:00Z' }] }, false)), names(T.ownTrack({ status: 'closed', outcome: 'released', events: e('opened', 'delivered', 'confirmed', 'closed'), steps: [] }, false)), names(lost('opened')), /请卖家/.test(lost('opened').textContent), /请卖家/.test(lost('closed').textContent)].join('|'); })()`)) === '已付款,已开案,已发货,到期放款|已付款,已开案,已发货,已确认|已下单,已寄出,已丢失|true|false', '到期结清不写已确认；跳过的步骤不画；结案后不再催退款');
  ok((await B.ev(`(() => { const p = (o, soldOut) => ({ id: o + '-1', option: o, soldOut, opened: 0, limit: { max: 5 }, listings: [{ postedAt: '2026-12-01' }] }); return AM.stockLeft({ id: 'x', options: [{ name: 'c', values: ['a', 'b'] }], parts: [p('1', false), p('2', true)] }); })()`)) === 5, '下架的规格不算进余量');

  step('英文与窄屏');
  await B.go('/en/item.html?id=' + id, `!!document.querySelector('#choose')`); await B.has('.payslot', 'Choose a variant'); await A.go('/en/sell.html?edit=' + id, `document.querySelectorAll('#drop .thumb').length === 2`); await A.has('#f-again', 'No new review'); await A.shot('e1-sell-en', 375, 760);
  for (const w of [375, 1280]) { await A.cdp('Emulation.setDeviceMetricsOverride', { width: w, height: 900, deviceScaleFactor: 1, mobile: w < 500 }); ok(await A.ev(`document.documentElement.scrollWidth <= innerWidth`), `${w} 宽不出横滚`); }
  step('两级：付款前写明双方各押多少；交付后先申请退货退款，协商不成才发起争议');
  await B.go('/item.html?id=' + id, `!!document.querySelector('#claimbox')`); await B.has('#claimbox', '双方各预付诉讼费'); await B.has('#claimbox', '裁决退款的，由卖家向你补还');
  chain.deliver(o); await B.ev(`localStorage.setItem('am.buyers', JSON.stringify([${J(BUYER)}]))`); await B.go('/orders.html', `!!document.querySelector('[data-return-ask="${o}"]')`); ok(await B.ev(`document.querySelector('[data-return-ask="${o}"]').classList.contains('primary') && !/发起争议|诉讼/.test([...document.querySelectorAll('.ocard')].find(c => c.querySelector('[data-return-ask="${o}"]')).innerText)`), '卡片上最显眼的是「申请退货退款」，没有争议二字'); await B.click(`[data-return-ask="${o}"]`);
  await B.has('.sheet', '请先验证买家地址归你所有'); await B.has('.sheet .stuck', '协商不成？ 发起争议'); await B.shot('p9-claim'); await B.shot('p9-claim', 375, 760);
  await B.click('.sheet [data-dispute]'); await B.has('.claimdoc', '申请时，钱包中需有'); await B.has('.claimdoc .suitproof', '双方须在争议提出后 20 天内交齐证据'); ok(!(await B.text('.claimdoc')).includes('逾期未提交交付'), '已交付的单不提逾期未交付'); await B.shot('p9-dispute'); await B.shot('p9-dispute', 375, 760); await B.ev(`[...document.querySelectorAll('.sheet .x')].at(-1).click()`); await sleep(400);

  step('演练站的「复制链接」：与点付款键记同一件事，回跳后单卡是买的那一种');
  await B.go('/item.html?id=' + id, `!!document.querySelector('.payslot')`); await pick('米白'); await pick('41').catch(() => {}); if (await B.ev(`!document.querySelector('.payslot a')`)) { await pick('黑色'); await pick('42'); } await B.until('付款键', `!!document.querySelector('.payslot a[href^="eravon://"]')`, 20);
  await B.ev(`(() => { localStorage.removeItem('am.paying'); AM.rehearse(); })()`); await B.until('复制链接', `!!document.querySelector('.actions .rlink')`); await B.ev(`document.querySelector('.actions .rlink').click()`); ok(/"part":"\d/.test(await B.ev(`localStorage.getItem('am.paying') || ''`)), '记下了是哪一种');

  step('复制：剪贴板不许用时写明，并把文字选中摆出来');
  await B.go('/item.html?id=' + id, `!!document.querySelector('.chainbody .mini')`); await B.ev(`(() => { navigator.clipboard.writeText = () => Promise.reject(new Error('no')); document.execCommand = () => false; document.querySelector('.chainbody .mini[aria-label]').click(); })()`); await B.has('.sheet', '复制失败'); ok((await B.ev(`getSelection().toString().length`)) > 20, '原文已选中'); await B.click('.sheet .x');
  await B.ev(`localStorage.removeItem('am.place')`);

  step('两个卖家地址：订单页默认两边都列，待开案的不随选的地址藏起来');
  const OTHER = '0x' + 'c3'.repeat(20); await A.api('PUT', '/me/sellers/' + OTHER); await A.ev(`localStorage.setItem('am.sellerKey', '"${OTHER}"')`);
  await A.go('/seller-orders.html', `!!document.querySelector('[data-every].on')`); await A.until('订单都在', `document.querySelectorAll('.sorders .lrow:not([data-rc])').length > 0 && document.querySelectorAll('[data-rc]').length > 0`, 20); await A.shot('y0-both'); await A.shot('y0-both', 375, 760);
  await A.ev(`[...document.querySelectorAll('.addrs button.addr')].find(b => b.innerText.includes('c3c3')).click()`); await A.until('只看没有订单的那个地址', `!document.querySelectorAll('.sorders .lrow:not([data-rc])').length`, 20); await A.has('#toopen', '水彩笔刷'); ok(await A.ev(`document.querySelector('.rcgroup').dataset.key === ${J(SELLER)}`), '待开案写着是哪个地址的');
  await A.api('DELETE', '/me/sellers/' + OTHER);

  step('解除绑定之后，名下没了结的单还在店铺订单页');
  await A.api('DELETE', '/me/sellers/' + SELLER); await A.go('/seller-orders.html', `!!document.querySelector('#leftkey')`); await A.has('#leftkey', '已解除绑定'); await A.until('订单还在', `document.querySelectorAll('.sorders .lrow').length > 0`); ok(!(await A.ev(`[...document.querySelectorAll('.bindrow .linkbtn')].length`)), '不再给「解除」'); await A.shot('y1-leftkey'); await A.shot('y1-leftkey', 375, 760); await A.api('PUT', '/me/sellers/' + SELLER);

  step('条款模板：像收货地址那样存几套，默认的一套自动填好，可以换选；改过的更新或另存；旧商品照原来的');
  const gone = () => A.until('窗已关', `!document.querySelector('.mask')`); const V = q => A.ev(`document.querySelector('${q}').value`), T5 = () => A.ev(`['#f-dd', '#f-cd', '#f-open', '#f-del'].map(q => document.querySelector(q).value).join('|')`), pickT = async n => { await A.ev(`(() => { const s = document.querySelector('#f-tpl'); s.value = [...s.options].find(o => o.textContent.startsWith(${J(n)})).value; s.dispatchEvent(new Event('change', { bubbles: true })); })()`); };
  await A.go('/seller-shop.html#terms', `!!document.querySelector('#templates')`); await A.has('#templates', '还没有模板'); await A.go('/sell.html', `!!document.querySelector('#fw-tpl')`); ok(await A.ev(`!document.querySelector('#fw-tpl').hidden && document.querySelector('#f-tpl').options.length === 1 && document.querySelector('#edittpl').hidden`), '一套都没有时也看得到这一栏'); ok(await A.ev(`(() => { const l = ['#fw-tpl', '#fw-from', '#fw-freight', '#f-dd', '#f-open', '#tiers', '#pubterms', '#f-del'].map(q => document.querySelector(q)); return l.every(x => x.closest('#fw-terms')) && l.every((x, i) => !i || !!(l[i - 1].compareDocumentPosition(x) & 4)); })()`), '模板、发货地、寄送、期限、退款档位、公开条款与补充说明在同一段里'); await A.click('#addtpl'); await A.set({ '#d-name': '现场添加', '#d-cdh': '16' }); await A.click('#d-save'); await A.until('当场建好就选上', `document.querySelector('#f-tpl').selectedOptions[0].textContent.startsWith('现场添加') && document.querySelector('#f-cd').value === '16'`); await gone(); await A.ev(`scrollTo(0, 0)`); await A.shot('d1-terms'); await A.shot('d1-terms', 375, 812); await A.go('/seller-shop.html#terms', `!!document.querySelector('#templates .tpl')`); await A.click('#templates [data-del]'); await A.click('#templates [data-del]'); await A.go('/seller-shop.html#terms', `!!document.querySelector('#templates') && !document.querySelector('#templates .tpl')`);
  await A.click('#addtemplate'); await A.has('.sheet', '留空的项目按网站默认值填写'); await A.click('#d-save'); await A.has('.sheet .err.on', '请填写名称'); await A.set({ '#d-name': '国内小件', '#d-cdh': '400' }); await A.click('#d-save'); await A.has('.sheet .err.on', '交付与确认 1 至 365 天');
  await A.set({ '#d-ddh': '5', '#d-cdh': '14', '#d-cdd': '3', '#d-open': '48', '#d-note': '用气泡膜包装。' }); await A.click('#d-own'); await A.shot('d2-sheet'); await A.shot('d2-sheet', 375, 812); await A.click('#d-save'); await A.has('#templates', '国内 14 天 · 数字商品 3 天'); await gone(); await A.has('#templates .tpl', '默认');
  await A.click('#addtemplate'); await A.set({ '#d-name': '国内小件' }); await A.click('#d-save'); await A.has('.sheet .err.on', '已有同名的模板'); await A.set({ '#d-name': '寄往国外', '#d-dda': '40', '#d-cda': '80', '#d-cdh': '20' }); await A.click('#d-save'); await A.until('两套', `document.querySelectorAll('#templates .tpl').length === 2`); await gone(); ok(await A.ev(`document.querySelectorAll('#templates .tag').length`) === 1, '只有一套是默认'); await A.shot('d3-shop'); await A.shot('d3-shop', 375, 812);
  await A.go('/sell.html', `!document.querySelector('#fw-tpl').hidden && document.querySelector('#f-cd').value === '14'`); ok(await T5() === '5|14|48|用气泡膜包装。', '新商品照默认的一套填好'); ok(await A.ev(`document.querySelector('#fw-keep').hidden`), '没改时不出现存模板的键');
  await A.click('input[name=how][value=digital]'); await A.until('数字商品的期限', `document.querySelector('#f-cd').value === '3' && document.querySelector('#f-dd').value === '24'`); await A.click('input[name=how][value=physical]'); await A.until('换回实物', `document.querySelector('#f-cd').value === '14' && document.querySelector('#f-dd').value === '5'`);
  await pickT('寄往国外'); ok(await T5() === '7|20||', '换选另一套，它没写的按网站默认'); await pickT('网站默认值'); ok(await T5() === '7|30||', '也可以不用模板'); await pickT('国内小件'); ok(await T5() === '5|14|48|用气泡膜包装。', '换回来');
  await A.set({ '#f-del': '这一件另写。' }); await pickT('寄往国外'); ok(await V('#f-del') === '这一件另写。', '自己写的补充说明不被换掉'); await pickT('国内小件'); await A.set({ '#f-del': '用气泡膜包装。', '#f-cd': '21' });
  await A.until('出现存模板的键', `!document.querySelector('#fw-keep').hidden`); await A.has('#updtpl', '更新模板「国内小件」'); await A.shot('d4-sell'); await A.shot('d4-sell', 375, 812); await A.click('#updtpl'); await A.until('存下后收起', `document.querySelector('#fw-keep').hidden`);
  ok(await A.ev(`(() => { const t = AM.session.account.templates.find(x => x.name === '国内小件'); return t.default && t.confirm.home === 21 && t.deliver.home === 5 && t.deliver.abroad === null && t.shipFrom === '' && !t.chains.length; })()`), '只改了那一项，与网站默认相同的不存');
  await A.set({ '#f-dd': '9' }); await A.click('#savetpl'); await A.has('.sheet', '添加模板'); ok(await V('#d-ddh') === '9' && await V('#d-cdh') === '21', '另存时带上这一页的内容'); await A.set({ '#d-name': '大件' }); await A.click('#d-save'); await A.until('选中新的一套', `document.querySelector('#f-tpl').selectedOptions[0].textContent === '大件' && document.querySelector('#fw-keep').hidden`); await gone();
  await A.click('#edittpl'); await A.has('.sheet', '大件'); await A.set({ '#d-ddh': '11' }); await A.click('#d-save'); await A.until('改了模板，这一页跟着换', `document.querySelector('#f-dd').value === '11'`); await gone();
  await A.go('/sell.html?edit=' + id2, `document.querySelectorAll('#drop .thumb').length > 0 && !document.querySelector('#fw-tpl').hidden`); const orig = await T5(); ok(await V('#f-tpl') === '' && !orig.includes('气泡膜'), '修改旧商品先照原商品'); await pickT('国内小件'); ok((await V('#f-cd')) === '21' && (await V('#f-del')) === '用气泡膜包装。', '换选模板才照模板'); await pickT('照原商品'); ok(await T5() === orig, '能换回原商品的');
  await A.go('/seller-shop.html#terms', `document.querySelectorAll('#templates .tpl').length === 3`); await A.ev(`[...document.querySelectorAll('#templates .tpl')].find(t => t.innerText.includes('寄往国外')).querySelector('[data-def]').click()`); await A.until('改设默认', `document.querySelector('#templates .tpl header').innerText.includes('寄往国外')`);
  for (const l of ['en', 'es', 'ar', 'fr', 'id']) { await A.go('/' + l + '/seller-shop.html#terms', `!!document.querySelector('#templates .tpl')`); await A.shot('d6-' + l); await A.shot('d6-' + l, 375, 812); await A.click('#templates [data-edit]'); await A.until('窗', `!!document.querySelector('#dfform')`); await A.shot('d5-' + l, 375, 812); }
  await A.go('/seller-shop.html#terms', `document.querySelectorAll('#templates .tpl').length === 3`); for (const n of [2, 1, 0]) { await A.click('#templates [data-del]'); await A.has('#templates [data-del]', '再点一次删除'); await A.click('#templates [data-del]'); await A.until('删掉一套', `document.querySelectorAll('#templates .tpl').length === ${n}`); if (n) ok(await A.ev(`document.querySelectorAll('#templates .tag').length`) === 1, '余下的仍有一套默认'); }
  await A.go('/sell.html', `!!document.querySelector('#fw-tpl')`); ok(await T5() === '7|30||' && (await V('#f-tpl')) === 'site', '都删掉后回到网站默认');

  step('换钥：在 Eravon 里换过之后，用新地址签一次，店铺由新地址接续，旧地址留在记录里');
  await A.api('PUT', '/me/sellers/' + SELLER); await A.go('/seller-shop.html#account', `!!document.querySelector('#mykeys [data-key]')`); await sleep(600); ok(!(await A.ev(`!!document.querySelector('[data-replace]')`)), '没换过钥时不出现「换到新地址」');
  const nk = await A.ev(`(async () => { const k = await AMKeys.generate(); localStorage.setItem('t.nk', k.priv); return k.address; })()`); chain.succeed(SELLER, nk);
  await A.go('/seller-shop.html#account', `!!document.querySelector('[data-replace]')`); await A.has('#mykeys', '已在 Eravon 中换钥'); await A.shot('k1-keys'); await A.shot('k1-keys', 375, 812);
  await A.click('[data-replace]'); await A.until('签名的窗', `!!document.querySelector('#prove')`); await A.has('.sheet', '换到新的卖家地址'); await A.shot('k2-sheet'); await A.shot('k2-sheet', 375, 812);
  const pl = new URLSearchParams((await A.ev(`document.querySelector('#prove-go').href`)).split('?')[1]), pb = Buffer.from(pl.get('back'), 'base64url').toString(); ok(pl.get('a') === nk, '请新地址签名');
  const psaid = `eravon.address/1\nsite:${new URL(SITE).hostname}\naccount:${pl.get('u')}\naddress:${nk}\nnonce:${pl.get('n')}\nexpires:${pl.get('x')}\nback:${createHash('sha256').update(pb).digest('hex')}`;
  const psig = await A.ev(`AMKeys.signPersonal(localStorage.getItem('t.nk'), ${J(psaid)})`);
  await A.go(pb.replace(SITE, '') + '&eravon_proof=' + psig, `document.querySelector('#proven h1')?.textContent === '已换到新地址'`); await A.shot('k3-back'); await A.click('#proven .btn.primary');
  await A.until('更换记录', `!!document.querySelector('#lineage .crow')`); ok(!(await A.text('#mykeys .cbox')).includes(SELLER.slice(-4)), '旧地址不再是卖家地址'); await A.shot('k4-done'); await A.shot('k4-done', 375, 812);
  await chain.publish(l4[0].doc.drafts[0], { seller: nk }); await pass(`${nk.slice(2, 18)}-${id2.slice(17)}`); await B.until('新地址的店', `fetch('/data/profiles.json', { cache: 'no-store' }).then(r => r.json()).then(p => Object.values(p.accounts).some(a => (a.lineage || []).length))`, 25);
  await B.go('/shop.html?s=' + nk + '#chain', `!!document.querySelector('#lineage .crow')`); await B.has('#lineage', '地址更换记录'); await B.shot('k5-shop'); await B.shot('k5-shop', 375, 812);
  await B.go('/ar/shop.html?s=' + nk + '#chain', `!!document.querySelector('#lineage .crow')`); await B.shot('k6-shop-ar');

  ok(!A.errs.length && !B.errs.length, '页面没有报错 ' + [...A.errs, ...B.errs].join('\n')); code = 0; console.log('全检通过');
} catch (e) { console.error(String(e && e.stack || e)); } finally { kill(); env.stop(); process.exit(code); }
