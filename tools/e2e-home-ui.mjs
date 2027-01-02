#!/usr/bin/env node
// 验收：从手机桌面的图标打开。环境同 tools/e2e-buying-ui.mjs（本机模拟链加一台临时服务器），不联网。
//
//   node tools/e2e-home-ui.mjs [--bin <akhuzan-market>] [--shots <存截图的目录>]
//
// 手机浏览器：顶上一条「放到桌面」，六种语言；步骤单；关了不再出现，「我的」里还有一行；电脑上没有
// 从桌面打开：每一页都进外壳；第一次选身份；底栏、点进、返回键与浏览器的返回；弹层先收；登录、未读；换语言；通知点开
import { writeFileSync, mkdirSync } from 'node:fs'; import { createHash } from 'node:crypto'; import { join } from 'node:path';
import { start, REPO } from './buying-env.mjs'; import { demo } from './buying-demo.mjs'; import { browser, step, ok } from './ui-tab.mjs';
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; }, SHOTS = arg('--shots'), J = JSON.stringify, sleep = ms => new Promise(r => setTimeout(r, ms));
if (SHOTS) mkdirSync(SHOTS, { recursive: true });
const env = await start({ port: 20000 + process.pid % 20000 * 2, bin: arg('--bin', join(REPO, 'target/debug/akhuzan-market')) }), { tab, kill } = browser(env.site, null);
const IPHONE = 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_5 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.5 Mobile/15E148 Safari/604.1', DROID = 'Mozilla/5.0 (Linux; Android 14; Pixel 8) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36';
const phone = async (T, ua) => { await T.cdp('Emulation.setUserAgentOverride', { userAgent: ua }); await T.cdp('Emulation.setDeviceMetricsOverride', { width: 390, height: 844, deviceScaleFactor: 2, mobile: true }); await T.cdp('Emulation.setTouchEmulationEnabled', { enabled: true }); };
const pic = async (T, n) => { if (SHOTS) { const r = await T.cdp('Page.captureScreenshot', { format: 'png' }); writeFileSync(join(SHOTS, n + '.png'), Buffer.from(r.result.data, 'base64')); } };
let code = 1;
try {
  const who = await demo(env);

  step('手机浏览器：顶上一条「放到桌面」，六种语言');
  const B = await tab();
  for (const [ua, n] of [[IPHONE, 3], [DROID, 3]]) {
    await phone(B, ua);
    for (const l of ['', '/en', '/es', '/ar', '/fr', '/id']) { await B.go(l + '/', `!!document.querySelector('#homebar')`); const r = await B.ev(`(() => { const b = document.querySelector('#homebar'), a = b.getBoundingClientRect(), k = b.querySelector('#hs-how').getBoundingClientRect(); return [a.top === 0, a.height < 96, k.left >= 0 && k.right <= innerWidth, document.documentElement.scrollWidth <= innerWidth, b.querySelector('#hs-how').scrollWidth <= Math.ceil(k.width)]; })()`); ok(r.every(Boolean), (l || '/zh') + ' ' + J(r)); if (l !== '/fr') continue; await pic(B, 'bar-fr'); }
    await B.go('/', `!!document.querySelector('#homebar')`); await B.click('#hs-how'); await B.has('.sheet', ua === IPHONE ? '添加到主屏幕' : '安装并创建快捷方式'); ok(await B.ev(`document.querySelectorAll('.sheet .gstep').length`) === n, '三步'); await sleep(500); await pic(B, ua === IPHONE ? 'how-ios' : 'how-android'); await B.click('.sheet footer .btn');
  }
  const ios = (os, app) => `Mozilla/5.0 (iPhone; CPU iPhone OS ${os} like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) ${app} Mobile/15E148 Safari/604.1`, droid = app => `Mozilla/5.0 (Linux; Android 14; K) AppleWebKit/537.36 (KHTML, like Gecko) ${app}`;
  for (const [n, ua, ...want] of [['iOS 27 Safari', ios('18_7', 'Version/27.0'), '页面菜单', '查看更多', '作为网页 App 打开'], ['iOS 26 Safari', ios('18_7', 'Version/26.2'), '点「···」，再点「共享」', '查看更多', '作为网页 App 打开'], ['iOS 18 Safari', ios('18_5', 'Version/18.5'), '在屏幕底部', '往下滑就能找到'], ['iPhone Chrome', ios('26_2', 'CriOS/143.0.0.0'), '在地址栏右边', '查看更多', '用 Safari 打开'], ['iPhone Edge', ios('26_2', 'Version/26.0 EdgiOS/143.0.0.0'), '点浏览器的「分享」', '用 Safari 打开'],
    ['三星', droid('SamsungBrowser/29.0 Chrome/136.0.0.0 Mobile Safari/537.36'), '点「☰」', '添加页面'], ['安卓 Edge', droid('Chrome/143.0.0.0 Mobile Safari/537.36 EdgA/143.0.0.0'), '添加到手机'], ['安卓 Firefox', 'Mozilla/5.0 (Android 14; Mobile; rv:140.0) Gecko/140.0 Firefox/140.0', '点浏览器的菜单', '添加到主屏幕'], ['小米', droid('Version/4.0 Chrome/123.0.0.0 Mobile Safari/537.36 XiaoMi/MiuiBrowser/19.1'), '添加到桌面', 'Chrome 或 Edge'], ['华为', droid('Chrome/114.0.0.0 HuaweiBrowser/15.0 Mobile Safari/537.36'), '添加到桌面', 'Chrome 或 Edge'], ['微信', ios('18_5', 'MicroMessenger/8.0.60'), '在浏览器打开']]) {
    await B.cdp('Emulation.setUserAgentOverride', { userAgent: ua }); await B.go('/', `!!document.querySelector('#homebar')`); await B.click('#hs-how'); await sleep(350); const t = await B.text('.sheet'); ok(want.every(w => t.includes(w)) && await B.ev(`document.querySelectorAll('.sheet .gstep').length`) === 3, n + '：' + want.join('、')); if (/26 Safari|小米/.test(n)) await pic(B, 'how-' + (n === '小米' ? 'mi' : 'ios26'));
  }
  await B.cdp('Emulation.setUserAgentOverride', { userAgent: DROID }); await B.go('/', `!!document.querySelector('#homebar')`); await B.click('#homebar .iconbtn'); await B.go('/start.html'); await sleep(300); ok(await B.ev(`!document.querySelector('#homebar')`), '关了，换一页也没有');
  await B.go('/me.html', `!!document.querySelector('.setlist, #me .row, #me .btn')`);
  const D = await tab(); await D.go('/'); await sleep(300); ok(await D.ev(`!document.querySelector('#homebar')`), '电脑上没有');

  step('从桌面打开：哪一页都进外壳；第一次先选身份');
  const P = await tab(); await phone(P, IPHONE); await P.cdp('Page.addScriptToEvaluateOnNewDocument', { source: `Object.defineProperty(Navigator.prototype, 'standalone', { get: () => true, configurable: true }); try { if (!localStorage.getItem('am.session') && self === top && location.origin === ${J(env.site)}) { localStorage.setItem('am.session', ${J(J(who.buyer.token))}); } } catch (e) { }` });
  /* 眼前这一屏：里面的字、点里面的东西 */
  const F = `(() => { const l = [...document.querySelectorAll('iframe.on')]; return l.sort((a, b) => (b.classList.contains('sub') - a.classList.contains('sub')) || (+b.style.zIndex || 0) - (+a.style.zIndex || 0) || (a.compareDocumentPosition(b) & 2 ? -1 : 1))[0]; })()`;
  const at = () => P.ev(`(f => f ? f.contentWindow.location.pathname + f.contentWindow.location.hash : '')(${F})`), inn = x => P.ev(`((window, document, location) => (${x}))(...(w => [w, w.document, w.location])(${F}.contentWindow))`), on = (p, secs = 12) => P.until('露面的是 ' + p, `(f => !!f && (f.contentWindow.location.pathname + f.contentWindow.location.hash) === ${J(p)} && f.contentDocument.documentElement.classList.contains('drawn'))(${F})`, secs).then(() => sleep(450));
  const tap = async q => { await P.until(q, `(f => !!f && !!f.contentDocument.querySelector(${J(q)}))(${F})`, 12); return inn(`document.querySelector(${J(q)}).click()`); }, bar = i => P.ev(`document.querySelectorAll('nav button')[${i}].click()`), depth = () => P.ev(`document.querySelectorAll('iframe.sub.on').length`);
  await P.cdp('Page.navigate', { url: env.site + '/' }); await P.until('外壳', `location.pathname === '/shell.html'`, 15); ok(await P.ev(`!!document.querySelector('.splash .seal')`), '先出开场的图形'); await on('/hello.html'); ok(await P.ev(`document.querySelectorAll('iframe').length`) === 1, '欢迎页露面时只读了这一屏'); await sleep(3400); ok(await P.ev(`!document.querySelector('.splash')`), '开场收起了'); await pic(P, 'hello');
  ok(await inn(`document.documentElement.classList.contains('app') && !document.querySelector('header.top, .tabbar, .foot')`), '套的是应用的版式'); await tap('.rolecard'); await on('/agents.html'); await sleep(500); ok(await depth() === 0, '选了买家，到代购页签'); await pic(P, 'agents');

  step('底栏');
  for (const [i, p] of [[1, '/goods.html'], [2, '/messages.html'], [3, '/orders.html'], [4, '/me.html']]) { await bar(i); await on(p); ok(await P.ev(`document.querySelectorAll('nav button')[${i}].classList.contains('on')`), p); await pic(P, 'tab' + i); }

  step('点下去立刻动：没备好的先由占位顶着，画好再露面；页面与公开数据手头有一份，接口一概不存');
  { const held = await P.until('手头有了', `caches.keys().then(async ks => { const l = []; for (const k of ks) for (const r of await (await caches.open(k)).keys()) l.push(new URL(r.url).pathname); return l.includes('/fees.html') || l.includes('/item.html') && l.includes('/data/catalog.json') ? l : null; })`, 20); ok(held.length > 8 && !held.some(x => x.startsWith('/api')), held.length + ' 样，没有接口');
    const swift = await P.ev(`new Promise(done => { const f = ${F}, t = performance.now(), a = f.contentDocument.createElement('a'); a.href = '/rulings.html'; f.contentDocument.body.append(a); a.click(); (function k() { if (document.getAnimations().length) return done(Math.round(performance.now() - t)); performance.now() - t > 3000 ? done(-1) : setTimeout(k, 4); })(); })`); ok(swift >= 0 && swift < 250, '点进去 ' + swift + ' 毫秒开始滑'); await on('/rulings.html'); await sleep(300); ok(await P.ev(`!document.querySelector('.ghost')`), '占位收掉了'); await inn(`window.__same = 7`); await inn(`window.scrollTo(0, 300)`); await tap('.aback'); await on('/me.html');
    const back = await P.ev(`new Promise(done => { const f = ${F}, t = performance.now(), a = f.contentDocument.createElement('a'); a.href = '/rulings.html'; f.contentDocument.body.append(a); a.click(); (function k() { const g = [...document.querySelectorAll('iframe.sub.on')].at(-1); if (g && document.getAnimations().length) return done([Math.round(performance.now() - t), g.contentWindow.__same, g.contentWindow.scrollY]); performance.now() - t > 3000 ? done([-1]) : setTimeout(k, 4); })(); })`); ok(back[1] === 7 && back[0] < 150 && back[2] === 0, '退出再点进：还是那一屏，从头看起 ' + J(back)); await on('/rulings.html'); await tap('.aback'); await on('/me.html'); }

  step('有新的才读新的：没变的一直用着；变了的先照样看着，背后换上，停在原处；开着弹层的先不换');
  const me1 = name => P.ev(`fetch('/api/me', { method: 'PUT', headers: { 'content-type': 'application/json', authorization: 'Bearer ' + JSON.parse(localStorage.getItem('am.session')) }, body: '${J({ buyerNickname: name })}' }).then(r => r.status)`);
  await sleep(3200); await bar(4); await on('/me.html'); await sleep(2500); await inn(`window.__old = 1`); await inn(`window.scrollTo(0, 120)`);
  await bar(1); await on('/goods.html'); await sleep(3200); await bar(4); await on('/me.html'); await sleep(2500); ok(await inn(`window.__old`) === 1, '没有新内容：还是原来那一屏');
  await inn(`window.__me = 1`); await bar(1); await on('/goods.html'); await sleep(500); await inn(`window.__g = 1`); await P.ev(`(${F}).contentWindow.location.href = '/fees.html'`); await on('/fees.html'); await tap('.aback'); await on('/goods.html'); ok(await inn(`window.__g`) === 1, '从点进去的一屏退回来：列表还是原来那一屏'); await bar(4); await on('/me.html'); await bar(1); await on('/goods.html'); ok(await inn(`window.__g`) === undefined, '点到商品页签：当场读，不用旧的');
  await bar(0); await on('/agents.html'); await sleep(400); await inn(`window.__a = 1`); await bar(2); await on('/messages.html'); await sleep(400); await inn(`window.__m = 1`); await bar(0); await on('/agents.html'); ok(await inn(`window.__a`) === 1, '代购页：没有新内容，还是原来那一屏'); await bar(2); await on('/messages.html'); ok(await inn(`window.__m`) === undefined, '消息：当场读');
  ok(await me1('远行人') === 200, '在别处改了昵称'); await sleep(3200); await bar(4); await P.until('换上新的', `(f => f && f.contentWindow.location.pathname === '/me.html' && !f.contentWindow.__old && f.contentDocument.body.innerText.includes('远行人'))(${F})`, 12); ok(Math.abs(await inn(`window.scrollY`) - 120) < 3, '有新内容：换上了，停在原处'); await sleep(3500);
  await inn(`window.__old = 1`); await bar(1); await on('/goods.html'); await me1('旅人'); await bar(4); await on('/me.html').catch(() => { }); await tap('.mlist .mrow'); await P.until('弹层', `!!${F}.contentDocument.querySelector('.mask.on')`, 8).catch(async e => { console.error(await P.ev(`JSON.stringify([...document.querySelectorAll('iframe')].map(f => [f.contentWindow.location.pathname, f.className, f.style.zIndex, f.contentDocument.querySelectorAll('.mask').length, !!f.holds, f.contentWindow.__old]))`)); throw e; }); await sleep(2500); ok(await inn(`!!document.querySelector('.mask.on')`), '开着弹层，没有换掉'); await P.ev('history.back()'); await sleep(900);

  step('下拉刷新：内容跟着手往下让，松手读新的一份，随后收回去');
  { await bar(0); await on('/agents.html'); await sleep(900); await inn(`window.__p = 1`); const t = (type, y) => P.cdp('Input.dispatchTouchEvent', { type, touchPoints: type === 'touchEnd' ? [] : [{ x: 200, y }] });
    await t('touchStart', 110); for (const y of [130, 180, 240, 275]) { await t('touchMove', y); await sleep(30); } ok(await inn(`parseFloat(getComputedStyle(document.querySelector('main')).top) > 55`), '内容往下让开'); await t('touchEnd'); await P.until('换上新的一份', `(f => f && f.contentWindow.__p === undefined)(${F})`, 12); await sleep(900); ok(await inn(`getComputedStyle(document.querySelector('main')).top === 'auto' && +getComputedStyle(document.querySelector('.pull')).opacity === 0`), '收回去了'); }

  step('点进一段会话，返回键回来；再点进，浏览器的返回也一样');
  await bar(2); await on('/messages.html'); await tap('.clist a.crow2'); await P.until('会话', `${F}.classList.contains('sub')`); await sleep(900); ok(/messages\.html#c=\d+/.test(await at()), await at()); ok(await inn(`!document.hidden`) && await P.ev(`document.querySelector('.tabs iframe.on').contentDocument.hidden`), '只有眼前这一屏算看得见'); await pic(P, 'chat');
  await tap('.aback'); await on('/messages.html'); ok(await depth() === 0, '返回键'); await tap('.clist a.crow2'); await P.until('会话', `${F}.classList.contains('sub')`); await sleep(900); await P.ev('history.back()'); await on('/messages.html'); ok(await depth() === 0, '浏览器的返回');

  step('弹层：贴到屏幕最下边，盖住底栏；返回先收弹层，底栏再出来');
  const low = () => P.ev(`(e => e && e.closest('nav') ? 'nav' : e && e.tagName)(document.elementFromPoint(40, innerHeight - 12))`), fab = () => inn(`(k => k ? Math.round(k.getBoundingClientRect().top) : 0)(document.querySelector('.hpkey'))`);
  await bar(4); await on('/me.html'); await sleep(600); const was = await fab(); ok(await low() === 'nav', '平时最下边是底栏'); await tap('.mlist .mrow'); await P.until('弹层', `!!${F}.contentDocument.querySelector('.mask.on')`); await sleep(500); ok(await low() === 'IFRAME', '底栏盖住了'); ok(await inn(`(b => Math.abs(b.bottom - window.innerHeight) < 1)(document.querySelector('.sheet').getBoundingClientRect())`) && await P.ev(`Math.abs(${F}.getBoundingClientRect().bottom - innerHeight) < 1`), '弹层贴到屏幕最下边'); ok(await fab() === was, '后面的页面没有挪动'); await pic(P, 'sheet');
  await P.ev('history.back()'); await P.until('收了', `!${F}.contentDocument.querySelector('.mask.on')`, 5); await sleep(700); ok(await at() === '/me.html' && await low() === 'nav', '还在这一页，底栏回来了');

  step('我的里一栏、帮助、关于');
  await tap('.mlist a[href="help.html"]'); await on('/help.html'); await pic(P, 'help'); await tap('.aback'); await on('/me.html'); await tap('.mlist a[href="about.html"]'); await on('/about.html'); await pic(P, 'about'); ok((await inn(`document.querySelector('#abar .at').textContent`)).includes('关于'), '标题'); await tap('.aback'); await on('/me.html');

  step('换身份、换语言');
  await inn(`(k => k.dispatchEvent(new MouseEvent('click')))(document.querySelector('#a-role'))`); await tap('.rmenu [data-r=seller]'); await on('/seller.html'); ok(await P.ev(`document.querySelector('nav button.on').dataset.tab`) === 'seller', '卖家那一边'); await pic(P, 'seller');
  await bar(4); await on('/seller-shop.html'); await tap('.mlist .mrow'); await tap('.opt[lang=ar]'); await on('/ar/seller-shop.html', 20); await sleep(500); ok(await P.ev(`document.querySelector('nav').dir`) === 'rtl', '阿拉伯语从右往左'); await pic(P, 'ar');

  step('键盘弹出来：输入框露全；选收货地先给清单，不抢着弹键盘');
  { const K = await tab(); await phone(K, IPHONE); await K.cdp('Page.addScriptToEvaluateOnNewDocument', { source: `Object.defineProperty(Navigator.prototype, 'standalone', { get: () => true, configurable: true }); try { localStorage.setItem('am.met', '1'); localStorage.setItem('am.lang', '"zh"'); localStorage.setItem('am.session', ${J(J(who.buyer.token))}) } catch (e) { }` });
    const T = `[...document.querySelectorAll('iframe.sub.on')].at(-1)`, high = h => K.cdp('Emulation.setDeviceMetricsOverride', { width: 390, height: h, deviceScaleFactor: 2, mobile: true });
    await K.cdp('Page.navigate', { url: env.site + '/messages.html' }); await K.until('消息', `(f => !!f && !!f.contentDocument.querySelector('.clist a.crow2'))(document.querySelector('.tabs iframe.on'))`, 15); await sleep(600); await K.ev(`document.querySelector('.tabs iframe.on').contentDocument.querySelector('.clist a.crow2').click()`); await K.until('会话', `(f => !!f && !!f.contentDocument.querySelector('.composer .ta'))(${T})`, 15); await sleep(700);
    await K.ev(`${T}.contentDocument.querySelector('.composer .ta').focus()`); await high(470); await sleep(500); ok(await K.ev(`document.querySelector('.ph').classList.contains('kb')`), '外壳知道键盘出来了'); ok(await K.ev(`(f => { const r = f.contentDocument.querySelector('.composer .ta').getBoundingClientRect(); return r.top > 0 && r.bottom <= f.contentWindow.innerHeight; })(${T})`), '输入框整个露着'); await pic(K, 'kb-chat'); ok(!K.errs.length, '没有报错 ' + (K.errs[0] || '')); }

  step('卖家的「我的」：没登录也列全，点到要登录的才请人登录；登录着的有订单数、通知、安全与退出');
  { const Q = await tab(); await phone(Q, IPHONE); await Q.go('/seller-shop.html', `!!document.querySelector('#shop-orders')`); const secs = () => Q.ev(`[...document.querySelectorAll('.setlist [data-sec]')].map(x => x.dataset.sec).join()`);
    ok(await secs() === 'shop,terms,account,notify,security' && await Q.ev(`!!document.querySelector('#ai-entry') && !!document.querySelector('#my-items') && !document.querySelector('.row.out')`), '没登录：整页都在，没有退出'); await Q.click('[data-sec=security]'); await Q.has('.sheet', '登录'); await Q.click('.sheet header .x');
    await Q.ev(`localStorage.setItem('am.session', ${J(J(who.agent.token))})`); await Q.go('/seller-shop.html', `!!document.querySelector('.row.out')`); await Q.until('订单数', `[...document.querySelectorAll('#shop-orders .og b')].some(b => +b.textContent > 0)`, 10); const n = await Q.ev(`fetch('/api/orders?seller=' + ((window.AM.session.account || {}).sellers || []).join()).then(r => r.json()).then(d => d.orders.filter(o => o.status === 'opened').length)`); ok(+(await Q.text('#shop-orders .og span:nth-child(2) b')) === n, '待交付 ' + n + ' 单，与接口一致');
    await Q.click('[data-sec=notify]'); await Q.until('通知', `!!document.querySelector('#nt-box, #notify .row')`, 10); await Q.click('.acctup'); await Q.click('[data-sec=security]'); await Q.until('安全', `!!document.querySelector('#linked')`, 10); await Q.click('.acctup'); await Q.click('.row.out'); await Q.until('退出了', `!!document.querySelector('#shop-login') && !document.querySelector('.row.out')`, 10); ok(!Q.errs.length, '没有报错 ' + (Q.errs[0] || '')); }

  step('再打开：记得身份与语言；带着网址来的直接开在上面；通知点开也是');
  await P.cdp('Page.navigate', { url: 'about:blank' }); await P.cdp('Page.navigate', { url: env.site + '/shell.html?l=zh' }); await on('/ar/seller.html'); ok(true, '直接到卖家');
  await P.cdp('Page.navigate', { url: 'about:blank' }); await P.cdp('Page.navigate', { url: env.site + '/fees.html' }); await on('/fees.html'); ok(await depth() === 1, '费用页开在上面，底下是页签'); await tap('.aback'); await P.until('退回页签', `document.querySelectorAll('iframe.sub.on').length === 0`, 8);
  await P.ev(`navigator.serviceWorker && navigator.serviceWorker.dispatchEvent(new MessageEvent('message', { data: { open: '/legal.html' } }))`); await on('/legal.html'); ok(true, '通知点开');

  step('用 Eravon 登录：签完开在另一个标签页，结果交回外壳里正等着的那一屏');
  for (const [name, more] of [['认得 Navigation 的浏览器', ''], ['不认得的（旧一些的 iPhone）', `Object.defineProperty(window, 'navigation', { value: undefined, configurable: true });`]]) {
    const L = await tab(); await phone(L, DROID); await L.cdp('Page.addScriptToEvaluateOnNewDocument', { source: `Object.defineProperty(Navigator.prototype, 'standalone', { get: () => true, configurable: true }); ${more} if (self === top && location.origin === ${J(env.site)} && !localStorage.getItem('am.met')) { localStorage.setItem('am.met', '1'); localStorage.setItem('am.lang', '"zh"'); }` });
    const f = q => `(f => f && ${q.replaceAll('$d', 'f.contentDocument')})(${F})`; await L.cdp('Page.navigate', { url: env.site + '/' }); await L.until('页签', f(`$d.documentElement.classList.contains('drawn')`), 15);
    const E = await L.ev(`(f => f.contentWindow.AMKeys.generate().then(k => ({ priv: k.priv, address: k.address })))(${F})`); await L.ev(`document.querySelectorAll('nav button')[4].click()`); await L.until('我的', f(`f.contentWindow.location.pathname === '/me.html' && !!$d.querySelector('#me .btn')`)); await sleep(500);
    await L.ev(`${F}.contentWindow.AM.openLogin()`); await L.until('登录', f(`!!$d.querySelector('#lg-eravon')`)); await L.ev(`${F}.contentDocument.querySelector('#lg-eravon').click()`); const link = await L.until('链接', f(`($d.querySelector('#lg-open') || {}).href`)), q = new URLSearchParams(link.split('?')[1]), back = Buffer.from(q.get('back'), 'base64url').toString();
    const said = `eravon.login/1\nsite:${new URL(env.site).hostname}\naddress:${E.address}\nnonce:${q.get('n')}\nexpires:${q.get('x')}\nback:${createHash('sha256').update(back).digest('hex')}`, sig = await L.ev(`${F}.contentWindow.AMKeys.signPersonal(${J(E.priv)}, ${J(said)})`);
    await L.cdp('Runtime.evaluate', { expression: `window.__w = window.open(${J(`${back}&eravon_proof=${sig}&eravon_address=${E.address}&eravon_seat=buyer`)})`, userGesture: true });
    await L.until('登录好了', `!!localStorage.getItem('am.session') && location.pathname === '/shell.html'`, 15); await L.until('请新账号设密码', f(`!!$d.querySelector('#pw-form')`), 15); await L.ev(`[...${F}.contentDocument.querySelectorAll('.mask:not(.bye) .sheet header .x')].at(-1).click()`); await L.until('账号出现在「我的」', f(`$d.body.innerText.toLowerCase().includes(${J(E.address.slice(-4).toLowerCase())})`), 15); ok(true, name); await sleep(600); await pic(L, more ? 'login-old' : 'login');
    /* 脚本换地址：页签那一屏还在原处，去的那一页另开一屏 */
    await L.ev(`${F}.contentWindow.location.href = '/fees.html'`); await L.until('另开一屏', `(f => f && f.classList.contains('sub') && f.contentWindow.location.pathname === '/fees.html')(${F})`, 10); await sleep(700); ok(await L.ev(`document.querySelector('.tabs iframe.on').contentWindow.location.pathname`) === '/me.html', '脚本跳转：另开一屏，底下的页签还是原来那一页'); ok(!L.errs.length, '没有报错 ' + (L.errs[0] || ''));
  }

  step('电脑上、或浏览器里打开外壳的网址：照网站原来的样子');
  await D.go('/shell.html?l=en', `location.pathname === '/en/'`).catch(() => { }); ok(await D.ev(`location.pathname`) === '/en/', '电脑上回到网站');
  for (const T of [B, P, D]) ok(!T.errs.length, '没有报错 ' + (T.errs[0] || ''));
  code = 0;
} catch (e) { console.error(e.stack || e); } finally { kill(); env.stop(); }
process.exit(code);
