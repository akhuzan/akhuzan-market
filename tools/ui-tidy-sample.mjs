// 有商品的样张站上查版面毛边（ui-tidy.mjs 的演示环境里没有商品）：node tools/ui-tidy-sample.mjs <样张站网址> <语言,…> <宽,…> [只查哪一页]
import { spawn } from 'node:child_process'; import { mkdtempSync, readFileSync } from 'node:fs'; import { tmpdir } from 'node:os'; import { join } from 'node:path';
const LS = process.argv[3].split(','), WS = process.argv[4].split(',').map(Number), src = readFileSync(new URL('./ui-tidy.js', import.meta.url), 'utf8');
const sleep = ms => new Promise(r => setTimeout(r, ms)), port = 9700 + Math.floor(Math.random() * 90), H = process.argv[2];
const cat = await (await fetch(H + '/data/catalog.json')).json(), its = cat.items, by = n => its.find(i => i.id.endsWith('sample-' + n)); const ag = (await (await fetch(H + '/data/agents.json')).json()).agents[0];
const P = [['item', '/item.html?id=' + by('i18').id], ['item3', '/item.html?id=' + by('i13').id], ['item12', '/item.html?id=' + by('i12').id], ['itemsrc', '/item.html?id=' + by('i01').id], ['shop', '/shop.html?s=' + by('i18').seller], ['agent', '/agent.html?a=' + (ag.account || ag.address)], ['list', '/list.html'], ['home', '/']];
const ch = spawn('/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', ['--headless=new', `--remote-debugging-port=${port}`, `--user-data-dir=${mkdtempSync(join(tmpdir(), 'sw-'))}`, '--no-first-run', '--hide-scrollbars', 'about:blank'], { stdio: 'ignore' });
for (let i = 0; i < 200; i++) { try { await fetch(`http://127.0.0.1:${port}/json/version`); break; } catch (e) { await sleep(100); } }
const only = process.argv[5]; const jobs = LS.flatMap(l => WS.flatMap(w => P.filter(p => !only || p[0] === only).map(p => [l, w, ...p]))), seen = new Map();
await Promise.all([...Array(10)].map(async () => {
  const t = await (await fetch(`http://127.0.0.1:${port}/json/new?about:blank`, { method: 'PUT' })).json(), ws = new WebSocket(t.webSocketDebuggerUrl); await new Promise(r => ws.onopen = r);
  let id = 0; const m = new Map(); ws.onmessage = e => { const d = JSON.parse(e.data); if (m.has(d.id)) { m.get(d.id)(d.result); m.delete(d.id); } };
  const c = (method, params = {}) => new Promise(r => { m.set(++id, r); ws.send(JSON.stringify({ id, method, params })); });
  await c('Page.enable');
  for (let j; (j = jobs.shift());) {
    const [l, w, n, path] = j; await c('Emulation.setDeviceMetricsOverride', { width: w, height: 800, deviceScaleFactor: 2, mobile: w < 700 });
    await c('Emulation.setUserAgentOverride', { userAgent: 'Mozilla/5.0 (Linux; Android 13; Pixel 6) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0 Mobile Safari/537.36' });
    await c('Page.navigate', { url: H + (l === 'zh' ? '' : '/' + l) + path }); for (let i = 0; i < 80; i++) { await sleep(100); const r = await c('Runtime.evaluate', { expression: "location.href!=='about:blank'&&document.documentElement.classList.contains('ready')&&!document.querySelector('main .sk')", returnByValue: true }); if (r.result && r.result.value) break; } await sleep(500);
    for (const at of ['top', 'end']) { await c('Runtime.evaluate', { expression: at === 'end' ? 'scrollTo(0,document.body.scrollHeight)' : 'scrollTo(0,0)' }); await sleep(350);
      const r = await c('Runtime.evaluate', { expression: src, returnByValue: true, awaitPromise: true }); const v = r.result && r.result.value;
      const list = Array.isArray(v) ? v : typeof v === 'string' ? v.split('\n').filter(Boolean) : [String(r.exceptionDetails && r.exceptionDetails.text || JSON.stringify(v))];
      for (const x of list) { const k = `${n} ${w}: ${x}`; if (!seen.has(k)) seen.set(k, new Set()); seen.get(k).add(l); } }
  }
}));
for (const [k, l] of [...seen].sort()) console.log(k.slice(0, 210), '｜', [...l].join(','));
console.log(seen.size, '处'); ch.kill(); process.exit(seen.size ? 1 : 0);
