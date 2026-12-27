/* 应用里的第二段：在 base.js 之后、各页之前。把要靠浏览器做的几件事换成外壳来做：
   拉起 Eravon 与装 Eravon、去外部钱包签名、存文件、复制与分享、通知。 */
(function () {
  'use strict';
  const X = window.AMX, A = window.AM, { N, T } = X, { $, $$, el, icon, S, store, toast, sheetOf, LANG, copyText } = A;
  const abs = u => new URL(u, location.href).href;
  X.abs = abs;
  /* 网站上 Eravon 办完事会新开一个标签，那一页把结果交给原来那一页再关掉。应用里只有一叠屏，结果直接在这一屏接着走 */
  A.handTo = async () => false;
  /* 所在地换了：别的几屏照新的地方重读 */
  const setRegion = A.setRegion; A.setRegion = async v => { const r = await setRegion(v); N.changed(); return r; };
  A.promptKey = () => el('span', { hidden: true }); A.openPrompt = () => { };
  A.ICON.share = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 14.5V4M8 7.6 12 3.6l4 4M6.5 11H5v9h14v-9h-1.5"/></svg>';
  A.ICON.refresh = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M19 12a7 7 0 1 1-2.2-5.1M19 4v4h-4"/></svg>';
  A.ICON.cam = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M4 8h3.4l1.6-2.5h6L16.6 8H20v11H4z"/><circle cx="12" cy="13.2" r="3.4"/></svg>';

  /* 复制走外壳：网页的剪贴板接口在内核里不一定给 */
  if (!navigator.clipboard || !N.calls) try { Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText: async t => { N.copy(String(t)); } } }); } catch (e) { }

  /* ---------- 文件：网站用 <a download> 存的，改存进手机的「下载」，随后可以发到电脑 ---------- */
  const b64 = async blob => { const u8 = new Uint8Array(await blob.arrayBuffer()); let s = ''; for (let i = 0; i < u8.length; i += 32768) s += String.fromCharCode.apply(null, u8.subarray(i, i + 32768)); return btoa(s); };
  let saved = [], savedT = null;
  async function saveFile(href, name) {
    const F = T.file, blob = await (await fetch(href)).blob(), uri = N.save(name, blob.type || 'application/octet-stream', await b64(blob));
    if (!uri) return toast(F.fail);
    saved.push({ uri, name, mime: blob.type || 'application/octet-stream' }); clearTimeout(savedT);
    /* 一次出几个文件的，合在一张单子里说 */
    savedT = setTimeout(() => { const l = saved; saved = []; const pack = l.some(f => /\.zip$/i.test(f.name));
      sheetOf(F.saved, el('div', { class: 'filelist' }, l.map(f => el('button', { type: 'button', class: 'filerow', onclick: () => N.send(f.uri, f.mime) }, icon('box', 22), el('span', {}, f.name), icon('share', 18))), pack ? el('p', { class: 'hint' }, F.sendHint) : null),
        el('button', { type: 'button', class: 'btn primary copy', onclick: () => N.send(l[0].uri, l[0].mime) }, F.send)); }, 700);
  }
  const click = HTMLAnchorElement.prototype.click;
  HTMLAnchorElement.prototype.click = function () { if (this.hasAttribute('download') && this.href.startsWith('blob:')) return void saveFile(this.href, this.download); return click.call(this); };
  document.addEventListener('click', e => { const a = e.target.closest && e.target.closest('a[download]'); if (a && a.href.startsWith('blob:')) { e.preventDefault(); e.stopPropagation(); saveFile(a.href, a.download); } }, true);

  /* ---------- 装 Eravon：在应用里下载、核对、交给系统装，装好接着做刚才的事。
     还没允许本应用安装的，下载的同时就请人去打开，不等下完了再卡一次。
     给了 own（latest.json 那一条）的，装的是本应用的新版，走同一条路 ---------- */
  function installSheet(link, next, own) {
    if ($('.appsheet')) return;
    const V = T.ev, K = own ? { url: own.url, sha: own.sha256 } : A.pl.APK, id = own ? 'self' : 'eravon', W = A.pl.T.app, mb = n => +(n / 1048576).toFixed(2), whole = own ? own.size : Math.round(K.mb * 1048576), bar = el('i'), say = el('p', { class: 'instate', role: 'status' }), after = el('ol', { class: 'appsteps', hidden: true }, W.slice(2).map(([h, p], i) => el('li', {}, el('i', {}, String(i + 1)), el('div', {}, el('b', {}, h), el('p', {}, p)))));
    const box = el('div', { class: 'appsheet' }, el('p', { class: 'lead' }, own ? T.about.fresh(own.name) : [V.s, ' ', A.evAsk()]), el('div', { class: 'inbar', hidden: true }, bar), say, after);
    const st = () => JSON.parse(N.installState(id)); let last = null;
    const run = () => { N.install(id, K.url, K.sha, String(whole)); paint(); };
    const go = el('button', { type: 'button', class: 'btn primary lg copy', id: 'app-go' }), sh = sheetOf(own ? T.updT : V.t, box, go);
    const set = (text, f, off) => { if (go.textContent !== text) go.textContent = text; go.disabled = !!off; go.onclick = f || null; };
    const finish = () => { sh.close(); if (next) return next(); if (link && link !== 'eravon://') return N.eravon(link); N.eravon('eravon://'); };
    function paint() {
      const s = st(), busy = s.s === 'get', off = navigator.onLine === false; last = s.s;
      if (!own && N.hasEravon()) { say.textContent = V.done; $('.inbar', box).hidden = true; after.hidden = false; return set(V.open, finish); }
      $('.inbar', box).hidden = !busy; if (busy) bar.style.width = Math.min(100, s.got / (s.size || 1) * 100) + '%';
      const line = busy ? (s.got >= s.size * .999 && s.got ? V.chk : V.dl(mb(s.got), mb(whole))) : ({ ok: V.chk, ask: V.ask, net: off ? V.off : V.net, space: V.space(mb(whole * 2)), bad: V.bad, no: V.no, fit: V.fit })[s.s] || '';
      say.replaceChildren(...[line, (busy || s.s === 'allow') && !s.allowed ? el('span', { class: 'inallow' }, V.allow) : null].filter(Boolean));
      if ((busy || s.s === 'allow') && !s.allowed) return set(V.toAllow, () => N.installAllow(id, own ? own.name : next || !link ? '' : link));
      if (s.s === 'fit') return set(T.done, () => sh.close());
      set(busy || s.s === 'none' || s.s === 'ok' ? V.get(mb(whole)) : s.s === 'net' || s.s === 'space' || s.s === 'bad' ? V.retry : V.again, run, busy || s.s === 'ok');
    }
    const tick = () => { if (!sh.mask.isConnected) return removeEventListener('online', on); paint(); setTimeout(tick, 400); };
    /* 断在没有网的，连上就接着下 */
    const on = () => { if (last === 'net') run(); }; addEventListener('online', on);
    tick(); return sh;
  }
  A.pl.installSheet = installSheet; X.installSheet = installSheet;
  /* 去 Eravon 的每一枚键。网站里「没装就等一会儿再提示」那一套不用：外壳当场知道装没装。
     这一条排在网站那条之前收，键自己的动作（记下正在付哪一单）已经先做完 */
  const toEravon = link => { if (N.eravon(link)) return true; installSheet(link, /^eravon:\/\/login/.test(link) ? again(link) : null); return false; };
  /* 登录链接只有十分钟有效，装完多半过期了：退回上一步重新要一条 */
  const again = link => () => { const x = +(new URL(link).searchParams.get('x') || 0) * 1000; if (x > Date.now() + 5000) return N.eravon(link); const w = $('#lg-wait .acts .btn'); if (w) { w.click(); setTimeout(() => { const b = $('#lg-eravon'); if (b) b.click(); }, 50); } };
  window.addEventListener('click', e => {
    const a = e.target.closest && e.target.closest('a[href^="eravon://"],a[href="' + A.GET + '"]'); if (!a) return;
    if (a.getAttribute('href').startsWith('https')) { e.preventDefault(); e.stopImmediatePropagation(); return void (N.hasEravon() ? N.eravon('eravon://') : installSheet(null)); }
  }, true);
  X.onEravonLink = e => { const a = e.target.closest && e.target.closest('a[href^="eravon://"]'); if (!a || e.defaultPrevented) return; e.preventDefault(); toEravon(a.getAttribute('href')); };
  X.toEravon = toEravon;

  /* ---------- 外部钱包：在钱包自己的浏览器里打开本站的签名页，签完带着签名回到这里 ----------
     回跳带的是用这里现造的一次性密钥加密过的结果：半路截走的应用读不出签名，别人做的回跳链接也解不开 */
  const hexR = n => [...crypto.getRandomValues(new Uint8Array(n))].map(b => b.toString(16).padStart(2, '0')).join('');
  const unhex = h => Uint8Array.from(h.match(/../g), x => parseInt(x, 16)), idOf = async k => [...new Uint8Array(await crypto.subtle.digest('SHA-256', unhex(k)))].map(b => b.toString(16).padStart(2, '0')).join('').slice(0, 32);
  /* 解开回跳带来的结果；不是自己刚发出去的那一次、或已过期，交回 null */
  async function openBack(q) {
    const w = store.get('wback', null); if (!w || q.get('s') !== w.s || w.x < Date.now()) return null; store.del('wback');
    try { const u = Uint8Array.from(atob((q.get('e') || '').replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0)), k = await crypto.subtle.importKey('raw', unhex(w.k), 'AES-GCM', false, ['decrypt']); return { login: w.login, r: JSON.parse(new TextDecoder().decode(await crypto.subtle.decrypt({ name: 'AES-GCM', iv: u.subarray(0, 12) }, k, u.subarray(12)))) }; } catch (e) { return null; }
  }
  X.openBack = openBack;
  let waiting = null;
  function askWallet(extra, G) {
    return new Promise(async (ok, no) => {
      const W = T.wl, list = JSON.parse(N.wallets());
      if (!list.length) { sheetOf(W.none, el('p', { class: 'lead' }, W.noneS)); return no({ quiet: true }); }
      const k = hexR(32), url = `https://${/akhuzanmarket\.xyz$/.test(location.host) ? location.host : 'akhuzanmarket.xyz'}/wallet.html?k=${k}&l=${LANG}${extra || ''}`;
      const s = await idOf(k); store.set('wback', { s, k, login: !extra, x: Date.now() + 10 * 60e3 });
      const start = w => {
        const again = el('button', { type: 'button', class: 'btn', onclick: () => N.wallet(w.id, url) }, W.open);
        const sh = sheetOf(W.wait, el('div', { class: 'waitbox' }, el('span', { class: 'spin' }), el('p', { class: 'lead', role: 'status' }, W.waitS)), again);
        waiting = { s, ok: r => { waiting = null; sh.close(); ok(r); } };
        const gone = setInterval(() => { if (sh.mask.isConnected) return; clearInterval(gone); if (waiting && waiting.s === s) { waiting = null; no({ quiet: true }); } }, 300);
        if (!N.wallet(w.id, url)) { sh.close(); toast(W.fail); }
      };
      if (list.length === 1) return start(list[0]);
      const pick = sheetOf(W.pick, el('div', { class: 'optlist' }, list.map(w => el('button', { type: 'button', class: 'opt', onclick: () => { pick.close(); start(w); } }, el('b', {}, w.name), icon('right', 16)))));
    });
  }
  const optKey = (id, run) => el('button', { type: 'button', class: 'opt', id, onclick: async ev => { const b = ev.currentTarget; b.disabled = true; try { await run(); } finally { b.disabled = false; } } }, el('span', {}, el('b', {}, T.wl.k), el('small', {}, T.wl.hint)), icon('right', 16));
  async function walletLogin(r) { const x = await A.api('POST', '/auth/login', { address: r.a, nonce: r.n, signature: r.g }); store.set('session', x.token); A.session.account = x.account; await A.syncRecords(true).catch(() => { }); return A.me(true).then(a => a || x.account); }
  X.walletLogin = walletLogin;
  window.AMHOOK = {
    wallet: h => optKey('lg-wallet', async () => { try { h.enter(await walletLogin(await askWallet())); } catch (e) { if (!e.quiet) h.fail(e.code === 'E_RATE' ? S.rate : e.code === 'E_NET' ? S.netErr : T.wl.bad); } }),
    /* 绑定：先认出是哪个地址，再请它签一段写明本账号的话 */
    bindWallet: h => { const b = optKey('bind-wallet', async () => { try {
      const who = (await askWallet('&op=who')).a.toLowerCase(); if (h.own(who)) return h.done(who, true);
      const q = await A.api('POST', '/proofs/wallet', { address: who }), r = await askWallet(`&a=${who}&m=${btoa(unescape(encodeURIComponent(q.message))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '')}`);
      await A.api('POST', '/proofs', { nonce: q.nonce, signature: r.g }); await A.me(true); h.done(who);
    } catch (e) { if (!e.quiet) h.fail(e); } }); b.querySelector('b').textContent = S.bd.wallet; return b; },
  };

  /* ---------- 从外面回来：外壳把回跳的网址先交给正开着的这一屏 ---------- */
  const poke = () => document.dispatchEvent(new Event('visibilitychange'));
  function returned(url) {
    let u; try { u = new URL(url); } catch (e) { return false; }
    const q = u.searchParams, page = u.pathname.split('/').pop();
    if (page === 'signin.html' && q.get('wallet')) {
      const w = waiting; if (!w || q.get('s') !== w.s) return false;
      openBack(q).then(b => b ? w.ok(b.r) : toast(T.wl.bad)); return true;
    }
    if (page === 'signin.html' && q.get('eravon_proof') && ($('#lg-wait') || $('#bind-open'))) {
      A.eravonFinish(q.get('n') || '', q.get('eravon_address') || '', q.get('eravon_proof'), q.get('eravon_seat')).then(poke, e => { const V = S.lg.ev; toast(e.code === 'E_OTHER' ? V.other : e.code === 'E_TAKEN' ? S.prove.taken : e.code === 'E_FORBIDDEN' ? V.sig : e.code === 'E_NOT_FOUND' ? V.stale : S.netErr); });
      return true;
    }
    if (page === 'proven.html' && q.get('eravon_proof') && $('#prove')) {
      A.api('POST', '/proofs', { nonce: q.get('n') || '', signature: q.get('eravon_proof') }).then(() => A.me(true)).then(poke, e => toast(e.code === 'E_TAKEN' ? S.prove.taken : S.prove.bad)); return true;
    }
    return false;
  }
  X.returned = returned;
  const share = (text, url) => N.share(url ? `${text}\n${url}` : text);
  X.share = share;
})();
