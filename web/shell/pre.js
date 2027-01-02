/* 从手机桌面打开时套在每一页上的第一段：在网站自己的脚本之前跑。找外壳的几样、留白、请求的变动上报。
   外壳是 shell.html（shell/stage.js），这一页是它里面的一屏。 */
(function () {
  'use strict';
  /* 旧一些的网页内核缺的几样 */
  const at = function (n) { n = Math.trunc(n) || 0; if (n < 0) n += this.length; return this[n]; }; for (const C of [Array, String]) if (!C.prototype.at) Object.defineProperty(C.prototype, 'at', { value: at, configurable: true, writable: true });
  if (!Array.prototype.findLast) Object.defineProperty(Array.prototype, 'findLast', { value(f) { for (let i = this.length - 1; i >= 0; i--) if (f(this[i], i, this)) return this[i]; }, configurable: true, writable: true });
  if (!Object.hasOwn) Object.hasOwn = (o, k) => Object.prototype.hasOwnProperty.call(o, k);
  const L = ['en', 'es', 'ar', 'fr', 'id'].find(l => document.documentElement.lang.startsWith(l)) || 'zh';
  let P = null; const me = (() => { try { P = parent !== self && parent.STAGE; return window.frameElement; } catch (e) { return null; } })();
  if (!P) return void location.replace(location.href); /* 不在外壳里却拿到了这一版：重新要一次 */
  const N = window.AMN = {}; for (const k of Object.keys(P.can)) N[k] = (...a) => P.can[k](me, ...a);
  /* 几屏同时开着，只有眼前这一屏算看得见 */
  Object.defineProperty(document, 'hidden', { configurable: true, get: () => !P.live(me) }); Object.defineProperty(document, 'visibilityState', { configurable: true, get: () => P.live(me) ? 'visible' : 'hidden' });
  const to = u => /^https?:/.test(u) && N.open(u), same = u => { const x = new URL(u); return x.origin === location.origin && x.pathname + x.search === location.pathname + location.search && !!x.hash; };
  /* 别的应用的链接（eravon://、钱包、tg:、mailto:）由外壳去拉起：子页面里换地址会被本站的安全规则挡成一页空白 */
  const app = u => /^[a-z][a-z0-9+.-]*:/i.test(u) && !/^(https?|blob|data|javascript|about):/i.test(u);
  addEventListener('click', e => { const a = e.target.closest && e.target.closest('a[href]'); if (!a || e.defaultPrevented || a.hasAttribute('download')) return; if (app(a.href)) { e.preventDefault(); return N.launch(a.href); } if (!/^https?:/.test(a.href) || same(a.href)) return; if (a.target === '_blank' && new URL(a.href).origin !== location.origin) return; e.preventDefault(); to(a.href); });
  addEventListener('submit', e => { const f = e.target; if (e.defaultPrevented || !f.action || f.method !== 'get') return; e.preventDefault(); const u = new URL(f.action); u.search = new URLSearchParams(new FormData(f)); to(u.href); });
  /* 脚本里换地址的（location.href = …）也交给外壳，免得这一屏自己先跳过去；整页重读不当着人的面，外壳在背后读好一份新的再换上 */
  if (window.navigation) navigation.addEventListener('navigate', e => { if (!e.cancelable) return; if (e.navigationType === 'reload') { e.preventDefault(); return N.again(Math.round(scrollY)); } if (app(e.destination.url)) { e.preventDefault(); return N.launch(e.destination.url); } if (e.hashChange || e.destination.sameDocument || e.downloadRequest != null || !/^https?:/.test(e.destination.url)) return; e.preventDefault(); to(e.destination.url); });
  const T = window.APPTEXT[L], root = document.documentElement, tab = !!N.isTab();
  root.classList.add(tab ? 'istab' : 'issub');
  /* --sab：这一屏底下让出多少；--bot：弹层底下让出多少 */
  const inset = i => { root.style.setProperty('--sat', i.top + 'px'); root.style.setProperty('--sab', i.bottom + 'px'); root.style.setProperty('--bot', i.sheet + 'px'); };
  inset(N.insets());
  /* 人动过手之后，页面对服务器做成了一件会改变状态的事：告诉外壳，别的几屏趁看不见时重读 */
  let touched = 0; addEventListener('pointerdown', () => { touched = Date.now(); }, true);
  const raw = window.fetch;
  /* 每一屏开头都要的几样，几乎不变：先用手头那一份，背后再核一遍。变了的，这一屏在背后重读好换上。
     人动过手、做过改动的不用旧的；签名与付款回来的几页不用 */
  const load = { n: 0, at: 0, open: true }, KEEP = 'am.first', STEADY = /(^|\/)api\/(config|me|me\/records|me\/originals|me\/notify)$/, once = new Set(), fresh = !/\/(signin|proven|paid|hello|judge|desk|join)\.html$/.test(location.pathname);
  const kept = () => { try { return JSON.parse(localStorage.getItem(KEEP)) || {}; } catch (e) { return {}; } }, keep = o => { try { localStorage.setItem(KEEP, JSON.stringify(o)); } catch (e) { } };
  const idle = () => !document.querySelector('.mask,.hppanel.on') && !(document.activeElement && document.activeElement.matches('input,textarea,select')) && Date.now() - touched > 1500;
  async function steady(a, u) {
    const auth = String((a[1] && a[1].headers && a[1].headers.Authorization) || '').slice(-16), k = new URL(u, location.href).pathname + ' ' + auth, had = kept()[k];
    if (once.has(k)) return null; once.add(k);
    const ask = raw.apply(window, a).then(async r => { if (!r.ok) { const o = kept(); delete o[k]; keep(o); return r; } const t = await r.clone().text(), o = kept(), was = o[k] && o[k].t; for (const x of Object.keys(o)) if (Date.now() - o[x].at > 864e5) delete o[x]; o[k] = { at: Date.now(), t }; keep(o); if (had && was !== undefined && t !== had.t) { const last = +localStorage.getItem('am.again') || 0; if (Date.now() - last > 15000 && idle()) { localStorage.setItem('am.again', String(Date.now())); N.fresh(); } } return r; });
    if (!had || Date.now() - had.at > 6 * 36e5) return ask; ask.catch(() => { }); return new Response(had.t, { status: 200, headers: { 'Content-Type': 'application/json' } });
  }
  /* 点开一段会话：网站先读列表再读这一段，一前一后；这里一开头就把两样一起读上，轮到时直接交过去 */
  const early = new Map(), conv = /messages\.html$/.test(location.pathname) && /^#(?:c=(\d+)|ai)$/.exec(location.hash); let key = ''; try { key = JSON.parse(localStorage.getItem('am.session') || '""') || ''; } catch (e) { }
  if (conv && key) for (const p of ['/api/conversations', conv[1] && '/api/conversations/' + conv[1]].filter(Boolean)) { const r = raw(p, { headers: { Authorization: 'Bearer ' + key }, cache: 'no-store' }); r.catch(() => { }); early.set(p, r); }
  /* 首批内容读齐了没有：页面据此说「画好了」。不等的几样：未读数、链上实时价、别人的会话数 */
  const ASIDE = /(^|\/)api\/(unread|chains\/live|health|app\/)/, chat = /messages|orders|desk|judge/.test(location.pathname);
  const waits = (m, u) => load.open && /(^|\/)(api|data)\//.test(u) && (m === 'GET' || /api\/(rank|me\/records)/.test(u)) && !ASIDE.test(u) && (chat || !/api\/conversations$/.test(u));
  /* 这一页读过哪些内容、读到的是什么：露面时照样再问一遍，有一样变了才请外壳换一份新的。
     各处自己会变的时刻不算；看过哪些商品的那一份只有「我的」在意；网站出了新版，页面里脚本的版本号会变 */
  const had = new Map(), MINE = /^(me|sshop)$/, sum = t => { let a = 0xdeadbeef, b = 0x41c6ce57; t = t.replace(/"(generated|now)": ?"[^"]*"/g, ''); for (let i = 0, c; i < t.length; i++) { c = t.charCodeAt(i); a = Math.imul(a ^ c, 2654435761); b = Math.imul(b ^ c, 1597334677); } return (a >>> 0) + '.' + (b >>> 0) + '.' + t.length; };
  const note = (m, u, a, r) => { if (m !== 'GET' || !r || !r.ok || !/(^|\/)(data|api)\//.test(u) || ASIDE.test(u) || /api\/me\/records/.test(u) && !MINE.test(document.body.dataset.page)) return; const auth = a[1] && a[1].headers && a[1].headers.Authorization; r.clone().text().then(t => had.set(new URL(u, location.href).href, { auth, sum: sum(t) }), () => { }); };
  const builds = d => [...d.querySelectorAll('script[src*="?v="],link[href*="?v="]')].map(n => n.getAttribute('src') || n.getAttribute('href')).join();
  let asked = Date.now(), asking = false;
  async function check() {
    if (asking || Date.now() - asked < 3000 || !root.classList.contains('drawn')) return; asking = true; asked = Date.now();
    const one = async ([u, x]) => { const r = await raw(u, { headers: Object.assign({ 'X-Fresh': '1' }, x.auth ? { Authorization: x.auth } : {}), cache: 'no-cache' }); return r.ok && sum(await r.text()) !== x.sum; };
    const page = async () => { const r = await raw(location.pathname, { headers: { 'X-Screen': '1' }, cache: 'no-cache' }); return r.ok && builds(new DOMParser().parseFromString(await r.text(), 'text/html')) !== builds(document); };
    try { const l = await Promise.all([...had].map(x => one(x).catch(() => false)).concat(page().catch(() => false))); if (l.some(Boolean)) { keep({}); N.fresh(); } } finally { asking = false; }
  }
  window.fetch = async function (...a) { const m = ((a[1] && a[1].method) || 'GET').toUpperCase(), u = String((a[0] && a[0].url) || a[0]), w = waits(m, u); if (w) load.n++; try { const r = await inner.apply(this, a); note(m, u, a, r); return r; } finally { if (w) { load.n--; load.at = performance.now(); } } };
  /* 商品、消息、订单这些页上的公开数据当场问服务器，不用手头留着的（sw.js 认 X-Fresh）；没有网络时才用 */
  const STILL = /^(agents|agent|seller-agent|promote|me|seller-shop|help|about|legal|fees|rulings|data|start|seller-start|connect-ai)$/.test((/([a-z0-9-]+)\.html$/.exec(location.pathname) || [])[1]);
  const inner = async function (...a) {
    if (!STILL && /^(?:\.\.\/)?data\/[a-z0-9-]+\.json$/.test(String(a[0]))) a = [a[0], Object.assign({}, a[1], { headers: Object.assign({ 'X-Fresh': '1' }, a[1] && a[1].headers) })];
    const m = ((a[1] && a[1].method) || 'GET').toUpperCase(), u = String((a[0] && a[0].url) || a[0]);
    if (m === 'GET' && early.size) { const x = new URL(u, location.href), k = x.pathname + x.search, p = early.get(k); if (p && load.open) { early.delete(k); const r = await p.catch(() => null); if (r) return r; } }
    if (m === 'GET' && fresh && load.open && STEADY.test(u.split('?')[0]) && !u.includes('?')) { const r = await steady(a, u).catch(() => null); if (r) return r; }
    let r; try { r = await raw.apply(window, a); } catch (e) { if (/(^|\/)api\//.test(u) && !navigator.onLine) dispatchEvent(new Event('app:offline')); throw e; }
    if (m !== 'GET' && /(^|\/)api\/(me|auth|proofs|account)/.test(u)) keep({});
    if (r.ok && m !== 'GET' && Date.now() - touched < 30000 && /(^|\/)api\//.test(u) && !/api\/(rank|me\/records|me\/public-terms|auth\/(challenge|eravon\/link|vault\/open)|proofs\/(link|wallet)$|receipts|shots|images|app\/|support\/ask|desk\/draft|me\/email$)/.test(u)) N.changed();
    return r;
  };
  /* 「看全部」在网站上记在标签页里；应用里各屏各有一份，改由几屏共用，过一小时自己失效 */
  const WIDE = 'am.app.wide'; try { const at = +localStorage.getItem(WIDE) || 0; at && Date.now() - at < 3600e3 ? sessionStorage.setItem('am.wide', '1') : sessionStorage.removeItem('am.wide'); } catch (e) { }
  document.addEventListener('click', e => { if (!e.target.closest || !e.target.closest('#nearnote button')) return; let on = false; try { on = sessionStorage.getItem('am.wide') === '1'; on ? localStorage.setItem(WIDE, String(Date.now())) : localStorage.removeItem(WIDE); } catch (x) { } N.changed(); });
  window.AMX = { L, T, N, tab, check, inset, load, touched: () => touched };
})();
