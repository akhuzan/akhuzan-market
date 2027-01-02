/* 问 AI 查订单、订单卡片，与转到「消息」页接着聊：起真服务器、假链与假模型，用浏览器走一遍。
   用法：node tools/e2e-ask-ui.mjs --bin <程序> [--shots <目录>] */
import { createServer as httpServer } from 'node:http';
import { writeFileSync } from 'node:fs';
import { start, SELLER, BUYER } from './buying-env.mjs';
import { browser, step, ok } from './ui-tab.mjs';
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; }, J = JSON.stringify;
/* 假模型：问句里有 0x 的就查；找到又没说「是这张」的出卡片，然后作答 */
const asked = []; const model = httpServer((q, r) => { let b = ''; q.on('data', d => { b += d; }); q.on('end', () => {
  const v = JSON.parse(b), last = v.messages.at(-1).content, said = v.messages.filter(m => m.role === 'user' && typeof m.content === 'string').at(-1).content, ev = o => r.write('data: ' + J(o) + '\n\n'); asked.push(v);
  r.writeHead(200, { 'content-type': 'text/event-stream' }); ev({ type: 'message_start', message: { usage: { input_tokens: 9 } } });
  const use = (name, input) => { ev({ type: 'content_block_start', content_block: { type: 'tool_use', id: 't1', name, input: {} } }); ev({ type: 'content_block_delta', delta: { type: 'input_json_delta', partial_json: J(input) } }); ev({ type: 'content_block_stop' }); ev({ type: 'message_delta', delta: { stop_reason: 'tool_use' }, usage: { output_tokens: 5 } }); };
  const say = t => { ev({ type: 'content_block_start', content_block: { type: 'text', text: '' } }); ev({ type: 'content_block_delta', delta: { type: 'text_delta', text: t } }); ev({ type: 'content_block_stop' }); ev({ type: 'message_delta', delta: { stop_reason: 'end_turn' }, usage: { output_tokens: 5 } }); };
  const n = /0x[0-9a-f]+/.exec(said), found = Array.isArray(last) ? (() => { try { return JSON.parse(last[0].content.split('\n')[0]); } catch (e) { return null; } })() : null;
  if (!Array.isArray(last) && n) use('find_orders', { number: n[0] });
  else if (found && found.orders.length && !found.card) use('show_orders', { orders: found.orders.map(o => o.order), ask: true });
  else if (found && !found.orders.length) say('没有查到这张订单。');
  else if (said.includes('是这张')) say('这张订单已开案，等待卖家交付。');
  else say(n ? '是下面哪一张？' : '请给出订单地址、案件编号或买家地址。');
  ev({ type: 'message_stop' }); r.end();
}); }).listen(0, '127.0.0.1'); await new Promise(r => model.on('listening', r));
const env = await start({ port: 20000 + process.pid % 20000 * 2, bin: arg('--bin'), extra: `[support]\naccount = "0x${'5d'.repeat(20)}"\n[ai]\nkey = "sk-test"\napi = "http://127.0.0.1:${model.address().port}"\n` });
const { tab, rough, kill } = browser(env.site, arg('--shots')); let code = 1;
try {
  const A = await tab(), sell = (id, title, price) => env.chain.publish({ name: title, description: ['白瓷。\n', '```akhuzan.market/1', 'item ' + id, 'category home/tableware', 'account ' + SELLER, '```'].join('\n'), goodsRefs: '```eravon.goods-refs/1\n```', price, deliveryDays: 7, confirmDays: 7, openWindowSeconds: 86400, deliveryNotes: '寄出并给运单号', tiers: [[0, '照约定交付'], [100, '未交付']].map(([pct, when]) => ({ pct, when })) });
  const one = env.chain.open(sell('cup0000001', '白瓷杯', 25)), two = env.chain.open(sell('tea0000001', '紫砂壶', 88));
  await A.go('/'); await A.until('两张订单都读到了', `fetch('/api/orders?buyer=${BUYER}').then(r => r.json()).then(j => j.orders.length === 2)`, 20);
  const say = async (box, t) => { await A.set({ [box + ' .composer textarea']: t }); await A.click(box + ' .composer .btn'); };

  step('下载 Eravon 旁边的小问号：上手步骤、页脚、登录窗口里都有');
  for (const [l, w] of [['', '以太坊虚拟机'], ['/ar', 'إيثيريوم'], ['/fr', 'séquestre']]) {
    await A.go(l + '/start.html', `!!document.querySelector('.evq')`); ok(await A.ev(`(() => { const u = 'https://galeed.xyz' + '${l}' + '/download', n = [...document.querySelectorAll('a[href*="galeed.xyz/"][href$="download"]')]; if (AM.GET !== u || document.querySelector('a[href*="/eravon/releases/"]')) return false; return n.length > 1 && n.every(a => a.href === u) && !!document.querySelector('.acts a[href="' + u + '"]').closest('.acts').previousElementSibling.querySelector('.evq') && !document.querySelector('.acts .evq') && !!document.querySelector('.foot a[href="' + u + '"] + .evq'); })()`), '跟在说明末尾与页脚链接后面，不夹在两枚键中间；都指向本站所用的那一版');
    for (const [q, n] of [['main .evq', 'step'], ['.foot .evq', 'foot']]) for (const [wd, h] of [[1280, 900], [375, 760]]) {
      await A.cdp('Emulation.setDeviceMetricsOverride', { width: wd, height: h, deviceScaleFactor: 1, mobile: wd < 500 }); await A.ev(`document.querySelector(${J(q)}).scrollIntoView({ block: 'center' })`); await A.ev(`new Promise(r => setTimeout(r, 200))`); await A.click(q);
      ok(await A.ev(`(() => { const p = document.querySelector('.evpop'), r = p.getBoundingClientRect(); return p.innerText.includes(${J(w)}) && r.left >= 8 && r.right <= innerWidth - 8 && r.top >= 8 && r.bottom <= innerHeight; })()`), `${l || '/zh'} ${n} ${wd} 说明整块在屏幕里`);
      const png = await A.cdp('Page.captureScreenshot', { format: 'png' }); if (arg('--shots')) writeFileSync(`${arg('--shots')}/evq${l.replace('/', '-')}-${n}-${wd}.png`, Buffer.from(png.result.data, 'base64'));
      await A.ev(`dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }))`); ok(await A.ev(`!document.querySelector('.evpop')`), '按 Esc 收起');
    }
  }
  await A.go('/');
  step('没登录的人也能查：给出买家地址，出两张卡，点「是这张」再说情况');
  await A.click('.hpkey'); await A.click('#hp-ai'); await A.has('.hppanel', '我的订单到哪一步了？'); await A.ev(`[...document.querySelectorAll('.hpeg .chip')].at(-1).click()`); await A.has('.hppanel .log', '请给出订单地址');
  await say('.hppanel', '买家地址 ' + BUYER); await A.has('.hppanel .log', '是下面哪一张？'); await A.until('两张卡', `document.querySelectorAll('.hppanel .hpord').length === 2`); await A.has('.hpords', '白瓷杯'); await A.has('.hpords', '紫砂壶'); await A.has('.hpords', '已开案 · 等待交付'); await A.has('.hpords', '都不是');
  await A.shot('ask1-cards'); await A.shot('ask1-cards', 375, 760);
  ok(!J(asked.at(-1).messages.slice(1)).includes(SELLER), '模型没有拿到对方的地址'); const n = asked.length;
  await A.ev(`document.querySelector('[data-order="${one}"] .btn').click()`); await A.has('.hppanel .log', '这张订单已开案，等待卖家交付'); ok(asked.length === n + 2 && asked.at(-1).messages.some(m => m.content === '是这张订单：' + one), '点的那一张的地址写进问句'); ok(await A.ev(`!document.querySelector('.hpords button')`), '选过以后，卡片上不再有按键');
  ok(await A.ev(`[...document.querySelectorAll('.hppanel .msg.mine')].at(-1).innerText === '是这张：白瓷杯' && !/0x[0-9a-f]{12}/.test(document.querySelector('.hppanel .log').innerText)`), '对话里写商品名，不露长编号'); await A.until('答的那一张出整张卡，带进度', `!!document.querySelector('.hpords:last-of-type .btrack .cur')`); await A.shot('ask1-one'); await A.shot('ask1-one', 375, 760);
  await say('.hppanel', '还有 0x' + '7'.repeat(40)); await A.has('.hppanel .log', '没有查到这张订单'); ok(await A.ev(`document.querySelectorAll('.hppanel .hpord').length === 3`), '查不到就没有卡片');

  step('问 AI 转到「消息」页，对话接着；不用登录');
  await A.set({ '.hppanel .composer textarea': '写了一半' }); await A.click('#hp-wide'); await A.until('到了消息页', `location.pathname === '/messages.html' && !!document.querySelector('.cpane .composer')`); await A.has('.cpane .log', '这张订单已开案'); ok(await A.ev(`document.querySelector('.cpane textarea').value === '写了一半' && document.querySelectorAll('.cpane .hpord').length === 3 && !document.querySelector('.hpkey')`), '写了一半的话、卡片都带过来了'); await A.has('.clist', '问 AI'); await A.shot('ask2-wide'); await A.shot('ask2-wide', 375, 760);
  await say('.cpane', '订单 ' + two); await A.until('大屏上也出卡片，编号写明的不再问', `document.querySelectorAll('.cpane .hpord').length === 4 && !document.querySelector('.cpane .hpords button')`); await A.shot('ask3-wide-card');
  await A.go('/fees.html', `!!document.querySelector('.hpkey')`); await A.click('.hpkey'); await A.until('回到别的页，还是同一段', `document.querySelectorAll('.hppanel .hpord').length === 4`);

  step('转给客服与问客服：在「消息」页里是一段普通会话');
  const B = await tab(); await B.signUp({ nickname: '旅人' }); await B.go('/', `!!document.querySelector('.hpkey')`); await B.click('.hpkey'); await B.click('#hp-man'); await B.until('输入框', `!!document.querySelector('.hppanel .composer textarea')`); await B.set({ '.hppanel .composer textarea': '怎样更换收货国家？' }); await B.shot('ask4-man'); await B.click('#hp-wide');
  await B.until('客服会话打开', `location.pathname === '/messages.html' && (document.querySelector('.cpane .composer textarea') || {}).value === '怎样更换收货国家？'`); await B.has('.clist .on', '客服'); await B.press('.cpane .composer .btn', '发送'); await B.has('.cpane .log', '怎样更换收货国家？'); await B.shot('ask5-man-wide'); await B.shot('ask5-man-wide', 375, 760);
  await B.go('/messages.html#ai', `!!document.querySelector('.cpane .hpeg')`); await B.has('.clist .on', '问 AI'); await B.set({ '.cpane .composer textarea': '怎样付款' }); await B.click('.cpane .composer .btn'); await B.has('.cpane .log', '请给出订单地址'); await B.click('#hp-over'); await B.until('转到客服会话', `/^#c=/.test(location.hash) && ((document.querySelector('.cpane .composer textarea') || {}).value || '').includes('以下是我与 AI 的对话')`);
  /* 登录后卡片先画一版，自己的记录晚一秒才到，卡片变高：仍停在底部，不被输入区挡住；往上翻过的不拉回来 */
  await B.cdp('Emulation.setDeviceMetricsOverride', { width: 392, height: 700, deviceScaleFactor: 1, mobile: true }); await B.go('/messages.html#ai', `!!document.querySelector('.cpane .composer textarea')`);
  await B.ev(`(() => { const f = window.fetch, late = r => new Promise(k => setTimeout(() => k(r), 1000)); window.fetch = (u, o) => String(u).endsWith('/buying') ? late(new Response(JSON.stringify({ now: '', parcels: [], orders: [{ order: ${J(two)}, chain: 8453, role: 'buyer', kind: 'own', status: 'opened', steps: [{ step: 'shipped', at: new Date().toISOString(), number: 'SF100200300', note: '顺丰' }] }] }))) : f(u, o); })()`);
  await B.set({ '.cpane .composer textarea': '订单 ' + two }); await B.click('.cpane .composer .btn'); await B.until('卡片先出来', `!!document.querySelector('.cpane .hpord')`); const h1 = await B.ev(`document.querySelector('.cpane .hpord').offsetHeight`); await B.until('补上运单', `document.querySelector('.cpane .hpord').innerText.includes('SF100200300')`); await B.ev(`new Promise(r => setTimeout(r, 200))`);
  ok(await B.ev(`(() => { const l = document.querySelector('.cpane .log'); return document.querySelector('.cpane .hpord').offsetHeight > ${h1} && l.scrollHeight - l.scrollTop - l.clientHeight < 2; })()`), '卡片变高后仍停在底部');
  for (const l of ['en', 'ar']) { await A.go(`/${l}/messages.html#ai`, `!!document.querySelector('.cpane .hpord')`); await A.shot('ask6-' + l, 375, 760); await A.shot('ask6-' + l); }
  for (const t of [A, B]) ok(!t.errs.length, '页面没有报错 ' + (t.errs[0] || '')); ok(!rough.length, '版面没有毛边 ' + rough.join('；'));
  console.log('问 AI 全检通过'); code = 0;
} catch (e) { console.error(e.message); } finally { kill(); env.stop(); process.exit(code); }
