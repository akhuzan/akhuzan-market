#!/usr/bin/env node
// 验收：账号这一面的几样，从界面走到底：通知（浏览器推送、Telegram）与买家头像。
//
//   node tools/e2e-account-ui.mjs [--bin target/release/akhuzan-market] [--shots <目录>] [--no-fcm]
//
// 自己起一台样张模式的服务器（示例数据拷到临时目录，不动仓库里的），旁边起一个假的 Bot API 与假的推送服务。
// 浏览器推送走真的一遍：无头 Chrome 向它自己的推送服务订阅，服务器把测试通知加密后发到那个地址，
// service worker 收到并显示。订阅要连得上浏览器厂商的推送服务；连不上或带了 --no-fcm 时改走假的推送服务，
// 由脚本解开密文核对，再把同样的内容经调试口递给 service worker。
import { spawn, execFileSync } from 'node:child_process';
import { readFileSync, writeFileSync, mkdirSync, cpSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { createECDH, createDecipheriv, hkdfSync, randomBytes } from 'node:crypto';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { runInNewContext } from 'node:vm';
import { CHROME, temp } from './temp.mjs';

const REPO = dirname(dirname(fileURLToPath(import.meta.url)));
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const BIN = arg('--bin', join(REPO, 'target/release/akhuzan-market')), SHOTS = arg('--shots'), NO_FCM = process.argv.includes('--no-fcm');
const sleep = ms => new Promise(r => setTimeout(r, ms));
const step = m => console.log('·', m);
const ok = (c, m) => { if (!c) { console.error('FAILED:', m); throw new Error(m); } console.log('  ✓', m); };
const b64u = b => Buffer.from(b).toString('base64url');

// ---- 假的推送服务与 Bot API：记下收到的，getUpdates 把排着的更新交出去一次
const seen = { pushes: [], sent: [], updates: [] };
const mock = createServer((req, res) => {
  const chunks = [];
  req.on('data', c => chunks.push(c));
  req.on('end', async () => {
    const body = Buffer.concat(chunks);
    if (req.url.startsWith('/push/')) { seen.pushes.push({ path: req.url, headers: req.headers, body }); res.writeHead(201).end(); return; }
    const method = req.url.split('/').pop();
    res.setHeader('content-type', 'application/json');
    if (method === 'getUpdates') { const got = seen.updates.splice(0); if (!got.length) await sleep(300); res.end(JSON.stringify({ ok: true, result: got })); return; }
    seen.sent.push(JSON.parse(body.toString() || '{}')); res.end(JSON.stringify({ ok: true, result: {} }));
  });
});
await new Promise(r => mock.listen(0, '127.0.0.1', r));
const MOCK = `http://127.0.0.1:${mock.address().port}`;

/* RFC 8291：订阅方解开一条推送。脚本自己当一回订阅方，核对服务器发的是什么 */
function openPush(body, ecdh, auth) {
  const salt = body.subarray(0, 16), asPub = body.subarray(21, 86), sealed = body.subarray(86);
  const shared = ecdh.computeSecret(asPub);
  const ikm = Buffer.from(hkdfSync('sha256', shared, auth, Buffer.concat([Buffer.from('WebPush: info\0'), ecdh.getPublicKey(), asPub]), 32));
  const cek = Buffer.from(hkdfSync('sha256', ikm, salt, Buffer.from('Content-Encoding: aes128gcm\0'), 16));
  const nonce = Buffer.from(hkdfSync('sha256', ikm, salt, Buffer.from('Content-Encoding: nonce\0'), 12));
  const d = createDecipheriv('aes-128-gcm', cek, nonce);
  d.setAuthTag(sealed.subarray(sealed.length - 16));
  const plain = Buffer.concat([d.update(sealed.subarray(0, sealed.length - 16)), d.final()]);
  return JSON.parse(plain.subarray(0, plain.lastIndexOf(2)).toString());
}

// ---- 一台自己的服务器：样张模式，示例数据拷一份
const work = temp('akhuzan-acct-');
cpSync(join(REPO, 'sample/data'), join(work, 'data'), { recursive: true });
const port = 8800 + Math.floor(Math.random() * 150), SITE = `http://127.0.0.1:${port}`;
writeFileSync(join(work, 'config.toml'), `listen = "127.0.0.1:${port}"
data_dir = ${JSON.stringify(join(work, 'data'))}
web_dir = ${JSON.stringify(join(REPO, 'web'))}
site_origin = "${SITE}"
secret = "${randomBytes(32).toString('hex')}"
sample = true
[notify]
contact = "mailto:test@example.org"
push_hosts = ["${MOCK}"]
[telegram]
bot = "akhuzan_test_bot"
token = "123456:${'A'.repeat(35)}"
api = "${MOCK}"
`);
const server = spawn(BIN, ['--config', join(work, 'config.toml'), 'run'], { stdio: 'ignore' });
const prof = temp('akhuzan-ui-');
const dport = 9400 + Math.floor(Math.random() * 400);
const chrome = spawn(CHROME, ['--headless=new', `--remote-debugging-port=${dport}`, `--user-data-dir=${prof}`, '--no-first-run', '--no-default-browser-check', '--window-size=1280,1000', 'about:blank'], { stdio: 'ignore' });
let code = 1;
try {
  for (let i = 0; i < 200; i++) { try { if ((await fetch(SITE + '/api/health')).ok) break; } catch (e) { } await sleep(200); }
  let list = null;
  for (let i = 0; i < 200 && !list; i++) { await sleep(200); try { list = await (await fetch(`http://127.0.0.1:${dport}/json/list`)).json(); } catch (e) { } }
  const ws = new WebSocket(list.find(t => t.type === 'page').webSocketDebuggerUrl);
  await new Promise(r => ws.onopen = r);
  let id = 0; const waiting = new Map();
  const regs = [];
  ws.onmessage = m => { const d = JSON.parse(m.data); if (d.method === 'ServiceWorker.workerRegistrationUpdated') regs.push(...d.params.registrations); if (d.id && waiting.has(d.id)) { waiting.get(d.id)(d); waiting.delete(d.id); } };
  const cdp = (method, params = {}) => new Promise(r => { const i = ++id; waiting.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
  const ev = async expr => { const r = await cdp('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true }); if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 600)); return r.result.result.value; };
  const go = async path => { await cdp('Page.navigate', { url: SITE + path }); await sleep(1500); await until(path, () => ev(`document.readyState === 'complete' && !!window.AM && !!window.AMKeys`).catch(() => false)); };
  const shot = async name => { if (!SHOTS) return; mkdirSync(SHOTS, { recursive: true }); const s = await cdp('Page.captureScreenshot', { format: 'png' }); writeFileSync(join(SHOTS, name + '.png'), Buffer.from(s.result.data, 'base64')); };
  const until = async (what, f, secs = 30) => { const t = Date.now(); for (;;) { const v = await f(); if (v) return v; if (Date.now() - t > secs * 1000) throw new Error('等不到：' + what); await sleep(250); } };
  const text = sel => ev(`(document.querySelector(${JSON.stringify(sel)}) || {}).innerText || ''`);
  const click = sel => ev(`document.querySelector(${JSON.stringify(sel)}).click()`);
  /* 登录：一把只用于这次验收的钥，在页面里签登录的那段话 */
  const signIn = () => ev(`(async () => {
    const K = window.AMKeys, key = await K.keyFromWords((await K.entropyToWords(await K.newEntropy())).join(' '));
    const post = (p, b) => fetch('/api' + p, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(b) }).then(r => r.json());
    const ch = await post('/auth/challenge', { address: key.address });
    const r = await post('/auth/login', { address: key.address, nonce: ch.nonce, signature: await K.signPersonal(key.priv, ch.message) });
    localStorage.setItem('am.session', JSON.stringify(r.token));
    return key.address;
  })()`);
  await cdp('Page.enable'); await cdp('Runtime.enable');
  await cdp('Emulation.setDeviceMetricsOverride', { width: 1280, height: 1000, deviceScaleFactor: 1, mobile: false });
  await cdp('Browser.grantPermissions', { origin: SITE, permissions: ['notifications'] });

  step('登录，打开「我的 › 通知」');
  await go('/');
  /* chrome-headless-shell 给不了通知权限，也显示不出通知：页面上当作已允许，显示那一步直接跑 sw.js 来核 */
  const NOTES = await ev(`Notification.permission !== 'denied'`);
  if (!NOTES) { await cdp('Page.addScriptToEvaluateOnNewDocument', { source: `Object.defineProperty(Notification, 'permission', { get: () => 'granted' }); Notification.requestPermission = async () => 'granted';` }); await go('/'); }
  const address = await signIn();
  await go('/me.html#notify');
  await until('通知一栏', async () => (await text('#nt-box')).includes('Telegram'));
  ok((await text('#nt-push')) === '未开启' && (await text('#nt-tg')) === '未绑定', '浏览器推送「未开启」，Telegram「未绑定」');
  ok(!(await ev(`!!document.getElementById('nt-test')`)), '一种都没开时没有「发送测试通知」');
  await shot('n1-off');

  step('绑定 Telegram');
  await click('#nt-tg-btn');
  await until('绑定链接', () => ev(`!!document.getElementById('nt-tg-open')`));
  const href = await ev(`document.getElementById('nt-tg-open').href`);
  ok(/^https:\/\/t\.me\/akhuzan_test_bot\?start=[0-9a-f]{32}$/.test(href), '给出一条一次性的机器人链接：' + href.slice(0, 48) + '…');
  ok((await text('#nt-tg')).startsWith('等待绑定'), '状态是「等待绑定 · 链接 10 分钟内有效」');
  seen.updates.push({ update_id: 1, message: { chat: { id: 4242, type: 'private' }, from: { language_code: 'zh-hans' }, text: '/start ' + href.split('start=')[1] } });
  await until('已绑定', async () => (await text('#nt-tg')) === '已绑定');
  ok(seen.sent.some(m => m.chat_id === 4242 && m.text.startsWith('已绑定')), '机器人在那个聊天里答「已绑定」');
  await click('#nt-test');
  await until('Telegram 测试通知', () => seen.sent.some(m => m.text === '通知已开启' && m.reply_markup.inline_keyboard[0][0].url === `${SITE}/me.html#notify`));
  ok(true, '「发送测试通知」：聊天里收到「通知已开启」与页面地址');
  await shot('n2-telegram');

  step('开启浏览器推送');
  let real = false;
  if (!NO_FCM) {
    await click('#nt-push-btn');
    try { await until('本机已开启', async () => (await text('#nt-push')).startsWith('本机已开启'), 15); real = true; }
    catch (e) {
      const why = await ev(`Promise.race([new Promise(r => setTimeout(() => r('没有结果（挂起）'), 8000)), navigator.serviceWorker.ready.then(r => r.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: Uint8Array.from(atob('BP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8'.replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0)) })).then(() => 'ok', e => e.name + ': ' + e.message)])`);
      await until('写明失败', async () => (await text('#notify .err.on')).includes('开启失败'), 25);
      ok(true, '订阅不成时页面写明「开启失败。请稍后再试。」');
      console.log('  （无头 Chrome 向浏览器的推送服务订阅不成：' + why + '。改走假的推送服务）');
    }
  }
  if (real) {
    ok(true, '向浏览器自己的推送服务订阅成功，页面显示「本机已开启 · 共 1 台设备」');
    const host = await ev(`navigator.serviceWorker.getRegistration('/sw.js').then(r => r.pushManager.getSubscription()).then(s => new URL(s.endpoint).host)`);
    await sleep(31000); // 测试通知三十秒一条
    await click('#nt-test');
    const shown = await until('service worker 显示通知', () => ev(`navigator.serviceWorker.getRegistration('/sw.js').then(r => r.getNotifications()).then(l => l.map(n => [n.title, n.body, n.data && n.data.url].join('|')).join(';'))`), 40);
    ok(shown.includes('圣山市场|通知已开启|/me.html#notify'), `服务器加密后发到 ${host}，service worker 收到并显示：${shown}`);
    await click('#nt-push-btn');
    await until('未开启', async () => (await text('#nt-push')) === '未开启');
    ok(true, '点「关闭」后回到「未开启」');
  } else {
    /* 假的推送服务：脚本当订阅方，向服务器登记一把自己的钥，解开它发来的密文 */
    const ecdh = createECDH('prime256v1'); ecdh.generateKeys();
    const auth = randomBytes(16);
    const devices = await ev(`fetch('/api/me/push', { method: 'POST', headers: { 'content-type': 'application/json', authorization: 'Bearer ' + JSON.parse(localStorage.getItem('am.session')) },
      body: JSON.stringify({ endpoint: ${JSON.stringify(MOCK + '/push/e2e')}, p256dh: ${JSON.stringify(b64u(ecdh.getPublicKey()))}, auth: ${JSON.stringify(b64u(auth))}, lang: 'zh' }) }).then(r => r.json()).then(j => j.devices)`);
    ok(devices === 1, '登记一个订阅');
    await sleep(31000);
    await go('/me.html#notify');
    await until('通知一栏', () => ev(`!!document.getElementById('nt-test')`));
    await click('#nt-test');
    const got = await until('推送到达', () => seen.pushes[0], 20);
    const payload = openPush(got.body, ecdh, auth);
    ok(payload.title === '圣山市场' && payload.body === '通知已开启' && payload.url === '/me.html#notify', '服务器发来的密文用订阅钥解开：' + JSON.stringify(payload));
    ok(/^vapid t=[\w-]+\.[\w-]+\.[\w-]+, k=[\w-]+$/.test(got.headers.authorization) && got.headers['content-encoding'] === 'aes128gcm', '请求带服务器钥签的令牌，编码是 aes128gcm');
    /* 同样的内容经调试口递给 service worker，看它显示出来 */
    if (NOTES) {
      await ev(`navigator.serviceWorker.register('/sw.js').then(() => navigator.serviceWorker.ready).then(() => 1)`);
      await cdp('ServiceWorker.enable');
      const reg = await until('service worker 的登记', () => regs.find(x => x.scopeURL.startsWith(SITE) && !x.isDeleted), 10);
      await cdp('ServiceWorker.deliverPushMessage', { origin: SITE, registrationId: reg.registrationId, data: JSON.stringify(payload) });
      const shown = await until('service worker 显示通知', () => ev(`navigator.serviceWorker.getRegistration('/sw.js').then(r => r.getNotifications()).then(l => l.map(n => [n.title, n.body, n.data && n.data.url].join('|')).join(';'))`), 15);
      ok(shown.includes('圣山市场|通知已开启|/me.html#notify'), 'service worker 把这条内容显示成通知：' + shown);
    } else {
      const on = {}, shown = [], self = { location: { origin: 'https://akhuzanmarket.xyz' }, addEventListener: (k, f) => { on[k] = f; }, registration: { showNotification: async (title, o) => { shown.push([title, o.body, o.data.url].join('|')); } } };
      runInNewContext(readFileSync(join(REPO, 'web/sw.js'), 'utf8'), { self });
      await new Promise((r, no) => on.push({ data: { json: () => payload }, waitUntil: w => w.then(r, no) }));
      ok(shown.join() === '圣山市场|通知已开启|/me.html#notify', 'sw.js 把这条内容交给浏览器显示：' + shown);
    }
  }
  await shot('n3-push');

  step('解除 Telegram 绑定');
  await go('/me.html#notify');
  await until('已绑定', async () => (await text('#nt-tg')) === '已绑定');
  await click('#nt-tg-btn');
  await until('未绑定', async () => (await text('#nt-tg')) === '未绑定');
  ok(true, '回到「未绑定」');

  step('等消息的页面：一种通知都没开时，顶上有一行引去开启');
  await ev(`fetch('/api/me/push', { method: 'DELETE', headers: { 'content-type': 'application/json', authorization: 'Bearer ' + JSON.parse(localStorage.getItem('am.session')) }, body: JSON.stringify({ endpoint: ${JSON.stringify(MOCK + '/push/e2e')} }) })`);
  await go('/messages.html');
  await until('提示行', async () => (await text('.ntbar')).includes('开启通知'));
  ok((await ev(`document.querySelector('.ntbar a').getAttribute('href')`)) === 'me.html#notify', '「开启通知」指向「我的 › 通知」');

  step('买家头像：在「我的 › 账号」里上传、移除');
  await go('/me.html#account');
  await until('账号一栏', () => ev(`[...document.querySelectorAll('#me .row .linkbtn')].length > 0`));
  await ev(`[...document.querySelectorAll('#me .row')].find(r => r.textContent.includes('买家昵称')).querySelector('.linkbtn').click()`);
  await until('资料面板', () => ev(`!!document.getElementById('p-av')`));
  const doc = (await cdp('DOM.getDocument')).result.root.nodeId;
  const file = (await cdp('DOM.querySelector', { nodeId: doc, selector: '#p-av' })).result.nodeId;
  await cdp('DOM.setFileInputFiles', { nodeId: file, files: [join(REPO, 'sample/photos/i17-1.jpg')] });
  await until('头像出现', () => ev(`!!document.querySelector('.sheet .avslot img')`));
  const me = await ev(`fetch('/api/me', { headers: { authorization: 'Bearer ' + JSON.parse(localStorage.getItem('am.session')) } }).then(r => r.json())`);
  ok(/^\/img\/a-[0-9a-f]{64}\.webp$/.test(me.buyerAvatar) && me.avatar === null, '买家头像已存：' + me.buyerAvatar.slice(0, 20) + '…，店铺头像没有动');
  ok(await ev(`fetch(${JSON.stringify(SITE)} + ${JSON.stringify('')} + document.querySelector('.sheet .avslot img').getAttribute('src').replace(/^\\/?/, '/')).then(r => r.ok && r.headers.get('content-type') === 'image/webp')`), '图片取得到，是 WebP');
  await shot('a1-avatar');
  await click('#p-avrm');
  await until('头像移除', () => ev(`!document.querySelector('.sheet .avslot img')`));
  ok(true, '点「移除头像」后回到字头像');
  step('AI 代理令牌：从「我的」进接入页，建一枚、用它读账号、吊销');
  await go('/me.html'); await until('接入 AI 入口', () => ev(`!!document.querySelector('a#ai-entry[href="connect-ai.html"]')`));
  await go('/connect-ai.html');
  await until('令牌一栏', () => ev(`!!document.getElementById('tk-new')`));
  ok((await text('#tk-box')).includes('暂无令牌'), '起初「暂无令牌」');
  await click('#tk-new');
  await until('新建面板', () => ev(`!!document.getElementById('tk-label')`));
  await ev(`(() => { const i = document.getElementById('tk-label'); i.value = '验收用'; })()`);
  await click('#tk-make');
  const token = await until('令牌显示', () => ev(`(document.querySelector('#tk-box .tkv.open') || {}).textContent || ''`));
  ok(/^amk_[0-9a-f]{64}$/.test(token), '建好就在列表里显示全文：amk_ 加 64 位十六进制');
  const as = await (await fetch(SITE + '/api/me', { headers: { authorization: 'Bearer ' + token } })).json();
  ok(as.address === address, '凭这枚令牌读到的是这个账号');
  ok((await fetch(SITE + '/api/me', { method: 'DELETE', headers: { authorization: 'Bearer ' + token } })).status === 401, '凭令牌删不了账号');
  await go('/connect-ai.html');
  await until('列出令牌', async () => (await text('#tk-box')).includes('验收用'));
  ok(!(await text('#connectai')).includes(token.slice(8, 40)), '重新打开页面，令牌是遮住的');
  await ev(`document.querySelector('#tk-box [data-id]').click()`); await sleep(300);
  await ev(`document.querySelector('#tk-box [data-id]').click()`);
  await until('吊销', async () => (await text('#tk-box')).includes('暂无令牌'));
  ok((await fetch(SITE + '/api/me', { headers: { authorization: 'Bearer ' + token } })).status === 401, '点两次「吊销」后，这枚令牌当即失效');
  ok(address.length === 42, '全部走完');
  console.log('\n账号验收通过' + (real ? '（浏览器推送走了真的推送服务）' : '（浏览器推送走的是假的推送服务）'));
  code = 0;
} catch (e) { console.error(e.message || e); }
finally { chrome.kill(); server.kill(); mock.close(); rmSync(work, { recursive: true, force: true }); }
process.exit(code);
