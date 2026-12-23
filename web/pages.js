/* 圣山市场 · 各页：首页、分类、列表、商品、店铺。其余页在 pages2.js。 */
(function () {
  'use strict';
  const A = window.AM;
  const { $, $$, qs, B, PAGE, ROOT, LANG, S, ICON, catIcon, el, icon, short, num, toast, store, fmtTime, dur, isIOS, isMobile, copyText, avatarOf, crow, emptyState, segOf, sheetOf,
    L, sellerOf, shopOf, catOf, catName, subOf, subName, chainOf, netName, prefChain, scan, netSeg, img, staged, fundAvail, BRAND, card, feedInto, skeleton } = A;
  const fail = host => host.replaceChildren(emptyState(S.loadErr));

  /* ---------- 代购入口：粘贴链接的框、支持的平台、三步 ---------- */
  function dgHero(host, go) {
    if (!host) return;
    const G = S.ag, ps = (A.CAT.platforms || []).filter(p => p.id !== 'other');
    host.replaceChildren(
      el('div', { class: 'dgmain' }, el('h2', {}, G.hero), el('p', {}, G.heroSub),
        A.pasteBox(go || (() => { location.href = 'request.html'; }), true),
        el('div', { class: 'plats' }, el('span', { class: 'lb' }, G.takes), ps.slice(0, 9).map(p => el('span', {}, A.platName(p.id))), el('span', { class: 'lb' }, G.any)),
        el('ol', { class: 'how3' }, G.how.map(([h, t], i) => el('li', {}, el('i', {}, String(i + 1)), el('span', {}, el('b', {}, h), t))))));
  }
  /* ---------- 代购名单：按平台筛，次序由服务器给 ---------- */
  async function pageAgents() {
    const box = $('#agentspage');
    try { await A.loadCatalog(); } catch (e) { return fail(box); }
    await A.loadAgents();
    const G = S.ag, ids = () => (A.CAT.platforms || []).map(p => p.id);
    let plat = ids().includes(location.hash.slice(1)) ? location.hash.slice(1) : '', scope = '';
    const taken = new Set((A.AGENTS || []).flatMap(a => a.platforms));
    let seq = 0;
    async function draw() {
      const mine = ++seq, list = await A.rankedAgents(plat, null, scope);
      if (mine !== seq) return;
      const req = A.pastedReq();
      const chips = [['', G.anyPlat]].concat(ids().filter(p => taken.has(p) || p === plat).map(p => [p, A.platName(p)]));
      box.replaceChildren(
        el('div', { class: 'pagehead' }, el('h1', {}, G.listT)),
        A.pasteBox((link, p) => { plat = p; history.replaceState(null, '', '#' + p); draw(); }),
        req && req.platform === plat ? el('p', { class: 'found' }, el('span', { class: 'plattag' }, G.found(A.platName(plat))), el('span', { class: 'mono faint' }, A.hostOf(req.link))) : null,
        el('div', { class: 'chips' }, chips.map(([k, t]) => el('button', { type: 'button', class: 'chip' + (k === plat ? ' on' : ''), onclick: () => { plat = k; history.replaceState(null, '', k ? '#' + k : location.pathname); draw(); } }, t))),
        el('div', { class: 'chips', id: 'ag-scope' }, [['', G.anyScope], ['home', G.sc.home], ['abroad', G.sc.abroad]].map(([k, t]) => el('button', { type: 'button', class: 'chip' + (k === scope ? ' on' : ''), 'data-k': k, onclick: () => { scope = k; draw(); } }, t))),
        A.rulesNote(list.hidden || 0, true),
        list.length ? el('div', { class: 'ags' }, list.map(ag => A.agentCard(ag))) : emptyState(scope ? G.noneScope : plat ? G.noneFor(A.platName(plat)) : G.none));
    }
    addEventListener('hashchange', () => { const k = location.hash.slice(1); if (ids().includes(k) && k !== plat) { plat = k; draw(); } });
    draw();
  }

  /* ---------- 代购页：一位代购的声明，可以直接把链接发给他。这一页的地址就是发给别人的那条 ---------- */
  async function pageAgent() {
    const box = $('#agentpage'), G = S.ag;
    try { await A.loadCatalog(); } catch (e) { return fail(box); }
    await A.loadAgents();
    const a = (qs.get('a') || '').toLowerCase(), ag = (A.AGENTS || []).find(x => x.account === a);
    if (!ag) { box.replaceChildren(emptyState(G.noAgent, G.noAgentSub, el('a', { class: 'btn primary', href: 'agents.html' }, G.all))); return; }
    document.title = `${A.agentName(ag)} · ${A.BRAND}`;
    const err = el('div', { class: 'err', id: 'ag-err' });
    const go = (link, p) => {
      if (!ag.platforms.includes(p)) { err.textContent = G.notTaken(A.platName(p)); err.classList.add('on'); return; }
      try { sessionStorage.setItem('am.req', JSON.stringify({ links: [{ link, platform: p }], to: ag.account })); } catch (e) { }
      location.href = 'request.html';
    };
    const rv = ag.reviews || [];
    const blockBtn = el('button', { type: 'button', class: 'linkbtn', id: 'blockagent' }), blockNote = el('p', { class: 'rnote solo', hidden: true }, S.ru.blockedAgent);
    const setB = () => { const on = A.rulesOf().agents.hide.includes(ag.account); blockBtn.textContent = on ? S.ru.unblock : S.ru.block; blockNote.hidden = !on; };
    blockBtn.onclick = () => { A.toggleBlock('agent', ag.account); setB(); };
    setB();
    box.replaceChildren(
      el('div', { class: 'crumb' }, el('a', { href: 'agents.html' }, G.listT), el('span', { class: 'sep' }, '/'), el('span', {}, A.agentName(ag))),
      el('div', { class: 'agentpage' },
        A.pasteBox(go, false, G.askAgent), err,
        A.agentView(ag),
        el('div', { class: 'agshare' }, A.copyAgentLink(ag), blockBtn),
        blockNote,
        rv.length ? el('section', { class: 'sec', id: 'reviews' }, el('h2', {}, G.agentRv), el('div', { class: 'box' }, rv.slice().reverse().map(r => reviewRow(r)))) : null));
  }

  /* ---------- 代购请求：链接、规格、收货城市，选一位或几位接这个平台的代购 ---------- */
  async function pageRequest() {
    const box = $('#request'), G = S.ag;
    try { await A.loadCatalog(); } catch (e) { return fail(box); }
    await A.loadAgents();
    /* 请求在这个标签页里记着：链接（至多 10 条）、收货地、点名的代购。从首页粘贴过来的是一条链接 */
    let req = A.pastedReq();
    if (req && req.link && !req.links) req = { links: [{ link: req.link, platform: req.platform }], country: req.country, to: req.to };
    const keep = r => { req = r; try { sessionStorage.setItem('am.req', JSON.stringify(r || null)); } catch (e) { } };
    const picked = new Set(req && req.to ? [req.to] : []);
    const spec = el('input', { class: 'inp', id: 'rq-spec', maxlength: 200, placeholder: G.specPh });
    const city = el('input', { class: 'inp', id: 'rq-city', maxlength: 40, placeholder: G.cityPh });
    const note = el('textarea', { class: 'ta sm', id: 'rq-note', maxlength: 500, placeholder: G.notePh });
    const dest = el('select', { class: 'sel', id: 'rq-dest' }, ['CN', ...A.countries()].map(cc => el('option', { value: cc }, A.ccName(cc))));
    dest.value = (req && req.country) || 'CN';
    const destHint = el('p', { class: 'hint', hidden: dest.value === 'CN' }, G.destHint);
    dest.addEventListener('change', () => { keep(Object.assign({}, req, { country: dest.value })); destHint.hidden = dest.value === 'CN'; refresh(); });
    const err = el('div', { class: 'err' }), pickHost = el('div', { class: 'pick' }), sendBtn = el('button', { type: 'button', class: 'btn primary lg' });
    const fail_ = m => { err.textContent = m; err.classList.add('on'); };
    const plats = () => [...new Set(req.links.map(l => l.platform))];
    /* 名单的次序由服务器给：链接或收货地变了才重新问，点选只重画 */
    let list = [], pseq = 0;
    async function refresh() { const mine = ++pseq, l = await A.rankedAgents(plats(), dest.value); if (mine !== pseq) return; list = l; drawPick(); }
    function drawPick() {
      const c = dest.value, names = plats().map(A.platName).join(S.sep);
      for (const a of [...picked]) if (!list.some(x => x.account === a)) picked.delete(a);
      sendBtn.textContent = G.send(picked.size);
      pickHost.replaceChildren(...[A.rulesNote(list.hidden || 0, true)].filter(Boolean), ...[].concat(list.length ? list.map(ag => A.agentCard(ag, { on: picked.has(ag.account), attrs: { 'aria-pressed': picked.has(ag.account) },
        onclick: () => { err.classList.remove('on'); if (picked.has(ag.account)) picked.delete(ag.account); else if (picked.size >= 5) return fail_(G.pickMax); else picked.add(ag.account); drawPick(); } }))
        : el('div', { class: 'empty-s' }, c === 'CN' ? G.noneFor(names) : G.noneForDest(names, A.ccName(c)))));
    }
    sendBtn.onclick = () => {
      err.classList.remove('on');
      if (!picked.size) return fail_(G.ePick);
      A.needLogin(async () => {
        sendBtn.disabled = true;
        try {
          const made = await A.api('POST', '/requests', { agents: [...picked], links: req.links.map(l => l.link), country: dest.value, spec: spec.value.trim(), city: city.value.trim(), note: note.value.trim() });
          keep(null);
          location.href = 'messages.html#c=' + made[0].id;
        } catch (e) { sendBtn.disabled = false; fail_(e.code === 'E_RATE' ? S.rate : G.eSend); }
      });
    };
    function draw() {
      const empty = !req || !req.links || !req.links.length;
      box.parentElement.classList.toggle('col', empty); // 只有一个粘贴框时整栏居中，选代购时两栏占满
      if (empty) {
        return box.replaceChildren(el('div', { class: 'pagehead' }, el('h1', {}, G.reqT)),
          el('div', {}, A.pasteBox((link, plat) => { keep(Object.assign({}, req, { links: [{ link, platform: plat }] })); draw(); })));
      }
      refresh();
      /* 每条链接一行，可移除；再加一条走同一个粘贴框 */
      const rows = req.links.map((l, k) => el('div', { class: 'linkbox' }, el('span', { class: 'plattag' }, A.platName(l.platform)),
        el('a', { class: 'mono', href: l.link, target: '_blank', rel: 'noopener noreferrer nofollow' }, l.link),
        el('button', { type: 'button', class: 'linkbtn', onclick: () => { keep(Object.assign({}, req, { links: req.links.filter((_, x) => x !== k) })); draw(); } }, req.links.length > 1 ? G.removeLink : G.change)));
      const addErr = el('div', { class: 'err' });
      const add = req.links.length < 10 ? el('details', { class: 'more-opt addlink' }, el('summary', {}, G.addLink),
        A.pasteBox((link, plat) => {
          if (req.links.some(x => x.link === link)) { addErr.textContent = G.linkDup; addErr.classList.add('on'); return; }
          keep(Object.assign({}, req, { links: [...req.links, { link, platform: plat }] })); draw();
        }, false, G.addBtn), addErr) : el('p', { class: 'hint' }, G.linkMax);
      box.replaceChildren(
        el('div', { class: 'pagehead' }, el('h1', {}, G.reqT)),
        el('div', { class: 'reqpage' },
          el('div', { class: 'form inline' },
            el('label', {}, G.linksL), el('div', { class: 'links' }, rows), add,
            el('label', { for: 'rq-dest' }, G.destL), dest, destHint,
            el('label', { for: 'rq-spec' }, G.spec), spec, el('label', { for: 'rq-city' }, G.city), city, el('label', { for: 'rq-note' }, G.note), note,
            err, el('div', { class: 'acts' }, sendBtn)),
          el('div', {}, el('div', { class: 'sech first' }, el('h2', {}, G.pick), el('span', { class: 'faint' }, [plats().map(A.platName).join(S.sep), dest.value === 'CN' ? null : A.ccName(dest.value)].filter(Boolean).join(S.sep))), pickHost)));
    }
    draw();
  }

  /* ---------- 首页 ---------- */
  async function pageFeed() {
    const host = $('#feed'); skeleton(host);
    try { await A.loadCatalog(); } catch (e) { return fail(host); }
    const CAT = A.CAT;
    /* 预览版：一句说明；配置了样张版的地址就跟一个「进入预览」，同语言打开 */
    if (A.locked() && !$('#preview')) {
      const pv = A.previewUrl();
      $('#dg').before(el('div', { class: 'previewnote', id: 'preview' }, el('span', {}, S.preview),
        pv ? el('a', { class: 'btn sm', id: 'enterpreview', href: pv + (LANG === 'en' ? '/en/' : '/') }, S.enterPreview, icon('right', 14)) : null));
    }
    /* 帮助推广：同一个样子的条带，排在预览版那条下面；预览版那条不在时它就是第一条 */
    if (!$('#promonote')) $('#dg').before(el('div', { class: 'previewnote', id: 'promonote' }, el('span', {}, S.promoNote), el('a', { class: 'btn sm', href: 'promote.html' }, S.fe.refGo, icon('right', 14))));
    dgHero($('#dg'));
    A.loadAgents().then(async () => {
      const top = (await A.rankedAgents()).slice(0, 4), box = $('#agents');
      if (!top.length) { $('#agentsec').hidden = true; return; }
      box.replaceChildren(...top.map(ag => A.agentCard(ag)));
    });
    /* 各分类排在左边三分之二里（放不下就在那里面折行），「全部分类」单独留在右边 */
    $('#cats').replaceChildren(el('div', { class: 'catlist' }, CAT.categories.map(c => el('a', { class: 'cat', href: `list.html?c=${c.id}` }, c[LANG]))),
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
      rail.replaceChildren(...CAT.categories.map(c => el('button', { type: 'button', class: c.id === cur ? 'on' : '', 'aria-current': c.id === cur ? 'true' : null, onclick: () => { cur = c.id; history.replaceState(null, '', '?c=' + c.id); const lg = $('.langsw'); if (lg) lg.href = lg.href.split('?')[0] + '?c=' + c.id; draw(); scrollTo({ top: 0 }); } }, el('span', { class: 'ci', html: catIcon(c.id) }), el('span', {}, c[LANG]))));
      const c = catOf(cur), items = CAT.items.filter(it => it.category === cur);
      pane.replaceChildren(
        el('div', { class: 'cphead' }, el('h1', {}, c[LANG]), el('a', { class: 'more', href: 'list.html?c=' + cur }, S.seeAll(items.length), icon('right', 14))),
        el('div', { class: 'subtiles' }, c.subs.map(s => {
          const its = items.filter(it => it.sub === s.id), cover = its.find(x => x.images[0]);
          return el('a', { class: 'subtile' + (its.length ? '' : ' none'), href: `list.html?c=${cur}&s=${s.id}` },
            el('span', { class: 'th' }, cover ? el('img', { src: img(cover.images[0], 480), alt: '', loading: 'lazy' }) : el('span', { class: 'ci', html: catIcon(c.id) })),
            el('b', {}, s[LANG]), el('small', {}, S.countN(its.length)));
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
      history.replaceState(null, '', '?' + p); const lg = $('.langsw'); if (lg) lg.href = lg.href.split('?')[0] + '?' + p;
      document.title = (st.q ? st.q : c ? (st.s ? subName(st.c, st.s) : c[LANG]) : S.all) + ' · ' + BRAND;
    };
    if (st.q) { const r = store.get('qs', []).filter(x => x !== st.q); r.unshift(st.q); store.set('qs', r.slice(0, 8)); }
    const base = () => st.c ? CAT.items.filter(it => it.category === st.c) : CAT.items;
    const filtered = items => items.filter(it => (!st.s || it.sub === st.s) && (!st.min || Number(it.price) >= +st.min) && (!st.max || Number(it.price) <= +st.max) && (!st.net || it.chains.includes(+st.net)) && (!st.src || it.assurance === st.src) && (!st.ph || staged(it)));
    const crumb = el('div', { class: 'crumb' }, el('a', { href: 'index.html' }, B.tFeed),
      c ? [el('span', { class: 'sep' }, '/'), el('a', { href: 'list.html?c=' + st.c }, c[LANG])] : null);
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
      head.replaceChildren(el('h1', {}, st.q ? '“' + st.q + '”' : c ? (st.s ? subName(st.c, st.s) : c[LANG]) : S.all), el('span', { class: 'cnt' }, S.countN(n)));
      subs.hidden = !c;
      if (c) subs.replaceChildren(...[{ id: '', [LANG]: S.all }].concat(c.subs).map(s => {
        const k = matched.filter(it => !s.id || it.sub === s.id).length;
        return el('button', { type: 'button', class: 'chip' + (st.s === s.id ? ' on' : '') + (k ? '' : ' dim'), onclick: () => { st.s = s.id; draw(); } }, s[LANG], el('small', {}, k));
      }));
      const priceKey = st.sort === 'priceDn' ? 'priceDn' : 'priceUp';
      const seg = segOf([['local', S.rec], ['latest', S.latest], [priceKey, S.price]], st.sort, k => { st.sort = (k === st.sort && k.startsWith('price')) ? (k === 'priceUp' ? 'priceDn' : 'priceUp') : k; draw(); });
      const pb = seg.lastChild; pb.classList.add('pr'); pb.title = st.sort === 'priceDn' ? S.priceDn : S.priceUp;
      pb.append(el('span', { class: 'arr' + (st.sort === 'priceDn' ? ' dn' : st.sort === 'priceUp' ? ' up' : ''), html: ICON.sort }));
      fbtn.classList.toggle('act', active);
      const old = bar.querySelector('.seg'); if (old) old.replaceWith(seg); else bar.prepend(seg, fbtn);
      feedInto(host, items);
      if (!n) host.append(st.q && !matched.length
        ? emptyState(S.noResult(st.q), S.tryCats, ...CAT.categories.map(k => el('a', { class: 'chip', href: 'list.html?c=' + k.id }, k[LANG])))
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
  function shareBtn(cls) {
    return el('button', { class: cls, type: 'button', 'aria-label': S.share, title: S.share, html: ICON.link, onclick: async () => { if (await copyText(location.href)) toast(S.linkCopied); } });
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
    const s = sellerOf(it), sp = shopOf(s), ph0 = it.phases[0], lp = k => (LANG === 'en' && it.l10n && it.l10n.en && it.l10n.en.phases && it.l10n.en.phases[k]) || null;
    const isStaged = staged(it), full = A.soldOut(it), leftN = A.stockLeft(it);
    /* 数量：一次买几件就是下几笔独立的订单。分期商品一次一件；上限是剩余件数，至多 10 */
    const qtyMax = isStaged || full ? 1 : Math.min(10, leftN == null ? 10 : leftN);
    let qty = 1;
    document.title = L(it, 'title') + ' · ' + BRAND;
    A.logEvent(it, 1);
    const listingFor = id => ph0.listings.find(l => l.chain === id) || ph0.listings[0];
    let Lg = listingFor(prefChain());
    const pp = {};
    const setPP = () => Object.assign(pp, { physical: A.needsAddr(it), id: it.id, link: Lg.payLink, price: ph0.price, count: qty, chainId: Lg.chain, chainName: netName(Lg.chain), guild: LANG === 'en' ? CAT.guild.nameEn : CAT.guild.name });
    setPP();
    const buyPrompt = () => A.openPrompt('buy', pp, { title: S.payTitle, refund: true });
    const shut = A.locked();
    const mainLabel = full ? S.soldOut : shut ? S.locked : isIOS ? S.payAgent : isStaged ? S.payStage(1) : S.pay;
    const payBtn = () => {
      if (full || shut) return el('button', { class: 'btn primary lg', type: 'button', disabled: true }, mainLabel);
      if (isIOS) return el('button', { class: 'btn primary lg', type: 'button', onclick: buyPrompt }, mainLabel);
      return el('a', { class: 'btn primary lg paylink', href: A.payHref(Lg.payLink, it.id, qty), onclick: e => { if (CAT.sample) { e.preventDefault(); toast(S.samplePay); } else store.set('paying', { item: it.id, count: qty }); } }, mainLabel);
    };
    const favBtn = () => {
      const b = el('button', { class: 'pk lg icon-only favbtn', type: 'button', 'aria-label': S.fav, title: S.fav, html: ICON.heart });
      const set = () => { const on = store.get('fav', []).includes(it.id); $$('.favbtn').concat(b).forEach(x => { x.classList.toggle('faved', on); x.setAttribute('aria-pressed', on); }); };
      b.onclick = () => { A.toggleFav(it, null); set(); }; requestAnimationFrame(set); return b;
    };
    const askBtn = cls => sp.hasAccount ? el('button', { class: cls, type: 'button', 'aria-label': S.ask, title: S.ask, onclick: () => openAsk(it) }, icon('chat'), cls.includes('icon-only') ? null : el('span', {}, S.ask)) : null;
    const qrBtn = () => (!isMobile && !full && !shut && window.AMQR) ? el('button', { class: 'pk lg icon-only', type: 'button', 'aria-label': S.payQr, title: S.payQr, html: ICON.qr, onclick: () => CAT.sample ? toast(S.samplePay) : openQr(Lg.payLink) }) : null;
    const R = (k, v) => el('div', { class: 'row' }, el('span', { class: 'k' }, k), el('span', { class: 'v' + (String(v).includes('\n') ? ' two' : '') }, v));
    const disputes = s.disputes.filter(d => d.item === it.id);
    const tags = el('div', { class: 'tags' },
      el('span', { class: 'tag ok' }, icon('check', 12), el('span', {}, S.reviewed)),
      isStaged ? [el('span', { class: 'tag' }, S.phases(it.phases.length)), el('span', { class: 'tag' }, S.firstStage(num(ph0.price)))] : null,
      full ? el('span', { class: 'tag warm' }, S.soldOut) : leftN != null ? el('span', { class: 'tag' + (leftN <= 5 ? ' warm' : '') }, S.left(leftN)) : null,
      it.reviews.length ? el('a', { class: 'tag link', href: '#reviews' }, S.reviewsN(it.reviews.length)) : null);

    const how = it.delivery === 'digital' ? S.digital : [S.physical, it.source ? S.ag.sc.home : it.shipFrom ? S.fromCity(A.placeName(it.shipFrom)) : null].filter(Boolean).join(S.sep);
    /* 交付说明在第一屏给一段，全文在下面的「交付」一节 */
    const noteText = isStaged ? '' : ph0.delivery.onBoard ? ((lp(0) && lp(0).delivery) || ph0.delivery.text || '') : '';
    const info = el('div', { class: 'info' },
      el('h1', {}, L(it, 'title')),
      el('div', { class: 'price' }, el('b', {}, num(it.price)), el('small', {}, 'USDC')),
      tags,
      el('div', { class: 'netpick cards' }, el('span', { class: 'lb' }, S.network),
        A.chainCards(ph0.listings.map(l => l.chain), { role: 'buyer', cur: Lg.chain, onpick: x => { store.set('chain', x); setNet(x); } }),
        el('p', { class: 'hint' }, S.lv.buyHint)),
      qtyMax > 1 ? el('div', { class: 'qty', id: 'qty' }) : null,
      el('div', { class: 'actions' }, el('span', { class: 'payslot' }), isIOS || full || shut ? null : A.promptKey(buyPrompt, true), qrBtn(), favBtn(), shareBtn('pk lg icon-only')),
      el('dl', { class: 'keyfacts' },
        el('div', {}, el('dt', {}, S.deliver), el('dd', {}, isStaged ? S.phases(it.phases.length) : dur(ph0.deliveryWindow))),
        el('div', {}, el('dt', {}, S.confirm), el('dd', {}, dur(ph0.confirmWindow))),
        el('div', {}, el('dt', {}, S.openK), el('dd', { class: 'two' }, S.openV(dur(ph0.openWindow)), ph0.buyerMayOpen ? el('span', { class: 'faint' }, S.sep + S.buyerOpen) : null)),
        leftN != null || full ? el('div', {}, el('dt', {}, S.stk.t), el('dd', { class: full ? 'warn' : '' }, full ? S.stk.out : S.stk.left(leftN))) : null,
        el('div', {}, el('dt', {}, S.howK), el('dd', {}, how)),
        A.needsAddr(it) ? el('div', {}, el('dt', {}, S.addrK), el('dd', {}, S.addrV)) : null,
        el('div', {}, el('dt', {}, S.src.k), el('dd', {}, it.source ? [el('a', { class: 'srclink', href: it.source.url, target: '_blank', rel: 'noopener noreferrer nofollow' }, A.platName(it.source.platform), icon('ext', 13)), it.source.price ? el('span', { class: 'faint' }, `${S.sep}${S.src.price} ${S.src.yuan(num(it.source.price))}`) : null] : S.src.own)),
        it.proofs && it.proofs.length ? el('div', {}, el('dt', {}, S.src.proofsK), el('dd', {}, it.proofs.map(k => S.src.proof[k]).join(S.sep), it.assurance === 'verifiable' || it.assurance === 'recorded' ? el('span', { class: 'asr inline asr-' + it.assurance, title: S.src.asrHint[it.assurance] }, S.src.asr[it.assurance]) : null)) : null,
        el('div', {}, el('dt', {}, S.settle), el('dd', { class: 'settle' })),
        el('div', {}, el('dt', {}, S.depK), el('dd', { class: 'dep' }))),
      sameTiers(it) ? el('div', { class: 'first' }, el('h3', {}, S.tiers), tiersView(ph0, lp(0))) : null,
      noteText ? el('div', { class: 'first' }, el('h3', {}, S.deliveryT), el('p', { class: 'excerpt' }, noteText), el('a', { class: 'more', href: '#delivery' }, S.fullText, icon('right', 14))) : null,
      el('a', { class: 'more', href: '#terms' }, S.viewTerms, icon('right', 14)),
      el('div', { class: 'seller' }, el('a', { class: 'sl', href: 'shop.html?s=' + s.address }, avatarOf(sp), el('div', { class: 'meta' }, el('b', {}, sp.nickname), el('div', {}, [sp.city, S.completedV(s.completed), S.disputes(s.disputes.length)].filter(Boolean).join(' · ')))),
        askBtn('btn sm'), el('a', { class: 'go', href: 'shop.html?s=' + s.address }, S.enter, icon('right', 14))),
      el('button', { type: 'button', class: 'reportlink', onclick: () => A.openReport('item', it.id) }, icon('flag', 13), S.report));

    /* 商品说明与交付说明：Eravon 商品的两段正文，各自全文上板或只上摘要 */
    const docHead = (t, d) => el('div', { class: 'dochead' }, el('h3', {}, t), d && d.onBoard ? el('span', { class: 'tag ok' }, icon('check', 12), el('span', {}, S.onBoard)) : null);
    const hashOnly = d => el('div', { class: 'docoff' }, el('span', {}, S.hashOnly), el('div', { class: 'cbox' }, crow('SHA-256', d.sha256, { copy: d.sha256, full: 'SHA-256 ' + d.sha256 })));
    const deliveryOf = (p, k) => p.delivery.onBoard ? ((lp(k) && lp(k).delivery) || p.delivery.text ? el('div', { class: 'desc' }, (lp(k) && lp(k).delivery) || p.delivery.text) : null) : hashOnly(p.delivery);
    const phases = isStaged ? el('ol', { class: 'phlist' }, it.phases.map((p, k) => el('li', {},
      el('div', { class: 'ph-h' }, el('span', { class: 'n' }, S.phaseN(p.stage)), el('b', {}, (lp(k) && lp(k).title) || p.title), el('span', { class: 'ph-m' }, `${num(p.price)} USDC · ${dur(p.deliveryWindow)}`)),
      deliveryOf(p, k)))) : null;
    const photos = A.PHOTOS[it.id] || [];
    const SECS = [['detail', S.detail], ['delivery', S.delivery], ['terms', S.terms], ['reviews', S.reviews], ['chain', S.chain]];
    const sec = (id, title, ...body) => el('section', { class: 'sec', id }, el('h2', {}, title), ...body);
    const verifyBtn = el('button', { type: 'button', class: 'btn sm' }, icon('shield', 15), el('span', {}, S.verify));
    const verifyOut = el('div', { class: 'vout', hidden: true });
    const lower = el('div', { class: 'lower' },
      el('nav', { class: 'subnav' }, el('div', { class: 'in' }, SECS.map(([id, t]) => el('a', { href: '#' + id, 'data-id': id }, t)))),
      sec('detail', S.detail,
        docHead(S.descT, it.docs.goods),
        el('div', { class: 'desc' }, L(it, 'description')),
        el('div', { class: 'detail-imgs' }, it.images.map(im => el('img', { src: img(im, 960), alt: '', loading: 'lazy', width: im.w, height: im.h })))),
      sec('delivery', S.delivery,
        el('div', { class: 'box' }, isStaged ? null : R(S.deliver, S.deliverV(dur(ph0.deliveryWindow))), R(S.confirm, S.confirmV(dur(ph0.confirmWindow))), R(S.openK, S.openV(dur(ph0.openWindow)) + (ph0.buyerMayOpen ? S.sep + S.buyerOpen : '')), R(S.howK, how), A.needsAddr(it) ? R(S.addrK, S.addrV) : null),
        el('div', { class: 'sub-block' }, docHead(S.deliveryT, isStaged ? null : ph0.delivery), isStaged ? phases : deliveryOf(ph0, 0))),
      sec('terms', S.terms,
        el('div', { class: 'box' }, R(S.price, `${num(it.price)} USDC`), isStaged ? R(S.phaseT, S.phases(it.phases.length)) : null, leftN != null || full ? R(S.stk.t, full ? S.stk.out : S.stk.left(leftN)) : null),
        sameTiers(it) ? null
          : it.phases.map((p, k) => el('div', { class: 'sub-block' }, el('h3', {}, `${S.tiers} · ${S.phaseN(p.stage)}`), tiersView(p, lp(k)))),
        disputes.length ? el('div', { class: 'sub-block' }, el('h3', {}, S.disputesT), el('div', { class: 'cbox' }, disputes.map(d => crow(A.outcomeText(d), d.order, { copy: d.order, link: scan('address', d.order, d.chain) }))), el('a', { class: 'more', href: 'rulings.html' }, S.rulAll, icon('right', 14))) : null),
      sec('reviews', S.reviews, it.reviews.length ? el('div', { class: 'box' }, it.reviews.map(r => reviewRow(r))) : el('div', { class: 'empty-s' }, S.noReviews)),
      el('section', { class: 'sec', id: 'chain' }, el('h2', {}, el('span', {}, S.chain), window.AMVerify ? verifyBtn : null), verifyOut, el('div', { class: 'chainbody' })));

    /* 链上记录随所选网络换：公告板交易、区块与各合约都按那条链的区块浏览器打开 */
    const chainBody = () => {
      const cid = Lg.chain, X = (k, v) => scan(k, v, cid), u = chainOf(cid).usdc, av = fundAvail(cid, Lg.fund), need = A.depositNeed(ph0.amount);
      return el('div', { class: 'cgrid' },
        el('div', { class: 'cgroup' }, el('h3', {}, S.g_item),
          crow(S.network, `${netName(cid)} · ${cid}`, { mono: false }),
          crow(S.boardTx, Lg.tx, { copy: Lg.tx, link: X('tx', Lg.tx) }),
          crow(S.block, '#' + num(Lg.block), { link: X('block', Lg.block) }),
          crow(S.postedAt, fmtTime(Lg.postedAt), { mono: false }),
          crow(S.expiry, fmtTime(Lg.expiry), { mono: false }),
          crow(S.termsHash, Lg.termsHash, { copy: Lg.termsHash }),
          crow(S.listingHash, Lg.hash, { copy: Lg.hash }),
          crow(S.descSha, it.docs.goods.sha256, { copy: it.docs.goods.sha256 }),
          crow(S.deliverySha, ph0.delivery.sha256, { copy: ph0.delivery.sha256 })),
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
      for (const host of [$('#qty', info), $('.qty', side)].filter(Boolean)) host.replaceChildren(el('span', { class: 'lb' }, S.qty),
        el('span', { class: 'stepper' }, el('button', { type: 'button', 'aria-label': '−', disabled: qty <= 1, onclick: () => set(qty - 1) }, '−'), el('b', {}, String(qty)),
          el('button', { type: 'button', 'aria-label': '+', disabled: qty >= qtyMax, onclick: () => set(qty + 1) }, '+')),
        el('small', {}, qty > 1 ? S.qtyNote(qty, num(String(+(qty * Number(ph0.price)).toFixed(6)))) : S.qtyMax(qtyMax)));
    };
    /* 右栏：往下看详情时一直在的购买卡与店铺卡 */
    const buyCard = el('div', { class: 'ocardinfo buycard', id: 'buycard' }), shopCard = el('div', { class: 'ocardinfo shopcard', id: 'shopcard' });
    const side = el('aside', { class: 'oside' }, buyCard, shopCard);
    const brow = (k, v, cls) => el('div', { class: 'brow' }, el('span', {}, k), el('span', { class: cls || '' }, v));
    /* 所选网络上付款这一步此刻的手续费，随读数更新 */
    const payFee = el('span', { id: 'payfee' }, '—');
    /* 买几件就是几笔付款 */
    const drawFee = () => { const r = A.liveOf(Lg.chain), st = r && r.steps.pay; payFee.textContent = !st ? '—' : qty > 1 && st.usd != null ? '$' + (qty * Number(st.usd)).toFixed(6) : A.feeText(st); };
    A.liveSub(payFee, drawFee);
    const drawSide = () => {
      buyCard.replaceChildren(
        el('b', { class: 'bt' }, L(it, 'title')),
        el('div', { class: 'price' }, el('b', {}, num(it.price)), el('small', {}, 'USDC')),
        brow(S.network, netName(Lg.chain)),
        brow(S.lv.feeK, payFee),
        qtyMax > 1 ? el('div', { class: 'qty' }) : null,
        el('div', { class: 'bpay' }, isIOS || full || shut ? payBtn() : el('span', { class: 'pkjoin' }, payBtn(), A.promptKey(buyPrompt))),
        leftN != null && !full ? brow(S.stk.t, S.stk.left(leftN)) : null,
        brow(S.openK, S.openV(dur(ph0.openWindow)), 'two'),
        A.needsAddr(it) ? brow(S.addrK, S.addrV) : null);
      const ok = A.depositOk(it, Lg.chain);
      shopCard.replaceChildren(
        el('a', { class: 'sl', href: 'shop.html?s=' + s.address }, avatarOf(sp), el('div', { class: 'meta' }, el('b', {}, sp.nickname), el('div', {}, [S.completedV(s.completed), S.disputes(s.disputes.length)].join(' · ')))),
        brow(S.depK, ok == null ? '—' : ok ? S.depEnough : S.depLack, ok === false ? 'warn' : ''),
        (why => why == null ? null : brow(S.ru.stdK, why.length ? why.join(S.sep) : S.ru.pass, why.length ? 'warn two' : 'two'))(A.sellerShort(it.seller)),
        el('div', { class: 'bacts' }, askBtn('btn sm'), el('a', { class: 'btn sm', href: 'shop.html?s=' + s.address }, S.enter)));
    };
    const setNet = id => {
      Lg = listingFor(id); setPP(); drawSide(); drawQty(); drawFee();
      $('.settle', info).textContent = 'USDC · ' + netName(Lg.chain);
      const ok = A.depositOk(it, Lg.chain), dep = $('.dep', info);
      dep.textContent = ok == null ? '—' : ok ? S.depEnough : S.depLack; dep.classList.toggle('warn', ok === false);
      $('.payslot', info).replaceWith(el('span', { class: 'payslot' }, payBtn()));
      $('.chainbody', lower).replaceChildren(chainBody());
      verifyOut.hidden = true;
      const bb = $('#buybar'); if (bb) bb.replaceChildren(...[favBtn(), askBtn('pk lg icon-only'), isIOS || full || shut ? null : A.promptKey(buyPrompt, true), payBtn()].filter(Boolean));
    };
    /* 核对：浏览器直接读链，逐项与目录比；不经过本站的服务器 */
    verifyBtn.onclick = async () => {
      /* 样张里的地址与交易在链上没有，读不到任何一项：直说 */
      if (CAT.sample) { toast(S.sampleVerify); return; }
      verifyBtn.disabled = true; verifyOut.hidden = false;
      verifyOut.replaceChildren(el('div', { class: 'vrow' }, el('span', { class: 'vi run' }), el('span', {}, S.verifying)));
      let res; try { res = await window.AMVerify.item(CAT, A.CONF, it, Lg, ROOT, A.depositNeed(ph0.amount)); } catch (e) { res = { checks: [{ k: 'posted', ok: null }], nodes: 0 }; }
      verifyOut.replaceChildren(...res.checks.map(c => el('div', { class: 'vrow ' + (c.ok === true ? 'ok' : c.ok === false ? 'bad' : 'na') },
        el('span', { class: 'vi', html: c.ok === true ? ICON.check : c.ok === false ? ICON.x : ICON.minus }), el('span', { class: 'vk' }, S['v_' + c.k]),
        el('span', { class: 'vv' }, c.k === 'fund' && c.value != null ? S.v_fundV(num(c.value)) : c.ok === true ? S.v_ok : c.ok === false ? S.v_bad : S.v_na))),
        ...(res.nodes ? [el('div', { class: 'vnote' }, S.v_rpc(res.nodes))] : []));
      verifyBtn.disabled = false;
    };

    const all = CAT.items;
    const shopMore = all.filter(x => x.seller === it.seller && x.id !== it.id).slice(0, 10);
    const similar = await A.similarTo(it, all.filter(x => x.seller !== it.seller), 10);
    const c = catOf(it.category);
    box.replaceChildren(
      el('div', { class: 'crumb' }, el('a', { href: 'index.html' }, B.tFeed), el('span', { class: 'sep' }, '/'), el('a', { href: 'list.html?c=' + it.category }, c ? c[LANG] : it.category), el('span', { class: 'sep' }, '/'), el('a', { href: `list.html?c=${it.category}&s=${it.sub}` }, subName(it.category, it.sub))),
      el('div', { class: 'item' }, it.images.length ? gallery(it.images) : el('div', { class: 'gallery' }, el('div', { class: 'main sk' })), info), el('div', { class: 'lowerwrap' }, lower, side),
      el('div', { class: 'strips' }, strip(S.sameShop, shopMore, 'shop.html?s=' + s.address), strip(S.similar, similar, `list.html?c=${it.category}&s=${it.sub}`)));
    document.body.classList.add('has-buybar');
    setNet(Lg.chain);
    /* 小节导航：滚到哪一节，哪一项亮 */
    const links = $$('.subnav a');
    const io = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) links.forEach(a => a.classList.toggle('on', a.dataset.id === e.target.id)); }), { rootMargin: '-40% 0px -55% 0px' });
    SECS.forEach(([id]) => io.observe(document.getElementById(id)));
    const tio = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) { $$('.tier .bar i').forEach(i => { i.style.width = i.dataset.w + '%'; }); tio.disconnect(); } }));
    tio.observe($('.tiers'));
  }
  /* 结案结果的说法：订单、争议两处共用 */
  A.outcomeText = o => { const p = (o.refundBps || 0) / 100, f = S.out[o.outcome]; const c = o.outcome === 'refunded' ? S.cause[o.refundCause] : null; return c || (typeof f === 'function' ? f(p) : f || S.st.closed); };

  /* ---------- 店铺页 ---------- */
  async function pageShop() {
    const box = $('#shop');
    try { await A.loadCatalog(); } catch (e) { return fail(box); }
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
        el('div', { class: 'sh-acts' }, followBtn, blockBtn, shareBtn('btn icon-only'), el('button', { type: 'button', class: 'btn icon-only', 'aria-label': S.report, title: S.report, html: ICON.flag, onclick: () => A.openReport('shop', s.address) }))));
    const reviews = all.flatMap(it => it.reviews.map(r => [r, it])).sort((a, b) => b[0].at.localeCompare(a[0].at));
    let tab = ['items', 'reviews', 'chain'].includes(location.hash.slice(1)) ? location.hash.slice(1) : 'items', sub = '', sort = 'local', net = prefChain();
    const body = el('div', { class: 'sh-body' }), tabs = el('nav', { class: 'subnav static' }), host = el('div', { class: 'feed' });
    async function draw() {
      tabs.replaceChildren(el('div', { class: 'in' }, [['items', S.shopItems, all.length], ['reviews', S.shopReviews, reviews.length], ['chain', S.shopChain]].map(([k, t, n]) => el('a', { href: '#' + k, class: tab === k ? 'on' : '', onclick: e => { e.preventDefault(); tab = k; history.replaceState(null, '', location.search + '#' + k); draw(); } }, t, n != null ? el('small', {}, n) : null))));
      if (tab === 'items') {
        const cats = [...new Set(all.map(it => it.category))];
        body.replaceChildren(el('div', { class: 'lbar' }, el('div', { class: 'chips' }, [['', S.all]].concat(cats.map(c => [c, catName(c)])).map(([k, t]) => el('button', { type: 'button', class: 'chip' + (sub === k ? ' on' : ''), onclick: () => { sub = k; draw(); } }, t))),
          segOf([['local', S.rec], ['latest', S.latest], ['priceUp', S.priceUp]], sort, k => { sort = k; draw(); })), all.length ? host : el('div', { class: 'empty-s' }, S.noItems));
        feedInto(host, await A.order(all.filter(it => !sub || it.category === sub), { mode: sort, all: true }));
      } else if (tab === 'reviews') {
        body.replaceChildren(reviews.length ? el('div', { class: 'box' }, reviews.map(([r, it]) => reviewRow(r, it))) : el('div', { class: 'empty-s' }, S.noReviews));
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
          ref ? el('div', { class: 'cgroup' }, el('h3', {}, S.referrer),
            crow(L(ref, 'name'), ref.address, { copy: ref.address, link: X('address', ref.address) }),
            ref.declarations.filter(d => d.chain === net).map(d => crow(`${d.bps / 100}% · ${d.clientDays >= 36500 ? '∞' : dur(d.clientDays * 86400)}`, d.id, { copy: d.id }))) : null,
          s.disputes.length ? el('div', { class: 'cgroup' }, el('h3', {}, S.disputesT), s.disputes.map(d => crow(A.outcomeText(d), d.order, { copy: d.order, link: scan('address', d.order, d.chain) })), el('a', { class: 'more', href: 'rulings.html' }, S.rulAll, icon('right', 14))) : null));
      }
    }
    box.replaceChildren(head, tabs, body);
    draw();
  }

  A.pages = Object.assign(A.pages || {}, { feed: pageFeed, agents: pageAgents, agent: pageAgent, request: pageRequest, category: pageCategory, list: pageList, item: pageItem, shop: pageShop });
  A.shareBtn = shareBtn;
})();
