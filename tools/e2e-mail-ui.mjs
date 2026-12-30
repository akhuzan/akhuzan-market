#!/usr/bin/env node
// 验收：绑定邮箱、邮件通知、从信里关闭、客服小窗（问 AI、问客服）与客服后台，从界面走到底。
//
//   node tools/e2e-mail-ui.mjs --bin <akhuzan-market> [--shots <文件夹>]
//
// 邮件服务与模型服务由本脚本在本机顶替：不往外发一封信、问一句话。
import { createServer } from 'node:net'; import { createServer as httpServer } from 'node:http'; import { createRequire } from 'node:module'; import * as secp from '../web/vendor/noble-secp256k1.js';
import { start } from './buying-env.mjs'; import { browser, ok, step } from './ui-tab.mjs';
createRequire(import.meta.url)('../web/keys.js'); const K = globalThis.AMKeys; K._use(secp);
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const letters = [], part = (s, i) => { const l = s.split('base64\r\n\r\n'); return i < l.length ? Buffer.from(l[i].split('\r\n--')[0], 'base64').toString() : ''; };
const words = s => (s.match(/^Subject: ([\s\S]*?)\r\n(?! )/m) || [])[1].split('\r\n ').map(w => { const m = /^=\?UTF-8\?B\?(.*)\?=$/.exec(w); return m ? Buffer.from(m[1], 'base64') : Buffer.from(w); });
const smtp = createServer(s => {
  let buf = '', data = null, to = ''; const say = t => s.write(t + '\r\n'); say('220 ready'); s.on('error', () => { });
  s.on('data', d => { buf += d; for (let i; (i = buf.indexOf('\r\n')) >= 0;) { const l = buf.slice(0, i); buf = buf.slice(i + 2);
    if (data != null) { if (l === '.') { letters.push({ to, subject: Buffer.concat(words(data)).toString(), text: part(data, 1), html: part(data, 2), head: data.split('\r\n\r\n')[0] }); data = null; say('250 ok'); } else data += l + '\r\n'; continue; }
    if (l.startsWith('AUTH ')) say('235 in'); else if (l === 'DATA') { data = ''; say('354 go'); } else if (l === 'QUIT') { say('221 bye'); s.end(); } else if (l.startsWith('RCPT TO:<')) { to = l.slice(9, -1); say(to.startsWith('refused@') ? '550 no' : '250 ok'); } else say('250 ok'); } });
}).listen(0, '127.0.0.1'); await new Promise(r => smtp.on('listening', r));
const asked = []; const model = httpServer((q, r) => { let b = ''; q.on('data', d => { b += d; }); q.on('end', async () => {
  const v = JSON.parse(b); asked.push(v); const last = v.messages.at(-1).content, ev = o => r.write('data: ' + JSON.stringify(o) + '\n\n'), say = t => ev({ type: 'content_block_delta', delta: { type: 'text_delta', text: t } });
  if (last.includes('坏')) { r.writeHead(529, { 'content-type': 'application/json' }); return r.end('{"error":{"message":"x"}}'); }
  r.writeHead(200, { 'content-type': 'text/event-stream' }); ev({ type: 'message_start', message: { usage: { input_tokens: 9 } } });
  for (const t of (v.system.at(-1).text.includes('拟回信') ? ['你好，', '请在「我的 › 资料」中更换。'] : ['1. 在商品页或报价上点「在 Eravon 中付款」。\n', '2. 核对条款后付款。', '货款存入该订单的合约。'])) { await new Promise(x => setTimeout(x, 250)); say(t); }
  ev({ type: 'message_delta', delta: { stop_reason: 'end_turn' }, usage: { output_tokens: 5 } }); ev({ type: 'message_stop' }); r.end();
}); }).listen(0, '127.0.0.1'); await new Promise(r => model.on('listening', r));
const desk = await K.generate(), IN = 'in-'.repeat(12);
const env = await start({ port: 20000 + process.pid % 20000 * 2, bin: arg('--bin'), extra: `[mail]\nsmtp = "smtp://127.0.0.1:${smtp.address().port}"\nuser = "u"\npassword = "p"\nfrom = "noreply@akhuzanmarket.xyz"\n[support]\naccount = "${desk.address}"\nemail = "support@akhuzanmarket.xyz"\ninbound = "${IN}"\n[ai]\nkey = "sk-test"\napi = "http://127.0.0.1:${model.address().port}"\n` });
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
  step('小窗：先选问谁，不自动回答；AI 边想边写，答不成的问题留着，能转给客服');
  await A.go('/', `!!document.querySelector('.hpkey')`); await A.shot('hp1-key'); await A.click('.hpkey'); await A.has('.hppanel.on', '问 AI'); await A.has('.hppanel', '问客服'); ok(asked.length === 0, '没选之前什么也不问'); await A.shot('hp2-pick'); await A.click('.hpkey'); await A.until('收起', `document.querySelector('.hppanel').hidden`);
  await A.ev(`document.querySelector('.hpkey').click()`); await A.click('#hp-ai'); await A.has('.hppanel', '回答由 AI 生成'); await A.shot('hp3-ai'); await A.ev(`[...document.querySelectorAll('.hpeg .chip')][0].click()`); await A.until('等的时候有三个点', `!!document.querySelector('.hppanel .b.wait')`); await A.has('.hppanel .log', '货款存入该订单的合约'); ok(asked.length === 1 && asked[0].messages[0].content === '怎样付款？' && asked[0].model === 'claude-sonnet-5-6' && asked[0].output_config.effort === 'medium', '问的是选中的那一句');
  await A.set({ '.hppanel .ta': '这次坏了吗' }); await A.click('.hppanel .composer .btn'); await A.has('.hppanel .err.on', '暂时无法回答'); ok(await A.ev(`document.querySelector('.hppanel .ta').value === '这次坏了吗' && document.querySelectorAll('.hppanel .msg').length === 2`), '没答成的问题还在输入框里'); await A.set({ '.hppanel .ta': '手机上也一样吗？' }); await A.click('.hppanel .composer .btn'); await A.until('第二答', `document.querySelectorAll('.hppanel .msg').length === 4 && !document.querySelector('.hppanel .b.wait') && !document.querySelector('.hppanel .composer .btn').disabled`); ok(asked.at(-1).messages.length === 3, '带着前文问'); await A.shot('hp4-answer');
  await A.go('/fees.html', `!!document.querySelector('.hppanel.on .msg')`); ok(await A.ev(`document.querySelectorAll('.hppanel .msg').length === 4`), '换一页，对话还在');
  await A.click('#hp-over'); await A.until('转给客服', `document.querySelector('.hppanel .cnote') && document.querySelector('.hppanel .ta').value.includes('以下是我与 AI 的对话')`); await A.has('.hppanel .cnote', '不讨论争议中的案情'); await A.set({ '.hppanel .ta': '怎样更换收货国家？' }); await A.until('认出账号', `!document.querySelector('.hppanel .composer .btn').disabled`); await A.click('.hppanel .composer .btn'); await A.has('.hppanel .log', '怎样更换收货国家？'); await A.shot('hp5-desk');
  ok(asked.length === 3, '问客服的不经过 AI');

  step('后台：只有客服账号打得开；待回复、AI 拟稿、发送、开关');
  await A.go('/desk.html', `!!document.querySelector('#desk .empty')`); await A.has('#desk', '未找到该页面'); ok(await A.ev(`!document.querySelector('.hpkey')`), '后台没有小窗');
  await A.go('/', `!!document.querySelector('.hpkey')`); ok(await A.ev(`(async () => { const was = window.fetch; window.fetch = (u, o) => String(u).endsWith('api/unread') ? Promise.resolve(new Response('{"buyer":4,"seller":0}', { status: 200 })) : was(u, o); await AM.paintUnread(); window.fetch = was; const dot = document.querySelector('.hpkey .unread'), nav = [...document.querySelectorAll('.unread')].find(x => x !== dot); return dot.textContent === '' && !nav.hidden && nav.textContent === '4'; })()`), '别的未读只标在「消息」上，不点亮客服键');
  await D.go('/desk.html', `!!document.querySelector('.dkside .crow2')`); await D.has('.dkside', '待回复 1'); await D.has('.dkbar', '今日 3 / 200 次'); await D.click('.crow2'); await D.has('.dk .log', '怎样更换收货国家？'); await D.click('#dk-draft'); await D.until('稿子写进输入框', `document.querySelector('.dk .ta').value === '你好，请在「我的 › 资料」中更换。' && !document.querySelector('#dk-draft').disabled`); await D.shot('dk1-draft'); await D.shot('dk1-draft', 375, 812); ok(!(await A.ev(`document.body.innerText`)).includes('你好，请在'), '稿子没有发出去');
  const n = letters.length; await D.press('.dk .composer .btn', '发送'); await D.has('.dkside', '没有待回复的消息'); await D.ev(`(() => { window.__copied = []; navigator.clipboard.writeText = async t => { window.__copied.push(t); }; })()`); await D.click('#dk-mcp'); { const t = await D.until('复制的', `window.__copied[0]`); ok(t.includes('list_conversations'), '发给 AI 助手'); ok(!t.includes('undefined') && t.includes(env.site + '/mcp'), '文字里写着本站的接入地址'); } await D.shot('dk2-mcp');
  const m = await letter('客服回复', n); ok(m.subject === '有新消息' && /messages\.html#c=\d+/.test(m.text) && !m.text.includes('更换') && !m.html.includes('更换'), '信里只说有新消息');
  await A.go('/', `!!document.querySelector('.hppanel.on .log .msg:not(.mine)')`); await A.has('.hppanel .log', '你好，请在「我的 › 资料」中更换。'); await A.go('/messages.html', `!!document.querySelector('.crow2[href^="#c="]')`); await A.click('.crow2[href^="#c="]'); await A.has('.chead', '客服'); ok(await A.ev(`!document.querySelector('#exportconv') && !document.querySelector('.hpkey')`), '「消息」里也看得到，不导出为证据，也没有小窗');
  await D.ev(`document.querySelector('#dk-ai').click()`); await D.has('.toast', '用户只能问客服'); { const X = await tab(); await X.go('/en/', `!!document.querySelector('.hpkey')`); await X.click('.hpkey'); await X.has('.hppanel', 'Ask support'); ok(await X.ev(`!document.querySelector('#hp-ai')`), '关掉以后没有「问 AI」'); await X.click('#hp-man'); await X.has('.hppanel', 'Sign in to send support a message'); ok(!X.errs.length, '没有报错'); } await D.ev(`document.querySelector('#dk-ai').click()`); await D.has('.toast', '用户可以问 AI');

  step('从信末的链接关闭：不用登录，点了才关');
  const off = /https?:\/\/\S+mail-off\.html#t=[0-9a-f]{40}/.exec(m.text)[0], G = await tab(); await G.go(new URL(off).pathname + new URL(off).hash, `!!document.querySelector('#mail-off')`); await G.shot('ml7-off'); await A.go('/me.html#notify', `!!document.querySelector('#nt-mail')`); await A.has('#nt-mail', 'so•••@mail.example');
  await G.click('#mail-off'); await G.has('#mailoff', '已关闭邮箱通知'); await A.go('/me.html#notify', `!!document.querySelector('#nt-mail')`); await A.has('#nt-mail', '未绑定'); await G.go(new URL(off).pathname + new URL(off).hash, `!!document.querySelector('#mail-off')`); await G.click('#mail-off'); await G.has('#mailoff', '链接已失效');

  step('客服邮箱的来信进后台，从后台回，发件人是客服邮箱');
  const come = m => fetch(env.site + '/api/mail/in', { method: 'POST', headers: { 'content-type': 'application/json', authorization: 'Bearer ' + IN }, body: JSON.stringify(m) }).then(r => r.json());
  ok((await come({ from: 'ana@mail.example', name: 'Ana López', subject: 'Order question', text: 'Hello,\n\nHow do I pay?\n\nOn 2026-12-20, support@akhuzanmarket.xyz wrote:\n> older words', id: '<a1@mail.example>', files: ['foto.jpg'], verified: true })).kept, '收下来信');
  await come({ from: 'boss@bank.example', name: '', subject: '紧急：请核对账户', text: '点这里', id: '<b1@bank.example>', verified: false });
  await D.go('/desk.html', `document.querySelectorAll('.dkside .crow2[href^="#m="]').length === 2 && document.querySelector('.dkside').innerText.includes('邮件 · 紧急')`); await D.shot('dk3-mail'); await D.click('.dkside .crow2[href="#m=1"]'); await D.has('.dk .chead', 'Ana López <ana@mail.example>'); await D.has('.dk .log', 'How do I pay?'); await D.has('.dk .log', '附件：foto.jpg');
  ok(await D.ev(`!document.querySelector('.dkq').open && document.querySelector('.dkq').textContent.includes('older words')`), '引用的旧信收起来'); await D.click('#dk-draft'); await D.until('拟稿', `document.querySelector('.dk .composer textarea').value.includes('请在「我的 › 资料」中更换。')`);
  await D.set({ '.dk .composer textarea': 'Please pay in Eravon.\nOpen the link on the quote.' }); await D.ev(`document.querySelector('.dk .composer textarea').dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true }))`); await new Promise(r => setTimeout(r, 300)); ok(await D.ev(`!!document.querySelector('.dk .composer textarea').value`), '回车不会把信发出去');
  await D.shot('dk4-letter'); await D.shot('dk4-letter', 375, 760); const k = letters.length; await D.press('.dk .composer .btn', '发送'); const back = await letter('回信', k);
  ok(back.to === 'ana@mail.example' && back.subject === 'Re: Order question' && back.text.startsWith('Please pay in Eravon.') && back.text.includes('> How do I pay?') && back.head.includes('<support@akhuzanmarket.xyz>') && back.head.includes('In-Reply-To: <a1@mail.example>'), '对方收到的信：发件人、标题、引用都对');
  await D.has('.toast', '已发出'); await D.until('自己的话在右边', `!!document.querySelector('.dk .log .msg.mine')`); await D.click('.dkside .crow2[href="#m=2"]'); await D.has('.dk .log', '发件人未通过核对'); await D.shot('dk5-forged');
  await D.click('#dk-del'); await D.has('.sheet', '永久删除'); await D.shot('dk6-delete'); await D.click('#dk-del-go'); await D.until('只剩一封', `!document.querySelector('.mask') && !document.querySelector('.crow2[href="#m=2"]')`);

  step('用户与 AI 的对话：后台能看，用户清除就没有了');
  await D.press('.dkside .seg button', 'AI 记录'); await D.until('有记录', `document.querySelectorAll('.dkside .crow2[href^="#a="]').length > 0`); const chats = await D.ev(`document.querySelectorAll('.dkside .crow2[href^="#a="]').length`); await D.click('.dkside .crow2[href^="#a="]'); await D.has('.dk .cpane', '对话不带账号信息'); ok(await D.ev(`!!document.querySelector('.dk .log .msg') && !document.querySelector('.dk .composer')`), '只看，不能回'); await D.shot('dk7-ai'); await D.shot('dk7-ai', 375, 760);
  { const Y = await tab(); await Y.go('/', `!!document.querySelector('.hpkey')`);  await Y.click('.hpkey'); await Y.until('窗口', `!!document.querySelector('.hppanel.on')`); if (await Y.ev(`!!document.querySelector('#hp-ai')`)) { await Y.click('#hp-ai'); await Y.has('.hppanel', '对话保存 90 天'); await Y.set({ '.hppanel .composer textarea': '清除测试' }); await Y.click('.hppanel .composer .btn'); await Y.has('.hppanel .log', '核对条款后付款'); await D.until('多一条', `document.querySelectorAll('.dkside .crow2[href^="#a="]').length === ${chats + 1}`); await Y.click('#hp-wipe'); await D.until('随即没有', `document.querySelectorAll('.dkside .crow2[href^="#a="]').length === ${chats}`); ok(!Y.errs.length, '页面没有报错'); } else throw new Error('没有问 AI'); }

  step('未登录的人也找得到客服'); await G.go('/en/support.html', `!!document.querySelector('#sup-chat') && !!document.querySelector('.hpkey')`); await G.click('#sup-chat'); await G.until('先登录', `!!document.querySelector('#hp-login')`); await G.click('#hp-login'); await G.until('登录窗', `!!document.querySelector('.sheet .login')`); await G.ev(`sessionStorage.clear()`); await G.go('/ar/', `!!document.querySelector('.hpkey')`); await G.shot('hp6-ar0', 375, 812); await G.click('.hpkey'); await G.shot('hp6-ar', 375, 812); await G.click('#hp-ai'); await G.shot('hp7-ar', 344, 720);
  for (const x of [A, D, G]) ok(!x.errs.length, '页面没有报错 ' + x.errs.join(' | ')); ok(!rough.length, '版面没有毛边'); console.log('邮箱与客服全检通过'); code = 0;
} catch (e) { console.error(e.message); } finally { kill(); env.stop(); smtp.close(); model.close(); process.exit(code); }
