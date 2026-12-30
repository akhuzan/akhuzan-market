/* 圣山市场 · 隐私模式：商品说明只以哈希上链的报价与订单。原件由本站加密保存，给买卖双方，争议时给判官；哈希在这台设备上重算 */
(function () {
  'use strict';
  const A = window.AM;
  const { S, el, icon, store, toast, fmtTime, copyText, sheetOf, session } = A;
  const T = S.pv;
  const sha = async t => '0x' + [...new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(t)))].map(b => b.toString(16).padStart(2, '0')).join('');

  /* ---------- 原件：按商品说明的哈希取。只有登录的一方拿得到 ---------- */
  let held = new Map(), whose = null, asking = null; const missed = new Map();
  const owner = () => session.account ? session.account.address : null;
  async function originals(need) {
    if (!session.token) { held = new Map(); whose = null; return held; }
    if (whose !== owner()) { held = new Map(); missed.clear(); whose = owner(); }
    if (need && need.every(s => held.has(s) || Date.now() - (missed.get(s) || 0) < 30000)) return held;
    asking = asking || A.api('GET', '/me/originals').then(r => { held = new Map(r.originals.map(o => [o.sha256, o])); }, () => { }).finally(() => { asking = null; });
    await asking;
    (need || []).forEach(s => { if (!held.has(s)) missed.set(s, Date.now()); });
    return held;
  }
  /* 订单列表：自己是一方的填上商品，别人的写「隐私订单」 */
  async function fill(orders) {
    const hid = orders.filter(o => o.hidden);
    if (hid.length) await originals(hid.map(o => o.goodsSha));
    for (const o of hid) { const x = held.get(o.goodsSha); Object.assign(o, x ? { title: x.title, image: x.image, source: x.source, proofs: x.proofs, assurance: x.assurance, ship: x.ship } : { title: T.order }); }
    return orders;
  }

  /* ---------- 两个选项。勾了商品信息，判决书的一项随之勾上 ---------- */
  const byDefault = () => !!(A.REC ? A.REC.private : store.get('private', false));
  function options(v, changed) {
    const ck = (id, label, sub) => { const i = el('input', { type: 'checkbox', id }); return { i, row: el('label', { class: 'pvopt' }, i, el('span', {}, el('b', {}, label), el('small', {}, sub))) }; };
    const g = ck('pv-goods', T.goods, T.goodsS), r = ck('pv-ruling', T.ruling, T.rulingS);
    const paint = () => { g.i.checked = v.goods; r.i.checked = v.goods || v.ruling; r.i.disabled = v.goods; };
    g.i.onchange = () => { v.goods = g.i.checked; paint(); changed(); };
    r.i.onchange = () => { v.ruling = r.i.checked; paint(); changed(); };
    paint();
    return { el: el('div', { class: 'pvopts', role: 'group', 'aria-label': T.k }, g.row, r.row), paint };
  }
  const said = p => p ? (p.goods ? [T.goods, T.ruling] : p.ruling ? [T.ruling] : []).join(S.sep) : '';

  /* ---------- 报价：重算哈希，与链上的对照 ---------- */
  const seenSums = new Map();
  const sumOf = async t => { if (!seenSums.has(t)) seenSums.set(t, await sha(t)); return seenSums.get(t); };
  async function check(quotes) {
    for (const q of quotes) if (q.hidden) { q.sum = q.original == null ? null : await sumOf(q.original); q.same = q.sum === q.goodsSha; }
    return quotes;
  }
  const save = o => { const a = el('a', { href: URL.createObjectURL(new Blob([o.text], { type: 'text/plain;charset=utf-8' })), download: `goods-${o.sha256.slice(2, 10)}.txt` }); document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 10000); };
  const saveKey = (o, cls) => el('button', { type: 'button', class: cls || 'btn', 'data-save': o.sha256, onclick: () => save(o) }, T.save);
  const read = o => { const pre = el('pre', { class: 'code rawtext', tabindex: '0' }, o.text); sheetOf(T.text, el('div', { class: 'rawdoc' }, pre), saveKey(o, 'btn primary')).mask.classList.add('wide'); };
  const sumRow = (k, v) => el('div', { class: 'pvsum' }, el('span', {}, k), el('code', { dir: 'ltr' }, v), el('button', { type: 'button', class: 'mini', 'aria-label': S.copyV, title: S.copyV, html: A.ICON.copy, onclick: e => copyText(v, e.currentTarget) }));
  const sums = (goods, cls) => el('div', { class: 'pvsums' + (cls ? ' ' + cls : '') }, sumRow(T.sumK, goods || ''));
  /* 点付款时先弹出：商品说明的摘要用大字列着；交付说明在 Eravon 里是全文，所以列全文。付款键在这里。Eravon 打开后它仍留在页面上，两边对着看。pay 是付款键 */
  function paySheet(q, pay) {
    sheetOf(T.checkT, el('div', { class: 'pvcheck' }, el('p', {}, T.compare), sums(q.sum, 'big'), el('div', { class: 'pvnotebox' }, el('b', {}, A.gd.T.note), el('p', { dir: 'auto' }, q.delivery || ''))), pay);
  }
  /* 报价卡里的一段。asked 是请求里勾选的，role 是正看着的一方 */
  function quoteBox(q, asked, role) {
    const out = [], warn = t => el('p', { class: 'hint warn', role: 'alert' }, t);
    if (q.unlinked) out.push(warn(T.unlinked), el('div', { class: 'acts' }, el('a', { class: 'btn sm', href: 'seller-items.html?k=' + q.seller }, T.link)));
    if (asked && asked.goods && !q.hidden) out.push(warn(T.open));
    else if (asked && asked.ruling && q.ruling !== 'digest') out.push(warn(T.noDigest));
    if (!q.hidden) { if (q.ruling === 'digest') out.push(el('div', { class: 'q' }, el('span', {}, T.rulingK), el('span', {}, T.digest))); return out; }
    const o = { text: q.original, sha256: q.goodsSha };
    out.push(el('div', { class: 'q' }, el('span', {}, T.text), el('span', { class: 'pvacts' }, el('button', { type: 'button', class: 'linkbtn', 'data-read': '', onclick: () => read(o) }, T.read), saveKey(o, 'linkbtn'))),
      sums(q.sum));
    if (!q.same) out.push(warn(T.differs));
    return out;
  }

  /* ---------- 判决书只公布哈希摘要 ---------- */
  /* 条款写明「买家要求即可」的：在商品页就能勾，记在这台设备上；到争议时给出要发给判官的那句话 */
  const wants = item => { const m = store.get('digest', {}); return item in m ? !!m[item] : byDefault(); };
  function digestTick(item, changed) {
    const i = el('input', { type: 'checkbox', 'data-digest': item }); i.checked = wants(item);
    i.onchange = () => { store.set('digest', Object.assign({}, store.get('digest', {}), { [item]: i.checked })); if (changed) changed(i.checked); };
    return el('label', { class: 'pvopt' }, i, el('span', {}, el('b', {}, T.ruling), el('small', {}, T.rulingS)));
  }
  /* 订单上勾过或去掉的，只记在这一张单上；没动过的，照买的时候在商品页勾的 */
  const own = () => store.get('digestOrders', {}), wantsOf = (o, k) => k in own() ? own()[k] : wants(o.item);
  /* 订单上的勾：交到本站，判官后台随即看得到。要先认得出这张单是这个账号买的；认不出的，给出验证地址的去处 */
  const sent = new Set(), blocked = new Set(), boxes = new Map();
  function askBox(o) {
    if (o.digest !== 'ask' || !o.events.some(e => e.k === 'opened') || o.status === 'closed') return null;
    /* 争议之前，只给勾过的人看：提过没有、送到没有，当时就知道 */
    const k = o.chain + ':' + o.order;
    if (o.status !== 'disputed' && !o.digestAsked && !wantsOf(o, k) && !(o.item in store.get('digest', {})) && !(k in own())) return null;
    const note = el('p', { class: 'hint', role: 'status' }), i = el('input', { type: 'checkbox', 'data-digest': o.item }), acts = el('div', { class: 'acts' });
    const say = (t, bad) => { note.textContent = t || ''; note.hidden = !t; note.classList.toggle('warn', !!bad); };
    const show = () => { i.checked = !!o.digestAsked; acts.replaceChildren(); say(o.digestAsked ? T.asked : ''); };
    const put = async on => {
      i.disabled = true; say('');
      try { await A.api(on ? 'PUT' : 'DELETE', `/digest/${o.chain}/${o.order}`); blocked.delete(k); const b = boxes.get(k); b.o.digestAsked = on; b.show(); }
      catch (e) { const b = boxes.get(k); b.o.digestAsked = !on; b.show(); if (e.code === 'E_FORBIDDEN') { blocked.add(k); b.lack(); } else b.say(e.code === 'E_RATE' ? S.rate : S.netErr, true); }
      i.disabled = false;
    };
    const lack = () => { say(session.token ? T.prove : T.signIn, true); acts.replaceChildren(session.token ? el('a', { class: 'btn sm', href: 'me.html#security' }, T.proveGo) : el('button', { type: 'button', class: 'btn sm', onclick: () => A.openLogin(() => location.reload()) }, S.login)); };
    i.onchange = () => { store.set('digestOrders', Object.fromEntries(Object.entries(Object.assign({}, own(), { [k]: i.checked })).slice(-200))); session.token ? put(i.checked) : (i.checked = false, lack()); };
    /* 等回音时页面可能重画过：结果写到眼下看得见的那一份上 */
    boxes.set(k, { o, show, lack, say }); show();
    /* 买的时候就勾了的，替买家交一次 */
    if (!o.digestAsked && wantsOf(o, k)) { if (!session.token || blocked.has(k)) lack(); else if (!sent.has(k)) { sent.add(k); put(true); } }
    return el('section', { class: 'pvhand' }, el('label', { class: 'pvopt' }, i, el('span', {}, el('b', {}, T.ruling), el('small', {}, T.rulingS))), note, acts);
  }
  /* 订单详情里的一段：两个摘要与原件 */
  function detail(o) {
    if (!o.hidden) return null;
    const x = held.get(o.goodsSha);
    return el('div', { class: 'pvdetail' }, sums(o.goodsSha), x ? el('div', { class: 'acts' }, el('button', { type: 'button', class: 'btn sm', 'data-read': '', onclick: () => read(x) }, T.view), saveKey(x, 'btn sm')) : el('p', { class: 'hint' }, session.token ? T.noText : T.login));
  }

  /* ---------- 判官后台（judge.html）：只有配置里写的判官账号打得开。列出全部争议订单：双方正在和解的、要裁决的，隐私订单附原件 ---------- */
  const JW = {
    zh: { t: '判官后台', in: '请登录判官账号', none: '未找到该页面', open: '待裁决', talk: '和解中', past: '已结案', empty: '没有待裁决的订单', emptyTalk: '没有和解中的订单', emptyPast: '没有已结案的订单', talks: { settling: (p, d) => `双方已同意退还 ${p}%，卖家须在 ${d} 前发出和解。`, overdue: p => `双方已同意退还 ${p}%，但逾期没有和解，需要裁决。`, offered: p => `卖家提出退还 ${p}%，买家没有同意。`, asked: p => `买家申请退还 ${p}%，卖家没有同意。`, none: '双方没有商定退款比例。' }, order: '订单地址', caseId: '案件编号', at: '申请退款', seller: '卖家', buyer: '买家', chain: '链上摘要', mine: '原件摘要', same: '原件与链上一致', diff: '原件与链上不一致', gone: '本站没有这张订单的原件，请由买卖双方提交', pub: '商品信息公开', rule: '判决书', must: '只公布哈希摘要', may: '买家可以要求只公布哈希摘要，目前没有要求', did: '买家要求只公布哈希摘要' },
    en: { t: 'Judge’s desk', in: 'Please sign in with the judge account', none: 'Page not found', open: 'To rule', talk: 'Settling', past: 'Closed', empty: 'No orders to rule', emptyTalk: 'No orders being settled', emptyPast: 'No closed orders', talks: { settling: (p, d) => `Both sides agree to refund ${p}%. The seller sends the settlement by ${d}.`, overdue: p => `Both sides agreed to refund ${p}%, but no settlement came in time: a ruling is needed.`, offered: p => `The seller offers to refund ${p}%; the buyer has not agreed.`, asked: p => `The buyer asks for ${p}% back; the seller has not agreed.`, none: 'The two sides have agreed on no share.' }, order: 'Order address', caseId: 'Case ID', at: 'Refund requested', seller: 'Seller', buyer: 'Buyer', chain: 'Digest on chain', mine: 'Digest of the original', same: 'The original matches the chain', diff: 'The original does not match the chain', gone: 'This site does not hold the original for this order; ask the two sides for it', pub: 'Goods are public', rule: 'Ruling', must: 'publish as a hash only', may: 'The buyer may ask for a hash only and has not asked', did: 'The buyer asked for a hash only' },
  };
  async function judge() {
    const box = A.$('#judge'), J = JW[A.LANG === 'zh' ? 'zh' : 'en'], none = t => el('div', { class: 'empty-s' }, t);
    try { await A.loadCatalog(); } catch (e) { return box.replaceChildren(A.emptyState(S.loadErr)); }
    if (!await A.me()) return box.replaceChildren(A.emptyState(J.in, null, el('button', { type: 'button', class: 'btn primary', id: 'jd-login', onclick: () => A.openLogin(() => location.reload()) }, S.login)));
    let l = null, only = 'open', was = ''; const list = el('div', { class: 'jdlist' }), filt = el('div', {});
    const get = async () => { const r = (await A.api('GET', '/judge')).orders; for (const o of r) o.sum = o.original == null ? null : await sumOf(o.original); return r; };
    try { l = await get(); } catch (e) { return box.replaceChildren(A.emptyState(e.code === 'E_NOT_FOUND' ? J.none : S.netErr, null, el('a', { class: 'btn', href: 'index.html' }, S.home))); }
    const card = o => {
      const x = o.original == null ? null : { text: o.original, sha256: o.sum }, same = !!x && o.sum === o.goodsSha;
      return el('article', { class: 'rul jd', 'data-order': o.order }, el('header', {}, el('span', { class: 'when' }, fmtTime(o.disputedAt)), el('b', { class: 'what' }, o.title || T.order), el('span', { class: 'faint' }, `${A.num(o.price)} USDC${S.sep}${A.netName(o.chain)}`)),
        el('div', { class: 'cbox' }, [[J.order, o.order, A.scan('address', o.order, o.chain)], [J.caseId, o.caseId], [J.seller, o.seller], [J.buyer, o.buyer], ...(o.hidden ? [[J.chain, o.goodsSha], x ? [J.mine, o.sum] : null] : [])].filter(Boolean).map(([k, v, link]) => A.crow(k, v, { copy: v, link }))),
        o.status === 'disputed' ? el('p', { class: 'jdtalk' + (o.talks && o.talks.state === 'settling' ? ' ok' : '') }, o.talks ? J.talks[o.talks.state](o.talks.bps / 100, o.talks.by ? fmtTime(o.talks.by) : '') : J.talks.none) : el('p', { class: 'jdtalk' }, A.statusLine(o)),
        el('p', {}, el('b', {}, J.rule), S.sep, o.digest === 'digest' ? J.must : o.digestAsked ? J.did : J.may),
        o.hidden ? el('p', { class: 'jdsame ' + (same ? 'ok' : 'bad') }, icon(same ? 'check' : 'x', 14), x ? (same ? J.same : J.diff) : J.gone) : el('p', { class: 'faint' }, J.pub),
        x ? el('div', { class: 'acts' }, el('button', { type: 'button', class: 'btn sm primary', 'data-read': '', onclick: () => read(x) }, T.view), saveKey(x, 'btn sm')) : null);
    };
    const draw = () => {
      const by = { open: [], talk: [], past: [] }; for (const o of l) by[o.status !== 'disputed' ? 'past' : o.talks && o.talks.state === 'settling' ? 'talk' : 'open'].push(o);
      const now = by[only], n = k => J[k] + (by[k].length ? ' ' + by[k].length : '');
      filt.replaceChildren(A.segOf([['open', n('open')], ['talk', n('talk')], ['past', J.past]], only, k => { only = k; draw(); }));
      list.replaceChildren(...(now.length ? now.map(card) : [none({ open: J.empty, talk: J.emptyTalk, past: J.emptyPast }[only])]));
    };
    box.replaceChildren(el('div', { class: 'pagehead' }, el('h1', {}, J.t)), filt, list); was = JSON.stringify(l); draw();
    setInterval(async () => { if (document.hidden) return; try { const n = await get(), s = JSON.stringify(n); if (s !== was) { was = s; l = n; draw(); } } catch (e) { } }, 5000);
  }

  A.pv = { wants, T, sha, originals, fill, options, said, byDefault, check, quoteBox, sums, paySheet, detail, askBox, digestTick, save, read };
  if (A.PAGE === 'judge') judge();
})();
