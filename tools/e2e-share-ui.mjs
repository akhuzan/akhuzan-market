#!/usr/bin/env node
// 验收：分享。样张站（服务器配了 fonts_dir）上，商品、店铺、代购、求购各页的分享面板，页面头里给聊天软件读的图与文字。
//
//   node tools/e2e-share-ui.mjs --site <样张站网址> [--shots <存截图的目录>]
import { browser, step, ok } from './ui-tab.mjs';

const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const SITE = arg('--site', 'http://127.0.0.1:18811'), { tab, kill, rough } = browser(SITE, arg('--shots')), get = async p => { const r = await fetch(SITE + p); return { s: r.status, t: r.headers.get('content-type'), b: Buffer.from(await r.arrayBuffer()) }; };
const cat = JSON.parse((await get('/data/catalog.json')).b), it = cat.items.find(i => i.id.endsWith('i05')), ag = JSON.parse((await get('/data/agents.json')).b).agents[0];
const sizeOf = b => { for (let i = 2; i < b.length;) { const m = b[i + 1], n = b.readUInt16BE(i + 2); if (m >= 0xc0 && m <= 0xc2) return [b.readUInt16BE(i + 7), b.readUInt16BE(i + 5)].join('x'); i += 2 + n; } };
let code = 1;
try {
  step('聊天软件读到的：图、名字与价格、「来看一看」');
  const LOOK = { zh: '来看一看：圣山市场的分享链接', en: 'Take a look: a link shared from Akhuzan Market' };
  for (const [p, want] of [['/item.html?id=' + it.id, /茶具.*42 USDC/], ['/shop.html?s=' + it.seller, /茶事/], ['/agent.html?a=' + ag.account, /./], ['/want.html?id=sample-camera', /^求购：.*480 USDC 以内/], ['/join.html?by=abc123', /开店/], ['/', /圣山市场/], ['/en/item.html?id=' + it.id, /tea set.*42 USDC/i]]) {
    const h = (await get(p)).b.toString(), m = k => (h.match(new RegExp(`property="og:${k}" content="([^"]*)"`)) || [])[1], im = await get(m('image').replace(SITE, ''));
    ok(want.test(m('title')) && m('description') === LOOK[p.startsWith('/en/') ? 'en' : 'zh'] && im.s === 200 && im.t === 'image/jpeg' && sizeOf(im.b) === '1200x630' && h.includes('summary_large_image'), `${p.slice(0, 24)} ${m('title')} ${Math.round(im.b.length / 1024)} KB`);
  }
  ok((await get('/share/item/no-such.zh.jpg')).s === 404 && (await get('/share/item/..%2f..%2fx.zh.jpg')).s === 404 && (await get(`/share/item/${it.id}.xx.jpg`)).s === 404, '没有的、乱写的：404');
  const h = (await get('/item.html?id=' + it.id)).b.toString(); ok(/<meta name="description" content="(?!来看一看)/.test(h), '搜索引擎读的说明仍是商品说明');

  const T = await tab();
  /* 无头浏览器里没有剪贴板：记下写进去的 */
  await T.cdp('Page.addScriptToEvaluateOnNewDocument', { source: `window.__clip = ''; Object.defineProperty(navigator, 'clipboard', { value: { writeText: async t => { __clip = t; } }, configurable: true });` });
  const open = async (path, sel) => { await T.go(path, `!!document.querySelector(${JSON.stringify(sel)})`); await T.ev(`[...document.querySelectorAll(${JSON.stringify(sel)})].find(b => b.getClientRects().length).click()`); await T.until('卡片画好', `!!document.querySelector('.shface:not(.wait) img')`, 15); };
  const clip = () => T.ev('__clip');

  step('商品页：面板、海报、复制、存图、二维码');
  await open('/item.html?id=' + it.id, '[data-share=item]'); await T.shot('sh1-item'); await T.shot('sh1-item', 375, 812);
  ok((await T.text('.shtext')).includes(LOOK.zh) && (await T.text('.shtext')).includes('42 USDC'), '先看见要发的文字');
  await T.click('#sh-copy'); await T.until('已复制', `document.body.innerText.includes('已复制文字与链接')`); ok((await clip()) === `${LOOK.zh}\n${it.title} · 42 USDC\n${SITE}/item.html?id=${it.id}`, '复制的是整段话加链接');
  const to = k => T.ev(`(document.querySelector('[data-way=${k}]') || {}).href || ''`), q = async k => Object.fromEntries(new URL(await to(k)).searchParams);
  ok((await q('tg')).url.endsWith(it.id) && (await q('wa')).text.startsWith(LOOK.zh) && (await q('x')).text.includes('42 USDC') && (await q('fb')).u.endsWith(it.id) && /\/share\/item\/.*\.jpg/.test((await q('qq')).pics) && (await to('threads')).startsWith('https://www.threads.com/intent/post?text=') && (await q('threads')).url.endsWith(it.id) && (await to('mail')).startsWith('mailto:?'), '各渠道的链接带着网址、文字与图');
  ok((await T.ev(`[...document.querySelectorAll('[data-way]')].map(e => e.dataset.way).filter(w => w !== 'more').join()`)) === 'tg,x,wa,threads,ig,wechat,qq,xhs,line,fb,mail', '次序');
  ok(await T.ev(`[...document.querySelectorAll('.shways a')].every(a => a.target === '_blank' && a.rel.includes('noopener'))`), '都在新标签页里打开');
  await T.ev(`(() => { window.__got = []; document.addEventListener('click', e => { const a = e.target.closest('a[download]'); if (a) { e.preventDefault(); __got.push(a.download); } }, true); })()`);
  await T.click('#sh-save'); await T.until('存图', 'window.__got.length === 1'); ok(/^圣山市场-.*\.jpg$/.test(await T.ev('__got[0]')), await T.ev('__got[0]'));
  await T.ev(`document.querySelectorAll('.shseg button')[1].click()`); await T.until('海报', `!!document.querySelector('.shface.tall:not(.wait) img')`, 15); ok(await T.ev(`(i => i.naturalWidth + 'x' + i.naturalHeight)(document.querySelector('.shface img'))`) === '1080x1440', '海报 1080×1440'); await T.shot('sh2-poster', 375, 812);
  await T.click('[data-way=wechat]'); await T.until('微信', `window.__got.length === 2 && document.body.innerText.includes('打开微信即可发送')`, 15); ok((await clip()).endsWith(it.id), '微信：海报存好，文字已复制');
  await T.click('#sh-qr'); await T.until('二维码', `!!document.querySelector('.qrbox svg')`); ok(true, '二维码');

  step('手机：交给系统的分享菜单');
  await T.cdp('Emulation.setUserAgentOverride', { userAgent: 'Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36' }); await T.cdp('Emulation.setDeviceMetricsOverride', { width: 375, height: 812, deviceScaleFactor: 1, mobile: true });
  await T.cdp('Page.addScriptToEvaluateOnNewDocument', { source: `window.__shared = []; Object.defineProperty(navigator, 'share', { value: async d => { __shared.push({ title: d.title, text: d.text, url: d.url, files: (d.files || []).map(f => f.type + ' ' + f.size) }); }, configurable: true }); Object.defineProperty(navigator, 'canShare', { value: () => true, configurable: true });` });
  await open('/item.html?id=' + it.id, '.shttl'); ok(true, '手机上分享键在标题右边');
  await T.click('[data-way=more]'); await T.until('更多应用', '__shared.length === 1'); ok((await T.ev('__shared[0].url')).endsWith(it.id), '更多应用');
  await T.click('[data-way=ig]'); await T.until('Instagram', '__shared.length === 2', 15); ok((await T.ev('__shared[1].files[0]')).startsWith('image/jpeg'), 'Instagram：海报交给分享菜单');

  step('安卓应用里：直接进对应的应用，没有的交给系统的选择单');
  const P = await tab(); await P.cdp('Page.addScriptToEvaluateOnNewDocument', { source: `window.__app = []; const has = ['tg', 'wechat']; window.AkhuzanApp = { share: t => __app.push(['share', t]), shareTo: (w, t, p) => { __app.push(['to', w, t, p]); return has.includes(w); }, sharePicture: (u, t) => __app.push(['pic', u, t]), savePicture: (u, n) => __app.push(['save', u, n]) }; Object.defineProperty(navigator, 'clipboard', { value: { writeText: async () => { } }, configurable: true });` });
  await P.cdp('Emulation.setDeviceMetricsOverride', { width: 375, height: 812, deviceScaleFactor: 1, mobile: true }); await P.go('/item.html?id=' + it.id, `!!document.querySelector('.shttl')`); await P.click('.shttl'); await P.until('面板', `!!document.querySelector('.shface:not(.wait) img')`, 15);
  await P.ev(`document.addEventListener('click', e => { const a = e.target.closest('.shways a'); if (a) { window.__left = !e.defaultPrevented; e.preventDefault(); } })`);
  await P.click('[data-way=more]'); await P.click('[data-way=tg]'); const tg = await P.ev('window.__left'); await P.click('[data-way=wa]'); const wa = await P.ev('window.__left'); await P.click('[data-way=wechat]'); await P.until('微信', '__app.length === 4'); await P.until('键又能点', `!document.querySelector('[data-way=xhs]').disabled`); await P.click('[data-way=xhs]'); await P.until('小红书', '__app.length === 6'); await P.click('#sh-save'); await P.until('存图', '__app.length === 7');
  const calls = await P.ev('__app'); ok(calls.map(c => c[0]).join() === 'share,to,to,to,to,pic,save' && !tg && wa, '装了的直接进，没装的走网页或选择单'); ok(calls[3][3].startsWith(SITE + '/share/item/') && calls[3][3].includes('.poster.jpg') && calls[5][1] === calls[3][3] && /\.jpg$/.test(calls[6][2]), '交给应用的是海报的完整地址');
  const O = await tab(); await O.cdp('Page.addScriptToEvaluateOnNewDocument', { source: `window.__app = []; window.AkhuzanApp = { share: t => __app.push(t) };` }); await O.cdp('Emulation.setDeviceMetricsOverride', { width: 375, height: 812, deviceScaleFactor: 1, mobile: true });
  await O.go('/item.html?id=' + it.id, `!!document.querySelector('.shttl')`); await O.click('.shttl'); await O.until('面板', `!!document.querySelector('.shface:not(.wait) img')`, 15); await O.click('[data-way=wechat]'); await O.until('旧版应用', '__app.length === 1'); ok(!(await O.ev(`!!document.querySelector('#sh-save')`)) && (await O.ev('__app[0]')).endsWith(it.id), '旧版应用：只发文字，不给存图');

  step('只有这四种详情页有分享键');
  for (const p of ['/', '/agents.html', '/list.html', '/wants.html', '/category.html', '/start.html', '/promote.html', '/join.html', '/fees.html', '/me.html', '/legal.html']) { await T.go(p, `document.readyState === 'complete' && !!(window.AM && AM.sh)`); await new Promise(r => setTimeout(r, 500)); ok(!(await T.ev(`!!document.querySelector('[data-share]') || !!AM.sh.here()`)), p); }
  ok((await fetch(SITE + '/api/share/page/index?lang=zh')).status === 404, '别的页没有面板');

  step('店铺、代购、求购与六种语言');
  for (const [p, k] of [['/shop.html?s=' + it.seller, 'shop'], ['/agent.html?a=' + ag.account, 'agent'], ['/want.html?id=sample-camera', 'want']]) { await open(p, `[data-share=${k}]`); ok((await T.text('.shtext')).includes(LOOK.zh), k); await T.shot('sh3-' + k, 375, 812); }
  for (const l of ['en', 'es', 'ar', 'fr', 'id']) { await open(`/${l}/item.html?id=${it.id}`, '[data-share=item]'); ok(await T.ev(`document.querySelectorAll('.shway').length`) === 10, l); await T.shot('sh4-' + l, 375, 812); }
  ok(!T.errs.length, '没有脚本错误 ' + T.errs); ok(!rough.length, '截图没有毛边 ' + rough.join('；'));
  code = 0;
} catch (e) { console.error(e.message); } finally { kill(); }
process.exit(code);
