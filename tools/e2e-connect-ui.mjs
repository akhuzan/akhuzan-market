#!/usr/bin/env node
// 验收：接入 AI，从界面走到底。环境由 tools/buying-env.mjs 起（本机模拟链加一台临时服务器），不联网。
//
//   node tools/e2e-connect-ui.mjs [--bin <akhuzan-market>] [--shots <存截图的目录>]
//
// 接入页的几节与各家的添加步骤；同意书：没登录、选哪一档、绑定店铺、同意、取消、认不得的应用、过期；
// 同意之后真的拿到令牌、调得到工具；已接入的列表与断开；选图页；代理令牌
import http from 'node:http';
import { createHash, randomBytes } from 'node:crypto';
import { join } from 'node:path';
import { start, REPO, SELLER } from './buying-env.mjs';
import { browser, step, ok } from './ui-tab.mjs';

const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; }, J = JSON.stringify;
const env = await start({ port: 20000 + process.pid % 20000 * 2, bin: arg('--bin', join(REPO, 'target/debug/akhuzan-market')) }), SITE = env.site;
const { tab, rough, kill } = browser(SITE, arg('--shots'));

/* 一个电脑上的 AI 程序：登记自己、把浏览器送去同意书、在本机端口上等回来的代码 */
const waiting = []; const back = http.createServer((q, r) => { const u = new URL(q.url, 'http://x'); r.end('<title>ok</title>done'); if (u.pathname === '/callback') waiting.shift()?.(Object.fromEntries(u.searchParams)); });
await new Promise(r => back.listen(0, 'localhost', r)); const CB = `http://localhost:${back.address().port}/callback`;
const post = (p, b, h = {}) => fetch(SITE + p, { method: 'POST', headers: { 'content-type': 'application/json', ...h }, body: J(b) });
const client = (await (await post('/oauth/register', { client_name: 'Claude Code', redirect_uris: ['http://localhost/callback'] })).json()).client_id;
async function ask(redirect = CB) {
  const verifier = randomBytes(32).toString('base64url'), q = new URLSearchParams({ response_type: 'code', client_id: client, redirect_uri: redirect, state: 's1', code_challenge: createHash('sha256').update(verifier).digest('base64url'), code_challenge_method: 'S256', resource: SITE + '/mcp' });
  const r = await fetch(`${SITE}/oauth/authorize?${q}`, { redirect: 'manual', headers: { 'accept-language': 'zh-CN' } });
  return { verifier, page: r.headers.get('location'), came: new Promise(r => waiting.push(r)) };
}
const take = async (a, code) => (await fetch(SITE + '/oauth/token', { method: 'POST', body: new URLSearchParams({ grant_type: 'authorization_code', code, client_id: client, redirect_uri: CB, code_verifier: a.verifier }) })).json();
const rpc = async (token, method, params = {}) => (await post('/mcp', { jsonrpc: '2.0', id: 1, method, params }, { authorization: 'Bearer ' + token })).json();
const call = async (token, name, args = {}) => { const v = await rpc(token, 'tools/call', { name, arguments: args }); return JSON.parse(v.result.content[0].text); };

let code = 1;
try {
  const A = await tab(), B = await tab(), speaks = (T, acceptLanguage) => T.cdp('Emulation.setUserAgentOverride', { userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36', acceptLanguage });
  await speaks(A, 'zh-CN'); await speaks(B, 'zh-Hans-DE,de;q=0.9');
  await A.signUp({ nickname: '南山杂货' });

  step('接入页');
  await A.go('/connect-ai.html', `!!document.querySelector('#ai-none')`);
  ok((await A.text('#ai-addr')) === SITE + '/mcp', '接入地址是本站的 /mcp');
  ok((await A.ev(`[...document.querySelectorAll('.seg [role=tab]')].map(b => b.textContent).join()`)) === 'ChatGPT,Grok Bot,Gemini,Claude,Antigravity,其他', '次序：ChatGPT、Grok Bot、Gemini、Claude、Antigravity、其他'); await A.shot('c1-set'); await A.shot('c1-set', 375, 800);
  for (const [k, w] of [['chatgpt', 'Add custom MCP server'], ['grok', 'Remote HTTPS'], ['gemini', 'Add a custom app'], ['claude', '自定义连接器'], ['antigravity', '授权码'], ['other', 'Authorization: Bearer']]) { await A.click(`.seg [data-k=${k}]`); await A.has('.aiway', w); if (['grok', 'gemini', 'antigravity'].includes(k)) { await A.shot('c1-' + k); await A.shot('c1-' + k, 375, 800); } }
  await A.shot('c2-other', 375, 800); await A.has('#ai-eravon', '经桌面 App 操作');

  step('同意书：没登录先登录，没选不能同意');
  let a = await ask(); ok(a.page.startsWith('/connect-ai.html?r='), '送到中文的同意书');
  await B.go('/en' + a.page, `location.pathname === '/connect-ai.html' && !!document.querySelector('.askai')`); ok(true, '经 AI 那边转了一手、落到英文页的，照浏览器的语言换回中文');
  await B.go(a.page, `!!document.querySelector('.askai')`); await B.has('.askai h1', '程序「Claude Code」请求接入'); ok(await B.ev(`!!document.querySelector('#ai-login') && document.querySelector('#ai-yes').disabled`), '没登录：请先登录，不能同意'); await B.shot('c3-login'); await B.shot('c3-login', 375, 800);
  await A.go(a.page, `!!document.querySelector('.askai')`); await A.has('.askai .box', '南山杂货'); ok(await A.ev(`document.querySelector('#ai-yes').disabled`), '没选允许它做什么，不能同意'); await A.shot('c4-ask'); await A.shot('c4-ask', 375, 800);

  step('替我办事：顺手绑好店铺地址，同意之后真的接上');
  await A.click('input[value=acts]'); await A.has('#ai-shop', '尚未绑定'); await A.click('#ai-bind'); await A.set({ '.sheet .bindform input': SELLER }); await A.click('.sheet .bindform .btn.primary'); await A.until('绑好', `!document.querySelector('.sheet') && !document.querySelector('#ai-bind')`); await A.shot('c5-acts'); await A.shot('c5-acts', 375, 800);
  await A.click('#ai-yes'); let got = await a.came; ok(got.state === 's1' && got.iss === SITE && got.code, '浏览器回到那个程序，带着代码');
  let t = await take(a, got.code); ok(t.scope === 'read act' && t.refresh_token, '换到令牌');
  const me = await call(t.access_token, 'my_shop'); ok(me.shop.name === '南山杂货' && me.shop.sellerAddresses[0] === SELLER, '工具替这个账号办事');
  await A.go('/connect-ai.html', `!!document.querySelector('[data-con]')`); await A.has('#ai-list', '替我办事'); await A.shot('c6-connected'); await A.shot('c6-connected', 375, 800);
  await A.go('/me.html', `/1/.test((document.querySelector('#ai-count') || {}).textContent)`); await A.has('#ai-entry', '已接入 1 个'); ok(await A.ev(`document.querySelectorAll('#ai-entry svg').length`) === 1, '这张卡片只有箭头，机器人头只归 AI 客服'); await A.shot('c6-me'); await A.shot('c6-me', 375, 800); await A.click('#ai-entry'); await A.until('点进接入页', `!!document.querySelector('[data-con]')`);
  await A.go('/me.html#security', `!!document.querySelector('.acctmain .box')`); ok(await A.ev(`!document.querySelector('#ai-entry')`), '「安全」里不再有这一行');

  step('选图页：不用登录，传完 AI 就取得到');
  const link = await call(t.access_token, 'add_pictures'); const p = new URL(link.pageZh); await B.go(p.pathname + p.search, `!!document.querySelector('#ph-pick')`); await B.shot('c7-photos', 375, 800);
  await B.ev(`(async () => { const dt = new DataTransfer(); for (const c of ['#a33', '#3a3', '#33a']) { const v = document.createElement('canvas'); v.width = 2000; v.height = 1500; const x = v.getContext('2d'); x.fillStyle = c; x.fillRect(0, 0, 2000, 1500); dt.items.add(new File([await new Promise(r => v.toBlob(r, 'image/png'))], 'p.png', { type: 'image/png' })); } dt.items.add(new File(['x'], 'bad.png', { type: 'image/png' })); const i = document.querySelector('#ph-in'); i.files = dt.files; i.dispatchEvent(new Event('change')); })()`);
  await B.has('#photos', '已上传 3 张'); await B.has('#photos .err', '1 张无法读取'); await B.shot('c8-photos'); await B.shot('c8-photos', 375, 800);
  const pics = await call(t.access_token, 'add_pictures', { key: link.key }); ok(pics.pictures.length === 3, 'AI 取到三张');
  await B.go('/photos.html?k=00', `!!document.querySelector('.paid')`); await B.has('#photos', '该链接已过期');

  step('各家用自己的名字，写明内容发给哪家公司');
  const reg = async u => (await (await post('/oauth/register', { client_name: 'x', redirect_uris: [u] })).json()).client_id;
  for (const [name, who, u] of [['ChatGPT', 'OpenAI', 'https://chatgpt.com/connector/oauth/abc'], ['Grok', 'SpaceXSI (xAI)', 'https://grok.com/connectors-oauth-exchange-code/'], ['Gemini', 'Google', 'https://oauth-redirect.googleusercontent.com/r/user_bound_custom-mcp-1-x'], ['Antigravity', 'Google', 'https://antigravity.google/oauth-callback'], ['Claude', 'Anthropic', 'https://claude.ai/api/mcp/auth_callback']]) {
    const q = new URLSearchParams({ response_type: 'code', client_id: await reg(u), redirect_uri: u, state: 's', code_challenge: createHash('sha256').update('v'.repeat(50)).digest('base64url'), code_challenge_method: 'S256' }), r = await fetch(`${SITE}/oauth/authorize?${q}`, { redirect: 'manual', headers: { 'accept-language': 'zh' } });
    await A.go(r.headers.get('location'), `!!document.querySelector('.askai')`); await A.has('.askai h1', name + ' 请求接入你的账号'); await A.has('.asknotes', '会发给 ' + who); }
  await A.shot('c11-maker');

  step('断开：再点一次才断，断了令牌随即失效');
  await A.go('/connect-ai.html', `!!document.querySelector('[data-con]')`); await A.click('[data-con] .btn'); await A.has('[data-con]', '再点一次断开'); await A.click('[data-con] .btn'); await A.until('断开', `!!document.querySelector('#ai-none')`); ok((await post('/mcp', { jsonrpc: '2.0', id: 1, method: 'ping' }, { authorization: 'Bearer ' + t.access_token })).status === 401, '令牌随即失效');

  step('只看；取消；认不得的应用；用过的请求');
  a = await ask(); await A.go(a.page, `!!document.querySelector('.askai')`); await A.click('input[value=reads]'); ok(await A.ev(`!document.querySelector('#ai-shop')`), '只看不问店铺地址'); await A.click('#ai-yes'); got = await a.came; t = await take(a, got.code); ok(t.scope === 'read', '只看的令牌');
  const names = (await rpc(t.access_token, 'tools/list')).result.tools.map(x => x.name); ok(names.includes('my_orders') && !names.includes('send_message'), '工具里没有会改动的');
  await A.go(a.page, `!!document.querySelector('.paid')`); await A.has('.paid', '已过期');
  a = await ask(); await A.go(a.page, `!!document.querySelector('.askai')`); await A.click('#ai-no'); got = await a.came; ok(got.error === 'access_denied' && !got.code, '取消：告诉程序没有同意');
  const bad = await ask('https://evil.example/cb'); await A.go(bad.page, `!!document.querySelector('.paid')`); await A.has('.paid', '无法接入该应用'); await A.shot('c9-bad'); await A.shot('c9-bad', 375, 800);

  step('代理令牌：给不能打开浏览器的 AI');
  await A.go('/connect-ai.html', `!!document.querySelector('#tk-new')`); await A.click('#tk-new'); await A.set({ '#tk-label': '服务器' }); await A.click('#tk-make'); await A.until('新的一行显示全文', `!!document.querySelector('.tkv.open')`); const tok = (await A.text('.tkv.open')).trim(); ok((await call(tok, 'my_account')).nickname === '南山杂货', '放进请求头就能用'); await A.has('.tkl', '服务器'); await A.shot('c10-token'); await A.shot('c10-token', 375, 800);
  const shut = `amk_••••••••${tok.slice(-4)}`; await A.click('[data-act=show]'); await A.until('遮住', `document.querySelector('.tkv').textContent === ${J(shut)}`); await A.ev(`window.__c = ''; navigator.clipboard.writeText = async t => { window.__c = t; }`); await A.click('[data-act=copy]'); await A.until('遮着也能复制', `window.__c === ${J(tok)}`); await A.click('[data-act=show]'); await A.until('再显示', `document.querySelector('.tkv.open').textContent === ${J(tok)}`);
  await A.click('#tk-new'); await A.click('#tk-make'); await A.until('没填用途的有序号', `document.querySelectorAll('.tkl li').length === 2 && document.querySelector('.tkl').innerText.includes('令牌 1')`); ok(await A.ev(`document.querySelectorAll('.tkv.open').length === 1`), '只有新建的那枚开着');
  await A.go('/connect-ai.html', `document.querySelectorAll('.tkl li').length === 2`); ok(await A.ev(`!document.querySelector('.tkv.open') && document.querySelectorAll('.tkv').length === 2`), '重新打开都是遮住的'); for (const g of ['en', 'es', 'ar', 'fr', 'id']) { await A.go(`/${g}/connect-ai.html`, `document.querySelectorAll('.tkl li').length === 2`); await A.ev(`document.querySelector('[data-act=show]').click()`); ok(await A.ev(`document.querySelector('.tkl').getBoundingClientRect().top - document.querySelector('#tk-new').getBoundingClientRect().bottom >= 10`), '按键与列表不贴在一起 ' + g); await A.shot('c11-' + g); await A.shot('c11-' + g, 375, 800); } await A.go('/connect-ai.html', `document.querySelectorAll('.tkl li').length === 2`);
  await A.click('[data-act=revoke]'); await A.has('.tkl', '再点一次吊销'); ok((await A.ev(`document.querySelectorAll('.tkl li').length`)) === 2, '点一下还在'); await A.click('.tka .danger'); await A.until('吊销了一枚', `document.querySelectorAll('.tkl li').length === 1`); ok(await A.ev(`Object.keys(JSON.parse(localStorage.getItem('am.tokens')).v).length === 1`), '本机的原文一起丢掉');
  await A.ev(`(async () => { const s = localStorage.getItem('am.session'); AM.dropRecords(); return !!s; })()`); ok(await A.ev(`localStorage.getItem('am.tokens') === null`), '退出登录时清掉的里面有它'); await A.go('/connect-ai.html', `!!document.querySelector('.tkl')`); await A.has('.tkno', '本机没有保存原文'); ok(await A.ev(`!document.querySelector('[data-act=copy]') && !!document.querySelector('[data-act=revoke]')`), '没有原文的只能吊销'); await A.shot('c12-gone', 375, 800);
  ok(!A.errs.length && !B.errs.length, '页面没有脚本错误 ' + A.errs.concat(B.errs).join('\n')); ok(!rough.length, '版面没有毛边 ' + rough.join('\n'));
  console.log('\n接入 AI 全检通过'); code = 0;
} catch (e) { console.error(e); } finally { kill(); back.close(); await env.stop?.(); process.exit(code); }
