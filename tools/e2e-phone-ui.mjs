#!/usr/bin/env node
// 验收：在手机浏览器里用钱包 app 登录与绑定地址。两个互不相通的浏览器：一个是手机的，一个是钱包 app 自带的（里面有假钱包）。
//
//   node tools/e2e-phone-ui.mjs --site http://localhost:8750 [--shots <存截图的目录>]
import { browser, step, ok } from './ui-tab.mjs';

const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const SITE = arg('--site', 'http://localhost:8750'), J = JSON.stringify, { tab, kill, rough } = browser(SITE, arg('--shots'));
const UA = { ios: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1', droid: 'Mozilla/5.0 (Linux; Android 15; Pixel 9) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36' };
let code = 1;
try {
  const P = await tab(), W = await tab();
  await P.cdp('Emulation.setUserAgentOverride', { userAgent: UA.ios }); await W.cdp('Emulation.setUserAgentOverride', { userAgent: UA.ios });
  await P.cdp('Page.addScriptToEvaluateOnNewDocument', { source: `window.__went = []; window.__copied = []; document.addEventListener('click', e => { const a = e.target.closest && e.target.closest('a.opt, .acts a'); if (a) { e.preventDefault(); __went.push(a.href); } }, true); if (navigator.clipboard) navigator.clipboard.writeText = async t => { __copied.push(t); };` });
  /* 钱包 app 的浏览器：打开给它的网址，点一次，答应连接与签名 */
  const wallet = async (url, { ip, no } = {}) => {
    await W.cdp('Network.enable'); await W.cdp('Network.setExtraHTTPHeaders', { headers: ip ? { 'x-visitor': ip } : {} });
    await W.cdp('Page.navigate', { url: 'about:blank' }); await W.cdp('Page.navigate', { url });
    await W.until('签名页', `location.pathname === '/wallet.html' && !!document.querySelector('#go') && !!document.querySelector('#go').textContent`);
    ok(!(await W.ev('location.href')).includes('h='), '编号不留在地址栏里');
    await W.cdp('Runtime.evaluate', { awaitPromise: true, expression: `import('/keys.js').catch(() => {}).then(() => 0)` });
    await W.ev(`(async () => { if (!window.AMKeys) await new Promise(r => { const s = document.createElement('script'); s.src = '/keys.js'; s.onload = r; document.head.append(s); }); window.k = window.k || await AMKeys.generate(); window.asked = []; window.ethereum = { request: async ({ method, params }) => { if (method === 'eth_requestAccounts') return [k.address]; asked.push(new TextDecoder().decode(AMKeys.unhex(params[0]))); if (${!!no} && asked.length === 1) throw { code: 4001 }; return AMKeys.signPersonal(k.priv, asked.at(-1)); } }; })()`);
    return W.ev('k.address');
  };
  /* 钱包里显示的六位数字，填进发起的那一页 */
  const shown = () => W.ev(`document.querySelector('#code').textContent.replace(/\\D/g, '')`), type = (T, v) => T.ev(`(() => { const i = document.querySelector('#ph-code'); i.value = ${J(v)}; i.dispatchEvent(new Event('input')); })()`), fill = async T => { const n = await shown(); await T.until('要填数字', `!!document.querySelector('#ph-code')`); ok(!(await T.ev(`!!window.__bound`)), '没填就不算'); await type(T, n); return n; };
  const open = () => P.ev('AM.openLogin()'), went = () => P.ev('__went.at(-1)');

  step('手机浏览器：登录框里能选钱包 app');
  await P.go('/'); await open(); await P.click('#lg-wallet'); await P.has('.sheet', '选择钱包');
  const names = await P.ev(`[...document.querySelectorAll('.wapps b')].map(b => b.textContent)`); ok(J(names) === J(['MetaMask', 'OKX Wallet', 'Trust Wallet', 'Bitget Wallet', 'Base', 'TokenPocket', 'imToken', '其他钱包']), names.join('、'));
  await P.shot('p1-pick', 375, 760);
  const links = await P.ev(`[...document.querySelectorAll('.wapps a')].map(a => a.href)`), page = await P.ev(`JSON.parse(localStorage.getItem('am.phone'))`), url = `${SITE}/w/${page.id}`;
  const deep = decodeURIComponent(new URL(links[1]).searchParams.get('deeplink').split('dappUrl=')[1]);
  ok(links[0] === 'https://link.metamask.io/dapp/' + url.replace(/^https?:\/\//, '') && deep === url && [2, 3, 4, 6].every(i => decodeURIComponent(links[i]).endsWith('=' + url)) && JSON.parse(decodeURIComponent(links[5].split('params=')[1])).url === url, '每一家的链接都指到这一次的签名页');
  await P.ev(`document.querySelector('.wapps a').click()`); await P.has('.sheet', '等待签名'); ok(await went() === links[0], '点了就去那个钱包'); await P.shot('p2-wait', 375, 760);

  step('在钱包里取消一次，再签；原页填六位数字登录，同一个网络也要填');
  const a = await wallet(url, { no: true }); await W.shot('p3-wallet', 375, 760); await W.click('#go'); await W.has('main', '可以再点一次'); await W.click('#go'); await W.has('main', '切回浏览器'); ok((await W.ev(`document.querySelector('#back').href`)) === 'x-safari-' + SITE.replace(/^http:/, 'https:') + '/signin.html?phone=1&c=' + await shown(), '一枚键回到 Safari');
  ok((await W.ev('asked[1]')).startsWith(new URL(SITE).host + ' wants you to sign in'), '签的是登录文字'); await W.shot('p4-signed', 375, 760);
  ok(!(await P.ev(`!!JSON.parse(localStorage.getItem('am.session') || 'null')`)), '没填数字，没有登录'); await fill(P); await P.until('登录成功', `!!JSON.parse(localStorage.getItem('am.session') || 'null')`); const who = await P.api('GET', '/me'); ok(who.body.address === a, '账号就是钱包地址'); ok(!(await P.ev(`localStorage.getItem('am.phone')`)), '用过的编号不留');

  step('钱包跳回来：浏览器新开一页，领走登录，回到原来那一页');
  const opened = async (ua, want, pre, via) => { const T = await tab(); await T.cdp('Emulation.setUserAgentOverride', { userAgent: ua }); await T.go(pre || '/agents.html?to=JP'); if (pre) await T.ev(`AM.backTo = 'grok'`); await T.ev('AM.openLogin()'); await T.click('#lg-wallet'); await T.until('选钱包', `!!document.querySelector('.wapps a')`); await T.ev(`document.addEventListener('click', e => { if (e.target.closest('.wapps a')) e.preventDefault(); }, true); document.querySelector('.wapps a').click()`); await T.has('.sheet', '等待签名'); const u = `${SITE}/w/${await T.ev(`JSON.parse(localStorage.getItem('am.phone')).id`)}`, who = await wallet(u, via); await W.click('#go'); await W.until('回去的键', `!!document.querySelector('#back')`); const href = await W.ev(`document.querySelector('#back').getAttribute('href')`); ok(href.startsWith(want), href.slice(0, 120)); return { T, who }; };
  const droid = await opened(UA.droid, 'intent://' + new URL(SITE).host + '/signin.html?phone=1&c='); await droid.T.cdp('Page.navigate', { url: SITE + '/signin.html?phone=1&c=' + await shown() });
  await droid.T.until('回到原来那一页', `location.pathname === '/agents.html' && location.search === '?to=JP' && !!JSON.parse(localStorage.getItem('am.session') || 'null')`, 20); ok((await droid.T.api('GET', '/me')).body.address === droid.who, '登录的就是签名的地址');
  const grok = await opened(UA.ios, 'grokbot://', '/connect-ai.html'); await W.has('main', '左上角'); await W.shot('p4-grok', 375, 760); await fill(grok.T); await grok.T.until('授权页接着登录', `!!JSON.parse(localStorage.getItem('am.session') || 'null')`); ok(!W.errs.length, '安全策略没有拦下跳转 ' + W.errs);
  await P.go('/signin.html?phone=1', `location.pathname !== '/signin.html' || !!document.querySelector('#signin h1')`);

  step('绑定另一个地址');
  await P.go('/'); await P.ev(`window.__bound = ''; AM.openBind(a => { window.__bound = a; })`); await P.click('#bind-wallet'); await P.click('#ph-copy'); await P.has('.sheet', '再次复制链接'); await P.shot('p5-bind', 375, 760);
  const b = await wallet(await P.ev('__copied.at(-1)')); await W.has('main', '把这个地址绑定到你的账号'); await W.click('#go'); await W.has('main', '签好了'); await W.has('main', `这个地址会绑到账号 ${a.slice(0, 6)}…${a.slice(-4)}`); await W.shot('p5-whose', 375, 760); await fill(P); await P.until('绑定好', `window.__bound === ${J(b)}`); ok((await P.api('GET', '/me')).body.proven.includes(b), '绑进了账号');

  step('等的时候原页被系统收掉：回来接着登录');
  await P.ev('AM.logout()'); await P.go('/'); await open(); await P.click('#lg-wallet'); await P.click('.wapps a'); const u3 = `${SITE}/w/${await P.ev(`JSON.parse(localStorage.getItem('am.phone')).id`)}`;
  await P.cdp('Page.navigate', { url: 'about:blank' }); const c = await wallet(u3); await W.click('#go'); await W.has('main', '签好了'); await P.go('/'); await P.until('接着填', `!!document.querySelector('#ph-code')`); await type(P, await shown()); await P.until('接着登录', `!!JSON.parse(localStorage.getItem('am.session') || 'null')`); ok((await P.until('账号', `fetch('/api/me', { headers: { authorization: 'Bearer ' + JSON.parse(localStorage.getItem('am.session')) } }).then(r => r.json()).then(v => v.address)`)) === c, '回来就登录好了');

  {
    step('两边不在同一个网络：钱包显示六位数字，在 Grok Bot 的授权窗口里填');
    const far = { ip: '198.51.100.9' }, signedIn = T => T.ev(`!!JSON.parse(localStorage.getItem('am.session') || 'null')`);
    const G = await opened(UA.ios, 'grokbot://', '/connect-ai.html', far), n = await shown(); ok(/^\d{6}$/.test(n), '钱包里有六位数字'); await W.has('main', '左上角'); await W.shot('p6-code', 375, 760);
    await G.T.until('要填数字', `!!document.querySelector('#ph-code')`); ok(!(await signedIn(G.T)), '没填就没有登录'); await G.T.shot('p6-type', 375, 760);
    await type(G.T, n === '000000' ? '000001' : '000000'); await G.T.has('.sheet', '数字不对'); await G.T.shot('p6-wrong', 375, 760); await type(G.T, n); await G.T.until('登录好', `!!JSON.parse(localStorage.getItem('am.session') || 'null')`); ok((await G.T.api('GET', '/me')).body.address === G.who, '登录的就是签名的地址');

    step('两边不在同一个网络：跳回浏览器的链接自带数字');
    const B = await opened(UA.ios, 'x-safari-', null, far), m = await shown(), to = await W.ev(`document.querySelector('#back').getAttribute('href')`); ok(to.endsWith('/signin.html?phone=1&c=' + m), '链接带着数字');
    await B.T.cdp('Page.navigate', { url: SITE + '/signin.html?phone=1&c=' + m }); await B.T.until('回到原来那一页', `location.pathname === '/agents.html' && !!JSON.parse(localStorage.getItem('am.session') || 'null')`, 20);

    step('两边不在同一个网络：原页重新载入的，接着填');
    const R = await opened(UA.ios, 'x-safari-', null, far), x = await shown(); await R.T.go('/'); await R.T.until('接着填', `!!document.querySelector('#ph-code')`); await type(R.T, x); await R.T.until('登录好', `!!JSON.parse(localStorage.getItem('am.session') || 'null')`);
    await W.ev(`document.documentElement.dir`);
  }

  step('别的语言与安卓');
  for (const l of ['en', 'es', 'ar', 'fr', 'id']) { const T = await tab(); await T.cdp('Emulation.setUserAgentOverride', { userAgent: UA.droid }); await T.go(`/${l}/`); await T.ev('AM.openLogin()'); await T.click('#lg-wallet'); await T.until('选钱包', `!!document.querySelector('#ph-copy')`); await T.shot('p7-' + l, 344, 760); await T.click('#ph-copy'); await T.until('等', `!!document.querySelector('#ph-wait')`); await T.shot('p8-' + l, 344, 760); ok(!T.errs.length, l + '：没有脚本错误 ' + T.errs); }
  ok(!P.errs.length && !W.errs.length, '没有脚本错误 ' + P.errs + W.errs); ok(!rough.length, '截图没有毛边 ' + rough.join('；'));
  code = 0;
} catch (e) { console.error(e.message); } finally { kill(); }
process.exit(code);
