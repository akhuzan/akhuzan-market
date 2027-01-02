/* 代购声明：弹窗与代购页。两处用同一套部件：拼块页眉、四个数、加价与算好的例子、平台与凭证、寄送。
   弹窗只放选人要看的，整份在代购页 */
(function () {
  const A = window.AM, { $, el, icon, ICON, S, L, num, sheetOf, avatarOf, platName, draft, ZONE, emptyState, qs } = A;
  const T = A.words({
    en: {
      done: 'Orders', disp: 'Disputes', dep: 'Deposit', reply: 'Reply', rep: { '1h': 'Within 1 h', '6h': 'Within 6 h', '1d': 'Within a day', slow: 'Over a day' }, zero: 'None',
      of: 'of the listed price', min: v => `At least ¥${v} per order`, flat: 'Per order', free: 'No markup', at: v => `Listed at ¥${v}`, add: v => `+ ¥${v}`, cap: v => `Up to ¥${v} per order`, noCap: 'No limit per order',
      shop: 'Shop', page: 'Full details', ask: 'Send a buying request', askS: 'You pay once the agent has quoted. A contract holds the money until you receive the goods.', none: 'No link? Add a photo or a few words', send: 'Send request', ask1: 'Ask', more: 'More', own: 'This is your own declaration',
      ship: 'Delivery', region: 'To', toN: n => `${n} places in all`,
    },
    zh: {
      done: '成交', disp: '争议', dep: '押金', reply: '回复', rep: { '1h': '1 小时内', '6h': '6 小时内', '1d': '1 天内', slow: '超过 1 天' }, zero: '暂无',
      of: '标价的', min: v => `每单最低 ${v} 元`, flat: '每单', free: '不加价', at: v => `标价 ${v} 元`, add: v => `加 ${v} 元`, cap: v => `每单至多 ${v} 元`, noCap: '每单金额不限',
      shop: '店铺', page: '代购页', ask: '发送代购请求', askS: '代购报价后再付款。货款由合约托管，收货后放款。', none: '没有链接？上传图片或写几个字', send: '发送请求', ask1: '咨询', more: '更多', own: '这是你自己的声明',
      ship: '寄送', region: '寄往', toN: n => `共 ${n} 个国家和地区`,
    },
  }, 'agent');

  /* ---------- 拼块页眉 ----------
     与分享卡片同一套图形、同一种排法。编号定图案：同一位代购永远是同一幅。颜色取样式里的 --t0 至 --t4，深色自己换 */
  const SHAPE = {
    arc: f => `<path d="M100 28A72 72 0 0 0 28 100" fill="none" stroke="${f}" stroke-width="26"/>`,
    waves: f => [88, 62, 36].map(r => `<path d="M${r} 0A${r} ${r} 0 0 1 0 ${r}" fill="none" stroke="${f}" stroke-width="13"/>`).join(''),
    peak: (f, b) => `<path d="M0 100 50 22 100 100Z" fill="${f}"/><path d="M50 22 35.900 44 45 52 52 44 60 51 64.100 44Z" fill="${b}"/>`,
    range: f => `<path d="M0 100V74L28 44 46 62 70 30 100 66V100Z" fill="${f}"/>`,
    sun: f => `<path d="M12 100A38 38 0 0 1 88 100Z" fill="${f}"/>`,
    slope: f => `<path d="M0 0 100 100H0Z" fill="${f}"/>`,
    leaf: f => `<path d="M0 0H50A50 50 0 0 1 100 50V100H50A50 50 0 0 1 0 50Z" fill="${f}"/>`,
    half: f => `<path d="M0 0A50 50 0 0 0 100 0Z" fill="${f}"/><path d="M0 100A50 50 0 0 1 100 100Z" fill="${f}"/>`,
  }, TURN = { arc: 4, waves: 4, slope: 4, leaf: 2, half: 2 }, PAL = [[0, 2], [1, 3], [0, 1], [2, 0], [1, 2], [4, 5]];
  /* 列数给足，按高铺满，只在左右裁：上下总是整块 */
  function tiles(id, cols, rows) {
    let h = 2166136261; for (const c of String(id)) { h ^= c.codePointAt(0); h = Math.imul(h, 16777619); }
    const d = n => { h ^= h << 13; h ^= h >>> 17; h ^= h << 5; return (h >>> 0) % n; }, names = Object.keys(SHAPE), at = {}, t = n => `var(--t${n})`; let o = '';
    for (let y = 0; y < rows; y++) for (let x = 0; x < cols; x++) {
      const near = [at[`${x - 1},${y}`], at[`${x},${y - 1}`]].filter(Boolean); let n, p, k = 0;
      do n = d(names.length); while (near.some(a => a[0] === n) && ++k < 8); k = 0;
      /* 沙色只点几块 */
      do { p = d(PAL.length); if (p === 5 && d(2)) p = d(5); } while (near.some(a => a[1] === p) && ++k < 8);
      at[`${x},${y}`] = [n, p]; const name = names[n], [b, f] = PAL[p];
      o += `<g transform="translate(${x * 100} ${y * 100})"><rect width="100.600" height="100.600" fill="${t(b)}"/><g transform="rotate(${TURN[name] ? d(TURN[name]) * 90 : 0} 50 50)">${SHAPE[name](t(f), t(b))}</g></g>`;
    }
    return `<svg viewBox="0 0 ${cols * 100} ${rows * 100}" preserveAspectRatio="xMaxYMid slice" aria-hidden="true">${o}</svg>`;
  }

  /* ---------- 部件 ---------- */
  const shopOfAgent = ag => (ag.sellers || []).find(k => A.CAT && A.CAT._sellers && A.CAT._sellers.has(k));
  const chips = l => el('div', { class: 'apch' }, l.map(x => el('span', {}, x)));
  const plain = v => num(String(v));
  /* 押金往下舍到分：不把不够说成够 */
  function deposit(ag) {
    const l = Object.entries(ag.funds || {}).map(([c, f]) => A.fundAvail(c, f)).filter(v => v != null);
    return l.length ? plain(Math.floor(Math.max(...l) * 100) / 100) : null;
  }
  const stats = ag => {
    const d = deposit(ag), cell = (v, k, cls) => el('div', { class: cls || '' }, el('b', {}, v), el('span', {}, k));
    return el('div', { class: 'apst' }, cell(plain(ag.completed || 0), T.done), cell(plain(ag.disputes || 0), T.disp), cell(d ? [d, el('small', {}, ' USDC')] : T.zero, T.dep, d ? '' : 'no'), ag.reply ? cell(T.rep[ag.reply], T.reply) : null);
  };
  /* 页眉：头像与名字并排居中，拼块在另一头淡出，不挨着字。full 时简介也写在里面 */
  const head = (ag, tag, acts, full) => {
    const bio = L(ag, 'bio') ? el('p', { class: 'apbio', dir: 'auto' }, L(ag, 'bio')) : null, shop = ZONE === 'buyer' && shopOfAgent(ag);
    return [el('div', { class: 'aphd' }, el('div', { class: 'apban', html: tiles(ag.account, 12, 2) }), avatarOf(A.agentProfile(ag), 'xl'),
      el('div', { class: 'apnm' }, el(tag, { dir: 'auto' }, A.agentName(ag)), el('div', { class: 'aptags' }, A.scopeTag(ag), ag.paused ? el('span', { class: 'sctag off' }, A.bu.T.paused) : null, ag.city ? el('small', { dir: 'auto' }, icon('pin', 13), A.placeName(ag.city)) : null, shop ? el('a', { class: 'apshop', href: 'shop.html?s=' + shop }, T.shop, icon('right', 12)) : null), full ? bio : null, acts || null)), full ? null : bio];
  };

  /* 加价：比例写大，旁边按几个标价算好。例子里第一个落在最低加价上，后面的按比例 */
  const nice = v => { const p = 10 ** Math.floor(Math.log10(v)), m = v / p; return (m < 1.5 ? 1 : m < 3.5 ? 2 : m < 7.5 ? 5 : 10) * p; };
  function samples(ag) {
    const f = ag.fee; if (!f || !f.bps) return [];
    const turn = Number(f.min || 0) * 10000 / f.bps, l = (turn ? [turn / 2, turn * 1.25, turn * 2.5, turn * 5] : [100, 500, 2000]).map(nice).filter((v, i) => !i || v > turn);
    const fit = [...new Set(l)].filter(v => v >= 10 && (!ag.cap || v <= ag.cap));
    if (ag.cap && fit.length < 3 && !fit.includes(ag.cap) && ag.cap >= turn) fit.push(ag.cap);
    return fit.slice(0, 3).map(v => [v, A.bu.feeOf(f, v * 100) / 100]);
  }
  function fee(ag) {
    const f = ag.fee || {}, pct = f.bps ? f.bps / 100 + '%' : null, ex = samples(ag), rule = L(ag, 'rule');
    return el('section', { class: 'apfee' },
      el('div', { class: 'apbig' }, el('span', {}, S.ag.rule), el('b', {}, pct ? A.LANG === 'zh' ? [el('small', {}, T.of), pct] : [pct, el('small', {}, T.of)] : Number(f.min) ? [el('small', {}, T.flat), `${plain(f.min)} ${A.bu.T.yuan}`] : rule ? '—' : T.free), el('small', {}, pct && Number(f.min) ? el('span', {}, T.min(plain(f.min))) : null, el('span', {}, ag.cap ? T.cap(plain(ag.cap)) : T.noCap))),
      ex.length ? el('dl', { class: 'apex' }, ex.map(([a, b]) => el('div', {}, el('dt', {}, T.at(plain(a))), el('dd', {}, T.add(plain(b)))))) : null,
      rule ? el('p', { class: 'aprule', dir: 'auto' }, rule) : null);
  }
  const block = (k, ...v) => el('section', { class: 'apb' }, el('h3', {}, k), v);
  const proofs = ag => block(S.ag.proofs, ag.proofs.length ? chips(ag.proofs.map(k => S.src.proof[k])) : el('p', { class: 'hint' }, '—'));
  const platforms = ag => block(S.ag.platsK, chips(ag.platforms.map(platName)));
  /* 寄往：国家不多的逐个写，带国旗；多的按大洲 */
  function where(ag, max) {
    const l = [ag.home === false ? null : [A.pl.flag('CN'), S.ag.home]].concat(ag.ship ? A.pl.chunks(ag.ship.to).map(x => [x.c ? A.pl.flag(x.c) : null, x.t]) : []).filter(Boolean);
    return chips(max && l.length > 8 ? l.slice(0, max).concat([[el('b', {}, T.toN(ag.ship.to.length))]]) : l);
  }
  const service = ag => !ag.ship ? null : el('dl', { class: 'apsv' }, [[S.ag.channelsK, ag.ship.channels.map(k => S.ag.ch[k]).join(S.sep)], ag.ship.forwarder ? [S.ag.forwarderK, L(ag.ship, 'forwarder')] : null, [S.ag.mergeK, ag.ship.merge ? S.ag.yes : S.ag.no], ag.ship.storage ? [S.ag.storageK, S.ag.storageN(ag.ship.storage)] : null].filter(Boolean).map(([k, v]) => el('div', {}, el('dt', {}, k), el('dd', { dir: 'auto' }, v))));
  /* 照「我的规则」里的标准看 */
  const standard = ag => { const why = A.agentShort(ag); return why == null ? null : el('p', { class: 'apstd' + (why.length ? ' bad' : '') }, icon(why.length ? 'flag' : 'check', 14), el('span', {}, S.ru.stdK + S.sep + (why.length ? why.join(S.sep) : S.ru.pass))); };
  const map = ag => { const c = A.pl.place.get(); return A.map.worldMap({ value: () => A.map.coverOf(ag), focus: () => c && c !== 'CN' && ag.ship.to.includes(c) ? c : '' }).el; };
  /* 寄到他所在地要多少、多久 */
  function mine(ag) {
    const c = A.pl.place.get(); if (!ag.ship || !c || c === 'CN' || !ag.ship.to.includes(c)) return null;
    return el('div', { class: 'apto' }, el('b', {}, A.pl.flag(c), A.pl.nameOf(c)), A.pl.shipRows(ag, c).map(([k, v]) => el('span', {}, k, el('b', {}, v))));
  }

  const request = ag => { const r = A.pastedReq() || {}; draft.set('req', Object.assign(r, { to: ag.account })); location.href = 'request.html'; };

  /* 先问一句：与这位代购的会话，以后发的请求也在这一段里 */
  const talk = ag => A.needLogin(async () => {
    try { const r = await A.api('POST', '/conversations', { agent: ag.account }); location.href = 'messages.html#c=' + r.id; }
    catch (e) { A.toast(e.code === 'E_FORBIDDEN' ? T.own : e.code === 'E_RATE' ? S.rate : e.code === 'E_NOT_FOUND' ? S.ag.noAgent : S.netErr); }
  });
  /* 收藏键：word 时带字 */
  function saveKey(ag, cls, word) {
    const b = el('button', { type: 'button', class: cls + ' apsave', 'data-save': ag.account }), paint = () => { const on = A.agentSaved(ag.account); b.classList.toggle('faved', on); b.setAttribute('aria-pressed', String(on)); b.title = S.fav; b.setAttribute('aria-label', S.fav); b.replaceChildren(icon('heart', 16), word ? el('span', {}, on ? S.favOn : S.fav) : ''); };
    b.onclick = () => { A.toggleAgent(ag.account, paint); paint(); }; paint(); return b;
  }
  const askKey = (ag, cls, word) => el('button', { type: 'button', class: cls + ' aptalk', title: T.ask1, 'aria-label': T.ask1, onclick: () => talk(ag) }, icon('chat', 16), word ? el('span', {}, T.ask1) : null);
  /* 不常用的收在「更多」里 */
  function moreKey(items) {
    const list = el('div', { class: 'apmenu', role: 'menu', hidden: true }), b = el('button', { type: 'button', class: 'btn sm icon-only', id: 'ag-more', 'aria-label': T.more, title: T.more, 'aria-haspopup': 'menu', 'aria-expanded': 'false', html: ICON.dots });
    const host = el('span', { class: 'apmore' }, b, list), shut = e => { if (e && host.contains(e.target) && e.type === 'click') return; open_(false); }, esc = e => { if (e.key === 'Escape') { open_(false); b.focus(); } };
    function open_(on) { list.hidden = !on; b.setAttribute('aria-expanded', String(on)); document[on ? 'addEventListener' : 'removeEventListener']('click', shut, true); document[on ? 'addEventListener' : 'removeEventListener']('keydown', esc); if (on) { list.replaceChildren(...items.map(([id, ic, t, go]) => el('button', { type: 'button', role: 'menuitem', id, onclick: () => { open_(false); go(); } }, icon(ic, 15), t()))); list.querySelector('button').focus({ preventScroll: true }); } }
    b.onclick = () => open_(list.hidden); return host;
  }

  /* ---------- 弹窗 ---------- */
  function open(ag) {
    const buyer = ZONE === 'buyer';
    const foot = !buyer ? null : [askKey(ag, 'btn', true), saveKey(ag, 'btn', true), /* copy：上面有关闭键，底下不另放「取消」 */ el('a', { class: 'btn copy', href: A.agentHref(ag) }, icon('doc', 16), el('span', {}, T.page)), ag.paused ? null : el('button', { type: 'button', class: 'btn primary', id: 'ag-ask', onclick: () => request(ag) }, T.send)].filter(Boolean);
    const sh = sheetOf('', el('div', { class: 'ap' }, head(ag, 'h2'), stats(ag), ag.paused ? el('p', { class: 'hint warn' }, A.bu.T.pausedHint) : null, standard(ag), fee(ag),
      mine(ag), el('div', { class: 'aprows' }, platforms(ag), block(T.region, where(ag, 5)), proofs(ag))), foot);
    if (buyer) $('.sheet header', sh.mask).prepend(A.sh.key('x', false, 'agent', ag.account));
    sh.mask.classList.add('apmask'); $('.sheet', sh.mask).setAttribute('aria-label', A.agentName(ag)); return sh;
  }

  /* 一份声明的全部内容，给判官后台看 */
  const view = ag => el('div', { class: 'ap flat' }, head(ag, 'h2'), stats(ag), fee(ag), block(T.region, where(ag), service(ag)), platforms(ag), proofs(ag), A.bu.serviceView(ag));

  /* ---------- 代购页 ---------- */
  async function page(reviewRow) {
    const box = $('#agentpage'), G = S.ag;
    await A.loadCatalog(); await A.loadAgents();
    const a = (qs.get('a') || '').toLowerCase(), ag = (A.AGENTS || []).find(x => x.account === a);
    if (!ag) { box.replaceChildren(emptyState(G.noAgent, G.noAgentSub, el('a', { class: 'btn primary', href: 'agents.html' }, G.all))); return; }
    document.title = `${A.agentName(ag)} · ${A.BRAND}`;
    const err = el('div', { class: 'err', id: 'ag-err' }), rv = ag.reviews || [];
    const go = (link, p) => {
      if (!ag.platforms.includes(p)) { err.textContent = G.notTaken(platName(p)); err.classList.add('on'); return; }
      draft.set('req', { links: [{ link, platform: p }], to: ag.account }); location.href = 'request.html';
    };
    const hidden = () => A.rulesOf().agents.hide.includes(ag.account), blockNote = el('p', { class: 'rnote solo', hidden: !hidden() }, S.ru.blockedAgent);
    const acts = el('div', { class: 'apacts' }, askKey(ag, 'btn sm', true), saveKey(ag, 'btn sm', true), A.sh.key('btn sm icon-only', false, 'agent', ag.account),
      moreKey([['blockagent', 'x', () => hidden() ? S.ru.unblock : S.ru.block, () => { A.toggleBlock('agent', ag.account); blockNote.hidden = !hidden(); }], ['ag-report', 'flag', () => S.report, () => A.openReport('agent', ag.account)]]));
    const ask = el('aside', { class: 'apask' }, el('h2', {}, T.ask), ag.paused ? el('p', { class: 'hint warn' }, A.bu.T.pausedHint) : [A.pasteBox(go, false, T.send), err, el('button', { type: 'button', class: 'linkbtn', id: 'ag-nolink', onclick: () => { draft.del('req'); request(ag); } }, T.none), el('p', { class: 'hint' }, T.askS)]);
    box.replaceChildren(
      el('div', { class: 'crumb' }, el('a', { href: 'agents.html' }, G.listT), el('span', { class: 'sep' }, '/'), el('span', {}, A.agentName(ag))), blockNote,
      el('div', { class: 'ap appage' }, el('div', { class: 'aptop' }, head(ag, 'h1', acts, true), stats(ag)), ask,
        el('div', { class: 'apmain' }, standard(ag), fee(ag), el('div', { class: 'aptwo' }, platforms(ag), proofs(ag)),
          el('section', { class: 'apsec', id: 'delivery' }, el('h2', {}, T.ship), mine(ag), ag.ship ? map(ag) : where(ag), service(ag), A.bu.serviceView(ag)),
          el('section', { class: 'apsec', id: 'returns' }, el('h2', {}, A.rt.T.rules), A.rt.rulesView(ag.returns, true)),
          rv.length ? el('section', { class: 'apsec', id: 'reviews' }, el('h2', {}, G.agentRv), rv.slice().reverse().map(r => reviewRow(r))) : null)));
  }
  A.ap = { T, tiles, open, view, page };
})();
