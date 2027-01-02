/* 套在每一页上的第三段：在各页之后。标题栏、返回、下拉刷新、弹层手势、会话分屏。 */
(function () {
  'use strict';
  const X = window.AMX, A = window.AM, { N, T, tab, abs } = X, { $, $$, el, icon, S, store, toast, sheetOf, LANG, PAGE, ZONE, qs } = A, main = $('main'), root = document.documentElement;
  const later = f => requestAnimationFrame(() => requestAnimationFrame(f));
  /* 看不见的一屏内核不给画帧，改走消息通道：备着的几屏也照样排好，露面时不再挪动 */
  const soon = f => { if (!document.hidden) return requestAnimationFrame(f); const c = new MessageChannel(); c.port1.onmessage = f; c.port2.postMessage(0); };
  /* 盯着一处，内容变了就叫一次（同一帧只叫一次） */
  const watch = (n, f) => { let on = false; const run = () => { if (on) return; on = true; soon(() => { on = false; f(); }); }; new MutationObserver(run).observe(n, { childList: true, subtree: true }); run(); };

  /* ---------- 标题栏：页签页左边是大标题，点进来的页左边是返回 ---------- */
  const bar = $('#abar'), title = el('b', { class: 'at' }), acts = el('div', { class: 'aacts' }), conv = PAGE === 'messages' && /^#(ai$|c=\d+)/.test(location.hash);
  const headKey = (ic, label, f, id) => el('button', { type: 'button', class: 'akey', 'aria-label': label, title: label, id, onclick: f }, icon(ic, 22));
  const back = el('button', { type: 'button', class: 'akey aback', 'aria-label': T.back, onclick: () => N.back() }, icon('left', 24));
  bar.append(...(tab ? [] : [back]), title, acts);
  watch(main, () => {
    const h = $('.pagehead h1', main); let t = h ? h.textContent : document.title.split(' · ')[0];
    const who = conv && $('.chead b'), addr = who && $('.caddr', who); if (conv) t = who ? who.firstChild.textContent : S.msgs;
    if (PAGE === 'item') t = ''; if (PAGE === 'mywants') t = A.wants.T.mineT; if (PAGE === 'want') t = A.wants.T.t; if (PAGE === 'me' || PAGE === 'sshop') t = tab ? document.body.dataset.tMe : ($('.acctmain h2') || {}).textContent || ''; if (PAGE === 'hello') t = ''; if (PAGE === 'help') t = T.about.help; if (PAGE === 'about') t = T.about.t;
    if (addr) { if (title.dataset.a !== t + addr.title) { title.dataset.a = t + addr.title; title.classList.add('two'); title.replaceChildren(el('span', { dir: 'auto' }, t), el('button', { type: 'button', class: 'caddr mono', title: addr.title, onclick: () => $('.chead .caddr').click() }, addr.textContent)); } } /* 求购的买家下单以后，完整地址在名字下面，点一下复制 */
    else if (title.textContent !== t) title.textContent = t;
    if (h) h.parentElement.classList.toggle('bare', h.parentElement.children.length === 1);
  });
  /* ---------- 买、卖、推广：标题旁的一枚小键，每个页签页都有。点开就在键下面选，不另起一屏 ---------- */
  let menu = null;
  if (tab) {
    const R = [['buyer', T.role.buy], ['seller', T.role.sell], ['promote', T.role.promote]], cur = N.side(), dot = el('i', { class: 'rdot', hidden: true }), name = R.find(r => r[0] === cur)[1];
    const key = el('button', { type: 'button', class: 'rkey', id: 'a-role', 'aria-haspopup': 'menu', 'aria-expanded': 'false', 'aria-label': `${T.role.sw}${LANG === 'zh' ? '：' : ': '}${name}` }, el('span', {}, name), icon('down', 14), dot);
    title.after(key); X.others = u => { const n = { buyer: u.buyer || 0, seller: u.seller || 0 }; X.counts = n; dot.hidden = !Object.keys(n).some(k => k !== cur && n[k] > 0); };
    const close = () => { if (!menu) return; const m = menu; menu = null; m.classList.remove('on'); key.setAttribute('aria-expanded', 'false'); held(); setTimeout(() => m.remove(), 160); };
    const open = () => {
      const at = key.getBoundingClientRect(), n = X.counts || {};
      const list = el('div', { class: 'rmenu', role: 'menu' }, R.map(([k, t]) => el('button', { type: 'button', role: 'menuitemradio', 'aria-checked': k === cur, class: k === cur ? 'on' : '', 'data-r': k, onclick: () => { close(); if (k !== cur) N.role(k); } }, el('span', {}, t), k !== cur && n[k] ? el('small', {}, n[k]) : null, k === cur ? icon('check', 18) : null)));
      menu = el('div', { class: 'rback' }, list); document.body.append(menu); menu.addEventListener('pointerdown', e => { if (e.target === menu) close(); });
      const w = list.offsetWidth, x = Math.max(12, Math.min(innerWidth - w - 12, document.dir === 'rtl' || root.dir === 'rtl' ? at.right - w : at.left)); list.style.left = x + 'px'; list.style.top = at.bottom + 8 + 'px'; list.style.transformOrigin = `${at.left + at.width / 2 - x}px 0`;
      void list.offsetWidth; menu.classList.add('on'); key.setAttribute('aria-expanded', 'true'); N.menu(true);
    };
    X.shutMenu = close;
    /* 手指按下就开；不抬手滑到哪一项，那一项就亮，松手即选。点一下松开的，菜单留着再点 */
    const under = e => { const b = document.elementFromPoint(e.clientX, e.clientY); return b && b.closest && b.closest('.rmenu button'); }; let down = false;
    const lit = b => menu && $$('.rmenu button', menu).forEach(x => x.classList.toggle('lit', x === b));
    key.addEventListener('pointerdown', e => { if (e.button) return; e.preventDefault(); if (menu) return close(); open(); down = true; try { key.setPointerCapture(e.pointerId); } catch (x) { } });
    key.addEventListener('pointermove', e => { if (down && menu) lit(under(e)); });
    key.addEventListener('pointerup', e => { if (!down) return; down = false; const b = menu && under(e); lit(null); if (b) b.click(); });
    key.addEventListener('pointercancel', () => { down = false; lit(null); });
    /* 键盘与读屏软件走这一条；手指那一下上面已经处理过 */
    key.onclick = e => { if (e.detail) return; menu ? close() : open(); };
    /* 标题、小键与右边的键同在一行：放不下时标题略收小，还不够，开关旁的字收起 */
    const cut = () => title.scrollWidth > title.clientWidth + 1, fit = () => { bar.classList.remove('tight'); for (const s of ['', '21px', '18.5px', '16.5px']) { title.style.fontSize = s; if (!cut()) return; } bar.classList.add('tight'); for (const s of ['', '21px', '18.5px', '16.5px']) { title.style.fontSize = s; if (!cut()) return; } };
    watch(bar, fit); addEventListener('resize', fit);
  }
  /* 推荐的搜索词。有货的先荐：预置的词里本站搜得到的，加上有商品的小类；不够几样才用预置的词 */
  X.hints = () => { const C = A.CAT, l = C ? T.hints.filter(h => C.items.some(i => String(A.L(i, 'title')).toLowerCase().includes(h.toLowerCase()))).concat(C.categories.flatMap(c => c.subs.filter(s => C.items.some(i => i.sub === s.id && i.category === c.id)).map(s => s.label))) : []; return l.length > 2 ? [...new Set(l)] : T.hints; };
  const search = () => N.open(abs('list.html?find=1'));
  if (['category', 'list'].includes(PAGE) && !qs.has('find')) acts.append(headKey('search', T.search, search, 'a-search'));
  /* 分享：与网站同一个面板，只有商品、店铺、代购、求购这四种详情页有。网页把键画在页里，应用放到标题栏上：页里有（这一件打得开）才有 */
  if (['item', 'shop', 'agent', 'want'].includes(PAGE) && A.sh.here()) { const k = headKey('share', A.sh.T.t, () => A.sh.open(...A.sh.here()), 'a-share'); k.dataset.share = A.sh.here()[0]; k.hidden = true; acts.prepend(k); watch(main, () => { k.hidden = !$('[data-share]', main); }); }
  addEventListener('scroll', () => bar.classList.toggle('up', scrollY > 4), { passive: true });

  /* ---------- 搜索页：点放大镜进来，光标已经在框里 ---------- */
  if (PAGE === 'list' && (qs.has('find') || qs.get('q'))) {
    const inp = el('input', { type: 'search', placeholder: qs.get('hint') || T.searchPh, 'aria-label': T.search, enterkeyhint: 'search', value: qs.get('q') || '' }), hits = el('div', { class: 'hits' });
    /* 什么都没打就按搜索，搜的是框里那几个浅灰的字 */
    const go = q => { q = q.trim() || qs.get('hint') || ''; if (!q) return; store.set('qs', [q, ...store.get('qs', []).filter(x => x !== q)].slice(0, 8)); N.replace(abs('list.html?q=' + encodeURIComponent(q))); };
    title.replaceWith(el('form', { class: 'asearch', onsubmit: e => { e.preventDefault(); go(inp.value); } }, icon('search', 18), inp)); acts.replaceChildren();
    if (qs.has('find')) {
      main.replaceChildren(hits); let n = 0;
      const row = (href, ic, t) => el('a', { class: 'hit', href }, icon(ic, 20), el('span', {}, t));
      const draw = async () => {
        const q = inp.value.trim(), mine = ++n;
        if (!q) {
          const r = store.get('qs', []), set = (t, l, key) => l.length ? [el('div', { class: 'hith' }, el('h2', {}, t), key || null), el('div', { class: 'chipset' }, l.map(x => el('button', { type: 'button', class: 'chip', onclick: () => go(x) }, x)))] : [];
          return hits.replaceChildren(...set(T.recent, r, el('button', { type: 'button', class: 'linkbtn', id: 'qs-clear', onclick: () => { store.del('qs'); draw(); } }, A.pl.T.clear)), ...set(T.hintT, X.hints().filter(x => !r.includes(x)).slice(0, 8)));
        }
        try { await A.loadCatalog(); } catch (e) { return; }
        const ql = q.toLowerCase(), l = [];
        for (const c of A.CAT.categories) { if (c.label.toLowerCase().includes(ql)) l.push(row(`list.html?c=${c.id}`, 'grid', c.label)); for (const s of c.subs) if (s.label.toLowerCase().includes(ql)) l.push(row(`list.html?c=${c.id}&s=${s.id}`, 'grid', `${c.label} › ${s.label}`)); }
        const shops = A.CAT.sellers.filter(s => A.shopOf(s).nickname.toLowerCase().includes(ql)).slice(0, 3).map(s => row('shop.html?s=' + s.address, 'shop', A.shopOf(s).nickname));
        if (mine === n) hits.replaceChildren(...l.slice(0, 4), ...shops);
        const found = await A.ranked(A.screen(A.CAT.items).keep, { query: q, quiet: true }); if (mine !== n) return;
        hits.append(...found.slice(0, 10).map(it => row('item.html?id=' + it.id, 'search', A.L(it, 'title'))));
      };
      let t; inp.addEventListener('input', () => { clearTimeout(t); t = setTimeout(draw, 120); }); draw(); inp.focus(); A.loadCatalog().then(() => { if (!inp.value.trim()) draw(); }, () => { });
    }
  }

  /* ---------- 返回键与弹层：有弹层先收弹层 ---------- */
  let wizard = null;
  const masks = () => $$('.mask:not(.bye)'); /* 一出现就算开着：网站隔一帧才给它 on */
  const talk = () => $('.hppanel.on, .msgs.dk.open'), endTalk = () => $('.hpx, .chead .back', talk()).click();
  /* hold：整屏被盖住，底栏也盖住；menu：只是浮着一样东西，返回键先收它，底栏照常能点 */
  const rvOne = () => $('.rvgrid.opened .rvback'); /* 判官后台点开的一条 */
  const more = () => $('.apmenu:not([hidden])'); /* 代购页「更多」点开的小单 */
  const held = () => { N.hold(!!masks().length || !!$('.msgs.dk.open') || !!rvOne() || !!X.stepBack || !!(wizard && wizard.at > 0)); N.menu(!!menu || !!$('.hppanel.on') || !!more()); };
  new MutationObserver(l => { for (const m of l) for (const n of m.addedNodes) if (n.nodeType === 1 && n.classList.contains('mask')) dress(n); held(); root.classList.toggle('masked', !!masks().length); }).observe(document.body, { childList: true, attributes: true, subtree: false });
  const shut = m => { const x = $('header .x:not([data-share])', m); x ? x.click() : m.click(); setTimeout(held, 30); };
  /* 弹层跟手：按住顶上往下拖，过了四分之一或甩得快就收起来 */
  function dress(m) {
    const s = $('.sheet', m), h = s && $('header', s); if (!h) return;
    h.prepend(el('i', { class: 'grab' })); let y0 = null, t0 = 0, dy = 0;
    const body = $('.sbody', s), start = e => { if (e.target.closest('.x,button,input')) return; y0 = e.touches[0].clientY; t0 = Date.now(); dy = 0; s.style.transition = 'none'; };
    const move = e => { if (y0 == null) return; dy = Math.max(0, e.touches[0].clientY - y0); s.style.transform = `translateY(${dy}px)`; m.style.setProperty('--fade', 1 - Math.min(1, dy / s.offsetHeight)); };
    const end = () => { if (y0 == null) return; y0 = null; s.style.transition = ''; if (dy > s.offsetHeight * .25 || dy > 40 && dy / (Date.now() - t0) > .6) { s.style.transform = 'translateY(100%)'; shut(m); } else s.style.transform = ''; };
    h.addEventListener('touchstart', start, { passive: true }); h.addEventListener('touchmove', move, { passive: true }); h.addEventListener('touchend', end); h.addEventListener('touchcancel', end);
    new MutationObserver(() => setTimeout(held, 0)).observe(m, { attributes: true, attributeFilter: ['class'] });
  }

  /* 正在打字：悬在页面上的圆键让开 */
  const typed = e => root.classList.toggle('typing', e.type === 'focusin' && e.target.matches('textarea,input:not([type=checkbox],[type=radio],[type=file],[type=range])')); addEventListener('focusin', typed); addEventListener('focusout', typed);
  /* 客服小窗开着时，返回键先收小窗。应用里几屏同时留着：在另一屏接着聊过的，回到这一屏时重画 */
  { const seen = new MutationObserver(() => { const p = $('.hppanel'); if (!p) return; seen.disconnect(); new MutationObserver(held).observe(p, { attributes: true, attributeFilter: ['class'] }); }); seen.observe(document.body, { childList: true });
    const kept = () => localStorage.getItem('am.help'); let was = kept();
    document.addEventListener('visibilitychange', () => { if (document.hidden) { was = kept(); return; } const p = $('.hppanel.on'); if (p && was !== kept()) A.help.open(p.dataset.view); was = kept(); });
    /* 「在消息页打开」是另开一屏，这一屏的小窗收起 */
    document.addEventListener('click', e => { if (e.target.closest && e.target.closest('.hppanel #hp-wide')) setTimeout(() => { if ($('.hppanel.on')) endTalk(); }, 0); }); }

  if (PAGE === 'agent') document.addEventListener('click', () => setTimeout(held, 0), true);
  /* 客服后台：一条会话也占满一屏，进出都在这一页里 */
  if (PAGE === 'judge') watch(main, held);
  if (PAGE === 'desk') { document.addEventListener('click', e => { const a = e.target.closest && e.target.closest('.msgs.dk a[href^="#"]'); if (a) { e.preventDefault(); e.stopPropagation(); location.hash = a.getAttribute('href'); } }, true); watch(main, held); }

  /* 点开另一屏的那一下：新一屏画好之前，点的这一项保持按下的样子 */
  document.addEventListener('click', e => { const a = e.target.closest && e.target.closest('a[href],.crow2,.ptile,[role=button]'); if (!a || e.defaultPrevented && !a.matches('.crow2')) return; a.classList.add('going'); setTimeout(() => a.classList.remove('going'), 650); });

  /* ---------- 外壳传来的话 ---------- */
  const on = {
    back() { if (menu) return X.shutMenu(); if (more()) { $('#ag-more').click(); return held(); } const m = masks().at(-1); if (m) return shut(m); if (talk()) return endTalk(); if (rvOne()) return rvOne().click(); if (X.stepBack) return X.stepBack(); if (wizard && wizard.at > 0) return wizard.go(wizard.at - 1); N.hold(false); N.back(); },
    top() { if (scrollY > 4) scrollTo({ top: 0, behavior: 'smooth' }); else refresh(); },
    insets(i) { X.inset(i); }, resume() { document.dispatchEvent(new Event('visibilitychange')); unread(); offline(); },
    late() { root.classList.add('late'); }, check() { X.check(); }, seen() { if (X.seen) X.seen(); },
  };
  window.AMApp = {
    on: (k, d) => { if (on[k]) on[k](d); },
    again() { N.again(Math.round(scrollY)); },
  };
  const refresh = () => X.reload ? X.reload() : window.AMApp.again();

  /* 画好第一屏：告诉外壳可以滑进来，再回到重读之前的位置 */
  let told = false; const settled = () => !$('main .sk, main .skl') && main.children.length && main.textContent.trim().length > 1;
  /* 首批内容都到了、再安静一小会儿才算；有一样迟迟不来的，至多多等 0.9 秒 */
  let since = 0, again = null; const quiet = () => X.load.n === 0 && performance.now() - X.load.at > 45;
  const ready = () => { if (told || !settled()) return; const now = performance.now(); since = since || now; if (!quiet() && now - since < (tab ? 900 : 40)) { clearTimeout(again); again = setTimeout(ready, 30); return; } told = true; X.load.open = false; const y = N.spot() || 0; if (y) { /* 有几样数字晚到半拍，页面先短一截：撑住高度，位置才不会被夹回去 */ const b = document.body.style; b.minHeight = y + innerHeight + 'px'; setTimeout(() => { const at = scrollY; b.minHeight = ''; if (document.documentElement.scrollHeight < at + innerHeight) { b.minHeight = at + innerHeight + 'px'; scrollTo(0, at); } }, 2500); scrollTo(0, y); } root.classList.add('drawn'); if (X.settle) X.settle(); };
  watch(main, ready); setTimeout(ready, 60); setTimeout(ready, 1500); setTimeout(() => { if (told) return; told = true; X.load.open = false; root.classList.add('drawn'); if (X.settle) X.settle(); }, 6000);

  /* ---------- 下拉刷新：页签页与列表页。内容跟着手往下让，空出来的地方一个细圆环：拉多少画多少，松手转起来，读好了收回去 ---------- */
  if (tab || ['list', 'shop', 'agent', 'item', 'parcels', 'rulings', 'data', 'fees'].includes(PAGE)) {
    const FULL = 58, REST = 46, ROUND = 2 * Math.PI * 9, p = el('div', { class: 'pull', 'aria-hidden': 'true', html: '<svg viewBox="0 0 22 22"><circle cx="11" cy="11" r="9"/><circle cx="11" cy="11" r="9"/></svg>' }), arc = $$('circle', p)[1]; bar.after(p);
    let y0 = null, x0 = 0, d = 0, live = false, off = 0;
    /* smooth：自己走过去，不跟手 */
    const lay = (n, smooth) => { clearTimeout(off); p.classList.toggle('live', !smooth); main.classList.toggle('pulled', true); main.style.transition = smooth ? 'top .24s cubic-bezier(.2,.8,.2,1)' : 'none'; main.style.top = n + 'px'; p.style.top = Math.round(bar.getBoundingClientRect().bottom) + 'px'; p.style.transform = `translate(-50%, ${n / 2 - 11}px)`; p.style.opacity = Math.max(0, Math.min(1, (n - 16) / 20)); if (!n) off = setTimeout(() => { main.classList.remove('pulled'); main.style.top = main.style.transition = ''; p.classList.remove('go'); }, 260); };
    const ring = part => { arc.style.strokeDasharray = ROUND; arc.style.strokeDashoffset = ROUND * (1 - part); }, turn = () => { p.classList.add('go'); ring(.28); };
    X.reload = () => { turn(); lay(REST, true); setTimeout(() => N.again(Math.round(scrollY), true), 180); };
    /* 拉着重读出来的新的一份：接着上一份停的地方，露面之后收回去 */
    if (N.pulled()) { turn(); lay(REST); X.settle = () => setTimeout(() => lay(0, true), 160); }
    addEventListener('touchstart', e => { y0 = scrollY <= 0 && !p.classList.contains('go') && !$('.mask') && e.touches.length === 1 && !e.target.closest('.wmap,.hscroll,.log,.hppanel') ? e.touches[0].clientY : null; x0 = e.touches[0].clientX; d = 0; live = false; }, { passive: true });
    addEventListener('touchmove', e => { if (y0 == null) return; const dy = e.touches[0].clientY - y0, dx = e.touches[0].clientX - x0; if (!live) { if (dy < 8) { if (dy < -4) y0 = null; return; } if (Math.abs(dx) > dy) { y0 = null; return; } live = true; } d = Math.max(0, Math.min(92, dy * .42)); ring(Math.min(1, d / FULL)); lay(d); }, { passive: true });
    const end = () => { if (y0 == null) return; y0 = null; if (!live) return; if (d >= FULL) X.reload(); else lay(0, true); };
    addEventListener('touchend', end); addEventListener('touchcancel', end);
  }

  /* ---------- 没有网络：标题栏下一行说明，连上就收 ---------- */
  const off = el('div', { class: 'offline', role: 'status', hidden: true }, T.offline); bar.after(off);
  const offline = () => { off.hidden = navigator.onLine !== false; }; addEventListener('online', offline); addEventListener('offline', offline); addEventListener('app:offline', offline); offline();

  /* ---------- 未读：底栏上的数字由外壳画 ---------- */
  async function unread() { if (!A.session.token) { N.badge(0, 0); return X.others && X.others({}); } try { const u = await A.api('GET', '/unread'); N.badge(u.buyer || 0, u.seller || 0); if (X.others) X.others(u); } catch (e) { } }
  if (tab) { unread(); setInterval(() => { if (!document.hidden) unread(); }, 30000); }

  /* ---------- 粘贴：链接框里空着时右边一枚「粘贴」 ---------- */
  watch(document.body, () => $$('.paste .pin input').forEach(i => {
    if (i.dataset.p) return; i.dataset.p = '1';
    const k = el('button', { type: 'button', class: 'pastekey', onclick: async () => { const t = await navigator.clipboard.readText().catch(() => ''); if (!t) return i.focus(); i.value = t; i.dispatchEvent(new Event('input', { bubbles: true })); if (A.findLink(t)) i.form.requestSubmit(); else i.focus(); } }, T.paste), show = () => { k.hidden = !!i.value; };
    i.addEventListener('input', show); const w = el('span', { class: 'pinw' }); i.replaceWith(w); w.append(i, k); show();
  }));

  /* ---------- 会话：列表点一行另开一屏 ---------- */
  if (PAGE === 'messages') {
    root.classList.toggle('conv', conv);
    document.addEventListener('click', e => { const a = e.target.closest && e.target.closest('.clist a.crow2'); if (a && !conv) { e.preventDefault(); e.stopPropagation(); N.open(abs(a.getAttribute('href'))); } }, true);
    if (conv) {
      const tell = () => { N.changed(); }; let first = true; watch(main, () => { if (first && $('.log')) { first = false; tell(); } });
      watch(main, () => { const h = $('.chead'); if (!h || h.dataset.m) return; h.dataset.m = '1'; const more = [...h.querySelectorAll(':scope > :not(.back):not(.av):not(.hpic):not(b)')]; acts.replaceChildren(...more); });
    }
  }

  /* ---------- 我的求购：点一条另开一屏；发布页的「取消」就是返回 ---------- */
  if (PAGE === 'mywants') {
    const one = /^#w=/.test(location.hash); root.classList.toggle('conv1', one);
    document.addEventListener('click', e => { const a = e.target.closest && e.target.closest('a.wrow[href^="#w="]'); if (a && !one) { e.preventDefault(); e.stopPropagation(); N.open(abs('my-wants.html' + a.getAttribute('href'))); } }, true);
  }
  if (PAGE === 'wantnew') document.addEventListener('click', e => { if (e.target.closest && e.target.closest('.wsend a.btn')) { e.preventDefault(); e.stopPropagation(); N.back(); } }, true);

  /* 网站里靠地址栏井号分栏的「我的」：每一栏另开一屏 */
  const SECS = /^#(fav|seen|follow|account|notify|security|rules|privacy|shop|terms)$/;
  if ((PAGE === 'me' || PAGE === 'sshop') && tab) document.addEventListener('click', e => { const a = e.target.closest && e.target.closest('a[href^="#"]'); if (a && SECS.test(a.getAttribute('href'))) { e.preventDefault(); e.stopPropagation(); N.open(abs((PAGE === 'me' ? 'me.html' : 'seller-shop.html') + a.getAttribute('href'))); } }, true);
  document.addEventListener('click', e => { const a = e.target.closest && e.target.closest('.langlist a'); if (a) { e.preventDefault(); e.stopPropagation(); store.set('lang', a.lang); N.language(a.lang); } }, true);
  /* 订单与包裹互换：点的那一下，分段键当场换过去；这一页再换上来、或者没换成，外壳说一声 own，键回到自己那一格 */
  const mark = a => $$('.optabs a').forEach(x => x.classList.toggle('on', x === a)); on.own = () => mark($$('.optabs a').find(x => x.pathname === location.pathname));
  document.addEventListener('click', e => { const a = e.target.closest && e.target.closest('.optabs a'); if (!a) return; e.preventDefault(); e.stopPropagation(); mark(a); N.half(a.href); }, true);
  /* 登录后网站会整页重读，应用里也一样；别的几屏由外壳重读 */
  X.post = { abs, headKey, watch, later, acts, title, set wizard(w) { wizard = w; held(); }, get wizard() { return wizard; }, held, refresh, bar };
})();
