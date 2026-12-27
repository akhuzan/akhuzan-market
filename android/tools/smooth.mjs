#!/usr/bin/env node
// 切换顺不顺：在手机样机里把各种切换逐个做一遍，逐帧录下来，找三样毛病：
//   露白（中间有几帧内容没了又回来）、重画（动画停了以后又大面积变一次）、跳（动起来之前先换成了别的一屏）。
//   node tools/smooth.mjs [--phone http://localhost:8781/__phone] [--as buyer|agent|sample] [--only 名字] [--save <目录>] [--slow 处理器放慢几倍] [--part 1/3]
import { browser } from '../../tools/ui-tab.mjs'; import { tmpdir } from 'node:os'; import { mkdirSync, writeFileSync } from 'node:fs'; import { join } from 'node:path';
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; }, phone = arg('--phone', 'http://localhost:8781/__phone'), as = arg('--as', 'buyer'), only = arg('--only'), save = arg('--save'), sleep = ms => new Promise(r => setTimeout(r, ms));
const { tab, kill } = browser(new URL(phone).origin, tmpdir()), port = 9000 + process.pid % 900; if (save) mkdirSync(save, { recursive: true });
const t = await tab(), eye = await tab(); await t.cdp('Emulation.setDeviceMetricsOverride', { width: 412, height: 874, deviceScaleFactor: 1, mobile: false }); await t.cdp('Page.navigate', { url: as === 'sample' ? phone : `${phone}?as=${as}` }); await sleep(8000); if (as === 'sample') { await t.ev(`PHONE.met(null, 'buyer'), 1`); await sleep(3000); } if (arg('--slow')) await t.cdp('Emulation.setCPUThrottlingRate', { rate: +arg('--slow') });
/* 另接一条线专收画面 */
const target = (await (await fetch(`http://127.0.0.1:${port}/json/list`)).json()).find(x => x.url.startsWith(phone)), ws = new WebSocket(target.webSocketDebuggerUrl); await new Promise(r => { ws.onopen = r; }); let n = 0, shots = []; const say = (method, params = {}) => ws.send(JSON.stringify({ id: ++n, method, params }));
ws.onmessage = m => { const d = JSON.parse(m.data); if (d.method === 'Page.screencastFrame') { shots.push({ at: d.params.metadata.timestamp * 1000, data: d.params.data }); say('Page.screencastFrameAck', { sessionId: d.params.sessionId }); } };
/* 看画面：缩到四分之一，数每一帧里有内容的点，和它与前一帧差多少 */
await eye.ev(`window.look = async l => { const c = new OffscreenCanvas(103, 218), x = c.getContext('2d', { willReadFrequently: true }), all = []; for (const s of l) { const b = await createImageBitmap(await (await fetch('data:image/png;base64,' + s)).blob()); x.drawImage(b, 0, 0, 103, 218); all.push(x.getImageData(6, 22, 91, 176).data); } const N = 91 * 176, last = all.at(-1), d = (a, b) => { let k = 0; for (let i = 0; i < a.length; i += 4) if (Math.abs(a[i] - b[i]) + Math.abs(a[i + 1] - b[i + 1]) + Math.abs(a[i + 2] - b[i + 2]) > 36) k++; return k / N * 100; }, ink = a => { let k = 0; for (let i = 0; i < a.length; i += 4) if (a[i] + a[i + 1] + a[i + 2] < 752) k++; return k / N * 100; }; return all.map((a, i) => ({ ink: +ink(a).toFixed(1), diff: +(i ? d(a, all[i - 1]) : 0).toFixed(1), end: +d(a, last).toFixed(1) })); }, 1`);
const top = `(() => { const s = [...document.querySelectorAll('iframe.on')].filter(f => f.className.includes('sub')).at(-1); return s || shown; })()`;
let bad = 0;
const TWO = /点最新|点推荐|点小类|换大类|贴链接|关推广条|关流程卡/; /* 这几样本来就是两段：旧的先淡下去，新的再进来 */
async function step(name, act, ms = 1500) {
  if (only && !name.includes(only)) { try { await t.ev(act); } catch (e) { } return sleep(900); }
  await sleep(500); shots = []; say('Page.startScreencast', { format: 'png', everyNthFrame: 1 }); await sleep(250); const from = shots.length; const t0 = Date.now();
  try { await t.ev(`(() => { ${/^\w+\(|^PHONE/.test(act) ? '' : ''}return ${act}; })(), 1`); } catch (e) { console.log(`? ${name}：${String(e.message).slice(0, 160)}`); say('Page.stopScreencast'); bad++; return; }
  await sleep(ms); say('Page.stopScreencast'); await sleep(120); const l = shots.slice(Math.max(0, from - 1)), v = await eye.ev(`look(${JSON.stringify(l.map(s => s.data))})`); if (!v.length) return console.log(`? ${name}：没有画面`);
  const time = l.map(s => Math.round(s.at - t0)), low = Math.min(v[0].ink, v.at(-1).ink), white = v.map((f, i) => i && i < v.length - 1 && f.ink < low * .45 ? time[i] : null).filter(x => x != null);
  /* 变动连成一段的算一次；头一段是切换本身，之后再有大变动的是重画 */
  const runs = []; v.forEach((f, i) => { if (f.diff < 1.2) return; const r = runs.at(-1); if (r && time[i] - r.to < 110) { r.to = time[i]; r.max = Math.max(r.max, f.diff); } else runs.push({ from: time[i], to: time[i], max: f.diff }); });
  const still = runs.length ? Math.max(runs.at(-1).to + 60, runs[0].from + 330) : 0, late = v.map((f, i) => i && time[i] > still && f.diff >= .25 ? `${time[i]}(${f.diff}%)` : '').filter(Boolean);
  const gaps = time.map((x, i) => i && v[i].diff > 1.2 && v[i - 1].diff > 1.2 ? x - time[i - 1] : 0), slow = Math.max(0, ...gaps), wrong = white.length || runs.length > (TWO.test(name) ? 2 : 1) || late.length && !TWO.test(name); if (wrong) bad++;
  console.log(`${wrong ? '✗' : '✓'} ${name}：${runs.map(r => `${r.from}–${r.to}(${r.max}%)`).join('  ') || '没有变化'}${white.length ? `  露白 ${white[0]}–${white.at(-1)}，${white.length} 帧` : ''}${late.length ? '  停下后还动 ' + late.slice(0, 4).join(' ') : ''}  最慢一帧 ${slow}`);
  if (save) l.forEach((s, i) => { if (v[i].diff > .3 || !i) writeFileSync(join(save, `${name.replace(/[^\w\u4e00-\u9fff]+/g, '_')}-${String(time[i]).padStart(4, '0')}.png`), Buffer.from(s.data, 'base64')); });
}
const nav = i => `nav.children[${i}].click()`, click = q => `(() => { const w = ${top}.contentWindow, a = [...w.document.querySelectorAll(${JSON.stringify(q)})].find(x => x.checkVisibility()); if (!a) throw new Error('没有 ' + ${JSON.stringify(q)}); a.click(); })()`, back = `${top}.contentWindow.AMApp.on('back')`;
const land = `PHONE.open(stack.at(-1), location.origin + '/orders.html')`, paste = `(() => { const w = shown.contentWindow, i = w.document.querySelector('.paste input'); i.value = 'https://item.jd.com/100038004359.html'; i.dispatchEvent(new w.Event('input', { bubbles: true })); i.form.requestSubmit(); })()`;
/* 各组自成一段，可以分开同时量 */
const SETS = { buyer: [
  [['底栏 代购到商品', nav(1)], ['底栏 商品到消息', nav(2)], ['底栏 消息到订单', nav(3)], ['底栏 订单到我的', nav(4)], ['底栏 我的到代购', nav(0)], ['连点两格', `(${nav(3)}, setTimeout(() => ${nav(1)}, 60))`], ['底栏到订单', nav(3)],
   ['订单到包裹', click('.optabs a[href*="parcels"]')], ['包裹到订单', click('.optabs a[href*="orders"]')], ['再到包裹', click('.optabs a[href*="parcels"]')], ['再回订单', click('.optabs a[href*="orders"]')], ['订单筛选', click('.subnav.static a:nth-child(3),.subnav.static button:nth-child(3)')], ['订单点代购名', click('.ocard a[href*="agent.html"]')], ['从里页回到订单', land], ['展开详情', click('.ocard .oacts button, .ocard button')]],
  [['没有链接', click('.nolink')], ['请求返回', back], ['点代购卡片', click('.ags .ag, .ags .agcard')], ['收起', back], ['选国家', click('#ag-to')], ['收起国家', back], ['点一个国家', click('.agask .ptile')], ['关推广条', click('#promonote .shutx')], ['关流程卡', click('#howsec .shutx')], ['贴链接找代购', paste], ['底栏到商品', nav(1)], ['点搜索框', click('#g-search')], ['搜推荐词', click('.hits .chip')], ['请代购代买', click('#ask-agent')], ['退回搜索', back], ['搜索返回', back], ['点分类', click('.cats .cat')], ['分类返回', back], ['找代购', click('.empty a[href="agents.html"]')]],
  [['底栏到消息', nav(2)], ['点开会话', click('.clist .crow2[href^="#c="]')], ['会话返回', back], ['点开问 AI', click('#row-ai')], ['AI 返回', back], ['客服小窗', (nav(0), `(${nav(0)}, 1)`)], ['点圆键', click('.hpkey')], ['收小窗', back], ['底栏到我的', nav(4)], ['我的到账户', click('a[href="#account"]')], ['账户返回', back], ['我的到通知', click('a[href="#notify"]')], ['通知返回', back], ['我的到规则', click('a[href="#rules"]')], ['规则返回', back], ['我的到客服', click('a[href="support.html"]')], ['客服返回', back]],
  [['切到卖家', `PHONE.role(null, 'seller')`], ['卖家切到推广', `PHONE.role(null, 'promote')`], ['推广切回买家', `PHONE.role(null, 'buyer')`], ['点帮助推广', click('#promonote a')], ['推广返回', back], ['整页重读', `shown.contentWindow.AMApp.again()`], ['网站自己重读', `shown.contentWindow.location.reload()`], ['别处改了东西', `PHONE.changed(null)`, 2600], ['换成英文', `PHONE.language(null, 'en')`, 2600], ['换回中文', `PHONE.language(null, 'zh')`, 2600], ['换完就点底栏', nav(3)], ['买家点上架', `PHONE.open(shown, location.origin + '/sell.html')`], ['上架退回', back]],
], agent: [
  [['底栏 商品到代购', nav(1)], ['底栏 代购到消息', nav(2)], ['底栏 消息到订单', nav(3)], ['底栏 订单到店铺', nav(4)], ['底栏 店铺到商品', nav(0)], ['上架商品', click('a[href*="sell.html"]')], ['下一步', click('.wfoot .btn.primary')], ['上架返回', back]],
  [['底栏到订单', nav(3)], ['订单到包裹', click('.optabs a[href*="parcels"]')], ['包裹到订单', click('.optabs a[href*="orders"]')], ['更新进度', click('[data-upd]')], ['收起进度', back], ['底栏到消息', nav(2)], ['点开会话', click('.clist .crow2[href^="#c="]')], ['会话返回', back], ['底栏到代购', nav(1)], ['展开声明', click('.fh')], ['去报价', click('.reqs .btn.primary, [data-quote], .btn.sm.primary')], ['报价返回', back]],
], sample: [
  [['底栏到商品', nav(1)], ['点开商品', click('#feed .card')], ['商品返回', back], ['点最新', click('.ftabs button:nth-child(2)')], ['点推荐', click('.ftabs button:nth-child(1)')], ['点分类', click('.cats .cat')], ['点小类', click('.chips .chip:nth-child(2)')], ['点筛选', click('.fbtn')], ['分类里点商品', click('#list a[href*="item.html"]')], ['点店铺', click('a[href*="shop.html"]')], ['店铺返回', back], ['商品退回', back], ['分类返回', back], ['全部分类', click('.cats .cat.all')], ['换大类', click('#rail button:nth-child(3)')], ['全部分类返回', back]],
] };
const [part, parts] = arg('--part', '0/0').split('/').map(Number), STEPS = parts ? SETS[as][part - 1] || [] : SETS[as].flat();
for (const [name, act, ms] of STEPS) await step(name, act, ms);
if (t.errs.length) console.log('页面报错', [...new Set(t.errs)].join(' | ').slice(0, 500)); console.log(bad ? `${bad} 处不顺` : '都顺'); kill(); process.exit(bad ? 1 : 0);
