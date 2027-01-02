/* 套在每一页上的第四段：几页照手机重排。只动摆法与分步，内容、读数与动作都是网站那一份。 */
(function () {
  'use strict';
  const X = window.AMX, A = window.AM, { N, T, abs, tab } = X, P = X.post, { $, $$, qs, el, icon, S, store, toast, sheetOf, LANG, PAGE, ZONE } = A, main = $('main');
  const row = (k, v, href, f, ic) => el(href ? 'a' : 'button', Object.assign({ class: 'mrow' }, href ? { href } : { type: 'button', onclick: f }), ic ? icon(ic, 22) : null, el('span', { class: 'k' }, k), v ? el('span', { class: 'v' }, v) : null, icon('right', 16));

  const seal = () => el('div', { class: 'helloseal', html: '<svg viewBox="0 0 32 32" aria-hidden="true"><path d="M27.83 22.29A13.4 13.4 0 0 1 19.01 29.06M12.99 29.06A13.4 13.4 0 0 1 4.17 22.29M2.94 12.99A13.4 13.4 0 0 1 12.99 2.94M19.01 2.94A13.4 13.4 0 0 1 29.06 12.99M2.6 18.2L10.6 15L16 8.6L21.4 15L29.4 18.2"/></svg>' });
  /* 「我的」与「店铺」最下面的两组：这台手机上的两样设置，再是客服、帮助与关于 */
  const LANGN = { zh: '简体中文', en: 'English', es: 'Español', ar: 'العربية', fr: 'Français', id: 'Bahasa Indonesia' }, list = (...rows) => el('div', { class: 'mlist' }, rows);
  const more = () => {
    return [list(row(T.about.lang, LANGN[LANG], null, langSheet)), list(row(S.sup.t, null, 'support.html'), row(T.about.help, null, 'help.html'), row(T.about.t, null, 'about.html'))];
  };

  if (PAGE === 'me' && tab) $('#me').after(...more());
  if (PAGE === 'sshop' && tab) $('#sshop').after(...more());
  /* 求购：条数跟在推荐与最新后面 */
  if (['seller', 'wants'].includes(PAGE)) P.watch(main, () => { const c = $('.wtop .cnt'), f = $('#w-fbtn'); if (!c || !f) { const n = $('.wone .cnt'); /* 写不下的，条数不写 */ if (n) n.style.visibility = n.scrollWidth > n.clientWidth ? 'hidden' : ''; return; } f.before(c); });
  /* 标题右边放得下的动作搬上去：上架、接单开关 */
  /* 标题栏上的「发布求购」，各页同一枚 */
  const postKey = id => el('a', { class: 'btn sm primary', id, href: 'want-new.html', 'aria-label': A.wants.T.post }, icon('plus', 15), el('span', {}, T.goods.post));
  /* 买家区的求购页：「发布求购」在标题栏上 */
  if (PAGE === 'wants') P.watch(main, () => { const k = $('.wtop #w-post'); if (k) { k.remove(); P.acts.replaceChildren(postKey('w-post')); } });
  /* 我的求购：标题栏只放「发布求购」，「全部求购」是清单上面的一行 */
  if (PAGE === 'mywants') P.watch(main, () => { const a = $('.pagehead #w-all', main); if (!a) return; const h = a.closest('.pagehead'); a.className = 'oshort one'; a.replaceChildren(el('div', { class: 'oh' }, el('b', {}, a.textContent), icon('right', 14))); h.after(a); const w = $('.wown', h); if (w) w.replaceWith(postKey('w-new')); });
  if (PAGE !== 'judge') P.watch(main, () => { const h = $('.pagehead.flat', main); if (!h) return; const k = [...h.children].filter(n => n.tagName !== 'H1'); if (k.length) P.acts.replaceChildren(...k); h.classList.add('bare'); });

  /* 卖家地址绑好了、又只有一个：商品与订单两页不再重复说，在「店铺」里管 */
  if (['sitems', 'sorders'].includes(PAGE)) P.watch(main, () => { const b = $('#seller .bindrow'), k = $$('#seller .addrs .addr'); const ok = b && b.textContent.includes(S.stLive); if (b) b.classList.toggle('off', ok); const a = $('#seller .addrbar'); if (a) a.classList.toggle('off', ok && k.length === 1 && !$('input', a)); });

  /* 收掉一块：它先淡掉，下面的几块随即滑上来补位，不是一跳 */
  const gone = n => { n.classList.add('gone'); setTimeout(() => { const l = []; for (let x = n; x && x !== main; x = x.parentElement) for (let y = x.nextElementSibling; y; y = y.nextElementSibling) l.push([y, y.getBoundingClientRect().top]); n.remove(); for (const [y, t] of l) { const d = t - y.getBoundingClientRect().top; if (d) y.animate([{ transform: `translateY(${d}px)` }, { transform: 'none' }], { duration: 230, easing: 'cubic-bezier(.2,.8,.2,1)' }); } }, 130); };
  /* ---------- 可以关掉的条带与卡片：关了，这台手机上就不再出现 ---------- */
  const shut = k => store.get('shut', []).includes(k), closing = (k, n) => { n.append(el('button', { type: 'button', class: 'shutx', 'aria-label': S.close, title: S.close, html: A.ICON.x, onclick: () => { store.set('shut', [...new Set([...store.get('shut', []), k])]); gone(n); } })); return n; };

  /* 订单与包裹两页末尾的流程卡 */
  if (['orders', 'parcels'].includes(PAGE)) P.watch(main, () => { const n = $('.oside .ocardinfo'), k = 'flow-' + PAGE; if (!n || n.classList.contains('gone')) return; if (shut(k)) n.parentElement.remove(); else if (!$('.shutx', n)) { n.classList.add('canshut'); closing(k, n); } });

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
    up.hidden = true; P.acts.append(up, postKey('g-post')); new IntersectionObserver(l => { up.hidden = l[0].isIntersecting; }, { rootMargin: '-70px 0px 0px' }).observe(box);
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
    if ([...new URLSearchParams(location.search).keys()].some(k => !['q', 'sort'].includes(k))) return; $('#list').classList.add('nohit'); const q = qs.get('q').trim(), G = T.goods; e.replaceWith(ebox('search', G.noHit, G.noHitS, el('button', { type: 'button', class: 'btn primary', id: 'ask-agent', onclick: () => { A.draft.set('req', { links: [{ spec: q }] }); N.open(P.abs('request.html')); } }, G.askThis), el('a', { class: 'btn', id: 'want-it', href: 'want-new.html?q=' + encodeURIComponent(q) }, A.wants.T.wantIt(q)))); });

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
      /* 「修改声明」：表单收着的先展开 */
      const ed = $('#ag-edit'); if (ed && !ed.dataset.m) { ed.dataset.m = '1'; ed.addEventListener('click', e => { const h = $('#ag-decl.fold .fh'); if (h) { e.stopImmediatePropagation(); h.click(); } }, true); }
      secs.forEach((s, i) => { if (s.dataset.f != null) return; s.dataset.f = i; const h = $('h2', s); if (!h) return; s.classList.toggle('fold', done && !open[i]); if (!done) return; h.classList.add('fh'); h.append(icon('right', 18)); h.onclick = () => { open[i] = !open[i]; s.classList.toggle('fold', !open[i]); N.keep(Object.values(open).some(Boolean)); if (open[i]) P.later(() => h.scrollIntoView({ behavior: 'smooth', block: 'start' })); }; });
    });
  }

  /* ---------- 上架：一屏一件事 ---------- */
  if (PAGE === 'sell') P.watch(main, () => {
    const f = $('#sellform'); if (!f || f.dataset.w || !$('.netck,.nets label,#f-nets input', f)) return; f.dataset.w = '1'; N.keep(true);
    /* 每一步放哪几块。网站的「条款」一段太长，拆在两步里：模板、发货与期限在前，退款与说明在后。网站在表里插进来的没有编号，跟着它前面那一块走 */
    const sec = $('#fw-terms', f), put = [['#fw-how', '#f-img', '#f-name', '#f-cat', '#f-source'], ['#f-desc', '#f-digslot', '#f-varslot', '[id^=gopt]', '#f-price', '#f-phased'], ['#fw-tpl', '#fw-from', '#f-freightslot', '#fw-times', '#f-open'], ['#tiers', '#f-termslot', '#fw-del'], ['#f-nets', '#f-ref', '#fw-keep', '#f-again', '.out', '.pkgout', '#pubwatch']];
    const parts = () => [...f.children].flatMap(k => k === sec ? [...sec.children].filter(x => x.tagName !== 'H2') : [k]);
    const mark = () => { const kids = parts(); put.forEach((qs, i) => qs.forEach(q => kids.forEach(k => { if (k.dataset.step == null && (k.matches(q) || $(q, k))) k.dataset.step = i; }))); let last = '0'; kids.forEach(k => { if (k.dataset.step == null) k.dataset.step = last; else last = k.dataset.step; }); }; mark();
    const n = T.step.sell.length, head = el('div', { class: 'whead' }, el('div', { class: 'wbar' }, el('i')), el('div', { class: 'wt' }, el('b'), el('span'))), prev = el('button', { type: 'button', class: 'btn lg', onclick: () => w.go(w.at - 1) }, T.step.prev), next = el('button', { type: 'button', class: 'btn primary lg', onclick: () => w.go(w.at + 1) }, T.step.next), foot = el('div', { class: 'wfoot' }, prev, next);
    f.before(head); document.body.append(foot); document.documentElement.classList.add('wiz');
    const w = { at: 0, go(i, quiet) { i = Math.max(0, Math.min(n - 1, i)); const fwd = i >= w.at; w.at = i; for (const e of $$('[data-step]', f)) e.classList.toggle('off', +e.dataset.step !== i); $('.wbar i', head).style.width = (i + 1) / n * 100 + '%'; $('.wt b', head).textContent = T.step.sell[i]; $('.wt span', head).textContent = T.step.of(i + 1, n); prev.hidden = !i; next.hidden = i === n - 1; const as = $('.sell .aside'); if (as) as.classList.toggle('off', i !== n - 1); if (!quiet) { scrollTo(0, 0); f.animate([{ opacity: .3, transform: `translateX(${(fwd ? 1 : -1) * (LANG === 'ar' ? -1 : 1) * 26}px)` }, { opacity: 1, transform: 'none' }], { duration: 200, easing: 'cubic-bezier(.2,.8,.2,1)' }); } P.held(); } };
    P.wizard = w; w.go(0, true);
    /* 晚一点才插进来的几块（修改旧商品时顶上那一条）也归到一步里 */
    const more = new MutationObserver(() => { if (parts().some(k => k.dataset.step == null)) { mark(); w.go(w.at, true); } }); more.observe(f, { childList: true }); more.observe(sec, { childList: true });
    /* 核对时发现哪一格没填好，翻到那一步，只翻一次：红字还在，人要去别的步也由人 */
    let ask = 0; f.addEventListener('click', e => { if (e.target.closest('#dl')) ask = Date.now(); }, true);
    new MutationObserver(l => {
      const e = $('.err.on', f), s = e && e.closest('[data-step]'); if (!s) return;
      if (Date.now() - ask > 3000 && !l.some(r => r.target.matches('.err.on') && !/\bon\b/.test(r.oldValue || ''))) return;
      ask = 0; const i = +s.dataset.step; if (i !== w.at) { w.go(i); P.later(() => e.scrollIntoView({ block: 'center' })); }
    }).observe(f, { subtree: true, attributes: true, attributeOldValue: true, attributeFilter: ['class'] });
  });
  if (['request', 'wantnew'].includes(PAGE)) document.addEventListener('input', () => N.keep(true), { once: true });

  /* ---------- 开店：推广链接打开的那一页，三步接在一处。返回键在几步之间退，退完才离开 ----------
     有了账号，底下那一边就换成卖家；没注册的退出去，还是原来的样子 */
  if (PAGE === 'join') {
    const trail = [], stepOf = () => $('#op-shop') ? 'shop' : $('#op-list') ? 'list' : ''; let joined = false;
    /* 网页用地址栏记走到第几步，这里记在手边：同一屏里不留一串历史 */
    history.pushState = (a, b, url) => { const k = stepOf(); if (k) trail.push(k); history.replaceState(a, b, url); sync(); };
    const sync = () => { X.stepBack = trail.length ? () => { const k = trail.pop(); history.replaceState(null, '', '#' + k); dispatchEvent(new PopStateEvent('popstate')); scrollTo(0, 0); sync(); } : null; P.held(); };
    const tongue = el('button', { type: 'button', class: 'langkey', id: 'op-lang', onclick: langSheet }, icon('globe', 18), LANGN[LANG].replace('简体', '').replace('Bahasa ', ''));
    P.watch(main, () => { const k = stepOf(); if (k && !joined) { joined = true; N.joined(); } if (k) tongue.remove(); else if ($('.opform') && !tongue.isConnected) P.acts.append(tongue); });
    /* 去办完一步回来，或从 Eravon、电脑上办完再打开：重读做到了哪一步 */
    const again = () => { if (!document.hidden) dispatchEvent(new Event('focus')); }; X.seen = again; document.addEventListener('visibilitychange', again);
  }

  /* ---------- 帮助 ---------- */
  if (PAGE === 'help') {
    const B = T.about, g = N.side() === 'seller' ? 'seller-start.html' : 'start.html';
    $('#help').replaceChildren(list(row(g === 'start.html' ? B.guideB : B.guideS, null, g), row(B.faq, null, g + '#faq')),
      el('section', { class: 'mgroup' }, el('h2', {}, B.rules), list(row(B.covenant, null, A.GUILD_SITE + 'covenant.html'), row(B.fees, null, 'fees.html'), row(B.rulings, null, 'rulings.html'))));
  }

  /* ---------- 关于 ---------- */
  if (PAGE === 'about') {
    const B = T.about;
    $('#about').replaceChildren(el('div', { class: 'ahead' }, seal(), el('b', {}, A.BRAND), el('span', { class: 'aver', dir: 'ltr' }, location.host)), list(row(B.legal, null, 'legal.html'), row(B.data, null, 'data.html')));
  }
  /* 选好先收起来，新的一种语言在原处浮现 */
  function langSheet() { const sh = sheetOf(T.about.lang, el('div', { class: 'optlist' }, Object.entries(LANGN).map(([k, t]) => el('button', { type: 'button', class: 'opt', lang: k, onclick: () => { sh.close(); if (k === LANG) return; store.set('lang', k); N.language(k); } }, el('b', {}, t), k === LANG ? icon('check', 20) : null)))); }

  /* ---------- 第一次打开：选要做什么 ---------- */
  if (PAGE === 'hello') {
    /* 所在地先按手机的时区猜好，不对就点开改；选了要做什么才记下 */
    let at = A.pl.region.get() || A.pl.guess(); const place = A.pl.placeBtn({ id: 'hello-at', value: () => at, home: true, onpick: c => { at = c; } });
    const met = async k => { if (at !== A.pl.region.get()) await A.pl.region.set(at); N.met(k); };
    const card = (k, ic, t, s) => el('button', { type: 'button', class: 'rolecard', onclick: () => met(k) }, el('span', { class: 'ri' }, icon(ic, 26)), el('span', { class: 'rt' }, el('b', {}, t), el('small', {}, s)), icon('right', 18));
    P.title.textContent = ''; const back = $('.aback'); if (back) back.remove(); P.acts.replaceChildren(el('button', { type: 'button', class: 'langkey', onclick: langSheet }, icon('globe', 18), { zh: '中文', en: 'English', es: 'Español', ar: 'العربية', fr: 'Français', id: 'Indonesia' }[LANG]));
    $('#hello').replaceChildren(seal(),
      el('h2', { class: 'hellot' }, S.ag.hero), el('p', { class: 'lead' }, T.hello.s), el('div', { class: 'helloat' }, el('span', {}, A.pl.T.mine), place), el('p', { class: 'hellog' }, T.hello.go),
      card('buyer', 'bag', T.role.buy, T.role.buyS), card('seller', 'shop', T.role.sell, T.role.sellS), card('promote', 'link', T.role.promote, T.role.promoteS));
    /* 打开与换语言时，整屏从上到下铺开，先是轮廓，内容随后显实。上面还盖着旧的一屏或启动图标，等外壳说露出来了再开始；一直没说，稍等一下也开始 */
    if (!matchMedia('(prefers-reduced-motion:reduce)').matches) unfold($('#hello'));
  }
  function unfold(host) {
    if (!window.CSS || !CSS.registerProperty) return;
    try { CSS.registerProperty({ name: '--w', syntax: '<percentage>', inherits: true, initialValue: '0%' }); } catch (e) { }
    /* --w 是铺到了哪里。内容：前沿之后先是浅影，再往上显实；线：只在前沿后面的一段看得见 */
    const NS = 'http://www.w3.org/2000/svg', box = host.parentElement, veil = (n, g) => { n.style.webkitMaskImage = n.style.maskImage = `linear-gradient(to bottom,${g})`; }, stop = (c, d) => `${c} calc(var(--w) - ${d}%)`;
    box.classList.add('unfold'); veil(host, [stop('#000', 58), stop('rgba(0,0,0,.13)', 32), stop('rgba(0,0,0,.13)', 18), stop('transparent', 0)]);
    let on = false; const draw = () => {
      if (on) return; on = true; const at = box.getBoundingClientRect(), pen = document.createElementNS(NS, 'svg'); pen.setAttribute('class', 'pen'); pen.setAttribute('aria-hidden', 'true');
      Object.assign(pen.style, { top: host.offsetTop + 'px', height: host.offsetHeight + 'px' }); const top = host.getBoundingClientRect().top;
      for (const e of $$('.helloseal,.pbtn,.rolecard,.rolecard .ri', host)) { const b = e.getBoundingClientRect(), r = document.createElementNS(NS, 'rect'), c = Math.min(parseFloat(getComputedStyle(e).borderTopLeftRadius) || 0, b.height / 2); for (const [k, v] of Object.entries({ x: b.left - at.left + .5, y: b.top - top + .5, width: b.width - 1, height: b.height - 1, rx: c })) r.setAttribute(k, v); pen.append(r); }
      veil(pen, [stop('transparent', 60), stop('#000', 34), stop('#000', 16), stop('transparent', 0)]); box.append(pen);
      box.animate([{ '--w': '0%' }, { '--w': '160%' }], { duration: 2500, easing: 'cubic-bezier(.35,.1,.45,1)', fill: 'both' }).finished.catch(() => { }).then(() => { pen.remove(); host.style.webkitMaskImage = host.style.maskImage = ''; box.classList.remove('unfold'); box.getAnimations().forEach(a => a.cancel()); });
    };
    X.seen = draw; const drawn = () => document.documentElement.classList.contains('drawn'), wait = () => setTimeout(drawn() ? draw : wait, drawn() ? 1200 : 80); wait();
  }
})();
