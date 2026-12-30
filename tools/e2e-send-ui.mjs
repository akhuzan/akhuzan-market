#!/usr/bin/env node
// 验收：「发给 AI 助手」。手机上打开分享菜单，电脑上复制；发出去的文字自己站得住，AI 办完的结果回得到手机。
// 环境由 tools/buying-env.mjs 起，不联网；分享菜单与剪贴板由页面里的替身接住，发了什么就记下什么。
//
//   node tools/e2e-send-ui.mjs [--bin <akhuzan-market>] [--shots <存截图的目录>]
import { join } from 'node:path';
import { start, REPO, SELLER, BUYER } from './buying-env.mjs';
import { browser, step, ok } from './ui-tab.mjs';

const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const J = JSON.stringify, sleep = ms => new Promise(r => setTimeout(r, ms));
const env = await start({ port: 20000 + process.pid % 20000 * 2, bin: arg('--bin', join(REPO, 'target/debug/akhuzan-market')) }), SITE = env.site, { chain } = env;
const { tab, kill, rough } = browser(SITE, arg('--shots'));
const UA = { ios: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1', droid: 'Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36' };
/* 一台设备：kind 是 ios、droid 或电脑。files：这台手机的浏览器肯分享文件 */
const device = async (kind, { files = false } = {}) => {
  const t = await tab(); if (UA[kind]) await t.cdp('Emulation.setUserAgentOverride', { userAgent: UA[kind] });
  await t.cdp('Page.addScriptToEvaluateOnNewDocument', { source: `window.__out = []; window.__saved = [];
    Object.defineProperty(navigator, 'share', { configurable: true, value: ${UA[kind] ? `async d => { if (window.__stop) throw new DOMException('x', 'AbortError'); if (!navigator.userActivation.isActive && window.__strict) throw new DOMException('x', 'NotAllowedError'); window.__out.push({ how: 'share', text: d.text, files: (d.files || []).map(f => f.name) }); }` : 'undefined'} });
    navigator.canShare = d => !d.files || ${files};
    if (navigator.clipboard) navigator.clipboard.writeText = async text => { window.__out.push({ how: 'copy', text, files: [] }); };
    HTMLAnchorElement.prototype.click = (was => function () { if (this.download) { window.__saved.push(this.download); return; } return was.call(this); })(HTMLAnchorElement.prototype.click);` });
  t.sent = async (n = 1) => { const l = JSON.parse(await t.until('发出去的', `window.__out.length >= ${n} && JSON.stringify(window.__out)`)); await t.ev('window.__out = []'); const x = l[n - 1]; ok(!/undefined|null|NaN|\[object/.test(x.text), '文字里没有空缺'); return x; };
  return t;
};
let code = 1;
try {
  const A = await device('pc'), I = await device('ios'), D = await device('droid', { files: true });
  await A.signUp({ nickname: '南山杂货' }); await A.api('PUT', '/me/sellers/' + SELLER); await I.signUp({ buyerNickname: '旅人' }); await D.signUp({ nickname: '海边杂货' });
  for (const t of [I, D]) await t.ev(`localStorage.setItem('am.region', JSON.stringify('CN'))`);
  const pass = async id => { for (let i = 0; i < 80; i++) { const p = env.cli('review', 'list', '--status', 'pending', '--json').split('\n').filter(Boolean).map(l => JSON.parse(l)).find(x => x.item === id); if (p) return env.cli('review', 'pass', p.key); await sleep(150); } throw new Error('没有待审 ' + id); };
  const fill = async (t, name) => { await t.go('/sell.html', `!!document.querySelector('#pk') && !!document.querySelector('#pubterms')`); await t.addImages(['#345678']); await t.set({ '#f-name': name, '#f-cat': 'apparel/shoes', '#f-desc': '鞋面为帆布，尺码偏大半码。', '#f-price': '25', '#f-limit': '5' }); await t.click('#f-from'); await t.ev(`document.querySelector('.pickrow[data-v=CN-GD]').click()`); };
  const noPrompt = async (t, what) => ok(!(await t.ev(`document.body.innerText`)).includes('提示词') && !(await t.ev(`!!document.querySelector('.sheet pre.code, main pre.code:not([dir])')`)), what + '：没有「提示词」');

  step('卖家在手机上发布：文字带一天有效的下载链接');
  await fill(D, '粗陶杯'); await noPrompt(D, '上架页'); await D.click('#pk'); await D.until('包备好', `!!document.querySelector('#pk-go')`).catch(async e => { console.error(await D.ev(`[...document.querySelectorAll('.err.on, #pkgstatus, [role=status]')].map(x => x.innerText).join(' | ')`), await D.ev(`fetch('/api/images', { method: 'POST', headers: { 'content-type': 'image/jpeg', authorization: 'Bearer ' + JSON.parse(localStorage.getItem('am.session')) }, body: new Uint8Array([1]) }).then(async r => r.status + await r.text())`), D.errs); throw e; }); await D.has('.sheet', '商品包已备好'); await D.shot('x1-ready', 375, 760);
  await D.ev('window.__stop = true'); await D.click('#pk-go'); await sleep(200); ok(await D.ev(`!!document.querySelector('#pk-go') && !document.querySelector('.pubwatch')`), '在分享菜单里取消，停在原处'); await D.ev('window.__stop = false');
  await D.click('#pk-go'); const pub = await D.sent(); ok(pub.how === 'share' && !pub.files.length, '走分享菜单，只发文字'); const url = (pub.text.match(new RegExp(SITE.replace(/[.]/g, '\\.') + '/api/packages/\\S+')) || [])[0];
  const got = await fetch(url), b = Buffer.from(await got.arrayBuffer()); ok(got.status === 200 && b.readUInt32LE(0) === 0x04034b50, '不登录也下载得到商品包'); ok(['seller-product-import --file', 'seller-product-publish --bundle', 'seller-vault-list', '办理方式', 'selling_guide'].every(w => pub.text.includes(w)), '写明先具备什么、怎样征得同意与每一步');
  const n = b.readUInt32LE(18), at = 30 + b.readUInt16LE(26), doc = JSON.parse(b.subarray(at, at + n).toString()); await D.until('进入等待', `!!document.querySelector('.pubwatch')`);
  ok(doc.drafts[0].name === '粗陶杯', '包里就是这一件');

  step('卖家在电脑上发布：复制，商品上架');
  await fill(A, '白瓷杯'); await A.click('#pk'); await A.until('包备好', `!!document.querySelector('#pk-go')`); await A.click('#pk-go'); const c1 = await A.sent(); ok(c1.how === 'copy', '电脑上复制'); await A.has('body', '已复制，粘贴给 AI 助手');
  const u2 = Buffer.from(await (await fetch(c1.text.match(/https?:\S+\/api\/packages\/\S+/)[0])).arrayBuffer()), d2 = JSON.parse(u2.subarray(30 + u2.readUInt16LE(26), 30 + u2.readUInt16LE(26) + u2.readUInt32LE(18)).toString()), put = chain.publish(d2.drafts[0]);
  await A.has('.pubwatch', '核对无误', 25); const id = await A.until('商品号', `fetch('/api/seller/${SELLER}/listings').then(r => r.json()).then(l => l[0] && l[0].item)`); await pass(id); await A.until('进目录', `fetch('/data/catalog.json', { cache: 'no-store' }).then(r => r.json()).then(c => c.items.some(i => i.id === ${J(id)}))`, 25);

  step('买家在苹果手机上付款：主键就是「发给 AI 助手」');
  await I.go('/item.html?id=' + id, `document.querySelector('.payslot button') && !document.querySelector('.payslot button').disabled`); await I.has('.payslot', '发给 AI 助手'); await noPrompt(I, '商品页'); await I.shot('x2-item', 375, 760); await I.ev(`document.querySelector('.payslot button').click()`);
  const buy = await I.sent(); ok(buy.how === 'share' && /eravon:\/\/|https?:\/\//.test(buy.text) && buy.text.includes('buyer-link-pay --link') && buy.text.includes('25 USDC') && buy.text.includes(`${SITE}/orders.html#receipt=<receipt>`) && buy.text.includes('buyer-shipto-send') && !buy.text.includes('--payout'), '付款文字：链接、金额、一步付款、回执与收货地址'); ok(await I.ev(`!document.querySelector('.sheet')`), '一点就发，不出窗');
  await I.ev(`AM.kept.set('refund', ${J(BUYER)})`); await I.ev(`document.querySelector('.payslot button').click()`); ok((await I.sent()).text.includes('--payout ' + BUYER), '设过退款地址的，写进付款步骤'); await I.go('/en/item.html?id=' + id, `document.querySelector('.payslot button') && !document.querySelector('.payslot button').disabled`); await I.ev(`document.querySelector('.payslot button').click()`); const en = await I.sent(); ok(en.text.startsWith('Task: buy') && en.text.includes('/en/orders.html#receipt=') && !/[一-龥]/.test(en.text.replace(/圣山[^\s]*/g, '')), '英文页发英文，链接回到英文页');
  await I.go('/item.html?id=' + id, `document.querySelector('.payslot button') && !document.querySelector('.payslot button').disabled`); for (const want of [true, false]) { await I.ev(`(i => { if (i.checked !== ${want}) i.click(); })(document.querySelector('input[data-digest]'))`); await I.ev(`document.querySelector('.payslot button').click()`); ok((await I.sent()).text.includes('ask_private_ruling') === want, want ? '勾了判决书只公布哈希摘要的，一并交代给 AI' : '没勾的不提'); }
  await D.go('/item.html?id=' + id, `!!document.querySelector('.payslot a')`); ok(await D.ev(`!!document.querySelector('.payslot a.paylink') && [...document.querySelectorAll('.pk.ai')].length > 0`), '安卓手机：主键仍是 Eravon，旁边是「发给 AI 助手」'); await D.shot('x3-droid', 375, 760);

  step('AI 付完款给的链接，在手机上点开就看到这一单');
  const rc = 'eravon-receipt:' + Buffer.from(J({ buyerKey: BUYER, buyerPayout: BUYER, candidate: 0, openBy: Math.floor(Date.now() / 1000) + 3600, prev: '0x' + '0'.repeat(40), sig: '0x' + '33'.repeat(65), termsHash: put.termsHash, v: 'eravon.receipt/1' })).toString('base64url');
  await I.go('/orders.html#receipt=' + rc, `!!document.querySelector('.ocard')`); await I.has('.ocard', '白瓷杯'); await I.has('main', '已通知卖家开案'); ok(!(await I.ev('location.href')).includes('receipt'), '回执不留在地址栏里'); await I.shot('x4-order', 375, 760);
  await A.go('/seller-orders.html', `document.querySelectorAll('[data-rc]').length === 1`); await A.click('#rc-pk'); ok((await A.sent()).text.includes('seller-watch --scan --send true'), '卖家的待开案也一点即发');
  await I.go('/orders.html#receipt=eravon-receipt:xx', `!!document.querySelector('.rcline.bad')`); await I.has('main', '回执格式无效');

  step('订单：先选要办什么，选中即发');
  const order = chain.open(put, rc); await I.go('/orders.html', `!!document.querySelector('.ocard')`); await I.until('开案', `document.querySelector('.ocard .pk.ai') && !document.querySelector('.ocard').innerText.includes('待开案')`, 25);
  await I.click('.ocard .pk.ai'); await I.until('选', `!!document.querySelector('#ai-acts')`); await I.shot('x5-acts', 375, 760); const acts = JSON.parse(await I.ev(`JSON.stringify([...document.querySelectorAll('#ai-acts .opt')].map(x => x.dataset.act))`)); ok(acts.includes('addr') && acts.includes('show'), '可办的：' + acts.join('、'));
  await I.click('#ai-acts [data-act=addr]'); const ad = await I.sent(); ok(ad.text.includes(order) && ad.text.includes('buyer-shipto-send --instance') && ad.text.includes('buyer-settings-messages'), '发收货地址'); await I.until('收起', `!document.querySelector('.sheet')`);
  chain.deliver(order); await I.until('已交付', `document.querySelector('.ocard').innerText.includes('确认期限') || document.querySelector('.ocard').innerText.includes('已交付')`, 25); await I.click('.ocard .pk.ai'); await I.click('#ai-acts [data-act=dispute]'); ok((await I.sent()).text.includes('无论哪种办理方式，都先告诉我费用'), '发起争议一定先问');

  step('账号名下的买家地址：另一台设备自动列出');
  await D.go('/orders.html', `!!document.querySelector('.addrbar')`); ok(!(await D.ev(`!!document.querySelector('.ocard')`)), '还没有'); await D.api('PUT', '/me/buyers/' + BUYER); await D.go('/orders.html', `!!document.querySelector('.ocard')`); await D.has('.ocard', '白瓷杯');

  step('绑定地址：AI 签名，本人在手机上点开它给的链接');
  await I.go('/me.html#security', `!!window.AM.openBind`); await I.ev(`(AM.openBind(a => { window.__bound = a; }), 0)`); await I.until('选', `!!document.querySelector('#bind-ai')`); await I.shot('x6-bind', 375, 760); await I.click('#bind-ai'); await I.until('等', `!!document.querySelector('#bind-open')`); await I.has('.sheet', '在本浏览器中打开'); await I.shot('x7-wait', 375, 760); await I.click('#bind-open');
  const sg = await I.sent(), link = new URL(sg.text.match(/eravon:\/\/login\S+?(?=["\s])/)[0].replace('eravon://login', 'https://x.test/')); ok(sg.text.includes('buyer-login-sign --link') && sg.text.includes('不要自己打开'), '签名步骤');
  const back = Buffer.from(link.searchParams.get('back'), 'base64url').toString();
  const made = JSON.parse(await I.ev(`(async () => { const k = await AMKeys.generate(), h = AMKeys.hex(new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(${J(back)})))); const text = ['eravon.login/1', 'site:' + location.hostname, 'address:' + k.address, 'nonce:${link.searchParams.get('n')}', 'expires:${link.searchParams.get('x')}', 'back:' + h.replace(/^0x/, '')].join('\\n'); return JSON.stringify({ a: k.address, s: await AMKeys.signPersonal(k.priv, text) }); })()`));
  await I.go(back.slice(SITE.length) + (back.includes('?') ? '&' : '?') + `eravon_status=login&eravon_address=${made.a}&eravon_seat=buyer&eravon_proof=${made.s}`, `!!document.querySelector('.pmark.ok')`); ok((await I.api('GET', '/me')).body.proven.includes(made.a), '绑上了');

  step('隐私报价那样的包：能分享文件的连文件一起发，不能的下载并复制；链接不外给');
  for (const [t, how] of [[D, 'share'], [A, 'copy']]) { await t.ev(`AM.toAI('x', [{ name: 'a.zip', blob: new Blob(['x']) }])`); const x = await t.sent(); ok(x.how === how && (how === 'share' ? x.files.join() === 'a.zip' : (await t.ev('window.__saved.join()')) === 'a.zip'), how === 'share' ? '文件与文字一起分享' : '文件下载、文字复制'); }

  step('其余几处'); await A.go('/start.html#agent', `!!document.querySelector('#deploy')`); await noPrompt(A, '上手页'); await A.shot('x8-start'); await A.click('#deploy'); ok((await A.sent()).text.includes('buyer-vault-init'), '买家席安装步骤'); await A.go('/seller-start.html#agent', `!!document.querySelector('#deploy')`); await A.click('#deploy'); ok((await A.sent()).text.includes('seller-vault-init'), '卖家席安装步骤');
  await A.go('/seller-orders.html', `!!document.querySelector('.pk.ai')`); await A.shot('x9-sorders'); await A.ev(`localStorage.setItem('am.region', JSON.stringify('CN'))`); await A.go('/item.html?id=' + id, `!!document.querySelector('.payslot a')`); await A.shot('x10-item');
  for (const t of [A, I, D]) ok(!t.errs.length, '页面没有报错 ' + t.errs.join(' '));
  ok(!rough.length, '排版 ' + rough.join('；')); code = 0; console.log('全部通过');
} catch (e) { console.error(e); } finally { kill(); await env.stop(); process.exit(code); }
