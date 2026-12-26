#!/usr/bin/env node
// 验收：绑定邮箱、邮件通知、从信里关闭、联系客服，从界面走到底。
//
//   node tools/e2e-mail-ui.mjs --bin <akhuzan-market> [--shots <文件夹>]
//
// 邮件服务由本脚本在本机顶替：收下信、拆开来看，不往外发一封。
import { createServer } from 'node:net'; import { createRequire } from 'node:module'; import * as secp from '../web/vendor/noble-secp256k1.js';
import { start } from './buying-env.mjs'; import { browser, ok, step } from './ui-tab.mjs';
createRequire(import.meta.url)('../web/keys.js'); const K = globalThis.AMKeys; K._use(secp);
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const letters = [], part = (s, i) => Buffer.from(s.split('base64\r\n\r\n')[i].split('\r\n--')[0], 'base64').toString();
const words = s => (s.match(/^Subject: ([\s\S]*?)\r\n(?! )/m) || [])[1].split('\r\n ').map(w => { const m = /^=\?UTF-8\?B\?(.*)\?=$/.exec(w); return m ? Buffer.from(m[1], 'base64') : Buffer.from(w); });
const smtp = createServer(s => {
  let buf = '', data = null, to = ''; const say = t => s.write(t + '\r\n'); say('220 ready'); s.on('error', () => { });
  s.on('data', d => { buf += d; for (let i; (i = buf.indexOf('\r\n')) >= 0;) { const l = buf.slice(0, i); buf = buf.slice(i + 2);
    if (data != null) { if (l === '.') { letters.push({ to, subject: Buffer.concat(words(data)).toString(), text: part(data, 1), html: part(data, 2) }); data = null; say('250 ok'); } else data += l + '\r\n'; continue; }
    if (l.startsWith('AUTH ')) say('235 in'); else if (l === 'DATA') { data = ''; say('354 go'); } else if (l === 'QUIT') { say('221 bye'); s.end(); } else if (l.startsWith('RCPT TO:<')) { to = l.slice(9, -1); say(to.startsWith('refused@') ? '550 no' : '250 ok'); } else say('250 ok'); } });
}).listen(0, '127.0.0.1'); await new Promise(r => smtp.on('listening', r));
const desk = await K.generate();
const env = await start({ port: 20000 + process.pid % 20000, bin: arg('--bin'), extra: `[mail]\nsmtp = "smtp://127.0.0.1:${smtp.address().port}"\nuser = "u"\npassword = "p"\nfrom = "noreply@akhuzanmarket.xyz"\n[support]\naccount = "${desk.address}"\nemail = "support@akhuzanmarket.xyz"\n` });
const { tab, rough, kill } = browser(env.site, arg('--shots')), letter = async (what, n) => { for (let i = 0; i < 150; i++) { if (letters.length > n) return letters.at(-1); await new Promise(r => setTimeout(r, 100)); } throw new Error('没有收到信：' + what); };
let code = 1;
try {
  const A = await tab(), D = await tab(); await A.signUp('买家'); await D.go('/');
  await D.ev(`(async () => { const j = (p, b) => fetch('/api' + p, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(b) }).then(r => r.json()), ch = await j('/auth/challenge', { address: '${desk.address}' }), r = await j('/auth/login', { address: '${desk.address}', nonce: ch.nonce, signature: await AMKeys.signPersonal('${desk.priv}', ch.message) }); localStorage.setItem('am.session', JSON.stringify(r.token)); })()`);

  step('绑定邮箱：地址不对、收不了、验证码不对，都当场写明');
  await A.go('/me.html#notify', `!!document.querySelector('#nt-mail-btn')`); await A.has('#nt-mail', '未绑定'); await A.shot('ml1-notify'); await A.shot('ml1-notify', 375, 812);
  await A.click('#nt-mail-btn'); await A.until('弹窗', `!!document.querySelector('#ml-addr')`); await A.press('.sheet .btn', '发送验证码'); await A.has('.sheet .err.on', '请填写有效的邮箱地址');
  await A.set({ '#ml-addr': 'refused@mail.example' }); await A.press('.sheet .btn', '发送验证码'); await A.has('.sheet .err.on', '该邮箱无法接收邮件'); await A.shot('ml2-addr');
  await A.set({ '#ml-addr': 'someone@mail.example' }); await A.press('.sheet .btn', '发送验证码'); await A.until('填验证码', `!!document.querySelector('#ml-code')`); await A.has('.sheet .hint', 'someone@mail.example'); await A.until('只剩一张弹窗', `document.querySelectorAll('.mask').length === 1`);
  const c = await letter('验证码', 0), num = /^\d{6}$/m.exec(c.text)[0]; ok(c.to === 'someone@mail.example' && c.subject === '圣山市场邮箱验证码' && c.html.includes(num), '验证码发到了这个邮箱');
  await A.shot('ml3-code'); await A.shot('ml3-code', 375, 812);
  await A.press('.sheet .btn', '确认绑定'); await A.has('.sheet .err.on', '验证码不正确'); await A.set({ '#ml-code': num === '000000' ? '111111' : '000000' }); await A.until('不对的清空重填', `document.querySelector('#ml-code').value === '' && !!document.querySelector('.sheet .err.on')`);
  await A.set({ '#ml-code': '12a3' }); ok(await A.ev(`[...document.querySelectorAll('.otp i')].map(i => i.textContent).join('|') === '1|2|3|||'`), '只留数字，逐格显示'); await A.shot('ml3-typing'); await A.shot('ml3-typing', 344, 780);
  await A.ev(`(() => { const d = new DataTransfer(); d.setData('text', '验证码 ${num.slice(0, 3)} ${num.slice(3)}'); document.querySelector('#ml-code').dispatchEvent(new ClipboardEvent('paste', { clipboardData: d, bubbles: true, cancelable: true })); })()`); await A.has('#nt-mail', 'so•••@mail.example'); await A.has('#nt-mail-btn', '解除绑定'); await A.shot('ml4-bound');
  await A.click('#nt-test'); const t = await letter('测试通知', 1); ok(t.subject === '通知已开启' && t.text.includes('/me.html#notify'), '测试通知走邮箱');

  step('联系客服：页脚与「我的」都进得来；站内一问一答，回复有信通知');
  ok(await A.ev(`!!document.querySelector('.foot a[href="support.html"]')`), '页脚有入口'); await A.go('/me.html', `!!document.querySelector('.mine3')`); ok(await A.ev(`!!document.querySelector('.mine3 a[href="support.html"]')`), '「我的」有入口');
  await A.go('/support.html', `!!document.querySelector('#sup-chat')`); await A.has('#support', '客服不讨论争议中的案情'); await A.has('#sup-mail', 'support@akhuzanmarket.xyz'); await A.shot('ml5-support'); await A.shot('ml5-support', 375, 812);
  await A.click('#sup-chat'); await A.until('会话', `location.pathname === '/messages.html' && !!document.querySelector('.composer .ta')`, 20); await A.has('.chead', '客服'); await A.has('.cnote', '不讨论争议中的案情'); ok(await A.ev(`!document.querySelector('#exportconv')`), '客服会话不导出为证据');
  await A.set({ '.composer .ta': '怎样更换收货国家？' }); await A.press('.composer .btn', '发送'); await A.has('.log', '怎样更换收货国家？'); await A.shot('ml6-chat');
  await D.go('/seller-messages.html', `!!document.querySelector('.crow2')`); await D.click('.crow2'); await D.has('.log', '怎样更换收货国家？'); ok(await D.ev(`!document.querySelector('#offer')`), '客服这边没有报价键'); await D.set({ '.composer .ta': '在「我的 › 资料」中更换。' }); await D.press('.composer .btn', '发送');
  const m = await letter('客服回复', 2); ok(m.subject === '有新消息' && /messages\.html#c=\d+/.test(m.text) && !m.text.includes('更换') && !m.html.includes('更换'), '信里只说有新消息');

  step('从信末的链接关闭：不用登录，点了才关');
  const off = /https?:\/\/\S+mail-off\.html#t=[0-9a-f]{40}/.exec(m.text)[0], G = await tab(); await G.go(new URL(off).pathname + new URL(off).hash, `!!document.querySelector('#mail-off')`); await G.shot('ml7-off'); await A.go('/me.html#notify', `!!document.querySelector('#nt-mail')`); await A.has('#nt-mail', 'so•••@mail.example');
  await G.click('#mail-off'); await G.has('#mailoff', '已关闭邮箱通知'); await A.go('/me.html#notify', `!!document.querySelector('#nt-mail')`); await A.has('#nt-mail', '未绑定'); await G.go(new URL(off).pathname + new URL(off).hash, `!!document.querySelector('#mail-off')`); await G.click('#mail-off'); await G.has('#mailoff', '链接已失效');

  step('未登录的人也找得到客服'); await G.go('/en/support.html', `!!document.querySelector('#sup-chat')`); await G.click('#sup-chat'); await G.until('先登录', `!!document.querySelector('.sheet .login')`);
  for (const x of [A, D, G]) ok(!x.errs.length, '页面没有报错 ' + x.errs.join(' | ')); ok(!rough.length, '版面没有毛边'); console.log('邮箱与客服全检通过'); code = 0;
} catch (e) { console.error(e.message); } finally { kill(); env.stop(); smtp.close(); process.exit(code); }
