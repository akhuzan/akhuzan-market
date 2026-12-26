/* 应用里的第一段：在网站自己的脚本之前跑。外壳给的几样能力、留白、网络请求的变动上报。
   在电脑浏览器里打开时没有外壳，用一个只记录的替身，方便调界面。 */
(function () {
  'use strict';
  /* 旧一些的网页内核缺的几样 */
  const at = function (n) { n = Math.trunc(n) || 0; if (n < 0) n += this.length; return this[n]; }; for (const C of [Array, String]) if (!C.prototype.at) Object.defineProperty(C.prototype, 'at', { value: at, configurable: true, writable: true });
  if (!Array.prototype.findLast) Object.defineProperty(Array.prototype, 'findLast', { value(f) { for (let i = this.length - 1; i >= 0; i--) if (f(this[i], i, this)) return this[i]; }, configurable: true, writable: true });
  if (!Object.hasOwn) Object.hasOwn = (o, k) => Object.prototype.hasOwnProperty.call(o, k);
  const L = ['en', 'es', 'ar', 'fr', 'id'].find(l => document.documentElement.lang.startsWith(l)) || 'zh', calls = [];
  const N = window.AkhuzanApp || new Proxy({ calls }, { get: (t, k) => k === 'calls' ? calls : (...a) => { calls.push([k, ...a]); const q = new URLSearchParams(location.search); return ({ version: '0.1.0', code: 1, insets: '{"top":28,"bottom":14}', role: 'buyer', first: false, isTab: /\/(index|agents|messages|orders|me|promote|seller|seller-[a-z]+)?(\.html)?$/.test(location.pathname) && !location.hash && !q.size, wallets: '[{"id":"metamask","name":"MetaMask"},{"id":"okx","name":"OKX Wallet"}]', installState: '{"s":"none"}', notifyState: '{"allowed":true,"asked":true,"device":null}', shared: '{"text":"","images":[]}', paste: '', save: 'content://x', hasEravon: true, eravon: true, wallet: true })[k]; } });
  if (!window.AkhuzanApp) { window.AkhuzanApp = N; const go = (u, r) => { location[r ? 'replace' : 'assign'](u); }; const get = N; window.AMN = new Proxy(get, { get: (t, k) => k === 'open' ? u => go(u) : k === 'replace' ? u => go(u, true) : k === 'back' ? () => history.back() : k === 'language' ? l => go('/' + (l === 'zh' ? '' : l + '/') + 'me.html') : k === 'role' ? r => { let f = null; try { f = window.frameElement; } catch (e) { } if (r === undefined) return (f && f.dataset.role) || (/promote/.test(location.pathname) ? 'promote' : document.body.dataset.zone || 'buyer'); f && parent.turn ? parent.turn(r) : go({ buyer: 'index', seller: 'seller', promote: 'promote' }[r] + '.html'); } : k === 'met' ? r => { let p = null; try { p = parent !== window && parent.turn; } catch (e) { } p ? p(r) : go({ buyer: 'index', seller: 'seller', promote: 'promote' }[r] + '.html'); } : get[k] }); }
  else window.AMN = window.AkhuzanApp;
  const T = window.APPTEXT[L], root = document.documentElement, tab = !!window.AMN.isTab();
  root.classList.add(tab ? 'istab' : 'issub');
  const inset = i => { root.style.setProperty('--sat', i.top + 'px'); root.style.setProperty('--sab', (tab ? 0 : i.bottom) + 'px'); };
  try { inset(JSON.parse(window.AMN.insets())); } catch (e) { }
  /* 人动过手之后，页面对服务器做成了一件会改变状态的事：告诉外壳，别的几屏趁看不见时重读 */
  let touched = 0; addEventListener('pointerdown', () => { touched = Date.now(); }, true);
  const raw = window.fetch;
  window.fetch = async function (...a) {
    const m = ((a[1] && a[1].method) || 'GET').toUpperCase(), u = String((a[0] && a[0].url) || a[0]);
    let r; try { r = await raw.apply(this, a); } catch (e) { if (/(^|\/)api\//.test(u) && !navigator.onLine) dispatchEvent(new Event('app:offline')); throw e; }
    if (r.ok && m !== 'GET' && Date.now() - touched < 30000 && /(^|\/)api\//.test(u) && !/api\/(rank|me\/records|me\/public-terms|auth\/(challenge|eravon\/link|vault\/open)|proofs\/(link|wallet)$|receipts|shots|images|app\/)/.test(u)) window.AMN.changed();
    return r;
  };
  /* 去 Eravon 的键：这一条要排在网站自己那条之前，所以在这里先登记，做什么在 mid.js */
  document.addEventListener('click', e => { if (window.AMX.onEravonLink) window.AMX.onEravonLink(e); });
  /* 应用里没有提示词：手机上直接用 Eravon */
  window.PROMPTS = { make: () => '' };
  /* 「看全部」在网站上记在标签页里；应用里各屏各有一份，改由几屏共用，过一小时自己失效 */
  const WIDE = 'am.app.wide'; try { const at = +localStorage.getItem(WIDE) || 0; at && Date.now() - at < 3600e3 ? sessionStorage.setItem('am.wide', '1') : sessionStorage.removeItem('am.wide'); } catch (e) { }
  document.addEventListener('click', e => { if (!e.target.closest || !e.target.closest('#nearnote button')) return; let on = false; try { on = sessionStorage.getItem('am.wide') === '1'; on ? localStorage.setItem(WIDE, String(Date.now())) : localStorage.removeItem(WIDE); } catch (x) { } window.AMN.changed(); });
  window.AMX = { L, T, N: window.AMN, tab, inset, touched: () => touched };
})();
