/* 应用里的第一段：在网站自己的脚本之前跑。外壳给的几样能力、留白、网络请求的变动上报。
   在电脑浏览器里打开时没有外壳，用一个只记录的替身，方便调界面。 */
(function () {
  'use strict';
  /* 旧一些的网页内核缺的几样 */
  const at = function (n) { n = Math.trunc(n) || 0; if (n < 0) n += this.length; return this[n]; }; for (const C of [Array, String]) if (!C.prototype.at) Object.defineProperty(C.prototype, 'at', { value: at, configurable: true, writable: true });
  if (!Array.prototype.findLast) Object.defineProperty(Array.prototype, 'findLast', { value(f) { for (let i = this.length - 1; i >= 0; i--) if (f(this[i], i, this)) return this[i]; }, configurable: true, writable: true });
  if (!Object.hasOwn) Object.hasOwn = (o, k) => Object.prototype.hasOwnProperty.call(o, k);
  const L = ['en', 'es', 'ar', 'fr', 'id'].find(l => document.documentElement.lang.startsWith(l)) || 'zh', calls = [];
  const N = window.AkhuzanApp || new Proxy({ calls }, { get: (t, k) => k === 'calls' ? calls : (...a) => { calls.push([k, ...a]); const q = new URLSearchParams(location.search); return ({ version: '0.1.0', code: 1, insets: '{"top":28,"bottom":14}', role: 'buyer', first: false, isTab: /\/(goods|agents|messages|orders|me|promote|seller|seller-[a-z]+)?(\.html)?$/.test(location.pathname) && !location.hash && !q.size, wallets: '[{"id":"metamask","name":"MetaMask"},{"id":"okx","name":"OKX Wallet"}]', installState: '{"s":"none"}', installWaited: '', notifyState: '{"allowed":true,"asked":true,"device":null}', shared: '{"text":"","images":[]}', paste: '', save: 'content://x', hasEravon: true, eravon: true, wallet: true })[k]; } });
  let solo = false;
  if (!window.AkhuzanApp) {
    window.AkhuzanApp = N; const go = (u, r) => { location[r ? 'replace' : 'assign'](u); }, HOME = { buyer: 'agents', seller: 'seller', promote: 'promote' };
    /* 在电脑上的手机样机（tools/phone.html）里：换页、换身份与角标交给外面那台手机 */
    let P = null, me = null; try { me = window.frameElement; P = me && parent.PHONE; } catch (e) { }
    const own = { open: u => go(u), replace: u => go(u, true), back: () => history.back(), language: l => go('/' + (l === 'zh' ? '' : l + '/') + 'me.html'), again: y => { solo = true; try { sessionStorage.setItem('am.y', location.pathname + ' ' + y); } catch (e) { } location.reload(); }, spot: () => { let v = ''; try { v = sessionStorage.getItem('am.y') || ''; sessionStorage.removeItem('am.y'); } catch (e) { } return v.startsWith(location.pathname + ' ') ? +v.split(' ')[1] : 0; }, role: r => r === undefined ? (/promote/.test(location.pathname) ? 'promote' : document.body.dataset.zone || 'buyer') : go(HOME[r] + '.html'), met: r => go(HOME[r] + '.html') };
    window.AMN = new Proxy(N, { get: (t, k) => P && P[k] ? (...a) => P[k](me, ...a) : own[k] || N[k] });
    if (P) document.addEventListener('click', e => { const a = e.target.closest && e.target.closest('a[href]'); if (!a || e.defaultPrevented || a.hasAttribute('download') || !/^https?:/.test(a.href)) return; const u = new URL(a.href); if (u.origin === location.origin && u.pathname + u.search === location.pathname + location.search && u.hash) return; e.preventDefault(); P.open(me, a.href); });
    /* 脚本里换地址的（location.href = …）也交给外面，免得这一屏自己先跳过去 */
    if (P && window.navigation) navigation.addEventListener('navigate', e => { if (!e.cancelable || e.hashChange || e.navigationType === 'reload' || e.destination.sameDocument || !/^https?:/.test(e.destination.url)) return; e.preventDefault(); P.open(me, e.destination.url); });
  }
  else window.AMN = window.AkhuzanApp;
  /* 整页重读不当着人的面：外壳在背后读好一份新的，画好了再换上 */
  if (window.navigation) navigation.addEventListener('navigate', e => { if (e.navigationType !== 'reload' || !e.cancelable || solo) return; e.preventDefault(); window.AMN.again(Math.round(scrollY)); });
  const T = window.APPTEXT[L], root = document.documentElement, tab = !!window.AMN.isTab();
  root.classList.add(tab ? 'istab' : 'issub');
  const inset = i => { root.style.setProperty('--sat', i.top + 'px'); root.style.setProperty('--sab', (tab ? 0 : i.bottom) + 'px'); };
  try { inset(JSON.parse(window.AMN.insets())); } catch (e) { }
  /* 人动过手之后，页面对服务器做成了一件会改变状态的事：告诉外壳，别的几屏趁看不见时重读 */
  let touched = 0; addEventListener('pointerdown', () => { touched = Date.now(); }, true);
  const raw = window.fetch;
  /* 每一屏开头都要的几样，几乎不变：先用手头那一份，背后再核一遍。变了的，这一屏在背后重读好换上。
     人动过手、做过改动的不用旧的；签名与付款回来的几页不用 */
  const load = { n: 0, at: 0, open: true }, KEEP = 'am.first', STEADY = /(^|\/)api\/(config|me|me\/records|me\/originals|me\/notify)$/, once = new Set(), fresh = !/\/(signin|proven|paid|hello|judge|desk)\.html$/.test(location.pathname);
  const kept = () => { try { return JSON.parse(localStorage.getItem(KEEP)) || {}; } catch (e) { return {}; } }, keep = o => { try { localStorage.setItem(KEEP, JSON.stringify(o)); } catch (e) { } };
  const idle = () => !document.querySelector('.mask,.hppanel.on') && !(document.activeElement && document.activeElement.matches('input,textarea,select')) && Date.now() - touched > 1500;
  async function steady(a, u) {
    const auth = String((a[1] && a[1].headers && a[1].headers.Authorization) || '').slice(-16), k = new URL(u, location.href).pathname + ' ' + auth, had = kept()[k];
    if (once.has(k)) return null; once.add(k);
    const ask = raw.apply(window, a).then(async r => { if (!r.ok) { const o = kept(); delete o[k]; keep(o); return r; } const t = await r.clone().text(), o = kept(), was = o[k] && o[k].t; for (const x of Object.keys(o)) if (Date.now() - o[x].at > 864e5) delete o[x]; o[k] = { at: Date.now(), t }; keep(o); if (had && was !== undefined && t !== had.t) { const last = +localStorage.getItem('am.again') || 0; if (Date.now() - last > 15000 && idle()) { localStorage.setItem('am.again', String(Date.now())); window.AMN.again(Math.round(scrollY)); } } return r; });
    if (!had || Date.now() - had.at > 6 * 36e5) return ask; ask.catch(() => { }); return new Response(had.t, { status: 200, headers: { 'Content-Type': 'application/json' } });
  }
  /* 点开一段会话：网站先读列表再读这一段，一前一后；这里一开头就把两样一起读上，轮到时直接交过去 */
  const early = new Map(), conv = /messages\.html$/.test(location.pathname) && /^#(?:c=(\d+)|ai)$/.exec(location.hash); let key = ''; try { key = JSON.parse(localStorage.getItem('am.session') || '""') || ''; } catch (e) { }
  if (conv && key) for (const p of ['/api/conversations', conv[1] && '/api/conversations/' + conv[1]].filter(Boolean)) { const r = raw(p, { headers: { Authorization: 'Bearer ' + key }, cache: 'no-store' }); r.catch(() => { }); early.set(p, r); }
  /* 首批内容读齐了没有：页面据此说「画好了」。不等的几样：未读数、链上实时价、别人的会话数 */
  const ASIDE = /(^|\/)api\/(unread|chains\/live|health|app\/)/, chat = /messages|orders|desk|judge/.test(location.pathname);
  const waits = (m, u) => load.open && /(^|\/)(api|data)\//.test(u) && (m === 'GET' || /api\/(rank|me\/records)/.test(u)) && !ASIDE.test(u) && (chat || !/api\/conversations$/.test(u));
  window.fetch = async function (...a) { const m = ((a[1] && a[1].method) || 'GET').toUpperCase(), u = String((a[0] && a[0].url) || a[0]), w = waits(m, u); if (w) load.n++; try { return await inner.apply(this, a); } finally { if (w) { load.n--; load.at = performance.now(); } } };
  const inner = async function (...a) {
    const m = ((a[1] && a[1].method) || 'GET').toUpperCase(), u = String((a[0] && a[0].url) || a[0]);
    if (m === 'GET' && early.size) { const x = new URL(u, location.href), k = x.pathname + x.search, p = early.get(k); if (p && load.open) { early.delete(k); const r = await p.catch(() => null); if (r) return r; } }
    if (m === 'GET' && fresh && load.open && STEADY.test(u.split('?')[0]) && !u.includes('?')) { const r = await steady(a, u).catch(() => null); if (r) return r; }
    let r; try { r = await raw.apply(window, a); } catch (e) { if (/(^|\/)api\//.test(u) && !navigator.onLine) dispatchEvent(new Event('app:offline')); throw e; }
    if (m !== 'GET' && /(^|\/)api\/(me|auth|proofs|account)/.test(u)) keep({});
    if (r.ok && m !== 'GET' && Date.now() - touched < 30000 && /(^|\/)api\//.test(u) && !/api\/(rank|me\/records|me\/public-terms|auth\/(challenge|eravon\/link|vault\/open)|proofs\/(link|wallet)$|receipts|shots|images|app\/|support\/ask|desk\/draft|me\/email$)/.test(u)) window.AMN.changed();
    return r;
  };
  /* 去 Eravon 的键：这一条要排在网站自己那条之前，所以在这里先登记，做什么在 mid.js */
  document.addEventListener('click', e => { if (window.AMX.onEravonLink) window.AMX.onEravonLink(e); });
  /* 应用里没有提示词：手机上直接用 Eravon */
  window.PROMPTS = { make: () => '' };
  /* 「看全部」在网站上记在标签页里；应用里各屏各有一份，改由几屏共用，过一小时自己失效 */
  const WIDE = 'am.app.wide'; try { const at = +localStorage.getItem(WIDE) || 0; at && Date.now() - at < 3600e3 ? sessionStorage.setItem('am.wide', '1') : sessionStorage.removeItem('am.wide'); } catch (e) { }
  document.addEventListener('click', e => { if (!e.target.closest || !e.target.closest('#nearnote button')) return; let on = false; try { on = sessionStorage.getItem('am.wide') === '1'; on ? localStorage.setItem(WIDE, String(Date.now())) : localStorage.removeItem(WIDE); } catch (x) { } window.AMN.changed(); });
  window.AMX = { L, T, N: window.AMN, tab, inset, load, touched: () => touched };
})();
