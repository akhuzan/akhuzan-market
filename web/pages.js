/* 圣山市场 · 各页：首页、分类、列表、商品、店铺。其余页在 pages2.js。 */
(function () {
  'use strict';
  const A = window.AM;
  const { $, $$, qs, B, PAGE, ROOT, LANG, EN, DL, S, ICON, catIcon, el, icon, short, num, toast, store, fmtTime, dur, isIOS, isMobile, copyText, avatarOf, crow, emptyState, segOf, sheetOf,
    L, sellerOf, shopOf, catOf, catName, subOf, subName, chainOf, netName, prefChain, scan, netSeg, img, staged, fundAvail, BRAND, card, feedInto, skeleton } = A;
  const fail = host => host.replaceChildren(emptyState(S.loadErr));

  /* ---------- 代购入口：粘贴链接的框、支持的平台、三步 ---------- */
  function dgHero(host, go) {
    if (!host) return;
    const G = S.ag, ps = (A.CAT.platforms || []).filter(p => p.id !== 'other'), where = el('div', { class: 'whereto', id: 'whereto' }); A.pl.homeEntry(where);
    host.replaceChildren(
      el('div', { class: 'dgmain' }, el('div', { class: 'dgtop' }, el('div', {}, el('h1', {}, G.hero), el('p', {}, G.heroSub),
        A.pasteBox(go || (() => { location.href = 'request.html'; }), true),
        el('div', { class: 'nolinks' }, el('a', { class: 'linkbtn nolink', href: 'request.html#describe' }, icon('pic', 16), G.noLink), A.wants.entry())), where),
        el('div', { class: 'plats' }, el('span', { class: 'lb' }, G.takes), ps.slice(0, 9).map(p => el('span', {}, A.platName(p.id))), el('span', { class: 'lb' }, G.any)),
        el('ol', { class: 'how3' }, G.how.map(([h, t], i, l) => el('li', {}, el('i', {}, String(i + 1)), el('span', {}, el('b', {}, h), t, i === l.length - 1 ? el('a', { class: 'more', href: 'rulings.html' }, S.rulAll, icon('right', 13)) : null))))));
  }
  /* ---------- 代购名单：按平台筛，次序由服务器给 ---------- */
  async function pageAgents() {
    const box = $('#agentspage');
    try { await A.loadCatalog(); } catch (e) { return fail(box); }
    await A.loadAgents();
    const G = S.ag, ids = () => (A.CAT.platforms || []).map(p => p.id);
    let plat = ids().includes(location.hash.slice(1)) ? location.hash.slice(1) : '';
    /* 寄到哪里：网址里写了的先用，其次是上次选的。选了就只列能寄到那里的 */
    let to = qs.has('to') ? qs.get('to') : A.pl.place.get(); if (to !== 'CN' && !A.pl.known.has(to)) to = '';
    A.pl.place.set(to);
    const taken = new Set((A.AGENTS || []).flatMap(a => a.platforms));
    const setTo = c => { to = c; A.pl.place.set(c); keepUrl(); draw(); };
    const keepUrl = () => history.replaceState(null, '', location.pathname + (to ? '?to=' + to : '') + (plat ? '#' + plat : ''));
    const where = A.pl.placeBtn({ id: 'ag-to', value: () => to, home: true, any: A.pl.T.any, onpick: c => { setTo(c); map.look(c); } });
    /* 各国有几位代购：点一个国家就只看能寄到那里的 */
    const map = A.map.worldMap({ value: () => { const m = new Map(A.pl.serving()); return m; }, focus: () => to, act: true, onpick: c => { if (c === 'CN' || A.pl.known.has(c)) { setTo(c); map.look(c); } } });
    let seq = 0;
    async function draw() {
      const mine = ++seq, list = await A.rankedAgents(plat, to || null);
      if (mine !== seq) return;
      const req = A.pastedReq();
      const chips = [['', G.anyPlat]].concat(ids().filter(p => taken.has(p) || p === plat).map(p => [p, A.platName(p)]));
      const nobody = to && to !== 'CN' && !A.pl.serving().get(to);
      where.paint(); map.paint();
      box.replaceChildren(
        el('div', { class: 'pagehead' }, el('h1', {}, G.listT)),
        el('div', { class: 'agtop' }, el('div', { class: 'agask' },
          el('section', {}, el('div', { class: 'askhead' }, el('h2', {}, A.pl.T.where), where), nobody ? null : A.pl.placeFacts(to, c => { setTo(c); map.look(c); })),
          nobody ? [A.pl.wantBox(to), A.wants.entry()] : el('section', {}, el('h2', {}, A.pl.T.what), A.pasteBox((link, p) => { plat = p; keepUrl(); draw(); }), el('div', { class: 'nolinks' }, el('a', { class: 'linkbtn nolink', href: 'request.html#describe' }, icon('pic', 16), G.noLink), A.wants.entry()))),
          map.el),
        req && req.link && req.platform === plat ? el('p', { class: 'found' }, el('span', { class: 'plattag' }, G.found(A.platName(plat))), el('span', { class: 'mono faint' }, A.hostOf(req.link))) : null,
        nobody ? null : el('div', { class: 'chips' }, chips.map(([k, t]) => el('button', { type: 'button', class: 'chip' + (k === plat ? ' on' : ''), onclick: () => { plat = k; keepUrl(); draw(); } }, t))),
        A.rulesNote(list.hidden || 0, true),
        list.length ? el('div', { class: 'ags' }, list.map(ag => A.agentCard(ag, { tag: 'div', to, ban: to && to !== 'CN' ? A.bu.banLink(ag, to) : A.bu.banAll(ag), attrs: { role: 'button', tabindex: 0, onkeydown: e => { if (e.target === e.currentTarget && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); e.currentTarget.click(); } } } })))
          : nobody ? null : emptyState(to && to !== 'CN' ? G.noneForDest(plat ? A.platName(plat) : G.anyPlat, A.ccName(to)) : plat ? G.noneFor(A.platName(plat)) : G.none));
    }
    addEventListener('hashchange', () => { const k = location.hash.slice(1); if (ids().includes(k) && k !== plat) { plat = k; draw(); } });
    draw();
  }
  /* ---------- 代购页（agent.js） ---------- */
  async function pageAgent() { try { await A.ap.page(reviewRow); } catch (e) { fail($('#agentpage')); } }

  /* ---------- 首页 ---------- */
  async function pageFeed() {
    const host = $('#feed'); skeleton(host);
    try { await A.loadCatalog(); } catch (e) { return fail(host); }
    const CAT = A.CAT;
    /* 预览版：一句说明；配置了样张版的地址就跟一个「进入预览」，同语言打开 */
    if (A.locked() && !$('#preview')) {
      const pv = A.previewUrl();
      $('#dg').before(el('div', { class: 'previewnote', id: 'preview' }, el('span', {}, S.preview),
        pv ? el('a', { class: 'btn sm', id: 'enterpreview', href: pv + (LANG === 'zh' ? '/' : `/${LANG}/`) }, S.enterPreview, icon('right', 14)) : null));
    }
    /* 帮助推广：同一个样子的条带，排在预览版那条下面；预览版那条不在时它就是第一条 */
    if (!$('#promonote')) $('#dg').before(el('div', { class: 'previewnote', id: 'promonote' }, el('span', {}, S.promoNote), el('a', { class: 'btn sm', href: 'promote.html' }, S.fe.refGo, icon('right', 14))));
    dgHero($('#dg'));
    A.loadAgents().then(async () => {
      /* 选过所在地的，只列能寄到那里的，用哪种语言都一样；还没有代购寄到的，可以登记等候 */
      await A.syncRecords(); const to = A.pl.region.get(), sec = $('#agentsec'), box = $('#agents');
      const top = (await A.rankedAgents(null, to || null)).filter(ag => !to || !ag.paused).slice(0, 4), wait = !top.length && to && to !== 'CN';
      sec.hidden = !top.length && !wait; if (sec.hidden) return;
      $('h2', sec).append(...(to ? [el('small', { class: 'tosmall' }, to === 'CN' ? A.pl.nameOf(to) : S.ag.abroadT(A.ccName(to)))] : []));
      box.classList.toggle('waiting', !!wait); box.replaceChildren(...(wait ? [A.pl.wantBox(to)] : top.map(ag => A.agentCard(ag, { to: to || undefined }))));
    });
    /* 各分类排在左边三分之二里（放不下就在那里面折行），「全部分类」单独留在右边 */
    $('#cats').replaceChildren(el('div', { class: 'catlist' }, CAT.categories.map(c => el('a', { class: 'cat', href: `list.html?c=${c.id}` }, c.label))),
      el('a', { class: 'cat all', href: 'category.html' }, S.allCats));
    let mode = store.get('mode', 'local'); if (!['local', 'latest'].includes(mode)) mode = 'local';
    const head = $('#feedhead');
    const draw = async () => {
      head.replaceChildren(
        el('div', { class: 'ftabs', role: 'tablist' }, [['local', S.rec], ['latest', S.latest]].map(([k, t]) => el('button', { type: 'button', role: 'tab', 'aria-selected': k === mode, class: k === mode ? 'on' : '', onclick: () => { mode = k; store.set('mode', k); draw(); } }, t))),
        el('div', { class: 'tools' },
          el('button', { type: 'button', class: 'iconbtn', title: S.clearHist, 'aria-label': S.clearHist, html: ICON.erase, onclick: async () => { try { await A.clearHistory(); toast(S.histCleared); } catch (e) { toast(S.netErr); } draw(); } }),
          el('a', { class: 'iconbtn', href: 'data.html#rank', title: S.code, 'aria-label': S.code, html: ICON.code })));
      if (!CAT.items.length) { host.replaceChildren(emptyState(S.noItems)); host._items = []; return; }
      feedInto(host, await A.order(CAT.items, { mode }));
    };
    draw();
  }

  /* ---------- 分类页：左栏大类，右边小类与该类商品 ---------- */
  async function pageCategory() {
    const rail = $('#rail'), pane = $('#catpane');
    try { await A.loadCatalog(); } catch (e) { return fail(pane); }
    const CAT = A.CAT;
    let cur = qs.get('c') && catOf(qs.get('c')) ? qs.get('c') : CAT.categories[0].id;
    const host = el('div', { class: 'feed' });
    const draw = async () => {
      rail.replaceChildren(...CAT.categories.map(c => el('button', { type: 'button', class: c.id === cur ? 'on' : '', 'aria-current': c.id === cur ? 'true' : null, onclick: () => { cur = c.id; history.replaceState(null, '', '?c=' + c.id); draw(); scrollTo({ top: 0 }); } }, el('span', { class: 'ci', html: catIcon(c.id) }), el('span', {}, c.label))));
      const c = catOf(cur), items = CAT.items.filter(it => it.category === cur);
      pane.replaceChildren(
        el('div', { class: 'cphead' }, el('h1', {}, c.label), el('a', { class: 'more', href: 'list.html?c=' + cur }, S.seeAll(items.length), icon('right', 14))),
        el('div', { class: 'subtiles' }, c.subs.map(s => {
          const its = items.filter(it => it.sub === s.id), cover = its.find(x => x.images[0]);
          return el('a', { class: 'subtile' + (its.length ? '' : ' none'), href: `list.html?c=${cur}&s=${s.id}` },
            el('span', { class: 'th' }, cover ? el('img', { src: img(cover.images[0], 480), alt: '', loading: 'lazy' }) : el('span', { class: 'ci', html: catIcon(c.id) })),
            el('b', {}, s.label), el('small', {}, S.countN(its.length)));
        })),
        host);
      feedInto(host, await A.order(items));
    };
    draw();
  }

  /* ---------- 列表页：分类与搜索结果共用 ---------- */
  async function pageList() {
    const Lh = $('#list');
    const host = el('div', { class: 'feed' }); Lh.append(host); skeleton(host);
    try { await A.loadCatalog(); } catch (e) { return fail(Lh); }
    const CAT = A.CAT;
    const st = { c: qs.get('c') || '', s: qs.get('s') || '', q: (qs.get('q') || '').trim(), sort: qs.get('sort') || 'local', min: qs.get('min') || '', max: qs.get('max') || '', net: qs.get('net') || '', src: qs.get('src') || '', ph: qs.get('ph') === '1' };
    if (!['local', 'latest', 'priceUp', 'priceDn'].includes(st.sort)) st.sort = 'local';
    if (st.c && !catOf(st.c)) st.c = '';
    if (st.s && !subOf(st.c, st.s)) st.s = '';
    const c = st.c ? catOf(st.c) : null;
    const sync = () => {
      const p = new URLSearchParams(); for (const k of ['c', 's', 'q', 'min', 'max', 'net', 'src']) if (st[k]) p.set(k, st[k]); if (st.sort !== 'local') p.set('sort', st.sort); if (st.ph) p.set('ph', '1');
      history.replaceState(null, '', '?' + p);
      document.title = (st.q ? st.q : c ? (st.s ? subName(st.c, st.s) : c.label) : S.all) + ' · ' + BRAND;
    };
    if (st.q) { const r = store.get('qs', []).filter(x => x !== st.q); r.unshift(st.q); store.set('qs', r.slice(0, 8)); }
    const base = () => st.c ? CAT.items.filter(it => it.category === st.c) : CAT.items;
    const filtered = items => items.filter(it => (!st.s || it.sub === st.s) && (!st.min || Number(it.price) >= +st.min) && (!st.max || Number(it.price) <= +st.max) && (!st.net || it.chains.includes(+st.net)) && (!st.src || it.assurance === st.src) && (!st.ph || staged(it)));
    const crumb = el('div', { class: 'crumb' }, el('a', { href: 'index.html' }, B.tFeed),
      c ? [el('span', { class: 'sep' }, '/'), el('a', { href: 'list.html?c=' + st.c }, c.label)] : null);
    const head = el('div', { class: 'lhead' }), subs = el('div', { class: 'chips' }), bar = el('div', { class: 'lbar' }), fpanel = el('div', { class: 'fpanel' });
    let open = false;
    /* 筛选项只建一次：桌面放在排序条里，手机收进面板；两处是同一组控件，按宽度挪位置 */
    const pmin = el('input', { class: 'inp sm', type: 'number', min: 0, inputmode: 'decimal', placeholder: S.min, 'aria-label': S.min, value: st.min });
    const pmax = el('input', { class: 'inp sm', type: 'number', min: 0, inputmode: 'decimal', placeholder: S.max, 'aria-label': S.max, value: st.max });
    const setP = () => { st.min = pmin.value; st.max = pmax.value; draw(); };
    pmin.onchange = setP; pmax.onchange = setP;
    const netSel = el('select', { class: 'sel sm', 'aria-label': S.network, onchange: e => { st.net = e.target.value; draw(); } }, el('option', { value: '' }, S.netAny), CAT.chains.map(x => el('option', { value: x.id, selected: String(x.id) === st.net }, netName(x.id))));
    const srcSel = el('select', { class: 'sel sm', 'aria-label': S.src.k, onchange: e => { st.src = e.target.value; draw(); } }, el('option', { value: '' }, S.src.asrAll), ['verifiable', 'recorded', 'own'].map(k => el('option', { value: k, selected: st.src === k }, S.src.asr[k])));
    const phBox = el('input', { type: 'checkbox', role: 'switch', checked: st.ph, onchange: e => { st.ph = e.target.checked; draw(); } });
    const fields = el('div', { class: 'ffields' },
      el('div', { class: 'prange' }, el('span', { class: 'lb' }, S.price), pmin, el('span', { class: 'dash' }, '–'), pmax),
      netSel, srcSel, el('label', { class: 'switch sm' }, phBox, el('span', { class: 'knob', 'aria-hidden': 'true' }), S.phasedOnly));
    const fbtn = el('button', { type: 'button', class: 'fbtn', 'aria-expanded': 'false', onclick: () => { open = !open; place(); } }, icon('filter'), el('span', {}, S.filter));
    const doneBtn = el('button', { type: 'button', class: 'btn sm', onclick: () => { open = false; place(); } }, S.apply);
    const narrow = matchMedia('(max-width: 760px)');
    function place() {
      if (narrow.matches) { fpanel.replaceChildren(fields, doneBtn); fpanel.classList.toggle('on', open); }
      else { bar.append(fields); fpanel.classList.remove('on'); }
      fbtn.classList.toggle('on', open); fbtn.setAttribute('aria-expanded', open);
    }
    narrow.addEventListener('change', place);
    let seq = 0;
    async function draw() {
      sync();
      const mine = ++seq;
      const all = base(), pool = filtered(all);
      const items = await A.order(pool, { mode: st.sort, query: st.q });
      if (mine !== seq) return;
      const matched = st.q ? await A.ranked(all, { query: st.q }) : all, n = items.length;
      if (mine !== seq) return;
      const active = !!(st.min || st.max || st.net || st.src || st.ph);
      pmin.value = st.min; pmax.value = st.max; netSel.value = st.net; srcSel.value = st.src; phBox.checked = st.ph;
      head.replaceChildren(el('h1', {}, st.q ? '“' + st.q + '”' : c ? (st.s ? subName(st.c, st.s) : c.label) : S.all), el('span', { class: 'cnt' }, S.countN(n)));
      subs.hidden = !c;
      if (c) subs.replaceChildren(...[{ id: '', label: S.all }].concat(c.subs).map(s => {
        const k = A.gd.nearBy(matched).keep.filter(it => !s.id || it.sub === s.id).length;
        return el('button', { type: 'button', class: 'chip' + (st.s === s.id ? ' on' : '') + (k ? '' : ' dim'), onclick: () => { st.s = s.id; draw(); } }, s.label, el('small', {}, k));
      }));
      const priceKey = st.sort === 'priceDn' ? 'priceDn' : 'priceUp';
      const seg = segOf([['local', S.rec], ['latest', S.latest], [priceKey, S.price]], st.sort, k => { st.sort = (k === st.sort && k.startsWith('price')) ? (k === 'priceUp' ? 'priceDn' : 'priceUp') : k; draw(); });
      const pb = seg.lastChild; pb.classList.add('pr'); pb.title = st.sort === 'priceDn' ? S.priceDn : S.priceUp;
      pb.append(el('span', { class: 'arr' + (st.sort === 'priceDn' ? ' dn' : st.sort === 'priceUp' ? ' up' : ''), html: ICON.sort }));
      fbtn.classList.toggle('act', active);
      const old = bar.querySelector('.seg'); if (old) old.replaceWith(seg); else bar.prepend(seg, fbtn);
      feedInto(host, items);
      if (!n) host.append(st.q && !matched.length
        ? emptyState(S.noResult(st.q), null, A.wants.noHit(st.q), ...CAT.categories.map(k => el('a', { class: 'chip', href: 'list.html?c=' + k.id }, k.label)))
        : emptyState(S.noMatch, null, active ? el('button', { type: 'button', class: 'btn', onclick: () => { st.min = st.max = st.net = st.src = ''; st.ph = false; draw(); } }, S.resetF) : null));
    }
    Lh.replaceChildren(crumb, head, subs, bar, fpanel, host);
    await draw(); place();
  }

  /* ---------- 商品页 ---------- */
  function gallery(imgs) {
    let cur = 0;
    const track = el('div', { class: 'track', tabindex: '0', 'aria-roledescription': 'carousel', 'aria-label': `${imgs.length}` },
      imgs.map((im, i) => el('img', { src: img(im, 960), alt: '', width: im.w, height: im.h, loading: i ? 'lazy' : 'eager', draggable: 'false' })));
    const count = el('span', { class: 'count', 'aria-live': 'polite' });
    const thumbs = el('div', { class: 'thumbs' }, imgs.map((im, i) => el('button', { type: 'button', 'aria-label': `${i + 1} / ${imgs.length}`, onclick: () => go(i), onmouseenter: () => go(i) }, el('img', { src: img(im, 480), alt: '' }))));
    const prev = el('button', { class: 'gnav prev', type: 'button', 'aria-label': S.prev, html: ICON.left, onclick: () => go(cur - 1) });
    const next = el('button', { class: 'gnav next', type: 'button', 'aria-label': S.next, html: ICON.right, onclick: () => go(cur + 1) });
    function mark(i) {
      cur = i; count.textContent = `${i + 1} / ${imgs.length}`;
      $$('button', thumbs).forEach((b, k) => b.classList.toggle('on', k === i));
      prev.disabled = i === 0; next.disabled = i === imgs.length - 1;
    }
    /* 点缩略图或箭头时先定下目标，滑动过程中的位置不回写；手指拖动时按停下的位置算 */
    let target = -1, tm;
    function go(i) {
      i = Math.max(0, Math.min(imgs.length - 1, i)); if (i === cur && target === -1) return; target = i; mark(i);
      track.scrollTo({ left: i * track.clientWidth, behavior: matchMedia('(prefers-reduced-motion: reduce)').matches ? 'auto' : 'smooth' });
    }
    const settle = () => { const i = Math.round(track.scrollLeft / track.clientWidth); if (target === -1 || i === target) { target = -1; if (i !== cur) mark(i); } };
    track.addEventListener('scroll', () => { clearTimeout(tm); tm = setTimeout(settle, 120); }, { passive: true });
    track.addEventListener('pointerdown', () => { target = -1; });
    track.addEventListener('keydown', e => { if (e.key === 'ArrowLeft') { e.preventDefault(); go(cur - 1); } if (e.key === 'ArrowRight') { e.preventDefault(); go(cur + 1); } });
    mark(0);
    const many = imgs.length > 1;
    return el('div', { class: 'gallery' }, el('div', { class: 'main' }, track, many ? [prev, next, count] : null), many ? thumbs : null);
  }
  function strip(title, items, moreHref) {
    if (!items.length) return null;
    return el('section', { class: 'strip' }, el('div', { class: 'shead' }, el('h2', {}, title), moreHref ? el('a', { class: 'more', href: moreHref }, S.more, icon('right', 14)) : null),
      el('div', { class: 'srow' }, items.map(it => { const c = card(it); c.classList.remove('rise'); return c; })));
  }
  function reviewRow(r, it) {
    return el('div', { class: 'rv' },
      it ? el('a', { class: 'rvitem', href: 'item.html?id=' + it.id }, it.images[0] ? el('img', { src: img(it.images[0], 480), alt: '' }) : null, el('span', {}, L(it, 'title'))) : null,
      L(r, 'text') ? el('p', {}, L(r, 'text')) : null,
      r.images && r.images.length ? el('div', { class: 'rvpics' }, r.images.map(sha => el('a', { href: A.imgSha(sha), target: '_blank', rel: 'noopener' }, el('img', { src: A.imgSha(sha, 480), alt: '', loading: 'lazy' })))) : null,
      el('div', { class: 'facts' }, el('span', { class: 'tag ok' }, icon('check', 12), el('span', {}, S.buyerOk)), el('span', { class: 'tag' }, `${num(Number(r.amount) / 1e6)} USDC`), el('span', { class: 'tag' }, fmtTime(r.at).slice(0, 7)),
        el('a', { class: 'tag link', href: scan('address', r.order, r.chain), target: '_blank', rel: 'noopener' }, el('span', { class: 'mono' }, S.order + ' ' + short(r.order)), icon('ext', 11)),
        el('button', { type: 'button', class: 'tag link flagbtn', 'aria-label': S.report, title: S.report, html: ICON.flag, onclick: () => A.openReport('review', `${r.chain}:${r.order}`) })));
  }
  A.reviewRow = reviewRow;
  const sameTiers = it => it.phases.every(p => JSON.stringify(p.tiers.map(t => [t.buyerBps, t.note])) === JSON.stringify(it.phases[0].tiers.map(t => [t.buyerBps, t.note])));
  function tiersView(ph, lp) {
    return el('div', { class: 'tiers' }, ph.tiers.map((t, i) => el('div', { class: 'tier' }, el('span', { class: 'pct' }, S.refundPct(t.buyerBps / 100)), el('div', { class: 'bar' }, el('i', { style: 'width:0', 'data-w': t.buyerBps / 100 }), el('span', {}, (lp && lp.tiers && lp.tiers[i]) || t.note || '')))));
  }
  function openAsk(it) {
    A.needLogin(async () => {
      try { const r = await A.api('POST', '/conversations', { item: it.id }); location.href = 'messages.html#c=' + r.id; }
      catch (e) { toast(e.code === 'E_FORM' ? S.askOff : e.code === 'E_FORBIDDEN' ? S.askOff : e.code === 'E_RATE' ? S.rate : S.netErr); }
    });
  }
  A.openAsk = openAsk;
  function openQr(link) {
    if (!window.AMQR) return;
    sheetOf(S.payQrT, el('div', { class: 'qrbox', html: window.AMQR.svg(link, 264) }));
  }

  async function pageItem() {
    const box = $('#item');
    box.replaceChildren(el('div', { class: 'item' }, el('div', { class: 'gallery' }, el('div', { class: 'main sk' })), el('div', { class: 'info' }, el('i', { class: 'skl w80' }), el('i', { class: 'skl w30' }), el('i', { class: 'skl w60' }))));
    try { await A.loadCatalog(); } catch (e) { return fail(box); }
    const CAT = A.CAT;
    const it = A.itemOf(qs.get('id'));
    if (!it) { box.replaceChildren(emptyState(S.notFound, null, el('a', { class: 'btn', href: 'index.html' }, S.home))); return; }
    /* 多规格、多档运费的商品：买家选定规格与收货地，得到其中一份；没选全时看到的是最低价 */
    const pickr = A.gd.chooser(it, qs.get('p')); let V = pickr.view();
    const s = sellerOf(it), sp = shopOf(s), ph0 = Object.assign({}, it.phases[0], { listings: V.listings }), lp = k => (EN && it.l10n && it.l10n.en && it.l10n.en.phases && it.l10n.en.phases[k]) || null;
    const isStaged = staged(it), staticFull = A.soldOut(it); let full = staticFull || V.out, leftN = V.left != null ? V.left : A.stockLeft(it);
    /* 数量：一次买几件就是下几笔独立的订单。分期商品一次一件；上限是剩余件数，至多 10 */
    const maxOf = () => isStaged || full ? 1 : Math.max(1, Math.min(10, leftN == null ? 10 : leftN));
    let qty = 1, qtyMax = maxOf();
    const priceNow = () => Lg && Lg.amount ? A.gd.usdc(Lg.amount) : isStaged || !it.parts || !it.parts.length ? it.price : V.price;
    /* 这一次要付的：分期的只付第 1 期 */
    const dueNow = () => isStaged ? (Lg && Lg.amount ? A.gd.usdc(Lg.amount) : ph0.price) : priceNow();
    document.title = L(it, 'title') + ' · ' + BRAND;
    A.logEvent(it, 1);
    const listingFor = id => ph0.listings.find(l => l.chain === id) || ph0.listings[0];
    /* 卖家在这条链上的押金够不够开这一单：够了才给付款键。偏好的链不够而别的链够，就先选别的 */
    const depOf = l => CAT.sample ? true : A.depositOk(it, l.chain, l);
    const bestNet = () => { const l = listingFor(prefChain()); return depOf(l) === true ? l : ph0.listings.find(x => depOf(x) === true) || l; };
    let Lg = bestNet();
    const pp = {};
    const setPP = () => Object.assign(pp, { physical: A.needsAddr(it), id: it.id, link: Lg.payLink, price: it.parts && it.parts.length ? priceNow() : ph0.price, count: qty, chainId: Lg.chain, chainName: netName(Lg.chain), guild: EN ? CAT.guild.nameEn : CAT.guild.name });
    setPP();
    const buyByAI = () => A.sendAI('buy', Object.assign({}, pp, { ruling: it.ruling === 'ask' && A.pv.wants(it.id) }));
    const shut = A.locked();
    const mainLabel = () => full ? S.soldOut : V.need ? A.gd.T[V.need === 'place' ? 'pickPlace' : 'pickOpt'] : V.refused ? (V.ask ? A.gd.T.askThere : A.gd.T.notThere) : shut ? S.locked : depOf(Lg) === false ? S.depNoPay : depOf(Lg) == null ? S.depChecking : isIOS ? S.toai.k : isStaged ? S.payStage(1) : S.pay;
    const payBtn = () => {
      if (!full && V.need) return el('button', { class: 'btn primary lg', type: 'button', 'data-need': V.need, onclick: () => pickr.focus() }, mainLabel());
      if (!full && V.refused) return el('button', { class: 'btn primary lg', type: 'button', disabled: !V.ask || !sp.hasAccount, onclick: () => openAsk(it) }, mainLabel());
      if (full || shut || depOf(Lg) !== true) return el('button', { class: 'btn primary lg', type: 'button', disabled: true }, mainLabel());
      if (isIOS) return el('button', { class: 'btn primary lg', type: 'button', onclick: buyByAI }, mainLabel());
      return Object.assign(el('a', { class: 'btn primary lg paylink', href: A.payHref(Lg.payLink, it.id, qty, A.needsAddr(it)), onclick: e => { if (CAT.sample) { e.preventDefault(); toast(S.samplePay); } } }, mainLabel()), { onpay: () => store.set('paying', { item: it.id, count: qty, price: dueNow(), ...(isStaged ? { stage: 1, stages: it.phases.length } : {}), part: (V.part && V.part.id) || null, title: V.part && V.part.id ? V.part.title : null }) });
    };
    const favBtn = () => {
      const b = el('button', { class: 'pk lg icon-only favbtn', type: 'button', 'aria-label': S.fav, title: S.fav, html: ICON.heart });
      const set = () => { const on = store.get('fav', []).includes(it.id); $$('.favbtn').concat(b).forEach(x => { x.classList.toggle('faved', on); x.setAttribute('aria-pressed', on); }); };
      b.onclick = () => { A.toggleFav(it, null); set(); }; requestAnimationFrame(set); return b;
    };
    const askBtn = cls => sp.hasAccount ? el('button', { class: cls, type: 'button', 'aria-label': S.ask, title: S.ask, onclick: () => openAsk(it) }, icon('chat'), cls.includes('icon-only') ? null : el('span', {}, S.ask)) : null;
    const canPay = () => !full && !shut && !V.need && !V.refused && depOf(Lg) === true;
    const qrBtn = () => (!isMobile && canPay() && window.AMQR) ? el('button', { class: 'pk lg icon-only', type: 'button', 'aria-label': S.payQr, title: S.payQr, html: ICON.qr, onclick: () => CAT.sample ? toast(S.samplePay) : openQr(Lg.payLink) }) : null;
    const R = (k, v) => el('div', { class: 'row' }, el('span', { class: 'k' }, k), el('span', { class: 'v' + (String(v).includes('\n') ? ' two' : '') }, v));
    const disputes = s.disputes.filter(d => d.item === it.id);
    const tags = el('div', { class: 'tags' },
      el('span', { class: 'tag ok' }, icon('check', 12), el('span', {}, S.reviewed)),
      isStaged ? [el('span', { class: 'tag' }, S.phases(it.phases.length)), el('span', { class: 'tag' }, S.firstStage(num(ph0.price)))] : null,
      el('span', { class: 'tag', id: 'lefttag' }),
      it.reviews.length ? el('a', { class: 'tag link', href: '#reviews' }, S.reviewsN(it.reviews.length)) : null);

    const how = it.delivery === 'digital' ? S.digital : [S.physical, it.source ? S.ag.sc.home : it.shipFrom ? S.fromCity(A.placeName(it.shipFrom)) : null].filter(Boolean).join(S.sep);
    /* 第一屏摘录卖家自己写的补充说明；整份交付说明在下面的「交付」一节 */
    /* 退货条例：取自这件商品签署的条款原文，换规格时跟着换 */
    let backs = ph0.delivery.onBoard ? A.gd.backRows((lp(0) && lp(0).delivery) || ph0.delivery.text) : [];
    const backLink = () => el('a', { class: 'more backlink', href: '#returns' }, A.gd.backWord(backs), icon('right', 13));
    const noteText = isStaged || !ph0.delivery.onBoard ? '' : A.gd.splitNote((lp(0) && lp(0).delivery) || ph0.delivery.text).own;
    const info = el('div', { class: 'info' },
      el('div', { class: 'ttl' }, el('h1', {}, L(it, 'title')), A.sh.key('pk shttl', true, 'item', it.id)),
      el('div', { class: 'price', id: 'ipr' }),
      tags,
      pickr.any ? pickr.el : null,
      el('div', { class: 'netpick cards' }, el('span', { class: 'lb' }, S.network),
        A.chainCards(it.chains, { role: 'buyer', cur: Lg.chain, onpick: x => { store.set('chain', x); setNet(x); } }),
        el('p', { class: 'hint' }, S.lv.buyHint)),
      el('div', { class: 'qty', id: 'qty' }),
      el('div', { class: 'actions' }, el('span', { class: 'payslot' }), el('span', { class: 'payalso' }), favBtn(), A.sh.key('pk lg icon-only', false, 'item', it.id)),
      el('p', { class: 'hint warn', id: 'dephint', hidden: true }, S.depNoPayHint),
      full || shut ? null : A.bu.ethNote(),
      it.ruling === 'ask' && !full && !shut ? A.pv.digestTick(it.id) : null,
      full || shut ? null : el('p', { class: 'digpay' }, icon(it.delivery === 'digital' ? 'chat' : 'pin', 15), el('span', {}, it.delivery === 'digital' ? S.digPay : S.addrNote)),
      el('dl', { class: 'keyfacts' },
        el('div', {}, el('dt', {}, S.deliver), el('dd', {}, isStaged ? S.phases(it.phases.length) : dur(ph0.deliveryWindow))),
        el('div', {}, el('dt', {}, S.confirm), el('dd', {}, dur(ph0.confirmWindow))),
        el('div', {}, el('dt', {}, S.openK), el('dd', { class: 'two' }, S.openV(dur(ph0.openWindow)), ph0.buyerMayOpen ? el('span', { class: 'faint' }, S.sep + S.buyerOpen) : null)),
        el('div', { id: 'leftrow' }, el('dt', {}, S.stk.t), el('dd', {})),
        A.gd.freightRows(it).list.length ? el('div', {}, el('dt', {}, A.gd.T.ships), el('dd', { class: 'two' }, A.gd.freightRows(it).list.map(([p, f], i) => el('span', { class: 'gfr' }, `${p}${S.sep}${f}`)))) : null,
        it.duty ? el('div', { class: it.dutyNote ? 'full' : '' }, el('dt', {}, A.gd.T.dutyT), el('dd', { class: it.dutyNote ? 'two' : '' }, A.gd.T.duty[it.duty], A.gd.dutySaid(it.dutyNote, false))) : null,
        el('div', {}, el('dt', {}, S.howK), el('dd', {}, how)),
        backs.length ? el('div', {}, el('dt', {}, A.rt.T.t), el('dd', { id: 'backfact' }, backLink())) : null,
        A.needsAddr(it) ? el('div', {}, el('dt', {}, S.addrK), el('dd', {}, S.addrV)) : null,
        el('div', {}, el('dt', {}, S.src.k), el('dd', {}, it.source ? [el('a', { class: 'srclink', href: it.source.url, target: '_blank', rel: 'noopener noreferrer nofollow' }, A.platName(it.source.platform), icon('ext', 13)), it.source.price ? el('span', { class: 'faint' }, `${S.sep}${S.src.price} ${S.src.yuan(num(it.source.price))}`) : null] : S.src.own)),
        it.proofs && it.proofs.length ? el('div', {}, el('dt', {}, S.src.proofsK), el('dd', {}, it.proofs.map(k => S.src.proof[k]).join(S.sep), it.assurance === 'verifiable' || it.assurance === 'recorded' ? el('span', { class: 'asr inline asr-' + it.assurance, title: S.src.asrHint[it.assurance] }, S.src.asr[it.assurance]) : null)) : null,
        el('div', {}, el('dt', {}, S.settle), el('dd', { class: 'settle' })),
        el('div', {}, el('dt', {}, S.depK), el('dd', { class: 'dep' }))),
      sameTiers(it) ? el('div', { class: 'first' }, el('h3', {}, S.tiers), tiersView(ph0, lp(0))) : null,
      el('div', { class: 'first', id: 'claimbox' }, el('h3', {}, S.fd.k), A.gd.claimFacts(Lg.amount || ph0.amount, ph0.tiers)),
      noteText ? el('div', { class: 'first' }, el('h3', {}, S.ownT), el('p', { class: 'excerpt' }, noteText), el('a', { class: 'more', href: '#delivery' }, S.fullText, icon('right', 14))) : null,
      el('a', { class: 'more', href: '#terms' }, S.viewTerms, icon('right', 14)),
      el('div', { class: 'seller' }, el('a', { class: 'sl', href: 'shop.html?s=' + s.address }, avatarOf(sp), el('div', { class: 'meta' }, el('b', {}, sp.nickname), el('div', {}, [sp.city, S.completedV(s.completed), S.disputes(s.disputes.length)].filter(Boolean).join(' · ')))),
        askBtn('btn sm'), el('a', { class: 'go', href: 'shop.html?s=' + s.address }, S.enter, icon('right', 14))),
      el('button', { type: 'button', class: 'reportlink', onclick: () => A.openReport('item', it.id) }, icon('flag', 13), S.report));

    /* 商品说明与交付说明：Eravon 商品的两段正文，各自全文上板或只上摘要 */
    /* 每一份的标题旁都能打开算摘要的那份原文。选了别的规格或网络，看的就是那一条上架记录的 */
    const shaOf = (l, k, p) => k === 'terms' ? l.termsHash : l.docs ? l.docs[k] : k === 'goods' ? it.docs.goods.sha256 : p.delivery.sha256;
    const rawKey = (k, get) => el('button', { type: 'button', class: 'linkbtn rawkey', 'data-raw': k, onclick: () => { const [l, p] = get(); A.gd.openRaw(l, k, shaOf(l, k, p)); } }, S.raw.k);
    const docHead = (t, d, key) => el('div', { class: 'dochead' }, el('h3', {}, t), d && d.onBoard ? el('span', { class: 'tag ok' }, icon('check', 12), el('span', {}, S.onBoard)) : null, key);
    /* 交付说明分三段：期限、公开条款、补充说明 */
    /* 期限一行 Eravon 只写中文；别的语言的页面用本页的说法写同样的两个期限 */
    const noteView = (text, q = ph0) => { const n = A.gd.splitNote(text), rows = n.rows.filter(([k]) => !A.gd.BACK.includes(k)), part = (h, ...x) => el('section', {}, el('h4', {}, h), ...x); return el('div', { class: 'notedoc' }, n.lead ? part(S.leadT, el('p', {}, LANG === 'zh' ? n.lead : `${S.deliver}: ${S.deliverV(dur(q.deliveryWindow))} · ${S.confirm}: ${S.confirmV(dur(q.confirmWindow))}`)) : null, rows.length ? part(S.pubT, el('dl', {}, rows.map(([k, v]) => el('div', {}, k ? el('dt', {}, k) : null, el('dd', {}, v))))) : null, n.own ? part(S.ownT, el('p', { class: 'own' }, n.own)) : null); };
    const hashOnly = d => el('div', { class: 'docoff' }, el('span', {}, S.hashOnly), el('div', { class: 'cbox' }, crow('SHA-256', d.sha256, { copy: d.sha256, full: 'SHA-256 ' + d.sha256 })));
    const deliveryOf = (p, k) => p.delivery.onBoard ? ((lp(k) && lp(k).delivery) || p.delivery.text ? noteView((lp(k) && lp(k).delivery) || p.delivery.text, p) : null) : hashOnly(p.delivery);
    const phases = isStaged ? el('ol', { class: 'phlist' }, it.phases.map((p, k) => el('li', {},
      el('div', { class: 'ph-h' }, el('span', { class: 'n' }, S.phaseN(p.stage)), el('b', {}, (lp(k) && lp(k).title) || p.title), el('span', { class: 'ph-m' }, `${num(p.price)} USDC · ${dur(p.deliveryWindow)}`), rawKey('delivery', () => [p.listings.find(l => l.chain === Lg.chain) || p.listings[0], p])),
      k ? el('p', { class: 'hint' }, S.phaseOpen(A.durUp(p.openWindow))) : null, deliveryOf(p, k)))) : null;
    const photos = A.PHOTOS[it.id] || [];
    const SECS = [['detail', S.detail], ['delivery', S.delivery], ...(backs.length ? [['returns', A.rt.T.rules]] : []), ['terms', S.terms], ['reviews', S.reviews], ['chain', S.chain]];
    const sec = (id, title, ...body) => el('section', { class: 'sec', id }, el('h2', {}, title), ...body);
    const verifyBtn = el('button', { type: 'button', class: 'btn sm' }, icon('shield', 15), el('span', {}, S.verify));
    const verifyOut = el('div', { class: 'vout', hidden: true });
    const lower = el('div', { class: 'lower' },
      el('nav', { class: 'subnav' }, el('div', { class: 'in' }, SECS.map(([id, t]) => el('a', { href: '#' + id, 'data-id': id }, t)))),
      sec('detail', S.detail,
        docHead(S.descT, it.docs.goods, rawKey('goods', () => [Lg, ph0])),
        el('div', { class: 'desc' }, L(it, 'description')),
        el('div', { class: 'detail-imgs' }, it.images.map(im => el('img', { src: img(im, 960), alt: '', loading: 'lazy', width: im.w, height: im.h })))),
      sec('delivery', S.delivery,
        el('div', { class: 'box' }, isStaged ? null : R(S.deliver, S.deliverV(dur(ph0.deliveryWindow))), R(S.confirm, S.confirmV(dur(ph0.confirmWindow))), R(S.openK, S.openV(dur(ph0.openWindow)) + (ph0.buyerMayOpen ? S.sep + S.buyerOpen : '')), R(S.howK, how), A.needsAddr(it) ? R(S.addrK, S.addrV) : null,
          ...(!isStaged && A.gd.splitNote(ph0.delivery.text).rows.length ? [] : [...A.gd.freightRows(it).list.map(([p, f]) => R(`${A.gd.T.ships} ${p}`, f)), A.gd.freightRows(it).other ? R(A.gd.T.other, A.gd.freightRows(it).other) : null, it.duty ? R(A.gd.T.dutyT, A.gd.T.duty[it.duty]) : null])),
        el('div', { class: 'sub-block' }, docHead(S.deliveryT, isStaged ? null : ph0.delivery, isStaged ? null : rawKey('delivery', () => [Lg, ph0])), el('div', { id: 'notehost' }, isStaged ? phases : deliveryOf(ph0, 0)))),
      backs.length ? sec('returns', A.rt.T.rules, el('div', { id: 'backhost' }, A.gd.backView(backs))) : null,
      sec('terms', S.terms,
        el('div', { class: 'box' }, R(S.price, `${num(it.price)}${it.priceTo && it.priceTo !== it.price ? '–' + num(it.priceTo) : ''} USDC`), isStaged ? R(S.phaseT, S.phases(it.phases.length)) : null),
        sameTiers(it) ? null
          : it.phases.map((p, k) => el('div', { class: 'sub-block' }, el('h3', {}, `${S.tiers} · ${S.phaseN(p.stage)}`), tiersView(p, lp(k)))),
        disputes.length ? el('div', { class: 'sub-block disp' }, el('h3', {}, S.disputesItem), el('div', { class: 'cbox' }, disputes.map(d => crow(A.outcomeText(d), `${S.order} ${short(d.order)}`, { mono: false, full: d.order, copy: d.order, link: scan('address', d.order, d.chain) }))), el('a', { class: 'more', href: 'rulings.html' }, S.rulAll, icon('right', 14))) : null),
      sec('reviews', S.reviews, it.reviews.length ? el('div', { class: 'box' }, it.reviews.map(r => reviewRow(r))) : el('div', { class: 'empty-s' }, S.noReviews)),
      el('section', { class: 'sec', id: 'chain' }, el('h2', {}, el('span', {}, S.chain), window.AMVerify ? verifyBtn : null), verifyOut, el('div', { class: 'chainbody' })));

    /* 链上记录随所选网络换：公告板交易、区块与各合约都按那条链的区块浏览器打开 */
    const chainBody = () => {
      const cid = Lg.chain, X = (k, v) => scan(k, v, cid), u = chainOf(cid).usdc, av = fundAvail(cid, Lg.fund), need = A.depositNeed(Lg.amount || ph0.amount);
      return el('div', { class: 'cgrid' },
        el('div', { class: 'cgroup' }, el('h3', {}, S.g_item),
          crow(S.network, `${netName(cid)} · ${cid}`, { mono: false }),
          crow(S.boardTx, Lg.tx, { copy: Lg.tx, link: X('tx', Lg.tx) }),
          crow(S.block, '#' + num(Lg.block), { link: X('block', Lg.block) }),
          crow(S.postedAt, fmtTime(Lg.postedAt), { mono: false }),
          crow(S.expiry, fmtTime(Lg.expiry), { mono: false }),
          ...['terms', 'goods', 'delivery'].map(k => { const h = shaOf(Lg, k, ph0); return crow({ terms: S.termsSha, goods: S.descSha, delivery: S.deliverySha }[k], h, { copy: h, view: { k, go: () => A.gd.openRaw(Lg, k, h) } }); }),
          crow(S.listingHash, Lg.hash, { copy: Lg.hash })),
        el('div', { class: 'cgroup' }, el('h3', {}, S.g_seller),
          crow(S.sellerKey, it.seller, { copy: it.seller, link: X('address', it.seller) }),
          sp.hasAccount ? crow(S.shopAcct, s.account, { copy: s.account }) : null,
          crow(S.vault, Lg.fund, { copy: Lg.fund, link: X('address', Lg.fund) }),
          av != null ? crow(S.fundAvail, `${num(av)} USDC`, { mono: false }) : null,
          need != null ? crow(S.fundNeed, `${num(String(Number(need) / 1e6))} USDC`, { mono: false }) : null,
          crow(S.g_review, `${S.pass} · ${A.fmtDate(it.review.at)}`, { mono: false, link: ROOT + 'data/reviews.json', linkLabel: S.catalog })),
        el('div', { class: 'cgroup' }, el('h3', {}, S.g_contracts),
          crow(S.standard, CAT.contracts.logic, { copy: CAT.contracts.logic, link: X('address', CAT.contracts.logic) }),
          crow(S.verifierC, CAT.contracts.verifier, { copy: CAT.contracts.verifier, link: X('address', CAT.contracts.verifier) }),
          crow(S.boardC, CAT.contracts.board, { copy: CAT.contracts.board, link: X('address', CAT.contracts.board) }),
          crow(S.deployer, CAT.contracts.deployer, { copy: CAT.contracts.deployer, link: X('address', CAT.contracts.deployer) }),
          crow(S.usdc, u, { copy: u, link: X('token', u) })),
        el('div', { class: 'cgroup' }, el('h3', {}, S.g_images),
          it.images.map((im, i) => crow(S.imageN(i + 1), im.sha256, { copy: im.sha256, full: 'SHA-256 ' + im.sha256, link: img(im), linkLabel: S.openImg })),
          photos.map(p => crow(S.photoSrc, p.license + (p.artist ? ' · ' + p.artist : ''), { mono: false, link: p.page, linkLabel: S.openSrc })),
          crow(S.catalog, 'catalog.json', { mono: false, link: ROOT + 'data/catalog.json', linkLabel: S.catalog })));
    };
    /* 数量出现在两处（上面的信息栏、右边跟着滚动的购买卡），是同一个数 */
    const drawQty = () => {
      const set = n => { qty = Math.max(1, Math.min(qtyMax, n)); setNet(Lg.chain); };
      if (qtyMax < 2) { for (const h of [$('#qty', info), $('.qty', side)].filter(Boolean)) h.replaceChildren(); return; }
      for (const host of [$('#qty', info), $('.qty', side)].filter(Boolean)) host.replaceChildren(el('span', { class: 'lb' }, S.qty),
        el('span', { class: 'stepper' }, el('button', { type: 'button', 'aria-label': '−', disabled: qty <= 1, onclick: () => set(qty - 1) }, '−'), el('b', {}, String(qty)),
          el('button', { type: 'button', 'aria-label': '+', disabled: qty >= qtyMax, onclick: () => set(qty + 1) }, '+')),
        el('small', {}, qty > 1 ? S.qtyNote(qty, num(String(+(qty * Number(it.parts && it.parts.length ? priceNow() : ph0.price)).toFixed(6)))) : S.qtyMax(qtyMax)));
    };
    /* 右栏：往下看详情时一直在的购买卡与店铺卡 */
    const buyCard = el('div', { class: 'ocardinfo buycard', id: 'buycard' }), shopCard = el('div', { class: 'ocardinfo shopcard', id: 'shopcard' });
    const side = el('aside', { class: 'oside' }, buyCard, shopCard);
    const brow = (k, v, cls) => el('div', { class: 'brow' }, el('span', {}, k), el('span', { class: cls || '' }, v));
    /* 所选网络上付款这一步此刻的手续费，随读数更新 */
    const payFee = el('span', { id: 'payfee' }, '—');
    /* 买几件就是几笔付款 */
    const drawFee = () => { const r = A.liveOf(Lg.chain), st = r && r.steps.pay; payFee.textContent = !st ? '—' : qty > 1 && st.usd != null ? A.tiny((qty * Number(st.usd)).toFixed(6)) : A.feeText(st); };
    A.liveSub(payFee, drawFee);
    const priceEl = () => el('div', { class: 'price' }, el('b', {}, num(priceNow())), el('small', {}, V.need && V.from ? S.priceFrom : 'USDC'));
    const chosenWords = () => [V.part.picks.map((n, i) => it.options[i].values[n - 1]).join(' / '), V.freight ? (V.freight.postage === '0' ? A.gd.T.free : A.gd.T.incl(num(V.freight.postage))) : null].filter(Boolean).join(S.sep);
    const drawSide = () => {
      buyCard.replaceChildren(
        el('b', { class: 'bt' }, L(it, 'title')),
        priceEl(),
        pickr.any && !V.need && V.part && V.part.id ? el('p', { class: 'gsum' }, chosenWords()) : null,
        brow(S.network, netName(Lg.chain)),
        brow(S.lv.feeK, payFee),
        qtyMax > 1 ? el('div', { class: 'qty' }) : null,
        el('div', { class: 'bpay' }, isIOS || !canPay() ? payBtn() : [payBtn(), A.aiKey(buyByAI)]),
        leftN != null && !full ? brow(S.stk.t, S.stk.left(leftN)) : null,
        brow(S.openK, S.openV(dur(ph0.openWindow)), 'two'),
        backs.length ? brow(A.rt.T.t, backLink()) : null,
        A.needsAddr(it) ? brow(S.addrK, S.addrV) : null);
      const ok = A.depositOk(it, Lg.chain, Lg);
      shopCard.replaceChildren(
        el('a', { class: 'sl', href: 'shop.html?s=' + s.address }, avatarOf(sp), el('div', { class: 'meta' }, el('b', {}, sp.nickname), el('div', {}, [S.completedV(s.completed), S.disputes(s.disputes.length)].join(' · ')))),
        brow(S.depK, ok == null ? '—' : ok ? S.depEnough : S.depLack, ok === false ? 'warn' : ''),
        (why => why == null ? null : brow(S.ru.stdK, why.length ? why.join(S.sep) : S.ru.pass, why.length ? 'warn two' : 'two'))(A.sellerShort(it.seller)),
        el('div', { class: 'bacts' }, askBtn('btn sm'), el('a', { class: 'btn sm', href: 'shop.html?s=' + s.address }, S.enter)));
    };
    /* 各种规格、各档运费的交付说明不同：选到哪一份，就写哪一份的 */
    let noteSha = ph0.delivery.sha256;
    const paintNote = () => {
      const l = Lg, h = shaOf(l, 'delivery', ph0); if (isStaged || !ph0.delivery.onBoard || h === noteSha) return; noteSha = h;
      const put = t => { if (noteSha !== h || !t) return; $('#notehost', lower).replaceChildren(noteView(t)); const r = A.gd.backRows(t), host = $('#backhost', lower); if (r.length && host) { backs = r; host.replaceChildren(A.gd.backView(r)); $('#backfact', info).replaceChildren(backLink()); drawSide(); } };
      if (h === ph0.delivery.sha256) return put(ph0.delivery.text); A.gd.textsOf(l).then(t => put(t.delivery), () => { noteSha = ''; });
    };
    const setNet = id => {
      Lg = listingFor(id); setPP(); drawSide(); drawQty(); drawFee();
      $('#ipr', info).replaceWith(Object.assign(priceEl(), { id: 'ipr' }));
      const lt = $('#lefttag', info), lr = $('#leftrow', info); lt.hidden = !full && leftN == null; lt.className = 'tag' + (full || leftN <= 5 ? ' warm' : ''); lt.textContent = full ? S.soldOut : leftN != null ? S.left(leftN) : '';
      lr.hidden = lt.hidden; $('dd', lr).className = full ? 'warn' : ''; $('dd', lr).textContent = full ? S.stk.out : leftN != null ? S.stk.left(leftN) : '';
      $('.payalso', info).replaceChildren(...[isIOS || !canPay() ? null : A.aiKey(buyByAI, 'lg'), qrBtn()].filter(Boolean));
      $('.settle', info).textContent = 'USDC · ' + netName(Lg.chain);
      const ok = A.depositOk(it, Lg.chain, Lg), dep = $('.dep', info);
      $('#dephint', info).hidden = full || shut || !!V.need || V.refused || depOf(Lg) !== false;
      dep.textContent = ok == null ? '—' : ok ? S.depEnough : S.depLack; dep.classList.toggle('warn', ok === false);
      $('.payslot', info).replaceWith(el('span', { class: 'payslot' }, payBtn()));
      $('.chainbody', lower).replaceChildren(chainBody()); paintNote(); $('#claimbox .claimfacts', info).replaceWith(A.gd.claimFacts(Lg.amount || ph0.amount, ph0.tiers));
      verifyOut.hidden = true;
      const bb = $('#buybar'); if (bb) bb.replaceChildren(...[favBtn(), askBtn('pk lg icon-only'), isIOS || !canPay() ? null : A.aiKey(buyByAI, 'lg short'), payBtn()].filter(Boolean));
    };
    /* 核对：浏览器直接读链，逐项与目录比；不经过本站的服务器 */
    verifyBtn.onclick = async () => {
      /* 样张里的地址与交易在链上没有，读不到任何一项：直说 */
      if (CAT.sample) { toast(S.sampleVerify); return; }
      verifyBtn.disabled = true; verifyOut.hidden = false;
      verifyOut.replaceChildren(el('div', { class: 'vrow' }, el('span', { class: 'vi run' }), el('span', {}, S.verifying)));
      let res; try { res = await window.AMVerify.item(CAT, A.CONF, it, Lg, ROOT, A.depositNeed(Lg.amount || ph0.amount), V.part); } catch (e) { res = { checks: [{ k: 'posted', ok: null }], nodes: 0 }; }
      verifyOut.replaceChildren(...res.checks.map(c => el('div', { class: 'vrow ' + (c.ok === true ? 'ok' : c.ok === false ? 'bad' : 'na') },
        el('span', { class: 'vi', html: c.ok === true ? ICON.check : c.ok === false ? ICON.x : ICON.minus }), el('span', { class: 'vk' }, S['v_' + c.k]),
        el('span', { class: 'vv' }, c.k === 'fund' && c.value != null ? S.v_fundV(num(c.value)) : c.ok === true ? S.v_ok : c.ok === false ? S.v_bad : S.v_na))),
        ...(res.nodes ? [el('div', { class: 'vnote' }, S.v_rpc(res.nodes))] : []));
      verifyBtn.disabled = false;
    };

    const all = CAT.items;
    /* 宽屏第一屏的右栏：这家店的样子与它的其他商品。窄屏没有这一栏，店铺仍在信息栏末尾那一行 */
    const inShop = all.filter(x => x.seller === it.seller), others = (await A.order(inShop.filter(x => x.id !== it.id), { mode: 'local', all: true })).slice(0, 2);
    const agentOf = (await A.loadAgents(), (A.AGENTS || []).find(x => x.account === s.account && !x.paused)), fstat = (k, v) => el('div', {}, el('b', {}, v), el('span', {}, k)), folB = el('button', { type: 'button', class: 'btn sm' });
    const setFol = () => { const on = store.get('follow', []).includes(s.address); folB.textContent = on ? S.following : S.follow; folB.setAttribute('aria-pressed', on); }; folB.onclick = () => { A.toggleFollow(s.address, setFol); setFol(); }; setFol();
    const shopHref = 'shop.html?s=' + s.address, shopSide = el('aside', { class: 'shopside', id: 'shopside' },
      el('a', { class: 'shs-top', href: shopHref }, avatarOf(sp), el('div', { class: 'meta' }, el('b', {}, el('bdi', {}, sp.nickname)), el('span', {}, [sp.city, S.openedOn('\u2066' + A.fmtDate(s.since) + '\u2069')].filter(Boolean).join(' · '))), icon('right', 16)),
      sp.bio ? el('p', { class: 'shs-bio', dir: 'auto' }, sp.bio) : null,
      el('div', { class: 'shs-stats' }, fstat(S.onSaleK, inShop.length), fstat(S.doneK, s.completed), fstat(S.disputesK, s.disputes.length)),
      el('div', { class: 'shs-acts' }, askBtn('btn sm primary'), folB),
      agentOf ? el('a', { class: 'shs-row', href: 'agent.html?a=' + s.account }, icon('link', 15), el('span', { class: 't' }, S.alsoAgent), icon('right', 14)) : null,
      others.length ? el('div', { class: 'shs-more' }, el('div', { class: 'shs-h' }, el('b', {}, S.sameShop), el('a', { href: shopHref }, S.viewAll, icon('right', 13))), el('div', { class: 'shs-grid' }, others.map(x => el('a', { href: 'item.html?id=' + x.id }, x.images[0] ? el('img', { src: img(x.images[0], 480), alt: '', loading: 'lazy' }) : el('i', {}), el('span', { dir: 'auto' }, L(x, 'title')), el('b', {}, num(x.price), el('small', {}, ' USDC')))))) : null);
    const shopMore = all.filter(x => x.seller === it.seller && x.id !== it.id).slice(0, 10);
    const similar = await A.similarTo(it, all.filter(x => x.seller !== it.seller), 10);
    const c = catOf(it.category);
    box.replaceChildren(
      el('div', { class: 'crumb' }, el('a', { href: 'index.html' }, B.tFeed), el('span', { class: 'sep' }, '/'), el('a', { href: 'list.html?c=' + it.category }, c ? c.label : it.category), el('span', { class: 'sep' }, '/'), el('a', { href: `list.html?c=${it.category}&s=${it.sub}` }, subName(it.category, it.sub))),
      el('div', { class: 'item' }, it.images.length ? gallery(it.images) : el('div', { class: 'gallery' }, el('div', { class: 'main sk' })), info, shopSide), el('div', { class: 'lowerwrap' }, lower, side),
      el('div', { class: 'strips' }, strip(S.sameShop, shopMore, 'shop.html?s=' + s.address), strip(S.similar, similar, `list.html?c=${it.category}&s=${it.sub}`)));
    document.body.classList.add('has-buybar');
    /* 选好一份：价格、库存、付款链接与图都换成它的 */
    pickr.on(v => {
      V = v; ph0.listings = v.listings; full = staticFull || v.out; leftN = v.left != null ? v.left : A.stockLeft(it); qtyMax = maxOf(); qty = Math.min(qty, qtyMax);
      if (v.part && !v.need && (it.parts || []).some(p => p.pic)) { const b = $$('.thumbs button')[(v.pic || 1) - 1]; if (b) b.click(); }
      setNet(bestNet().chain);
    });
    setNet(Lg.chain);
    /* 押金没读到或不够时隔几秒再看：读到了、补足了，付款键自己出来 */
    if (!CAT.sample && !shut) setInterval(async () => { if (document.hidden || depOf(Lg) === true) return; const was = depOf(Lg); await A.freshState(); if (depOf(Lg) !== was) setNet(Lg.chain); }, 8000);
    /* 小节导航：滚到哪一节，哪一项亮 */
    const links = $$('.subnav a');
    const io = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) links.forEach(a => a.classList.toggle('on', a.dataset.id === e.target.id)); }), { rootMargin: '-40% 0px -55% 0px' });
    SECS.forEach(([id]) => io.observe(document.getElementById(id)));
    const tio = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) { $$('.tier .bar i').forEach(i => { i.style.width = i.dataset.w + '%'; }); tio.disconnect(); } }));
    tio.observe($('.tiers'));
  }
  /* 结案结果的说法：订单、争议两处共用 */
  A.outcomeText = o => { const p = (o.refundBps || 0) / 100, f = S.out[o.outcome]; const c = o.outcome === 'refunded' ? S.cause[o.refundCause] : o.outcome === 'lapsed' && o.lapseCause === 'resigned' ? S.leftSeat(p) : o.outcome === 'resigned' ? S.noJudge[o.resignCause] : null; return c || (typeof f === 'function' ? f(p) : f || S.st.closed); };

  /* ---------- 店铺页 ---------- */
  async function pageShop() {
    const box = $('#shop');
    try { await A.loadCatalog(); } catch (e) { return fail(box); }
    await A.loadAgents();
    const CAT = A.CAT;
    const s = CAT._sellers.get((qs.get('s') || '').toLowerCase());
    if (!s) { box.replaceChildren(emptyState(S.notFoundShop, null, el('a', { class: 'btn', href: 'index.html' }, S.home))); return; }
    const sp = shopOf(s);
    document.title = sp.nickname + ' · ' + BRAND;
    const all = CAT.items.filter(it => it.seller === s.address);
    const followBtn = el('button', { type: 'button', class: 'btn' });
    const setF = () => { const on = store.get('follow', []).includes(s.address); followBtn.classList.toggle('primary', !on); followBtn.textContent = on ? S.following : S.follow; followBtn.setAttribute('aria-pressed', on); };
    followBtn.onclick = () => { A.toggleFollow(s.address, setF); setF(); };
    setF();
    /* 屏蔽：记在「我的规则」里。店铺绑定了账号的按账号屏蔽（它名下各把卖家钥一起），否则按这把卖家钥 */
    const blockKey = sp.hasAccount ? s.account : s.address, isBlocked = () => { const h = A.rulesOf().items.hideSellers; return h.includes(blockKey) || h.includes(s.address); };
    const blockBtn = el('button', { type: 'button', class: 'btn', id: 'blockshop' }), blockNote = el('p', { class: 'rnote solo', hidden: true }, S.ru.blockedShop);
    const setB = () => { const on = isBlocked(); blockBtn.textContent = on ? S.ru.unblock : S.ru.block; blockBtn.setAttribute('aria-pressed', on); blockNote.hidden = !on; };
    blockBtn.onclick = () => { if (isBlocked() && !A.rulesOf().items.hideSellers.includes(blockKey)) A.toggleBlock('shop', s.address); else A.toggleBlock('shop', blockKey); setB(); };
    setB();
    const stat = (k, v) => el('div', {}, el('b', {}, v), el('span', {}, k));
    const ref = s.referrer && CAT.referrers.find(r => r.address === s.referrer);
    const funds = Object.entries(s.funds || {}).map(([c, f]) => fundAvail(c, f)).filter(v => v != null);
    const head = el('div', { class: 'shophead' },
      avatarOf(sp, 'xl'),
      el('div', { class: 'sh-main' }, el('h1', {}, sp.nickname), sp.bio ? el('p', {}, sp.bio) : null,
        el('div', { class: 'sh-links' }, sp.city ? el('span', { class: 'tag' }, sp.city) : null, el('span', { class: 'tag mono' }, short(s.address)), A.verdictTag(A.sellerShort(s.address))), blockNote),
      el('div', { class: 'sh-side' }, el('div', { class: 'sh-stats' }, stat(S.since, fmtTime(s.since).slice(0, 7)), stat(S.completed, s.completed), funds.length ? stat(S.depositU, num(Math.max(...funds))) : null, stat(S.disputesK, s.disputes.length)),
        el('div', { class: 'sh-acts' }, followBtn, blockBtn, A.sh.key('btn icon-only', false, 'shop', s.address), el('button', { type: 'button', class: 'btn icon-only', 'aria-label': S.report, title: S.report, html: ICON.flag, onclick: () => A.openReport('shop', s.address) }))));
    const reviews = all.flatMap(it => it.reviews.map(r => [r, it])).sort((a, b) => b[0].at.localeCompare(a[0].at));
    let tab = ['items', 'reviews', 'returns', 'chain'].includes(location.hash.slice(1)) ? location.hash.slice(1) : 'items', sub = '', sort = 'local', net = prefChain();
    const body = el('div', { class: 'sh-body' }), tabs = el('nav', { class: 'subnav static' }), host = el('div', { class: 'feed' });
    async function draw() {
      tabs.replaceChildren(el('div', { class: 'in' }, [['items', S.shopItems, all.length], ['reviews', S.shopReviews, reviews.length], ['returns', A.rt.T.rules], ['chain', S.shopChain]].map(([k, t, n]) => el('a', { href: '#' + k, class: tab === k ? 'on' : '', onclick: e => { e.preventDefault(); tab = k; history.replaceState(null, '', location.search + '#' + k); draw(); } }, t, n != null ? el('small', {}, n) : null))));
      if (tab === 'items') {
        const cats = [...new Set(all.map(it => it.category))];
        body.replaceChildren(el('div', { class: 'lbar' }, el('div', { class: 'chips' }, [['', S.all]].concat(cats.map(c => [c, catName(c)])).map(([k, t]) => el('button', { type: 'button', class: 'chip' + (sub === k ? ' on' : ''), onclick: () => { sub = k; draw(); } }, t))),
          segOf([['local', S.rec], ['latest', S.latest], ['priceUp', S.priceUp]], sort, k => { sort = k; draw(); })), all.length ? host : el('div', { class: 'empty-s' }, S.noItems));
        feedInto(host, await A.order(all.filter(it => !sub || it.category === sub), { mode: sort, all: true }));
      } else if (tab === 'reviews') {
        body.replaceChildren(reviews.length ? el('div', { class: 'box' }, reviews.map(([r, it]) => reviewRow(r, it))) : el('div', { class: 'empty-s' }, S.noReviews));
      } else if (tab === 'returns') {
        body.replaceChildren(el('div', { class: 'box retbox' }, A.rt.rulesView(sp.returns, !!(A.AGENTS || []).find(x => x.account === s.account))));
      } else {
        const nets = Object.keys(s.funds || {}).map(Number).sort((a, b) => CAT.chains.findIndex(c => c.id === a) - CAT.chains.findIndex(c => c.id === b));
        if (!nets.includes(net)) net = nets[0];
        const X = (k, v) => scan(k, v, net), f = s.funds[net], av = f ? fundAvail(net, f) : null;
        body.replaceChildren(...(nets.length ? [el('div', { class: 'lbar plain' }, netSeg(nets, net, x => { net = x; store.set('chain', x); draw(); }))] : []), el('div', { class: 'cgrid' },
          el('div', { class: 'cgroup' }, el('h3', {}, S.g_seller),
            crow(S.sellerKey, s.address, { copy: s.address, link: X('address', s.address) }),
            sp.hasAccount ? crow(S.shopAcct, s.account, { copy: s.account }) : null,
            f ? crow(S.vault, f, { copy: f, link: X('address', f) }) : null,
            av != null ? crow(S.fundAvail, `${num(av)} USDC`, { mono: false }) : null),
          (sp.lineage || []).length ? el('div', { class: 'cgroup', id: 'lineage' }, el('h3', {}, S.kc.log), sp.lineage.map(A.lineageRow)) : null,
          ref ? el('div', { class: 'cgroup' }, el('h3', {}, S.referrer),
            crow(L(ref, 'name'), ref.address, { copy: ref.address, link: X('address', ref.address) }),
            ref.declarations.filter(d => d.chain === net).map(d => crow(`${d.bps / 100}% · ${d.clientDays >= 36500 ? '∞' : dur(d.clientDays * 86400)}`, d.id, { copy: d.id }))) : null,
          s.disputes.length ? el('div', { class: 'cgroup' }, el('h3', {}, S.disputesT), s.disputes.map(d => crow(A.outcomeText(d), d.order, { copy: d.order, link: scan('address', d.order, d.chain) })), el('a', { class: 'more', href: 'rulings.html' }, S.rulAll, icon('right', 14))) : null));
      }
    }
    box.replaceChildren(head, tabs, body);
    draw();
  }

  A.pages = Object.assign(A.pages || {}, { feed: pageFeed, agents: pageAgents, agent: pageAgent, category: pageCategory, list: pageList, item: pageItem, shop: pageShop });
  A.gallery = gallery;
})();
