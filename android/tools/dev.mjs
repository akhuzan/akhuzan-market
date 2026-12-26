#!/usr/bin/env node
// 调应用用的本机环境：把 build-site.mjs 做好的页面与演示服务器并在一个地址上。
//   node tools/dev.mjs --site <做好的页面目录> --api http://127.0.0.1:8790 [--port 8791] [--rpc http://127.0.0.1:8792] [--tls <证书> <钥>]
//   浏览器里直接打开就是应用的样子（外壳的能力由 site/pre.js 的替身顶着）；带 --tls 时给模拟器用，地址写成正式站的。
import { createServer as http, request } from 'node:http'; import { createServer as https } from 'node:https'; import { readFileSync, existsSync, statSync } from 'node:fs'; import { join, extname } from 'node:path';
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; }, site = arg('--site'), api = new URL(arg('--api')), rpc = arg('--rpc') && new URL(arg('--rpc')), tls = process.argv.indexOf('--tls');
const MIME = { '.html': 'text/html; charset=utf-8', '.js': 'text/javascript; charset=utf-8', '.css': 'text/css; charset=utf-8', '.json': 'application/json', '.svg': 'image/svg+xml', '.png': 'image/png', '.woff2': 'font/woff2' };
const pass = (to, req, res, path) => { const r = request({ host: to.hostname, port: to.port, method: req.method, path, headers: { ...req.headers, host: to.host } }, x => { res.writeHead(x.statusCode, x.headers); x.pipe(res); }); r.on('error', () => { res.writeHead(502); res.end(); }); req.pipe(r); };
/* 电脑上看应用的样机：中间一台手机，底栏照外壳的样子；左右滑入与手势只有真机上有。?as=buyer|agent 用演示账号登录 */
const PHONE = `<!doctype html><html lang="zh-CN"><meta charset="utf-8"><title>圣山市场 · 手机样机</title><style>
body{margin:0;min-height:100vh;display:grid;place-items:center;background:#e9eeeb;font:14px/1.5 -apple-system,"PingFang SC",sans-serif}
.ph{width:392px;height:830px;border:10px solid #1c1f1e;border-radius:46px;overflow:hidden;background:#fff;display:flex;flex-direction:column;box-shadow:0 30px 70px rgba(20,40,32,.22)}
.fr{flex:1;position:relative}iframe{position:absolute;inset:0;border:0;width:100%;height:100%;opacity:0;pointer-events:none;transition:opacity .16s}iframe.on{opacity:1;pointer-events:auto}
nav{display:grid;grid-template-columns:repeat(5,1fr);height:62px;border-top:1px solid #ebeeed}nav[hidden]{display:none}
nav button{border:0;background:none;font:inherit;font-size:11px;color:#8f969a;cursor:pointer;display:grid;justify-items:center;align-content:center;gap:3px}nav button.on{color:#2c6a53;font-weight:600}
svg{width:24px;height:24px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round}</style><div class="ph"><div class="fr"></div><nav></nav></div><script>
const I={home:'M4 10.5 12 4l8 6.5V20H4z',link:'M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1',chat:'M4.5 5.5h15v11h-8.2L7 20v-3.5H4.5z',orders:'M5.5 3.5h13v17l-2.6-1.6-2.3 1.6-2.1-1.6-2.1 1.6-2.3-1.6-2.6 1.6zM9 8.5h6M9 12.5h6',me:'M12 4.7a3.8 3.8 0 1 0 0 7.6a3.8 3.8 0 1 0 0-7.6zM4.8 20.2a7.2 7.2 0 0 1 14.4 0',grid:'M5 4h5v7H4V5zM14 4h6v7h-6zM4 13h7v7H4zM14 13h6v7h-6z',shop:'M4 9.5 5.5 4.5h13L20 9.5M4 9.5a2.7 2.7 0 0 0 5.3 0 2.7 2.7 0 0 0 5.4 0 2.7 2.7 0 0 0 5.3 0M5.5 12v7.5h13V12'};
const B=[['index','home','首页'],['agents','link','代购'],['messages','chat','消息'],['orders','orders','订单'],['me','me','我的']],S=[['seller','grid','商品'],['seller-agent','link','代购'],['seller-messages','chat','消息'],['seller-orders','orders','订单'],['seller-shop','shop','店铺']];
const R=[['buyer','买东西',B,'index'],['seller','卖东西',S,'seller'],['promote','推广',[['promote','link','推广'],['me','me','我的']],'promote']];
const q=x=>document.querySelector(x),n=q('nav'),fr={};let role='buyer',was='';
const fit=()=>{q('.ph').style.zoom=Math.min(1,(innerHeight-24)/850)};fit();addEventListener('resize',fit);
const frame=(r,u)=>{let f=fr[r];if(!f){f=fr[r]=document.createElement('iframe');f.dataset.role=r;q('.fr').append(f);f.src=u||'/'+R.find(x=>x[0]===r)[3]+'.html'}else if(u)f.src=u;return f};
const turn=(r,u)=>{role=r;frame(r,u);for(const k in fr)fr[k].classList.toggle('on',k===r);was='';paint()};
window.turn=turn;
function paint(){let l;try{l=fr[role].contentWindow.location}catch(e){return}if(l.href==='about:blank')return;const k=l.pathname+l.search+l.hash;if(k===was)return;was=k;const m=/^\\/((?:en|es|ar|fr|id)\\/)?([a-z-]*?)(?:\\.html)?$/.exec(l.pathname)||[],p=m[2]||'index',own=R.find(x=>x[0]===role),to=own[2].some(x=>x[0]===p)?own:R.find(x=>x[2].some(y=>y[0]===p));
if(to&&to!==own&&!l.search&&!l.hash){fr[role].contentWindow.history.back();return turn(to[0],'/'+(m[1]||'')+p+'.html')}
const T=own[2],at=T.findIndex(x=>x[0]===p),tab=at>=0&&!l.hash&&(!l.search||p==='agents');n.hidden=!tab;n.style.gridTemplateColumns='repeat('+T.length+',1fr)';
n.replaceChildren(...T.map((x,i)=>{const b=document.createElement('button');b.className=i===at?'on':'';b.innerHTML='<svg viewBox="0 0 24 24"><path d="'+I[x[1]]+'"/></svg>'+x[2];b.onclick=()=>{fr[role].contentWindow.location.href='/'+(m[1]||'')+x[0]+'.html'};return b}))}
(async()=>{const as=new URLSearchParams(location.search).get('as');if(as){const w=await(await fetch('/__who')).json();localStorage.setItem('am.session',JSON.stringify(w[as].token));localStorage.setItem('am.buyers',JSON.stringify(['0x'+'b2'.repeat(20)]));turn(as==='agent'?'seller':'buyer');setTimeout(()=>R.forEach(x=>frame(x[0])),1500)}else turn('buyer','/hello.html');setInterval(paint,120)})();
</script>`;
const serve = (req, res) => {
  const u = new URL(req.url, 'http://x'), p = decodeURIComponent(u.pathname);
  if (p === '/__phone') { res.writeHead(200, { 'content-type': MIME['.html'] }); return res.end(PHONE); }
  if (p === '/__who' && arg('--who')) return pass(new URL(arg('--who')), req, res, '/');
  if (p.startsWith('/__rpc') && rpc) return pass(rpc, req, res, '/');
  if (/^\/(api|data|img)\//.test(p) || !site) return pass(api, req, res, req.url);
  let f = join(site, p.endsWith('/') ? p + 'index.html' : p); if (!f.startsWith(site) || !existsSync(f) || !statSync(f).isFile()) return pass(api, req, res, req.url);
  res.writeHead(200, { 'content-type': MIME[extname(f)] || 'text/plain; charset=utf-8', 'cache-control': 'no-store' }); res.end(readFileSync(f));
};
(tls > 0 ? https({ cert: readFileSync(process.argv[tls + 1]), key: readFileSync(process.argv[tls + 2]) }, serve) : http(serve)).listen(+arg('--port', 8791), '127.0.0.1');
