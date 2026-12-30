#!/usr/bin/env node
// 验收：求购。买家写求购、做字卡、过审核；卖家浏览、筛选、报价、发商品、问一句；买家比价、选一家；
// 那一家生成商品包、上链，买家看到付款键。全从界面走，环境由 tools/buying-env.mjs 起，不联网。
//
//   node tools/e2e-wants-ui.mjs [--bin <akhuzan-market>] [--shots <存截图的目录>]
import { join } from 'node:path';
import { start, REPO, SELLER } from './buying-env.mjs';
import { browser, step, ok } from './ui-tab.mjs';

const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const J = JSON.stringify;
const env = await start({ port: 20000 + process.pid % 20000 * 2, bin: arg('--bin', join(REPO, 'target/debug/akhuzan-market')) }), SITE = env.site;
const { tab, kill, rough } = browser(SITE, arg('--shots'));
const pass = title => { const l = env.cli('review', 'export').trim().split('\n').filter(Boolean).map(x => JSON.parse(x)), w = l.find(x => x.title === title); ok(w && w.kind === 'want' && w.status === 'pending', '在同一份审核清单里：' + title); env.cli('review', 'pass', w.key); };
/* 放一张照片：页面里现画的 */
const addPic = (t, c) => t.ev(`(async () => { const v = document.createElement('canvas'); v.width = 600; v.height = 800; const x = v.getContext('2d'); x.fillStyle = ${J(c)}; x.fillRect(0, 0, 600, 800); x.fillStyle = '#fff9'; x.fillRect(150, 300, 300, 200); const d = new DataTransfer(); d.items.add(new File([await new Promise(r => v.toBlob(r, 'image/png'))], 'p.png', { type: 'image/png' })); const f = document.querySelector('.wpics input[type=file]'); f.files = d.files; f.onchange(); })()`);
const post = async (t, w) => { const r = await t.api('POST', '/wants', w); ok(r.status === 200, '发布了：' + w.title); };
let code = 1;
try {
  const B = await tab(), A = await tab(), C = await tab();
  for (const t of [A, B, C]) { const s = t.shot; t.shot = async (...a) => { await t.ev('scrollTo(0, 0)'); return s(...a); }; }
  const phone = async (t, h = 812) => t.cdp('Emulation.setDeviceMetricsOverride', { width: 375, height: h, deviceScaleFactor: 1, mobile: true }), wide = t => t.cdp('Emulation.setDeviceMetricsOverride', { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false });
  await B.signUp({ buyerNickname: '海边的人' }); const seller = await A.signUp({ nickname: '南山杂货' }); await C.signUp({ nickname: '北岸陶舍', terms: false });

  step('买家发布：没填的逐条说，贴分享文字取出链接，做一张字卡');
  await B.go('/want-new.html?q=' + encodeURIComponent('武夷岩茶 老枞水仙'), `!!document.querySelector('#w-go')`);
  ok(await B.ev(`document.querySelector('#w-title').value === '武夷岩茶 老枞水仙'`), '搜的词已填好'); await B.click('#w-go'); await B.has('#wantnew', '请选择国家或地区。'); await B.has('#wantnew', '请填写预算');
  await B.shot('n1-form'); await B.shot('n1-form', 375, 1200); await wide(B);
  await B.pick('#w-place', 'JP'); await B.set({ '#w-budget': '90', '#w-note': '要今年的新茶，半斤以上。不要拼配。' });
  await B.set({ '#w-link': '没有链接的一段话' }); await B.click('#w-addlink'); await B.has('#wantnew', '没有找到链接。'); await B.set({ '#w-link': '【淘宝】武夷岩茶 https://item.taobao.com/item.htm?id=5566 点开看看' }); await B.click('#w-addlink'); await B.has('.wlinks.edit', 'item.taobao.com');
  await B.click('.wmore summary'); await B.set({ '#w-qty': '2', '#w-within': '15' }); await B.press('#w-cond button', '只要全新'); await B.press('#w-match button', '类似的也行'); await B.click('.wproofs input[value=waybill]');
  await B.click('#w-card'); await B.until('字卡窗', `document.querySelectorAll('.cstyle canvas').length === 12`);
  ok((await B.ev(`[...document.querySelectorAll('.cem.on')].map(x => x.dataset.e).join('')`)).startsWith('🍵'), '从字里认出了茶'); const same = await B.ev(`document.querySelectorAll('.cstyle canvas')[0].toDataURL().length`);
  await B.set({ '#c-big': '给我家猫画一张油画肖像' }); await B.until('认出猫', `[...document.querySelectorAll('.cem')].slice(0, 4).some(x => x.dataset.e === '🐈')`); await B.set({ '#c-big': '武夷岩茶', '#c-small': '老枞水仙，半斤\n要今年的新茶' }); await B.until('重画', `document.querySelectorAll('.cstyle canvas')[0].toDataURL().length !== ${same}`);
  await B.click('.cem:not(.on):not(.more)'); ok(await B.ev(`document.querySelectorAll('.cem.on').length === 4`), '点一下就多选一个'); const last = await B.ev(`[...document.querySelectorAll('.cem.on')].pop().dataset.e`);
  await B.ev(`(async () => { const b = [...document.querySelectorAll('.cem.on')].pop(); b.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true })); await new Promise(r => setTimeout(r, 600)); })()`); ok(await B.ev(`document.querySelector('.cem.on').dataset.e === ${J(last)}`), '长按的到了第一位');
  await B.ev(`new Promise(r => setTimeout(r, 300))`); await B.shot('c1-pick', 1280, 1500); await B.shot('c1-pick', 375, 2400); await wide(B);
  await B.click('.cem.more'); await B.until('全表', `!!document.querySelector('#c-find')`); await B.set({ '#c-find': 'teapot' }); await B.until('按词找到', `document.querySelectorAll('.cems.all .cem').length >= 1 && document.querySelector('.cems.all .cem').dataset.e === '🫖'`); await B.set({ '#c-find': '🦄' }); await B.until('直接输入的也收', `[...document.querySelectorAll('.cems.all .cem')].some(x => x.dataset.e === '🦄')`); await B.ev(`[...document.querySelectorAll('.mask')].pop().querySelector('.x').click()`); await B.until('关了一层', `document.querySelectorAll('.mask').length === 1`);
  await B.click('.cstyle[data-style=tile]'); await B.until('细调', `!!document.querySelector('#c-use')`); await B.shot('c2-tune'); await B.shot('c2-tune', 375, 812); await wide(B);
  const px = () => B.ev(`document.querySelector('.cstage canvas').toDataURL().length`), was = await px(); await B.press('#c-tile button', '纯色'); ok(await px() !== was, '底纹真的换了'); await B.press('#c-tile button', '图案满铺'); await B.ev(`document.querySelectorAll('#c-pal button')[2].click()`); await B.press('#c-align button', '靠边'); await B.press('#c-size button', '中');
  await B.click('#c-use'); await B.until('放进来了', `document.querySelectorAll('.wpics .thumb').length === 1`); await addPic(B, '#3b6f8f'); await B.until('照片也在', `document.querySelectorAll('.wpics .thumb').length === 2`);
  await B.shot('n2-filled', 1280, 1500); await B.click('#w-go'); await B.until('到了我的求购', `location.pathname.endsWith('/my-wants.html') && !!document.querySelector('.wrow.big')`); await B.has('#mywants', '审核中'); const id = await B.ev(`/w=([\\w-]+)/.exec(location.hash)[1]`);
  ok((await A.ev(`fetch('/api/wants').then(r => r.json()).then(d => d.wants.length)`)) === 0, '没过审核时谁也看不到'); pass('武夷岩茶 老枞水仙');

  step('卖家浏览：不写是谁，筛选、搜索、收藏');
  await post(B, { title: '手工陶瓷花瓶', country: 'US', budget: '60' }); pass('手工陶瓷花瓶'); await post(B, { title: '品牌标志设计', digital: true, budget: '' }); pass('品牌标志设计');
  await A.go('/seller.html', `document.querySelectorAll('.card.want').length === 3`); ok(await A.ev(`document.querySelector('.top .nav.left a').textContent.trim() === '求购'`), '顶栏第一格是求购'); await A.has('#wants', '请卖家报价'); await A.has('.card.want[data-want="' + id + '"]', '日本'); ok(!(await A.text('#wants')).includes('寄往') && !(await A.text('#wants')).includes('海边的人'), '只写地方，不写是谁');
  await A.shot('b1-board'); await A.shot('b1-board', 375, 1200); await A.shot('b1-board', 375, 812); await wide(A);
  ok(await A.ev(`[...document.querySelectorAll('.wone button')].map(b => b.textContent.trim()).join() === '推荐,最新,筛选' && document.querySelector('#w-filter').hidden && !document.querySelector('#wants .chips')`), '只有一行：推荐、最新、筛选'); await A.click('#w-fbtn'); await A.shot('b2-filter', 375, 812); await A.shot('b2-filter'); await wide(A); await A.set({ '#w-q': '花瓶' }); await A.until('按字搜到', `document.querySelectorAll('.card.want').length === 1`); await A.set({ '#w-q': '' }); await A.set({ '#w-to': 'JP' }); await A.until('按地方筛', `document.querySelectorAll('.card.want').length === 2 || document.querySelectorAll('.card.want').length === 1`); await A.set({ '#w-to': '' }); await A.set({ '#w-kind': 'digital' }); await A.until('只看数字', `document.querySelectorAll('.card.want').length === 1`); await A.set({ '#w-kind': '' });
  { const n = () => A.ev(`document.querySelectorAll('.card.want').length`), was = await n(); if (await A.ev(`document.querySelector('#w-filter').hidden`)) await A.click('#w-fbtn');
    ok(await A.ev(`[...document.querySelectorAll('select')].every(x => !x.checkVisibility())`), '没有系统选项框'); await A.click('[data-for=w-kind]'); await A.click('.opt1[data-v=digital]'); ok(await n() < was, '自己的单子：选了就生效'); await A.click('[data-for=w-kind]'); await A.click('.opt1[data-v=""]');
    await A.pick('#w-to', 'JP'); ok(await A.ev(`document.querySelectorAll('.card.want').length > 0 && location.search.includes('to=JP')`), '国家走国家选择器'); await A.click('#w-to + .px'); ok(await n() === was, '取消后都回来'); await A.click('#w-fbtn'); }
  await B.go('/me.html', `!!document.querySelector('.mine3')`); await phone(B); ok(await B.ev(`[...document.querySelectorAll('.mine3 .row')].filter(x => x.checkVisibility()).length === 4`), '手机上「我的」：求购、收藏、足迹、关注都在'); await wide(B);
  { const C2 = A; await phone(C2); await C2.ev(`AM.gd.templateSheet(null, () => {})`); await C2.ev(`document.querySelectorAll('.sheet details').forEach(d => { d.open = true; }); document.querySelector('.sheet input').value = '试一下'; document.querySelector('.sheet [data-for=d-kind]').click()`);
    ok(await C2.ev(`[...document.querySelectorAll('.sheet')].filter(x => getComputedStyle(x).visibility !== 'hidden').length === 1`), '两张弹层只露前面那张'); await C2.click('.optsheet .opt1'); await C2.until('选项单收起', `document.querySelectorAll('.sheet').length === 1`); ok(await C2.ev(`document.querySelector('.sheet input').value === '试一下' && !document.querySelector('.mask.under')`), '后面那张回来，填着的还在'); await C2.click('.sheet header .x'); await C2.until('都关了', `!document.querySelector('.sheet')`); await wide(C2); }
  await A.click(`.card.want[data-want="${id}"] .fav`); await A.until('收藏了', `document.querySelector('.card.want[data-want="${id}"] .fav').classList.contains('on')`); await A.go('/seller-shop.html', `!!document.querySelector('.acctnav')`); await A.has('.acctnav', '收藏的求购'); await A.go('/seller.html?v=saved', `document.querySelectorAll('.card.want').length === 1`); await A.has('#wants', '收藏的求购');

  step('报价之前：先有卖家地址，再有退货条例');
  await C.go('/want.html?id=' + id, `!!document.querySelector('.wgate')`); await C.has('.wgate', '绑定店铺的 Eravon 地址后才能报价。'); await A.api('PUT', '/me/sellers/' + SELLER); const other = '0x' + '77'.repeat(20); await C.api('PUT', '/me/sellers/' + other);
  await C.go('/want.html?id=' + id, `!!document.querySelector('.wgate')`); await C.has('.wgate', '设置退货条例后才能报价。'); await C.shot('w0-gate', 375, 900); await wide(C); await C.api('PUT', '/me/terms', { terms: { give: 3, send: 7, check: 3, days: 0, freight: 'buyer', fault: 'seller' } });

  step('报价：只有买家看得到');
  await A.go('/want.html?id=' + id, `!!document.querySelector('[data-act=bid]')`); await A.has('.wmain', '类似的也行'); await A.has('.wmain', '付款后 15 天内'); await A.has('.wlinks', '淘宝'); await A.shot('w1-want'); await A.shot('w1-want', 375, 1500); await A.shot('w1-want', 375, 812); await wide(A);
  await A.click('[data-act=bid]'); await A.until('报价窗', `!!document.querySelector('#bidform')`); await A.click('#b-go'); await A.has('.sheet .err.on', '请填写价格'); await A.set({ '#b-price': '80', '#b-freight': '15' }); await A.has('#b-over', '高于预算 90 USDC'); await A.click('#b-go'); await A.has('.sheet .err.on', '1 到 365'); await A.set({ '#b-days': '12', '#b-note': '今年春茶，半斤两罐。' }); await A.shot('w2-bid', 375, 812); await wide(A);
  await A.click('#b-go'); await A.until('到了会话', `location.pathname.endsWith('/seller-messages.html') && !!document.querySelector('.wbid')`); await A.has('.chead', '买家 …'); ok(!(await A.text('.msgs')).includes('海边的人') && !(await A.text('.msgs')).includes('0x'), '下单之前，卖家只看到地址末四位'); await A.has('.wbid .rfoot', '等买家选');
  await A.set({ '.composer textarea': '要礼盒装吗？' }); await A.press('.composer button', S('发送')); await A.until('发出一条', `document.querySelectorAll('.msg .b').length === 1`); await A.set({ '.composer textarea': '在吗' }); await A.press('.composer button', S('发送')); await A.until('第二条发不出', `[...document.querySelectorAll('.toast, [role=status]')].some(x => x.textContent.includes('买家回复后才能继续发')) || document.body.innerText.includes('买家回复后才能继续发')`); await A.shot('m1-seller', 375, 812); await wide(A);
  await C.go('/want.html?id=' + id, `!!document.querySelector('[data-act=bid]')`); await C.has('.wside', '1 家已报价'); ok(!(await C.text('#want')).includes('95'), '别家看不到价'); await C.click('[data-act=bid]'); await C.set({ '#b-price': '70', '#b-freight': '18', '#b-days': '20' }); await C.click('#b-go'); await C.until('也报了', `!!document.querySelector('.wbid')`);

  step('买家比价、回话、选一家');
  await B.go('/my-wants.html', `document.querySelectorAll('.wrow').length === 3`); await B.has('#mywants', '2 家报价'); await B.shot('y1-mine', 375, 812); await B.shot('y1-mine'); await B.click(`.wrow[data-want="${id}"]`); await B.until('两家', `document.querySelectorAll('.woffer').length === 2`);
  ok(await B.ev(`document.querySelector('.woffer .tot b').textContent.startsWith('88')`), '便宜的在前'); await B.press('.sechead button', '到货'); await B.until('按到货排', `document.querySelector('.woffer .tot b').textContent.startsWith('95')`); await B.shot('y2-offers', 375, 1200); await B.shot('y2-offers'); await wide(B);
  await B.go('/messages.html', `document.querySelectorAll('.crow2').length >= 2`); await B.ev(`[...document.querySelectorAll('.crow2')].find(x => x.textContent.includes('南山杂货')).click()`); await B.until('看到卡片', `!!document.querySelector('.wbid')`); await B.has('.msgs', '要礼盒装吗？'); await B.set({ '.composer textarea': '不用，散装就行。' }); await B.press('.composer button', S('发送')); await B.until('回了', `document.querySelectorAll('.msg.mine .b').length === 1`);
  await A.go('/seller-messages.html', `!!document.querySelector('.crow2')`); await A.has('.clist', '买家 …'); ok(!(await A.text('body')).includes('海边的人'), '选中了也还没下单：不给名字');
  { const form = async () => { await C.go('/want.html?id=' + id, `!!document.querySelector('[data-act=bid]')`); await C.click('[data-act=bid]'); await C.until('报价窗', `!!document.querySelector('#b-valid')`); };
    await form(); ok(await C.ev(`document.querySelector('#b-valid').value === '7'`), '有效期带出上次的 7 天'); await C.set({ '#b-valid': '4' }); await C.click('#b-go'); await C.until('改好了', `location.pathname.endsWith('/seller-messages.html')`);
    await form(); ok(await C.ev(`document.querySelector('#b-valid').value === '4' && document.querySelector('#b-price').value === '70'`), '再改时带出 4 天，不拨回 7 天'); await C.click('.sheet header .x'); }
  await B.click('.wbid .rfoot a'); await B.until('回到报价', `document.querySelectorAll('.woffer').length === 2`); await B.has('.woffers', '已改价'); await B.ev(`[...document.querySelectorAll('.woffer')].find(x => x.textContent.includes('南山杂货')).querySelector('[data-pick]').click()`); await B.until('确认', `!!document.querySelector('#pick-go')`); await B.has('.sheet', '95 USDC'); await B.shot('y3-pick', 375, 812); await wide(B); await B.click('#pick-go'); await B.until('到会话', `location.pathname.endsWith('/messages.html') && !!document.querySelector('.wbid')`); await B.has('.wbid .rfoot', '你选了这份报价');
  ok((await A.ev(`fetch('/api/wants').then(r => r.json()).then(d => d.wants.length)`)) === 2, '求购撤下了');

  step('选中的那一家发布，买家看到付款键');
  await C.go('/seller.html?v=mine', `!!document.querySelector('.card.want')`); await C.has('.wtag', '已结束');
  await A.click('.crow2'); await A.until('发布键', `!!document.querySelector('#bid-publish')`); await A.shot('m2-picked', 375, 812); await wide(A); await A.click('#bid-publish'); await A.until('发布窗', `!!document.querySelector('#bp-go')`); await A.click('#bp-go'); await A.has('.sheet .err.on', '请选择分类'); await A.set({ '#bp-cat': 'food/tea' }); await A.click('#bp-from'); await A.click('.pickrow[data-v=CN-FJ]'); await A.shot('m3-publish', 375, 812); await wide(A);
  await A.click('#bp-go'); await A.until('两种交法', `!!document.querySelector('#ho-zip') && !!document.querySelector('#ho-ai')`); await A.shot('m3b-hand', 375, 812); await wide(A); const [pack] = await A.packs(1, '#ho-zip'), d = pack.doc.drafts[0]; ok(d.name === '武夷岩茶 老枞水仙 × 2' && d.price === '95' && /quote [0-9a-f]{20}/.test(d.description) && d.description.includes('serves JP') && d.description.includes('postage 15'), '商品包就是那张报价'); await A.until('盯着链上', `!!document.querySelector('.pubwatch')`);
  const live = env.chain.publish(d); await B.until('付款键', `!!document.querySelector('.quote .acts .btn.primary')`, 25); await B.has('.quote', '选中时的价格'); await B.has('.quote', '与约定一致'); await B.shot('m4-pay', 375, 1200); await wide(B); await A.has('.wbid .rfoot', '已发布', 20); await A.has('.pubwatch', '买家可在会话里付款', 20);
  env.chain.open(live); await B.go('/my-wants.html#w=' + id, `!!document.querySelector('.woffer')`); await B.until('写已付款', `document.querySelector('.woffer').textContent.includes('已付款')`, 25); ok(await B.ev(`!document.querySelector('.woffer').textContent.includes('可以付款') && !document.querySelector('[data-pick]')`), '付了款就不再写「可以付款」，也不再给选'); await B.shot('y4-paid', 375, 812); await wide(B); await A.go('/seller.html?v=mine', `!!document.querySelector('.wtag')`); await A.has('.wtag', '已付款');
  ok(!(await A.ev(`fetch('/data/catalog.json').then(r => r.text())`)).includes('老枞'), '不进商品目录');

  step('发现成的商品，问一句，修改与重新公开');
  const vase = (await B.ev(`fetch('/api/wants').then(r => r.json()).then(d => d.wants.find(w => w.title === '手工陶瓷花瓶').id)`)); await C.go('/want.html?id=' + vase, `!!document.querySelector('[data-act=ask]')`); await C.click('[data-act=ask]'); await C.set({ '#a-text': '高多少合适？' }); await C.click('#a-go'); await C.until('问了', `location.pathname.endsWith('/seller-messages.html')`); await C.has('.msgs', '高多少合适？');
  await C.go('/want.html?id=' + vase, `!!document.querySelector('[data-act=item]')`); await C.click('[data-act=item]'); await C.has('.sheet', '没有能寄到那里的在售商品');
  await B.go('/my-wants.html#w=' + vase, `!!document.querySelector('.wrow.big')`); await B.press('.wacts2 .btn', '修改'); await B.until('表单', `!!document.querySelector('#w-title') && document.querySelector('#w-title').value === '手工陶瓷花瓶'`); await B.set({ '#w-budget': '75' }); await B.click('#w-go'); await B.until('回来了', `location.pathname.endsWith('/my-wants.html') && !!document.querySelector('.wrow.big')`); await B.has('#mywants', '已公开'); await B.has('#mywants', '75 USDC');
  await B.press('.wacts2 .btn', '撤下'); await B.has('#mywants', '已撤下'); await B.press('.wacts2 .btn', '重新公开'); await B.has('#mywants', '已公开');

  step('入口：首页、代购页、搜不到、我的；旧地址');
  await B.go('/', `!!document.querySelector('.wentry')`); await B.shot('e1-home', 375, 812); await wide(B); await B.go('/agents.html', `!!document.querySelector('.wentry')`); await B.go('/list.html?q=' + encodeURIComponent('古琴'), `!!document.querySelector('#want-it')`); await B.has('#want-it', '求购「古琴」'); await B.shot('e2-none', 375, 812); await wide(B); await B.click('#want-it'); await B.until('词带过去了', `!!document.querySelector('#w-title') && document.querySelector('#w-title').value === '古琴'`);
  await B.go('/me.html', `document.body.innerText.includes('我的求购')`); await phone(A, 760); await A.go('/seller-shop.html', `!!document.querySelector('#my-items')`); await A.shot('e3-me', 375, 760); await phone(A, 760); await A.click('#my-items'); await A.until('我的商品', `location.pathname.endsWith('/seller-items.html') && document.querySelector('h1') && document.querySelector('h1').textContent === '我的商品'`); await A.shot('e4-items', 375, 760); await A.go('/seller.html?k=' + SELLER, `location.pathname.endsWith('/seller-items.html')`);

  step('六种语言与从右到左'); await wide(A);
  for (const g of ['en', 'es', 'ar', 'fr', 'id']) { await A.go(`/${g}/seller.html`, `document.querySelectorAll('.card.want').length === 2`); await A.shot('l1-' + g, 375, 812); await A.go(`/${g}/want.html?id=${vase}`, `!!document.querySelector('.wmain')`); await A.shot('l2-' + g, 375, 1300); await B.go(`/${g}/want-new.html?q=tea`, `!!document.querySelector('#w-go')`); await B.click('.wmore summary'); await B.shot('l3-' + g, 375, 1500); await B.click('#w-card'); await B.until('字卡', `document.querySelectorAll('.cstyle').length === 12`); await B.shot('l4-' + g, 375, 1300); await B.go(`/${g}/my-wants.html#w=${id}`, `!!document.querySelector('.woffer')`); await B.shot('l5-' + g, 375, 1200); }
  for (const t of [A, B, C]) ok(!t.errs.length, '页面没有报错 ' + t.errs.join(' ')); ok(!rough.length, '排版 ' + rough.join('；')); code = 0; console.log('全部通过');
} catch (e) { console.error(e); } finally { kill(); env.stop(); process.exit(code); }
function S(x) { return x; }
