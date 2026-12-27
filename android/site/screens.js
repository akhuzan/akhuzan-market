/* 应用里的第四段：几页照手机重排。只动摆法与分步，内容、读数与动作都是网站那一份。 */
(function () {
  'use strict';
  const X = window.AMX, A = window.AM, { N, T, abs, tab } = X, P = X.post, { $, $$, qs, el, icon, S, store, toast, sheetOf, LANG, PAGE, ZONE } = A, main = $('main');
  const row = (k, v, href, f, ic) => el(href ? 'a' : 'button', Object.assign({ class: 'mrow' }, href ? { href } : { type: 'button', onclick: f }), ic ? icon(ic, 22) : null, el('span', { class: 'k' }, k), v ? el('span', { class: 'v' }, v) : null, icon('right', 16));

  const more = sup => el('div', { class: 'mlist' }, sup ? row(S.sup.t, null, 'support.html', null, 'help') : null, row(T.about.t, null, 'about.html', null, 'shield'));

  if (PAGE === 'me' && tab) { $('#me').after(more()); }
  if (PAGE === 'sshop') { $('#sshop').after(more(true)); }
  /* 标题右边放得下的动作搬上去：上架、接单开关 */
  P.watch(main, () => { const h = $('.pagehead.flat', main); if (!h) return; const k = [...h.children].filter(n => n.tagName !== 'H1'); if (k.length) P.acts.replaceChildren(...k); h.classList.add('bare'); });

  /* 卖家地址绑好了、又只有一个：商品与订单两页不再重复说，在「店铺」里管 */
  if (['seller', 'sorders'].includes(PAGE)) P.watch(main, () => { const b = $('#seller .bindrow'), k = $$('#seller .addrs .addr'); const ok = b && b.textContent.includes(S.stLive); if (b) b.classList.toggle('off', ok); const a = $('#seller .addrbar'); if (a) a.classList.toggle('off', ok && k.length === 1 && !$('input', a)); });

  /* 收掉一块：它先淡掉，下面的几块随即滑上来补位，不是一跳 */
  const gone = n => { n.classList.add('gone'); setTimeout(() => { const l = []; for (let x = n; x && x !== main; x = x.parentElement) for (let y = x.nextElementSibling; y; y = y.nextElementSibling) l.push([y, y.getBoundingClientRect().top]); n.remove(); for (const [y, t] of l) { const d = t - y.getBoundingClientRect().top; if (d) y.animate([{ transform: `translateY(${d}px)` }, { transform: 'none' }], { duration: 230, easing: 'cubic-bezier(.2,.8,.2,1)' }); } }, 130); };
  /* ---------- 可以关掉的条带与卡片：关了，这台手机上就不再出现 ---------- */
  const shut = k => store.get('shut', []).includes(k), closing = (k, n) => { n.append(el('button', { type: 'button', class: 'shutx', 'aria-label': S.close, title: S.close, html: A.ICON.x, onclick: () => { store.set('shut', [...new Set([...store.get('shut', []), k])]); gone(n); } })); return n; };

  /* ---------- 第一个页签：代购。最上面是推广条，大卡片与地图之间是四步流程 ---------- */
  if (PAGE === 'agents' && tab) {
    const box = $('#agentspage'), G = S.ag;
    A.loadCatalog().then(() => {
      if (A.locked() && !$('#preview')) { const pv = A.previewUrl(); box.before(el('div', { class: 'previewnote', id: 'preview' }, el('span', {}, S.preview), pv ? el('a', { class: 'btn sm', id: 'enterpreview', href: pv + (LANG === 'zh' ? '/' : `/${LANG}/`) }, S.enterPreview, icon('right', 14)) : null)); }
      if (!shut('promo')) box.before(closing('promo', el('div', { class: 'previewnote canshut', id: 'promonote' }, el('span', {}, S.promoNote), el('a', { class: 'btn sm', href: 'promote.html' }, S.fe.refGo, icon('right', 14)))));
    }, () => { });
    const how = shut('how') ? null : closing('how', el('section', { class: 'howsec canshut', id: 'howsec' }, el('h2', {}, T.howT), el('ol', { class: 'how3' }, G.how.map(([h, t], i, l) => el('li', {}, el('i', {}, String(i + 1)), el('span', {}, el('b', {}, h), t, i === l.length - 1 ? el('a', { class: 'more', href: 'rulings.html' }, S.rulAll, icon('right', 13)) : null))))));
    /* 大卡片：标题在最上，支持的平台在最下 */
    P.watch(box, () => {
      const a = $('.agtop .agask', box); if (!a) return;
      if (!$('.askh1', a)) { const t = G.hero.split('，'); a.prepend(el('h1', { class: 'askh1' }, LANG === 'zh' && t.length === 2 ? [t[0] + '，', el('wbr'), el('span', {}, t[1])] : G.hero)); a.append(el('section', { class: 'takes' }, el('h2', {}, T.takes), el('div', { class: 'plats' }, (A.CAT.platforms || []).slice(0, 9).map(p => el('span', {}, A.platName(p.id))), el('span', { class: 'rest' }, A.platName('other'))))); }
      if (how && a.nextElementSibling !== how && !shut('how')) a.after(how);
    });
  }

  /* 本站没有的，引到代购那边去买 */
  const ebox = (ic, t, sub, ...acts) => el('div', { class: 'empty' }, el('span', { class: 'eic' }, icon(ic, 30)), el('b', {}, t), el('p', {}, sub), el('div', { class: 'acts' }, acts));
  /* ---------- 第二个页签：商品。圆角搜索框，两排分类，推荐与最新。搜索框滚出屏外时，标题栏上出一枚搜索键 ---------- */
  if (PAGE === 'feed') {
    const G = T.goods, hint = el('span', {}), find = () => N.open(P.abs('list.html?find=1&hint=' + encodeURIComponent(hint.textContent)));
    const box = el('button', { type: 'button', class: 'gsearch', id: 'g-search', 'aria-label': T.search, onclick: find }, icon('search', 20), hint), up = P.headKey('search', T.search, find, 'a-search');
    /* 框里的浅灰字每次来换一样 */
    const turn = () => { const l = X.hints().filter(x => x !== hint.textContent); hint.textContent = l[Math.floor(Math.random() * l.length)]; };
    turn(); main.prepend(box); A.loadCatalog().then(turn, () => { }); document.addEventListener('visibilitychange', () => { if (!document.hidden) turn(); });
    up.hidden = true; P.acts.append(up); new IntersectionObserver(l => { up.hidden = l[0].isIntersecting; }, { rootMargin: '-70px 0px 0px' }).observe(box);
    /* 分类：图标在上，字在下，「全部分类」并在一起，正好两排 */
    P.watch($('#cats'), () => { const l = $('#cats .catlist'), all = $('#cats>.cat.all'); if (!l || !all) return; $$('.cat', l).forEach(a => a.prepend(el('span', { class: 'ci', html: A.catIcon(new URL(a.href).searchParams.get('c')) }))); all.prepend(el('span', { class: 'ci', html: A.ICON.grid })); l.append(all); });
    P.watch($('#feed'), () => { const e = $('#feed>.empty:not(:has(.eic))'); if (!e) return; const none = !!A.CAT && !A.CAT.items.length; $('#feedhead').hidden = none; if (none) e.replaceWith(ebox('box', G.none, G.noneS, el('a', { class: 'btn primary', href: 'agents.html' }, G.ask))); });
  }
  /* 换大类、换排序、换小类：旧的先淡下去，新的到了整块淡入，不一件件往外蹦 */
  if (['category', 'list', 'feed', 'shop'].includes(PAGE)) document.addEventListener('click', e => {
    if (!e.target.closest || !e.target.closest('#rail button,.lbar .seg button,.ftabs button,.chips .chip,.seg button')) return; const f = $('main .feed'); if (!f) return;
    f.classList.add(e.target.closest('#rail') ? 'gone' : 'dim'); const back = () => { o.disconnect(); clearTimeout(t); P.later(() => f.classList.remove('gone', 'dim')); }, o = new MutationObserver(back), t = setTimeout(back, 1500); setTimeout(() => o.observe(f, { childList: true }), 0);
  }, true);
  /* 搜不到的：带着刚才的字去请代购 */
  if (PAGE === 'list' && qs.get('q')) P.watch(main, () => { const e = $('#list .empty:not(:has(.eic))'); if (!e) return;
    /* 开着筛选的，先让人改筛选 */
    if ([...new URLSearchParams(location.search).keys()].some(k => !['q', 'sort'].includes(k))) return; $('#list').classList.add('nohit'); const q = qs.get('q').trim(), G = T.goods; e.replaceWith(ebox('search', G.noHit, G.noHitS, el('button', { type: 'button', class: 'btn primary', id: 'ask-agent', onclick: () => { A.draft.set('req', { links: [{ spec: q }] }); N.open(P.abs('request.html')); } }, G.askThis))); });

  /* ---------- 订单：买家地址平时不用改，收在右上角 ---------- */
  if (PAGE === 'orders') {
    const root = document.documentElement; root.classList.add('addrfold');
    P.acts.append(P.headKey('plus', T.orders.find, () => { root.classList.toggle('addrfold'); scrollTo({ top: 0, behavior: 'smooth' }); }));
    /* 一张单也没有时，说清楚订单怎么来，不先摆一个要人填地址的框 */
    P.watch(main, () => { const pg = $('.opage'), had = $('#ono'); if (!pg) return; const none = !store.get('buyers', []).length && !store.get('pending', []).length; if (!none) return had && had.remove(); if (had) return;
      const O = T.orders, inn = !!A.session.token; pg.before(el('div', { class: 'empty', id: 'ono' }, el('span', { class: 'eic' }, icon('orders', 30)), el('b', {}, O.none), el('p', {}, O.noneS), el('div', { class: 'acts' }, inn ? null : el('button', { type: 'button', class: 'btn', onclick: () => A.openLogin() }, S.login), el('button', { type: 'button', class: 'btn primary', onclick: () => N.open(abs('index.html')) }, O.go)))); });
  }

  if (PAGE === 'messages') P.watch(main, () => { const e = $('#messages > .empty'); if (e && !$('.eic', e)) e.prepend(el('span', { class: 'eic' }, icon('chat', 30))); });

  /* ---------- 做代购：通过之后，声明与运费表收成两条，点开再改 ---------- */
  if (PAGE === 'sagent') {
    const open = {};
    P.watch($('#sagent'), () => {
      const pg = $('.agpage > div'); if (!pg) return; const secs = [...pg.children].filter(n => n.matches('section.sec') && ($('h2', n) || {}).textContent !== S.ag.reqsT && !$('.lrow.rq', n)), done = !!$('#ag-scope-now');
      secs.forEach((s, i) => { if (s.dataset.f != null) return; s.dataset.f = i; const h = $('h2', s); if (!h) return; s.classList.toggle('fold', done && !open[i]); if (!done) return; h.classList.add('fh'); h.append(icon('right', 18)); h.onclick = () => { open[i] = !open[i]; s.classList.toggle('fold', !open[i]); N.keep(Object.values(open).some(Boolean)); if (open[i]) P.later(() => h.scrollIntoView({ behavior: 'smooth', block: 'start' })); }; });
    });
  }

  /* ---------- 上架：一屏一件事 ---------- */
  if (PAGE === 'sell') P.watch(main, () => {
    const f = $('#sellform'); if (!f || f.dataset.w || !$('.netck,.nets label,#f-nets input', f)) return; f.dataset.w = '1'; N.keep(true);
    const of = q => { const n = $(q, f); return n && (n.closest('.field') || n); }, put = (i, ...qs) => qs.forEach(q => { const n = typeof q === 'string' ? of(q) : q; if (n) n.dataset.step = i; });
    const kids = [...f.children], g3 = kids.find(k => k.matches('.grid3')), g2 = kids.find(k => k.matches('.grid2'));
    kids.forEach(k => { k.dataset.step = '4'; });
    put(0, '#fw-how', '#f-img', '#f-name', '#f-cat', '#f-source'); const src = $('#f-source'); if (src) src.dataset.step = 0;
    put(1, '#f-price', $('#f-varslot') || $('[id^=gopt]', f), '#f-from', '#fw-from', $('#f-freightslot')); put(2, '#f-desc', '#f-termslot', '#fw-del', '#f-del', '#f-digslot'); put(3, '#f-dd', '#f-cd', '#f-far', '#f-open', '#f-phased', '#tiers');
    if (g3) g3.dataset.step = '1 3'; if (g2) g2.dataset.step = 4; if (g3) g3.classList.add('split');
    /* 网站在表里插进来的几块没有编号：跟着它前面那一块走 */
    let last = '0'; kids.forEach(k => { if (k.dataset.step === '4' && !k.matches('.grid2,.out,.pkgout,#pubwatch,.gnotice') && !$('#f-nets', k)) k.dataset.step = last.split(' ')[0]; else last = k.dataset.step; });
    const n = T.step.sell.length, head = el('div', { class: 'whead' }, el('div', { class: 'wbar' }, el('i')), el('div', { class: 'wt' }, el('b'), el('span'))), prev = el('button', { type: 'button', class: 'btn lg', onclick: () => w.go(w.at - 1) }, T.step.prev), next = el('button', { type: 'button', class: 'btn primary lg', onclick: () => w.go(w.at + 1) }, T.step.next), foot = el('div', { class: 'wfoot' }, prev, next);
    f.before(head); document.body.append(foot); document.documentElement.classList.add('wiz');
    const w = { at: 0, go(i, quiet) { i = Math.max(0, Math.min(n - 1, i)); const fwd = i >= w.at; w.at = i; for (const e of $$('[data-step]', f)) e.classList.toggle('off', !e.dataset.step.split(' ').includes(String(i))); $('.wbar i', head).style.width = (i + 1) / n * 100 + '%'; $('.wt b', head).textContent = T.step.sell[i]; $('.wt span', head).textContent = T.step.of(i + 1, n); prev.hidden = !i; next.hidden = i === n - 1; const as = $('.sell .aside'); if (as) as.classList.toggle('off', i !== n - 1); if (!quiet) { scrollTo(0, 0); f.animate([{ opacity: .3, transform: `translateX(${(fwd ? 1 : -1) * (LANG === 'ar' ? -1 : 1) * 26}px)` }, { opacity: 1, transform: 'none' }], { duration: 200, easing: 'cubic-bezier(.2,.8,.2,1)' }); } P.held(); } };
    P.wizard = w; w.go(0, true);
    /* 核对时发现哪一格没填好，翻到那一步 */
    new MutationObserver(() => { const e = $('.err.on', f), s = e && e.closest('[data-step]'); if (!s) return; let k = s, i = NaN; while (k && k !== f) { if (k.dataset.step && !k.dataset.step.includes(' ')) { i = +k.dataset.step; break; } k = k.parentElement; } if (!isNaN(i) && i !== w.at) { w.go(i); P.later(() => e.scrollIntoView({ block: 'center' })); } }).observe(f, { subtree: true, attributes: true, attributeFilter: ['class'] });
  });
  if (PAGE === 'request') document.addEventListener('input', () => N.keep(true), { once: true });

  /* 从别的应用分享进来：文字里有链接的认出来，没有的当作描述；图片直接放进第一件 */
  if (PAGE === 'request' && /shared=/.test(location.search)) (async () => {
    let d; try { d = JSON.parse(N.shared()); } catch (e) { return; } history.replaceState(null, '', location.pathname); if (!d.text && !d.images.length) return;
    try { await A.loadCatalog(); } catch (e) { }
    const link = A.findLink(d.text || ''), p = link && A.platformOfUrl(link), files = d.images.map((x, i) => new File([Uint8Array.from(atob(x.data), c => c.charCodeAt(0))], `s${i}.jpg`, { type: x.mime }));
    A.draft.set('req', { links: [Object.assign({ spec: link ? '' : (d.text || '').trim().slice(0, 200) }, link ? { link, platform: p ? p.id : 'other' } : {})], country: A.pl.place.get() || undefined });
    if (files.length) X.sharedFiles = files; location.reload(); try { sessionStorage.setItem('am.sharedPics', JSON.stringify(d.images)); } catch (e) { }
  })();
  if (PAGE === 'request') { let l = null; try { l = JSON.parse(sessionStorage.getItem('am.sharedPics') || 'null'); } catch (e) { } if (l) { sessionStorage.removeItem('am.sharedPics'); let done = false; P.watch(main, () => { const i = $('.reqitem input[type=file]'); if (!i || done) return; done = true; const t = new DataTransfer(); l.forEach((x, k) => t.items.add(new File([Uint8Array.from(atob(x.data), c => c.charCodeAt(0))], `s${k}.jpg`, { type: x.mime }))); i.files = t.files; i.dispatchEvent(new Event('change')); }); } }

  /* 去钱包签名时应用被系统收走了：回来落在这一页，接着把登录做完 */
  if (PAGE === 'signin' && A.qs.get('wallet')) (async () => {
    const b = await X.openBack(A.qs); history.replaceState(null, '', location.pathname);
    try { if (!b || !b.login) throw 0; await X.walletLogin(b.r); N.changed(); N.replace(abs('me.html')); } catch (e) { toast(T.wl.bad); }
  })();

  if (PAGE === 'start') { $$('[data-k="agent"],[data-goagent]').forEach(n => n.remove()); const g = $$('.guide[data-k="buyer"] .gstep')[2]; if (g) $('p', g).textContent = T.guideEv; $$('.guide .acts:empty').forEach(n => n.remove()); }

  /* ---------- 通知：手机自己的通知排第一 ---------- */
  if (PAGE === 'me') P.watch(main, () => {
    const b = $('#nt-box'); if (!b || b.dataset.m) return; b.dataset.m = '1'; const first = $('#nt-push', b); const old = first && first.closest('.row'), V = T.nt; if (!old) return;
    const val = el('span', { class: 'v' }), r = el('div', { class: 'row' }, el('span', { class: 'k' }, V.t), val), hint = el('p', { class: 'note' }, V.hint); old.replaceWith(r); b.after(hint);
    const st = () => JSON.parse(N.notifyState());
    const paint = () => { const s = st(), on = !!s.device && s.allowed; val.replaceChildren(el('span', { class: on ? '' : 'faint' }, on ? V.on : s.device ? V.denied : V.off), el('button', { type: 'button', class: 'btn sm' + (on ? '' : ' primary'), id: 'nt-app', onclick: () => on ? turnOff() : (X.notified = ok => { if (ok) turnOn(); else paint(); }, N.notifyAsk()) }, on ? V.turnOff : s.device ? V.set : V.turnOn)); };
    const turnOn = async () => { try { const s = st(); const x = await A.api('POST', '/me/app', Object.assign({ lang: LANG }, s.device ? { was: s.device } : {})); N.notifyOn(x.device); } catch (e) { toast(S.netErr); } setTimeout(paint, 60); };
    const turnOff = async () => { const s = st(); try { await A.api('DELETE', '/me/app', { device: s.device }); } catch (e) { return toast(S.netErr); } N.notifyOff(); setTimeout(paint, 60); };
    X.notified = ok => { if (ok && st().device) paint(); }; paint();
  });

  /* ---------- 帮助与关于 ---------- */
  if (PAGE === 'about') {
    const B = T.about, K = A.pl.APK, host = $('#about'), sell = N.role() === 'seller', group = (t, ...rows) => el('section', { class: 'mgroup' }, el('h2', {}, t), el('div', { class: 'mlist' }, rows));
    const ver = el('span', { class: 'v' }), up = el('button', { type: 'button', class: 'mrow', onclick: () => check(true) }, el('span', { class: 'k' }, B.check), ver, icon('right', 16)); let fresh = null;
    async function check(say) { ver.textContent = ''; try { const r = await (await fetch('/app/latest.json', { cache: 'no-store' })).json(); fresh = r.code > N.code() ? r : null; } catch (e) { if (say) toast(S.netErr); return; } ver.textContent = fresh ? B.fresh(fresh.name) : B.newest; ver.classList.toggle('hot', !!fresh); if (fresh && say) update(fresh); }
    host.replaceChildren(
      group(B.help, sell ? null : row(B.guideB, null, 'start.html'), sell ? row(B.guideS, null, 'seller-start.html') : null, row(B.faq, null, sell ? 'seller-start.html#faq' : 'start.html#faq'), row(S.sup.t, null, 'support.html')),
      group(B.rules, row(B.covenant, null, A.GUILD_SITE + 'covenant.html'), row(B.fees, null, 'fees.html'), row(B.rulings, null, 'rulings.html'), row(B.legal, null, 'legal.html'), row(B.data, null, 'data.html')),
      group(B.app, row(B.lang, { zh: '简体中文', en: 'English', es: 'Español', ar: 'العربية', fr: 'Français', id: 'Bahasa Indonesia' }[LANG], null, langSheet), el('button', { type: 'button', class: 'mrow', onclick: () => N.hasEravon() ? N.eravon('eravon://') : X.installSheet(null) }, el('span', { class: 'k' }, B.eravon), el('span', { class: 'v' }, N.hasEravon() ? B.installed : B.install), icon('right', 16)), up, row(B.market, 'akhuzanmarket.xyz', 'https://akhuzanmarket.xyz/?web=1', null)),
      el('p', { class: 'aver' }, `${A.BRAND} ${B.ver(N.version())}`));
    host.addEventListener('click', e => { const a = e.target.closest('a[href^="https://akhuzanmarket.xyz"]'); if (a) { e.preventDefault(); e.stopPropagation(); N.outside(a.href); } }, true);
    check(false);
  }
  function langSheet() { const sh = sheetOf(T.about.lang, el('div', { class: 'optlist' }, [['zh', '简体中文'], ['en', 'English'], ['es', 'Español'], ['ar', 'العربية'], ['fr', 'Français'], ['id', 'Bahasa Indonesia']].map(([k, t]) => el('button', { type: 'button', class: 'opt', lang: k, onclick: () => { if (k === LANG) return sh.close(); store.set('lang', k); N.language(k); } }, el('b', {}, t), k === LANG ? icon('check', 20) : null)))); }
  /* 本应用的新版：与装 Eravon 同一条路 */
  function update(r) {
    const V = T.ev, say = el('p', { class: 'instate', role: 'status' }), bar = el('i'), box = el('div', {}, el('p', { class: 'lead' }, T.about.fresh(r.name)), el('div', { class: 'inbar', hidden: true }, bar), say), mb = n => Math.max(1, Math.round(n / 1048576));
    const go = el('button', { type: 'button', class: 'btn primary lg copy', onclick: () => { N.install('self', r.url, r.sha256, String(r.size)); look(); } }, V.get(mb(r.size))), sh = sheetOf(T.updT, box, go);
    function look() { if (!sh.mask.isConnected) return; const s = JSON.parse(N.installState('self')), busy = s.s === 'get'; $('.inbar', box).hidden = !busy; if (busy) bar.style.width = Math.min(100, s.got / (s.size || 1) * 100) + '%'; say.textContent = busy ? V.dl(mb(s.got), mb(r.size)) : ({ ok: V.chk, allow: V.allow, ask: V.ask, net: V.net, bad: V.bad, no: V.no })[s.s] || ''; go.disabled = busy; if (['net', 'allow', 'no', 'ask'].includes(s.s)) go.textContent = V.again; setTimeout(look, 400); }
  }

  /* ---------- 第一次打开：选要做什么 ---------- */
  if (PAGE === 'hello') {
    /* 所在地先按手机的时区猜好，不对就点开改；选了要做什么才记下 */
    let at = A.pl.region.get() || A.pl.guess(); const place = A.pl.placeBtn({ id: 'hello-at', value: () => at, home: true, onpick: c => { at = c; } });
    const met = async k => { if (at !== A.pl.region.get()) await A.pl.region.set(at); N.met(k); };
    const card = (k, ic, t, s) => el('button', { type: 'button', class: 'rolecard', onclick: () => met(k) }, el('span', { class: 'ri' }, icon(ic, 26)), el('span', { class: 'rt' }, el('b', {}, t), el('small', {}, s)), icon('right', 18));
    P.title.textContent = ''; const back = $('.aback'); if (back) back.remove(); P.acts.replaceChildren(el('button', { type: 'button', class: 'langkey', onclick: langSheet }, icon('globe', 18), { zh: '中文', en: 'English', es: 'Español', ar: 'العربية', fr: 'Français', id: 'Indonesia' }[LANG]));
    $('#hello').replaceChildren(el('div', { class: 'helloseal', html: '<svg viewBox="0 0 32 32" aria-hidden="true"><path d="M27.83 22.29A13.4 13.4 0 0 1 19.01 29.06M12.99 29.06A13.4 13.4 0 0 1 4.17 22.29M2.94 12.99A13.4 13.4 0 0 1 12.99 2.94M19.01 2.94A13.4 13.4 0 0 1 29.06 12.99M2.6 18.2L10.6 15L16 8.6L21.4 15L29.4 18.2"/></svg>' }),
      el('h2', { class: 'hellot' }, S.ag.hero), el('p', { class: 'lead' }, T.hello.s), el('div', { class: 'helloat' }, el('span', {}, A.pl.T.mine), place), el('p', { class: 'hellog' }, T.hello.go),
      card('buyer', 'bag', T.role.buy, T.role.buyS), card('seller', 'shop', T.role.sell, T.role.sellS), card('promote', 'link', T.role.promote, T.role.promoteS));
  }
})();
