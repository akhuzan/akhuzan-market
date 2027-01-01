#!/usr/bin/env node
// 验收：任何国家的人拿着稳定币从中国买东西，走到付款为止。环境同 tools/e2e-buying-ui.mjs（本机模拟链加一台临时服务器），不联网。
//
//   node tools/e2e-world-ui.mjs [--bin <akhuzan-market>] [--shots <存截图的目录>]
//
// 首页选国家 → 没有代购时登记等候 → 代购加上这个国家，等的人清掉 → 只列能寄到的代购，写每千克运费与时效
// 没有链接的请求（文字或图片）→ 到手总价 → 代购填上找到的来源链接报价 → 买家付款
// 安卓：没装 Eravon 时点付款出安装说明，装好回来同一枚键接着付；六种语言各页打得开、排得对
import { writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { start, REPO, SELLER } from './buying-env.mjs';
import { browser, step, ok } from './ui-tab.mjs';
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const SHOTS = arg('--shots'), J = JSON.stringify, sleep = ms => new Promise(r => setTimeout(r, ms));
const env = await start({ port: 20000 + process.pid % 20000 * 2, bin: arg('--bin', join(REPO, 'target/debug/akhuzan-market')) }), { tab, kill } = browser(env.site, SHOTS);
let code = 1;
/* 模拟链上没有人民币的价源：给页面读到的实时读数里补上一条 */
const RATE = `(() => { const f = window.fetch; window.fetch = async (u, o) => { const r = await f(u, o); if (!String(u).includes('api/chains/live')) return r; const j = await r.json(); j.chains.push({ chain: 1, cnyUsd: '0.15000000' }); return new Response(JSON.stringify(j), { status: 200, headers: { 'content-type': 'application/json' } }); }; })()`;
try {
  const A = await tab(), B = await tab();
  const agent = await A.signUp({ nickname: '木棉代购' }); await B.signUp({ buyerNickname: 'María' }); await A.api('PUT', '/me/sellers/' + SELLER);
  await B.cdp('Page.addScriptToEvaluateOnNewDocument', { source: RATE });
  const declare = async to => { await A.api('PUT', '/me/agent', { platforms: ['jd', 'taobao'], fee: { bps: 800, min: '20' }, proofs: ['waybill'], home: true, ship: { to, channels: ['line'], merge: true, storage: 30 } }); env.cli('agent', 'pass', (await A.api('GET', '/me')).body.agent.key); };
  const listed = f => A.until('名单更新', `fetch('/data/agents.json', { cache: 'no-store' }).then(r => r.json()).then(j => { const a = j.agents[0]; return !!a && (${f}); })`);
  await declare(['JP']); await listed(`a.ship.to.includes('JP')`);

  step('首页：选国家。委内瑞拉还没有代购，登记等候');
  await B.go('/', `document.querySelectorAll('#whereto .ptile').length === 8`); await B.has('#whereto [data-cc=JP]', '1 位代购');
  await B.pick('#allplaces', 'VE').catch(() => { }); await B.until('名单页', `location.search === '?to=VE' && !!document.querySelector('.wantbox #pl-want')`); await B.has('.wantbox', '暂无代购寄往委内瑞拉');
  await B.click('#pl-want'); await B.has('.wantbox', '已登记'); await B.has('.wantbox', '1 人在等');

  step('取消选择：按钮旁的叉、选择器里的「取消选择」；回到首页自动清掉');
  const chosen = () => B.ev(`document.getElementById('ag-to').dataset.v + '|' + JSON.parse(localStorage.getItem('am.place') || '""') + '|' + location.search`);
  await B.click('.pbox .px'); await B.until('回到全部代购', `!!document.querySelector('#agentspage .ag')`); ok((await chosen()) === '|*|', '点叉：回到全部代购，网址里也没有了'); ok(await B.ev(`document.querySelector('.pbox .px').hidden && document.querySelector('.wregs .on').dataset.r === 'all'`), '叉收起，地图回到全球');
  await B.pick('#ag-to', 'JP'); ok((await chosen()) === 'JP|JP|?to=JP', '再选日本'); await B.click('#ag-to'); await B.has('.ppick', '已选 日本'); await B.click('#pl-clear'); await B.until('清掉', `document.getElementById('ag-to').dataset.v === ''`); await B.pick('#ag-to', 'JP');
  await B.go('/', `document.querySelectorAll('#whereto .ptile').length === 8`); ok(await B.ev(`document.querySelector('#whereto .ptile.on').dataset.cc === 'VE' && !localStorage.getItem('am.place')`), '回到首页：恢复成所在地，临时看的日本清掉了');
  await B.has('#agentsec h2', '寄往委内瑞拉'); await B.has('#agentsec', '暂无代购寄往委内瑞拉'); ok(true, '首页下面的代购也按所选的国家');
  await B.go('/fr/', `!!document.querySelector('#agentsec .wantbox')`); ok(await B.ev(`document.querySelector('#whereto .ptile.on').dataset.cc === 'VE' && document.querySelector('#whereto .ptile').dataset.cc === 'VE'`), '换一种语言，选的国家不变，排在第一个');
  await B.api('PUT', '/me/records', { place: 'CN' }); await B.go('/es/', `document.querySelector('#whereto .ptile.on') && document.querySelector('#whereto .ptile.on').dataset.cc === 'CN'`); ok(true, '选的是中国境内，别的语言也照样列出'); await B.api('PUT', '/me/records', { place: 'VE' }); await B.go('/', `document.querySelector('#whereto .ptile.on') && document.querySelector('#whereto .ptile.on').dataset.cc === 'VE'`);
  await B.go('/agents.html', `!!document.querySelector('.wantbox')`); ok((await chosen()) === 'VE||', '再进名单页按所在地筛'); ok((await B.api('GET', '/me/records')).body.place === 'VE', '第一次选的国家存进了账号');

  step('所在地：页头那枚旗与「我的 › 资料」都能改；换台设备登录也认得');
  await B.click('.placesw'); await B.has('.sheet header', '所在国家或地区'); await B.click('.ppick [data-cc=JP]'); await B.until('换成日本', `document.querySelector('.placesw') && document.querySelector('.placesw').dataset.v === 'JP' && !!document.querySelector('#agentspage .ag')`);
  await B.go('/me.html#account', `!!document.querySelector('#rg-now')`); await B.has('#rg-now', '日本'); await B.shot('w1-me', 1280); await B.ev(`localStorage.removeItem('am.region')`); await B.go('/list.html', `!!document.querySelector('.lhead h1')`); await B.until('从账号读回', `localStorage.getItem('am.region') === '"JP"'`);
  await B.api('PUT', '/me/records', { place: 'VE' }); await B.go('/list.html', `localStorage.getItem('am.region') === '"VE"'`);

  step('代购：选国家时看得到有几位买家在等；加上委内瑞拉，写运价');
  await A.go('/seller-agent.html', `!!document.querySelector('#ag-dests .adddest')`); await A.click('#ag-dests .adddest'); await A.set({ '#pl-q': '委内' }); await A.has('.ppick [data-cc=VE]', '1 位买家在等'); await A.set({ '#pl-q': '' }); await A.click('.pregs [data-r=af]'); await A.click('#pl-all'); await A.has('.pregs [data-r=af]', '非洲 58'); await A.click('.ppick [data-cc=EG]'); await A.has('.pregs [data-r=af]', '57'); await A.click('.pregs [data-r=la]'); await A.click('#pl-all'); await A.shot('w1-dests', 1280); await A.shot('w1-dests', 375, 760); await A.click('.sheet footer .btn.primary'); await A.until('收起', `!document.querySelector('.ppick')`);
  await A.has('#ag-dests', '拉丁美洲全部'); await A.has('#ag-dests', '非洲 57 地'); await A.has('#ag-dests', '日本'); await A.shot('w1-declare', 1280); await A.ev(`[...document.querySelectorAll('#ag-dests .gchip')].find(x => x.textContent.includes('非洲')).lastElementChild.click()`); ok(!(await A.text('#ag-dests')).includes('非洲'), '按大洲整个选上，去掉一国，再整洲去掉');
  { const names = () => A.ev(`[...document.querySelectorAll('#ag-dests .gchip')].map(x => x.innerText.trim())`), all = async r => { await A.click('#ag-dests .adddest'); await A.click(`.pregs [data-r=${r}]`); const t = await A.text('#pl-all'); await A.click('#pl-all'); return t; }, done = () => A.click('.sheet footer .btn'), drop = t => A.ev(`(() => { const x = [...document.querySelectorAll('#ag-dests .gchip')].find(x => x.textContent.includes(${JSON.stringify(t)})); if (x) x.lastElementChild.click(); })()`);
    ok((await all('as')) === '全选亚洲（不含中东）', '全选亚洲时就写明不含中东'); await A.shot('w1-asia', 375, 760); await done(); ok((await names()).includes('亚洲全部（不含中东）'), '中东没选的，亚洲写明不含'); await A.shot('w1-asia2', 1280);
    await A.click('#ag-dests .adddest'); await A.set({ '#pl-q': '阿拉伯联合' }); await A.click('.ppick [data-cc=AE]'); await done(); { const n = await names(); ok(n.includes('亚洲全部（不含中东）') && n.some(x => x.includes('阿拉伯联合')), '只选了几个中东国家的，两样都写'); }
    ok((await all('me')) === '全选中东', '中东照旧'); await done(); { const n = await names(); ok(n.includes('亚洲全部') && n.includes('中东全部'), '两组都满，照旧写全部'); } await drop('亚洲全部'); await drop('中东全部'); ok(!(await names()).some(x => /亚洲|中东/.test(x)), '去掉两组');
    for (const [g, w] of [['en', 320], ['es', 320], ['ar', 320], ['fr', 320], ['id', 320], ['en', 390], ['fr', 390], ['id', 390]]) { const X = A; await X.cdp('Emulation.setDeviceMetricsOverride', { width: w, height: 800, deviceScaleFactor: 1, mobile: true }); await X.go(`/${g}/seller-agent.html`, `!!document.querySelector('#ag-dests .adddest')`); await X.click('#ag-dests .adddest'); await X.click('.pregs [data-r=as]'); ok(await X.ev(`(() => { const s = document.querySelector('.sheet').getBoundingClientRect(), b = document.querySelector('#pl-all').getBoundingClientRect(); return b.left >= s.left + 12 && b.right <= s.right - 12; })()`), `全选亚洲的键在单子里 ${g} ${w}`); }
    await A.cdp('Emulation.setDeviceMetricsOverride', { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false }); await A.go('/seller-agent.html', `!!document.querySelector('#ag-dests .adddest')`); await A.click('#ag-dests .adddest'); await A.set({ '#pl-q': '日本' }); await A.click('.ppick [data-cc=JP]'); await done(); }
  await declare(['JP', 'VE']); await A.go('/seller-agent.html', `!!document.querySelector('#rt-gap')`); await A.has('#rt-gap', '还有 2 个寄送地没填运价'); await A.has('#rt-gap', '日本 · 委内瑞拉'.split(' · ')[1]); await A.shot('w1-gap', 1280); await A.shot('w1-gap', 375, 760);
  await A.press('#rt-gap .btn', '去填写'); await A.has('#rt-to', '委内瑞拉'); await A.has('#rt-to', '日本'); await A.ev(`[...document.querySelectorAll('#rt-to .gchip')].find(x => x.textContent.includes('日本')).lastElementChild.click()`); await A.set({ '#rt-first': '0.5', '#rt-firstp': '16', '#rt-step': '0.5', '#rt-stepp': '7' }); await A.click('#rt-save'); await A.has('#ag-rates', '未填时效'); await A.has('#rt-gap', '还有 1 个寄送地没填运价'); ok(!(await A.text('#rt-gap')).includes('委内瑞拉'), '填好的从提醒里去掉，只剩日本');
  await A.api('PUT', '/me/agent/terms', { rates: [{ to: ['VE'], rate: { channel: 'line', first: 500, firstPrice: '16', step: 500, stepPrice: '7', volume: null }, days: [15, 28] }] }); await listed(`a.ship.to.includes('VE') && a.rates.length === 1`);
  const spot = cc => `document.querySelector('.wmap .land[data-cc="${cc}"]')`, tap = (t, cc) => t.ev(`(() => { const e = ${spot(cc)}; e.dispatchEvent(new PointerEvent('pointerover', { bubbles: true, pointerType: 'mouse' })); e.dispatchEvent(new MouseEvent('click', { bubbles: true })); })()`);
  await B.go('/agents.html?to=', `!!${spot('VE')}`); ok((await B.ev(`['VE', 'JP', 'BR'].map(c => document.querySelector('.wmap .land[data-cc="' + c + '"]').getAttribute('class').match(/l\\d/)[0]).join()`)) === 'l1,l1,l0', '总图：有代购的国家上色，没有的不上'); ok(await B.ev(`!!document.querySelector('.wmap .land[data-cc=NO]') && !document.querySelector('.wmap [data-cc=SG]')`), '挪威认得出；小到画不出形状的不画'); await B.shot('w2-map'); await B.shot('w2-map', 375, 760);
  /* 拖动与缩放：真的鼠标与触摸，不是派发事件 */
  const cam = () => B.ev(`document.querySelector('.wmap svg').getAttribute('viewBox').split(' ').map(Number)`), at = () => B.ev(`(() => { const r = document.querySelector('.wmap svg').getBoundingClientRect(); return [r.left, r.top, r.width, r.height]; })()`);
  await B.ev(`document.querySelector('.wmap').scrollIntoView({ block: 'center' })`); const [mx, my, mw, mh] = await at(), mouse = (type, x, y, o = {}) => B.cdp('Input.dispatchMouseEvent', { type, x, y, ...o }), W = await cam();
  await mouse('mouseWheel', mx + 100, my + 100, { deltaX: 0, deltaY: 40 }); await sleep(200); ok((await cam())[2] === W[2], '还没碰过地图：滚轮不截住页面'); await B.ev(`document.querySelector('.wmap').scrollIntoView({ block: 'center' })`);
  await B.ev(`document.querySelector('.wzoom button').click()`); await sleep(450); const z1 = await cam(); ok(z1[2] < W[2] * 0.6 && Math.abs(z1[2] / z1[3] - W[2] / W[3]) < 0.01, '「放大」键');
  const drag = async (dx, dy) => { const [l, t, w, h] = await at(), x = l + w / 2, y = t + h / 2; await mouse('mousePressed', x, y, { button: 'left', clickCount: 1 }); for (let k = 1; k <= 6; k++) await mouse('mouseMoved', x + dx * k / 6, y + dy * k / 6, { button: 'left', buttons: 1 }); await mouse('mouseReleased', x + dx, y + dy, { button: 'left', clickCount: 1 }); await sleep(120); };
  await drag(120, 40); const z2 = await cam(); ok(Math.abs((z1[0] - z2[0]) - 120 * z1[2] / mw) < 40 && z2[1] < z1[1] && z2[2] === z1[2], '按住拖动，地图跟着手走'); ok((await B.ev(`document.getElementById('ag-to').dataset.v`)) === '', '拖动不会误选国家');
  const [l2, t2] = await at(); await mouse('mouseWheel', l2 + 60, t2 + 60, { deltaX: 0, deltaY: -60 }); await sleep(200); ok((await cam())[2] < z2[2], '拖过之后滚轮可以缩放'); for (let k = 0; k < 7; k++) await drag(220, 120); const z3 = await cam(); ok(z3[0] === 0 && z3[1] === 0, '拖不出地图的边');
  await B.ev(`document.querySelector('.wregs [data-r=all]').click()`); await sleep(450); ok((await cam())[2] === W[2], '「全球」回到原样'); await mouse('mouseMoved', 5, 5);
  await B.cdp('Emulation.setTouchEmulationEnabled', { enabled: true, maxTouchPoints: 2 }); const tp = (type, pts) => B.cdp('Input.dispatchTouchEvent', { type, touchPoints: pts.map(([x, y], id) => ({ x, y, id })) }), [tl, tt, tw, th] = await at(), cx = tl + tw / 2, cy = tt + th / 2;
  await tp('touchStart', [[cx - 30, cy], [cx + 30, cy]]); for (let k = 1; k <= 6; k++) await tp('touchMove', [[cx - 30 - 12 * k, cy], [cx + 30 + 12 * k, cy]]); await tp('touchEnd', []); await sleep(200); const p1 = await cam(); ok(p1[2] < W[2] * 0.5, '手机上双指放大'); await tp('touchStart', [[cx, cy]]); for (let k = 1; k <= 5; k++) await tp('touchMove', [[cx - 14 * k, cy - 4 * k]]); await tp('touchEnd', []); await sleep(200); const p2 = await cam(); ok(p2[0] > p1[0] && p2[2] === p1[2], '放大之后一根手指拖动'); await B.cdp('Emulation.setTouchEmulationEnabled', { enabled: false });
  await B.go('/agents.html?to=', `!!${spot('VE')}`);
  await tap(B, 'VE'); await B.until('点地图选了国家', `location.search === '?to=VE' && document.getElementById('ag-to').dataset.v === 'VE'`); await B.has('.wcap', '委内瑞拉 1 位代购'); ok(await B.ev(`document.querySelector('.wregs .on').dataset.r === 'la' && ${spot('VE')}.classList.contains('me') && document.querySelector('.wmap .edge.me').getAttribute('d') === ${spot('VE')}.getAttribute('d') && !!document.querySelector('.wmap .borders ~ .edge.me')`), '镜头移到拉丁美洲，自己的国家描了边');
  await B.go('/agent.html?a=' + agent, `!!${spot('VE')}`); await B.has('#delivery .wcap', '寄往 2 个国家和地区'); await B.has('.apto', '委内瑞拉'); ok(true, '代购页有他的寄送范围与寄到这里的运费'); await B.shot('w1-agentpage'); await B.shot('w1-agentpage', 375, 760);
  await A.go('/seller-agent.html', `!!${spot('PE')}`); await tap(A, 'PE'); await A.has('#ag-dests', '秘鲁'); await A.ev(`document.querySelector('.wmap svg').dispatchEvent(new PointerEvent('pointerleave', { pointerType: 'mouse' }))`); await A.has('.covermap .wcap', '寄往 3 个国家和地区'); await tap(A, 'PE'); ok(!(await A.text('#ag-dests')).includes('秘鲁'), '声明里点地图加上，再点去掉'); await A.shot('w1-cover', 1280);
  await B.go('/agents.html?to=VE', `!!document.querySelector('.ag')`); await B.has('.ag', '1 kg 约 23 USDC'); await B.has('.ag', '15 至 28 天'); await B.has('.pfacts', '1 kg 国际运费 23 USDC 起'); await B.has('.pfacts', '15 至 28 天'); ok((await B.ev(`document.getElementById('ag-to').innerText`)).includes('委内瑞拉'), '只列能寄到委内瑞拉的'); await B.shot('w2-agents'); await B.shot('w2-agents', 375, 760);

  step('请求：没有链接，写几个字；到手总价照加价与运费表算');
  await B.go('/request.html#describe', `!!document.querySelector('.reqitem')`); ok((await B.ev(`document.getElementById('rq-dest').dataset.v`)) === 'VE', '国家沿用刚才选的');
  await B.click('#request .btn.lg'); await B.has('#request .err.on', '尚未说明要买什么');
  await B.set({ '#rq-spec-0': '黑色双肩包，40 升', '#rq-qty-0': '2', '#rq-price-0': '100', '#rq-weight': '1.2' });
  await B.click('#request .nolink'); await B.until('多了一件', `!!document.querySelector('#rq-spec-1')`); await B.set({ '#rq-spec-1': '另一件' }); await B.has('#request .agest', '另有 1 件未填单价'); await B.has('#request .agest', '约 33 USDC'); ok(!(await B.ev(`!!document.querySelector('#request .agtotal')`)), '缺单价的写明缺几件，填了的照估，不给不全的合计');
  await B.ev(`[...document.querySelectorAll('.reqitem')].at(-1).querySelector('.linkbtn').click()`); await B.until('去掉那一件', `!document.querySelector('#rq-spec-1')`);
  await B.has('#request .agest', '约 33 USDC'); await B.has('#request .agtotal', '约 63 USDC'); ok(true, '两件合成一张单：200 + 20 元 = 33 USDC，运费 30 USDC');
  await B.shot('w3-request'); await B.shot('w3-request', 375, 760); await B.click('#request .ag'); await B.click('#request .btn.lg'); await B.until('进入会话', `/messages\\.html#c=\\d+/.test(location.href)`); await B.has('#messages .reqcard', '无链接'); await B.has('#messages .reqcard', '黑色双肩包，40 升 × 2');

  step('代购：填上找到的来源链接报价；买家看到来源再付款');
  await A.go('/seller-agent.html', `!!document.querySelector('[data-quote]')`); await A.click('[data-quote]'); await A.until('报价页', `!!document.querySelector('#fw-cover')`); await A.has('#sellform', '买家没有链接。请粘贴你找到的商品链接。');
  await A.set({ '#f-cat': 'apparel/bags', '#f-price': '33', '#f-srcprice': '200' }); await A.click('#dl'); await A.until('没填链接不放行', `!!document.querySelector('.err.on[data-for=src]')`);
  await A.set({ '#f-src': 'https://item.taobao.com/item.htm?id=99' }); const p = await A.pack(); ok(p.source.url.endsWith('id=99') && p.description.includes('黑色双肩包，40 升 × 2'), '标记块带来源链接，说明里带买家写的话');
  env.chain.publish(p); await A.has('.pubwatch', '核对无误', 20); await A.go('/seller-agent.html', `!!document.querySelector('[data-quote]')`); await A.click('[data-quote]'); await A.has('#fw-cover', '已报价', 20); ok(true, '没有链接的那件也认得出已报过');
  await B.until('报价卡', `!!document.querySelector('.quote a.btn.primary[href^="eravon://"]')`, 20); await B.has('.quote', '淘宝');

  step('两件都没有链接：先报第二件，「已报价」标在第二件上');
  const two = (await B.api('POST', '/requests', { agents: [agent], links: [{ spec: '红色围巾' }, { spec: '蓝色手套' }], country: 'VE' })), r2 = two.body[0]; ok(two.status === 200, J(two.body).slice(0, 200));
  await A.go('/seller-agent.html', `!!document.querySelector('[data-quote="${r2.ref}"]')`); await A.click(`[data-quote="${r2.ref}"]`); await A.until('报价页', `!!document.querySelector('#fw-cover')`); await A.ev(`(() => { const [a, b] = document.querySelectorAll('.coverrow input'); b.click(); a.click(); })()`);
  await A.set({ '#f-cat': 'apparel/accessories', '#f-price': '9', '#f-srcprice': '50' }); await A.set({ '#f-src': '' }); await A.click('#dl'); await A.has('.err.on[data-for=src]', '尚未填写来源链接'); await A.set({ '#f-src': 'https://item.taobao.com/item.htm?id=77' });
  const pt = await A.pack(); ok(/\ncovers 2\n/.test(pt.description) && pt.description.includes('蓝色手套'), '标记块写明答的是第 2 件'); env.chain.publish(pt); await A.has('.pubwatch', '核对无误', 20);
  await A.go('/seller-agent.html', `!!document.querySelector('[data-quote="${r2.ref}"]')`); await A.click(`[data-quote="${r2.ref}"]`); await A.until('第二件标了已报价，勾的是第一件', `(l => l.length === 2 && !/已报价/.test(l[0].textContent) && /已报价/.test(l[1].textContent) && l[0].querySelector('input').checked && !l[1].querySelector('input').checked)([...document.querySelectorAll('.coverrow')])`, 20); ok(true, '报过的那件认得准');

  step('聊天：代购看得懂买家写的，回复附上译文；买家先看到自己的语言');
  const TR = `(() => { const D = { '¿Cuánto tarda el envío a Caracas?': '寄到加拉加斯要多久？', '大约十五天，走专线。': 'Unos quince días, por línea directa.' }; self.LanguageDetector = { create: async () => ({ detect: async t => [{ detectedLanguage: /[¿áéíóúñ]/.test(t) ? 'es' : 'en', confidence: 0.99 }] }) }; self.Translator = { availability: async () => 'available', create: async o => ({ translate: async t => D[t] || '[' + o.sourceLanguage + '>' + o.targetLanguage + '] ' + t }) }; })()`;
  await A.cdp('Page.addScriptToEvaluateOnNewDocument', { source: TR }); const cid = +(await B.ev('location.hash')).match(/\d+/)[0]; await B.api('POST', '/conversations/' + cid + '/messages', { text: '¿Cuánto tarda el envío a Caracas?' });
  await A.go('/seller-messages.html#c=' + cid, `!!document.querySelector('.log .trkey')`); await A.ev(`[...document.querySelectorAll('.log .trkey')].at(-1).click()`); await A.has('.log', '寄到加拉加斯要多久？'); await A.has('.log', '机器翻译'); ok((await A.text('.log')).includes('¿Cuánto tarda'), '原文还在');
  await A.has('.trsend', '附上西班牙语译文'); await A.set({ '.composer .ta': '大约十五天，走专线。' }); await A.has('.trpre', 'Unos quince días'); await A.until('预览撑开后，仍停在最末一条', `(() => { const l = document.querySelector('.log'), m = l.lastElementChild.getBoundingClientRect(), b = l.getBoundingClientRect(); return l.scrollHeight - l.scrollTop - l.clientHeight < 2 && m.bottom <= b.bottom + 1; })()`); await A.shot('w6-chat'); await A.press('.composer .btn', '发送'); await A.until('发出', `document.querySelector('.composer .ta').value === ''`);
  await B.go('/es/messages.html#c=' + cid, `!!document.querySelector('.log .trpart')`); const got = await B.text('.log .msg:last-of-type .b.two, .log .b.two'); ok(/^Traducción automática\s*Unos quince días/i.test(got) && got.includes('大约十五天'), '买家先看到西班牙文，写明是机器翻译，原文在下'); await B.shot('w6-chat-buyer', 375, 760);
  await B.ev(`[...document.querySelectorAll('.log .trkey')].length`); await B.api('POST', '/conversations/' + cid + '/messages', { text: 'ok' }); await A.api('POST', '/conversations/' + cid + '/messages', { text: '好的，明天下单。' }); await B.go('/es/messages.html#c=' + cid, `!!document.querySelector('.log .trkey')`); if (!(await B.ev(`'Translator' in self`))) { await B.ev(`[...document.querySelectorAll('.log .trkey')].at(-1).click()`); await B.has('.sheet', 'Copiar el mensaje'); await B.click('.sheet .x'); } ok(true, '没有自带翻译的浏览器给全文供复制');
  await B.go('/messages.html#c=' + cid, `!!document.querySelector('.quote a.btn.primary')`);

  step('代购名片：类型标签固定在右下角，内容从同一条线起');
  for (const [g, w] of [['', 1280], ['/en', 1280], ['/es', 1280], ['/ar', 1280], ['/id', 390], ['', 390]]) { await B.cdp('Emulation.setDeviceMetricsOverride', { width: w, height: 900, deviceScaleFactor: 1, mobile: w < 700 }); await B.go(g + '/agents.html', `document.querySelectorAll('.ag .agf .sctag').length >= 1`);
    const r = await B.ev(`(() => { const rtl = document.dir === 'rtl', l = [...document.querySelectorAll('.ag')], u = a => new Set(a).size; return [u(l.map(c => { const a = c.getBoundingClientRect(), t = c.querySelector('.agf .sctag').getBoundingClientRect(); return Math.round(rtl ? t.left - a.left : a.right - t.right) + ',' + Math.round(a.bottom - t.bottom); })), u(l.flatMap(c => [...c.querySelectorAll(':scope>.agr>b')].map(b => { const a = c.getBoundingClientRect(), q = b.getBoundingClientRect(); return Math.round(rtl ? a.right - q.right : q.left - a.left); }))), [...document.querySelectorAll('.ag>.agr>span')].filter(x => x.scrollWidth > x.clientWidth + 1).length]; })()`); ok(r.join() === '1,1,0', `${g || '/zh'} ${w} ${r.join()}`); }
  await B.cdp('Emulation.setDeviceMetricsOverride', { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false });

  step('电脑：没装 Eravon，点付款出安装说明，给这台电脑的安装包');
  await B.cdp('Emulation.setFocusEmulationEnabled', { enabled: true });
  for (const [ua, f] of [['Windows NT 10.0; Win64; x64', 'windows-x86_64.msi'], ['Macintosh; Intel Mac OS X 10_15_7', 'macos-arm64.pkg'], ['X11; Linux x86_64', 'x86_64.AppImage']]) {
    await B.cdp('Emulation.setUserAgentOverride', { userAgent: `Mozilla/5.0 (${ua}) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Safari/537.36` }); await B.go('/messages.html#c=' + cid, `!!document.querySelector('.quote a.btn.primary[href^="eravon://"]')`); await B.click('.quote a.btn.primary');
    await B.has('.appsheet', '安装 Eravon'.slice(0, 2), 6); ok((await B.ev(`document.querySelector('.appsheet [data-pc]').href`)).endsWith(f), f); ok(await B.ev(`!!document.querySelector('.appsheet .evq') && document.getElementById('app-go').getAttribute('href').startsWith('eravon://')`), '能看 Eravon 是什么，装好回来接着付');
  }
  await B.shot('w4-pc'); await B.click('.sheet .x');

  step('安卓：顶上一条应用下载；关了不再出现，页脚还能下；电脑与应用里没有');
  { const wait = ms => new Promise(r => setTimeout(r, ms)), apk = join(env.dir, 'x.apk'); writeFileSync(apk, Buffer.concat([Buffer.from('PK\x03\x04'), Buffer.alloc(2900000), Buffer.from('APK Sig Block 42')]));
    const C = await tab(); await C.go('/'); ok(!(await C.ev(`fetch('/app/latest.json').then(r => r.ok)`)), '还没发布'); env.cli('app', 'publish', apk, '--code', '1', '--name', '0.1.0');
    await C.go('/'); await wait(600); ok(!(await C.ev(`!!document.querySelector('.appbar')`)), '电脑上没有');
    const droid = x => C.cdp('Emulation.setUserAgentOverride', { userAgent: 'Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36', userAgentMetadata: { platform: 'Android', platformVersion: x, architecture: '', model: '', mobile: true, brands: [{ brand: 'Chromium', version: '140' }], fullVersionList: [] } });
    await droid('10.0.0'); await C.go('/'); await wait(600); ok(!(await C.ev(`!!document.querySelector('.appbar')`)), '安卓 10 装不上，不提'); await droid('14.0.0');
    for (const l of ['', '/en', '/es', '/ar', '/fr', '/id']) { await C.go(l + '/', `!!document.querySelector('.appbar')`); await C.shot('ab' + l.replace('/', '-'), 375, 760); ok(await C.ev(`(() => { const b = document.querySelector('.appbar').getBoundingClientRect(), h = document.querySelector('.top').getBoundingClientRect(); return b.top === 0 && Math.abs(h.top - b.bottom) < 1 && b.height < 90 && document.querySelector('.appbar .btn').href.includes('/app/akhuzan-market-0.1.0.apk?v=') && !!document.querySelector('.foot [data-app]'); })()`), (l || '/zh') + ' 在最顶上'); }
    await C.go('/'); await C.ev(`document.querySelector('.appbar .btn').addEventListener('click', e => e.preventDefault())`); await C.click('.appbar .btn'); ok(await C.ev(`(() => { const t = document.querySelector('.toast.on'), r = t.getBoundingClientRect(); return r.left >= 12 && r.right <= innerWidth - 12 && t.scrollWidth <= t.clientWidth; })()`), '点了下载，那句话在屏幕里写得全');
    await C.click('.appbar .iconbtn'); await C.go('/start.html'); await wait(600); ok(await C.ev(`!document.querySelector('.appbar') && !!document.querySelector('.foot [data-app]')`), '关了，换一页也没有，页脚还能下'); await C.shot('ab-foot', 375, 760);
    await C.ev(`localStorage.removeItem('am.appbarOff')`); await C.cdp('Page.addScriptToEvaluateOnNewDocument', { source: 'window.AkhuzanApp = {}' }); await C.go('/start.html'); await wait(600); ok(!(await C.ev(`!!document.querySelector('.appbar, [data-app]')`)), '应用里没有'); ok(!C.errs.length, '没有报错 ' + (C.errs[0] || '')); }

  step('安卓：没装 Eravon，点付款出安装说明；装好回来接着付');
  await B.cdp('Emulation.setUserAgentOverride', { userAgent: 'Mozilla/5.0 (Linux; Android 13; Pixel 6) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Mobile Safari/537.36' }); await B.cdp('Emulation.setFocusEmulationEnabled', { enabled: true });
  const conv = await B.ev('location.hash'); await B.go('/es/messages.html' + conv, `!!document.querySelector('.quote a.btn.primary[href^="eravon://"]')`); const link = await B.ev(`document.querySelector('.quote a.btn.primary').getAttribute('href')`); await B.click('.quote a.btn.primary');
  await B.has('.appsheet', 'Descarga Eravon', 6); ok((await B.ev(`document.querySelector('.appsheet [data-apk]').href`)).endsWith('-android-arm64.apk'), '直接下载安装包'); ok((await B.ev(`document.getElementById('app-go').getAttribute('href')`)) === link, '「打开 Eravon」用的是同一张单的链接'); await B.shot('w4-install', 375, 760); await B.click('.sheet .x');

  step('六种语言：买家的页都打得开，只有英文的几页转过去');
  for (const [l, word] of [['es', 'Compra en China'], ['ar', 'اشترِ من الصين'], ['fr', 'Achetez en Chine'], ['id', 'Beli dari Tiongkok']]) {
    await B.go(`/${l}/`, `document.querySelectorAll('#whereto .ptile').length === 8`); await B.has('.dg h1', word); ok((await B.ev(`getComputedStyle(document.body).direction`)) === (l === 'ar' ? 'rtl' : 'ltr'), l + ' 的排向'); await B.shot('w5-home-' + l); await B.shot('w5-home-' + l, 375, 760);
    for (const f of ['agents', 'request', 'category', 'list', 'orders', 'parcels', 'messages', 'me', 'start']) await B.go(`/${l}/${f}.html`, `document.documentElement.lang === '${l}'`);
  }
  await B.cdp('Page.navigate', { url: env.site + '/id/category.html' }); await B.until('印尼文的分类栏', `document.documentElement.lang === 'id' && document.querySelectorAll('#rail button').length > 3`);
  await B.ev(`document.querySelectorAll('#rail button')[1].click()`); await B.until('印尼文分类的编号还在', `(c => /^[a-z]+$/.test(c || '') && c !== document.querySelectorAll('#rail button')[1].textContent && document.querySelector('.cphead .more').getAttribute('href') === 'list.html?c=' + c)(new URLSearchParams(location.search).get('c'))`);
  await B.cdp('Page.navigate', { url: env.site + '/fr/legal.html' }); await B.until('法文的条款', `document.documentElement.lang === 'fr' && !!document.querySelector('.legal h1') && document.querySelector('.legal h1').textContent.startsWith('Conditions')`);
  await B.go('/es/start.html', `!!document.querySelector('.langsw')`); await B.ev(`document.querySelector('.langsw').open = true; document.querySelector('.langsw a[lang=ar]').click()`); await B.until('换语言留在同一页', `location.pathname === '/ar/start.html'`); await B.go('/ar/', `document.querySelectorAll('#whereto .ptile').length === 8`); ok(!(await B.ev(`!!document.querySelector('.langoffer') || document.querySelector('main').innerText.includes('本站有中文版')`)), '首页不问要不要换语言');
  ok(!A.errs.length && !B.errs.length, '页面没有报错 ' + J([A.errs, B.errs]));
  console.log('\n全球买家链路全检通过'); code = 0;
} catch (e) { console.error(String(e && e.stack || e)); } finally { kill(); env.stop(); process.exit(code); }
