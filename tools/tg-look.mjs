/* Telegram 机器人的样子：起一台样张服务器，配一个假的 Telegram 与假模型，把机器人发出的消息画成手机里的聊天，按语言各截一张长图。
   用法：node tools/tg-look.mjs --bin <程序> --data <样张数据目录> --shots <目录> [--lang zh,en] */
import { createServer } from 'node:http';
import { spawn } from 'node:child_process';
import { cpSync, mkdtempSync, readFileSync, writeFileSync, mkdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { browser, ok } from './ui-tab.mjs';
import { start, SELLER } from './buying-env.mjs';
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; }, J = JSON.stringify, sleep = ms => new Promise(r => setTimeout(r, ms));
const body = q => new Promise(r => { let b = ''; q.on('data', d => { b += d; }); q.on('end', () => r(b ? JSON.parse(b) : {})); });
const listen = f => new Promise(r => { const s = createServer(f).listen(0, '127.0.0.1', () => r('http://127.0.0.1:' + s.address().port)); });
/* 两台服务器各用一个机器人：样张的看目录，假链的看 AI 与我的订单 */
const Q0 = () => ({ updates: [], said: [] }), bots = { 1: Q0(), 2: Q0() }; let n = 0, at = bots[1];
const tg = await listen(async (q, r) => { const b = await body(q), m = q.url.split('/').pop(), end = v => r.end(J({ ok: true, result: v })); const me = bots[/bot(\d)/.exec(q.url)[1]]; if (m === 'getUpdates') { if (!me.updates.length) await sleep(40); return end(me.updates.splice(0)); } if (/^(send(Message|Photo)|edit)/.test(m)) me.said.push(b); end({}); });
/* 假模型：`工具名 {…}` 就用那样工具，否则照念 SAY */
const SAY = { zh: '先在 Eravon 里充值 USDC，再点「在 Eravon 中付款」。卖家开案后，货款由这张订单的合约保管，你确认收货后才付给卖家。', en: 'Yes. Add USDC in Eravon first, then press “Pay in Eravon”. Once the seller opens the case, the order’s own contract holds the payment until you confirm receipt.', es: 'Sí. Primero añade USDC en Eravon y luego pulsa «Pagar en Eravon». El contrato del pedido guarda el pago hasta que confirmes la recepción.', ar: 'نعم. أضف USDC في Eravon أولًا، ثم اضغط «ادفع في Eravon». يحتفظ عقد الطلب بالمبلغ حتى تؤكد الاستلام.', fr: 'Oui. Ajoutez d’abord des USDC dans Eravon, puis appuyez sur « Payer dans Eravon ». Le contrat de la commande garde le paiement jusqu’à votre confirmation.', id: 'Bisa. Isi USDC di Eravon dulu, lalu tekan “Bayar di Eravon”. Kontrak pesanan menahan pembayaran sampai Anda mengonfirmasi penerimaan.' };
let L = 'zh';
const model = await listen(async (q, r) => { const v = await body(q), last = v.messages.at(-1).content, ev = o => r.write('data: ' + J(o) + '\n\n'), t = typeof last === 'string' && /^([a-z_]+) (\{.*\})$/.exec(last);
  ev({ type: 'message_start', message: { usage: { input_tokens: 9 } } });
  if (t) { ev({ type: 'content_block_start', content_block: { type: 'tool_use', id: 't1', name: t[1], input: {} } }); ev({ type: 'content_block_delta', delta: { type: 'input_json_delta', partial_json: t[2] } }); }
  else { ev({ type: 'content_block_start', content_block: { type: 'text', text: '' } }); ev({ type: 'content_block_delta', delta: { type: 'text_delta', text: Array.isArray(last) ? { zh: '查到了，在下面。', en: 'Here it is, below.', es: 'Aquí está, abajo.', ar: 'ها هو أدناه.', fr: 'Le voici, ci-dessous.', id: 'Ini dia, di bawah.' }[L] : SAY[L] } }); }
  ev({ type: 'content_block_stop' }); ev({ type: 'message_delta', delta: { stop_reason: t ? 'tool_use' : 'end_turn' }, usage: { output_tokens: 9 } }); ev({ type: 'message_stop' }); r.end(); });
const dir = mkdtempSync(join(tmpdir(), 'tg-')), port = 21000 + process.pid % 20000, site = 'http://localhost:' + port;
cpSync(arg('--data'), join(dir, 'data'), { recursive: true });
const bot = k => `[notify]\ncontact = "mailto:ops@example.org"\n[telegram]\nbot = "look_bot"\ntoken = "${k}23456:${'A'.repeat(35)}"\napi = "${tg}"\n`;
writeFileSync(join(dir, 'c.toml'), `listen = "127.0.0.1:${port}"\ndata_dir = "${join(dir, 'data')}"\nweb_dir = "${resolve('web')}"\nsite_origin = "${site}"\nsecret = "${'ab'.repeat(32)}"\nsample = true\n` + bot(1));
const srv = spawn(arg('--bin'), ['--config', join(dir, 'c.toml'), 'run'], { stdio: ['ignore', 'inherit', 'inherit'] });
const shots = arg('--shots'); mkdirSync(shots, { recursive: true });
const env = await start({ port: port + 1, bin: arg('--bin'), extra: `[ai]\nkey = "sk-test"\nper_day = 500\napi = "${model}"\n` + bot(2) });
const { tab, kill } = browser(env.site, shots); let code = 1;
const esc = s => s.replace(/&/g, '&amp;').replace(/</g, '&lt;');
/* 一条消息：图、字、键。同 Telegram 一样，每段按自己第一个字的方向排 */
const draw = x => x.me ? `<div class="r me"><div class="b"><p dir="auto">${esc(x.me)}</p></div></div>` : `<div class="r"><div class="b">${x.photo ? `<img src="${x.photo}">` : ''}${(x.caption || x.text).split('\n').map(l => `<p dir="auto">${l || '&nbsp;'}</p>`).join('')}</div>${(x.reply_markup?.inline_keyboard || []).map(k => `<div class="k">${k.map(b => `<span dir="auto">${esc(b.text)}${b.url ? '<i>↗</i>' : ''}</span>`).join('')}</div>`).join('')}</div>`;
try {
  for (let i = 0; i < 80; i++) { if (await fetch(site + '/api/health').then(r => r.ok, () => false)) break; await sleep(200); }
  const orders = JSON.parse(readFileSync(join(dir, 'data/sample/orders.json'))), list = orders.orders || orders;
  const pick = s => (list.find(o => o.status === s && !o.hidden) || {}).order, A = await tab(), S = await tab(); await A.cdp('Page.setBypassCSP', { enabled: true }); await A.go('/legal.html');
  const me = await S.signUp({ nickname: '山间茶舍' }); await S.api('PUT', '/me/sellers/' + SELLER);
  const one = env.chain.open(env.chain.publish({ name: '紫砂壶 原矿紫泥 容量 230 毫升', description: ['原矿紫泥。\n', '```akhuzan.market/1', 'item tea0000001', 'category home/tableware', 'account ' + (me.address || me), '```'].join('\n'), goodsRefs: '```eravon.goods-refs/1\n```', price: 88, deliveryDays: 7, confirmDays: 7, openWindowSeconds: 86400, deliveryNotes: '寄出并给运单号', tiers: [[0, '照约定交付'], [100, '未交付']].map(([pct, when]) => ({ pct, when })) }));
  await S.until('订单读到了', `fetch('/api/orders?seller=${SELLER}').then(r => r.json()).then(j => j.orders.length === 1)`, 30);
  const Q = { zh: ['德国', '茶'], en: ['Germany', 'tea'], es: ['Alemania', 'tea'], ar: ['ألمانيا', 'tea'], fr: ['Allemagne', 'tea'], id: ['Jerman', 'tea'] };
  for (L of arg('--lang', 'zh,en,es,ar,fr,id').split(',')) {
    const chat = 100 + n, log = []; const flush = async () => { for (let q = 0, k = at.said.length; q < 4; ) { await sleep(120); if (at.said.length === k && k) q++; else { q = at.said.length ? 0 : q; k = at.said.length; } } log.push(...at.said.splice(0)); };
    /* show 是画面上写的话，t 是真发出去的 */
    const send = async (t, show = t) => { log.push({ me: show }); at.updates.push({ update_id: ++n, message: { chat: { id: chat, type: 'private' }, from: { language_code: L }, text: t } }); await flush(); };
    const press = async d => { at.updates.push({ update_id: ++n, callback_query: { id: 'q', data: d, from: { language_code: L }, message: { message_id: 1, chat: { id: chat, type: 'private' } } } }); await flush(); };
    const page = async name => { const css = 'body{margin:0;background:#d5e2ea;font:15px/1.38 -apple-system,"PingFang SC",sans-serif;color:#111}main{width:390px;padding:12px;box-sizing:border-box;display:grid;gap:9px}.r{max-width:330px;width:fit-content;min-width:260px}.me{justify-self:end;min-width:0}.b{background:#fff;border-radius:14px;overflow:hidden;padding:8px 11px}.me .b{background:#e3f8d5}.b img{display:block;width:calc(100% + 22px);height:200px;object-fit:cover;margin:-8px -11px 7px}p{margin:0;overflow-wrap:anywhere}p b{font-weight:600}p i{color:#555}.k{display:flex;gap:4px;margin-top:4px}.k span{flex:1 1 0;min-width:0;background:#8aa5b5;color:#fff;border-radius:9px;padding:8px 6px;text-align:center;font-size:13.5px;font-weight:500;position:relative;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.k i{position:absolute;top:2px;right:5px;font-size:9px;font-style:normal}';
      await A.ev(`(async () => { document.documentElement.innerHTML = ${J('<head><style>' + css + '</style></head><body><main>' + log.map(draw).join('') + '</main></body>')}; await Promise.all([...document.images].map(i => i.decode().catch(() => { }))); return document.querySelector('main').offsetHeight; })()`);
      await A.cdp('Emulation.setDeviceMetricsOverride', { width: 390, height: 800, deviceScaleFactor: 2, mobile: false }); const h = await A.ev(`document.querySelector('main').offsetHeight`), cut = await A.ev(`[...document.querySelectorAll('.k span')].filter(e => e.scrollWidth > e.clientWidth + 1).map(e => e.textContent)`);
      ok(!cut.length, L + ' ' + name + ' 键上的字都放得下 ' + cut.join(' | '));
      const r = await A.cdp('Page.captureScreenshot', { format: 'png', captureBeyondViewport: true, clip: { x: 0, y: 0, width: 390, height: h, scale: 1 } }); writeFileSync(join(shots, `tg-${L}-${name}.png`), Buffer.from(r.result.data, 'base64')); log.length = 0; };
    const ask = { zh: '怎样付款才安全？', en: 'How do I pay safely?', es: '¿Cómo pago con seguridad?', ar: 'كيف أدفع بأمان؟', fr: 'Comment payer en sécurité ?', id: 'Bagaimana cara membayar dengan aman?' }[L];
    at = bots[1]; await send('/start'); await send(pick('delivered') || pick('opened')); await press('m:agents'); await page('1');
    await send(Q[L][0]); await press('m:search'); await send(Q[L][1]); await page('2');
    at = bots[2]; await send('/start'); await press('m:ask'); await press('ai:yes'); await send(ask); await send('find_orders ' + J({ number: one }), one); await page('3');
    await send('make_request {"link":"https://item.jd.com/100012043978.html","country":"DE"}', 'https://item.jd.com/100012043978.html → ' + Q[L][0]);
    const link = await S.ev(`fetch('/api/me/telegram', { method: 'POST', headers: { 'content-type': 'application/json', authorization: 'Bearer ' + JSON.parse(localStorage.getItem('am.session')) }, body: ${J(J({ lang: L }))} }).then(r => r.json()).then(j => j.link)`); await send('/start ' + link.split('start=')[1]); await press('m:my'); await press('m:set'); await press('n:due'); await press('del:ask'); await page('4');
  }
  code = 0;
} catch (e) { console.error(e); } finally { kill(); srv.kill(); env.stop(); process.exit(code); }
