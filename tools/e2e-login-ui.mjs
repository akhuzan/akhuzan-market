#!/usr/bin/env node
// 验收：本站账号的登录，从界面走到底。对着任何一台在跑的服务器都行（样张模式也行，登录不读链）。
//
//   node tools/e2e-login-ui.mjs [--site http://localhost:8750]
//
// 用本机 Chrome 的无头模式（临时资料夹）：浏览器钱包登录（假钱包）→ 新建账号（抄助记词、验两个词、设用户名与密码）→ 退出 →
// 凭用户名与密码登录 → 输错密码 → 在「安全」里改密码、看助记词 → 退出后凭助记词重设密码 →
// 连错 5 次被锁。中间有几处停顿，是在等登录接口的限速回满。
import { spawn } from 'node:child_process';
import { mkdtempSync, writeFileSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const SITE = arg('--site', 'http://localhost:8750'), SHOTS = arg('--shots');
const CHROME = process.env.CHROME || '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const sleep = ms => new Promise(r => setTimeout(r, ms));
const step = m => console.log('·', m);
const ok = (c, m) => { if (!c) { console.error('FAILED:', m); throw new Error(m); } console.log('  ✓', m); };

const prof = mkdtempSync(join(tmpdir(), 'akhuzan-ui-'));
const port = 9400 + Math.floor(Math.random() * 400);
const chrome = spawn(CHROME, ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${prof}`, '--no-first-run', '--no-default-browser-check', '--window-size=1280,1000', 'about:blank'], { stdio: 'ignore' });
let code = 1;
try {
  let list = null;
  for (let i = 0; i < 50 && !list; i++) { await sleep(200); try { list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json(); } catch (e) { } }
  const ws = new WebSocket(list.find(t => t.type === 'page').webSocketDebuggerUrl);
  await new Promise(r => ws.onopen = r);
  let id = 0; const waiting = new Map();
  ws.onmessage = m => { const d = JSON.parse(m.data); if (d.id && waiting.has(d.id)) { waiting.get(d.id)(d); waiting.delete(d.id); } };
  const cdp = (method, params = {}) => new Promise(r => { const i = ++id; waiting.set(i, r); ws.send(JSON.stringify({ id: i, method, params })); });
  const ev = async expr => { const r = await cdp('Runtime.evaluate', { expression: expr, awaitPromise: true, returnByValue: true }); if (r.result.exceptionDetails) throw new Error(JSON.stringify(r.result.exceptionDetails).slice(0, 600)); return r.result.result.value; };
  const go = async path => { await cdp('Page.navigate', { url: SITE + path }); await sleep(1500); };
  const shot = async name => { if (!SHOTS) return; mkdirSync(SHOTS, { recursive: true }); const s = await cdp('Page.captureScreenshot', { format: 'png' }); writeFileSync(join(SHOTS, name + '.png'), Buffer.from(s.result.data, 'base64')); };
  const sheet = () => ev(`(document.querySelector('.sheet') || {}).innerText || ''`);
  const until = async (what, f, secs = 30) => { const t = Date.now(); for (;;) { const v = await f(); if (v) return v; if (Date.now() - t > secs * 1000) { console.error(await sheet()); throw new Error('等不到：' + what); } await sleep(250); } };
  // 面板里：按标签文字填输入框、按文字点按钮
  const fill = (label, value) => ev(`(() => { const l = [...document.querySelectorAll('.sheet label')].find(x => x.firstChild && x.firstChild.textContent === ${JSON.stringify(label)}); const i = l.querySelector('input'); i.value = ${JSON.stringify(value)}; i.dispatchEvent(new Event('input', { bubbles: true })); })()`);
  const click = text => ev(`(() => { const all = [...document.querySelectorAll('.sheet button')].filter(x => x.textContent.trim() === ${JSON.stringify(text)}); const b = all.find(x => x.classList.contains('primary')) || all[0]; if (!b) throw new Error('no button ' + ${JSON.stringify(text)}); b.click(); })()`);
  const me = () => ev(`(async () => { const t = JSON.parse(localStorage.getItem('am.session') || 'null'); if (!t) return null; const r = await fetch('/api/me', { headers: { authorization: 'Bearer ' + t } }); return r.ok ? r.json() : null; })()`);
  // 助记词窗：点「显示」读出明文；填词格按序号填并离开格子；整组粘贴进第一格
  const reveal = async () => { await click('显示'); return ev(`[...document.querySelectorAll('.sheet .words li .w')].map(x => x.textContent)`); };
  const cells = (ks, vs) => ev(`(() => { const ins = [...document.querySelectorAll('.sheet .wordin input')]; ${JSON.stringify(ks)}.forEach((k, n) => { const i = ins[k]; i.focus(); i.value = ${JSON.stringify(vs)}[n]; i.dispatchEvent(new Event('input', { bubbles: true })); i.blur(); }); })()`);
  const paste = async text => { await until('填词格', () => ev(`!!document.querySelector('.sheet .wordin input')`)); return ev(`(() => { const i = document.querySelector('.sheet .wordin input'); i.focus(); i.value = ${JSON.stringify(text)}; i.dispatchEvent(new Event('input', { bubbles: true })); document.activeElement.blur(); })()`); };
  const signOut = async () => { await ev(`AM.logout()`); await sleep(500); };
  const signInWith = async (user, pass) => { await ev(`AM.openLogin()`); await sleep(300); await fill('用户名', user); await fill('密码', pass); await click('登录'); };
  await cdp('Page.enable'); await cdp('Runtime.enable');
  await cdp('Emulation.setFocusEmulationEnabled', { enabled: true }); // 无头窗口也照常发 focus 与 blur
  await cdp('Emulation.setDeviceMetricsOverride', { width: 1280, height: 1000, deviceScaleFactor: 1, mobile: false });
  const user = 'ui' + Date.now().toString(36), pass1 = '第一个密码 one', pass2 = 'second-password-2', pass3 = 'third password 3';

  step('浏览器钱包：连接与签名两个请求，中间留出窗口关闭的时间');
  // 假钱包：连接的窗口关闭后 400 毫秒内来的签名请求不弹窗，与接连两个请求时漏弹窗口的钱包一样
  await go('/');
  await ev(`(async () => { const k = await AMKeys.generate(); let closed = 0; window.fake = { denied: true, missed: 0, asked: [], address: k.address };
    const until = f => new Promise(r => { const t = setInterval(() => { if (f()) { clearInterval(t); r(); } }, 20); });
    window.ethereum = { request: async ({ method, params }) => { fake.asked.push(method); fake.open = false;
      if (method === 'eth_requestAccounts') { fake.open = true; await until(() => fake.yes); fake.yes = false; closed = Date.now(); return [k.address]; }
      if (Date.now() - closed < 400) { fake.missed++; return new Promise(() => {}); }
      fake.open = true; await until(() => fake.yes || fake.no); const no = fake.no; fake.yes = fake.no = false; if (no) throw { code: 4001 };
      return AMKeys.signPersonal(k.priv, new TextDecoder().decode(AMKeys.unhex(params[0]))); } }; })()`);
  await ev(`AM.openLogin()`); await sleep(300);
  const opt = () => ev(`(() => { const b = document.querySelector('#lg-wallet'); return b && { tip: b.querySelector('small').textContent, off: b.disabled }; })()`);
  const idle = await opt();
  ok(!idle.off && idle.tip.includes('浏览器钱包'), '按钮平时写用途');
  await ev(`document.querySelector('#lg-wallet').click()`);
  await until('连接窗口', () => ev(`fake.asked.length === 1 && fake.open`));
  let w = await opt(); ok(w.off && w.tip === '请在钱包中确认', '等钱包答复时写「请在钱包中确认」，不能重复点');
  await shot('l0-wallet');
  await ev(`fake.yes = true`);
  await until('签名窗口', () => ev(`fake.asked.length === 2`));
  ok(await ev(`fake.missed === 0`), '连接的窗口关完才请求签名，签名窗口弹得出来');
  w = await opt(); ok(w.off && w.tip === '请在钱包中确认', '等签名时仍写「请在钱包中确认」');
  await until('签名窗口打开', () => ev(`fake.open`)); await ev(`fake.no = true`);
  await until('拒签', async () => (await sheet()).includes('钱包未签名'));
  w = await opt(); ok(!w.off && w.tip === idle.tip, '在钱包里拒签：写明原因，按钮恢复，可以重试');
  await ev(`fake.asked = []; document.querySelector('#lg-wallet').click()`);
  await until('再连接', () => ev(`fake.asked.length === 1 && fake.open`)); const wa = await ev(`fake.address`); await ev(`fake.yes = true`);
  await until('再签名', () => ev(`fake.asked.length === 2 && fake.open`)); await ev(`fake.yes = true`);
  ok((await until('钱包登录', me)).address === wa, '签名后登录成功，账号就是钱包地址');
  await until('问一次用户名和密码', () => ev(`!!document.querySelector('#pw-form')`)); await click('暂不设置'); ok((await until('跳过', async () => { const a = await me(); return a && !a.askPassword && a; })).username === null, '登录后问一次，可以不设');
  await sleep(1500); await signOut(); await sleep(21000);

  step('新建账号：抄助记词、验两个词、设用户名与密码');
  await go('/');
  await ev(`AM.openLogin()`); await sleep(300);
  ok((await sheet()).includes('登录') && (await sheet()).includes('新建账号') && (await sheet()).includes('忘记了？'), '登录面板：登录、新建账号、忘记了？，另有外部钱包一路');
  await click('新建账号');
  await until('助记词', () => ev(`document.querySelectorAll('.sheet .words li').length === 12`));
  ok(await ev(`[...document.querySelectorAll('.sheet .words li .w')].every(x => x.textContent === '••••••')`), '助记词默认遮住');
  const words = await reveal();
  ok(words.length === 12 && words.every(w => /^[a-z]+$/.test(w)), '点「显示」后出 12 个英文词');
  await click('隐藏');
  ok(await ev(`[...document.querySelectorAll('.sheet .words li .w')].every(x => x.textContent === '••••••')`), '点「隐藏」又遮住');
  await reveal();
  await shot('l1-words');
  await click('已抄写');
  const asked = await ev(`[...document.querySelectorAll('.sheet .wordin li')].map(x => +x.dataset.n)`);
  ok(asked.length === 2 && await ev(`[...document.querySelectorAll('.sheet .wordin input')].every(x => x.classList.contains('sec'))`), `要求填回第 ${asked.join('、')} 个词，输入默认遮住`);
  await cells([0, 1], ['zzzz', words[asked[1] - 1]]); await click('下一步');
  await until('不在词表', async () => (await sheet()).includes(`第 ${asked[0]} 个词不在词表里`));
  const other = words.find((w, i) => i !== asked[0] - 1);
  await cells([0], [other]); await click('下一步');
  await until('词不对', async () => (await sheet()).includes('助记词不一致'));
  ok(true, '不在词表里的词、对不上的词都拦下');
  await cells([0, 1], asked.map(n => words[n - 1].slice(0, 4).length === words[n - 1].length ? words[n - 1] : words[n - 1].slice(0, 4)));
  ok(JSON.stringify(await ev(`[...document.querySelectorAll('.sheet .wordin input')].map(x => x.value)`)) === JSON.stringify(asked.map(n => words[n - 1])), '只填前 4 个字母，离开格子时补全');
  await click('下一步');
  await until('用户名与密码', async () => (await sheet()).includes('确认密码'));
  await fill('用户名', user); await fill('密码', 'short'); await fill('确认密码', 'short'); await click('新建账号');
  await until('密码太短', async () => (await sheet()).includes('密码太短'));
  await fill('密码', pass1); await fill('确认密码', pass1 + 'x'); await click('新建账号');
  await until('两遍不一样', async () => (await sheet()).includes('两次输入的密码不一致'));
  ok(true, '密码太短、两遍不一样都拦下');
  await fill('确认密码', pass1); await click('新建账号');
  const a1 = await until('已登录', me);
  ok(a1.username === user, `账号已建并登录：用户名 ${a1.username}，地址 ${a1.address.slice(0, 10)}…`);
  const kept = await ev(`JSON.stringify(Object.fromEntries(Object.keys(localStorage).map(k => [k, localStorage.getItem(k)])))`);
  ok(!words.some(w => kept.includes(w)) && !/"am\.key"/.test(kept), '本机存储里没有助记词，也没有私钥');

  step('退出，再凭用户名与密码登录');
  await sleep(1500); await signOut();
  ok((await me()) === null, '已退出');
  await signInWith(user, 'not the password');
  await until('密码不对', async () => (await sheet()).includes('用户名或密码错误'));
  ok(true, '密码不对：「用户名或密码不对。请重试。」');
  await fill('密码', pass1); await click('登录');
  const a2 = await until('再次登录', me);
  ok(a2.address === a1.address, '同一个地址');

  step('「我的账户 › 安全」：登录方式、改密码、看助记词');
  await sleep(21000);
  await go('/me.html#security');
  ok((await ev(`document.querySelector('#me').innerText`)).includes('用户名 · ' + user), '登录方式写着「用户名 · ' + user + '」');
  await ev(`[...document.querySelectorAll('#me .linkbtn')].find(b => b.textContent === '查看').click()`); await sleep(300);
  await fill('密码', pass1); await click('查看');
  await until('助记词', () => ev(`document.querySelectorAll('.sheet .words li').length === 12`));
  ok(await ev(`document.querySelector('.sheet .words').classList.contains('masked')`), '解开后仍先遮住');
  const shown = await reveal();
  ok(shown.join(' ') === words.join(' '), '点「显示」，与新建时的助记词一样');
  await ev(`document.querySelector('.sheet header .x').click()`); await sleep(400);
  await ev(`[...document.querySelectorAll('#me .linkbtn')].find(b => b.textContent === '修改密码').click()`); await sleep(300);
  await fill('当前密码', pass1); await fill('新密码', pass2); await fill('确认密码', pass2);
  await ev(`[...document.querySelectorAll('.sheet footer button')][0].click()`);
  await until('已修改', async () => (await ev(`(document.querySelector('.toast.on') || {}).textContent || ''`)).includes('已修改密码'));
  ok((await me()).address === a1.address, '已修改密码，仍然登录着');

  step('旧密码不能再用，新密码可以');
  await sleep(21000);
  await signOut(); await go('/');
  await signInWith(user, pass1);
  await until('旧密码不对', async () => (await sheet()).includes('用户名或密码错误'));
  await fill('密码', pass2); await click('登录');
  ok((await until('新密码登录', me)).address === a1.address, '旧密码被拒，新密码登录成功');

  step('忘记密码：凭助记词重设');
  await sleep(15000);
  await signOut(); await go('/');
  await ev(`AM.openLogin()`); await sleep(300); await click('忘记了？'); await ev(`document.querySelector('#lg-words').click()`);
  await paste('legal winner thank year wave sausage worth useful legal winner thank year'); await click('下一步');
  await until('助记词无效', async () => (await sheet()).includes('助记词无效'));
  ok(true, '校验不对的助记词被拦下');
  await ev(`[...document.querySelectorAll('.sheet .wordin input')].forEach(x => x.value = '')`);
  await paste('  ' + words.join('  ').toUpperCase() + ' ');
  ok(JSON.stringify(await ev(`[...document.querySelectorAll('.sheet .wordin input')].map(x => x.value)`)) === JSON.stringify(words), '整组粘贴进第一格，依次分到 12 格（大写与多余空白都收拾好）');
  await click('下一步');
  await until('设新密码', async () => (await sheet()).includes(`为 ${user} 设新密码`));
  ok(true, `认出账号：「为 ${user} 设新密码」`);
  await fill('密码', pass3); await fill('确认密码', pass3); await click('保存');
  ok((await until('重设后登录', me)).address === a1.address, '已重设并登录');

  step('连错 5 次：锁定');
  await sleep(21000);
  await signOut(); await go('/');
  await signInWith(user, 'wrong 1');
  await until('第 1 次', async () => (await sheet()).includes('用户名或密码错误'));
  for (let n = 2; n <= 5; n++) { await fill('密码', 'wrong ' + n); await click('登录'); await sleep(1800); }
  await until('锁定', async () => (await sheet()).includes('已锁定 15 分钟'));
  await fill('密码', pass3); await click('登录'); await sleep(2500);
  ok((await sheet()).includes('已锁定 15 分钟') && (await me()) === null, '第 5 次输错后锁定，这时连对的密码也进不去');
  await shot('l2-locked');
  console.log('\n登录全流程通过');
  code = 0;
} catch (e) {
  console.error(String(e && e.stack || e));
} finally {
  chrome.kill();
  process.exit(code);
}
