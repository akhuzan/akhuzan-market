#!/usr/bin/env node
// 应用的整机验收：在模拟器里用真的触摸走一遍。登录（Eravon、外部钱包）、换身份、消息与键盘、分享进来、拍照、付款来回、没装 Eravon、通知、上架与存文件。
// Eravon 与钱包是两个替身应用（stand-ins/），只把收到的链接写进日志，签名在这里算；服务器是本机的演示环境，以正式站的地址出现在模拟器里。
//   node tools/device.mjs --serial emulator-5580 --bin <服务器> [--shots <目录>] [--links 只逐个点链接，--install 只走装 Eravon 那一段，--rest 只走通知与上架，--update <新包> 只走更新本应用，--smooth 只录屏看切换顺不顺，--say 点一个说一个]
//   先各编一次：gradle assembleDebug（本目录的上一层）与 stand-ins/ 里的 gradle assembleDebug。模拟器须是可调试的系统镜像（google_apis）。
import { execFileSync, spawn } from 'node:child_process'; import { createHash } from 'node:crypto'; import { createRequire } from 'node:module'; import { mkdtempSync, writeFileSync, mkdirSync, readFileSync } from 'node:fs'; import { createServer as createHttp } from 'node:http'; import { tmpdir } from 'node:os'; import { join, dirname } from 'node:path'; import { fileURLToPath } from 'node:url';
import * as secp from '../../web/vendor/noble-secp256k1.js'; import { scene } from './scene.mjs'; import { start } from '../../tools/buying-env.mjs'; import { demo } from '../../tools/buying-demo.mjs';
const require = createRequire(import.meta.url); require('../../web/keys.js'); const K = globalThis.AMKeys; K._use(secp);
const here = dirname(fileURLToPath(import.meta.url)), arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; }, serial = arg('--serial'), shots = arg('--shots'), PKG = 'xyz.akhuzanmarket.app';
if (!serial) throw new Error('给出 --serial：只对指明的那台模拟器动手'); if (shots) mkdirSync(shots, { recursive: true });
const ADB = process.env.ANDROID_HOME ? join(process.env.ANDROID_HOME, 'platform-tools/adb') : 'adb', raw = (o, ...a) => execFileSync(ADB, ['-s', serial, ...a], { maxBuffer: 3e7, ...o }), adb = (...a) => raw({ encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'] }, ...a);
const sleep = ms => new Promise(r => setTimeout(r, ms)), ok = (c, m) => { console.log((c ? '  ✓ ' : '  ✗ ') + m); if (!c) process.exitCode = 1; };
const until = async (m, f, s = 15) => { const t = Date.now(); let why = ''; for (;;) { const v = await Promise.resolve().then(f).catch(e => { why = '（' + e.message + '）'; return null; }); if (v) return v; if (Date.now() - t > s * 1000) throw new Error('等不到：' + m + why); await sleep(200); } };
/* 应用里各屏的网页，经调试口看与问 */
const port = 23000 + process.pid % 9000; let fwd = '';
async function pages() { const id = adb('shell', 'pidof', PKG).trim(); if (fwd !== id) { adb('forward', 'tcp:' + (port + 9), 'localabstract:webview_devtools_remote_' + id); fwd = id; } return (await (await fetch(`http://127.0.0.1:${port + 9}/json/list`)).json()).filter(p => p.type === 'page' && p.url.startsWith('https://')).map(p => { const d = JSON.parse(p.description || '{}'); return { ...p, d, vis: d.visible }; }); }
async function ev(match, x) { const l = await pages(), p = l.find(q => match === '' ? q.vis : q.url.includes(match) && q.vis) || l.find(q => q.url.includes(match)); if (!p) throw new Error('没有这一屏 ' + match); const ws = new WebSocket(p.webSocketDebuggerUrl); await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; }); const v = await new Promise((r, j) => { setTimeout(() => j(new Error('这一屏没有答复 ' + match)), 12000); ws.onclose = () => j(new Error('这一屏换掉了 ' + match)); ws.onmessage = m => { const d = JSON.parse(m.data); if (d.id === 1) r(d); }; ws.send(JSON.stringify({ id: 1, method: 'Runtime.evaluate', params: { expression: x, awaitPromise: true, returnByValue: true, userGesture: true } })); }); ws.close(); if (v.result.exceptionDetails) throw new Error(JSON.stringify(v.result.exceptionDetails).slice(0, 300)); return v.result.result.value; }
const scale = +/(\d+)\s*$/.exec(adb('shell', 'wm', 'density').trim())[1] / 160, [, W, H] = /(\d+)x(\d+)/.exec(adb('shell', 'wm', 'size')).map(Number);
async function tap(q, match = '') { const x = q.startsWith('text=') ? `[...document.querySelectorAll('button,a,b,span,label,summary')].filter(e=>e.offsetParent&&e.textContent.trim()===${JSON.stringify(q.slice(5))}).at(-1)` : `document.querySelector(${JSON.stringify(q)})`; let was = ''; for (let i = 0; i < 60; i++) { const r = await ev(match, `(()=>{const e=${x};if(!e)return null;const b=e.getBoundingClientRect();if(b.top<60||b.bottom>innerHeight-10)e.scrollIntoView({block:'center'});const c=e.getBoundingClientRect();return c.width?[c.left+c.width/2,c.top+c.height/2]:null})()`).catch(() => null); if (r && String(r) !== was) { was = String(r); await sleep(140); continue; } /* 等它停稳 */ if (r) { const p = (await pages()).find(p => p.vis && (!match || p.url.includes(match))); adb('shell', 'input', 'tap', String(Math.round(r[0] * scale + (p.d.screenX || 0))), String(Math.round(r[1] * scale + (p.d.screenY || 0)))); return; } await sleep(150); } throw new Error('没有 ' + q); }
const shot = n => { if (shots) writeFileSync(join(shots, n + '.png'), raw({}, 'exec-out', 'screencap', '-p')); }, at = (x, y) => adb('shell', 'input', 'tap', String(Math.round(x / 1080 * W)), String(Math.round(H - (2400 - y) / 420 * 160 * scale))), key = k => adb('shell', 'input', 'keyevent', String(k));
const vis = async q => (await pages()).some(p => p.vis && p.url.includes(q)), top = async () => (await pages()).find(p => p.vis), topApp = () => adb('shell', 'dumpsys activity activities | grep topResumedActivity || true').split('\n')[0], view = u => adb('shell', `am start -a android.intent.action.VIEW -d '${u}' ${PKG}`);
/* 标题旁的切换：点开，再选一边 */
const turn = async r => { const here = new URL((await top()).url).pathname; await tap('#a-role', here); await until('菜单', () => ev(here, `!!document.querySelector('.rback.on')`)); await sleep(250); await tap(`.rmenu [data-r="${r}"]`, here); };
const linkOf = tag => until('替身收到链接', () => { const l = adb('logcat', '-d', '-s', 'STUB:I').split('\n').filter(x => x.includes('LINK ' + tag)); return l.length && l.at(-1).split('LINK ')[1].trim(); });
const apk = n => n === 'app' ? join(here, '../target/app/outputs/apk/debug/app-debug.apk') : join(here, `stand-ins/${n}/build/outputs/apk/debug/${n}-debug.apk`), install = n => adb('install', '-r', apk(n));

/* 演示服务器以 https://akhuzanmarket.xyz 出现：网页内核的命令行把这个名字指到本机，证书现造现用 */
const more = await scene(), env = await start({ port, extra: more.extra, bin: arg('--bin'), origin: 'https://akhuzanmarket.xyz', browserRpc: 'https://akhuzanmarket.xyz/__rpc' }), who = await more.fill(env, await demo(env)), dir = mkdtempSync(join(tmpdir(), 'akhuzan-device-'));
execFileSync('openssl', ['req', '-x509', '-newkey', 'rsa:2048', '-nodes', '-days', '2', '-subj', '/CN=akhuzanmarket.xyz', '-keyout', join(dir, 'k'), '-out', join(dir, 'c')], { stdio: 'ignore' });
const srv = spawn('node', [join(here, 'dev.mjs'), '--api', env.site, '--rpc', `http://127.0.0.1:${port + 1}`, '--port', String(port + 5), '--tls', join(dir, 'c'), join(dir, 'k')], { stdio: 'ignore' });
writeFileSync(join(dir, 'f'), `_ --ignore-certificate-errors --host-resolver-rules="MAP akhuzanmarket.xyz 10.0.2.2:${port + 5}"\n`);
const open = async page => { adb('shell', 'am', 'start', '-W', '-n', PKG + '/.MainActivity'); await until('起来', () => vis(page)); await sleep(1200); };
const session = async (role, page) => { await ev('', `localStorage.setItem('am.session', ${JSON.stringify(JSON.stringify(who[role].token))}); localStorage.setItem('am.buyers', '["0x${'b2'.repeat(20)}"]')`); await sleep(3500); adb('shell', 'am', 'force-stop', PKG); await open(page); };
/* 每一页上的站内链接逐个点 */
const ROW = [[108, 'agents'], [324, 'goods'], [540, 'messages'], [756, 'orders'], [972, 'me']];
const front = () => until("露着的一屏", top);
const crawl = async tabs => { let n = 0; const wrong = [], pg = x => { const u = new URL(x); return u.pathname + (/(me|messages)\.html$/.test(u.pathname) ? u.hash : ''); };
  for (const [x, name] of tabs) { at(x, 2280); await until(name, async () => (await top())?.url.endsWith('/' + name + '.html')); await until(name + ' 的内容', () => ev('/' + name + '.html', `document.documentElement.classList.contains('drawn') && !document.querySelector('main .sk, main .skl')`)); await sleep(900); const home = (await front()).url, m = new URL(home).pathname;
    const links = JSON.parse(await ev(m, `JSON.stringify((() => { const seen = new Set(), out = []; [...document.querySelectorAll('main a[href], .aacts a[href]')].forEach((a, k) => { if (!a.checkVisibility()) return; const u = new URL(a.href); if (u.origin !== location.origin || a.hasAttribute('download')) return; const key = u.pathname + u.hash + [...u.searchParams.keys()]; if (seen.has(key) || /(agent|sell)\\.html$/.test(u.pathname)) return; seen.add(key); a.dataset.k = 'k' + k; out.push(['k' + k, u.href]); }); return out; })())`));
    for (const [k, href] of links) { n++; if (process.argv.includes('--say')) console.log('    ', pg(home), '→', pg(href)); await ev(m, `(() => { let i = 0; const t = setInterval(() => { const a = [...document.querySelectorAll('main a[href], .aacts a[href]')].find(a => a.href === ${JSON.stringify(href)} && a.checkVisibility()); if (a || ++i > 40) { clearInterval(t); if (a) a.click(); } }, 50); })(), 1`); /* 刚退回来的一屏可能正在重读，等那一项画出来再点 */ let now; for (let i = 0; i < 25; i++) { now = await front(); if (now && pg(now.url) === pg(href)) break; await sleep(120); }
      if (!now || pg(now.url) !== pg(href)) wrong.push(`${pg(home)} → ${pg(href)}，露着的是 ${now && pg(now.url)}`); await sleep(420);
      /* 换到别的页签或另一半的点回来，点进来的按一次返回；多按会退到桌面 */
      const here = pg((await front()).url); if (here !== pg(home)) { if (/\/(parcels|goods|agents|messages|orders|me)\.html$/.test(here)) { if (/parcels/.test(here)) await ev(here, `setTimeout(() => { location.href = 'orders.html'; }, 30), 1`); else at(x, 2280); } else key(4); }
      for (let i = 0; i < 25 && pg((await front()).url) !== pg(home); i++) await sleep(160); await sleep(250);
      if (pg((await front()).url) !== pg(home)) { wrong.push(`${pg(href)} 退不回 ${pg(home)}`); at(x, 2280); await sleep(600); }
    } }
  ok(!wrong.length, `点了 ${n} 个` + (wrong.length ? '：' + wrong.join('；') : '')); };
/* 系统界面上按文字或编号找一处点 */
const sys = (what, re) => until(what, () => { const x = adb('shell', 'uiautomator dump /sdcard/u.xml >/dev/null; cat /sdcard/u.xml'), n = (x.match(/<node [^>]*>/g) || []).find(n => re.test(n)), m = n && /bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"/.exec(n); if (!m) return null; adb('shell', 'input', 'tap', String((+m[1] + +m[3]) >> 1), String((+m[2] + +m[4]) >> 1)); return true; }, 25);
/* 本应用更新自己；--update <新一版的调试包> 只走这一段。新包先编好：gradle assembleDebug -PappCode=2 -PappName=0.1.1，另存一份，再编回原来的 */
const renewApp = async next => {
  console.log('· 更新本应用：服务器放上新版，在「帮助与关于」里装上，登录还在'); const code = () => +/versionCode=(\d+)/.exec(adb('shell', 'dumpsys', 'package', PKG))[1], P = 'about.html', say = () => ev(P, `document.querySelector('.instate')?.innerText || ''`), label = () => ev(P, `document.querySelector('#app-go')?.textContent || ''`);
  adb('shell', 'appops', 'set', PKG, 'REQUEST_INSTALL_PACKAGES', 'default'); await sleep(1500); adb('shell', 'am', 'force-stop', PKG); await open('agents.html'); const was = code(), r = JSON.parse(env.cli('app', 'publish', next, '--code', String(was + 1), '--name', '0.1.1')); ok(r.code === was + 1, '服务器收下新版');
  at(972, 2280); await until('我的', () => vis('me.html')); await tap('.setlist a[href*="about.html"], a[href*="about.html"]', 'me.html'); await until('关于', () => ev(P, `!!document.querySelector('.aver')`)); ok(await until('提示新版', () => ev(P, `document.querySelector('.mrow .v.hot')?.textContent.includes('0.1.1')`)), '写明有新版'); shot('u1');
  /* 外壳下载走的是真网址，这里把它换成演示服务器自己的 */
  await ev(P, `(() => { const f = window.fetch; window.fetch = async (...a) => { const x = await f(...a); if (!String(a[0]).includes('latest.json')) return x; const j = await x.json(); j.url = 'http://127.0.0.1:${port}' + new URL(j.url).pathname; return new Response(JSON.stringify(j)); }; })(), 1`); await ev(P, `document.querySelector('.mrow .v.hot').closest('.mrow').dataset.up = 1`); await tap('[data-up]', P); await until('更新框', async () => /MB/.test(await label())); await sleep(500); shot('u2'); console.log('    ' + await label());
  await tap('#app-go', P); await until('请人允许', async () => (await label()) === '去设置', 20); await sleep(800); shot('u3'); await tap('#app-go', P); await until('系统设置', () => /settings/i.test(topApp())); await sleep(900); await sys('开关', /text="(Allow from this source|允许来自此来源的应用)"/); await sleep(900); key(4);
  await sys('系统的更新窗口', /text="(Update|更新|Install|安装)"/); ok(true, '允许之后回来，系统问要不要更新'); await until('换成新版', () => code() === was + 1, 40); ok(true, '装上了新版 ' + code()); await sleep(2500); adb('shell', 'am', 'force-stop', PKG); await open('agents.html'); ok(await ev('agents.html', `!!AM.session.token && AkhuzanApp.code() === ${was + 1}`), '打开的是新版，登录还在');
  at(972, 2280); await until('我的', () => vis('me.html')); await sleep(900); await tap('.setlist a[href*="about.html"], a[href*="about.html"]', 'me.html'); ok(await until('已是最新', () => ev(P, `[...document.querySelectorAll('.mrow .v')].some(e => /最新/.test(e.textContent)) && !document.querySelector('.v.hot')`)), '写明已是最新'); shot('u4'); ok(!adb('shell', 'run-as', PKG, 'ls', 'cache/apk').includes('self.apk'), '用过的安装包没有留下');
};
/* 没装 Eravon 的整段引导；--install 只走这一段 */
const noEravon = async () => {
  console.log('· 没装 Eravon：当场出引导，下载、核对、允许、安装一路接下去，装好用原来那一条链接打开');
  /* 替身的安装包由这里发：cut 头一次只给一半，dead 不给 */
  const pack = readFileSync(apk('eravon')), good = createHash('sha256').update(pack).digest('hex'); let mode = 'cut', ranges = 0; const O = 'orders.html', has = () => adb('shell', 'pm list packages com.kaptonia.eravon.app').includes('eravon');
  const shop = createHttp((q, r) => { if (mode === 'dead') return void r.destroy(); const from = +(/bytes=(\d+)-/.exec(q.headers.range || '') || [])[1] || 0; if (from) ranges++; r.writeHead(from ? 206 : 200, { 'content-length': pack.length - from }); if (mode === 'cut') { mode = 'ok'; r.write(pack.subarray(0, pack.length >> 1)); return void setTimeout(() => r.destroy(), 300); } r.end(pack.subarray(from)); }).listen(port + 7, '127.0.0.1');
  adb('reverse', 'tcp:' + (port + 7), 'tcp:' + (port + 7)); const K0 = sha => ev(O, `(Object.assign(AM.pl.APK, { url: 'http://127.0.0.1:${port + 7}/e.apk', sha: '${sha}', mb: ${pack.length / 1048576} }), 1)`), say = () => ev(O, `document.querySelector('.instate')?.innerText || ''`), label = () => ev(O, `document.querySelector('#app-go')?.textContent || ''`);
  adb('shell', 'pm', 'uninstall', 'com.kaptonia.eravon.app');
  /* 收回安装的允许，系统会把应用关掉，重开再走 */
  const bar_ = async () => { adb('shell', 'appops', 'set', PKG, 'REQUEST_INSTALL_PACKAGES', 'default'); await sleep(1500); adb('shell', 'am', 'force-stop', PKG); await open('agents.html'); at(756, 2280); await until('订单卡', () => ev(O, `!!document.querySelector('.ocard a[href^="eravon:"]')`)); await sleep(700); };
  await bar_(); await K0('0'.repeat(64)); const t0 = Date.now(); await tap('.ocard a[href^="eravon:"]', O); await until('安装说明', () => ev(O, `!!document.querySelector('.appsheet')`)); ok(Date.now() - t0 < 4000, '点了就出安装引导'); await sleep(700); shot('p3');
  key(4); await sleep(600); ok(!(await ev(O, `!!document.querySelector('.mask.on')`)), '返回键收起弹层'); const want = await ev(O, `document.querySelector('.ocard a[href^="eravon:"]').getAttribute('href')`);
  await tap('.ocard a[href^="eravon:"]', O); await sleep(500); await tap('#app-go', O); ok(await until('核对不符', async () => /核对不符/.test(await say())) && (await label()) === '重试', '安装包核对不符：删掉并写明，可以重试'); shot('p6');
  mode = 'dead'; await K0(good); await tap('#app-go', O); await until('说断了', async () => /下载中断/.test(await say()), 40); ok((await label()) === '重试', '连不上：写明原因，可以重试'); shot('p7');
  mode = 'cut'; await tap('#app-go', O); await until('请人允许', async () => (await label()) === '去设置', 20); ok(true, '还没允许安装：写明去哪里开，下载同时进行'); shot('p8'); await until('接着下完了', () => ranges > 0); ok(true, '断在一半的，从断开处接着下');
  const pid = adb('shell', 'pidof', PKG).trim(); await tap('#app-go', O); await until('系统设置', () => /settings/i.test(topApp())); await sleep(900); shot('p9'); await sys('开关', /text="(Allow from this source|允许来自此来源的应用)"/); await sleep(900); key(4);
  await sys('系统的安装窗口', /text="(Install|安装)"/); ok(true, '允许之后回来，直接弹出系统的安装窗口'); console.log('    应用进程' + (adb('shell', 'pidof', PKG).trim() === pid ? '没有重开' : '重开过'));
  await until('装上', has, 30); await until('打开键', async () => (await label()) === '打开 Eravon'); await sleep(500); shot('pa'); adb('logcat', '-c'); await tap('#app-go', O); ok((await linkOf('')) === want, '装好后「打开 Eravon」，用的是原来那一单的链接'); await sleep(600); key(4); await sleep(600);
  /* 有的系统在人打开允许时会关掉应用：照样演一遍 */
  adb('shell', 'pm', 'uninstall', 'com.kaptonia.eravon.app'); await bar_(); await K0(good); await tap('.ocard a[href^="eravon:"]', O); await sleep(500); await tap('#app-go', O); await until('请人允许', async () => (await label()) === '去设置', 20); await tap('#app-go', O); await until('系统设置', () => /settings/i.test(topApp())); await sleep(1500);
  adb('shell', 'am', 'kill', PKG); await until('应用被关掉', () => !adb('shell', `pidof ${PKG} || true`).trim()); await sys('开关', /text="(Allow from this source|允许来自此来源的应用)"/); await sleep(900); key(4); await until('接回安装', () => ev('agents.html', `!!document.querySelector('.appsheet')`), 25); shot('pb'); ok(true, '打开允许时应用被系统关掉的，回来自动接着装');
  await sys('系统的安装窗口', /text="(Install|安装)"/); await until('装上', has, 30); await until('打开键', async () => (await ev('agents.html', `document.querySelector('#app-go').textContent`)) === '打开 Eravon'); adb('logcat', '-c'); await tap('#app-go', 'agents.html'); ok((await linkOf('')) === want, '用的还是原来那一单的链接'); await sleep(600); key(4); await sleep(600); at(756, 2280); await sleep(900); shop.close();
};
/* 手机通知、上架与存文件；--rest 只走这一段 */
const rest = async () => {
  console.log('· 手机通知');
  at(972, 2280); await until('我的', () => vis('me.html')); await tap('.setlist a[href="#notify"]', 'me.html'); await until('通知', () => ev('#notify', `!!document.querySelector('#nt-app')`)); await sleep(600);
  await tap('#nt-app', '#notify'); await sleep(1500); shot('p4');
  const ui = adb('shell', 'uiautomator dump /sdcard/u.xml >/dev/null; cat /sdcard/u.xml'), m = /permission_allow_button[^>]*bounds="\[(\d+),(\d+)\]\[(\d+),(\d+)\]"/.exec(ui); if (m) at((+m[1] + +m[3]) / 2, (+m[2] + +m[4]) / 2);
  await until('开了', () => ev('#notify', `JSON.parse(AkhuzanApp.notifyState()).device`)); await sleep(700); shot('p5'); ok(true, '允许之后这台设备就登记上了');
  await fetch(env.site + '/api/me/notify/test', { method: 'POST', headers: { 'content-type': 'application/json', authorization: 'Bearer ' + who.buyer.token }, body: '{}' });
  key(3); await sleep(3500); const run = adb('shell', 'cmd jobscheduler run -f xyz.akhuzanmarket.app 7'); await sleep(2500);
  const note = adb('shell', 'dumpsys notification --noredact | grep -A40 "pkg=xyz.akhuzanmarket.app" | grep -E "android.text|android.title" || true'); ok(/通知已开启/.test(note), '在后台取到提醒并弹出：' + note.replace(/\s+/g, ' ').slice(0, 120));
  adb('shell', 'cmd statusbar expand-notifications'); await sleep(1200); shot('p6'); adb('shell', 'cmd statusbar collapse');

  await open('.html');
  await ev('', `localStorage.setItem('am.session', ${JSON.stringify(JSON.stringify(who.agent.token))})`); await ev('', `AkhuzanApp.role('seller')`); await until('卖家', () => vis('seller.html')); await sleep(1200); shot('s1');
  await tap('.aacts .btn', 'seller.html'); await until('上架', () => ev('sell.html', `!!document.querySelector('.wfoot')`)); await sleep(500);
  await ev('sell.html', `(async()=>{const c=document.createElement('canvas');c.width=c.height=600;const x=c.getContext('2d');x.fillStyle='#a5d3bf';x.fillRect(0,0,600,600);x.fillStyle='#2c6a53';x.fillRect(150,150,300,300);const b=await new Promise(r=>c.toBlob(r,'image/jpeg'));const t=new DataTransfer();t.items.add(new File([b],'a.jpg',{type:'image/jpeg'}));const i=document.querySelector('#f-img');i.files=t.files;i.dispatchEvent(new Event('change'));})()`);
  await tap('#f-name', 'sell.html'); await sleep(900); adb('shell', 'input', 'text', 'Headphones'); await sleep(300); adb('shell', 'input', 'keyevent', '4'); await sleep(500); shot('s2');
  await tap('.wfoot .btn.primary', 'sell.html'); await sleep(500); await tap('.wfoot .btn.primary', 'sell.html'); await sleep(400); await tap('.wfoot .btn.primary', 'sell.html'); await sleep(400); await tap('.wfoot .btn.primary', 'sell.html'); await sleep(500);
  await tap('#dl', 'sell.html'); await sleep(900); ok(await ev('sell.html', `AMX.post.wizard.at`) === 1, '没填价格：点下载会翻回「价格与规格」那一步'); shot('s3');
  await tap('#f-price', 'sell.html'); await sleep(700); adb('shell', 'input', 'text', '88'); adb('shell', 'input', 'keyevent', '4'); await sleep(500);
  await ev('sell.html', `AMX.post.wizard.go(4)`); await sleep(400); await tap('#dl', 'sell.html'); await until('存好', () => ev('sell.html', `!!document.querySelector('.filelist')`), 20); await sleep(700); shot('s4');
  const ls = adb('shell', 'ls -la /sdcard/Download/'); ok(/akhuzan-.*\.zip/.test(ls), '商品包在手机的「下载」里：' + (/akhuzan-\S+\.zip/.exec(ls) || [''])[0]);
  adb('shell', 'input', 'keyevent', '4'); await sleep(600); adb('shell', 'input', 'keyevent', '4'); await sleep(500); ok(await ev('sell.html', `AMX.post.wizard.at`) === 3, '返回键先收弹层，再退一步，不丢填好的内容');
  const bad = adb('shell', 'logcat -d | grep -A8 "FATAL EXCEPTION" | grep -A8 akhuzan || true').trim(); ok(!bad, '全程没有崩溃' + (bad ? '\n' + bad.slice(0, 600) : ''));
};
/* 切换顺不顺：录下屏幕，在电脑的浏览器里逐帧看，中间有几帧内容没了又回来的，算露白 */
const smooth = async () => {
  const { browser } = await import('../../tools/ui-tab.mjs'), { tab, kill } = browser('http://127.0.0.1', tmpdir()), eye = await tab(); await sleep(6000);
  await eye.ev(`window.look = async b64 => { const v = document.createElement('video'); v.muted = true; v.src = 'data:video/mp4;base64,' + b64; await new Promise((r, j) => { v.onloadeddata = r; v.onerror = () => j(new Error('读不出录屏')); }); const c = new OffscreenCanvas(108, 240), x = c.getContext('2d', { willReadFrequently: true }), out = []; let was = null; v.playbackRate = .5; const seen = new Set(); await new Promise(done => { v.onended = done; const f = (n, m) => { if (!seen.has(m.mediaTime)) { seen.add(m.mediaTime); x.drawImage(v, 0, 0, 108, 240); const a = x.getImageData(2, 14, 104, 200).data; let ink = 0, diff = 0; for (let i = 0; i < a.length; i += 4) { if (a[i] + a[i + 1] + a[i + 2] < 745) ink++; if (was && Math.abs(a[i] - was[i]) + Math.abs(a[i + 1] - was[i + 1]) + Math.abs(a[i + 2] - was[i + 2]) > 40) diff++; } was = a; out.push([Math.round(m.mediaTime * 1000), +(ink / 208).toFixed(1), +(diff / 208).toFixed(1)]); } v.requestVideoFrameCallback(f); }; v.requestVideoFrameCallback(f); v.play(); }); return out; }, 1`);
  const act = async (name, go, ms = 1700) => {
    const rec = spawn(ADB, ['-s', serial, 'shell', 'screenrecord', '--time-limit', '4', '--bit-rate', '6000000', '/sdcard/s.mp4'], { stdio: 'ignore' }), end = new Promise(r => rec.on('exit', r)); await sleep(1100); await go(); await end; await sleep(200);
    const mp4 = raw({}, 'exec-out', 'cat', '/sdcard/s.mp4'), v = await eye.ev(`look(${JSON.stringify(mp4.toString('base64'))})`); if (shots) writeFileSync(join(shots, 'sm-' + name + '.mp4'), mp4);
    const low = Math.min(v[0][1], v.at(-1)[1]), white = v.filter((f, i) => i && i < v.length - 1 && f[1] < low * .45), runs = []; v.forEach(([t, , d]) => { if (d < 1.5) return; const r = runs.at(-1); if (r && t - r[1] < 200) r[1] = t; else runs.push([t, t]); });
    ok(!white.length && runs.length < 2, `${name}：${runs.map(r => r.join('–')).join('  ') || '没有变化'}${white.length ? `，露白 ${white[0][0]}–${white.at(-1)[0]}（${white.length} 帧）` : ''}`);
  };
  const go = q => async () => { const u = (await top()).url, m = new URL(u); await tap(q, m.pathname + m.hash); };
  for (const [n, x] of [['到第二格', 324], ['到消息', 540], ['到订单', 756], ['到第五格', 972], ['到第一格', 108]]) await act(n, async () => at(x, 2280));
  await act('连点两格', async () => { at(756, 2280); at(324, 2280); }); at(756, 2280); await sleep(1500);
  await act('订单到包裹', go('.optabs a[href*="parcels"]')); await act('包裹到订单', go('.optabs a[href*="orders"]')); at(540, 2280); await sleep(1500);
  await act('点开会话', go('.clist .crow2[href^="#c="]')); if (arg('--as') === 'agent') { await ev('seller-messages.html#c=', `document.querySelector('.acts a[href*="seller-orders.html?k="]').scrollIntoView({ block: 'center' }), 1`); await sleep(500); await act('会话到订单', go('.acts a[href*="seller-orders.html?k="]')); await act('里页订单到包裹', go('.optabs a[href*="parcels"]')); await act('里页包裹到订单', go('.optabs a[href*="orders"]')); shot('t-inner'); await act('订单返回', async () => key(4)); }
  await act('会话返回', async () => key(4)); at(972, 2280); await sleep(1500);
  if (arg('--as', 'buyer') === 'buyer') { await act('我的到通知', go('.setlist a[href="#notify"]')); await act('通知返回', async () => key(4)); at(108, 2280); await sleep(800); await ev('agents.html', `AM.pl.place.set(''), AMApp.again(), 1`); await sleep(3000); await act('没有链接', go('.nolink')); await act('请求返回', async () => key(4)); }
  await act('整页重读', async () => { const u = new URL((await top()).url); await ev(u.pathname, 'setTimeout(() => location.reload(), 50), 1'); }); await act('换到卖家或买家', async () => { const u = new URL((await top()).url); await ev(u.pathname, `setTimeout(() => AkhuzanApp.role('${arg('--as', 'buyer') === 'buyer' ? 'seller' : 'buyer'}'), 50), 1`); });
  kill();
};
try {
  adb('push', join(dir, 'f'), '/data/local/tmp/webview-command-line'); adb('shell', 'chmod', '644', '/data/local/tmp/webview-command-line'); adb('reverse', 'tcp:' + port, 'tcp:' + port); adb('shell', 'setprop', 'debug.akhuzan.server', env.site);
  ['app', 'eravon', 'wallet'].forEach(install); adb('shell', 'pm', 'clear', PKG); adb('logcat', '-c');
  console.log('· 第一次打开：选语言与要做什么'); await open('hello.html'); await ev('hello', `AkhuzanApp.language('zh')`).catch(() => { }); await until('中文', () => vis('xyz/hello.html')); await sleep(700); shot('hello'); await tap('.rolecard', 'hello'); await until('首页', () => vis('agents.html')); ok(await until('欢迎页收起', async () => !(await vis('hello'))), '选好就到首页'); await sleep(900);
  if (process.argv.includes('--install')) { await session('buyer', 'agents.html'); at(756, 2280); await until('订单卡', () => ev('orders.html', `!!document.querySelector('.ocard a[href^="eravon:"]')`)); await noEravon(); throw 0; }
  if (arg('--update')) { await session('buyer', 'agents.html'); await renewApp(arg('--update')); throw 0; }
  if (process.argv.includes('--rest')) { await session('buyer', 'agents.html'); await rest(); throw 0; }
  if (process.argv.includes('--smooth')) { await session(arg('--as', 'buyer'), 'agents.html'); if (arg('--as') === 'agent') { await ev('agents.html', `setTimeout(() => AkhuzanApp.role('seller'), 50), 1`); await until('卖家', () => vis('seller.html')); await sleep(3000); } await smooth(); throw 0; }
  if (process.argv.includes('--links')) { await session('buyer', 'agents.html'); if (arg('--only') === 'orders') { at(756, 2280); await until('订单', () => vis('orders.html')); await sleep(1500); await tap('.ocard a[href*="agent.html"]', 'orders.html'); await until('代购页', () => vis('agent.html')).catch(() => 0); shot('agent'); ok(await vis('agent.html'), '手指点代购名字，打开代购页'); key(4); await sleep(900); } await crawl(ROW.filter(r => !arg('--only') || r[1] === arg('--only'))); throw 0; }

  console.log('· 第一个页签是代购：选国家，别的几屏跟着换；两张可以关的，关了不再出现');
  ok(await ev('agents.html', `AM.pl.region.get() === AM.pl.guess()`), '欢迎页上按时区填好的那一个记下了');
  await until('大卡片', () => ev('agents.html', `!!document.querySelector('.askh1') && !!document.querySelector('.agask .plats') && !!document.querySelector('#howsec') && !!document.querySelector('#promonote')`)); shot('t-home');
  await tap('#ag-to', 'agents.html'); await until('国家表', () => ev('agents.html', `!!document.querySelector('.mask.on input')`)); await sleep(500);
  await ev('agents.html', `(()=>{const i=document.querySelector('.mask.on input');i.value='Nigeria';i.dispatchEvent(new Event('input',{bubbles:true}))})()`); await sleep(400); await tap('.mask.on [data-cc="NG"]', 'agents.html');
  await until('换了', () => ev('agents.html', `AM.pl.place.get() === 'NG' && document.querySelector('.pbtn').dataset.v === 'NG' && !document.querySelector('.mask.on')`)); await sleep(900); shot('t-place'); ok(true, '选了新的国家'); await ev('agents.html', `AM.pl.place.set(''), 1`);
  await ev('agents.html', 'scrollTo(0, 0), 1'); await sleep(500); await tap('#promonote .shutx', 'agents.html'); await tap('#howsec .shutx', 'agents.html'); await sleep(4500); adb('shell', 'am', 'force-stop', PKG); await open('agents.html');
  await until('大卡片', () => ev('agents.html', `!!document.querySelector('.askh1')`)); await sleep(500); ok(await ev('agents.html', `!document.querySelector('#promonote') && !document.querySelector('#howsec')`), '推广条与流程卡片关过以后，重开应用也不再出现'); shot('t-shut');
  console.log('· 第二个页签是商品：搜索框里是浅灰的推荐词，直接搜就搜它；没有的引到代购');
  at(324, 2280); await until('商品', () => vis('goods.html')); await until('推荐词', () => ev('goods.html', `document.querySelector('#g-search>span:last-child').textContent`)); await sleep(700); shot('t-goods');
  await tap('#g-search', 'goods.html'); const hint = await until('搜索页', () => ev('list.html', `document.activeElement === document.querySelector('.asearch input') && document.querySelector('.asearch input').placeholder`)); ok(await until('键盘', () => /mInputShown=true/.test(adb('shell', 'dumpsys input_method | grep mInputShown'))), '进来键盘就在，直接打字'); await sleep(900); shot('t-find'); key(66);
  await until('搜的是推荐词', async () => decodeURIComponent((await top()).url).endsWith('q=' + hint)); ok(true, '什么都没打，按搜索键搜的是「' + hint + '」'); await tap('#ask-agent', 'list.html'); ok(await until('请求', () => ev('request.html', `[...document.querySelectorAll('input,textarea')].some(i => i.value === ${JSON.stringify(hint)})`)), '没有这样商品，带着这几个字去请代购'); shot('t-ask'); await ev('request.html', `AM.draft.del('req'), 1`); key(4); await sleep(700); key(4); await sleep(700);

  console.log('· 用 Eravon 登录：点一下跳过去，签完回来接着做，不另开一页');
  const me = await K.generate();
  adb('shell', 'input', 'tap', '972', '2280'); await until('我的', async () => (await top()).url.endsWith('me.html'));
  await tap('.whocard .btn', 'me.html'); await tap('#lg-eravon', 'me.html');
  const l = new URL(await linkOf('eravon://login')), back = Buffer.from(l.searchParams.get('back'), 'base64url').toString(), nonce = l.searchParams.get('n');
  ok(back.startsWith('https://akhuzanmarket.xyz/') && back.includes('signin.html?n='), '链接交给了 Eravon，回跳到本站');
  ok(adb('shell', 'dumpsys activity activities | grep -m1 topResumedActivity').includes('com.kaptonia.eravon.app'), 'Eravon 在最前');
  const text = ['eravon.login/1', 'site:akhuzanmarket.xyz', 'address:' + me.address, 'nonce:' + nonce, 'expires:' + l.searchParams.get('x'), 'back:' + createHash('sha256').update(back).digest('hex')].join('\n');
  view(`${back}&eravon_status=login&eravon_address=${me.address}&eravon_seat=buyer&eravon_proof=${await K.signPersonal(me.priv, text)}`);
  await until('登录成功', () => ev('me.html', `!!AM.session.token`)); await sleep(900); shot('t-login');
  const now = (await pages()).map(p => p.url); ok(!now.some(u => u.includes('signin.html')) && now.filter(u => u.includes('/me.html')).length === 1, '没有多开一页');
  ok(await ev('me.html', `!!document.querySelector('#pw-form')`), '接着问一次用户名和密码');
  await tap('#pw-skip', 'me.html'); await sleep(1500);
  ok((await ev('me.html', `document.querySelector('.whocard').innerText`)).includes(me.address.slice(0, 6)), '「我的」已经是这个账号');

  console.log('· 标题旁的切换：三边的页签页都有，换过去再换回来，停在原来的地方');
  await tap('#a-role', 'me.html'); await until('菜单', () => ev('me.html', `!!document.querySelector('.rback.on')`)); await sleep(300); shot('t-role'); key(4); await until('返回键收起菜单', () => ev('me.html', `!document.querySelector('.rback')`)); ok((await top()).url.endsWith('me.html'), '返回键只收菜单，不离开这一页');
  await turn('seller'); await until('卖家那一边', async () => (await top()).url.includes('/seller.html')); await sleep(500); shot('t-seller');
  adb('shell', 'input', 'tap', '756', '2280'); await until('店铺订单', async () => (await top()).url.includes('seller-orders')); ok(true, '底栏换成卖家的');
  await turn('promote'); await until('推广', async () => (await top()).url.includes('promote.html')); await sleep(500); shot('t-promote'); ok(true, '推广也有这枚键，不用找');
  await turn('seller'); await until('回到店铺订单', async () => (await top()).url.includes('seller-orders')); ok(true, '换回来还停在店铺订单');
  /* 整页滑动：把系统动画放慢四十倍，量新的一屏一路走到哪 */
  await sleep(1500); adb('shell', 'settings', 'put', 'global', 'animator_duration_scale', '40'); adb('shell', 'am', 'force-stop', PKG); await open('/'); await until('起来', async () => !!(await top())); await sleep(4500);
  const from = new URL((await top()).url).pathname; await tap('#a-role', from); await sleep(300); await tap('.rmenu [data-r="promote"]', from); const way = []; for (let i = 0; i < 7; i++) { const p = (await pages()).find(q => q.url.includes('promote.html') && q.vis); if (p && (p.d.screenX || way.length)) way.push(p.d.screenX); await sleep(250); } shot('t-slide');
  adb('shell', 'settings', 'put', 'global', 'animator_duration_scale', '1'); ok(way.length > 1 && way[0] > way.at(-1) && way[0] > 0, '换的时候新的一屏从右边滑进来，不是一闪：' + way.join(' → ')); await until('滑完只剩推广', async () => { const l = (await pages()).filter(p => p.vis); return l.length === 1 && l[0].url.includes('promote.html'); }, 30);
  /* 按住小键不放，滑到那一项松手 */
  const spot = async (q, m) => { const r = await ev(m, `(()=>{const r=document.querySelector('${q}').getBoundingClientRect();return [r.left+r.width/2,r.top+r.height/2]})()`); return r.map(v => Math.round(v * scale)); };
  await tap('#a-role', 'promote.html'); await sleep(300); const to = await spot('.rmenu [data-r="seller"]', 'promote.html'); key(4); await sleep(300); const at0 = await spot('#a-role', 'promote.html');
  adb('shell', 'input', 'swipe', ...[...at0, ...to].map(String), '500'); await until('松手就换了', async () => (await top()).url.includes('/seller')); ok(true, '按住小键滑到「卖家」，松手就换');
  await turn('buyer'); await until('买家那一边', async () => (await top()).url.includes('agents.html')); ok(await until('只剩一屏', async () => (await pages()).filter(p => p.vis).length === 1), '换回买家，只有这一屏露面');

  console.log('· 退出，再用外部钱包登录');
  adb('shell', 'input', 'tap', '972', '2280'); await until('我的', async () => (await pages()).some(p => p.vis && p.url.endsWith('me.html')));
  await sleep(800); await ev('me.html', `AM.logout().then(() => location.reload())`); await sleep(1500);
  await tap('.whocard .btn', 'me.html'); await tap('#lg-wallet', 'me.html');
  const w = new URL(decodeURIComponent((await linkOf('okx://')).split('dappUrl=')[1])), k = w.searchParams.get('k');
  ok(w.pathname === '/wallet.html' && k.length === 64, '钱包打开的是本站的签名页');
  const a2 = await K.generate(), api = env.site + '/api', ch = await (await fetch(api + '/auth/challenge', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ address: a2.address }) })).json();
  const raw = Buffer.from(k, 'hex'), id = createHash('sha256').update(raw).digest('hex').slice(0, 32), iv = crypto.getRandomValues(new Uint8Array(12)), ck = await crypto.subtle.importKey('raw', raw, 'AES-GCM', false, ['encrypt']);
  const ct = new Uint8Array(await crypto.subtle.encrypt({ name: 'AES-GCM', iv }, ck, new TextEncoder().encode(JSON.stringify({ a: a2.address, n: ch.nonce, g: await K.signPersonal(a2.priv, ch.message) }))));
  view(`akhuzanmarket://open/signin.html?wallet=1&s=${id}&e=${Buffer.concat([iv, ct]).toString('base64url')}`);
  await until('登录成功', () => ev('me.html', `AM.session.account && AM.session.account.address === '${a2.address}'`)); await sleep(700); shot('t-wallet');
  ok(true, '签完回来就登录了');

  await session('buyer', 'agents.html');
  console.log('· 消息：点一行滑进会话，键盘出来时输入框贴着键盘');
  at(540, 2280); await until('消息', () => vis('messages.html')); await sleep(600); await tap('.crow2[href^="#c="]', 'messages.html'); await until('会话', () => vis('messages.html#c=')); await sleep(1200); shot('u1');
  await tap('.composer .ta', '#c='); await sleep(1500); shot('u2');
  adb('shell', 'input', 'text', 'hello'); await sleep(400); await tap('.composer .btn', '#c='); await until('发出', () => ev('#c=', `document.querySelector('.log').innerText.includes('hello')`));
  ok(true, '发出一条'); key(4); await sleep(500); if (await vis('#c=')) { key(4); await sleep(600); }
  ok(!(await vis('#c=')), '返回键先收键盘，再回到列表'); await sleep(900);
  ok((await ev('messages.html', `document.querySelector('.clist').innerText`)).includes('hello'), '列表已经是新的'); shot('u3');

  console.log('· 从别的应用分享链接进来');
  adb('shell', `am start -a android.intent.action.SEND -t text/plain --es android.intent.extra.TEXT '看看这个 https://item.jd.com/100012043978.html 降噪耳机' xyz.akhuzanmarket.app/.MainActivity`);
  await until('请求页', () => vis('request.html')); await until('认出链接', () => ev('request.html', `!!document.querySelector('.reqitem') && document.querySelector('.reqitem').innerText.includes('jd.com')`)); await sleep(900); shot('u4'); ok(true, '开了一张请求，链接已经填好');

  console.log('· 加图：先问拍照还是相册');
  await tap('.addshot', 'request.html'); await sleep(700); shot('u5'); await tap('.optlist .opt', 'request.html'); await sleep(2500);
  ok(/camera/i.test(adb('shell', 'dumpsys activity activities | grep -m1 topResumedActivity || true')), '打开了相机'); shot('u6');
  key(4); await sleep(900); ok(await vis('request.html'), '取消后回到请求');

  for (let i = 0; i < 5 && await vis('request.html'); i++) { key(4); await sleep(500); }
  console.log('· 每一页上的站内链接逐个点：点完露着的是要去的那一页，退回来还是原来那一页');
  await crawl(ROW);

  console.log('· 去 Eravon 与付完回来');
  at(756, 2280); await until('订单', () => vis('orders.html')); /* 上一步点过筛选，先回到全部 */ await ev('orders.html', `[...document.querySelectorAll('main button, main a')].find(x => x.textContent.trim() === '全部')?.click(); 1`); await until('订单卡', () => ev('orders.html', `!!document.querySelector('.ocard .toeravon,.ocard a[href^="eravon:"]')`)); shot('p1');
  await tap('.ocard a[href^="eravon:"]', 'orders.html'); await sleep(900); ok(topApp().includes('kaptonia.eravon'), '「前往 Eravon 订单」打开 Eravon'); key(4); await sleep(500);
  view('https://akhuzanmarket.xyz/paid.html?id=x&t=0&eravon_status=paid&eravon_chain=8453&eravon_order=0x' + '1'.repeat(40)); await until('付款结果', () => vis('paid.html')); await sleep(1300); shot('p2'); ok(true, '付款回跳打开结果页');
  await tap('.acts .btn.primary', 'paid.html'); await until('回到订单', async () => await vis('orders.html') && !(await vis('paid.html'))); ok(true, '看完回到订单页签，结果页不留在后面');
  console.log('· 隐私报价：先核对摘要，再去 Eravon 付款');
  at(540, 2280); await until('消息', () => vis('messages.html')); await sleep(600); const cv = await ev('messages.html', `[...document.querySelectorAll('.clist .crow2')].find(a => a.textContent.includes('木棉')).getAttribute('href')`); await tap(`.crow2[href="${cv}"]`, 'messages.html');
  await until('隐私报价', () => ev('#c=', `!!document.querySelector('[data-check]')`)); await tap('[data-check]', '#c='); await until('核对窗', () => ev('#c=', `document.querySelectorAll('.pvcheck .pvsum').length === 1 && !!document.querySelector('.pvcheck .pvnotebox p').textContent.trim()`)); await sleep(500); shot('v1');
  adb('logcat', '-c'); await tap('.mask.on .sheet a[href^="eravon:"]', '#c='); await sleep(1200); ok(topApp().includes('kaptonia.eravon') && (await linkOf('')).startsWith('eravon://'), '核对之后付款链接交给 Eravon'); key(4); await sleep(900);
  ok(await ev('#c=', `!!document.querySelector('.mask.on .pvcheck')`), '回来核对窗还在，两边可以对着看'); key(4); await sleep(600); ok(!(await ev('#c=', `!!document.querySelector('.mask.on')`)), '返回键收起核对窗'); key(4); await sleep(700);

  console.log('· 联系客服：问 AI、转给客服，返回键先收对话');
  at(972, 2280); await until('我的', () => vis('me.html')); await sleep(600); await tap('.setlist a[href="support.html"]', 'me.html'); await until('客服', () => ev('support.html', `!!document.querySelector('#sup-ai') && !!document.querySelector('.hppanel')`)); await tap('#sup-ai', 'support.html'); await sleep(500);
  await tap('.hpeg .chip', 'support.html'); await until('AI 答了', () => ev('support.html', `document.querySelector('.hppanel .log').innerText.includes('核对条款后付款')`)); await sleep(500); shot('v2'); ok(true, '回答边写边显示'); 
  await tap('#hp-over', 'support.html'); await until('转给客服', () => ev('support.html', `document.querySelector('.hppanel .ta').value.includes('AI')`)); await sleep(900); await tap('.hppanel .composer .btn', 'support.html'); await until('发给了客服', () => ev('support.html', `[...document.querySelectorAll('.hppanel .msg.mine')].some(m => m.innerText.includes('我与 AI 的对话')) && !document.querySelector('.hppanel .ta').value`)); await sleep(400); shot('v3'); ok(true, '对话转给了客服');
  key(4); await sleep(600); if (await ev('support.html', `!!document.querySelector('.hppanel.on')`)) { key(4); await sleep(600); } ok(await vis('support.html') && !(await ev('support.html', `!!document.querySelector('.hppanel.on')`)), '返回键收起对话，还在这一页'); key(4); await sleep(700); ok(!(await vis('support.html')), '再按一次回到「我的」');
  console.log('· 右下角的客服悬浮窗：各页都有，几屏里是同一段对话');
  const P = (p, x) => ev(p, x), panelOn = `!!document.querySelector('.hppanel.on')`;
  at(108, 2280); await until('首页', () => vis('agents.html')); await sleep(500); await ev('agents.html', 'scrollTo(0, 0), 1'); await sleep(500); await tap('.hpkey', 'agents.html'); await until('小窗', () => P('agents.html', panelOn)); await sleep(400); shot('h1'); ok(true, '首页点圆键，小窗弹出');
  await ev('agents.html', `document.querySelector('.hppanel').dataset.view === 'pick' || document.querySelector('.hppanel .hpback').click(), 1`); await sleep(300); await tap('#hp-ai', 'agents.html'); await until('刚才的对话', () => P('agents.html', `document.querySelector('.hppanel .log').innerText.includes('核对条款后付款')`)); ok(true, '接着在「联系客服」里问过的那一段');
  await tap('.hppanel .composer .ta', 'agents.html'); await sleep(1200); shot('h2'); ok(await P('agents.html', `(() => { const b = document.querySelector('.hppanel').getBoundingClientRect(); return b.top >= 0 && b.bottom <= innerHeight; })()`), '键盘出来，小窗整个还在屏上'); key(4); await sleep(600);
  ok(await P('agents.html', panelOn), '第一下返回只收键盘'); key(4); await sleep(500); ok(!(await P('agents.html', panelOn)) && await vis('agents.html'), '第二下收小窗，还在首页');
  await tap('.hpkey', 'agents.html'); await until('小窗', () => P('agents.html', panelOn)); at(756, 2280); await until('订单', () => vis('orders.html')); at(108, 2280); await until('首页', () => vis('agents.html')); ok(!(await P('agents.html', panelOn)), '小窗开着也能换页签，换走时小窗收起');
  await tap('.hpkey', 'agents.html'); await sleep(500); await tap('#hp-wide', 'agents.html'); await until('消息页里的问 AI', () => vis('messages.html#ai')); await sleep(700); key(4); await sleep(800); ok(await vis('agents.html') && !(await P('agents.html', panelOn)), '「在消息页打开」另开一屏，退回来小窗已收起');
  console.log('· 消息里的问 AI：接着刚才的对话，查订单出卡片');
  const A = 'messages.html#ai', cards = n => `document.querySelectorAll('.cpane .hpord').length === ${n}`;
  at(540, 2280); await until('消息', () => vis('messages.html')); await sleep(600); await tap('#row-ai', 'messages.html'); await until('问 AI', () => ev(A, `document.documentElement.classList.contains('conv') && document.querySelector('.cpane .log').innerText.includes('核对条款后付款')`)); await sleep(500); ok(await vis(A), '另开一屏，刚才的对话还在');
  await ev(A, `(() => { const t = document.querySelector('.cpane .ta'); t.value = '0x' + 'b2'.repeat(20); t.dispatchEvent(new Event('input', { bubbles: true })); return 1; })()`); await tap('.cpane .composer .btn', A); await until('三张卡', () => ev(A, cards(3) + ` && !!document.querySelector('.hpords .btn.primary:not(:disabled)')`)); await sleep(900); shot('v4'); ok(true, '按地址查到订单，出了卡片');
  await ev(A, `document.querySelector('.hpords').lastElementChild.scrollIntoView({ block: 'center' }), 1`); await sleep(400); await tap('.hpords .hpord:nth-child(3) .btn.primary', A); await until('答的那一张', () => ev(A, cards(4) + ` && !document.querySelector('.cpane .composer .btn').disabled`)); await sleep(1200); shot('v5'); ok(true, '选了「是这张」，只剩这一张');
  await tap('#hp-over', A); await until('转到客服会话', () => ev('messages.html#c=', `(document.querySelector('.cpane .composer textarea') || {}).value?.includes('我与 AI 的对话')`)); await sleep(500); shot('v6'); ok(true, '转给客服：对话放进客服会话的输入框'); key(4); await sleep(700); if (!(await top()).url.endsWith('messages.html')) key(4); await sleep(800); ok((await top()).url.endsWith('messages.html'), '返回键先收键盘，再回到消息列表');
  at(756, 2280); await until('订单', () => vis('orders.html')); await sleep(500);

  await noEravon(); await rest();
} catch (e) { if (e !== 0) { console.error(String(e.message || e)); shot('stuck'); process.exitCode = 1; } } finally { adb('shell', 'am', 'force-stop', PKG); srv.kill(); env.stop(); more.stop(); setTimeout(() => process.exit(), 300); }
