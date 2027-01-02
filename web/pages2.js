/* 圣山市场 · 各页：订单、我的、消息、卖家中心、付款结果、上架、上手。 */
(function () {
  'use strict';
  const A = window.AM;
  const { $, $$, qs, B, PAGE, ROOT, LANG, EN, DL, S, ICON, el, icon, short, num, toast, store, isAddr, fmtTime, dur, isIOS, copyText, avatarOf, crow, emptyState, segOf, sheetOf,
    L, sellerOf, shopOf, catOf, netName, scan, imgSha, BRAND, card, feedInto } = A;
  const fail = host => host.replaceChildren(emptyState(S.loadErr));
  const errBox = (m) => el('div', { class: 'err' }, m || '');
  const profOf = a => ({ address: a.address, nickname: a.nickname || short(a.address), avatar: a.avatar ? ROOT + a.avatar.replace(/^\//, '') : null });

  /* ---------- 订单：按买家地址读链上订单(服务器从日志推出)；还没开案的已付款订单记在本机 ---------- */
  const KS = ['pending', 'opened', 'delivered', 'disputed', 'closed'];
  /* 订单的分栏，买卖两边同一套。左边是还在走的：一栏总的，再按阶段分；已结案的单独放在右边，不混在里面 */
  const tabNow = ks => { const h = location.hash.slice(1); return ks.includes(h) ? h : 'all'; };
  /* 下一期：开过单的（退过款的也算）服务器不再给；这里只看本机记着的、已付还没开案的那一单 */
  const nextOf = (o, all) => o.nextStage && !(all || []).some(x => x.local && !x.ended && x.item === o.item && x.chain === o.chain && x.seller === o.seller && x.stage === o.nextStage.stage) ? o.nextStage : null;
  /* 分期的商品，这一期结了案而下一期还没付的，仍算进行中：付下一期的键就在这张卡上 */
  const inTab = (list, tab) => list.filter(o => { const past = o.status === 'closed' && !nextOf(o, list); return tab === 'all' ? !past : tab === 'closed' ? past : o.status === tab; });
  function orderTabs(list, ks, tab, set) {
    const one = (k, t, cls) => { const n = k === 'all' ? 0 : inTab(list, k).length; return el('a', { href: '#' + k, class: [cls, tab === k ? 'on' : ''].filter(Boolean).join(' '), 'aria-current': tab === k ? 'true' : null, onclick: e => { e.preventDefault(); history.replaceState(null, '', '#' + k); set(k); } }, t, n ? el('small', {}, n) : null); };
    /* 窄屏上左边这几栏可以横着滑；列表自己重画时停在原处 */
    const row = el('div', { class: 'in' }, one('all', S.ordAll), ks.filter(k => k !== 'closed').map(k => one(k, S.st[k], 'part')));
    const old = $('.ordtabs .in'), at = old ? old.scrollLeft : 0; if (at) queueMicrotask(() => { row.scrollLeft = at; });
    return el('nav', { class: 'subnav static ordtabs' }, row, one('closed', S.st.closed, 'past'));
  }
  function statusLine(o) {
    if (o.status === 'closed') return o.refundCause === 4 && (o.unopened ? !o.unopened.paid : o.local && !o.funded) ? S.cancelOnly : A.outcomeText(o);
    /* 本机记下的单照链上读到的写：到齐了才写已付款 */
    if (o.pay) return o.pay.got == null ? S.payCheck : o.pay.got > 0 ? S.payPart(num(String(o.pay.got)), A.numUp(Number(o.price) - o.pay.got)) : S.payWait;
    return S.stLine[o.status];
  }
  /* 还剩多久：往下取整，不多说 */
  const leftDur = s => { const sec = Math.max(0, Math.floor(s)), u = sec >= 2 * 86400 ? 86400 : sec >= 2 * 3600 ? 3600 : 60; return dur(Math.max(1, Math.floor(sec / u)) * u); };
  A.leftDur = leftDur;
  function leftOf(iso, now) { const sec = Math.floor((Date.parse(iso) - now) / 1000); return sec > 0 ? S.leftT(leftDur(sec)) : S.overdue; }
  /* 一单能办的几件事：选一件即发给 AI。只有一件的直接发。kind：买家区的订单用 order，卖家区的用 sorder */
  function orderAI(o, acts, kind = 'order') {
    const send = act => A.sendAI(kind, { order: o.order, orders: o.orders, act, chainId: o.chain, chainName: netName(o.chain) });
    if (acts.length === 1) return send(acts[0]);
    const sh = sheetOf(S.toai.k, el('div', { class: 'login', id: 'ai-acts' }, acts.map(k => el('button', { type: 'button', class: 'opt', 'data-act': k, onclick: async () => { if (await send(k)) sh.close(); } }, el('span', {}, el('b', {}, S.act[k])), icon('right', 16)))));
  }
  /* ---------- 回执 ----------
     买家付款之后、卖家开案之前，链上没有这一单的记录。Eravon 写给买家的回执交到服务器，服务器自己算出订单地址、
     到链上核过货款，才转给卖家。交回各单的状态：told 已转给卖家，unpaid 链上还没见到款，opened 已开案，refunded 没开案、货款已退回，late 已过开案期限 */
  const RC = S.rcp;
  const handIn = text => A.api('POST', '/receipts', { receipt: text }).then(d => d.orders);
  const worst = l => ['unpaid', 'lapsed', 'late', 'told', 'opened', 'refunded'].find(k => l.some(o => o.state === k));
  /* 几张单的回执合成一段，Eravon 一次收下，至多 10 张 */
  const joinReceipts = list => { const raw = t => JSON.parse(atob(t.slice(t.indexOf(':') + 1).replace(/-/g, '+').replace(/_/g, '/'))); return list.length === 1 ? list[0] : 'eravon-receipts:' + btoa(JSON.stringify({ base: {}, each: list.map(raw), v: 'eravon.receipts/1' })).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, ''); };
  const copyKey = (text, label) => el('button', { type: 'button', class: 'linkbtn', onclick: e => copyText(text, e.currentTarget) }, label || RC.copy);
  /* 把一段回执交出去并写明结果；没到账的接着交，至多两分钟 */
  function receiptLine(text, done) {
    const box = el('div', { class: 'rcline', role: 'status', 'data-receipt': '' }); let n = 0;
    const show = (cls, t, ...acts) => { box.className = 'rcline ' + cls; box.replaceChildren(icon(cls === 'ok' ? 'check' : 'clock', 15), el('span', {}, t), ...acts); };
    const send = async () => {
      let l; try { l = await handIn(text); } catch (e) {
        if (e.code === 'E_NOT_FOUND') return show('bad', RC.noshop, copyKey(text));
        if (e.code === 'E_FORM') return show('bad', RC.bad);
        if (++n < 5) { setTimeout(send, 4000); return; }
        return show('bad', RC.fail, el('button', { type: 'button', class: 'linkbtn', onclick: again }, RC.retry), copyKey(text));
      }
      const st = worst(l); if (done) done(l, st);
      if (st === 'told') return show('ok', RC.told);
      if (st === 'opened' || st === 'refunded') return void (box.hidden = true);
      if (st === 'late' || st === 'lapsed') return show('bad', RC[st]);
      if (++n < 24) { show('', RC.wait); setTimeout(send, 5000); return; }
      show('bad', RC.fail, el('button', { type: 'button', class: 'linkbtn', onclick: again }, RC.retry), copyKey(text));
    };
    const again = () => { n = 0; show('', RC.busy); send(); };
    again(); return box;
  }
  /* 本机没有回执的单：回执可能由代理或另一台设备交过了，问服务器。没交到的给「贴入回执」 */
  function toldLine(order, done) {
    const box = el('div', { class: 'rcline', role: 'status', hidden: true }); let n = 0, was = null;
    const ask = async () => {
      if (box.isConnected && !document.hidden) {
        n++; let yes = null; try { yes = (await A.api('GET', '/receipts?order=' + order.toLowerCase())).told.length > 0; } catch (e) { }
        if (yes) { box.className = 'rcline ok'; box.replaceChildren(icon('check', 15), el('span', {}, RC.told)); box.hidden = false; markTold([order]); return; }
        if (yes === false && was === null) { was = false; box.className = 'rcline bad'; box.replaceChildren(icon('clock', 15), el('span', {}, RC.notyet), el('button', { type: 'button', class: 'linkbtn', onclick: () => openPaste(done) }, RC.paste)); box.hidden = false; }
      }
      setTimeout(ask, n < 24 ? 5000 : 30000);
    };
    setTimeout(ask, 0); return box;
  }
  const markTold = orders => { const has = new Set(orders.map(o => o.toLowerCase())); store.set('pending', store.get('pending', []).map(x => has.has(x.order.toLowerCase()) ? Object.assign(x, { told: true }) : x)); };
  /* 本机记下的待开案订单：把服务器认得的几单并进去 */
  function notePending(l, text) {
    let p = store.get('pending', []);
    for (const o of l) {
      const was = p.find(x => x.order.toLowerCase() === o.order), it = A.itemOf(o.item);
      p = p.filter(x => x !== was);
      p.unshift(Object.assign({ order: o.order, chain: o.chain, item: o.item, title: o.title, seller: o.seller, quote: !it, at: new Date().toISOString() }, was, { title: o.title, price: o.price, image: o.image || (it && it.images[0] ? it.images[0].sha256 : null), stage: o.stage, stages: o.stages, receipt: text, told: o.state === 'told' }));
    }
    store.set('pending', p.slice(0, 50));
  }
  function openPaste(done) {
    const ta = el('textarea', { class: 'inp mono', id: 'rc-text', rows: 5, placeholder: RC.ph, spellcheck: 'false', 'aria-label': RC.pasteT }), err = errBox();
    const go = el('button', { type: 'button', class: 'btn primary', id: 'rc-go', onclick: async () => {
      err.classList.remove('on'); go.disabled = true;
      const say = m => { err.textContent = m; err.classList.add('on'); }, text = ta.value.trim();
      try {
        const l = await handIn(text), st = worst(l); notePending(l, text);
        if (st === 'unpaid') { const o = l.find(x => x.state === 'unpaid' && +x.got > 0); say(o ? S.payPart(num(o.got), A.numUp(Number(o.price) - Number(o.got))) : RC.unpaid); } else if (st === 'late' || st === 'lapsed') say(RC[st]); else { sh.close(); toast(st === 'told' ? RC.told : st === 'refunded' ? S.outShort.refunded : S.stLine.opened); if (done) done(); }
      } catch (e) { say(e.code === 'E_FORM' ? RC.bad : e.code === 'E_NOT_FOUND' ? RC.none : e.code === 'E_RATE' ? S.rate : S.netErr); }
      go.disabled = false;
    } }, RC.go);
    const sh = sheetOf(RC.pasteT, el('div', { class: 'form' }, el('p', { class: 'hint' }, RC.pasteHint), ta, err), go);
  }
  /* 评价要先认出买家：账号地址就是订单的买家地址或退款地址，或者在 Eravon 里证明过其中一个归自己 */
  function openReview(o, done) {
    A.needLogin(async () => {
      if (A.CAT.sample) return reviewForm(o, done);
      let r; try { r = await A.api('GET', `/reviews/right?chain=${o.chain}&order=${o.order}`); } catch (e) { return toast(e.code === 'E_RATE' ? S.rate : S.netErr); }
      if (r.can) reviewForm(o, done);
      else if (A.CONF.buyerProofs) proveSheet(r.buyer, () => reviewForm(o, done));
      else sheetOf(S.writeReview, el('p', { class: 'hint', id: 'rv-later' }, S.prove.later));
    });
  }
  /* 请 Eravon 证明一个买家地址归本站账号。签名由 Eravon 带回 proven.html，那一页开在另一个标签页或手机上，所以这里隔几秒问一次账号 */
  /* old：换钥后的旧卖家地址。给了它，签名的是接续它的新地址，签完店铺换到新地址 */
  async function proveSheet(buyer, then, old) {
    const P = old ? Object.assign({}, S.prove, { t: S.kc.t, lede: S.kc.lede, login: '', go: S.kc.act, copy: S.kc.copy, done: S.kc.done }) : S.prove; let r;
    const ask = async () => { r = old ? await A.api('POST', `/me/sellers/${old}/replace`, { lang: LANG }) : await A.api('POST', '/proofs/link', { address: buyer, lang: LANG }); };
    try { await ask(); } catch (e) { return toast(e.code === 'E_RATE' ? S.rate : e.code === 'E_TAKEN' ? P.taken : S.netErr); }
    const go = isIOS ? null : el('a', { class: 'btn primary', id: 'prove-go', href: r.link }, P.go);
    const cp = el('button', { type: 'button', class: 'btn', id: 'prove-copy', onclick: e => copyText(r.link, e.currentTarget) }, P.copy);
    const ai = A.aiKey(() => A.sendAI('sign', { seat: old ? 'seller' : 'buyer', address: buyer, link: r.link, until: r.expiresAt }), isIOS ? 'lead' : ''); ai.id = 'prove-ai';
    const code = el('div', { class: 'qrbox' }), draw = () => { if (window.AMQR && !A.isAndroid) code.innerHTML = window.AMQR.svg(r.link, 264); };
    draw();
    const sh = sheetOf(P.t, el('div', { class: 'form', id: 'prove' }, el('p', { class: 'hint' }, A.CONF.eravonLogin ? P.lede + P.login : P.lede),
      el('div', { class: 'cbox' }, old ? [crow(S.kc.from, old, { copy: old }), crow(S.kc.to, buyer, { copy: buyer })] : crow(S.buyerAddr, buyer, { copy: buyer }), crow(P.acct, A.session.account.address, { copy: A.session.account.address })),
      window.AMQR && !A.isAndroid ? [el('label', {}, P.qr), code, el('p', { class: 'hint center' }, P.phone)] : null, el('p', { class: 'hint center', role: 'status' }, P.wait)), [A.isMobile ? null : cp, ai, go].filter(Boolean));
    let busy = false, over = false;
    const look = async () => {
      if (!sh.mask.isConnected) { clearInterval(timer); document.removeEventListener('visibilitychange', look); return; }
      if (busy || document.hidden) return;
      busy = true;
      try {
        const me = await A.api('GET', '/me');
        if (!sh.mask.isConnected) return;
        if (old ? !me.sellers.includes(old) : me.proven.includes(buyer)) { clearInterval(timer); document.removeEventListener('visibilitychange', look); A.session.account = me; over = true; sh.close(); toast(P.done); then(); }
        /* 链接快到期时换一条 */
        else if (Date.parse(r.expiresAt) - Date.now() < 5 * 60e3) { await ask(); off(); off = A.waitFor('prove:' + r.nonce, look, () => sh.mask.isConnected || over); if (go) go.href = r.link; draw(); }
      } catch (e) { /* 断线时不打扰：下一次再问 */ } finally { busy = false; }
    };
    const timer = setInterval(look, 3000);
    document.addEventListener('visibilitychange', look);
    let off = A.waitFor('prove:' + r.nonce, look, () => sh.mask.isConnected || over);
  }
  function reviewForm(o, done) {
    const ta = el('textarea', { class: 'ta', maxlength: 500, placeholder: S.reviewPh, 'aria-label': S.writeReview });
    const err = errBox();
    const fail_ = m => { err.textContent = m; err.classList.add('on'); };
    /* 图片：至多 6 张，先在本机缩小并重新编码（去掉拍摄信息），发布时再上传 */
    const pics = [], picker = el('input', { type: 'file', id: 'rv-img', accept: 'image/*', multiple: true, hidden: true });
    const drop = el('div', { class: 'drop sm', id: 'rv-drop' });
    const drawPics = () => drop.replaceChildren(...pics.map((im, i) => el('div', { class: 'thumb' }, el('img', { src: im.url, alt: '' }), el('button', { class: 'x', type: 'button', 'aria-label': S.remove, html: ICON.x, onclick: () => { pics.splice(i, 1); drawPics(); } }))),
      pics.length < 6 ? el('label', { class: 'addimg' }, picker, icon('plus'), S.addPic) : null);
    picker.onchange = async () => { for (const f of picker.files) { if (!f.type.startsWith('image/') || pics.length >= 6) continue; try { const im = await shrink(f); if (!pics.some(x => x.sha === im.sha)) pics.push(im); } catch (e) { toast(S.badImg); } } picker.value = ''; drawPics(); };
    drawPics();
    const go = el('button', { type: 'button', class: 'btn primary', onclick: async () => {
      const text = ta.value.trim(); err.classList.remove('on');
      if (!text && !pics.length) return fail_(S.reviewEmpty);
      go.disabled = true;
      try {
        for (const im of pics) { if (im.up) continue; const r = await A.api('POST', '/images', im.u8, 'image/jpeg'); if (r.sha256 !== im.sha) throw new A.ApiError('E_FORM', 400); im.up = true; }
        await A.api('POST', '/reviews', { chain: o.chain, order: o.order, text, images: pics.map(im => im.sha) }); sh.close(); toast(S.reviewDone); done();
      } catch (e) { go.disabled = false; fail_(e.code === 'E_FORBIDDEN' ? S.reviewDeny : e.code === 'E_SETTLING' ? S.eSettling : e.code === 'E_RATE' ? S.rate : S.netErr); }
    } }, S.writeReview);
    const sh = sheetOf(S.writeReview, el('div', { class: 'form' }, ta, el('label', {}, S.reviewPics), drop, err), go);
  }
  /* 浏览器直接读链得到的订单此刻：chainSeen[订单地址] = { phase, status, outcome, balance }；读不到时是 false */
  const chainSeen = {};
  const canRead = () => !A.CAT.sample && window.AMVerify;
  async function readChain(o) { let r = null; try { r = await window.AMVerify.order(A.CAT, A.CONF, o.chain, o.order); } catch (e) { } chainSeen[o.order] = r || false; noteEnded(o.order, r); return r; }
  /* 没开过案就了结的单不会出现在链上订单里，由本机记下它怎么了结的。「过期退回」是推断出来的(实例在、款不在)，连着三次读到才算，免得把落后的节点当真 */
  const endSeen = {};
  function noteEnded(order, r) {
    /* 见过足额的货款就记下：之后撤单的写「全额退款」，从没付过的只写「买家取消」 */
    if (r && r.phase === 0 && r.balance > 0) store.set('pending', store.get('pending', []).map(x => x.order === order && !x.funded && r.balance >= (Number(x.price) || 0) ? Object.assign(x, { funded: true }) : x));
    const n = endSeen[order] = r && r.ended ? (endSeen[order] || 0) + 1 : 0;
    if (!n || (r.ended === 2 && n < 3)) return;
    store.set('pending', store.get('pending', []).map(x => x.order === order && x.ended !== r.ended ? Object.assign(x, { ended: r.ended }) : x));
  }
  const phaseText = c => c.phase === 0 ? S.chainUnopened : c.status === 'closed' ? S.outShort[c.outcome] : S.stLine[c.status];
  /* 每张待开案的单，回执那一行只建一次：列表反复重画时放回同一行，不重复交 */
  const rcLines = new Map();
  function rcFor(o) {
    if (o.told) return el('div', { class: 'rcline ok' }, icon('check', 15), el('span', {}, RC.told));
    if (!o.receipt) { if (!rcLines.has(o.order)) rcLines.set(o.order, toldLine(o.order, () => location.reload())); return rcLines.get(o.order); }
    if (!rcLines.has(o.receipt)) rcLines.set(o.receipt, receiptLine(o.receipt, l => notePending(l, o.receipt)));
    const line = rcLines.get(o.receipt); /* 几单共用一段合并回执的，只在头一单上写 */
    if (!line.dataset.at) line.dataset.at = o.order;
    return line.dataset.at === o.order ? line : null;
  }
  /* 已交付、还没确认的单：先和卖家协商退多少，谈不拢再申请退款。要押的钱、谁出、还剩多久都写在这里 */
  /* 与卖家协商的一半：从退款档位里选比例，带到会话里替买家起个头。can 为假：这家店没有开通咨询 */
  async function talkPart(o, conv, item) {
    const D = S.fd; let l = []; try { l = await A.gd.ladderOf(o); } catch (e) { }
    if (!l.length && item) l = item.phases[(o.stage || 1) - 1].tiers;
    const steps = [...new Set((l.length ? l.map(t => t.buyerBps) : [3000, 5000, 10000]).filter(b => b > 0))].sort((a, z) => a - z); let pick = steps[0];
    const seg = el('div', { class: 'claimpick', role: 'radiogroup', 'aria-label': D.ask }), paint = () => seg.replaceChildren(...steps.map(b => el('button', { type: 'button', class: 'chip' + (b === pick ? ' on' : ''), role: 'radio', 'aria-checked': b === pick, onclick: () => { pick = b; paint(); } }, S.refundPct(b / 100)))); paint();
    const say = () => A.needLogin(async () => {
      let id = conv; if (!id) try { id = (await A.api('POST', '/conversations', { item: o.item })).id; } catch (e) { return toast(e.code === 'E_FORM' || e.code === 'E_FORBIDDEN' || e.code === 'E_NOT_FOUND' ? D.off : e.code === 'E_RATE' ? S.rate : S.netErr); }
      A.draft.set('say', { id, text: D.say(short(o.order), L(o, 'title') || '', pick / 100) }); location.href = 'messages.html#c=' + id;
    });
    const can = conv || item && shopOf(sellerOf(o.seller) || { address: o.seller }).hasAccount;
    return { el: el('section', {}, can ? [el('p', { class: 'hint' }, D.ask), seg, el('p', {}, D.deal)] : el('p', {}, D.off)), go: el('button', { type: 'button', class: 'btn primary', id: 'claim-say', disabled: !can, onclick: say }, D.go) };
  }
  /* 被驳回、逾期，或对方提了金额之后，想先说一说的 */
  async function openTalk(o, now, conv, item) {
    const t = await talkPart(o, conv, item), past = o.confirmBy && Date.parse(o.confirmBy) <= now;
    const sh = sheetOf(S.fd.talk, el('div', { class: 'claimdoc' }, t.el, past ? el('p', { class: 'hint' }, S.fd.past) : A.rt.stuck(() => { sh.close(); openDispute(o, now, item); })), t.go);
  }
  const openReturn = (o, now, done, b, item, back) => A.rt.openAsk(o, b, now, back, done, () => openDispute(o, now, item));
  /* 第二级：发起争议。先写清怎么裁、各押多少，再去 Eravon */
  async function openDispute(o, now, item) {
    const D = S.fd; let l = []; try { l = await A.gd.ladderOf(o); } catch (e) { }
    if (!l.length && item) l = item.phases[(o.stage || 1) - 1].tiers;
    const past = o.confirmBy && Date.parse(o.confirmBy) <= now;
    const sh = sheetOf(D.k, el('div', { class: 'claimdoc' },
      o.confirmBy ? el('p', { class: 'dl soon' }, icon('clock', 14), past ? D.past : D.clock(leftDur(Math.floor((Date.parse(o.confirmBy) - now) / 1000)))) : null,
      past ? null : el('section', {}, el('p', {}, D.how), A.rt.suitProof(), A.gd.claimFacts(o.amount || String(Math.round(Number(o.price) * 1e6)), l, true)),
      past ? null : A.pv.askBox(o),
      past || (item ? item.delivery === 'digital' : false) ? null : A.rt.suitRules(true),
      past ? null : el('div', { class: 'acts' }, isIOS ? null : el('a', { class: 'btn primary toeravon', id: 'claim-go', href: 'eravon://', onclick: e => { if (A.CAT.sample) { e.preventDefault(); toast(S.sampleOpen); } } }, S.toEravon), A.aiKey(() => { sh.close(); orderAI(o, ['dispute', 'show']); }))));
  }
  function orderCard(o, now, openSet, redraw, more, all) {
    /* 代购的单（带会话对方的）与自有商品的单，进度各画各的 */
    const bought = more && more.o.kind !== 'own' && more.o.kind !== 'digital' ? more : null;
    const seen = chainSeen[o.order];
    /* 本机记下的待开案订单：链上已经开案的，照链上的阶段显示 */
    if (o.local && !o.ended && seen && seen.phase >= 1) o = Object.assign({}, o, { status: seen.status, outcome: seen.outcome, settling: true });
    /* 没开案的：卖家已收到回执就是付齐了；否则看链上的余额，没读到之前写「正在核对付款」 */
    if (o.local && !o.ended && o.status === 'pending' && !o.told && !A.CAT.sample) {
      const got = seen && seen.balance != null ? seen.balance : null;
      if (!(got > 0 && got >= (Number(o.price) || 0))) o = Object.assign({}, o, { pay: { got } });
    }
    const CAT = A.CAT, it = o.quote ? null : A.itemOf(o.item), s = sellerOf(o.seller), sp = !s && o.shop ? Object.assign(shopOf({ address: o.seller }), profOf(o.shop)) : shopOf(s || { address: o.seller }), open_ = openSet.has(o.order);
    const next = nextOf(o, all);
    const nextL = next && it && it.phases[next.stage - 1] && it.phases[next.stage - 1].listings.find(l => l.chain === o.chain), nextDep = nextL ? A.depositFor(o.chain, it.phases[next.stage - 1].amount, nextL.fund) : null;
    const dk = ['deliverBy', 'confirmBy'].find(x => o[x]);
    const deadline = dk && o.status !== 'closed' ? (() => { const t = leftOf(o[dk], now), soon = Date.parse(o[dk]) - now < 3 * 864e5; return el('span', { class: 'dl' + (soon ? ' soon' : '') }, icon('clock', 14), `${S.dl[dk]} · ${t}`); })() : null;
    const digital = it ? it.delivery === 'digital' : more ? more.o.kind === 'digital' : false, physical = !digital;
    const acts = { pending: ['cancel', 'show'], opened: physical ? ['addr', 'show'] : ['show'], delivered: ['confirm', 'dispute', 'show'], disputed: ['show'], closed: ['show'] }[o.status];
    const opened = !o.local && o.events.some(e => e.k === 'opened');
    /* 订单结束了才能评：确认收货、退款、和解、裁决或到期结清，哪一种都算 */
    const canReview = opened && o.status === 'closed' && !o.reviewed && !o.settling;
    const paidLine = o.local && !o.ended && seen && seen.phase === 0 && seen.balance != null && !(o.pay && o.pay.got > 0) ? el('span', { class: 'dl' + (seen.balance > 0 && seen.balance >= Number(o.price) ? '' : ' soon') }, icon(seen.balance > 0 && seen.balance >= Number(o.price) ? 'check' : 'clock', 14), seen.balance > 0 && seen.balance >= Number(o.price) ? S.paidSeen(num(String(seen.balance))) : S.paidNot) : null;
    const same = seen && seen.status === o.status && (seen.outcome || null) === (o.outcome || null);
    const check = async e => { const b = e.currentTarget; b.disabled = true; b.textContent = S.verifying; await readChain(o); redraw(); };
    /* 「发给 AI 助手」：开案后贴在「前往 Eravon 订单」右边，开案前单独排在末尾 */
    const pkey = acts ? A.aiKey(() => orderAI(o, acts)) : null;
    return el('article', { class: 'ocard' + (bought ? ' buying' : '') },
      el('header', {}, bought ? el('a', { class: 'oshop', href: 'agent.html?a=' + bought.o.peer.address }, avatarOf(A.bu.prof(bought.o.peer)), el('b', {}, A.bu.prof(bought.o.peer).nickname), icon('right', 13)) : el(s ? 'a' : 'span', { class: 'oshop', href: s ? 'shop.html?s=' + o.seller : null }, avatarOf(sp), el('b', { dir: 'auto' }, sp.nickname), s ? icon('right', 13) : null), el('span', { class: 'ohead-r' }, o.settling ? el('span', { class: 'tag settling' }, S.settling) : null, el('span', { class: 'ost st-' + o.status }, statusLine(o)))),
      el(it ? 'a' : 'div', { class: 'oitem', href: it ? 'item.html?id=' + it.id : null }, o.image ? el('img', { src: imgSha(o.image, 480), alt: '' }) : el('span', { class: 'noimg' }, icon(o.ship && o.ship.stage === 'freight' ? 'plane' : 'box', 24)),
        el('div', { class: 'ot' }, el('b', {}, L(o, 'title') || short(o.order)), el('span', { class: 'faint' }, [netName(o.chain), o.stages > 1 ? S.stageOf(o.stage, o.stages) : null].filter(Boolean).join(' · '))),
        el('div', { class: 'price' }, el('b', {}, num(o.price)), el('small', {}, 'USDC'))),
      o.ended ? null : bought ? (t => t && el('div', { class: 'otrack' }, t))(A.bu.track(bought.o, bought.d)) : o.stages > 1 || (o.source && o.quote) ? null : (t => t && el('div', { class: 'otrack' }, t,
        !more && (o.steps || []).some(s => s.step === 'shipped') ? el('p', { class: 'hint prove' }, A.bu.T.proveHint, ' ', el('a', { class: 'linkbtn', href: 'me.html#security' }, A.bu.T.proveGo)) : null))(A.bu.ownTrack(o.pay ? Object.assign({}, o, { events: [] }) : o, digital, more && more.o)),
      A.rt.suitBox(o, more && more.o), A.rt.panel(o, more && more.o, false, redraw.again || redraw, () => openDispute(o, now, it), () => openTalk(o, now, more && more.o.conversation, it)),
      A.pv.askBox(o),
      digital && (o.status === 'pending' || o.status === 'opened') ? el('p', { class: 'oaddr' }, icon('chat', 14), el('span', {}, S.digNote)) : null,
      physical && (o.status === 'pending' || o.status === 'opened') && !A.bu.onWay(more ? A.bu.stepsOf(more.o, more.d) : o.steps) ? el('p', { class: 'oaddr' }, icon('pin', 14), el('span', {}, S.addrNote)) : null,
      next && next.openWindow && !A.locked() ? el('p', { class: 'oaddr' }, icon('clock', 14), el('span', {}, S.phaseN(next.stage) + S.sep + S.phaseOpen(A.durUp(next.openWindow)))) : null,
      o.local && !o.ended && !A.CAT.sample && !(seen && seen.phase >= 1) ? rcFor(o) : null,
      el('footer', {}, deadline || paidLine || el('span'),
        el('div', { class: 'oacts' },
          o.local ? el('button', { type: 'button', class: 'btn sm ghost', onclick: () => { store.set('pending', store.get('pending', []).filter(p => p.order !== o.order)); redraw(); } }, S.pendingGone) : null,
          o.events.length ? el('button', { type: 'button', class: 'btn sm ghost', 'aria-expanded': open_, onclick: () => { open_ ? openSet.delete(o.order) : openSet.add(o.order); redraw(); } }, open_ ? S.hide : S.timeline, icon(open_ ? 'upc' : 'down', 14)) : null,
          !opened && it && sp.hasAccount ? el('button', { type: 'button', class: 'btn sm', onclick: () => A.openAsk(it) }, S.ask) : null,
          opened && !isIOS ? el('span', { class: 'pkjoin' }, el('a', { class: 'btn sm toeravon', href: 'eravon://', onclick: e => { if (CAT.sample) { e.preventDefault(); toast(S.sampleOpen); } } }, S.toEravon), pkey) : null,
          opened && A.rt.asksOf(o, more && more.o).length ? el('button', { type: 'button', class: 'btn sm' + (more && more.o.return && more.o.return.phase === 'declined' ? '' : ' primary'), 'data-return-ask': o.order, onclick: () => A.needLogin(() => openReturn(o, now, redraw.again || redraw, more && more.o, it, A.rt.asksOf(o, more && more.o).includes('back'))) }, A.rt.asksOf(o, more && more.o).includes('back') ? A.rt.T.ask : A.rt.T.askPart)
            : opened && o.status === 'delivered' && !(more && more.o.return && !['ended', 'late'].includes(more.o.return.phase)) ? el('button', { type: 'button', class: 'btn sm', 'data-talk': o.order, onclick: () => openTalk(o, now, more && more.o.conversation, it) }, S.fd.talk) : null,
          canReview ? el('button', { type: 'button', class: 'btn sm', onclick: () => openReview(o, redraw.reload) }, S.writeReview) : null,
          bought && bought.o.kind === 'goods' && !bought.o.parcel && bought.o.steps.some(s => s.step === 'stored') && o.status !== 'closed' ? el('a', { class: 'btn sm primary', href: 'parcels.html' }, A.bu.T.goPack) : null,
          next && !A.locked() && nextDep === false ? el('button', { type: 'button', class: 'btn sm', disabled: true }, S.depNoPay) : next && !A.locked() ? Object.assign(el('a', { class: 'btn sm primary', href: isIOS ? null : A.payHref(next.payLink, o.item, 1, A.needsAddr(it, o.quote)), onclick: e => { if (CAT.sample) { e.preventDefault(); toast(S.samplePay); } else if (isIOS) { e.preventDefault(); A.sendAI('buy', { ruling: !!it && it.ruling === 'ask' && A.pv.wants(it.id), physical: A.needsAddr(it, o.quote), id: o.item, link: next.payLink, price: '', chainId: o.chain, chainName: netName(o.chain), guild: EN ? CAT.guild.nameEn : CAT.guild.name }); } } }, S.payNext(next.stage)), { onpay: () => { const ph = it && it.phases[next.stage - 1]; store.set('paying', { item: o.item, count: 1, price: ph ? ph.price : '', title: ph ? ph.title : null, stage: next.stage, stages: o.stages }); } }) : null,
          opened && !isIOS ? null : pkey)),
      open_ ? el('div', { class: 'otl' },
        osec(S.dRec, o.events.map(e => orow(S.evNo[e.cause] || S.ev[e.k] || e.k, el('time', {}, fmtTime(e.at)), e.tx ? openMark(scan('tx', e.tx, o.chain)) : null)), 'line'),
        osec(S.dInfo, [
          orow(S.orderAddrK, el('span', { class: 'mono', title: o.order }, short(o.order)), el('button', { type: 'button', class: 'mini', 'aria-label': S.copyV, title: S.copyV, html: ICON.copy, onclick: e => copyText(o.order, e.currentTarget) }), openMark(scan('address', o.order, o.chain))),
          canRead() && !o.local ? orow(S.chainNow, el('span', { class: seen === undefined ? 'none' : seen === false || !same ? 'warn' : 'good' }, seen === undefined ? S.unread : seen === false ? S.chainNone : same ? `${phaseText(seen)}${S.sep}${S.chainSame}` : S.chainAhead(phaseText(seen))), el('button', { type: 'button', class: 'linkbtn', onclick: check }, S.verify)) : null,
          opened && o.status === 'delivered' ? orow(S.fd.stuck, el('button', { type: 'button', class: 'linkbtn', 'data-dispute': o.order, onclick: () => openDispute(o, now, it) }, S.fd.k)) : null,
          o.source ? orow(S.src.k, el('span', {}, `${A.platName(o.source.platform)}${S.sep}${A.hostOf(o.source.url)}`), openMark(o.source.url, S.src.k, 'noopener noreferrer nofollow')) : null]),
        A.pv.detail(o),
        proofsBox(o)) : null);
  }
  /* 这一单承诺的凭证各去哪里核对。凭证本身在 Eravon 的案内消息里，服务器看不到 */
  function proofsBox(o) {
    if (!o.proofs || !o.proofs.length) return null;
    return osec(el('span', {}, S.src.check, el('span', { class: 'asr inline asr-' + o.assurance }, S.src.asr[o.assurance])),
      o.proofs.map(k => orow(S.src.proof[k], el('span', {}, S.src.how[k]), k === 'invoice' ? el('a', { class: 'linkbtn', href: 'https://inv-veri.chinatax.gov.cn/', target: '_blank', rel: 'noopener noreferrer' }, S.src.open) : null))
        .concat(el('p', { class: 'hint' }, S.src.via)));
  }
  /* 订单详情里的一节与一行：左边是小节名，右边一行一项，名称对齐成一列，操作紧跟在内容后面 */
  const osec = (title, rows, cls) => el('section', { class: 'osec' + (cls ? ' ' + cls : '') }, el('h4', {}, title), el('div', { class: 'orows' }, rows));
  const orow = (k, v, ...acts) => el('div', { class: 'orow' }, el('span', { class: 'k' }, k), el('span', { class: 'v' }, v, acts));
  const openMark = (href, label, rel) => el('a', { class: 'mini', href, target: '_blank', rel: rel || 'noopener', title: label || S.open, 'aria-label': label || S.open, html: ICON.ext });
  /* 本机记下的待开案订单：链上订单里已经有了就丢掉 */
  function pendingOrders(chainOrders) {
    const have = new Set(chainOrders.map(o => o.order.toLowerCase()));
    const keep = store.get('pending', []).filter(p => !have.has(p.order.toLowerCase()));
    store.set('pending', keep);
    return keep.map(p => ({ order: p.order, chain: p.chain, item: p.item, title: p.title, image: p.image, stage: p.stage || 1, stages: p.stages || 1, seller: p.seller, price: p.price, quote: !!p.quote, receipt: p.receipt, told: !!p.told, ended: p.ended || null, status: p.ended ? 'closed' : 'pending', outcome: p.ended ? 'refunded' : null, refundCause: p.ended || null, funded: !!p.funded || !!p.told, events: [{ k: 'paid', at: p.at, tx: null }], local: true }));
  }
  async function fetchOrders(addrs) { return addrs.length ? A.api('GET', '/orders?buyer=' + addrs.join(',')).then(async d => { await A.pv.fill(d.orders); return d; }) : { now: new Date().toISOString(), orders: [] }; }
  async function pageOrders() {
    const box = $('#orders');
    try { await A.loadCatalog(); } catch (e) { return fail(box); }
    let tab = tabNow(KS);
    const openSet = new Set(), rcHost = el('div', { class: 'brought' });
    let data = { now: new Date().toISOString(), orders: [] }, loadErr = false, skew = 0, body = null, read = false;
    const took = d => { data = d; read = true; skew = (Date.parse(d.now) || Date.now()) - Date.now(); };
    async function load() { loadErr = false; try { took(await fetchOrders(store.get('buyers', []))); } catch (e) { loadErr = true; } draw(); }
    /* 买家地址一栏：只记在这台浏览器上。登录了的，可以逐个为它开订单通知：
       开了，服务器就知道这个地址属于这个账号，订单每一步都发通知；关掉即删（规范 §5.6） */
    let watched = null, channel = null;
    async function loadWatch() {
      const a = await A.me();
      watched = a ? (a.buyers || []) : null;
      /* 账号名下的买家地址（登录用的、验证过的，AI 替他付款、别的设备上开过提醒的）：这台设备一并列出，提醒开没开看得见 */
      const here = store.get('buyers', []), more = [...new Set((watched || []).concat(a ? A.ownBuying(a) : []))].filter(x => !here.some(y => y.toLowerCase() === x));
      if (more.length) { store.set('buyers', here.concat(more)); load(); }
      if (a) { try { const st = await A.api('GET', '/me/notify'); channel = notified(st); } catch (e) { channel = null; } }
      draw();
    }
    async function setWatch(addr, on) {
      try { const a = await A.api(on ? 'PUT' : 'DELETE', '/me/buyers/' + addr); watched = a.buyers || []; A.session.account = a; }
      catch (e) { toast(e.code === 'E_FORM' ? S.bw.full : e.code === 'E_RATE' ? S.rate : S.netErr); }
      draw();
    }
    function addrBar(addrs) {
      const W = S.bw;
      const inp = el('input', { class: 'inp mono', placeholder: S.addrPh, spellcheck: 'false', autocomplete: 'off', 'aria-label': S.buyerAddr });
      const err = errBox(S.addrErr);
      const add = () => { const v = inp.value.trim(); if (!isAddr(v)) { err.classList.add('on'); return; } const a = store.get('buyers', []).filter(x => x.toLowerCase() !== v.toLowerCase()); a.push(v.toLowerCase()); store.set('buyers', a); load(); };
      inp.addEventListener('keydown', e => { if (e.key === 'Enter') add(); });
      inp.addEventListener('input', () => err.classList.remove('on'));
      /* 登录用的与证明过的地址本来就提醒，不必逐个开；关掉的记在账号上 */
      const isOn = a => !!watched && A.toldAddrs(A.session.account).includes(a.toLowerCase());
      /* 从这台浏览器移除一个地址时，它若开着通知，一并关掉 */
      const remove = async a => { store.set('buyers', store.get('buyers', []).filter(x => x !== a)); if (isOn(a)) await setWatch(a, false); load(); };
      const anyOn = addrs.some(isOn);
      return el('div', { class: 'addrbar' },
        el('div', { class: 'addin' }, inp, el('button', { type: 'button', class: 'btn primary', onclick: add }, S.addAddr)), err,
        addrs.length ? el('div', { class: 'addrs' }, addrs.map(a => el('span', { class: 'addr' + (isOn(a) ? ' watched' : '') }, el('span', { class: 'mono' }, short(a)),
          watched ? el('button', { type: 'button', class: 'bell', 'data-watch': a, 'aria-pressed': isOn(a), title: isOn(a) ? W.turnOff : W.turnOn, 'aria-label': isOn(a) ? W.turnOff : W.turnOn, onclick: () => setWatch(a, !isOn(a)) }, icon('bell', 13), el('span', {}, isOn(a) ? W.on : W.off)) : null,
          /* 自己的地址一直列着，只有开与关 */
          watched && A.ownBuying(A.session.account).includes(a.toLowerCase()) ? null : el('button', { type: 'button', 'aria-label': S.removeAddr, title: S.removeAddr, html: ICON.x, onclick: () => remove(a) })))) : null,
        addrs.length ? el('p', { class: 'hint', id: 'bw-hint' }, watched ? (anyOn && channel === false ? W.noChannel : W.hint) : W.login) : el('p', { class: 'hint', id: 'buyer-why' }, S.buyerWhy),
        A.CAT.sample ? null : el('p', { class: 'hint' }, el('button', { type: 'button', class: 'linkbtn', id: 'rc-paste', onclick: () => openPaste(() => { draw(); load(); }) }, RC.paste)));
    }
    function draw() {
      body = el('div', {});
      const H = S.how;
      box.replaceChildren(el('div', { class: 'pagehead' }, el('h1', {}, S.ordersT)), A.bu.tabs('orders'),
        el('div', { class: 'opage' }, el('div', {}, rcHost, addrBar(store.get('buyers', [])), body),
          el('aside', { class: 'oside' },
            el('div', { class: 'ocardinfo', id: 'ohow' }, el('h3', {}, H.t), el('ol', {}, H.steps.map(([h, t], i) => el('li', {}, el('i', {}, String(i + 1)), el('div', {}, el('b', {}, h), el('span', {}, t)))))))));
      drawBody();
    }
    /* 列表这一块单独重画：自动刷新时不动上面的地址栏(可能正在输入) */
    function drawBody() {
      if (!body) return;
      const addrs = store.get('buyers', []), now = Date.now() + skew;
      /* 还在等开案的排最前；其余不分链上与本机记下的(开案前就撤单、退款的)，一律新的在前 */
      const at = o => (o.events[0] && o.events[0].at) || '', first = o => o.local && !o.ended ? 1 : 0;
      const list = pendingOrders(data.orders).concat(data.orders).sort((a, b) => first(b) - first(a) || at(b).localeCompare(at(a)));
      const shown = inTab(list, tab);
      const redraw = () => drawBody(); redraw.reload = load; redraw.again = () => bwatch && bwatch.now();
      body.replaceChildren(...[
          loadErr ? emptyState(S.netErr, null, el('button', { type: 'button', class: 'btn', onclick: load }, S.retry)) : null,
          !loadErr && (addrs.length || list.length) ? orderTabs(list, KS, tab, k => { tab = k; drawBody(); }) : null,
          !loadErr && list.length ? el('p', { class: 'hint' }, S.inEravon) : null,
          !loadErr && (addrs.length || list.length) ? (shown.length ? el('div', { class: 'olist' }, shown.map(o => orderCard(o, now, openSet, redraw, boughtOf(o), list))) : el('div', { class: 'empty-s' }, read ? (tab === 'all' && list.length ? S.noLive : S.noOrders) : S.readingList)) : null].filter(Boolean));
    }
    /* 代购订单的进度：登录了才有，按订单地址与上面的列表对上 */
    let bd = null;
    const boughtOf = o => { const x = bd && bd.orders.find(b => b.chain === o.chain && b.order === o.order); return x ? { o: x, d: bd } : null; };
    let bwatch = null; A.me().then(a => { if (a) (bwatch = A.bu.buying(d => { const same = bd && JSON.stringify(bd.orders) === JSON.stringify(d.orders); bd = d; if (!same) drawBody(); })).now(); });
    /* AI 付完款给的链接：回执接在 # 后面，不经服务器日志。读进来即从地址栏拿掉，交一次并把这几单记进本机 */
    const brought = (/^#receipt=(eravon-receipts?:[\w-]+)$/.exec(decodeURIComponent(location.hash)) || [])[1];
    if (brought) { history.replaceState(null, '', location.pathname + location.search); rcHost.replaceChildren(receiptLine(brought, l => { notePending(l, brought); tab = 'all'; drawBody(); })); }
    draw(); load(); loadWatch();
    /* 状态变了就地更新：每 2 秒问一次服务器(没变化时只是一个空答复) */
    A.watch(() => { const a = store.get('buyers', []); return a.length ? '/orders?buyer=' + a.join(',') : null; }, async d => { await A.pv.fill(d.orders); took(d); loadErr = false; drawBody(); }, 2000);
    /* 本机记下的订单(付款回跳时只知道订单地址)：开案后按订单地址问到整笔订单，把它的买家地址记进本机，
       这位买家名下的订单从此自动显示，不必手填地址 */
    A.watch(() => { const p = store.get('pending', []); return p.length ? '/orders?order=' + p.slice(0, 20).map(x => x.order.toLowerCase()).join(',') : null; }, d => {
      if (!d.orders.length) return;
      const buyers = store.get('buyers', []), found = new Set(d.orders.map(o => o.order));
      for (const o of d.orders) if (!buyers.includes(o.buyer)) buyers.push(o.buyer);
      store.set('buyers', buyers);
      store.set('pending', store.get('pending', []).filter(p => !found.has(p.order.toLowerCase())));
      draw(); load();
    }, 2000);
    /* 本机记下的待开案订单，浏览器自己读链：到账与开案在一个块之内就看得到，不等服务器 */
    if (canRead()) {
      const look = async () => {
        if (document.hidden) return;
        const have = new Set(data.orders.map(o => o.order.toLowerCase()));
        const mine = store.get('pending', []).filter(p => !p.ended && !have.has(p.order.toLowerCase())).slice(0, 5);
        if (!mine.length) return;
        const now_ = () => JSON.stringify([mine.map(p => chainSeen[p.order]), store.get('pending', []).map(p => p.ended)]), before = now_();
        await Promise.all(mine.map(readChain));
        if (now_() !== before) drawBody();
      };
      look(); setInterval(look, 3000);
    }
  }

  /* ---------- 通知：浏览器推送与 Telegram，各自开关。服务器只在这里登记推送地址与聊天号 ---------- */
  const pushable = () => 'serviceWorker' in navigator && 'PushManager' in window && 'Notification' in window;
  const swReg = async make => { try { const r = await navigator.serviceWorker.getRegistration(ROOT + 'sw.js'); return r || (make ? await navigator.serviceWorker.register(ROOT + 'sw.js') : null); } catch (e) { return null; } };
  const pushSub = async () => { if (!pushable()) return null; const r = await swReg(false); try { return r ? await r.pushManager.getSubscription() : null; } catch (e) { return null; } };
  const b64u = s => Uint8Array.from(atob(s.replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0));
  const pushSave = async sub => { const j = sub.toJSON(); return A.api('POST', '/me/push', { endpoint: j.endpoint, p256dh: j.keys.p256dh, auth: j.keys.auth, lang: LANG }); };
  /* 至少开了一种通知 */
  const notified = st => st.push.devices > 0 || !!(st.app && st.app.devices > 0) || !!(st.telegram && st.telegram.linked) || !!(st.email && st.email.address);
  async function notifyBox(host) {
    const N = S.nt, row = (k, ...v) => el('div', { class: 'row' }, el('span', { class: 'k' }, k), el('span', { class: 'v' }, ...v));
    let st; try { st = await A.api('GET', '/me/notify'); } catch (e) { host.replaceChildren(el('p', { class: 'note' }, S.netErr)); return; }
    let sub = await pushSub(), tgLink = null, timer = null, buyers = ((await A.me()) || {}).buyers || [];
    /* 这台浏览器订阅着：向服务器再登记一次，两边对得上（换了账号登录时归到现在这个账号） */
    if (sub && Notification.permission === 'granted') { try { st.push.devices = (await pushSave(sub)).devices; } catch (e) { } } else sub = null;
    const err = errBox();
    const fail_ = m => { err.textContent = m; err.classList.add('on'); };
    const on = async () => {
      err.classList.remove('on');
      try {
        if (await Notification.requestPermission() !== 'granted') return fail_(N.eDenied);
        const reg = await swReg(true); await navigator.serviceWorker.ready;
        /* 订阅要连浏览器厂商的推送服务；二十秒没有结果就当失败，写明，不让按钮没有下文 */
        sub = await Promise.race([reg.pushManager.subscribe({ userVisibleOnly: true, applicationServerKey: b64u(st.push.key) }), new Promise((_, no) => setTimeout(() => no(new Error('timeout')), 20000))]);
        st.push.devices = (await pushSave(sub)).devices; draw();
      } catch (e) { fail_(N.eFail); }
    };
    const off = async () => { try { const r = await A.api('DELETE', '/me/push', { endpoint: sub.endpoint }); await sub.unsubscribe(); sub = null; st.push.devices = r.devices; } catch (e) { toast(S.netErr); } draw(); };
    const link = async () => {
      try { tgLink = (await A.api('POST', '/me/telegram', { lang: LANG })).link; } catch (e) { return toast(S.netErr); }
      clearInterval(timer); let n = 0;
      timer = setInterval(async () => { if (++n > 300 || !host.isConnected) return clearInterval(timer); try { const s2 = await A.api('GET', '/me/notify'); if (s2.telegram && s2.telegram.linked) { clearInterval(timer); st = Object.assign(s2, { push: st.push }); tgLink = null; draw(); } } catch (e) { } }, 2000);
      draw();
    };
    const unlink = async () => { try { await A.api('DELETE', '/me/telegram'); st.telegram.linked = false; tgLink = null; } catch (e) { toast(S.netErr); } draw(); };
    /* 绑定邮箱：先发验证码，填对了才绑定。两步在同一个弹窗里 */
    const mailSheet = () => {
      const M = N.ml, fail = (e, m) => { e.textContent = m; e.classList.add('on'); };
      const field = (id, label, inp, e, ...more) => el('div', { class: 'form' }, el('div', { class: 'field' }, el('label', { for: id }, label), inp, e), ...more);
      const step = (label, inp, run) => { const b = el('button', { type: 'button', class: 'btn primary', onclick: async () => { b.disabled = true; try { await run(); } finally { b.disabled = false; } } }, label); inp.addEventListener('keydown', e => { if (e.key === 'Enter' && !e.isComposing && !b.disabled) { e.preventDefault(); b.click(); } }); return b; };
      const mail = el('input', { class: 'inp', id: 'ml-addr', type: 'email', inputmode: 'email', autocomplete: 'email', maxlength: 254, placeholder: 'name@example.com', spellcheck: 'false', dir: 'ltr' }), e1 = errBox();
      const ask = async e => {
        e.classList.remove('on'); const v = mail.value.trim();
        if (!/^[^\s@<>]+@[^\s@<>]+\.[^\s@<>]{2,}$/.test(v)) { fail(e, M.eAddr); return false; }
        try { await A.api('POST', '/me/email', { email: v, lang: LANG }); return true; }
        catch (x) { fail(e, x.code === 'E_FORM' ? M.eTake : x.code === 'E_RATE' ? M.eDay : M.eSend); return false; }
      };
      const second = () => {
        const { el: boxes, input: code, clear } = A.codeBoxes('ml-code', M.code, () => ok.click()), e2 = errBox(); code.addEventListener('input', () => { if (code.value.length < 6) e2.classList.remove('on'); });
        const again = el('button', { type: 'button', class: 'linkbtn', id: 'ml-again', onclick: async () => { again.disabled = true; if (await ask(e2)) { clear(); toast(N.testSent); } again.disabled = false; } }, M.again);
        const ok = step(M.ok, code, async () => {
          e2.classList.remove('on'); if (code.value.length < 6) { code.focus(); return fail(e2, M.eCode); }
          try { st.email.address = (await A.api('POST', '/me/email/confirm', { code: code.value.trim() })).address; sh2.close(); toast(M.done); draw(); }
          catch (x) { clear(); fail(e2, x.code === 'E_FORM' ? M.eCode : x.code === 'E_NOT_FOUND' ? M.eOld : x.code === 'E_RATE' ? S.rate : S.netErr); }
        });
        sh.close(); const sh2 = sheetOf(M.t, el('div', { class: 'otpform' }, el('p', { class: 'hint' }, M.sent(mail.value.trim())), boxes, e2, again), ok); code.focus();
      };
      const sh = sheetOf(M.t, field('ml-addr', M.addr, mail, e1, el('p', { class: 'hint' }, M.only)), step(M.send, mail, async () => { if (await ask(e1)) second(); }));
      mail.focus();
    };
    const mailOff = async () => { try { await A.api('DELETE', '/me/email'); st.email.address = null; } catch (e) { toast(S.netErr); } draw(); };
    const test = async () => { try { const r = await A.api('POST', '/me/notify/test', {}); toast(r.queued ? N.testSent : N.testNone); } catch (e) { toast(e.code === 'E_RATE' ? S.rate : S.netErr); } };
    function draw() {
      const denied = pushable() && Notification.permission === 'denied';
      const any = notified(st), acc_ = A.session.account || {}, own = A.ownBuying(acc_), offs = acc_.muted || [], added = buyers.filter(b => !own.includes(b)), turnOn = b => el('button', { type: 'button', class: 'bell', 'data-on': b, title: S.bw.turnOn, 'aria-label': S.bw.turnOn, onclick: async () => { try { const x = await A.api('PUT', '/me/buyers/' + b); A.session.account = x; buyers = x.buyers || []; } catch (e) { toast(S.netErr); } draw(); } }, icon('bell', 13), el('span', {}, S.bw.off)), drop = b => el('button', { type: 'button', 'aria-label': S.bw.turnOff, title: S.bw.turnOff, html: ICON.x, onclick: async () => { try { const x = await A.api('DELETE', '/me/buyers/' + b); A.session.account = x; buyers = x.buyers || []; } catch (e) { toast(S.netErr); } draw(); } });
      host.replaceChildren(
        el('div', { class: 'box', id: 'nt-box' },
          row(N.push, el('span', { class: sub ? '' : 'faint', id: 'nt-push' }, !pushable() ? N.pushNo : denied ? N.pushDenied : sub ? N.pushOn : N.pushOff, st.push.devices > 0 ? el('small', { class: 'faint' }, S.sep + N.devices(st.push.devices)) : null),
            pushable() && !denied ? el('button', { type: 'button', class: 'btn sm' + (sub ? '' : ' primary'), id: 'nt-push-btn', onclick: sub ? off : on }, sub ? N.turnOff : N.turnOn) : null),
          st.telegram ? row(N.tg, el('span', { class: st.telegram.linked ? '' : 'faint', id: 'nt-tg' }, st.telegram.linked ? N.tgOn : tgLink ? N.tgWait : N.tgOff),
            st.telegram.linked ? el('button', { type: 'button', class: 'btn sm', id: 'nt-tg-btn', onclick: unlink }, N.tgUnlink)
              : tgLink ? el('a', { class: 'btn sm primary', id: 'nt-tg-open', href: tgLink, target: '_blank', rel: 'noopener noreferrer' }, N.tgOpen)
                : el('button', { type: 'button', class: 'btn sm primary', id: 'nt-tg-btn', onclick: link }, N.tgLink)) : null,
          st.email ? row(N.ml.k, el('span', { class: st.email.address ? '' : 'faint', id: 'nt-mail', dir: st.email.address ? 'ltr' : null }, st.email.address || N.tgOff),
            el('button', { type: 'button', class: 'btn sm' + (st.email.address ? '' : ' primary'), id: 'nt-mail-btn', onclick: st.email.address ? mailOff : mailSheet }, st.email.address ? N.tgUnlink : N.tgLink)) : null,
          any ? row(N.test, el('span'), el('button', { type: 'button', class: 'linkbtn', id: 'nt-test', onclick: test }, N.test)) : null,
          row(S.bw.k, el('span', { class: 'addrs', id: 'nt-buyers' }, own.length || added.length ? own.concat(added).map(b => el('span', { class: 'addr' }, el('span', { class: 'mono' }, short(b)), offs.includes(b) ? turnOn(b) : drop(b)))
            : el('span', { class: 'faint' }, S.bw.none)))),
        el('h3', { class: 'ntk' }, S.kinds.t), el('div', { class: 'box', id: 'nt-kinds' }, (st.kinds || []).map(k => el('label', { class: 'row swrow' }, el('span', { class: 'k' }, S.kinds[k]), el('span', { class: 'v' },
          el('span', { class: 'switch solo' }, el('input', { type: 'checkbox', role: 'switch', 'data-kind': k, checked: !st.off.includes(k), 'aria-label': S.kinds[k], onchange: e => {
            const box = e.target, put = async on => {
              box.checked = on;
              try { st.off = (await A.api('PUT', '/me/notify', { off: on ? st.off.filter(x => x !== k) : [...st.off, k] })).off; } catch (x) { box.checked = !on; toast(S.netErr); }
            };
            if (k !== 'due' || box.checked) return put(box.checked);
            /* 期限提醒关了可能误事：说明后果，再问一次 */
            box.checked = true;
            const sh = sheetOf(S.kinds.dueT, el('p', {}, S.kinds.dueW), el('button', { type: 'button', class: 'btn primary', id: 'nt-due-off', onclick: () => { sh.close(); put(false); } }, S.kinds.dueOff));
          } }), el('span', { class: 'knob', 'aria-hidden': 'true' })))))),
        err, el('p', { class: 'note' }, N.ios));
    }
    draw();
  }
  /* 等消息的页面顶上的一行：一种通知都没开时，引到「我的 › 通知」 */
  async function notifyBar() {
    const bar = el('div', { class: 'ntbar', hidden: true }, el('span', {}, S.nt.bar), el('a', { class: 'linkbtn', href: 'me.html#notify' }, S.nt.barGo));
    try { const st = await A.api('GET', '/me/notify'); bar.hidden = notified(st); } catch (e) { }
    return bar;
  }

  /* ---------- AI 代理令牌：一枚一行，能显示、复制、吊销。服务器只存摘要；原文只留在新建它的这台机器上（kept），
     退出登录、清除本机记录、注销账号时随 dropRecords 清掉 ---------- */
  function tokenSheet(name, made) {
    const T = S.tk, label = el('input', { class: 'inp', id: 'tk-label', maxlength: 40, placeholder: T.labelPh }), err = errBox();
    const make = async () => {
      if (go.disabled) return; go.disabled = true; err.classList.remove('on');
      try { const r = await A.api('POST', '/me/tokens', { label: label.value.trim() || name }); made(r); sh.close(); }
      catch (e) { go.disabled = false; err.textContent = e.code === 'E_FORBIDDEN' ? T.full : e.code === 'E_RATE' ? S.rate : S.netErr; err.classList.add('on'); }
    };
    label.addEventListener('keydown', e => { if (e.key === 'Enter' && !e.isComposing) { e.preventDefault(); make(); } });
    const go = el('button', { type: 'button', class: 'btn primary', id: 'tk-make', onclick: make }, T.make);
    const sh = sheetOf(T.make, el('div', { class: 'form' }, el('label', {}, T.label, label), err), go);
  }
  async function tokensBox(host, title) {
    const T = S.tk, G = S.lg, open = new Set(), here = () => A.kept.get('tokens') || {};
    let list = [], armed = null;
    const add = el('button', { type: 'button', class: 'btn sm', id: 'tk-new', onclick: () => tokenSheet(next(), r => {
      A.kept.set('tokens', Object.assign(here(), { [r.id]: r.token })); open.clear(); open.add(r.id); take(r.tokens);
    }) }, icon('plus', 15), el('span', {}, T.make)), head = el('div', { class: 'tkh' }, el('h2', {}, title), add);
    try { list = (await A.api('GET', '/me/tokens')).tokens; } catch (e) { host.replaceChildren(head, el('p', { class: 'note' }, S.netErr)); add.hidden = true; return; }
    /* 没起名的旧令牌按建的先后编号；新建的留空时取下一个没用过的号 */
    const names = () => { const m = {}; let n = 0; list.slice().sort((a, b) => a.createdAt < b.createdAt ? -1 : 1).forEach(t => { m[t.id] = t.label || T.nth(++n); }); return m; };
    const next = () => { const used = Object.values(names()); let n = 1; while (used.includes(T.nth(n))) n++; return T.nth(n); };
    /* 吊销了、到期了的，本机的原文也丢掉 */
    const take = l => { list = l; const k = here(), left = Object.fromEntries(Object.entries(k).filter(([id]) => l.some(t => t.id === id))); if (Object.keys(left).length !== Object.keys(k).length) A.kept.set('tokens', left); draw(); };
    const act = (k, words, id, run, more) => el('button', Object.assign({ type: 'button', class: 'iconbtn', title: words, 'aria-label': words, 'data-act': k, onclick: run }, more), icon(id, 19));
    function draw() {
      const m = names(), have = here();
      const row = t => {
        const v = have[t.id], on = open.has(t.id), gone = async () => {
          if (armed !== t.id) { armed = t.id; draw(); setTimeout(() => { if (armed === t.id) { armed = null; draw(); } }, 4000); return; }
          armed = null; try { const l = (await A.api('DELETE', '/me/tokens/' + t.id)).tokens; toast(T.revoked); take(l); } catch (e) { toast(S.netErr); draw(); }
        };
        return el('li', { 'data-token': t.id },
          el('div', { class: 'm' }, el('b', { dir: 'auto' }, m[t.id]), el('small', {}, [t.usedAt ? T.used(fmtTime(t.usedAt)) : T.unused, T.until(A.fmtDate(t.expiresAt))].join(S.sep))),
          v ? el('code', { class: 'tkv' + (on ? ' open' : ''), dir: 'ltr' }, on ? v : v.slice(0, 4) + '••••••••' + v.slice(-4)) : el('span', { class: 'tkno' }, T.gone),
          el('div', { class: 'tka' }, armed === t.id ? el('button', { type: 'button', class: 'btn sm danger', 'data-id': t.id, onclick: gone }, T.revoke2) : [
            v ? act('show', on ? G.conceal : G.reveal, on ? 'eyeoff' : 'eye', () => { on ? open.delete(t.id) : open.add(t.id); draw(); }, { 'aria-pressed': String(on) }) : null,
            v ? act('copy', S.copy, 'copy', e => A.copyText(v, e.currentTarget)) : null,
            act('revoke', T.revoke, 'trash', gone, { 'data-id': t.id })]));
      };
      host.replaceChildren(head, list.length ? el('ul', { class: 'tkl', id: 'tk-box' }, list.map(row)) : el('p', { class: 'note', id: 'tk-box' }, T.none), el('p', { class: 'note' }, T.hint));
    }
    take(list);
  }

  /* 选显示时区：第一项「跟随系统」，下面是全部时区，可按城市、当地叫法或偏移搜 */
  function tzSheet(done) {
    const Z = S.tz, cur = store.get('tz', ''), all = A.tzList();
    const q = el('input', { class: 'inp', id: 'tz-q', placeholder: Z.search, 'aria-label': Z.search, autocomplete: 'off', spellcheck: 'false' });
    const list = el('div', { class: 'picklist tall', role: 'listbox' });
    const pick = v => { A.setTz(v); sh.close(); done(); };
    const rowOf = (v, main, sub) => el('button', { type: 'button', class: 'pickrow' + (v === cur ? ' on' : ''), role: 'option', 'aria-selected': v === cur, 'data-v': v, onclick: () => pick(v) }, main, sub ? el('small', {}, sub) : null);
    const draw = () => {
      const k = q.value.trim().toLowerCase().replace(/_/g, ' '), hit = k ? all.filter(z => z.k.includes(k)) : all;
      list.replaceChildren(...[k ? null : rowOf('', Z.sys, `${A.sysTz()} · ${A.tzOffset(A.sysTz())}`), ...hit.map(z => rowOf(z.v, z.v.replace(/_/g, ' '), [z.name, z.off].filter(Boolean).join(' · '))),
        hit.length ? null : el('div', { class: 'empty-s' }, Z.none)].filter(Boolean));
    };
    q.addEventListener('input', draw);
    q.addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); const f = $('.pickrow', list); if (f && q.value.trim()) f.click(); } });
    draw();
    const sh = sheetOf(Z.pick, el('div', { class: 'form' }, q, list));
    if (!A.isMobile) q.focus();
  }

  /* ---------- 我的 ---------- */
  /* 买家区的资料：买家头像与买家昵称，只给咨询过的店铺与代购看。店名、店铺头像那些在卖家区的「店铺」页 */
  function editProfile(acct, done) {
    const nick = el('input', { class: 'inp', id: 'p-nick', maxlength: 24, value: acct.buyerNickname || '', placeholder: short(acct.address) });
    const err = errBox();
    /* 头像选了就传，不等「保存」 */
    const pick = el('input', { type: 'file', id: 'p-av', accept: 'image/jpeg,image/png,image/webp', hidden: true });
    const avrow = el('div', { class: 'avrow' });
    const drawAv = () => avrow.replaceChildren(el('span', { class: 'avslot' }, avatarOf(A.buyerProfile(acct), 'xl')), el('label', { class: 'btn sm' }, pick, S.changeAvatar),
      acct.buyerAvatar ? el('button', { type: 'button', class: 'linkbtn', id: 'p-avrm', onclick: async () => { try { acct = await A.api('DELETE', '/me/buyer-avatar'); done(acct); drawAv(); } catch (e) { toast(S.netErr); } } }, S.rmAvatar) : null);
    pick.onchange = async () => {
      const f = pick.files[0]; if (!f) return; err.classList.remove('on');
      try { acct = await A.api('PUT', '/me/buyer-avatar', await A.avatarBlob(f), 'image/jpeg'); done(acct); drawAv(); }
      catch (e) { err.textContent = e.code === 'E_TOO_LARGE' || e.code === 'E_FORM' ? S.badImg : e.code === 'E_RATE' ? S.rate : S.netErr; err.classList.add('on'); }
      pick.value = '';
    };
    drawAv();
    const go = el('button', { type: 'button', class: 'btn primary', onclick: async () => {
      go.disabled = true;
      try { acct = await A.api('PUT', '/me', { buyerNickname: nick.value.trim() }); sh.close(); toast(S.saved); done(acct); }
      catch (e) { go.disabled = false; err.textContent = e.code === 'E_RATE' ? S.rate : S.netErr; err.classList.add('on'); }
    } }, S.save);
    const sh = sheetOf(S.buyerFace, el('div', { class: 'form' }, avrow, el('label', { for: 'p-nick' }, S.buyerNick), nick, el('p', { class: 'hint' }, S.buyerAvHint), err), go);
  }

  /* 修改密码：先凭当前密码取回并解开钥，再用新密码重新封好。别处的登录随之失效 */
  function changePass(acct, after) {
    const G = S.lg, mk = (label, ac) => { const i = el('input', { class: 'inp', type: 'password', autocomplete: ac }); return [el('label', {}, label, i), i]; };
    const [l0, p0] = mk(G.cur, 'current-password'), [l1, p1] = mk(G.newPass, 'new-password'), [l2, p2] = mk(G.pass2, 'new-password'), err = errBox();
    const go = el('button', { type: 'button', class: 'btn primary', onclick: async () => {
      err.classList.remove('on');
      const fail_ = m => { err.textContent = m; err.classList.add('on'); };
      if (p1.value.length < 8) return fail_(G.ePass);
      if (p1.value !== p2.value) return fail_(G.ePass2);
      go.disabled = true; go.textContent = G.working;
      try { const key = await A.vaultKey(acct.username, p0.value); await A.vaultSave('reset', key, acct.username, p1.value); sh.close(); toast(G.changed); after(); }
      catch (e) { go.disabled = false; go.textContent = S.save; fail_(e && e.code === 'E_LOCKED' ? G.locked : e && e.code === 'E_RATE' ? S.rate : e && e.code === 'E_NET' ? S.netErr : G.wrong); }
    } }, S.save);
    const sh = sheetOf(G.change, el('div', { class: 'login' }, el('div', { class: 'form' }, l0, l1, l2, el('p', { class: 'hint' }, G.passHint), err)), go);
  }
  /* 查看助记词：凭密码当场解开，只显示在这张面板里 */
  function showWords(acct) {
    const G = S.lg, p = el('input', { class: 'inp', type: 'password', autocomplete: 'current-password' }), err = errBox(), body = el('div', { class: 'login' });
    const go = el('button', { type: 'button', class: 'btn primary', onclick: async () => {
      err.classList.remove('on'); go.disabled = true; go.textContent = G.working;
      try {
        const key = await A.vaultKey(acct.username, p.value), words = await window.AMKeys.entropyToWords(key.entropy);
        body.replaceChildren(A.wordsView(words), el('p', { class: 'hint' }, G.wordsNote)); go.remove();
      } catch (e) { go.disabled = false; go.textContent = G.show; err.textContent = e && e.code === 'E_LOCKED' ? G.locked : e && e.code === 'E_RATE' ? S.rate : e && e.code === 'E_NET' ? S.netErr : G.wrong; err.classList.add('on'); }
    } }, G.show);
    body.append(el('div', { class: 'form' }, el('label', {}, G.pass, p), err));
    sheetOf(G.showWords, body, go);
  }
  async function editRank(done) {
    if (!await A.sandboxReady()) return toast(S.rankOff);
    const ta = el('textarea', { class: 'ta mono tall', id: 'rk-ta', spellcheck: 'false', placeholder: S.rankPh, 'aria-label': S.rankT }); ta.value = store.get('rankCode', '');
    const err = errBox(S.rankBad);
    const use = el('button', { type: 'button', class: 'btn primary', onclick: async () => {
      const code = ta.value.trim(); if (!code) return ta.focus();
      err.classList.remove('on');
      try { await A.runCustom(code, A.CAT.items.slice(0, 12), {}); store.set('rankCode', code); sh.close(); toast(S.rankSet); done(); }
      catch (e) { err.classList.add('on'); }
    } }, S.rankUse);
    const reset = el('button', { type: 'button', class: 'btn', onclick: () => { store.del('rankCode'); sh.close(); toast(S.rankUnset); done(); } }, S.rankReset);
    const sh = sheetOf(S.rankT, el('div', { class: 'form' }, ta, err, el('a', { class: 'more', href: 'data.html#rank' }, S.code, icon('right', 14))), [reset, use]);
  }
  /* ---------- 我的账户：左边一列二级菜单，右边是那一项的内容；窄屏没有这一列，概览列出全部入口，点进去各成一页。上半是自己的东西(概览、订单、收藏、足迹、关注)，下半是设置(账户、安全、隐私) ---------- */
  async function pageMe() {
    const box = $('#me');
    try { await A.loadCatalog(); } catch (e) { return fail(box); }
    await A.loadAgents();
    const CAT = A.CAT, SECS = ['overview', 'fav', 'seen', 'follow', 'account', 'notify', 'security', 'rules', 'privacy'];
    /* 「#rank」是这一栏的旧地址；「#rules/<内容>」是别人分享来的一套规则，先给人看再决定采用 */
    const secOf = h => h === 'rank' || h.startsWith('rules/') ? 'rules' : SECS.includes(h) ? h : null;
    let sec = secOf(location.hash.slice(1)) || 'overview';
    let shared = location.hash.startsWith('#rules/') ? location.hash.slice(7) : null;
    if (shared != null) history.replaceState(null, '', '#rules');
    let acct = await A.me(), counts = {}, armed = null, editing = false;
    const host = el('div', { class: 'feed' });
    const took = a => { acct = a; A.session.account = a; A.paintAccount(); };
    /* 窄屏上概览就是目录：点一项进到那一页，返回键与手机自带的返回都回到目录原来的位置 */
    const narrow = matchMedia('(max-width:900px)');
    let listY = 0;
    const show = k => { sec = k; armed = null; editing = false; draw(); if (narrow.matches) scrollTo(0, k === 'overview' ? listY : 0); };
    const go = k => {
      const into = narrow.matches && sec === 'overview' && k !== 'overview';
      if (into) listY = scrollY;
      history[into ? 'pushState' : 'replaceState'](into ? { me: 1 } : null, '', '#' + k); show(k);
    };
    const goUp = () => history.state && history.state.me ? history.back() : go('overview');
    const loadCounts = async () => { try { const d = await fetchOrders(store.get('buyers', [])); counts = {}; for (const o of pendingOrders(d.orders).concat(d.orders)) counts[o.status] = (counts[o.status] || 0) + 1; if (sec === 'overview') draw(); } catch (e) { } };
    const row = (k, ...v) => el('div', { class: 'row' }, el('span', { class: 'k' }, k), el('span', { class: 'v' }, ...v));
    const linkRow = (label, href, val, onclick) => el('a', { class: 'row', href, onclick }, el('span', { class: 'k' }, label), el('span', { class: 'v faint' }, val || '', icon('right', 14)));
    const secRow = (k, label, val) => linkRow(label, '#' + k, val, e => { e.preventDefault(); go(k); });
    const SETS = [['account', S.secAccount], ['notify', S.nt.k], ['security', S.secSecurity], ['rules', S.ru.t], ['privacy', S.secPrivacy]];
    const note = t => el('p', { class: 'note' }, t);
    const loginBtn = () => el('button', { type: 'button', class: 'btn primary sm', onclick: () => A.openLogin(a => { took(a); draw(); A.paintUnread(); }) }, S.login);
    /* 要点两次才做的事：第一次变成确认字样，四秒不点就复原 */
    const twice = (key, label, label2, run) => el('button', { type: 'button', class: 'btn sm' + (armed === key ? ' danger' : ''), onclick: async () => {
      if (armed !== key) { armed = key; draw(); setTimeout(() => { if (armed === key) { armed = null; draw(); } }, 4000); return; }
      armed = null; await run();
    } }, armed === key ? label2 : label);

    /* 收藏、足迹、关注的件数：点进去看得到几件就写几件 */
    const agentsIn = () => store.get('agents', []).map(a => (A.AGENTS || []).find(x => x.account === a)).filter(Boolean);
    const here = k => (k === 'fav' ? agentsIn().length : 0) + store.get(k, []).filter(x => k === 'follow' ? CAT._sellers.has(x) : A.itemOf(typeof x === 'string' ? x : x.id)).length;
    function overview() {
      return el('div', { class: 'stack' },
        /* 次序：我是谁与收藏三样，订单，求购，接入 AI，设置 */
        el('div', { class: 'mecard' }, acct ? el('div', { class: 'whocard' }, avatarOf(A.buyerProfile(acct), 'lg'), el('div', { class: 'meta' }, el('b', { class: acct.buyerNickname ? '' : 'mono' }, acct.buyerNickname || short(acct.address)), acct.buyerNickname ? el('span', { class: 'mono faint' }, short(acct.address)) : el('span', { class: 'faint' }, S.signedIn)),
            el('div', { class: 'wacts' }, el('button', { type: 'button', class: 'btn sm', onclick: () => go('account') }, S.mSettings)))
          : el('div', { class: 'whocard' }, el('span', { class: 'av lg ghost', html: ICON.me }), el('div', { class: 'meta' }, el('b', {}, S.notIn)), loginBtn()),
          el('div', { class: 'trio' }, [['fav', S.favT], ['seen', S.seenT], ['follow', S.followT]].map(([k, t]) => el('a', { href: '#' + k, 'data-sec': k, onclick: e => { e.preventDefault(); go(k); } }, el('b', {}, String(here(k))), el('small', {}, t))))),
        el('a', { class: 'oshort', href: 'orders.html' }, el('div', { class: 'oh' }, el('b', {}, S.ordersT), icon('right', 14)),
          el('div', { class: 'og' }, ['pending', 'opened', 'delivered', 'disputed'].map(k => el('span', {}, el('b', {}, counts[k] || 0), el('small', {}, S.st[k]))))),
        el('a', { class: 'oshort one', href: 'my-wants.html', id: 'me-wants' }, el('div', { class: 'oh' }, el('b', {}, A.wants.T.mineT), icon('right', 14))),
        A.ai.entry(acct),
        /* 只有判官账号有这一行 */
        acct && acct.judge ? el('a', { class: 'oshort one', href: 'judge.html', id: 'me-judge' }, el('div', { class: 'oh' }, el('b', {}, LANG === 'zh' ? '判官后台' : 'Judge’s desk'), icon('right', 14))) : null,
        el('div', { class: 'box wideonly' }, linkRow(S.msgs, 'messages.html'), linkRow(S.sup.t, 'support.html')),
        el('div', { class: 'box setlist' }, SETS.map(([k, t]) => secRow(k, t)), A.home.row(go => linkRow(S.hs.k, '#', '', e => { e.preventDefault(); go(); })), linkRow(S.sup.t, 'support.html'), acct ? el('button', { type: 'button', class: 'row out', onclick: async () => { await A.logout(); acct = null; draw(); } }, el('span', { class: 'k' }, S.logout)) : null));
    }
    function saved(which) {
      if (which === 'follow') {
        const ss = [...new Set(store.get('follow', []).map(a => CAT._sellers.get(a)).filter(Boolean))];
        if (!ss.length) return el('div', { class: 'empty-s' }, S.noFollow);
        return el('div', { class: 'shoplist' }, ss.map(s => {
          const sp = shopOf(s), its = CAT.items.filter(it => it.seller === s.address && it.images[0]).slice(0, 4);
          return el('a', { class: 'shoprow', href: 'shop.html?s=' + s.address }, avatarOf(sp, 'lg'), el('div', { class: 'meta' }, el('b', {}, sp.nickname), el('span', {}, [sp.city, S.completedV(s.completed)].filter(Boolean).join(' · '))),
            el('div', { class: 'mini-imgs' }, its.map(it => el('img', { src: A.img(it.images[0], 480), alt: '' }))));
        }));
      }
      const items = store.get(which, []).map(id => A.itemOf(id)).filter(Boolean);
      const ags = which === 'fav' ? agentsIn() : [];
      if (!items.length && !ags.length) return el('div', { class: 'empty-s' }, which === 'fav' ? S.noFav : S.noSeen);
      if (items.length) requestAnimationFrame(() => feedInto(host, items));
      if (!ags.length) return host;
      /* 收藏的代购在上，商品在下 */
      return el('div', { class: 'stack', id: 'favs' }, el('section', {}, el('h3', { class: 'favh' }, S.ag.listT), el('div', { class: 'shoplist' }, ags.map(ag => el('a', { class: 'shoprow', href: A.agentHref(ag) }, avatarOf(A.agentProfile(ag), 'lg'), el('div', { class: 'meta' }, el('b', { dir: 'auto' }, A.agentName(ag)), el('span', {}, A.bu.feeText(ag.fee))), A.scopeTag(ag))))),
        items.length ? el('section', {}, el('h3', { class: 'favh' }, S.ag.goods), host) : null);
    }
    function account() {
      const buyers = store.get('buyers', []);
      const refund = () => {
        const v = A.kept.get('refund') || '';
        if (!editing) return row(S.refund, el('span', { class: v ? 'mono' : 'faint' }, v ? short(v) : S.notSet), el('button', { type: 'button', class: 'linkbtn', onclick: () => { editing = true; draw(); $('.edit input', box).focus(); } }, S.edit));
        const inp = el('input', { class: 'inp mono sm', value: v, placeholder: S.refundPh, spellcheck: 'false', 'aria-label': S.refund });
        const err = errBox(S.addrErr);
        const save = () => { const x = inp.value.trim(); if (x && !isAddr(x)) { err.classList.add('on'); return; } A.kept.set('refund', x); editing = false; draw(); };
        inp.addEventListener('keydown', e => { if (e.key === 'Enter') save(); if (e.key === 'Escape') { editing = false; draw(); } });
        return el('div', { class: 'row col' }, el('span', { class: 'k' }, S.refund), el('div', { class: 'edit' }, inp, el('button', { type: 'button', class: 'btn sm primary', onclick: save }, S.save)), err);
      };
      const inp = el('input', { class: 'inp mono sm', placeholder: S.addrPh, spellcheck: 'false', autocomplete: 'off', 'aria-label': S.buyerAddr });
      const bad = errBox(S.addrErr);
      const add = () => { const v = inp.value.trim().toLowerCase(); if (!isAddr(v)) { bad.classList.add('on'); return; } store.set('buyers', buyers.filter(x => x !== v).concat(v)); draw(); loadCounts(); };
      inp.addEventListener('keydown', e => { if (e.key === 'Enter') add(); });
      inp.addEventListener('input', () => bad.classList.remove('on'));
      return el('div', { class: 'stack' },
        el('div', { class: 'box' },
          acct ? A.avatarRow('buyer', acct, a => { took(a); }) : null,
          acct && (acct.sellers || []).length ? A.avatarRow('shop', acct, a => { took(a); }) : null,
          acct ? row(S.buyerNick, el('span', { class: acct.buyerNickname ? '' : 'faint' }, acct.buyerNickname || S.notSet), el('button', { type: 'button', class: 'linkbtn', onclick: () => editProfile(acct, a => { took(a); draw(); }) }, S.edit)) : null,
          acct ? el('div', { class: 'row' }, el('span', { class: 'k' }, S.acctAddr), el('span', { class: 'v' }, el('span', { class: 'mono' }, short(acct.address)), el('button', { type: 'button', class: 'linkbtn', onclick: e => copyText(acct.address, e.currentTarget) }, S.copy)))
            : row(S.sessionK, el('span', { class: 'faint' }, S.notIn), loginBtn()),
          linkRow(S.lang, '#', S.langV, e => { e.preventDefault(); sheetOf(S.lang, el('div', { class: 'langlist' }, $$('.langsw nav a').map(a => el('a', { href: a.getAttribute('href').split(/[?#]/)[0] + location.search + location.hash, lang: a.lang, class: a.className }, a.textContent, a.className ? icon('check', 15) : null)))); })),
        acct ? note(S.avHint) : null,
        el('div', { class: 'box' },
          el('div', { class: 'row col' }, el('span', { class: 'k' }, S.buyerAddr),
            buyers.length ? el('div', { class: 'addrs' }, buyers.map(a => el('span', { class: 'addr' }, el('span', { class: 'mono' }, short(a)), el('button', { type: 'button', 'aria-label': S.removeAddr, title: S.removeAddr, html: ICON.x, onclick: () => { store.set('buyers', store.get('buyers', []).filter(x => x !== a)); draw(); loadCounts(); } }))))
              : el('span', { class: 'faint' }, S.addrNone),
            el('div', { class: 'edit' }, inp, el('button', { type: 'button', class: 'btn sm', onclick: add }, S.addBtn)), bad,
            buyers.length ? null : el('p', { class: 'hint' }, S.buyerWhy)),
          refund()),
        el('div', { class: 'box', id: 'tzbox' },
          row(S.tz.k, el('span', { id: 'tz-now' }, store.get('tz', '') ? `${A.tzOf()} · ${A.tzOffset()}` : `${S.tz.sys} · ${A.sysTz()} · ${A.tzOffset()}`),
            el('button', { type: 'button', class: 'linkbtn', id: 'tz-edit', onclick: () => tzSheet(draw) }, S.edit)),
          row(A.pl.T.mine, el('span', { id: 'rg-now' }, A.pl.region.get() ? A.pl.wordOf(A.pl.region.get()) : A.pl.T.mineNone),
            el('button', { type: 'button', class: 'linkbtn', id: 'rg-edit', onclick: () => A.pl.openRegion() }, S.edit))),
        null);
    }
    const security = safety({ get acct() { return acct; }, set acct(a) { acct = a; }, get armed() { return armed; }, set armed(k) { armed = k; }, twice, draw: () => draw(), took: a => { took(a); draw(); A.paintUnread(); } });
    function notify() {
      if (!acct) return el('div', { class: 'stack' }, el('div', { class: 'box' }, row(S.nt.k, el('span', { class: 'faint' }, S.notIn), loginBtn())));
      const host = el('div', { class: 'stack', id: 'notify' });
      notifyBox(host);
      return host;
    }
    /* 采用一套规则之前先给人看它的内容；点了「采用」才换 */
    function importSheet(x) {
      const U = S.ru, sum = A.rulesSummary(x);
      const go = el('button', { type: 'button', class: 'btn primary', id: 'ru-adopt', onclick: async () => { go.disabled = true; if (await A.setRules(x)) toast(U.adopted); sh.close(); draw(); } }, U.adopt);
      const sh = sheetOf(U.importT, el('div', { class: 'form' },
        x.name ? el('b', { id: 'ru-in-name' }, x.name) : null,
        sum.length ? el('ul', { class: 'rsum', id: 'ru-in-sum' }, sum.map(t => el('li', {}, t))) : el('p', { class: 'faint' }, U.emptySet),
        el('p', { class: 'hint' }, U.importLede)), go);
    }
    /* 我的规则：排（服务器推荐，或自己的代码在本机排）、筛（不想看到的）、标（对卖家与代购的标准）。整套可导入、导出、分享 */
    function rulesSec() {
      const U = S.ru, K = S.rk, local = A.rankLocal(), r = JSON.parse(JSON.stringify(A.rulesOf())), I = r.items, T = r.standard, G = r.agents;
      if (A.AGENTS == null) A.loadAgents().then(() => { if (sec === 'rules') draw(); });
      const save = async () => { await A.setRules(r); draw(); };
      const h3 = (t, id) => el('h3', { class: 'rsec', id }, t);
      /* 一行数字：空着就是不限（争议数的 0 是有意义的，另用 -1 表示不限） */
      const numRow = (label, obj, key, unit, id) => {
        const v = obj[key], shown = key === 'disputesMax' ? (v >= 0 ? v : '') : (v > 0 ? v : '');
        const inp = el('input', { class: 'inp sm num', id, type: 'number', min: 0, step: 'any', inputmode: 'decimal', value: shown, placeholder: U.any, 'aria-label': label });
        inp.onchange = () => { const t = inp.value.trim(), n = Number(t); obj[key] = t === '' || !Number.isFinite(n) || n < 0 ? (key === 'disputesMax' ? -1 : 0) : n; save(); };
        return row(label, el('span', { class: 'unit' + (unit ? '' : ' bare') }, inp, unit ? el('em', {}, unit) : null));
      };
      const swRow = (label, obj, key, id) => { const cb = el('input', { type: 'checkbox', id, 'aria-label': label }); cb.checked = !!obj[key]; cb.onchange = () => { obj[key] = cb.checked; save(); }; return row(label, el('label', { class: 'switch sm' }, cb, el('span', { class: 'knob', 'aria-hidden': 'true' }))); };
      const segRow = (label, obj, key, opts) => row(label, segOf(opts, obj[key], k => { obj[key] = k; save(); }));
      const pickRow = (label, list, opts, id) => el('div', { class: 'row col' }, el('span', { class: 'k' }, label),
        el('div', { class: 'chips multi', id }, opts.map(([k, t]) => el('button', { type: 'button', class: 'chip' + (list.includes(k) ? ' on' : ''), 'aria-pressed': list.includes(k), 'data-k': k, onclick: () => { const i = list.indexOf(k); if (i < 0) list.push(k); else list.splice(i, 1); save(); } }, t))));
      /* 一份地址名单：认得出的显示店名或代购名，可逐个移除，可手填地址加一个 */
      const addrRow = (label, list, nameOf, id) => {
        const inp = el('input', { class: 'inp mono sm', placeholder: U.addrPh, spellcheck: 'false', autocomplete: 'off', 'aria-label': label }), bad = errBox(S.addrErr);
        const add = () => { const v = inp.value.trim().toLowerCase(); if (!isAddr(v)) { bad.classList.add('on'); return; } if (!list.includes(v)) list.unshift(v); save(); };
        inp.addEventListener('keydown', e => { if (e.key === 'Enter') add(); }); inp.addEventListener('input', () => bad.classList.remove('on'));
        return el('div', { class: 'row col', id }, el('span', { class: 'k' }, label),
          list.length ? el('div', { class: 'addrs' }, list.map(a => el('span', { class: 'addr', title: a }, el('span', {}, nameOf(a)), el('button', { type: 'button', 'aria-label': S.removeAddr, title: S.removeAddr, html: ICON.x, onclick: () => { list.splice(list.indexOf(a), 1); save(); } })))) : null,
          el('div', { class: 'edit' }, inp, el('button', { type: 'button', class: 'btn sm', onclick: add }, S.addBtn)), bad);
      };
      const shopName = a => { const s = CAT._sellers.get(a) || CAT.sellers.find(x => x.account === a); return s ? shopOf(s).nickname : short(a); };
      const agentNameOf = a => { const ag = (A.AGENTS || []).find(x => x.account === a); return ag ? A.agentName(ag) : short(a); };
      const failOpts = [['mark', U.mark], ['hide', U.hide]];

      /* 规则集：名字、内容的几句话、导入导出与分享 */
      const nameInp = el('input', { class: 'inp sm', id: 'ru-name', maxlength: 40, value: r.name, placeholder: U.namePh, 'aria-label': U.nameK });
      nameInp.onchange = () => { r.name = nameInp.value; save(); };
      const shareBtn = el('button', { type: 'button', class: 'btn sm', id: 'ru-share', onclick: async e => { if (await copyText(`${location.origin}${location.pathname}#rules/${A.rulesToLink(A.rulesOf())}`, e.currentTarget)) toast(U.linkCopied); } }, U.shareB);
      const sum = A.rulesSummary(r);

      /* 排：照旧 */
      const flip = async to => { try { await A.setRankLocal(to); toast(to ? K.setLocal : K.setServer); } catch (e) { toast(e.code === 'E_RATE' ? S.rate : S.netErr); } draw(); };
      const recBtn = el('button', { type: 'button', class: 'linkbtn', id: 'rk-export', onclick: async () => {
        try {
          const x = await A.api('GET', '/me/records');
          const a = el('a', { href: URL.createObjectURL(new Blob([JSON.stringify(x, null, 1)], { type: 'application/json' })), download: 'records.json' });
          document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 1000);
        } catch (e) { toast(S.netErr); }
      } }, K.exportV);

      return el('div', { class: 'stack' },
        el('div', { class: 'box', id: 'ru-box' },
          row(U.nameK, nameInp),
          el('div', { class: 'row col' }, el('span', { class: 'k' }, U.setK), sum.length ? el('ul', { class: 'rsum', id: 'ru-sum' }, sum.map(t => el('li', {}, t))) : el('span', { class: 'faint', id: 'ru-sum' }, U.none)),
          el('div', { class: 'row racts' }, shareBtn,
            (x => { x.id = 'ru-reset'; return x; })(twice('rureset', U.resetB, U.reset2, async () => { if (await A.setRules(null)) toast(U.resetDone); draw(); })))),

        h3(U.rank, 'ru-rank'),
        el('div', { class: 'box', id: 'rk-box' },
          row(K.k, el('span', { id: 'rk-mode' }, local ? K.local : K.server),
            local ? el('button', { type: 'button', class: 'btn sm', id: 'rk-flip', onclick: () => flip(false) }, K.toServer)
              : (x => { x.id = 'rk-flip'; return x; })(twice('rklocal', K.toLocal, K.toLocal2, () => flip(true)))),
          local ? row(K.codeK, el('span', { class: 'faint', id: 'rk-code' }, store.get('rankCode', '') ? K.codeSet : K.codeNone), el('button', { type: 'button', class: 'linkbtn', id: 'rk-edit', onclick: () => editRank(draw) }, S.edit)) : null,
          row(K.histK, twice('hist', S.clear, S.clearAll2, async () => { try { await A.clearHistory(); toast(S.histCleared); } catch (e) { toast(S.netErr); } draw(); })),
          acct ? row(K.exportK, recBtn) : null,
          linkRow(K.source, 'data.html#rank')),
        local || acct ? note(local ? K.hintLocal : K.hintServer) : null,
        !local && acct ? note(K.hintSwitch) : null,

        h3(U.filt, 'ru-filt'),
        el('div', { class: 'box' },
          addrRow(U.hideSellers, I.hideSellers, shopName, 'ru-sellers'),
          pickRow(U.hideCats, I.hideCategories, CAT.categories.map(c => [c.id, c.label]), 'ru-cats'),
          pickRow(U.chains, I.chains, CAT.chains.map(c => [c.id, A.netShort(c.id)]), 'ru-chains'),
          segRow(U.delivery, I, 'delivery', [['', U.any], ['physical', S.physical], ['digital', S.digital]]),
          numRow(U.priceMax, I, 'priceMax', U.unitU, 'ru-price'),
          pickRow(U.assurance, I.assurance, A.ASSURANCES.map(k => [k, S.src.asr[k]]), 'ru-asr')),
        note(U.filtHint),

        h3(U.std, 'ru-std'),
        el('div', { class: 'box' },
          numRow(U.depositMin, T, 'depositMin', U.unitU, 'ru-dep'),
          numRow(U.completedMin, T, 'completedMin', U.unitN, 'ru-done'),
          swRow(U.noDisputes, T, 'noDisputes', 'ru-nodisp'),
          numRow(U.sinceDays, T, 'sinceDays', U.unitD, 'ru-since'),
          swRow(U.bound, T, 'bound', 'ru-bound'),
          segRow(U.onFail, T, 'onFail', failOpts)),

        h3(U.forAgents, 'ru-ag'),
        el('div', { class: 'box' },
          addrRow(U.hideAgents, G.hide, agentNameOf, 'ru-agents'),
          numRow(U.depositMin, G, 'depositMin', U.unitU, 'ru-agdep'),
          numRow(U.completedMin, G, 'completedMin', U.unitN, 'ru-agdone'),
          numRow(U.disputesMax, G, 'disputesMax', U.unitT, 'ru-agdisp'),
          numRow(U.agSince, G, 'sinceDays', U.unitD, 'ru-agsince'),
          segRow(U.onFail, G, 'onFail', failOpts)),
        null);
    }
    function privacy() {
      const D = A.pv.T, ck = el('input', { type: 'checkbox', role: 'switch', id: 'pv-default', 'aria-label': D.def }); ck.checked = A.pv.byDefault(); ck.disabled = !acct;
      ck.onchange = async () => { ck.disabled = true; try { await A.setPrivate(ck.checked); toast(S.saved); } catch (e) { ck.checked = !ck.checked; toast(S.netErr); } ck.disabled = false; };
      return el('div', { class: 'stack' },
        el('div', { class: 'box' }, row(D.def, acct ? el('label', { class: 'switch solo' }, ck, el('span', { class: 'knob', 'aria-hidden': 'true' })) : loginBtn())),
        note(D.defS),
        el('div', { class: 'box' },
          row(S.clearAll, twice('clear', S.clear, S.clearAll2, async () => {
            if (acct) { try { await A.api('POST', '/auth/logout'); } catch (e) { } }
            try { Object.keys(localStorage).filter(k => k.startsWith('am.')).forEach(k => localStorage.removeItem(k)); } catch (e) { }
            acct = null; A.session.account = null; A.dropRecords(); A.paintAccount(); counts = {}; toast(S.cleared); draw();
          }))),
        note(S.clearHint),
        el('div', { class: 'box' }, linkRow(S.legalK, 'legal.html#privacy')));
    }
    function draw() {
      const n = here;
      const item = (k, label, count) => el('a', { href: '#' + k, class: sec === k ? 'on' : '', 'aria-current': sec === k ? 'page' : null, onclick: e => { e.preventDefault(); go(k); } }, el('span', {}, label), count != null ? el('small', {}, count) : null);
      const titles = { overview: S.secOverview, fav: S.favT, seen: S.seenT, follow: S.followT, account: S.secAccount, notify: S.nt.k, security: S.secSecurity, rules: S.ru.t, privacy: S.secPrivacy };
      const body = sec === 'overview' ? overview() : sec === 'account' ? account() : sec === 'notify' ? notify() : sec === 'security' ? security() : sec === 'rules' ? rulesSec() : sec === 'privacy' ? privacy() : saved(sec);
      box.replaceChildren(
        el('div', { class: 'pagehead' + (sec === 'overview' ? '' : ' in') }, el('h1', {}, S.acctMenu)),
        el('div', { class: 'acctpage' + (sec === 'overview' ? ' home' : '') },
          el('a', { class: 'acctup', href: '#overview', onclick: e => { e.preventDefault(); goUp(); } }, icon('left', 16), S.acctMenu),
          el('nav', { class: 'acctnav', 'aria-label': S.acctMenu },
            el('h3', {}, S.acctMenu),
            item('overview', S.secOverview), el('a', { href: 'orders.html' }, el('span', {}, S.mOrders), icon('right', 13)),
            el('a', { href: 'my-wants.html' }, el('span', {}, A.wants.T.mineT), icon('right', 13)), item('fav', S.favT, n('fav')), item('seen', S.seenT, n('seen')), item('follow', S.followT, n('follow')), el('a', { href: 'connect-ai.html' }, el('span', {}, A.ai.T.t), icon('right', 13)),
            el('h3', {}, S.mSettings),
            SETS.map(([k, t]) => item(k, t))),
          el('div', { class: 'acctmain' }, el('h2', {}, titles[sec]), body)));
    }
    const openShared = () => { if (shared == null) return; const x = A.rulesFromLink(shared); shared = null; if (x) importSheet(x); else toast(S.ru.badLink); };
    addEventListener('hashchange', () => {
      const h = location.hash.slice(1), k = h ? secOf(h) : 'overview';
      if (h.startsWith('rules/')) { shared = h.slice(6); history.replaceState(null, '', '#rules'); }
      if (k && k !== sec) show(k);
      openShared();
    });
    draw(); loadCounts(); openShared();
  }

  /* ---------- 消息：买家与店铺之间的咨询。不是案内消息，下单后的沟通在 Eravon 里 ---------- */
  async function pageMessages() {
    const box = $('#messages');
    try { await A.loadCatalog(); } catch (e) { return fail(box); }
    const acct = await A.me();
    /* 买家区：我问店铺的；卖家区：买家问我店铺的。同一个账号的两边不混在一列里 */
    const mineAs = A.ZONE, title = mineAs === 'seller' ? S.sMsgsT : S.msgs;
    /* 问 AI 也在这一列里，不用登录 */
    const aiOn = mineAs === 'buyer' && !!(A.CONF && A.CONF.support && A.CONF.support.ai), atAi = () => aiOn && location.hash === '#ai';
    if (!acct && !atAi()) { addEventListener('hashchange', () => { if (atAi()) location.reload(); }); box.replaceChildren(el('div', { class: 'pagehead' }, el('h1', {}, title)), emptyState(mineAs === 'seller' ? S.needLoginSeller : S.needLogin, null, el('button', { type: 'button', class: 'btn primary', onclick: () => A.openLogin() }, S.login))); return; }
    let convs = [], cur = null, thread = null, timer = null, lastId = 0, tr = null;
    await A.loadAgents();
    const listEl = el('div', { class: 'clist' }), paneEl = el('div', { class: 'cpane' });
    const wrap = el('div', { class: 'msgs' }, listEl, paneEl);
    /* 对方没有在本站填资料时，退到目录附带的店铺资料(样张)；再没有就用地址 */
    const peerProf = (p, sup, w) => { if (sup && mineAs === 'buyer') return { address: p.address, nickname: S.sup.desk, avatar: null }; const q = mineAs === 'buyer' ? A.PROF[p.address] || {} : {}; if (!p.address) return { address: '0x0', nickname: A.wants.T.c.buyer + (w ? S.sep + w.title : ''), avatar: null }; return { address: p.address, nickname: p.nickname || L(q, 'nickname') || short(p.address), avatar: p.avatar ? ROOT + p.avatar.replace(/^\//, '') : null }; };
    const idOfHash = () => { const m = /c=(\d+)/.exec(location.hash); return m ? +m[1] : null; };
    function drawList() {
      const aiRow = aiOn ? el('a', { class: 'crow2' + (cur === 'ai' ? ' on' : ''), href: '#ai', id: 'row-ai' }, el('span', { class: 'hpic' }, icon('bot', 22)), el('div', { class: 'meta' }, el('b', {}, S.hp.ai), el('span', { dir: 'auto' }, A.help.last() || S.hp.aiS)), el('div', { class: 'side' })) : null;
      if (!acct) return listEl.replaceChildren(aiRow, el('div', { class: 'empty-s' }, el('p', {}, S.needLogin), el('button', { type: 'button', class: 'btn sm', onclick: () => A.openLogin(() => location.reload()) }, S.login)));
      listEl.replaceChildren(...[aiRow].filter(Boolean), ...(convs.length ? convs.map(c => { const p = peerProf(c.peer, c.support, c.want); return el('a', { class: 'crow2' + (c.id === cur ? ' on' : ''), href: '#c=' + c.id },
        avatarOf(p, 'lg'), el('div', { class: 'meta' }, el('b', {}, p.nickname), el('span', { dir: 'auto' }, c.quoted ? (c.state ? statusLine(c.state) : U.quoted) : c.lastText ? A.tr.plain(c.lastText) : c.want ? `${A.wants.T.c.head}${S.sep}${c.want.title}` : c.itemTitle || (c.support ? S.sup.ask : c.declined ? U.declinedTag : c.agent ? c.lastText == null ? A.ap.T.ask1 : G.reqT : ''))),
        el('div', { class: 'side' }, el('small', {}, c.lastAt ? fmtTime(c.lastAt).slice(5) : ''), c.unread ? el('i', { class: 'unread', 'data-own': '' }, c.unread > 99 ? '99+' : c.unread) : null)); })
        : [el('div', { class: 'empty-s' }, mineAs === 'seller' ? S.noConvSeller : S.noConvBuyer)]));
    }
    const G = S.ag, U = A.bu.T;
    /* 代购请求在会话里是一张卡：每件商品的链接、规格、数量与截图，收货地、收货城市、补充说明 */
    const reqCard = r => el('div', { class: 'reqcard', 'data-ref': r.ref }, el('div', { class: 'rh' }, el('b', {}, G.reqT)),
      A.bu.reqItems(r),
      [[G.destK, r.country && r.country !== 'CN' ? A.ccName(r.country) : null], [G.spec, r.spec], [G.city, r.city], [G.note, r.note], [A.pv.T.k, A.pv.said(r.private)]].filter(x => x[1]).map(([k, v]) => el('div', { class: 'q' }, el('span', {}, k), el('span', {}, v))),
      el('div', { class: 'rfoot' }));
    /* 店铺给这位买家的单独报价：规格、件数、总价、寄往哪里。链上的报价读到后排在它下面，带付款键 */
    const offerCard = r => el('div', { class: 'reqcard offer', 'data-ref': r.ref }, el('div', { class: 'rh' }, el('b', {}, S.of.card)),
      [[S.of.opt, r.values.join(' / ')], [S.of.qty, String(r.qty)], [S.of.total, `${num(r.price)} USDC`], [S.of.to, r.country ? A.gd.placeWord(r.country) : null], [S.of.note, r.note]].filter(x => x[1]).map(([k, v]) => el('div', { class: 'q' }, el('span', {}, k), el('span', {}, v))),
      el('div', { class: 'rfoot' }));
    const declineCard = d => el('div', { class: 'reqcard declined' }, el('b', {}, U.declined), el('p', { class: 'faint' }, titleOf(d.ref)), d.note ? el('p', {}, d.note) : null);
    const refsOf = () => thread.messages.filter(m => m.request && m.request.ref);
    /* 一次请求的称呼：头一件的规格，没写规格的用平台名 */
    const titleOf = ref => { const m = refsOf().find(x => x.request.ref === ref); if (!m) return ''; const l = A.bu.reqLinks(m.request); return A.bu.itemTitle(l[0]) + (l.length > 1 ? U.andMore(l.length) : ''); };
    const bubble = m => el('div', { class: 'msg' + (m.from === acct.address ? ' mine' : ''), 'data-at': Date.parse(m.at) }, m.request ? (m.request.want ? A.wants.bidCard : m.request.kind === 'offer' ? offerCard : reqCard)(m.request) : m.declined ? declineCard(m.declined) : A.tr.body(m.text, m.from === acct.address, tr), m.from !== acct.address && m.request ? tr.below([...A.bu.reqLinks(m.request).map(l => l.spec), m.request.spec, m.request.note].filter(Boolean).join('\n')) : m.from !== acct.address && m.declined ? tr.below(m.declined.note) : null, el('small', {}, fmtTime(m.at).slice(5)));
    /* 对方用哪种语言：买家请求里写的、对方写过的最后一段话；代购与店铺默认中文 */
    const hintLang = () => { const r = [...((thread && thread.messages) || [])].reverse().find(m => m.request && m.request.lang); return mineAs === 'seller' ? (r && r.request.lang) || (thread && thread.want && thread.want.lang) || 'en' : 'zh'; };
    const peerLang = async () => { const said = [...thread.messages].reverse().filter(m => m.from !== acct.address && m.text && A.tr.parse(m.text).text.length > 7)[0]; return said ? A.tr.langOf(A.tr.parse(said.text).text, hintLang()) : hintLang(); };
    /* 报价也是会话里的一条，按上链时间排进去；请求卡的脚上写着这次请求到了哪一步，代购这边是「不接」「报价」两枚键 */
    let quotes = [];
    function paintDeal(log) {
      const stick = log.scrollHeight - log.scrollTop - log.clientHeight < 80;
      $$('.msg.qm', log).forEach(n => n.remove());
      const rows = $$('.msg', log);
      for (const q of quotes.slice().sort((a, b) => Date.parse(a.postedAt) - Date.parse(b.postedAt))) {
        const at = Date.parse(q.postedAt), n = el('div', { class: 'msg qm' + (mineAs === 'seller' ? ' mine' : ''), 'data-at': at }, quoteCard(q), el('small', {}, fmtTime(q.postedAt).slice(5)));
        const next = rows.find(r => +r.dataset.at > at); if (next) next.before(n); else log.append(n);
      }
      const off = new Set(thread.messages.filter(m => m.declined).map(m => m.declined.ref));
      for (const m of refsOf()) {
        const r = m.request, card = $(`.reqcard[data-ref="${r.ref}"]`, log), foot = card && $('.rfoot', card); if (!foot) continue;
        /* 求购的报价：先只在会话里，买家选中后由那一家发布；链上的那一条排在它下面 */
        if (r.want) { foot.replaceChildren(...A.wants.bidFoot(r, thread, quotes.some(q => q.quote === r.ref), { publish: x => openBid(thread, x) }).filter(Boolean)); continue; }
        if (r.kind === 'offer') { const live = quotes.some(q => q.quote === r.ref);
          foot.replaceChildren(...[el('span', { class: live ? 'ok' : '' }, live ? S.of.live : mineAs === 'buyer' ? S.of.waitB : S.of.waitS), mineAs === 'seller' && !live ? el('button', { type: 'button', class: 'btn sm', 'data-remake': r.ref, onclick: () => openOffer(thread, r) }, S.of.again) : null].filter(Boolean)); continue; }
        const n = quotes.filter(q => q.quote === r.ref && q.ship?.stage !== 'freight').length, state = n ? U.quotedN(n) : off.has(r.ref) ? U.declinedTag : mineAs === 'buyer' ? G.noQuote : U.toQuote;
        const quote = () => A.bu.startQuote(Object.assign({ conv: cur }, r));
        foot.replaceChildren(...[el('span', { class: n ? 'ok' : '' }, state), mineAs === 'seller' ? el('span', { class: 'rb' }, n || off.has(r.ref) ? null : el('button', { type: 'button', class: 'btn sm', 'data-decline': r.ref, onclick: () => A.bu.openDecline(r.ref, () => openConv(cur)) }, U.declineBtn), el('button', { type: 'button', class: 'btn sm' + (n ? '' : ' primary'), 'data-quote': r.ref, onclick: quote }, G.quote)) : null].filter(Boolean));
      }
      if (stick) log.scrollTop = log.scrollHeight;
    }
    /* 报价卡：链上读到的一条报价。买家这边带付款键 */
    const agentOf = q => (A.AGENTS || []).find(x => x.account === q.account);
    function quoteCard(q) {
      const Q = (k, ...v) => el('div', { class: 'q' }, el('span', {}, k), el('span', {}, v)), sh = q.ship, fr = !!sh && sh.stage === 'freight';
      /* 运费单与货款单里写的运价对照：高出的、运价已过期的都写明 */
      const ag = q.agreed, over = ag && !ag.expired ? A.bu.cents(q.price) - A.bu.cents(ag.price) : 0;
      const dep = A.CAT.sample || !q.payLink ? true : A.depositFor(q.chain, q.amount, q.fund);
      const why = q.order || q.paid ? null : A.locked() ? S.locked : q.payLink ? (dep === true || mineAs !== 'buyer' ? null : dep === false ? S.depNoQuote : S.depChecking) : q.stopped ? G.quoteStopped : q.review.result === 'invalid' ? G.quoteBad : G.quoteOff;
      const buy = () => A.sendAI('buy', { physical: !q.digital, id: q.item, link: q.payLink, price: q.price, chainId: q.chain, chainName: netName(q.chain), guild: EN ? A.CAT.guild.nameEn : A.CAT.guild.name, sums: q.hidden ? { goods: q.sum, note: q.delivery } : null });
      /* 隐私报价：浏览器重算的哈希与链上的对不上，就不给付款键 */
      const asked = (refsOf().find(m => m.request.ref === q.quote) || { request: {} }).request.private;
      const payKey = () => isIOS ? el('button', { type: 'button', class: 'btn primary', onclick: buy }, S.toai.k)
        : Object.assign(el('a', { class: 'btn primary', href: A.payHref(q.payLink, q.item, 1, !q.digital) }, S.pay), { onpay: () => store.set('paying', { item: q.item, title: q.title, price: q.price, seller: q.seller, digital: q.digital }) });
      const pay = !q.payLink || mineAs !== 'buyer' || A.locked() || dep !== true || (q.hidden && !q.same) ? null : [
        q.hidden ? el('button', { type: 'button', class: 'btn primary', 'data-check': '', onclick: () => A.pv.paySheet(q, payKey()) }, S.pay) : payKey(),
        isIOS ? null : A.aiKey(buy)];
      return el('div', { class: 'quote' + (q.payLink || q.order || q.paid ? '' : ' off') },
        el('h4', {}, q.title, q.ship || q.source ? el('span', { class: 'sctag sc-' + (q.ship ? 'abroad' : 'home') }, G.sc[q.ship ? 'abroad' : 'home']) : null, q.ship ? el('span', { class: 'tag' }, G.stageShort[q.ship.stage]) : null, q.hidden ? el('span', { class: 'tag' }, A.pv.T.k) : null, q.settling ? el('span', { class: 'tag settling' }, S.settling) : null),
        q.source ? el('div', { class: 'src' }, q.assurance === 'own' ? null : el('span', { class: 'asr inline asr-' + q.assurance }, S.src.asr[q.assurance]), el('a', { class: 'srclink', href: q.source.url, target: '_blank', rel: 'noopener noreferrer nofollow' }, `${A.platName(q.source.platform)}${S.sep}${A.hostOf(q.source.url)}`, icon('ext', 13))) : null,
        el('div', { class: 'two' }, q.source && q.source.price ? el('div', {}, el('span', {}, G.platPrice(A.platName(q.source.platform))), el('b', {}, num(q.source.price)), el('small', {}, EN ? 'CNY' : '元')) : null,
          el('div', {}, el('span', {}, G.quotePrice), el('b', {}, num(q.price)), el('small', {}, 'USDC'))),
        q.source && q.source.more ? q.source.more.map(m => el('div', { class: 'src' }, el('a', { class: 'srclink', href: m.url, target: '_blank', rel: 'noopener noreferrer nofollow' }, `${A.platName(m.platform)}${S.sep}${A.hostOf(m.url)}`))) : null,
        q.proofs.length ? el('div', { class: 'q' }, el('span', {}, S.src.proofsK), el('span', {}, q.proofs.map(k => S.src.proof[k]).join(S.sep))) : null,
        sh ? Q(G.destK, A.ccName(sh.to)) : null, sh && A.bu.banLink(agentOf(q), sh.to) ? Q(U.bansK, A.bu.banLink(agentOf(q), sh.to)) : null,
        sh && sh.freight ? Q(G.freightK, `${num(sh.freight)} ${EN ? 'CNY' : '元'}`) : null,
        fr && q.parcelOrders ? Q(U.packK, U.count(q.parcelOrders)) : null,
        sh && sh.weight ? Q(G.weightK, G.kg(sh.weight)) : null,
        ag ? Q(sh ? U.agreedK : A.wants.T.c.agreed, ag.expired ? U.agreedOff : [`${num(ag.price)} USDC${S.sep}`, el('em', { class: over > 0 ? 'bad' : 'good' }, over > 0 ? U.agreedOver(num(A.bu.usdc(over))) : U.agreedOk)]) : null,
        sh && sh.stage === 'goods' ? [Q(U.release, U.releaseV), Q(U.rateK, A.bu.rateLine(sh.rate)), Q(U.untilK, sh.rate.until), Q(U.storeK, U.storeV(sh.storage))] : null,
        sh && sh.stage !== 'goods' ? Q(G.dutyK, sh.dutyPaid ? [G.dutyPaid, A.gd.dutySaid(sh.dutyNote, true)] : G.dutyBuyer) : null,
        q.taxes ? Q(A.gd.T.dutyT, [A.gd.T.duty[q.taxes.duty], A.gd.dutySaid(q.taxes.note, false)]) : null,
        el('div', { class: 'q' }, el('span', {}, S.deliver), el('span', {}, dur(q.deliveryWindow))),
        el('div', { class: 'q' }, el('span', {}, S.confirm), el('span', {}, dur(q.confirmWindow))),
        el('div', { class: 'q' }, el('span', {}, G.network), el('span', {}, netName(q.chain))),
        (r => r.length ? Q(A.rt.T.rules, el('button', { type: 'button', class: 'linkbtn', 'data-back': '', onclick: () => sheetOf(A.rt.T.rules, A.gd.backView(r)) }, A.gd.backWord(r))) : null)(A.gd.backRows(q.hidden ? q.original : q.delivery)),
        q.delivery ? Q(A.gd.T.note, el('button', { type: 'button', class: 'linkbtn', 'data-terms': q.termsHash || '', onclick: () => sheetOf(A.gd.T.note, el('pre', { class: 'gterms' }, q.delivery)) }, A.gd.T.full)) : null,
        sh && sh.stage === 'goods' ? el('p', { class: 'hint' }, U.freightPaid + (EN ? ' ' : '') + U.freeLate) : null,
        ...A.pv.quoteBox(q, asked, mineAs),
        why ? el('p', { class: 'hint warn' }, why) : null, q.order || q.paid ? el('div', { class: 'acts' }, el('span', { class: 'tag ' + (q.state && q.state.status === 'disputed' ? 'warm' : q.state && q.state.status === 'closed' ? '' : 'ok') }, q.state && q.state.status !== 'opened' && q.state.status !== 'delivered' ? null : icon('check', 13), q.state ? statusLine(q.state) : S.stLine.pending), el('a', { class: 'btn sm', href: mineAs === 'buyer' ? 'orders.html' : 'seller-orders.html?k=' + q.seller }, U.seeOrder)) : null,
        pay ? el('div', { class: 'acts' }, pay) : null, pay && !q.digital ? el('p', { class: 'digpay' }, icon('pin', 15), el('span', {}, S.addrNote)) : null, pay ? A.bu.ethNote() : null, pay ? el('p', { class: 'hint' }, el('button', { type: 'button', class: 'linkbtn', 'data-claim': '', onclick: async () => { let l = []; try { l = await A.gd.ladderOf(q); } catch (e) { } sheetOf(S.fd.k, A.gd.claimFacts(q.amount, l)); } }, S.fd.k)) : null);
    }
    let quoteWatch = null, depTimer = null;
    /* 只给一位买家的商品包：下载，或一点即发给卖家自己的 AI（手机上只能这样发布）。交出去以后盯着链上 */
    function handOver(sh, title, th, r, chain, done) {
      const packs = GD_().packsOf(r.packages), rec = zip => ({ item: r.item, account: acct.address, at: Date.now(), zip, conv: th.id, product: r.watch });
      const watch = async (zip, byAi) => { store.set('lastzip', zip); const x = rec(zip); pubAdd(x); sh.swap(title, el('div', { class: 'form' }, byAi ? null : el('p', { class: 'hint' }, S.of.next), pubWatch(x))); await done(); };
      const p = { zip: r.packages.map(x => x.name).join(' '), links: r.packages.map(x => x.url), guild: EN ? A.CAT.guild.nameEn : A.CAT.guild.name, chains: [{ id: chain, name: netName(chain) }], old: false };
      sh.swap(title, el('div', { class: 'form', id: 'handover' }, el('p', { class: 'hint' }, p.zip), el('div', { class: 'handkeys' },
        el('button', { type: 'button', class: 'btn' + (A.isMobile ? '' : ' primary'), id: 'ho-zip', onclick: async e => { e.currentTarget.disabled = true; try { const [pack] = await packs, a = el('a', { href: URL.createObjectURL(pack.blob), download: pack.name }); document.body.append(a); a.click(); a.remove(); await watch(pack.name); } catch (x) { toast(S.netErr); } } }, S.of.make),
        Object.assign(A.aiKey(async () => { if (await A.sendAI('publish', p)) await watch(p.zip, true); }, A.isMobile ? 'lead' : ''), { id: 'ho-ai' }))));
    }
    const GD_ = () => A.gd;
    /* 买家选中的求购报价：价格、运费、时间与寄往哪里都照那张卡，只补发货地、网络与描述，生成只给这位买家的商品包 */
    async function openBid(th, r) {
      const W_ = A.wants.T, P = W_.p, GD = A.gd, tpl = GD.templates().find(x => x.default) || {}, dig = !!r.digital, from = A.placePicker('bp-from'); from.value = tpl.shipFrom || '';
      const nets = A.CAT.chains.map(c => c.id), net = el('select', { class: 'sel', id: 'bp-net' }, nets.map(id => el('option', { value: id }, netName(id)))); net.value = [((tpl.chains || [])[0]), 8453, nets[0]].find(x => nets.includes(x));
      const cat = A.wants.catSel('bp-cat');
      const desc = el('textarea', { class: 'ta sm', id: 'bp-desc', maxlength: 2000 }); desc.value = r.note || '';
      /* 默认的那套条款写着含税、又是寄往境外的，税费说明就在这里填 */
      const tax = GD.dutyNote('bp-dutynote', 'dutynote'), taxed = () => !dig && tpl.duty === 'paid' && GD.landOf(r.country) !== (GD.landOf(from.value) || 'CN'), paintTax = () => { tax.hidden = !taxed(); }; tax.el.className = 'f dutynote'; paintTax(); from.el.addEventListener('change', paintTax); from.el.addEventListener('click', () => setTimeout(paintTax));
      const err = errBox(), say = m => { err.textContent = m; err.classList.add('on'); }, line = (k, v) => el('div', { class: 'row' }, el('span', { class: 'k' }, k), el('span', { class: 'v' }, v));
      const go = el('button', { type: 'button', class: 'btn primary', id: 'bp-go', onclick: async () => {
        if (!cat.value) return say(P.eCat); paintTax(); if (taxed() && !tax.value) return say(GD.T.dn.e); go.disabled = true; err.classList.remove('on');
        try {
          const goods = { category: cat.value, description: desc.value.trim(), chains: [+net.value] }; if (!dig && from.value) goods.ship_from = from.value; if (taxed()) goods.duty_note = tax.value;
          const x = await A.api('POST', '/me/package', { lang: A.DL, bid: r.ref, goods });
          if (x.problems) { go.disabled = false; return say(x.problems.map(p => p.say).join(' ')); }
          handOver(sh, P.t, th, x, +net.value, poll);
        } catch (e) { go.disabled = false; say(e.code === 'E_RATE' ? S.rate : S.netErr); }
      } }, W_.next);
      const sh = sheetOf(P.t, el('div', { class: 'form gtform' }, el('b', { class: 'shsub', dir: 'auto' }, r.wantTitle), el('div', { class: 'box' }, line(W_.c.total, `${num(r.price)} USDC`), line(W_.c.arrive, W_.arrive(r.days)), dig ? null : line(W_.f.place, A.wants.spot(r.country))),
        el('div', { class: 'f' }, el('label', { for: 'bp-cat' }, P.cat), cat), el('div', { class: 'grid2' }, dig ? null : el('div', { class: 'f' }, el('label', { for: 'bp-from' }, P.from), from.el), el('div', { class: 'f' }, el('label', { for: 'bp-net' }, P.net), net)), tax.el, el('div', { class: 'f' }, el('label', { for: 'bp-desc' }, P.desc), desc), el('p', { class: 'hint' }, P.hint), err), go);
    }
    /* 单独报价：选规格、件数、总价与收货地，发到会话里，再生成一份只给这位买家的商品包 */
    async function openOffer(th, was) {
      const O = S.of, GD = A.gd; let w; try { w = await A.api('GET', '/me/items/' + encodeURIComponent(th.item)); } catch (e) { return toast(e.code === 'E_NOT_FOUND' ? S.gsl.gone : S.netErr); }
      const dig = w.how === 'digital', unit = dig && w.deliveryWindow % 3600 === 0 ? 'h' : GD.unitOf(w.deliveryWindow), sels = w.options.map((o, i) => { const s = el('select', { class: 'sel', id: 'of-opt' + i }, el('option', { value: '' }, O.eOpt), o.values.map(v => el('option', { value: v }, v))); if (was) s.value = was.values[i] || ''; else if (o.values.length === 1) s.value = o.values[0]; return s; });
      const qty = el('input', { class: 'inp', id: 'of-qty', inputmode: 'numeric', value: was ? was.qty : 1 }), total = el('input', { class: 'inp', id: 'of-total', inputmode: 'decimal', value: was ? was.price : '' }), days = el('input', { class: 'inp', id: 'of-days', inputmode: 'numeric', value: Math.max(1, Math.round(w.deliveryWindow / GD.UNIT[unit])) }), note = el('input', { class: 'inp', id: 'of-note', maxlength: 200, placeholder: O.notePh, value: was ? was.note : '' });
      const nets = w.chains.length ? w.chains : [((A.CAT.chains.find(c => c.id === 8453) || A.CAT.chains[0]) || {}).id], net = el('select', { class: 'sel', id: 'of-net' }, nets.map(id => el('option', { value: id }, netName(id))));
      let place = was ? was.country || '' : '';
      const pb = el('button', { type: 'button', class: 'inp sel pick', id: 'of-place' }), paintP = () => { pb.textContent = place ? GD.placeWord(place) : GD.T.pickPlace; pb.classList.toggle('unset', !place); };
      const pick = GD.placeList({ id: 'of-place', value: () => place, specials: ['CN'], btn: pb, onpick: v => { place = v; paintP(); guess(); } }); paintP();
      /* 先按单价、件数与运费算一个总价，卖家再改 */
      let own = !!was; total.addEventListener('input', () => { own = true; });
      const chosen = () => sels.map(s => s.value);
      function guess() {
        if (own || chosen().some(v => !v) || !/^[1-9]\d?$/.test(qty.value.trim())) return;
        const pk = chosen().map((v, i) => w.options[i].values.indexOf(v) + 1).join('.') || '0', l = w.parts.length ? w.parts.filter(p => p.option === pk) : [w]; if (!l.length) return;
        const f = p => p.freight ? p.freight.postage : '0', fit = place ? l.filter(p => p.freight && GD.fit(p.freight.serves, place)).sort((a, b) => GD.fit(b.freight.serves, place) - GD.fit(a.freight.serves, place))[0] : null, one = GD.units(l[0].price) - GD.units(f(l[0]));
        total.value = GD.usdc(one * BigInt(qty.value.trim()) + GD.units(fit ? f(fit) : '0'));
      }
      sels.forEach(s => s.addEventListener('change', guess)); qty.addEventListener('input', guess); guess();
      const err = errBox(), fd = (l, x, unit) => el('div', { class: 'f' }, el('label', { for: x.id }, l), unit ? el('div', { class: 'unit' }, x, el('em', {}, unit)) : x);
      const say = m => { err.textContent = m; err.classList.add('on'); };
      const go = el('button', { type: 'button', class: 'btn primary', id: 'of-go', onclick: async () => {
        err.classList.remove('on'); const values = chosen(), q = qty.value.trim(), price = total.value.trim(), dd = +days.value.trim();
        if (values.some(v => !v)) return say(O.eOpt); if (!/^[1-9]\d?$/.test(q)) return say(O.eQty); if (!GD.MONEY.test(price) || !(+price > 0)) return say(O.ePrice); if (!dig && !place) return say(O.eTo); if (!(Number.isInteger(dd) && dd >= 1)) return say(S.eDd); if (!dig && !GD.timed(acct.terms)) return say(GD.T.tFirst);
        go.disabled = true;
        try {
          const r = await A.api('POST', '/me/package', { lang: A.DL, offer: { conversation: th.id, values, qty: +q, price, place: dig ? '' : place, deliver_within: dd + unit, note: note.value.trim(), chain: +net.value, again: was ? was.ref : null } });
          if (r.problems) { go.disabled = false; return say(r.problems.map(p => p.say).join(' ')); }
          await poll(); handOver(sh, O.t, th, r, +net.value, poll);
        } catch (e) { go.disabled = false; say(e.code === 'E_RATE' ? S.rate : S.netErr); }
      } }, A.wants.T.next);
      const sh = sheetOf(O.t, el('div', { class: 'form gtform' }, el('b', { class: 'shsub' }, w.title),
        sels.length ? el('div', { class: 'grid2' }, sels.map((s, i) => fd(w.options[i].name, s))) : null,
        el('div', { class: 'grid2' }, fd(O.qty, qty), dig ? null : el('div', { class: 'f' }, el('label', { for: 'of-place' }, O.to), pick), fd(O.total, total, 'USDC'), fd(O.days, days, GD.unitWord(unit)), nets.length > 1 ? fd(O.net, net) : null),
        fd(O.note, note), el('p', { class: 'hint' }, O.hint), err), go);
      ['input', 'change'].forEach(k => sh.mask.addEventListener(k, () => err.classList.remove('on')));
    }
    async function loadList() { if (!acct) return drawList(); try { convs = (await A.api('GET', '/conversations')).filter(c => c.role === mineAs); drawList(); A.paintUnread(); } catch (e) { if (!convs.length) listEl.replaceChildren(emptyState(S.netErr)); } }
    /* 求购的买家下单以后，卖家在这里看得到完整地址，点一下复制 */
    const whoIs = p => el('b', {}, p.nickname, mineAs === 'seller' && thread.want && thread.peer.address ? el('button', { type: 'button', class: 'caddr mono', title: thread.peer.address, onclick: async () => { if (await copyText(thread.peer.address)) toast(S.copied); } }, short(thread.peer.address)) : null);
    async function poll() {
      if (cur == null || cur === 'ai' || document.hidden) return;
      try {
        const d = await A.api('GET', `/conversations/${cur}?after=${lastId}`);
        if (JSON.stringify(d.want) !== JSON.stringify(thread.want)) { thread.want = d.want; if (JSON.stringify(d.peer) !== JSON.stringify(thread.peer)) { thread.peer = d.peer; const p = peerProf(d.peer, thread.support), b = $('.chead b', paneEl), v = $('.chead .av', paneEl); if (b) b.replaceWith(whoIs(p)); if (v) v.replaceWith(avatarOf(p)); } const h = $('.citem', paneEl); if (h && d.want) h.replaceWith(A.wants.headLine(d.want)); paintDeal($('.log', paneEl)); }
        if (d.messages.length) { const log = $('.log', paneEl); const stick = log.scrollHeight - log.scrollTop - log.clientHeight < 80; for (const m of d.messages) { thread.messages.push(m); log.append(bubble(m)); lastId = Math.max(lastId, m.id); } if (thread.agent || refsOf().length) paintDeal(log); if (stick) log.scrollTop = log.scrollHeight; loadList(); }
      } catch (e) { }
    }
    async function openConv(id) {
      clearInterval(timer); clearInterval(depTimer); if (quoteWatch) { quoteWatch.stop(); quoteWatch = null; } cur = id; A.help.leave(); wrap.classList.toggle('open', id != null); drawList();
      if (id === 'ai') return A.help.fill(paneEl, el('a', { class: 'back iconbtn', href: acct ? '#' : 'index.html', 'aria-label': S.msgs, html: ICON.left }));
      if (id == null) { paneEl.replaceChildren(el('div', { class: 'empty' }, el('p', {}, S.pickConv))); return; }
      quotes = [];
      try { thread = await A.api('GET', '/conversations/' + id); } catch (e) { paneEl.replaceChildren(emptyState(e.code === 'E_NOT_FOUND' || e.code === 'E_FORBIDDEN' ? S.noMsgs : S.netErr)); return; }
      lastId = thread.messages.reduce((a, m) => Math.max(a, m.id), 0);
      tr = A.tr.session(id, hintLang);
      const p = peerProf(thread.peer, thread.support), it = A.itemOf(thread.item), cv = convs.find(c => c.id === id);
      const log = el('div', { class: 'log' }, thread.messages.map(bubble));
      const ta = el('textarea', { class: 'ta', rows: 1, maxlength: 2000, placeholder: S.msgPh, 'aria-label': S.msgPh });
      const send = async () => {
        const text = ta.value.trim(); if (!text) return;
        sendBtn.disabled = true;
        try { await A.api('POST', `/conversations/${id}/messages`, { text: attach ? await attach.finish(text) : text }); ta.value = ''; ta.style.height = ''; if (attach) attach.clear(); await poll(); log.scrollTop = log.scrollHeight; }
        catch (e) { toast(e.long ? A.tr.T.long : e.code === 'E_WAIT' ? A.wants.T.wait : e.code === 'E_RATE' ? S.rate : e.code === 'E_FORM' ? S.msgTooLong : e.code ? S.netErr : A.tr.T.fail); }
        sendBtn.disabled = false; ta.focus();
      };
      const sendBtn = el('button', { type: 'button', class: 'btn primary', onclick: send }, S.send);
      ta.addEventListener('keydown', e => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); send(); } });
      ta.addEventListener('input', () => { ta.style.height = ''; ta.style.height = Math.min(140, ta.scrollHeight) + 'px'; });
      const attach = A.tr.composer(peerLang, ta);
      /* 从订单的「与卖家协商」过来的：替买家起个头，由他补完再发 */
      const said = A.draft.get('say'); if (said && said.id === id) { A.draft.del('say'); ta.value = said.text; requestAnimationFrame(() => { ta.dispatchEvent(new Event('input')); ta.focus(); ta.setSelectionRange(ta.value.length, ta.value.length); }); }
      const lastPeer = () => [...thread.messages].reverse().find(m => m.from !== acct.address);
      /* 每两秒看一次这些请求与报价在链上有没有新的一条 */
      {
        paintDeal(log);
        quoteWatch = A.watch(() => { const l = refsOf().slice(-40).map(m => m.request.ref); return l.length ? '/quotes?ref=' + l.join(',') : null; }, async d => { const n = quotes.length; quotes = await A.pv.check(d.quotes); paintDeal(log); if (quotes.length !== n) loadList(); }, 2000, true);
        depTimer = setInterval(async () => { if (document.hidden || mineAs !== 'buyer' || A.CAT.sample || !quotes.some(q => q.payLink && A.depositFor(q.chain, q.amount, q.fund) !== true)) return; await A.freshState(); paintDeal(log); }, 8000);
        quoteWatch.now();
      }
      /* 导出为证据：整段会话，带本站签名。代购请求的订单由服务器按报价放进去；商品会话列出这件商品上自己这边的订单，勾选的标进记录 */
      const exportConv = async () => {
        const T = S.tr; let cands = [];
        if (!thread.agent && !A.CAT.sample) {
          try {
            const addrs = mineAs === 'buyer' ? store.get('buyers', []) : (acct.sellers || []);
            if (addrs.length) cands = (await A.api('GET', `/orders?${mineAs}=` + addrs.join(','))).orders.filter(o => o.item === thread.item && !o.quote).slice(0, 20);
          } catch (e) { }
        }
        const picked = new Set(mineAs === 'buyer' ? cands.map(o => o.order) : []);
        const rows = cands.map(o => el('label', { class: 'radio' }, el('input', { type: 'checkbox', checked: picked.has(o.order), onchange: e => { if (e.target.checked) picked.add(o.order); else picked.delete(o.order); } }),
          el('span', { class: 'xord' }, el('span', { class: 'mono' }, short(o.order)), el('small', {}, T.orderLine(fmtTime(o.events[0].at), num(o.price), S.st[o.status] || o.status)))));
        const go = el('button', { type: 'button', class: 'btn primary', onclick: async () => {
          go.disabled = true;
          try {
            const t = await A.api('GET', `/conversations/${id}/transcript` + (picked.size ? '?order=' + [...picked].join(',') : ''));
            const a = el('a', { href: URL.createObjectURL(new Blob([JSON.stringify(t, null, 2) + '\n'], { type: 'application/json' })), download: `akhuzan-transcript-${id}-${t.exportedAt.slice(0, 10)}.json` });
            document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 10000);
            sh.close(); toast(T.done);
          } catch (e) { go.disabled = false; toast(S.netErr); }
        } }, T.go);
        const sh = sheetOf(T.exportT, el('div', { class: 'form' }, el('p', { class: 'hint' }, T.exportNote), rows.length ? el('div', { class: 'radios' }, el('b', { class: 'xlbl' }, T.marks), rows) : null), go);
      };
      paneEl.replaceChildren(...[
        el('header', { class: 'chead' }, el('a', { class: 'back iconbtn', href: '#', 'aria-label': S.msgs, html: ICON.left }), avatarOf(p), whoIs(p),
          thread.support || !thread.peer.address ? null : el('button', { type: 'button', class: 'iconbtn', id: 'exportconv', 'aria-label': S.tr.exportT, title: S.tr.exportT, html: ICON.save, onclick: exportConv }),
          thread.support ? null : el('button', { type: 'button', class: 'iconbtn', 'aria-label': S.report, title: S.report, html: ICON.flag, onclick: () => { const m = lastPeer(); if (m) A.openReport('message', `${id}:${m.id}`); else if (thread.want) A.openReport('want', thread.want.id); else A.openReport(thread.agent && mineAs === 'buyer' ? 'agent' : 'shop', thread.peer.address); } })),
        thread.want ? A.wants.headLine(thread.want) : it || (cv && cv.itemTitle) ? el(it ? 'a' : 'div', { class: 'citem', href: it ? 'item.html?id=' + it.id : null }, (it && it.images[0]) ? el('img', { src: A.img(it.images[0], 480), alt: '' }) : (cv && cv.itemImage ? el('img', { src: ROOT + cv.itemImage.replace(/^\//, ''), alt: '' }) : null),
          el('span', {}, it ? L(it, 'title') : cv.itemTitle), it ? (p_ => el('span', { class: 'price' }, el('b', {}, num(p_.from)), el('small', {}, p_.to !== p_.from ? S.priceFrom : 'USDC')))(A.priceSpan(it)) : null) : null,
        log,
        el('p', { class: 'hint cnote' }, thread.support ? S.sup.note : S.msgNote), attach ? attach.el : null,
        el('div', { class: 'composer' }, ta, mineAs === 'seller' && !thread.agent && !thread.support && !thread.want ? el('button', { type: 'button', class: 'btn', id: 'offer', onclick: () => openOffer(thread) }, S.of.btn) : null, sendBtn)].filter(Boolean));
      log.scrollTop = log.scrollHeight;
      /* 正看着最新一条时，译文多出几行、或下面的预览撑开，都跟着留在最底下 */
      let atEnd = true; log.addEventListener('scroll', () => { atEnd = log.scrollHeight - log.scrollTop - log.clientHeight < 40; }, { passive: true });
      const hold = () => { if (atEnd) log.scrollTop = log.scrollHeight; }; new ResizeObserver(hold).observe(log); new MutationObserver(() => requestAnimationFrame(hold)).observe(log, { childList: true, subtree: true, attributes: true, attributeFilter: ['hidden'] });
      if (!matchMedia('(max-width: 760px)').matches) ta.focus();
      timer = setInterval(poll, 8000);
      loadList();
    }
    box.replaceChildren(el('div', { class: 'pagehead' }, el('h1', {}, title)), acct ? await notifyBar() : '', wrap);
    /* 会话框占满标题以下的一屏：输入框总在屏内，不随上面多一条少一条而掉出去 */
    const fit = () => { wrap.style.height = innerWidth > 760 ? Math.max(400, innerHeight - Math.round(wrap.getBoundingClientRect().top + scrollY) - 22) + 'px' : ''; };
    addEventListener('resize', fit); new ResizeObserver(fit).observe($('.top') || document.body); $$('.sample,.ntbar').forEach(x => new ResizeObserver(fit).observe(x)); fit();
    await loadList();
    /* 另一个区的会话从这里打不开：链接带着别的会话号时，退回列表 */
    const mineOnly = id => (id != null && convs.some(c => c.id === id)) ? id : null;
    const go = async () => { const id = idOfHash(); if (atAi()) return openConv('ai'); if (!acct) return location.reload(); if (id != null && !convs.some(c => c.id === id)) await loadList(); openConv(mineOnly(id)); };
    addEventListener('hashchange', go); go();
  }

  /* ---------- 发布中：下载商品包后，按「商品号 + 账号」每秒问一次服务器；链上读到这条上架记录，就拿包里的内容逐项对照 ---------- */
  const W = S.pw;
  const pubList = () => store.get('publishing', []).filter(r => r && r.item && r.account && r.product && Date.now() - r.at < 30 * 86400e3);
  const pubSave = l => store.set('publishing', l.slice(0, 12));
  const pubAdd = rec => pubSave([rec, ...pubList().filter(r => r.item !== rec.item)]);
  const pubDrop = item => pubSave(pubList().filter(r => r.item !== item));
  const shaText = async s => '0x' + [...new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(s)))].map(b => b.toString(16).padStart(2, '0')).join('');
  const normText = s => (s || '').replace(/\r\n?/g, '\n').trim();
  /* 价格换成 USDC 的最小单位（6 位小数），当字符串比 */
  const usdcUnits = n => { const [a, b = ''] = String(n).split('.'); return /^\d+$/.test(a + b) ? String(BigInt(a + (b + '000000').slice(0, 6))) : ''; };
  const clip = s => { const t = String(s == null || s === '' ? W.none : s).replace(/\s+/g, ' '); return t.length > 48 ? t.slice(0, 48) + '…' : t; };
  /* 一条上架记录与包里内容的逐项对照：{label, ok, want, got}，ok 为 null 的是包里没填、不比 */
  async function pubDiff(rec, p) {
    const d = p.detail, P = rec.product, st = d.series ? d.series.stage : 1, ph = P.phases ? P.phases[st - 1] : null, b = d.block || {};
    const rows = [], add = (label, ok, want, got) => rows.push({ label, ok, want, got });
    /* 多规格、多档运费的商品：这一条是其中哪一份 */
    const part = !ph && P.parts ? P.parts.find(x => x.id === (b.part ? b.part.id : P.parts[0].id)) || P.parts[0] : null;
    const name = ph ? ph.name : part ? part.title : P.name;
    add(W.name, d.title === name, name, d.title);
    const desc = normText(ph && st > 1 ? '' : P.description);
    add(W.desc, d.goodsOnBoard && normText(d.description) === desc, desc, d.description);
    const notes = normText(ph ? ph.notes : part && part.notes || P.deliveryNotes);
    if (notes) {
      const t = normText(d.delivery);
      add(W.del, d.deliveryOnBoard ? (t === notes || t.endsWith('\n' + notes)) : (await shaText(notes)) === d.deliverySha256, notes, d.deliveryOnBoard ? d.delivery : d.deliverySha256);
    }
    if (st === 1) add(W.imgs, JSON.stringify(d.images) === JSON.stringify(P.images), W.count(P.images.length), W.count(d.images.length));
    const price = ph ? ph.price : part ? part.price : P.price;
    add(W.price, d.amount === usdcUnits(price), `${price} USDC`, `${num(Number(d.amount) / 1e6)} USDC`);
    const secs = ph ? ph.seconds || ph.days * 86400 : P.deliverySeconds || P.deliveryDays * 86400, csecs = P.confirmSeconds || P.confirmDays * 86400;
    add(W.deliver, d.deliveryWindow === secs, dur(secs), dur(d.deliveryWindow));
    add(W.confirm, d.confirmWindow === csecs, dur(csecs), dur(d.confirmWindow));
    if (P.openWindowSeconds && st > 1) add(S.openK, d.openWindow >= P.openWindowSeconds && !d.buyerMayOpen, S.byPrev, dur(d.openWindow) + (d.buyerMayOpen ? S.sep + S.buyerOpen : ''));
    else if (P.openWindowSeconds) add(S.openK, d.openWindow === P.openWindowSeconds && d.buyerMayOpen === !!P.buyerMayOpen, dur(P.openWindowSeconds), dur(d.openWindow) + (d.buyerMayOpen ? S.sep + S.buyerOpen : ''));
    const want = P.tiers.map(t => [Math.round(t.pct * 100), normText(t.when)]), got = d.tiers.map(t => [t.bps, normText(t.note)]).sort((x, y) => x[0] - y[0]);
    const show = l => l.map(([bps, n]) => `${bps / 100}% ${n}`).join('；');
    add(W.tiers, JSON.stringify(want) === JSON.stringify(got), show(want), show(got));
    add(W.cat, b.category === P.category && b.sub === P.sub, `${P.category}/${P.sub}`, b.category ? `${b.category}/${b.sub}` : '');
    if (P.shipFrom || b.shipFrom) add(W.from, (b.shipFrom || '') === (P.shipFrom || ''), A.placeName(P.shipFrom), A.placeName(b.shipFrom));
    if (P.deliveryKind || b.delivery) add(S.howK, (b.delivery || 'physical') === (P.deliveryKind || 'physical'), S[P.deliveryKind === 'digital' ? 'digital' : 'physical'], S[b.delivery === 'digital' ? 'digital' : 'physical']);
    if (P.referrer || b.referrer) add(W.ref, (b.referrer || '') === (P.referrer || '').toLowerCase(), P.referrer && short(P.referrer), b.referrer && short(b.referrer));
    const lim = part ? part.limit : P.limit;
    if (lim || b.limit) add(W.limit, (b.limit || null) === (lim || null), lim, b.limit);
    if (P.options || b.part) add(A.gd.T.optT, !!b.part && JSON.stringify(P.options || []) === JSON.stringify(b.part.options) && JSON.stringify(P.all || P.parts.map(x => x.id)) === JSON.stringify(b.part.all), ...[[P.options, P.all || P.parts.map(x => x.id)], b.part ? [b.part.options, b.part.all] : [[], []]].map(([o, l]) => (o || []).map(x => `${x.name} ${x.values.join('/')}`).join(S.sep) + `（${l.length}）`));
    const fw = ph ? P.freight || null : part && part.serves ? { serves: part.serves, postage: part.postage } : null, fs = f => f ? `${A.gd.placesWord(f.serves)}${S.sep}${f.postage} USDC` : '';
    if (fw || b.freight) add(A.gd.T.frT, (fw ? fw.serves.join(' ') + '|' + fw.postage : '') === (b.freight ? b.freight.serves.join(' ') + '|' + b.freight.postage : ''), fs(fw), fs(b.freight));
    if (P.duty || b.duty) add(A.gd.T.dutyT, (P.duty || null) === (b.duty || null), A.gd.T.duty[P.duty], A.gd.T.duty[b.duty]);
    if (P.dutyNote || b.dutyNote) add(A.gd.T.dn.t, (P.dutyNote || null) === (b.dutyNote || null), P.dutyNote, b.dutyNote);
    const ps = P.source || null, bs = b.source || null;
    if (ps || bs || (P.proofs || []).length || (b.proofs || []).length) {
      if (ps || bs) add(S.src.link, !!ps && !!bs && ps.url === bs.url && ps.platform === bs.platform, ps && ps.url, bs && bs.url);
      const pm = (ps && ps.more) || [], bm = (bs && bs.more) || [];
      const lk = l => l.map(m => m.platform + ' ' + m.url).join('\n');
      if (pm.length || bm.length) add(S.ag.moreLinksK, lk(pm) === lk(bm), pm.map(m => m.url).join(' '), bm.map(m => m.url).join(' '));
      if ((ps && ps.price) || (bs && bs.price)) add(S.src.price, !!ps && !!bs && (ps.price || null) === (bs.price || null), ps && ps.price, bs && bs.price);
      add(S.src.proofsK, JSON.stringify(P.proofs || []) === JSON.stringify(b.proofs || []), (P.proofs || []).map(k => S.src.proof[k]).join(S.sep), (b.proofs || []).map(k => S.src.proof[k]).join(S.sep));
    }
    if (P.quote || b.quote) add(P.source ? S.ag.reqT : S.of.ref, (P.quote || null) === (b.quote || null), P.quote, b.quote);
    const pS = P.ship || null, bS = b.ship || null;
    if (pS || bS) {
      const G2 = S.ag, f = x => x ? [A.ccName(x.to), G2.stageShort[x.stage], x.freight ? `${G2.freightK} ${x.freight}` : null, x.weight ? G2.kg(x.weight) : null, x.dutyPaid ? G2.dutyPaid : null, x.dutyNote || null, x.rate ? A.bu.rateLine(x.rate) + S.sep + x.rate.until : null, x.storage ? A.bu.T.storeV(x.storage) : null].filter(Boolean).join(S.sep) : '';
      const r_ = r => r ? [r.channel, r.first, r.firstPrice, r.step, r.stepPrice, r.volume || '', r.until].join(' ') : '';
      const key = x => x ? [x.to, x.stage, x.freight || '', x.weight || '', !!x.dutyPaid, x.dutyNote || '', r_(x.rate), x.storage || '', x.parcel || ''].join('|') : '';
      add(G2.destK, key(pS) === key(bS), f(pS), f(bS));
    }
    if (P.phases) add(W.stages, !!d.series && d.series.stages === P.phases.length, P.phases.length, d.series ? d.series.stages : 1);
    return rows;
  }
  /* 一份商品包的进度面板。每条发布网络（分期商品再按期）一栏，四步：发布、核对、审核、上架 */
  function pubWatch(rec, onGone) {
    const P = rec.product, stages = P.phases ? P.phases.length : 1, diffs = new Map(), listed = new Set();
    const host = el('section', { class: 'pubwatch', 'aria-live': 'polite' });
    let posts = null;
    const key = p => p.chain + ':' + p.termsHash;
    const line = (state, text, ...extra) => el('li', { class: 'pwl ' + state }, el('i', { 'aria-hidden': 'true' }), el('span', {}, text), ...extra);
    const reason = r => (r.codes || []).map(A.codeText).join('；') + (r.note ? (r.codes && r.codes.length ? S.sep : '') + r.note : '');
    /* 审核通过且沉到已确定的块之后，目录还要几秒才写出这件商品：读到它的数据文件才算上架 */
    async function seeListed(p) {
      try { const r = await fetch(ROOT + 'data/items/' + p.item + '.json', { method: 'HEAD', cache: 'no-store' }); if (r.ok) listed.add(key(p)); } catch (e) { }
    }
    /* 隐私报价：导入后改动过的，哈希与原件对不上，链上那一条认不出是哪条报价。从自己卖家地址发出、又不属于任何原件的，就是它 */
    let stray = false;
    async function seeStray() {
      try {
        const keys = ((A.session.account || {}).sellers || []), l = (await Promise.all(keys.map(k => A.api('GET', `/seller/${k}/listings`)))).flat().filter(p => p.hidden && p.onSale && Date.parse(p.postedAt) > rec.at - 60000 && !rec.sums.includes(p.goodsSha));
        const held = l.length ? await A.pv.originals(l.map(p => p.goodsSha)) : new Map(), now = l.some(p => !held.has(p.goodsSha)); if (now !== stray) { stray = now; draw(); }
      } catch (e) { }
    }
    function slot(c, s) {
      const total = !P.phases && P.parts ? P.parts.length : 1;
      const mine = (posts || []).filter(x => x.chain === c && (x.detail.series ? x.detail.series.stage : 1) === s).sort((x, y) => y.block - x.block);
      if (total > 1) return manySlot(c, mine, total);
      const head = el('h4', {}, netName(c), stages > 1 ? el('small', {}, S.phaseN(s)) : null), p = mine[0];
      if (!p) return el('div', { class: 'pwslot' }, head, el('ul', {}, line('run', W.waitPost), line('wait', W.check), rec.conv ? null : line('wait', W.review), line('wait', W.list)));
      const rows = diffs.get(key(p)) || [], bad = rows.filter(r => r.ok === false), invalid = p.review.result === 'invalid', res = p.review.result;
      const tx = el('a', { class: 'mini', href: scan('tx', p.tx, c), target: '_blank', rel: 'noopener', title: S.open, 'aria-label': S.open, html: ICON.ext });
      const checked = invalid ? line('bad', `${S.rv.invalid}${S.sep}${reason(p.review)}`)
        : bad.length ? line('bad', W.bad(bad.length), el('ul', { class: 'pwdiff' }, bad.map(r => el('li', {}, el('b', {}, r.label), el('span', {}, `${W.want} ${clip(r.want)}`), el('span', {}, `${W.got} ${clip(r.got)}`)))))
        : line('ok', W.good(rows.filter(r => r.ok).length));
      const review = rec.conv && (invalid || res === 'quote') ? null : invalid ? line('wait', W.review) : res === 'quote' ? line('ok', S.rv.quote) : res === 'pass' ? line('ok', S.rv.pass) : res === 'reject' ? line('bad', `${S.rv.reject}${reason(p.review) ? S.sep + reason(p.review) : ''}`) : line('run', S.rv.pending);
      const isOn = res === 'pass' && p.onSale;
      /* 各期都过审、都在售，目录才写出这件商品 */
      const allOn = stages === 1 || Array.from({ length: stages }, (_, k) => (posts || []).some(x => x.chain === c && (x.detail.series ? x.detail.series.stage : 1) === k + 1 && x.review.result === 'pass' && x.onSale)).every(Boolean);
      const list = invalid || res === 'reject' ? line('wait', W.list)
        : !p.onSale ? line('bad', S.offSale)
        : res === 'quote' && p.unlinked ? line('bad', A.pv.T.unlinked, el('a', { class: 'linkbtn', href: 'seller-items.html?k=' + p.seller }, A.pv.T.link))
        : res === 'quote' && p.hidden && bad.length ? null
        : res === 'quote' ? line('ok', S.ag.quoteReady, rec.conv ? el('a', { class: 'linkbtn', href: 'seller-messages.html#c=' + rec.conv }, S.ag.backConv) : null)
        : isOn && listed.has(key(p)) ? line('ok', W.listed, el('a', { class: 'linkbtn', href: 'item.html?id=' + p.item }, W.view))
        : isOn && allOn ? line('run', p.settling ? W.listSoon : W.listing)
        : line('wait', W.list);
      return el('div', { class: 'pwslot' }, head, el('ul', {}, line('ok', p.settling ? W.postedSettling : W.posted, tx), checked, review, list));
    }
    /* 一件商品要发几条的：一条链一栏，数到了几条，有一条不对就写出是哪一条 */
    function manySlot(c, mine, total) {
      const by = new Map(); mine.forEach(x => { const id = x.detail.block && x.detail.block.part && x.detail.block.part.id; if (id && !by.has(id)) by.set(id, x); });
      const l = P.parts.map(x => by.get(x.id)).filter(Boolean), n = l.length, head = el('h4', {}, netName(c), el('small', {}, `${n}/${total}`));
      const bads = l.flatMap(x => x.review.result === 'invalid' ? [{ label: x.title, want: '', got: `${S.rv.invalid}${S.sep}${reason(x.review)}` }] : (diffs.get(key(x)) || []).filter(r => r.ok === false).map(r => ({ label: `${x.title} · ${r.label}`, want: r.want, got: r.got })));
      const res = k => l.filter(x => x.review.result === k).length, off = l.find(x => x.review.result === 'reject'), full = n === total;
      return el('div', { class: 'pwslot' }, head, el('ul', {},
        line(full ? 'ok' : 'run', full ? W.posted : S.gsl.posting(n, total)),
        !n ? line('wait', W.check) : bads.length ? line('bad', W.bad(bads.length), el('ul', { class: 'pwdiff' }, bads.slice(0, 8).map(r => el('li', {}, el('b', {}, r.label), r.want ? el('span', {}, `${W.want} ${clip(r.want)}`) : null, el('span', {}, `${W.got} ${clip(r.got)}`))))) : line('ok', S.gsl.allMatch(n)),
        !n ? line('wait', W.review) : off ? line('bad', `${S.rv.reject}${reason(off.review) ? S.sep + reason(off.review) : ''}`) : res('pass') === n ? line('ok', S.rv.pass) : line('run', S.rv.pending),
        n && l.every(x => x.review.result === 'pass' && x.onSale && listed.has(key(x))) ? line(full ? 'ok' : 'run', full ? W.listed : W.listing, el('a', { class: 'linkbtn', href: 'item.html?id=' + l[0].item }, W.view)) : n && l.some(x => !x.onSale && !['invalid', 'reject'].includes(x.review.result)) ? line('bad', S.offSale) : n && res('pass') === n ? line('run', W.listing) : line('wait', W.list)));
    }
    function draw() {
      const slots = P.chains.flatMap(c => Array.from({ length: stages }, (_, k) => [c, k + 1]));
      host.replaceChildren(...[
        el('header', {}, el('div', {}, el('b', {}, P.name), el('small', {}, `${W.every}${S.sep}${W.item} ${rec.item}`)),
          el('button', { type: 'button', class: 'linkbtn', onclick: () => { w.stop(); pubDrop(rec.item); host.remove(); if (onGone) onGone(); } }, W.dismiss)),
        A.CAT && A.CAT.sample ? el('p', { class: 'hint' }, W.sample) : null, stray ? el('p', { class: 'hint warn', role: 'alert' }, A.pv.T.sell.changed) : null,
        el('div', { class: 'pwslots' }, slots.map(([c, s]) => slot(c, s)))].filter(Boolean));
    }
    const w = A.watch(() => `/postings?account=${rec.account}&item=${rec.item}`, async j => {
      const old = p => (rec.old || []).includes(key(p)); posts = (j.postings || []).filter(p => !old(p));
      /* 改价只动了几份的：没动的几份仍是原来那条，与商品包一致就算数。续期要每一条都重发，不算 */
      if (rec.kept) for (const p of (j.postings || []).filter(p => old(p) && p.onSale && p.review.result === 'pass')) { if (!diffs.has(key(p))) diffs.set(key(p), await pubDiff(rec, p)); if (!diffs.get(key(p)).some(r => r.ok === false)) posts.push(p); }
      for (const p of posts) {
        if (!diffs.has(key(p))) diffs.set(key(p), await pubDiff(rec, p));
        if (p.review.result === 'pass' && p.onSale && !p.settling && !listed.has(key(p))) await seeListed(p);
      }
      draw();
    }, 1000, true);
    /* 审核通过后服务器的答复不再变，目录写出要再等几秒：这里隔几秒自己再看一眼 */
    const again = setInterval(async () => {
      if (!host.isConnected) { clearInterval(again); w.stop(); return; }
      if (rec.sums && !(posts || []).length && !document.hidden) await seeStray();
      const due = (posts || []).filter(p => p.review.result === 'pass' && p.onSale && !p.settling && !listed.has(key(p)));
      if (!due.length || document.hidden) return;
      for (const p of due) await seeListed(p);
      draw();
    }, 3000);
    draw(); w.now();
    return host;
  }

  /* ---------- 卖家区：账号绑定 Eravon 卖家地址，按地址读链上的上架记录与订单。「商品」页看各版的审核状态，「订单」页看店铺的订单 ---------- */
  function sellerLogin(box, title) {
    box.replaceChildren(el('div', { class: 'pagehead' }, el('h1', {}, title)), emptyState(S.needLoginSeller, null, el('button', { type: 'button', class: 'btn primary', onclick: () => A.openLogin() }, S.login)));
  }
  /* 店铺 = 卖家地址在链上的商品里写了账号 + 账号在这里绑定了卖家地址。绑定就是开店的那一步；链上那一半由上架页生成的标记块写好 */
  /* 用一把正在替别家店卖货的地址登录进来的：多半是换钥之后没先绑定，进了一个新账号 */
  function wrongDoor(acct) {
    const s = A.ownAddrs(acct).map(a => A.CAT._sellers.get(a)).find(s => s && s.account && s.account !== acct.address); if (!s) return null;
    return el('div', { class: 'bindrow', id: 'wrongdoor' }, el('div', {}, el('small', {}, S.otherShop(shopOf(s).nickname))), el('button', { type: 'button', class: 'linkbtn', onclick: async () => { await A.logout(); location.reload(); } }, S.logout));
  }
  function bindForm(onBound, opts = {}) {
    const inp = el('input', { class: 'inp mono', placeholder: S.sellerPh, spellcheck: 'false', autocomplete: 'off', 'aria-label': S.sellerAddr });
    if (opts.value) inp.value = opts.value;
    /* 用 Eravon 卖家身份登录的，地址已经知道 */
    const es = store.get('eseller', null), acc = A.session.account;
    if (!opts.value && es && acc && es.account === acc.address && !(acc.sellers || []).includes(es.address)) inp.value = es.address;
    const bad = errBox(S.addrErr);
    const go = el('button', { type: 'button', class: 'btn primary', onclick: async () => {
      const v = inp.value.trim().toLowerCase(); bad.classList.remove('on');
      if (!isAddr(v)) { bad.textContent = S.addrErr; bad.classList.add('on'); return; }
      go.disabled = true;
      try { const a = await A.api('PUT', '/me/sellers/' + v); A.session.account = a; A.paintAccount(); toast(S.bindDone); onBound(v, a); }
      catch (e) { go.disabled = false; bad.textContent = e.code === 'E_FORM' ? S.keysMax : e.code === 'E_RATE' ? S.rate : S.netErr; bad.classList.add('on'); }
    } }, S.bindBtn);
    inp.addEventListener('keydown', e => { if (e.key === 'Enter') go.click(); });
    if (opts.title === false && !A.isMobile) setTimeout(() => inp.focus());
    return el('div', { class: 'bindform' + (opts.card ? ' card-l' : '') },
      opts.title === false ? null : el('h2', {}, S.bindT),
      el('div', { class: 'rowin' }, inp, go), bad, el('p', { class: 'hint' }, S.bindHint));
  }
  /* 这把地址的店铺是否已生效：看链上商品写的账号 */
  function bindState(named, me) {
    if (named.includes(me)) return { cls: 'ok', text: S.stLive };
    const other = named.find(a => a !== me);
    return other ? { cls: 'warm', text: S.stOther(short(other)), hint: S.otherHint } : { cls: '', text: S.stWait };
  }
  /* 改库存：本站与 Eravon 各记各的数，所以这一步要卖家在 Eravon 里也改成同一个数、勾了确认才提交 */
  function stockSheet(it, done) {
    const K = S.stk, opts = it.options && it.options.length ? [...new Map(it.parts.map(p => [p.option, p])).values()] : null;
    const rows = (opts || [null]).map(p => { const cur = p ? A.optionLeft(it, p.option) : A.stockLeft(it), key = p ? it.id + '#' + p.option : it.id; return { p, key, cur, name: p ? p.picks.map((n, i) => it.options[i].values[n - 1]).join(' / ') : null, inp: el('input', { class: 'inp', id: 'st-left' + (p ? '-' + p.option : ''), type: 'number', min: 0, max: 100000, step: 1, placeholder: K.leftPh, 'aria-label': p ? K.leftL : null, value: cur == null ? '' : cur }) }; });
    const okBox = el('input', { type: 'checkbox', id: 'st-ok' });
    const err = errBox(), fail_ = m => { err.textContent = m; err.classList.add('on'); };
    const send = async list => {
      go.disabled = true; err.classList.remove('on');
      try {
        const st = Object.assign({}, A.STOCK);
        for (const [r, left] of list) { const x = await A.api('PUT', '/me/stock', Object.assign({ item: it.id, left }, r.p ? { option: r.p.option } : {})); if (left == null) delete st[r.key]; else st[r.key] = { left: x.left, opened: x.opened, at: x.at }; }
        A.STOCK = st; sh.close(); toast(K.saved); done();
      } catch (e) { go.disabled = false; fail_(e.code === 'E_FORBIDDEN' ? K.eDeny : e.code === 'E_RATE' ? S.rate : S.netErr); }
    };
    const go = el('button', { type: 'button', class: 'btn primary', id: 'st-save', onclick: () => {
      const list = rows.map(r => [r, r.inp.value.trim()]).filter(([r, v]) => !(r.p && v === (r.cur == null ? '' : String(r.cur))));
      if (list.some(([, v]) => v === '' || !Number.isInteger(+v) || +v < 0 || +v > 100000)) return fail_(K.eNum);
      if (!okBox.checked) return fail_(K.eOk);
      if (!list.length) return sh.close();
      send(list.map(([r, v]) => [r, +v]));
    } }, K.save);
    const had = rows.filter(r => A.STOCK[r.key]);
    const sh = sheetOf(K.edit, el('div', { class: 'form' },
      el('b', {}, L(it, 'title')),
      ...(opts ? [el('div', { class: 'stkrows' }, rows.map(r => el('label', {}, el('span', {}, r.name), r.inp)))] : [el('label', { for: 'st-left' }, K.leftL), rows[0].inp]),
      el('div', { class: 'stkstep' }, el('p', {}, K.step1), isIOS ? null : el('a', { class: 'btn sm', href: 'eravon://' }, K.openE)),
      el('label', { class: 'netck' }, okBox, K.ok),
      el('p', { class: 'hint' }, K.hint), err,
      had.length ? el('button', { type: 'button', class: 'linkbtn', id: 'st-clear', onclick: () => send(had.map(r => [r, null])) }, K.clear) : null), go);
  }
  async function pageSeller() {
    const box = $('#seller'), view = PAGE === 'sorders' ? 'orders' : 'items', title = view === 'orders' ? S.sOrdersT : S.gsl.mine;
    try { await A.loadCatalog(); } catch (e) { return fail(box); }
    const acct = await A.me();
    if (!acct) return sellerLogin(box, title);
    const mine = () => (A.session.account && A.session.account.sellers) || [];
    /* 待开案的在上面自成一块，分栏从待交付起 */
    const SK = KS.slice(1); let tab = tabNow(SK);
    /* 解除了绑定、名下还有未了结订单的地址：订单页照样列出，开案、交付的期限不会从眼前消失 */
    let left = [];
    const former = async () => { if (view === 'orders' && !A.CAT.sample) try { left = (await A.api('GET', '/me/former')).former.map(x => x.address).filter(k => !mine().includes(k)); } catch (e) { } };
    await former();
    const all = () => mine().concat(left), pickOf = k => all().includes(k) ? k : null;
    /* 订单页默认看全部地址：换过钥的，新旧地址上的单一起列，哪张都不会因为停在另一个地址而看不见。商品页一次看一个 */
    const EVERY = '*', home = () => view === 'orders' && all().length > 1 ? EVERY : pickOf(store.get('sellerKey', '')) || all()[0] || '', keysNow = () => addr === EVERY ? all() : isAddr(addr) ? [addr] : [];
    let addr = pickOf((qs.get('k') || '').toLowerCase()) || home(), listings = null, orders = null, err = false;
    /* 从报价来的，带着还没绑定的那个地址：直接填好，只差点「绑定」 */
    const asked = (qs.get('k') || '').toLowerCase(), due = isAddr(asked) && !all().includes(asked) ? asked : '';
    let adding = !!due;
    const reason = r => (r.codes || []).map(A.codeText).join('；') + (r.note ? (r.codes && r.codes.length ? ' · ' : '') + r.note : '');
    async function load() {
      listings = orders = null; err = false; draw();
      if (!keysNow().length) return;
      try { [listings, orders] = await Promise.all([addr === EVERY ? [] : A.api('GET', `/seller/${addr}/listings`), A.api('GET', '/orders?seller=' + keysNow().join(','))]); await A.pv.fill(orders.orders); } catch (e) { err = true; }
      draw();
    }
    const pick = k => { addr = k; adding = false; if (k !== EVERY) store.set('sellerKey', k); history.replaceState(null, '', k === EVERY ? location.pathname : '?k=' + k); load(); };
    /* 发布中的包：面板只建一次，每次重画把同一组节点放回去，轮询不断 */
    const pubHost = el('div', { class: 'pubs' });
    if (view === 'items') pubList().filter(r => r.account === acct.address).forEach(r => pubHost.append(pubWatch(r, () => draw())));
    /* 已付款、待开案的单：卖家的 Eravon 凭回执认出它们、开案 */
    let rcs = [], rcsRead = !!A.CAT.sample;
    function toOpen() {
      if (!rcs.length) return null;
      const now = Date.now(), keys = [...new Set(rcs.map(r => r.seller))], many = all().length > 1 || keys.length > 1;
      /* 「在 Eravon 中开案」：回执原样放进链接，不做百分号编码；一条至多 4 单，免得系统截断过长的链接。几单合成一段的只合同一个地址的 */
      const link = r => 'eravon://receipt?r=' + r, can = A.CONF.eravonOpen && !A.isMobile, cut = (l, n) => { const out = []; for (let i = 0; i < l.length; i += n) out.push(l.slice(i, i + n)); return out; };
      const allKeys = l => l.length < 2 ? null : [cut(l, 10).map(p => el('button', { type: 'button', class: 'btn sm' + (can ? '' : ' primary'), 'data-all': '', onclick: e => copyText(joinReceipts(p.map(r => r.receipt)), e.currentTarget) }, RC.all(p.length))),
        can ? cut(l, 4).map(p => el('a', { class: 'btn sm primary', 'data-openall': '', href: link(joinReceipts(p.map(r => r.receipt))) }, RC.openAll(p.length))) : null];
      const rows = l => el('div', { class: 'box sorders' }, l.map(r => el('div', { class: 'lrow', 'data-rc': r.order },
        el('div', { class: 'lt' }, el('b', {}, r.title || short(r.order)), el('span', { class: 'faint' }, [netName(r.chain), r.price ? `${num(r.price)} USDC` : null, `${RC.left} · ${leftOf(r.openBy, now)}`].filter(Boolean).join(' · ')), r.amount && A.depositFor(r.chain, r.amount, r.fund) === false ? el('span', { class: 'warn', 'data-low': '' }, RC.low(A.numUp(Number(A.depositNeed(r.amount)) / 1e6))) : null),
        el('div', { class: 'lr' }, el('button', { type: 'button', class: 'btn sm' + (l.length > 1 || can ? '' : ' primary'), onclick: e => copyText(r.receipt, e.currentTarget) }, RC.copy),
          can ? el('a', { class: 'btn sm' + (l.length > 1 ? '' : ' primary'), 'data-open': r.order, href: link(r.receipt) }, RC.open) : null,
          el('a', { class: 'mini', href: scan('address', r.order, r.chain), target: '_blank', rel: 'noopener', title: S.open, 'aria-label': S.open, html: ICON.ext })))));
      const groups = keys.map(k => rcs.filter(r => r.seller === k));
      return el('section', { class: 'sec', id: 'toopen' }, el('div', { class: 'sechead' }, el('h2', {}, RC.t), el('span', { class: 'lr' }, many ? null : allKeys(rcs),
        Object.assign(A.aiKey(() => A.sendAI('receipts', {})), { id: 'rc-pk' }))),
        el('p', { class: 'hint' }, can ? RC.hintOpen : RC.hint),
        groups.map(l => many ? el('div', { class: 'rcgroup', 'data-key': l[0].seller }, el('div', { class: 'sechead' }, el('span', { class: 'mono faint' }, short(l[0].seller)), el('span', { class: 'lr' }, allKeys(l))), rows(l)) : rows(l)));
    }
    const pubs = () => pubHost.children.length ? el('section', { class: 'sec' }, el('h2', {}, W.title), pubHost) : null;
    async function unbind() {
      try { A.session.account = await A.api('DELETE', '/me/sellers/' + addr); A.paintAccount(); toast(S.unbindDone); await former(); addr = pickOf(addr) || home(); if (isAddr(addr)) store.set('sellerKey', addr); history.replaceState(null, '', location.pathname); load(); }
      catch (e) { toast(S.netErr); }
    }
    function stateRow() {
      if (!listings || addr === EVERY) return null;
      if (left.includes(addr)) return el('div', { class: 'bindrow', id: 'leftkey' }, el('div', {}, el('span', { class: 'tag' }, S.oldKeyT), el('small', {}, S.oldKeyS)));
      /* 店铺资料认的是目录里这家店最新一版商品写的账号；还没上目录的，看上架记录 */
      const s_ = A.CAT._sellers.get(addr), named = s_ && s_.account ? [s_.account] : [...new Set(listings.map(l => l.account).filter(Boolean))];
      const st = bindState(named, A.session.account.address);
      return el('div', { class: 'bindrow' }, el('div', {}, el('span', { class: 'tag ' + st.cls }, st.text), st.hint ? el('small', {}, st.hint) : null),
        addr === A.session.account.address ? null : el('button', { type: 'button', class: 'linkbtn', onclick: unbind }, S.unbind));
    }
    /* 一件商品一行：在售的读目录，其余的读上架记录。哪一步卡住就写哪一步，下面是能做的事 */
    function goodsList() {
      const K = S.stk, G = S.gsl, DAY = 86400e3, now = Date.now(), by = new Map();
      listings.filter(l => !l.quote).forEach(l => { const k = l.item || l.termsHash; if (!by.has(k)) by.set(k, []); by.get(k).push(l); });
      const rows = [...by.entries()].map(([id, ls]) => {
        const it = A.CAT.items.find(i => i.id === id), live = ls.filter(l => l.onSale), newest = ls[0], ends = live.map(l => Date.parse(l.expiry)).filter(Boolean), end = ends.length ? Math.min(...ends) : null;
        const res = newest.review.result, out = it && A.soldOut(it);
        const state = res === 'invalid' || res === 'reject' ? { cls: 'warm', t: S.rv[res], why: reason(newest.review) } : it && it.soldOut ? { cls: 'warm', t: K.out, why: K.taken } : !live.length ? { cls: '', t: Date.parse(newest.expiry) < now ? G.expired : S.offSale } : res === 'pending' ? { cls: '', t: S.rv.pending } : out ? { cls: 'warm', t: K.out } : { cls: 'ok', t: S.onSale };
        return { id, it, ls, newest, end, state, soon: end && end - now < 7 * DAY, dead: !live.length && Date.parse(newest.expiry) < now, chains: [...new Set((live.length ? live : [newest]).map(l => l.chain))] };
      }).sort((a, b) => b.newest.postedAt.localeCompare(a.newest.postedAt));
      return el('section', { class: 'sec first', id: 'stock' }, rows.length ? el('div', { class: 'goodsl' }, rows.map(r => {
        const left = r.it ? A.stockLeft(r.it) : null, img = r.it && r.it.images[0] ? r.it.images[0].sha256 : r.newest.image, own = /^[0-9a-f]{16}-/.test(r.id) && r.newest.review.result !== 'invalid';
        return el('article', { class: 'goodsr', 'data-goods': r.id },
          el('span', { class: 'gimg' }, img ? el('img', { src: imgSha(img, 480), alt: '', loading: 'lazy' }) : icon('box', 22)),
          el('div', { class: 'gmain' }, el('div', { class: 'gtop' }, r.it ? el('a', { href: 'item.html?id=' + r.id }, el('b', {}, L(r.it, 'title'))) : el('b', {}, r.newest.itemTitle || r.newest.title || short(r.newest.termsHash)), el('span', { class: 'tag ' + r.state.cls }, r.newest.settling ? S.settling : r.state.t)),
            el('div', { class: 'gmeta' }, [r.it ? `${num(r.it.price)}${r.it.priceTo && r.it.priceTo !== r.it.price ? '–' + num(r.it.priceTo) : ''} USDC` : r.newest.price ? `${num(r.newest.price)} USDC` : null, r.it && !r.it.soldOut ? (left == null ? K.unl : K.left(left)) : null, r.chains.map(netName).join(S.comma), r.end ? G.until(A.fmtDate(new Date(r.end).toISOString())) : null].filter(Boolean).join(S.sep)),
            r.state.why ? el('p', { class: 'gwhy' }, r.state.why) : null, r.soon ? el('p', { class: 'gwhy' }, G.soon(leftDur((r.end - now) / 1000))) : null,
            own ? el('div', { class: 'gacts' }, el('a', { class: 'btn sm' + (r.soon || r.dead ? ' primary' : ''), href: 'sell.html?' + (r.soon || r.dead ? 'renew=' : 'edit=') + r.id }, r.soon || r.dead ? G.renew : G.edit), el('a', { class: 'btn sm', href: 'sell.html?copy=' + r.id }, G.copy),
              r.it ? el('button', { type: 'button', class: 'btn sm', 'data-stock': r.id, onclick: () => stockSheet(r.it, draw) }, K.edit) : null, r.it && r.it.delivery === 'digital' ? el('button', { type: 'button', class: 'btn sm', 'data-auto': r.id, title: S.toai.k, onclick: () => A.sendAI('autodeliver', { title: L(r.it, 'title'), item: r.it.item }) }, S.autoK) : null) : null)); }))
        : el('div', { class: 'empty-s' }, S.noListings));
    }
    function draw() {
      const keys = all();
      if (!keys.length) {
        return box.replaceChildren(el('div', { class: 'pagehead' }, el('h1', {}, title)), el('div', {}, wrongDoor(A.session.account), bindForm(k => pick(k), { card: true, value: due }), pubs()));
      }
      const now = orders ? Date.parse(orders.now) : Date.now();
      box.replaceChildren(
        view === 'items' ? el('a', { class: 'acctup wback', href: 'seller-shop.html' }, icon('left', 16), S.acctMenu) : '',
        el('div', { class: 'pagehead flat' }, el('h1', {}, title), view === 'items' ? el('a', { class: 'btn primary sm', href: 'sell.html' }, icon('plus', 15), S.sellItem) : null), view === 'orders' ? A.bu.tabs('orders') : null,
        el('div', {},
          el('div', { class: 'addrbar' },
            el('div', { class: 'addrs' }, el('span', { class: 'faint lb' }, S.myKeys), view === 'orders' && keys.length > 1 ? el('button', { type: 'button', class: 'addr' + (addr === EVERY ? ' on' : ''), 'data-every': '', onclick: () => pick(EVERY) }, S.all) : null, keys.map(k => el('button', { type: 'button', class: 'addr' + (k === addr ? ' on' : ''), onclick: () => pick(k) }, el('span', { class: 'mono' }, short(k)))),
              adding ? null : el('button', { type: 'button', class: 'linkbtn', onclick: () => { adding = true; draw(); } }, S.addKey)),
            adding ? bindForm(k => pick(k), { title: false, value: due }) : null),
          err ? emptyState(S.netErr, null, el('button', { type: 'button', class: 'btn', onclick: load }, S.retry)) : null,
          stateRow(),
          pubs(),
          view === 'items' && listings ? goodsList() : null,
          view === 'orders' ? toOpen() : null,
          view === 'orders' && !orders && !err ? el('div', { class: 'empty-s' }, S.readingList) : null,
          view === 'orders' && orders ? (orders.orders.length ? [orderTabs(orders.orders, SK, tab, k => { tab = k; draw(); }), !inTab(orders.orders, tab).length ? el('div', { class: 'empty-s' }, tab === 'all' ? S.noLive : S.noSOrders) : el('div', { class: 'box sorders' }, inTab(orders.orders, tab).map(o => ({ o, b: bd && bd.orders.find(x => x.chain === o.chain && x.order === o.order) })).map(({ o, b }) => el('div', { class: 'lrow' + (b ? ' withtrack' : '') },
              el('div', { class: 'lt' }, el('b', {}, L(o, 'title') || short(o.order)), el('span', { class: 'faint' }, [netName(o.chain), `${num(o.price)} USDC`, o.status === 'closed' ? null : (o.deliverBy ? `${S.dl.deliverBy} · ${leftOf(o.deliverBy, now)}` : o.confirmBy ? `${S.dl.confirmBy} · ${leftOf(o.confirmBy, now)}` : null), addr === EVERY ? short(o.seller) : null].filter(Boolean).join(' · '))),
              el('div', { class: 'lr' }, o.settling ? el('span', { class: 'tag settling' }, S.settling) : null, el('span', { class: 'ost st-' + o.status }, statusLine(o)),
                b && b.kind !== 'digital' && o.status !== 'closed' ? el('button', { type: 'button', class: 'btn sm primary', 'data-upd': o.order, onclick: () => A.bu.openUpdate(b, bd, () => bw.now()) }, A.bu.T.upd) : null,
                A.aiKey(() => orderAI(o, { opened: (A.needsAddr(A.itemOf(o.item), o.quote) ? ['saddr'] : []).concat(['claim', 'refund', 'show']), delivered: ['settle', 'refund', 'show'], disputed: ['settle', 'show'] }[o.status] || ['show'], 'sorder')),
                el('a', { class: 'mini', href: scan('address', o.order, o.chain), target: '_blank', rel: 'noopener', title: S.open, 'aria-label': S.open, html: ICON.ext })),
              b ? (b.kind === 'own' || b.kind === 'digital' ? (o.stages > 1 ? null : A.bu.ownTrack(o, b.kind === 'digital', b)) : A.bu.track(b, bd)) : null, A.rt.suitBox(o, b), A.rt.panel(o, b, true, () => bw.now()))))]
            : rcs.length ? null : rcsRead ? el('div', { class: 'empty-s' }, S.noSOrders) : el('div', { class: 'empty-s' }, S.readingList)) : null));
    }
    let bd = null, bw = null;
    draw(); if (addr) load();
    if (view === 'orders' && !A.CAT.sample) { A.watch(() => '/me/receipts', d => { rcs = d.receipts; rcsRead = true; draw(); }, 4000, true).now(); setInterval(async () => { if (document.hidden || !rcs.some(r => r.amount && A.depositFor(r.chain, r.amount, r.fund) !== true)) return; await A.freshState(); draw(); }, 8000); }
    if (view === 'orders') { bw = A.bu.buying(d => { const same = bd && JSON.stringify(bd.orders) === JSON.stringify(d.orders); bd = d; if (!same) draw(); }); bw.now(); }
    /* 上架记录自动跟上：新发布的、刚撤下的自己出现 */
    if (view === 'items') setInterval(async () => {
      if (document.hidden || !isAddr(addr) || !listings || adding) return;
      const at = addr;
      try { const l = await A.api('GET', `/seller/${at}/listings`); if (at === addr && JSON.stringify(l) !== JSON.stringify(listings)) { listings = l; draw(); } } catch (e) { }
    }, 3000);
    /* 订单自动跟上：正在输入地址时不重画 */
    A.watch(() => keysNow().length && listings ? '/orders?seller=' + keysNow().join(',') : null, async d => { await A.pv.fill(d.orders); orders = d; if (view === 'orders' && (!box.contains(document.activeElement) || document.activeElement.tagName !== 'INPUT')) draw(); }, 2000);
  }

  /* ---------- 卖家区「代购」：声明自己接哪些平台、怎么加价、交付哪些凭证；审核通过后进代购名单 ---------- */
  async function pageSellerAgent() {
    const box = $('#sagent'), G = S.ag, U = A.bu.T;
    try { await A.loadCatalog(); } catch (e) { return fail(box); }
    let acct = await A.me();
    if (!acct) return sellerLogin(box, G.sT);
    const took = a => { acct = a; A.session.account = a; A.paintAccount(); };
    const PROOFS = ['waybill', 'invoice', 'serial', 'record'];
    /* 收到的请求：代购请求的会话，新的在前。点「报价」带着这条请求去上架页 */
    const reqs = el('section', { class: 'sec first' });
    async function loadReqs() {
      let list = [];
      try { list = (await A.api('GET', '/requests')).filter(r => r.role === 'seller'); } catch (e) { return; }
      const quoteFor = r => A.bu.startQuote(Object.assign({ conv: r.conversation }, r.request, { ref: r.ref }));
      const words = r => A.bu.reqLinks(r.request).map(A.bu.itemTitle).join('；');
      reqs.replaceChildren(el('h2', {}, G.reqsT), list.length ? el('div', { class: 'box' }, list.map(r => el('div', { class: 'lrow rq' },
        el('div', { class: 'lt' }, el('b', {}, r.peer.nickname || short(r.peer.address)), el('span', { class: 'clamp' }, words(r)), el('span', { class: 'faint' }, [fmtTime(r.at), r.request && r.request.country !== 'CN' ? A.ccName(r.request.country) : null, r.declined ? U.declinedTag : r.quotes ? U.quotedN(r.quotes) : U.toQuote].filter(Boolean).join(S.sep))),
        el('div', { class: 'lr flat' },
          el('a', { class: 'btn sm', href: 'seller-messages.html#c=' + r.conversation }, G.view),
          r.declined || r.quotes ? null : el('button', { type: 'button', class: 'btn sm', 'data-decline': r.ref, onclick: () => A.bu.openDecline(r.ref, loadReqs) }, U.declineBtn),
          r.declined ? null : el('button', { type: 'button', class: 'btn sm' + (r.quotes ? '' : ' primary'), 'data-quote': r.ref, onclick: () => quoteFor(r) }, G.quote)))))
        : el('div', { class: 'empty-s' }, G.noReqs));
    }
    loadReqs(); setInterval(() => { if (!document.hidden) loadReqs(); }, 8000);
    const ntSlot = el('div'); notifyBar().then(b => ntSlot.append(b));
    function draw() {
      const d = acct.agent, has = k => d ? d.platforms.includes(k) : false;
      const plats = el('div', { class: 'netcks' }, A.CAT.platforms.map(p => el('label', { class: 'netck' }, el('input', { type: 'checkbox', value: p.id, checked: has(p.id) }), A.platName(p.id))));
      const fee = d && d.terms && d.terms.fee;
      const feeIn = el('input', { class: 'inp', id: 'ag-fee', inputmode: 'decimal', maxlength: 5, placeholder: '8', value: fee ? String(fee.bps / 100) : '' });
      const minIn = el('input', { class: 'inp', id: 'ag-min', inputmode: 'decimal', maxlength: 9, placeholder: '20', value: fee && fee.min ? fee.min : '' });
      const rule = el('input', { class: 'inp', id: 'ag-rule', maxlength: 60, placeholder: G.rulePh, value: d ? d.rule : '' });
      const capIn = el('input', { class: 'inp', id: 'ag-cap', inputmode: 'numeric', maxlength: 7, placeholder: G.capPh, value: d && d.cap ? String(d.cap) : '' });
      const proofs = el('div', { class: 'netcks' }, PROOFS.map(k => el('label', { class: 'netck' }, el('input', { type: 'checkbox', value: k, checked: d ? d.proofs.includes(k) : k === 'waybill' }), S.src.proof[k])));
      /* 代购范围：国内、跨境，至少一样。勾了跨境才展开可寄往的地方、渠道、合作转运、合箱、免费仓储 */
      const sh = d && d.ship;
      const homeOn = el('input', { type: 'checkbox', id: 'ag-home', checked: d ? d.home !== false : true });
      const abroadOn = el('input', { type: 'checkbox', id: 'ag-abroad', checked: !!sh });
      const dest = A.pl.destField({ id: 'ag-dests', value: sh ? sh.to : [], title: G.destPick, notes: true }), dests = dest.el;
      /* 寄送范围的预览：选了哪些国家，哪些就亮起来；点地图也能加上或去掉 */
      const cover = A.map.worldMap({ value: () => new Set([...(homeOn.checked ? ['CN'] : []), ...dest.value]), onpick: c => { if (c !== 'CN' && A.pl.known.has(c)) dest.toggle(c); } });
      dests.addEventListener('change', cover.paint); homeOn.addEventListener('change', cover.paint);
      const chans = el('div', { class: 'netcks', id: 'ag-chans' }, ['post', 'express', 'line'].map(k => el('label', { class: 'netck' }, el('input', { type: 'checkbox', value: k, checked: sh ? sh.channels.includes(k) : k === 'express' }), G.ch[k])));
      const fwd = el('input', { class: 'inp', id: 'ag-fwd', maxlength: 40, placeholder: G.forwarderPh, value: sh ? sh.forwarder : '' });
      const merge = el('input', { type: 'checkbox', id: 'ag-merge', checked: sh ? sh.merge : true });
      const storage = el('input', { class: 'inp', id: 'ag-storage', type: 'number', min: 0, max: 365, step: 1, value: sh ? sh.storage : 30 });
      const abroadMore = el('div', { class: 'srcmore', hidden: !sh },
        el('div', { class: 'lab' }, el('b', {}, G.abroadL)), el('label', {}, G.destPick), dests, el('div', { class: 'covermap' }, cover.el, el('p', { class: 'hint' }, A.map.T.hint)), el('label', {}, G.channelsK), chans,
        el('label', { for: 'ag-fwd' }, G.forwarderK), fwd, el('label', { class: 'netck' }, merge, G.mergeL),
        el('label', { for: 'ag-storage' }, G.storageL), storage, el('p', { class: 'hint' }, G.abroadHint));
      abroadOn.addEventListener('change', () => { abroadMore.hidden = !abroadOn.checked; });
      const err = errBox();
      const fail_ = m => { err.textContent = m; err.classList.add('on'); };
      const save = el('button', { type: 'button', class: 'btn primary', onclick: async () => {
        err.classList.remove('on');
        const ps = $$('input:checked', plats).map(i => i.value), r = rule.value.trim();
        if (!homeOn.checked && !abroadOn.checked) return fail_(G.eScope);
        if (!ps.length) return fail_(G.ePlat);
        const pc = feeIn.value.trim(), mn = minIn.value.trim().replace(/[,，\s]/g, '');
        if (pc && !(/^\d{1,3}(\.\d{1,2})?$/.test(pc) && +pc <= 100)) return fail_(U.eFee);
        if (mn && !A.bu.MONEY.test(mn)) return fail_(U.eMin);
        const fee = pc || mn ? { bps: Math.round(+(pc || 0) * 100), min: mn || null } : null;
        if (!r && !fee) return fail_(U.eFeeNone);
        const capS = capIn.value.trim().replace(/[,，\s]/g, '');
        if (capS && !/^[1-9]\d{0,6}$/.test(capS)) return fail_(G.eCap);
        const cap = capS ? +capS : null;
        let ship = null;
        if (abroadOn.checked) {
          const to = dest.value, channels = $$('input:checked', chans).map(i => i.value), days = storage.value.trim() === '' ? 0 : +storage.value;
          if (!to.length) return fail_(G.eDest);
          if (!channels.length) return fail_(G.eChan);
          if (!Number.isInteger(days) || days < 0 || days > 365) return fail_(G.eStorage);
          ship = { to, channels, forwarder: fwd.value.trim(), merge: merge.checked, storage: days };
        }
        save.disabled = true;
        try { took(await A.api('PUT', '/me/agent', { platforms: ps, rule: r, fee, proofs: $$('input:checked', proofs).map(i => i.value), home: homeOn.checked, ship, cap })); toast(G.saved); draw(); }
        catch (e) { save.disabled = false; fail_(e.code === 'E_RATE' ? S.rate : S.netErr); }
      } }, G.save);
      const reason = r => (r.codes || []).map(A.codeText).join('；') + (r.note ? (r.codes && r.codes.length ? S.sep : '') + r.note : '');
      const state = !d ? null : d.stopped ? el('div', { class: 'bindrow' }, el('div', {}, el('span', { class: 'tag warm' }, G.stopped)))
        : el('div', { class: 'bindrow' }, el('div', {}, el('span', { class: 'tag ' + ({ pass: 'ok', reject: 'warm' }[d.review.result] || '') }, G.st[d.review.result] || d.review.result), el('small', { id: 'ag-scope-now' }, G.sc[A.scopeOf(d)] + (d.ship ? S.sep + G.destK + ' ' + A.shipText(d) : '') + (d.cap ? S.sep + G.capK + ' ' + A.capText(d) : '')),
            d.review.result === 'reject' && reason(d.review) ? el('small', {}, reason(d.review)) : null),
          el('span', { class: 'bindacts' }, d.review.result === 'pass' ? el('a', { class: 'linkbtn', id: 'ag-mypage', href: A.agentHref({ account: acct.address }) }, G.myPage) : null,
            el('button', { type: 'button', class: 'linkbtn', id: 'ag-edit', onclick: () => { $('#ag-decl').scrollIntoView({ behavior: 'smooth', block: 'start' }); homeOn.focus({ preventScroll: true }); } }, G.editDecl)));
      /* 撤回少用，又会下架：放在表单左下角，点两下 */
      const drop = !d ? null : el('button', { type: 'button', class: 'btn ghost', id: 'ag-withdraw', onclick: async e => {
        const b = e.currentTarget; if (!b.dataset.sure) { b.dataset.sure = '1'; b.textContent = G.withdrawSure; setTimeout(() => { delete b.dataset.sure; b.textContent = G.withdraw; }, 4000); return; }
        try { took(await A.api('DELETE', '/me/agent')); toast(G.withdrawn); draw(); } catch (x) { toast(S.netErr); }
      } }, G.withdraw);
      box.replaceChildren(
        el('div', { class: 'pagehead flat' }, el('h1', {}, G.sT), d ? A.bu.pauseSwitch(acct, a => { took(a); draw(); }) : null),
        el('div', { class: 'agpage' },
          el('div', {},
            ntSlot, state, reqs,
            el('section', { class: 'sec', id: 'ag-decl' }, el('h2', {}, G.declT),
              el('div', { class: 'form inline' },
                el('label', {}, G.scopeL), el('div', { class: 'netcks', id: 'ag-scopes' }, el('label', { class: 'netck' }, homeOn, G.sc.home), el('label', { class: 'netck' }, abroadOn, G.sc.abroad)),
                el('label', {}, G.platsL), plats,
                el('label', { for: 'ag-fee' }, U.feeL), el('div', { class: 'grid2' }, el('div', { class: 'f' }, el('div', { class: 'unit' }, feeIn, el('em', {}, '%')), el('p', { class: 'hint' }, U.feePct)), el('div', { class: 'f' }, el('div', { class: 'unit' }, minIn, el('em', {}, U.yuan)), el('p', { class: 'hint' }, U.feeMinL))),
                el('label', { for: 'ag-rule' }, U.ruleOpt), rule,
                el('label', { for: 'ag-cap' }, G.capL), el('div', {}, capIn, el('p', { class: 'hint' }, G.capHint)),
                el('label', {}, G.proofsL), proofs,
                abroadMore,
                el('p', { class: 'hint', id: 'ag-note' }, d && d.review.result === 'pass' ? G.editNote : G.declHint), err, el('div', { class: 'acts agacts' }, drop, save))),
            /* 退货条例与条款模板全店共用，只在「我的 › 条款」一处改 */
            acct.agent ? (said => el('a', { class: 'aicard', id: 'ag-terms', href: 'seller-shop.html#terms' }, el('span', { class: 'meta' }, el('b', {}, S.termsT), el('small', {}, A.rt.T.rules + S.sep + A.gd.T.df.t)), said ? el('span', { class: said[1] ? 'due' : 'faint' }, said[0]) : null, icon('right', 14)))(termsSaid(acct)) : null,
            A.bu.termsForm(acct, a => { took(a); draw(); })),
          el('ol', { class: 'guide side' }, G.steps.map(([h, t], i) => el('li', { class: 'gstep' }, el('span', { class: 'num' }, String(i + 1)), el('div', {}, el('h3', {}, h), el('p', {}, t)))))));
    }
    draw();
  }

  /* 「我的 › 安全」：买家与卖家两边同一份。o 里是那一页的账号、点过一次的键与重画 */
  function safety(o) {
    const row = (k, ...v) => el('div', { class: 'row' }, el('span', { class: 'k' }, k), el('span', { class: 'v' }, ...v)), note = t => el('p', { class: 'note' }, t);
    const loginBtn = () => el('button', { type: 'button', class: 'btn primary sm', onclick: () => A.openLogin(o.took) }, S.login), twice = o.twice;
    /* 绑定的地址：都能登录本账号。移除时别处的登录一并退出 */
    function linkedBox() {
      const V = S.lg.ev;
      return el('div', { class: 'box', id: 'linked' }, el('div', { class: 'row col' }, el('span', { class: 'k' }, V.rowK),
        o.acct.proven.length ? el('div', { class: 'addrs' }, o.acct.proven.map(a => el('span', { class: 'addr' }, el('span', { class: 'mono' }, short(a)), el('button', { type: 'button', 'aria-label': S.removeAddr, title: S.removeAddr, html: ICON.x, onclick: async () => {
          try { o.acct = A.session.account = await A.api('DELETE', '/proofs/' + a); toast(V.removed); o.draw(); } catch (e) { A.say(e); } } })))) : null,
        el('p', { class: 'hint' }, V.rowHint), el('div', {}, el('button', { type: 'button', class: 'btn sm', id: 'linked-add', onclick: () => A.openBind(() => { o.acct = A.session.account; o.draw(); }) }, S.bd.add))));
    }
    return function () {
      return el('div', { class: 'stack' },
        el('div', { class: 'box' },
          o.acct ? row(S.loginBy, el('span', {}, o.acct.made ? S.lg.byUser(o.acct.username) : A.CONF.eravonLogin ? S.lg.ev.byAddr : S.lg.byWallet)) : row(S.sessionK, el('span', { class: 'faint' }, S.notIn), loginBtn()),
          /* 用 Eravon 或钱包登录的账号：用户名和密码是另一条进来的路，随时可设、可换、可移除 */
          o.acct && (!o.acct.made || !o.acct.words && o.acct.proven.length) ? row(S.lg.pw.k, el('span', { class: o.acct.username ? '' : 'faint', id: 'pw-now' }, o.acct.username || S.lg.pw.none), el('span', { class: 'pwacts' },
            el('button', { type: 'button', class: 'linkbtn', id: 'pw-set', onclick: () => A.openPassword(o.acct, true, a => { o.acct = a; o.draw(); }) }, o.acct.username ? S.edit : S.lg.pw.set),
            o.acct.username && !o.acct.made ? el('button', { type: 'button', class: 'linkbtn' + (o.armed === 'pw' ? ' danger' : ''), id: 'pw-off', onclick: async () => {
              if (o.armed !== 'pw') { o.armed = 'pw'; o.draw(); setTimeout(() => { if (o.armed === 'pw') { o.armed = null; o.draw(); } }, 4000); return; }
              o.armed = null; try { o.acct = A.session.account = await A.api('DELETE', '/auth/vault/link'); toast(S.lg.pw.removed); } catch (e) { A.say(e); } o.draw(); } }, o.armed === 'pw' ? S.lg.pw.off2 : S.removeAddr) : null)) : null,
          o.acct && o.acct.words ? row(S.lg.pass, el('span'), el('button', { type: 'button', class: 'linkbtn', onclick: () => changePass(o.acct, async () => { o.acct = await A.me(); o.draw(); }) }, S.lg.change)) : null,
          o.acct && o.acct.words ? row(S.lg.words, el('span'), el('button', { type: 'button', class: 'linkbtn', onclick: () => showWords(o.acct) }, S.lg.show)) : null,
          o.acct ? row(S.sessionK, el('span', { class: 'faint' }, S.signedIn), el('button', { type: 'button', class: 'btn sm', onclick: async () => { await A.logout(); o.acct = null; o.draw(); } }, S.logout)) : null),
        o.acct ? linkedBox() : null,
        o.acct ? el('div', { class: 'box' }, row(S.delAcct, twice('del', S.delBtn, S.delAcct2, async () => {
          try { await A.api('DELETE', '/me'); store.del('session'); A.dropRecords(); A.session.account = null; o.acct = null; toast(S.delDone); A.paintAccount(); o.draw(); } catch (e) { toast(S.netErr); }
        }))) : null,
        o.acct ? note(S.delAcctHint) : null);
    };
  }

  /* ---------- 卖家区「店铺」：公开的店铺资料、绑定的 Eravon 卖家地址、各链押金的读数 ---------- */
  /* 「条款」一项的状况：退货条例没设的先说这一件，设了的写存了几套模板 */
  const termsSaid = acct => !A.gd.timed(acct.terms) ? [S.unset, true] : (n => n ? [S.setsN(n), false] : null)((acct.templates || []).length);
  async function pageSellerShop() {
    const box = $('#sshop');
    try { await A.loadCatalog(); } catch (e) { return fail(box); }
    let acct = await A.me(), armed = null, counts = {};
    /* 与买家的「我的」同一套：宽屏左边栏目、右边内容；窄屏先是一屏菜单，点一项进到那一页。旧地址上的几节并到新的三页里 */
    const SECS = { shop: S.zShop, terms: S.termsT, account: S.secAccount, notify: S.nt.k, security: S.secSecurity }, OLD = { 'shop-templates': 'terms', mykeys: 'account' };
    const secOf = h => SECS[h] ? h : OLD[h] || null, narrow = matchMedia('(max-width:900px)');
    let sec = secOf(location.hash.slice(1)), listY = 0, fresh = 0;
    const cardAt = el('div', { class: 'opslot' }), byRow = el('div', { class: 'row', id: 'my-by', hidden: true }), byIn = el('div', { hidden: true });
    const show = k => { sec = k; draw(); if (narrow.matches) scrollTo(0, k ? 0 : listY); };
    const go = k => {
      const into = narrow.matches && !sec && !!k;
      if (into) listY = scrollY;
      history[into ? 'pushState' : 'replaceState'](into ? { me: 1 } : null, '', k ? '#' + k : location.pathname + location.search); show(k);
    };
    const goUp = () => history.state && history.state.me ? history.back() : go(null);
    addEventListener('popstate', () => show(secOf(location.hash.slice(1)))); narrow.addEventListener('change', () => { if (!sec) draw(); }); /* 选了哪一页的，宽窄都是那一页，不重画 */
    const took = a => { acct = a; A.session.account = a; A.paintAccount(); };
    /* 登录之后接着去点的那一项；没有点哪一项的就留在这里 */
    const signIn = k => A.openLogin(a => { took(a); draw(); A.paintUnread(); readKeys(); loadCounts(); if (k) go(k); });
    const signOut = async () => { await A.logout(); acct = null; counts = {}; sec = null; history.replaceState(null, '', location.pathname); draw(); };
    const twice = (key, label, label2, run) => el('button', { type: 'button', class: 'btn sm' + (armed === key ? ' danger' : ''), onclick: async () => {
      if (armed !== key) { armed = key; draw(); setTimeout(() => { if (armed === key) { armed = null; draw(); } }, 4000); return; }
      armed = null; await run();
    } }, armed === key ? label2 : label);
    const security = safety({ get acct() { return acct; }, set acct(a) { acct = a; if (!a) { counts = {}; sec = null; } }, get armed() { return armed; }, set armed(k) { armed = k; }, twice, draw: () => draw(), took: a => { took(a); draw(); } });
    /* 本店的单：待开案看付了款的回执，别的看链上；换过钥的，旧地址上的也算 */
    async function loadCounts() {
      if (!acct || A.CAT.sample) return;
      try {
        const [f, rc] = await Promise.all([A.api('GET', '/me/former').catch(() => ({ former: [] })), A.api('GET', '/me/receipts').catch(() => ({ receipts: [] }))]), keys = [...new Set((acct.sellers || []).concat(f.former.map(x => x.address)))];
        const d = keys.length ? await A.api('GET', '/orders?seller=' + keys.join(',')) : { orders: [] }; counts = { pending: rc.receipts.length };
        for (const o of d.orders) if (o.status !== 'pending') counts[o.status] = (counts[o.status] || 0) + 1;
        const now = $('#shop-orders', box); if (now) now.replaceWith(ordersCard());
      } catch (e) { }
    }
    const ordersCard = () => el('a', { class: 'oshort', id: 'shop-orders', href: 'seller-orders.html' }, el('div', { class: 'oh' }, el('b', {}, S.ordersT), icon('right', 14)), el('div', { class: 'og' }, ['pending', 'opened', 'delivered', 'disputed'].map(k => el('span', {}, el('b', {}, counts[k] || 0), el('small', {}, S.st[k])))));
    const lrow = (label, href, val, f, x) => el('a', Object.assign({ class: 'row', href, onclick: f }, x), el('span', { class: 'k' }, label), el('span', { class: 'v faint' }, val || '', icon('right', 14)));
    /* 手机上的一屏菜单，次序与买家的「我的」一样：我是谁，订单，店里的事，接入 AI，设置。没登录也列全，点到要登录的那几项再请人登录 */
    function menu(who, rowOf, onSale) {
      return el('div', { class: 'stack' }, who, acct ? cardAt : null, ordersCard(),
        el('div', { class: 'box setlist' }, lrow(S.gsl.mine, 'seller-items.html', onSale ? S.onSaleN(onSale) : '', null, { id: 'my-items' }), [['mine', A.wants.T.myBids], ['saved', A.wants.T.saved]].map(([k, t]) => lrow(t, 'seller.html?v=' + k, '', null, { 'data-list': k })), ['shop', 'terms'].map(rowOf)),
        A.ai.entry(acct),
        el('div', { class: 'box setlist' }, ['account', 'notify', 'security'].map(rowOf), acct ? byRow : null, A.home.row(go_ => lrow(S.hs.k, '#', '', e => { e.preventDefault(); go_(); })), lrow(S.sup.t, 'support.html'), acct ? el('button', { type: 'button', class: 'row out', onclick: signOut }, el('span', { class: 'k' }, S.logout)) : null));
    }
    function drawOut() {
      if (!narrow.matches) return sellerLogin(box, S.acctMenu);
      sec = null; const need = k => lrow(SECS[k], '#' + k, '', e => { e.preventDefault(); signIn(k); }, { 'data-sec': k });
      box.replaceChildren(el('div', { class: 'pagehead' }, el('h1', {}, S.acctMenu)), el('div', { class: 'acctpage home' }, el('div', { class: 'acctmain' },
        menu(el('div', { class: 'whocard' }, el('span', { class: 'av lg ghost', html: ICON.me }), el('div', { class: 'meta' }, el('b', {}, S.notIn)), el('button', { type: 'button', class: 'btn primary sm', id: 'shop-login', onclick: () => signIn() }, S.login)), need, 0))));
    }
    let adding = false;
    /* 填了还没保存的店铺资料：切到别的页再回来，字还在 */
    let typed = {};
    /* 链上说哪把钥已经换过。读链要一会儿：先画页面，读到了只换这一节，别处填到一半的字不动 */
    let chain = null;
    async function readKeys() {
      if (A.CAT.sample || !acct) return;
      try { chain = await A.api('GET', '/me/keys'); } catch (e) { return; }
      const now = $('#mykeys', box); if (now && !adding) now.replaceWith(keySec());
    }
    const unbind = async k => { try { took(await A.api('DELETE', '/me/sellers/' + k)); toast(S.unbindDone); draw(); } catch (e) { toast(S.netErr); } };
    function keySec() {
      const keys = acct.sellers || [], said = k => (chain ? chain.keys : []).find(x => x.address === k) || {};
      return el('section', { class: 'sec', id: 'mykeys' }, el('h2', {}, S.myKeysT),
            keys.length ? el('div', { class: 'cbox' }, keys.map(k => {
              const s_ = A.CAT._sellers.get(k), st = bindState(s_ && s_.account ? [s_.account] : [], acct.address);
              const ch = said(k), moved = !!ch.changedTo;
              return el('div', { class: 'keyrow', 'data-key': k }, el('div', { class: 'kv' }, el('span', { class: 'mono', title: k }, short(k)), el('span', { class: 'tag ' + (moved ? 'warm' : st.cls) }, moved ? S.kc.tag : st.text), moved && ch.waiting.length ? el('small', { class: 'faint' }, S.kc.wait(ch.waiting.map(netName).join(S.comma))) : null),
                el('div', { class: 'act' }, s_ ? el('a', { class: 'linkbtn', href: 'shop.html?s=' + k }, S.viewShop) : null, moved ? (ch.waiting.length ? null : el('button', { type: 'button', class: 'btn sm primary', 'data-replace': k, onclick: () => proveSheet(ch.changedTo, async () => { took(A.session.account); draw(); await readKeys(); }, k) }, S.kc.go)) : A.ownAddrs(acct).includes(k) ? null : el('button', { type: 'button', class: 'linkbtn', 'data-keylogin': k, onclick: () => A.openBind(() => { acct = A.session.account; draw(); }) }, S.keyLogin), moved || k === acct.address ? null : el('button', { type: 'button', class: 'linkbtn', onclick: () => unbind(k) }, S.unbind)));
            })) : null,
            chain && chain.lineage.length ? [el('h3', { class: 'ntk' }, S.kc.log), el('div', { class: 'cbox', id: 'lineage' }, chain.lineage.map(A.lineageRow))] : null,
            keys.some(k => !A.ownAddrs(acct).includes(k) && !said(k).changedTo) ? el('p', { class: 'hint', id: 'keylogin' }, S.keyLoginHint) : null,
            adding || !keys.length ? bindForm(() => { adding = false; acct = A.session.account; draw(); }, { title: false }) : el('div', { class: 'acts' }, el('button', { type: 'button', class: 'btn sm', onclick: () => { adding = true; draw(); } }, S.addKey)));
    }
    function draw() {
      if (!acct) return drawOut();
      const nick = el('input', { class: 'inp', id: 'p-nick', maxlength: 24, value: typed.nickname ?? (acct.nickname || ''), placeholder: S.nickPh, oninput: e => { typed.nickname = e.target.value; } });
      const city = el('input', { class: 'inp', id: 'p-city', maxlength: 24, value: typed.city ?? (acct.city || ''), oninput: e => { typed.city = e.target.value; } });
      const bio = el('textarea', { class: 'ta sm', id: 'p-bio', maxlength: 120, placeholder: S.bioPh, oninput: e => { typed.bio = e.target.value; } }); bio.value = typed.bio ?? (acct.bio || '');
      const pick = el('input', { type: 'file', accept: 'image/jpeg,image/png,image/webp', hidden: true });
      const err = errBox();
      pick.onchange = async () => {
        const f = pick.files[0]; if (!f) return; err.classList.remove('on');
        try { took(await A.api('PUT', '/me/avatar', await A.avatarBlob(f), 'image/jpeg')); $('.avslot', box).replaceChildren(avatarOf(A.shopProfile(acct), 'xl')); toast(S.saved); }
        catch (e) { err.textContent = e.code === 'E_TOO_LARGE' || e.code === 'E_FORM' ? S.badImg : e.code === 'E_RATE' ? S.rate : S.netErr; err.classList.add('on'); }
        pick.value = '';
      };
      const save = el('button', { type: 'button', class: 'btn primary', onclick: async () => {
        save.disabled = true;
        try { took(await A.api('PUT', '/me', { nickname: nick.value.trim(), city: city.value.trim(), bio: bio.value.trim() })); typed = {}; toast(S.saved); draw(); }
        catch (e) { save.disabled = false; err.textContent = e.code === 'E_RATE' ? S.rate : S.netErr; err.classList.add('on'); }
      } }, S.save);
      const keys = acct.sellers || [];
      const funds = keys.map(k => A.CAT._sellers.get(k)).filter(Boolean).flatMap(s => Object.entries(s.funds || {}).map(([chain, fund]) => ({ chain: +chain, fund, k: s.address, av: A.fundAvail(chain, fund) })));
      const parts = {
        shop: () => [el('section', { class: 'sec first' },
          el('div', { class: 'form inline' },
            el('div', { class: 'avrow' }, el('span', { class: 'avslot' }, avatarOf(A.shopProfile(acct), 'xl')), el('label', { class: 'btn sm' }, pick, S.changeAvatar)),
            el('label', { for: 'p-nick' }, S.shopName), nick, el('label', { for: 'p-city' }, S.city), city, el('label', { for: 'p-bio' }, S.bio), bio,
            el('p', { class: 'hint' }, S.shopHint), err, el('div', { class: 'acts' }, save)))],
        terms: () => [el('section', { class: 'sec first', id: 'terms' }, el('h2', {}, A.rt.T.rules), A.gd.termsBox(() => A.session.account.terms || null, () => { acct = A.session.account; draw(); }).el),
          el('section', { class: 'sec', id: 'shop-templates' }, el('h2', {}, A.gd.T.df.t), A.gd.templatesBox(() => { acct = A.session.account; draw(); }).el)],
        account: () => [keySec(),
          funds.length ? el('section', { class: 'sec' }, el('h2', {}, S.depT),
            el('div', { class: 'cbox' }, funds.map(f => crow(`${netName(f.chain)} · ${S.fundAvail}${new Set(funds.map(x => x.k)).size > 1 ? ' · ' + short(f.k) : ''}`, f.av == null ? '—' : `${num(f.av)} USDC`, { mono: false, link: scan('address', f.fund, f.chain) })))) : null,
          el('section', { class: 'sec' }, el('h2', {}, S.acctT),
            el('div', { class: 'cbox' }, crow(S.acctT, acct.address, { copy: acct.address }), byIn),
            el('div', { class: 'acts' }, el('button', { type: 'button', class: 'btn sm', onclick: signOut }, S.logout)))],
        notify: () => { const host = el('div', { class: 'stack', id: 'notify' }); notifyBox(host); return [host]; },
        security: () => [security()],
      };
      /* 每一项右边写现在的状况；还没做的用醒目的字 */
      const onSale = A.CAT.items.filter(i => keys.includes(i.seller)).length;
      const said = { shop: null, terms: termsSaid(acct), account: keys.length ? null : [S.unbound, true] };
      const row = k => el('a', { class: 'row', href: '#' + k, 'data-sec': k, onclick: e => { e.preventDefault(); go(k); } }, el('span', { class: 'k' }, SECS[k]), el('span', { class: 'v ' + (said[k] && said[k][1] ? 'due' : 'faint') }, said[k] ? said[k][0] : '', icon('right', 14)));
      const home = narrow.matches && !sec, now = sec || 'shop', sp = A.shopProfile(acct);
      box.replaceChildren(
        el('div', { class: 'pagehead' + (home ? '' : ' in') }, el('h1', {}, S.acctMenu)),
        el('div', { class: 'acctpage' + (home ? ' home' : '') },
          el('a', { class: 'acctup', href: 'seller-shop.html', onclick: e => { e.preventDefault(); goUp(); } }, icon('left', 16), S.acctMenu),
          el('nav', { class: 'acctnav', 'aria-label': S.acctMenu }, el('a', { href: 'seller-items.html' }, el('span', {}, S.gsl.mine), onSale ? el('small', {}, S.onSaleN(onSale)) : icon('right', 13)), [['mine', A.wants.T.myBids], ['saved', A.wants.T.saved]].map(([k, t]) => el('a', { href: 'seller.html?v=' + k }, el('span', {}, t), icon('right', 13))), Object.keys(SECS).map(k => el('a', { href: '#' + k, 'data-sec': k, class: now === k ? 'on' : '', 'aria-current': now === k ? 'page' : null, onclick: e => { e.preventDefault(); go(k); } }, el('span', {}, SECS[k]), said[k] ? el('small', { class: said[k][1] ? 'due' : '' }, said[k][0]) : null)),
            el('a', { href: 'connect-ai.html' }, el('span', {}, A.ai.T.t))),
          el('div', { class: 'acctmain' }, wrongDoor(acct),
            home ? menu(el('a', { class: 'whocard', href: '#shop', onclick: e => { e.preventDefault(); go('shop'); } }, avatarOf(sp, 'lg'), el('div', { class: 'meta' }, el('b', {}, sp.nickname), el('span', { class: 'faint' }, acct.city || short(acct.address)))), row, onSale)
              : [cardAt, el('h2', {}, SECS[now]), parts[now]()])));
      later();
    }
    /* 开店没做完的那张卡，与带他来的推广人：读到了填进留好的位置，不重画整页（表单里可能正填着字） */
    async function later() {
      if (!acct) return; const my = ++fresh, c = await A.openCard(acct, narrow.matches && !!sec); if (my === fresh) cardAt.replaceChildren(...(c ? [c] : []));
      const r = byRow.hidden && await A.syncRecords(); if (!r || !r.referredBy) return;
      const by = await A.api('GET', '/invite/' + r.referredBy).then(v => v.nickname || S.op.someone(v.tail), () => short(r.referredBy));
      byRow.replaceChildren(el('span', { class: 'k' }, S.op.who), el('span', { class: 'v faint' }, by)); byIn.replaceChildren(crow(S.op.who, by, { mono: false })); byRow.hidden = byIn.hidden = false;
    }
    draw(); readKeys(); loadCounts();
  }

  /* ---------- 判决记录：判官对本站订单作出的每一份裁决，附链上锚定；判决书全文在行会的站上 ---------- */
  async function pageRulings() {
    const box = $('#rulings');
    let d; try { await A.loadCatalog(); const r = await fetch(ROOT + 'data/rulings.json', { cache: 'no-cache' }); if (!r.ok) throw r; d = await r.json(); } catch (e) { return fail(box); }
    const guild = /^https:\/\//.test(d.guild || '') ? d.guild : null;
    box.replaceChildren(
      el('div', { class: 'pagehead' }, el('h1', {}, S.rulT)),
      el('div', {},
        guild ? el('a', { class: 'more', href: guild, target: '_blank', rel: 'noopener' }, S.rulGuild, icon('ext', 13)) : null,
        d.rulings.length ? el('div', { class: 'rulist' }, d.rulings.map(r => {
          const it = A.itemOf(r.item), s = sellerOf(r.seller), sp = shopOf(s || { address: r.seller }), X = (k, v) => scan(k, v, r.chain);
          return el('article', { class: 'rul', id: 'r-' + r.order },
            el('header', {},
              el('span', { class: 'when' }, A.fmtDate(r.at)),
              el('b', { class: 'what' }, r.refundBps == null ? S.rulRung(r.rung) : S.rulDecided(num(String(r.refundBps / 100)))),
              el('span', { class: 'faint' }, r.refundBps == null ? null : S.rulRung(r.rung))),
            el('div', { class: 'about' },
              el(it ? 'a' : 'span', { class: 't', href: it ? 'item.html?id=' + it.id : null }, r.hidden ? A.pv.T.order : L(r, 'title') || short(r.order)),
              el('span', { class: 'faint' }, ' · '), el('a', { href: 'shop.html?s=' + r.seller }, sp.nickname), el('span', { class: 'faint' }, ` · ${num(r.price)} USDC · ${netName(r.chain)}`)),
            el('div', { class: 'cbox' },
              crow(S.rulOrder, r.order, { copy: r.order, link: X('address', r.order) }),
              crow(S.rulTx, r.tx, { copy: r.tx, link: X('tx', r.tx) }),
              crow(S.rulEntry, r.entryId, { copy: r.entryId })));
        })) : el('div', { class: 'empty-s' }, S.rulNone)));
    const at = location.hash && document.getElementById(location.hash.slice(1)); if (at) at.scrollIntoView({ block: 'center' });
  }

  /* ---------- 公开数据：停用名单（画成表）、排序代码（全文与摘要）、原始文件（目录与代购名单各一行，附原文） ---------- */
  async function pageData() {
    const box = $('#data'), D = S.pd, REPO = 'https://github.com/akhuzan/akhuzan-market';
    /* 一份文件：内容，加服务器给的最后改动时间（/data/ 下的文件只在内容变了才重写） */
    const get = async (u, text) => {
      const r = await fetch(ROOT + u, { cache: 'no-cache' }); if (!r.ok) throw new Error(u);
      const lm = r.headers.get('last-modified'), at = lm && !isNaN(Date.parse(lm)) ? new Date(lm).toISOString() : null;
      return { body: text ? await r.text() : await r.json(), at };
    };
    let cat, ags, stops, rank, rul;
    try {
      await A.loadCatalog();
      [cat, ags, stops, rank, rul] = await Promise.all([get('data/catalog.json'), get('data/agents.json'), get('data/stops.json'), get('api/rank/source', true), get('data/rulings.json').catch(() => null)]);
    } catch (e) { return fail(box); }
    const CAT = A.CAT, agents = ags.body.agents || [], stopped = stops.body.stops || [], ruled = new Set(((rul && rul.body.rulings) || []).map(r => r.order));
    const ext = (href, ...kids) => el('a', { href, target: '_blank', rel: 'noopener' }, kids);
    const meta = (format, count, at, href, label) => el('p', { class: 'dmeta' },
      el('span', { class: 'mono' }, format), el('span', {}, count), at ? el('span', {}, D.upd(fmtTime(at))) : null,
      el('a', { class: 'more', href, target: '_blank', rel: 'noopener' }, label || D.raw, icon('ext', 13)));
    /* 一张表：先画 50 行，其余按「再显示」逐次加 */
    const table = (heads, rows, draw, none) => {
      if (!rows.length) return el('div', { class: 'empty-s' }, none);
      const body = el('tbody'), moreBox = el('div', { class: 'dmore' }); let shown = 0;
      const add = () => {
        rows.slice(shown, shown + 50).forEach(r => body.append(draw(r))); shown = Math.min(rows.length, shown + 50);
        moreBox.replaceChildren(shown < rows.length ? el('button', { type: 'button', class: 'btn sm', onclick: add }, D.more(Math.min(50, rows.length - shown))) : '');
      };
      add();
      return el('div', {}, el('div', { class: 'dtw' }, el('table', { class: 'dt' }, el('thead', {}, el('tr', {}, heads.map(h => el('th', {}, h)))), body)), moreBox);
    };
    const td = (cls, ...kids) => el('td', cls ? { class: cls } : {}, kids);
    const addrCell = a => el('span', { class: 'daddr' }, el('span', { class: 'mono', title: a }, short(a)),
      el('button', { type: 'button', class: 'mini', 'aria-label': S.copyV, title: S.copyV, html: ICON.copy, onclick: e => copyText(a, e.currentTarget) }));

    const stopRow = s => el('tr', {},
      td('', addrCell(s.address)),
      td('', s.order ? (ruled.has(s.order.address) ? el('a', { class: 'mono', href: 'rulings.html#r-' + s.order.address, title: s.order.address }, short(s.order.address))
        : ext(scan('address', s.order.address, s.order.chain), el('span', { class: 'mono', title: s.order.address }, short(s.order.address)), icon('ext', 11))) : '—'),
      td('w', s.note || '—'),
      td('', A.fmtDate(s.at)));

    const C = CAT.contracts || {}, X = v => scan('address', v);
    /* 核验会话记录：文件在浏览器里读、在浏览器里验，不上传。先只给结论与概要，正文按了才显示 */
    function verifySec() {
      const T = S.tr, signer = A.transcriptSigner(), out = el('div', { class: 'tvout' });
      const utc = s => fmtTime(s);
      async function check(file) {
        let t = null; try { t = JSON.parse(await file.text()); } catch (e) { }
        const r = await window.AMVerify.transcript(t);
        if (!r.ok) { out.replaceChildren(el('div', { class: 'tvres bad' }, el('i', { html: ICON.x }), el('b', {}, T.bad[r.why]))); return; }
        const ours = !!signer && r.signer === signer.toLowerCase(), line = t.timeline, orders = line.filter(e => e.type === 'order');
        const body = el('div', { class: 'tvlog', hidden: true }, line.map(e => e.type === 'order'
          ? el('div', { class: 'tvmark' }, T.mark(short(e.order), utc(e.at)))
          : el('div', { class: 'tvmsg ' + e.from }, el('small', {}, `${T.who[e.from] || e.from}${S.sep}${utc(e.at)}`),
            e.type === 'request' ? el('pre', { class: 'b' }, `${T.reqT}\n${(() => { try { return JSON.stringify(JSON.parse(e.request), null, 1); } catch (x) { return e.request; } })()}`) : el('div', { class: 'b' }, e.text))));
        const toggle = el('button', { type: 'button', class: 'btn sm', onclick: () => { body.hidden = !body.hidden; toggle.textContent = body.hidden ? T.show : T.hide; } }, T.show);
        out.replaceChildren(
          el('div', { class: 'tvres ' + (ours ? 'ok' : 'warn') }, el('i', { html: ours ? ICON.check : ICON.x }), el('b', {}, ours ? T.ok : T.other)),
          el('div', { class: 'cbox' },
            crow(T.signerK, r.signer, { copy: r.signer }),
            crow(T.conv, `#${t.conversation}${S.sep}${T.about[t.about.kind] || t.about.kind} ${t.about.id}`, { mono: false, full: t.about.id }),
            crow(T.buyer, t.buyer, { copy: t.buyer }), crow(T.seller, t.seller, { copy: t.seller }),
            crow(T.at, utc(t.exportedAt), { mono: false }), crow(T.count, T.countV(line.length - orders.length), { mono: false }),
            orders.map(o => crow(T.orders, `${short(o.order)}${S.sep}${netName(o.chain)}${S.sep}${utc(o.at)}${S.sep}${T.link[o.link] || o.link}`, { mono: false, copy: o.order, link: scan('address', o.order, o.chain), full: o.order }))),
          el('div', { class: 'acts' }, toggle), body);
      }
      const input = el('input', { type: 'file', accept: '.json,application/json', hidden: true, onchange: () => { if (input.files[0]) check(input.files[0]); input.value = ''; } });
      const drop = el('div', { class: 'tvdrop', id: 'tvdrop' }, el('button', { type: 'button', class: 'btn', onclick: () => input.click() }, T.pick), el('span', {}, T.drop), input);
      drop.addEventListener('dragover', e => { e.preventDefault(); drop.classList.add('over'); });
      drop.addEventListener('dragleave', () => drop.classList.remove('over'));
      drop.addEventListener('drop', e => { e.preventDefault(); drop.classList.remove('over'); const f = e.dataTransfer.files[0]; if (f) check(f); });
      return el('section', { class: 'sec', id: 'verify' }, el('h2', {}, D.nav.verify), el('p', { class: 'lede' }, T.lede),
        signer ? el('div', { class: 'cbox' }, crow(T.signerK, signer, { copy: signer })) : null, drop, out);
    }
    const SECS = Object.entries(D.nav);
    const code = el('pre', { class: 'dcode', tabindex: '0' }, el('code', {}, rank.body));
    const shaRow = el('div', { class: 'cbox' });
    box.replaceChildren(
      el('div', { class: 'pagehead' }, el('h1', {}, D.t)),
      el('nav', { class: 'subnav' }, el('div', { class: 'in' }, SECS.map(([id, t]) => el('a', { href: '#' + id, 'data-id': id }, t)))),
      el('section', { class: 'sec', id: 'stops' }, el('h2', {}, D.nav.stops), el('p', { class: 'lede' }, D.stLede),
        meta(stops.body.format, D.stN(stopped.length), stops.at, ROOT + 'data/stops.json'),
        table(D.stTh, stopped, stopRow, D.stNone)),
      el('section', { class: 'sec', id: 'rank' }, el('h2', {}, D.nav.rank), el('p', { class: 'lede' }, D.rkLede),
        meta('src/rank.rs', D.rkN(num(new TextEncoder().encode(rank.body).length)), null, ROOT + 'api/rank/source', D.rawJs),
        shaRow, code,
        el('div', { class: 'acts' }, el('a', { class: 'btn', href: 'me.html#rules' }, D.rkOwn), ext(REPO + '/blob/main/spec/rank.md', el('span', { class: 'more' }, D.rkSpec, icon('ext', 13))),
          ext(REPO + '/blob/main/src/rank.rs', el('span', { class: 'more' }, D.rkRepo, icon('ext', 13))))),
      /* 商品目录与代购名单各有自己的页面，这里只给原始文件：条数、更新时间、下载，目录另列读到了哪一块与各合约地址 */
      el('section', { class: 'sec', id: 'files' }, el('h2', {}, D.nav.files),
        el('div', { class: 'dfile', id: 'catalog' },
          el('div', { class: 'dhead' }, el('h3', {}, D.catalog), el('a', { class: 'more', href: 'list.html' }, D.seeItems, icon('right', 14))),
          meta(CAT.format, D.catN(CAT.items.length, CAT.sellers.length), cat.at, ROOT + 'data/catalog.json'),
          el('div', { class: 'cbox dfacts' },
            Object.entries(CAT.heads || {}).map(([c, h]) => crow(`${D.heads} · ${netName(Number(c))}`, D.headV(num(h.block), fmtTime(h.time)), { mono: false })),
            CAT.guild && CAT.guild.address ? crow(D.guildK, CAT.guild.address, { copy: CAT.guild.address, link: X(CAT.guild.address) }) : null,
            C.logic ? crow(S.standard, C.logic, { copy: C.logic, link: X(C.logic) }) : null,
            C.verifier ? crow(S.verifierC, C.verifier, { copy: C.verifier, link: X(C.verifier) }) : null,
            C.board ? crow(S.boardC, C.board, { copy: C.board, link: X(C.board) }) : null)),
        el('div', { class: 'dfile', id: 'agents' },
          el('div', { class: 'dhead' }, el('h3', {}, D.agents), el('a', { class: 'more', href: 'agents.html' }, D.seeAgents, icon('right', 14))),
          meta(ags.body.format, D.agN(agents.length), ags.at, ROOT + 'data/agents.json'))),
      verifySec());
    /* 排序代码的摘要：浏览器对服务器给出的字节算，任何人可拿去与仓库里的 src/rank.rs 对照 */
    try {
      const h = [...new Uint8Array(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(rank.body)))].map(b => b.toString(16).padStart(2, '0')).join('');
      shaRow.replaceChildren(crow('SHA-256', h, { copy: h, full: h }));
    } catch (e) { shaRow.remove(); }
    /* 小节导航：滚到哪一节，哪一项亮 */
    const links = $$('.subnav a', box);
    const io = new IntersectionObserver(es => es.forEach(e => { if (e.isIntersecting) links.forEach(a => a.classList.toggle('on', a.dataset.id === e.target.id)); }), { rootMargin: '-30% 0px -60% 0px' });
    SECS.forEach(([id]) => io.observe(document.getElementById(id)));
    /* 带着 #节 进来：先滚过去；字体到位后代码块的高度会变，再滚一次 */
    const at = location.hash && document.getElementById(location.hash.slice(1));
    if (at) { at.scrollIntoView(); if (document.fonts && document.fonts.ready) document.fonts.ready.then(() => requestAnimationFrame(() => at.scrollIntoView())); }
  }

  /* ---------- 费用：本站不收费；判官的报价（读自链上）；Eravon 怎么收押金、怎么分；争议时的诉讼费；按成交价算一遍 ---------- */
  async function pageFees() {
    const box = $('#fees'), F = S.fe;
    try { await A.loadCatalog(); } catch (e) { return fail(box); }
    const q = A.STATE.deposit || {}, pb = Number(q.premiumBps) || 0, fb = Number(q.feeBps) || 0;
    const pct = bps => num(String(bps / 100));
    const dl = rows => el('dl', { class: 'fdl' }, rows.map(([k, v]) => el('div', {}, el('dt', {}, k), el('dd', {}, v))));
    const ul = items => el('ul', { class: 'fl' }, items.map(t => el('li', {}, t)));
    const sec = (id, title, ...kids) => el('section', { class: 'sec', id }, el('h2', {}, title), kids);
    /* 算例：成交价可改，三种结局各算一遍。数额按链上的报价算 */
    const amt = el('input', { class: 'inp sm num', id: 'fe-amt', type: 'number', min: 1, step: 'any', inputmode: 'decimal', value: 100, 'aria-label': F.amount });
    const cases = el('div', { class: 'fcases', id: 'fe-cases' });
    const u = v => `${num(String(Math.round(v * 1e6) / 1e6))} USDC`;
    const draw = () => {
      const a = Math.max(0, Number(amt.value) || 0), p = a * pb / 10000, lf = a * fb / 10000;
      const card = (title, b, s, j) => el('div', { class: 'fcase' }, el('b', {}, title), dl([[F.buyer, b], [F.seller, s], [F.judge, j]]));
      cases.replaceChildren(
        card(F.c1, F.pays(u(a)), `${F.gets(u(a))}${S.sep}${F.costP(u(p))}`, F.getP(u(p))),
        card(F.c2, `${F.back(u(a))}${S.sep}${F.noCost}`, F.costPL(u(p + lf)), F.getPL(u(p + lf))),
        card(F.c3, `${F.pays(u(a))}${S.sep}${F.costL(u(lf))}`, `${F.gets(u(a))}${S.sep}${F.costP(u(p))}`, F.getPL(u(p + lf))));
    };
    amt.addEventListener('input', draw); draw();
    const ids = A.CAT.chains.map(c => c.id);
    box.replaceChildren(
      el('div', { class: 'pagehead' }, el('h1', {}, F.t)),
      el('div', { class: 'fees' },
        sec('site', F.site, el('p', {}, F.siteV)),
        sec('quote', F.quote, el('p', { class: 'faint' }, F.quoteBy),
          dl([[F.standby, F.standbyV(pct(pb))], [F.lit, F.litV(pct(fb))], [F.accept, F.acceptV], [F.ruling, F.rulingV]]),
          el('a', { class: 'more', href: A.GUILD_SITE + 'guild.html#g3', target: '_blank', rel: 'noopener' }, F.guild, icon('ext', 13))),
        sec('deposit', F.deposit, el('p', { class: 'faint' }, F.depositBy), ul([F.d1, F.d2(pct(pb + fb)), F.d3, F.d4, F.d5])),
        sec('dispute', F.dispute, ul([F.s1(pct(fb)), F.s2, F.s3, F.s4])),
        sec('example', F.ex, el('div', { class: 'row famt' }, el('span', { class: 'k' }, F.amount), el('span', { class: 'unit' }, amt, el('em', {}, 'USDC'))), cases),
        sec('gas', F.gas, el('p', {}, F.gasV), ids.length ? el('div', { class: 'fgas' }, A.chainCards(ids, { role: 'seller', plain: true }), A.chainCards(ids, { role: 'buyer', plain: true })) : null),
        sec('referrers', F.ref, el('p', {}, F.refV), el('a', { class: 'more', href: 'promote.html' }, F.refGo, icon('right', 14)))));
    const at = location.hash && document.getElementById(location.hash.slice(1)); if (at) at.scrollIntoView();
  }

  /* ---------- 帮助推广：左边是说明，右边是「我的推广」小面板。未登录，或没有绑定钱包或 Eravon 时锁着；绑定后显示推广链接、
     应得分成（服务器按各单链上 Closed 记录里判官的所得算出）、经链接来的账号与卖家、分成期内的订单，以及行会发的分成声明。
     推广人的地址不在任何公开页面上显示 ---------- */
  async function pagePromote() {
    const box = $('#promote'), F = S.rf;
    try { await A.loadCatalog(); } catch (e) { return fail(box); }
    const card = el('aside', { class: 'pcard', id: 'rf-card' });
    let acct = await A.me(), mine = null;
    const load = async () => { if (!acct) { mine = null; return; } try { mine = (await A.api('GET', '/me/promoter')).promoter; } catch (e) { /* 读不到时留着上一次的 */ } };
    const failReg = e => toast(e.code === 'E_FORM' ? (mine && mine.declarations.length ? F.eFixed : F.eTaken) : e.code === 'E_RATE' ? S.rate : S.netErr);
    const register = async (a, said) => { try { mine = (await A.api('PUT', '/me/promoter', { address: a })).promoter; toast(said); } catch (e) { failReg(e); } acct = A.session.account || acct; draw(); };
    const bind = () => A.openBind(a => register(a, F.registered), true);
    const big = (id, text, onclick, ic) => el('button', { type: 'button', class: 'btn primary', id, onclick }, ic ? icon(ic, 19) : null, el('span', {}, text));
    const shut = (text, b) => el('div', { class: 'lk' }, el('div', { class: 'u off' }, icon('lock', 18), el('span', {}, text)), b);
    const nums = m => [
      el('div', { class: 'pnum' }, el('span', {}, F.due), el('b', { id: 'rf-due' }, m ? num(String(Number(m.due) / 1e6)) : '—', m ? el('small', {}, 'USDC') : null)),
      el('dl', { class: 'p3' }, [['accounts', F.accounts], ['sellers', F.sellers], ['orders', F.orders]].map(([k, t]) => el('div', {}, el('dd', { id: 'rf-' + k }, m ? num(String(m[k])) : '—'), el('dt', {}, t))))];
    function link() {
      const url = `${location.origin}${location.pathname.replace(/[^/]*$/, '')}join.html?by=${mine.code}`;
      const b = big('rf-copy', F.copyLink, () => copy(), 'copy'); let t;
      const copy = async () => { if (!await copyText(url)) return; b.replaceChildren(icon('check', 19), el('span', {}, F.copied)); clearTimeout(t); t = setTimeout(() => b.replaceChildren(icon('copy', 19), el('span', {}, F.copyLink)), 1800); };
      return el('div', { class: 'lk' }, el('button', { type: 'button', class: 'u', id: 'rf-link', title: url, 'data-url': url, onclick: copy }, icon('link', 18), el('span', {}, location.host + '/', el('b', {}, '…' + mine.code))), b);
    }
    /* 更换收款地址：点一个即换；行会发过声明的不能换，也不给这枚键 */
    function changeSheet() {
      let armed = false, t;
      const wd = el('button', { type: 'button', class: 'btn', id: 'rf-withdraw', onclick: async () => {
        if (!armed) { armed = true; wd.textContent = F.withdraw2; wd.classList.add('danger'); t = setTimeout(() => { armed = false; wd.textContent = F.withdraw; wd.classList.remove('danger'); }, 4000); return; }
        clearTimeout(t); sh.close();
        try { await A.api('DELETE', '/me/promoter'); mine = null; toast(F.withdrawn); } catch (e) { toast(e.code === 'E_FORM' ? F.eFixed : S.netErr); }
        draw();
      } }, F.withdraw);
      const sh = sheetOf(F.addr, el('div', { class: 'login', id: 'rf-change' }, A.ownAddrs(acct).map(a => el('button', { type: 'button', class: 'opt', 'aria-pressed': String(a === mine.address), onclick: () => { sh.close(); if (a !== mine.address) register(a, F.changed); } },
        el('span', { class: 'mono', title: a }, short(a)), a === mine.address ? icon('check', 16) : null)),
      el('button', { type: 'button', class: 'opt', id: 'rf-other', onclick: () => { sh.close(); A.openBind(a => register(a, F.changed), true); } }, el('span', {}, F.other), icon('right', 16)),
      el('div', { class: 'acts' }, wd, el('span', {}))));
    }
    let shown = '';
    function draw() {
      const own = A.ownAddrs(acct), open = !!(mine && mine.bound), head = el('h2', {}, F.card);
      /* 换了一种样子（登录、绑定、有了链接）时淡入；只是数字变了的不闪 */
      const now = [!!acct, own.length, open].join(); card.classList.remove('wait'); if (now !== shown) { shown = now; card.classList.remove('fresh'); void card.offsetWidth; card.classList.add('fresh'); }
      card.classList.toggle('locked', !open);
      if (!acct) return card.replaceChildren(head, shut(F.lockIn, big('rf-login', S.login, () => A.openLogin(async a => { acct = a; await load(); draw(); }))), ...nums(null));
      if (!own.length) return card.replaceChildren(head, shut(F.lockBind, big('rf-bind', F.bind, bind)), ...nums(null));
      if (!open) {
        /* 账号已有归自己的地址：一个就直接用，几个就选一个 */
        const pick = own.length > 1 ? el('select', { class: 'sel mono', id: 'rf-pick', 'aria-label': F.addr }, own.map(a => el('option', { value: a }, short(a)))) : null;
        return card.replaceChildren(head, el('div', { class: 'lk' }, el('div', { class: 'u' + (pick ? ' has' : '') }, pick || [el('span', {}, F.addr), el('span', { class: 'mono', title: own[0] }, short(own[0]))]),
          big('rf-go', F.go, () => register(pick ? pick.value : own[0], F.registered))), ...nums(null));
      }
      const fixed = mine.declarations.length > 0;
      const decl = d => {
        const text = F.declV(netName(d.chain), num(String(d.bps / 100)), d.clientDays, A.fmtDate(d.until));
        return el('li', {}, d.tx ? el('a', { href: A.scan('tx', d.tx, d.chain), target: '_blank', rel: 'noopener', title: F.declTx, 'aria-label': `${text} · ${F.declTx}` }, text, icon('ext', 13)) : text);
      };
      card.replaceChildren(head, link(), ...nums(mine), el('div', { class: 'prow' },
        fixed ? el('div', { class: 'decls' }, el('span', { class: 'k' }, F.decls), el('ul', { id: 'rf-decls' }, mine.declarations.map(decl))) : null,
        el('div', {}, el('span', { class: 'k' }, F.addr), el('span', { class: 'r' }, el('button', { type: 'button', class: 'mono', id: 'rf-address', title: mine.address, onclick: async () => { if (await copyText(mine.address)) toast(S.copied); } }, short(mine.address)),
          fixed ? null : el('button', { type: 'button', class: 'linkbtn', id: 'rf-change-go', onclick: changeSheet }, F.change)))));
    }
    const dl = rows => el('dl', { class: 'fdl' }, rows.map(([k, v]) => el('div', {}, el('dt', {}, k), el('dd', {}, v))));
    /* 上面一排：说明与面板；中间一排：四步；下面：常见问题。三排各管各的高度，问答展开时别处不动 */
    card.append(el('i', { class: 'skl w30' }), el('i', { class: 'skl w80' }), el('i', { class: 'skl' }), el('i', { class: 'skl w60' })); card.classList.add('wait');
    box.replaceChildren(
      el('div', { class: 'pagehead' }, el('h1', {}, F.t)),
      el('div', { class: 'promo' },
        el('div', { class: 'fees' }, el('p', { class: 'lede' }, F.lede), dl([[F.share, F.shareV], [F.term, F.termV], [F.from, F.fromV], [F.how, F.howV]])),
        card),
      el('ol', { class: 'fsteps across' }, F.steps.map(([h, t], i) => el('li', { style: `--i:${i}` }, el('i', {}, String(i + 1)), el('div', {}, el('b', {}, h), el('span', {}, t))))),
      el('section', { class: 'pfaq', id: 'faq' }, el('h2', {}, F.faq),
        el('div', { class: 'faq' }, F.qa.map(([q, a]) => el('details', { class: 'qa' }, el('summary', {}, q), el('div', { class: 'qin' }, a.map(x => Array.isArray(x) ? el('ul', {}, x.map(y => el('li', {}, y))) : el('p', {}, x)))))),
        el('p', { class: 'fpartner' }, F.partner, ' ', el('a', { class: 'more', href: A.GUILD_SITE + 'guild.html#g5', target: '_blank', rel: 'noopener' }, F.guild, icon('ext', 13)))));
    await load(); draw();
    /* 数字随链上的订单变：页面开着时每分钟重读一次，切回来时也读一次；没变就不重画 */
    const refresh = async () => { if (document.hidden || !acct || !mine) return; const was = JSON.stringify(mine); await load(); if (JSON.stringify(mine) !== was) draw(); };
    setInterval(refresh, 60000);
    document.addEventListener('visibilitychange', refresh);
  }

  /* ---------- Eravon 带回地址证明的那一页：登录着发起验证的那个账号，才把签名交给服务器 ---------- */
  /* 联系客服：登录的在站内发消息，也可以写信。没配站内客服的站只写邮箱 */
  async function pageSupport() {
    const box = $('#support'), U = S.sup;
    try { await A.loadCatalog(); } catch (e) { return fail(box); }
    const C = A.CONF.support || {}, mail = C.email || 'kaptonia@tuta.io';
    const row = (k, ...v) => el('div', { class: 'row' }, el('span', { class: 'k' }, k), el('span', { class: 'v' }, ...v));
    box.replaceChildren(el('div', { class: 'pagehead' }, el('h1', {}, U.t)), el('div', { class: 'stack' }, el('p', {}, U.lede),
      el('div', { class: 'box' }, C.ai ? row(S.hp.ai, el('button', { type: 'button', class: 'btn sm primary', id: 'sup-ai', onclick: () => A.help.open('ai') }, S.hp.ai)) : null,
        C.chat ? row(U.chat, el('button', { type: 'button', class: 'btn sm primary', id: 'sup-chat', onclick: () => A.help.open('man') }, U.send)) : null,
        row(U.mail, el('a', { href: 'mailto:' + mail, dir: 'ltr', id: 'sup-mail' }, mail), el('button', { type: 'button', class: 'mini', 'aria-label': S.copyV, title: S.copyV, html: ICON.copy, onclick: e => copyText(mail, e.currentTarget) }))),
      el('p', { class: 'note' }, U.judge), el('p', { class: 'note' }, U.safe)));
  }
  /* 从信末的链接来关闭邮箱通知：不用登录，凭链接里的钥。点了才关，预先打开链接的程序碰不到 */
  async function pageMailOff() {
    const box = $('#mailoff'), M = S.nt.ml, key = (/t=([0-9a-f]{40})/.exec(location.hash) || [])[1];
    const show = (good, t, p, ...btns) => box.replaceChildren(el('div', { class: 'paid' }, el('div', { class: 'pmark' + (good ? ' ok' : ''), html: good ? ICON.check : ICON.clock }), el('h1', {}, t), el('p', { class: 'hint center' }, p), el('div', { class: 'acts' }, btns)));
    const home = () => el('a', { class: 'btn', href: 'me.html#notify' }, S.nt.k);
    if (!key) return show(false, M.offStale, M.offStaleP, home());
    const off = el('button', { type: 'button', class: 'btn primary', id: 'mail-off', onclick: async () => {
      off.disabled = true;
      try { await A.api('POST', '/mail/off?t=' + key, {}); show(true, M.offDone, M.offAgain, home()); }
      catch (e) { off.disabled = false; if (e.code === 'E_NOT_FOUND') show(false, M.offStale, M.offStaleP, home()); else toast(e.code === 'E_RATE' ? S.rate : S.netErr); }
    } }, M.offT);
    show(false, M.offT, M.offP, off);
  }
  async function pageProven() {
    const box = $('#proven'), P = S.prove, nonce = qs.get('n') || '', signature = qs.get('eravon_proof') || '', owner = (qs.get('u') || '').toLowerCase();
    const mark = el('div', { class: 'pmark' }), head = el('h1', {}), note = el('p', { class: 'hint center' }), acts = el('div', { class: 'acts' }), box2 = el('div', { class: 'cbox', hidden: true }, isAddr(owner) ? crow(P.acct, owner, { copy: owner }) : null);
    const show = (good, text, sub, ...btns) => { box2.hidden = true; mark.className = 'pmark' + (good ? ' ok' : ''); mark.innerHTML = good ? ICON.check : ICON.clock; head.textContent = text; note.textContent = sub || ''; note.hidden = !sub; acts.replaceChildren(...btns); };
    const orders = () => el('a', { class: 'btn primary', href: 'orders.html' }, S.goOrders);
    box.replaceChildren(el('div', { class: 'paid' }, mark, head, box2, note, acts));
    const send = async () => {
      show(false, P.busy);
      const me = await A.me();
      /* 登录的不是发起验证的账号：不交，请人登录那一个。服务器那头也照此拒收 */
      if (!me || me.address !== owner) {
        show(false, P.who, P.notMine, el('button', { type: 'button', class: 'btn', onclick: e => copyText(location.href, e.currentTarget) }, P.copyPage), A.appKey() || '', el('button', { type: 'button', class: 'btn primary', onclick: async () => { if (me) await A.logout(); A.openLogin(send); } }, me ? P.other : S.login));
        box2.hidden = false; return;
      }
      try {
        const got = await A.api('POST', '/proofs', { nonce, signature });
        history.replaceState(null, '', location.pathname);
        if (await A.handTo('prove:' + nonce)) return A.closeTab(() => box.replaceChildren(tabDone()));
        if (got.replaced) show(true, S.kc.done, S.kc.doneP, el('a', { class: 'btn primary', href: 'seller-shop.html#account' }, S.kc.shop));
        else show(true, P.done, P.back, orders());
      } catch (e) {
        if (e.code === 'E_AUTH') return send();
        if (['E_NOT_FOUND', 'E_FORM', 'E_FORBIDDEN', 'E_TAKEN'].includes(e.code)) show(false, P.bad, e.code === 'E_TAKEN' ? P.taken : P.stale, orders());
        else show(false, P.bad, e.code === 'E_RATE' ? S.rate : S.netErr, el('button', { type: 'button', class: 'btn primary', onclick: send }, P.retry));
      }
    };
    if (!nonce || !signature || !isAddr(owner)) return show(false, P.bad, P.stale, orders());
    send();
  }

  /* ---------- Eravon 带回登录签名的那一页：只有发起登录的浏览器换得到登录 ---------- */
  async function pageSignin() {
    const box = $('#signin'), V = S.lg.ev, nonce = qs.get('n') || '', signature = qs.get('eravon_proof') || '', address = qs.get('eravon_address') || '';
    const mark = el('div', { class: 'pmark' }), head = el('h1', {}), note = el('p', { class: 'hint center' }), acts = el('div', { class: 'acts' }), who = el('div', { class: 'cbox', hidden: true });
    const show = (good, text, sub, ...btns) => { who.hidden = true; mark.className = 'pmark' + (good ? ' ok' : ''); mark.innerHTML = good ? ICON.check : ICON.clock; head.textContent = text; note.textContent = sub || ''; note.hidden = !sub; acts.replaceChildren(...btns); };
    const signed = (acct, to) => { show(true, V.done, V.doneSub, el('a', { class: 'btn primary', href: to || 'index.html' }, S.goOn)); who.replaceChildren(crow(S.prove.acct, acct.address, { copy: acct.address })); who.hidden = false; };
    const again = () => el('button', { type: 'button', class: 'btn primary', onclick: () => A.openLogin(a => signed(a)) }, S.login);
    box.replaceChildren(el('div', { class: 'paid' }, mark, head, who, note, acts));
    /* 从钱包 app 里跳回来的：凭这个浏览器里的秘密领走登录或绑定，再回到原来那一页 */
    if (qs.get('phone')) {
      const to = store.get('phoneBack', ''), safe = /^\/(?!\/)/.test(to) ? to : 'index.html'; show(false, V.busy);
      const home = () => { store.del('phoneBack'); location.replace(safe); }, c = qs.get('c') || '';
      try {
        const r = store.get('phone', null) ? await A.phoneTake(/^\d{6}$/.test(c) ? c : undefined) : null;
        if (r && r.code) { show(false, S.lg.ph.codeT, S.lg.ph.codeS); return acts.replaceWith(...A.phoneCode(home, () => show(false, V.stale, '', again()))); }
        if (r || !store.get('phone', null) && A.session.token) return home();
      } catch (e) { }
      return show(false, V.stale, '', again());
    }
    const send = async () => {
      show(false, V.busy);
      try {
        const r = await A.eravonFinish(nonce, address, signature, qs.get('eravon_seat'));
        history.replaceState(null, '', location.pathname); /* 签名不留在地址栏里 */
        if (await A.handTo('sign:' + nonce)) return A.closeTab(() => box.replaceChildren(tabDone()));
        if (r.bound) { show(!r.had, r.had ? S.bd.hadT : S.bd.done, r.had ? S.bd.had : S.bd.doneSub, el('a', { class: 'btn primary', href: r.to }, S.goOn)); who.replaceChildren(crow(S.bd.addr, r.bound, { copy: r.bound })); who.hidden = false; return; }
        signed(r.acct, r.to);
        if (r.reset || r.acct.askPassword) A.openPassword(r.acct, r.reset, () => { });
      } catch (e) {
        if (e.code === 'E_OTHER') show(false, V.other, V.otherSub, el('button', { type: 'button', class: 'btn', onclick: ev => copyText(location.href, ev.currentTarget) }, S.prove.copyPage), A.appKey() || '');
        else if (e.code === 'E_TAKEN') show(false, S.prove.bad, S.prove.taken);
        else if (['E_NOT_FOUND', 'E_FORM', 'E_FORBIDDEN', 'E_REPLACED'].includes(e.code)) show(false, V.bad, e.code === 'E_REPLACED' ? S.kc.used : e.code === 'E_FORBIDDEN' ? V.sig : V.stale, again());
        else show(false, V.bad, e.code === 'E_RATE' ? S.rate : S.netErr, el('button', { type: 'button', class: 'btn primary', onclick: send }, S.prove.retry));
      }
    };
    if (nonce && signature && isAddr(address)) return send();
    const acct = await A.me(); if (acct) return signed(acct);
    /* 直接打开这一页的：还没有开始登录，不说失败。带着残缺参数来的才是链接坏了。在别的标签页里登录好的，这里随即跟上 */
    location.search.length > 1 ? show(false, V.bad, V.stale, again()) : show(false, S.loginT, '', again());
    const late = async () => { if (!A.session.token) return; const a = await A.me(true); if (!a) return; removeEventListener('storage', late); document.removeEventListener('visibilitychange', late); signed(a); };
    addEventListener('storage', late); document.addEventListener('visibilitychange', late);
  }

  /* ---------- 付完回跳页：Eravon 带回订单地址、链号与状态 ---------- */
  async function pagePaid() {
    const box = $('#paid');
    try { await A.loadCatalog(); } catch (e) { return fail(box); }
    const it = A.itemOf(qs.get('id')) || null;
    /* 点付款键时记在本机的那几项：买的是哪一种、几件、第几期。报价单不在目录里，标题与金额也取自这里 */
    const paying = (m => m && m.item === qs.get('id') ? m : null)(store.get('paying', null)), pm = it ? null : paying;
    const st = qs.get('eravon_status'), order = (qs.get('eravon_order') || '').toLowerCase(), chain = +(qs.get('eravon_chain') || 0);
    const ok = (st === 'opened' || st === 'paid') && isAddr(order) && A.CAT.chains.some(c => c.id === chain);
    /* 一次买几件：Eravon 把这一批各单的地址一并带回（eravon_orders）；不认件数的旧版一次只带回一单，余下的在这一页接着付 */
    const batch = [...new Set((qs.get('eravon_orders') || order).toLowerCase().split(',').filter(isAddr))].slice(0, 10);
    /* 回执只在这一页用一次：读进来就从地址栏拿掉。哪台浏览器打开的回跳页都照交，由服务器按链上的款核 */
    const kept_ = store.get('pending', []).find(x => x.order === order && x.receipt), fresh = A.CAT.sample ? '' : (qs.get('eravon_receipt') || ''), receipt = fresh || (A.CAT.sample || !kept_ || kept_.told ? '' : kept_.receipt);
    if (fresh) { const u = new URL(location.href); u.searchParams.delete('eravon_receipt'); history.replaceState(null, '', u); }
    const want = it && paying && paying.count > 1 ? paying.count : 1;
    let paidN = batch.length;
    /* 只有本机发起的付款回跳才记进本机订单 */
    const mine = ok && (it || pm) && qs.get('t') === A.payToken();
    if (mine) {
      let p = store.get('pending', []);
      for (const o of batch.slice().reverse()) {
        const was = p.find(x => x.order === o); p = p.filter(x => x !== was);
        p.unshift(Object.assign(it ? { order: o, chain, item: it.id, title: (paying && paying.title) || it.title, image: it.images[0] ? it.images[0].sha256 : null, seller: it.seller, price: (paying && paying.price) || it.phases[0].price }
          : { order: o, chain, item: pm.item, title: pm.title, image: null, seller: pm.seller, price: pm.price, quote: true }, { at: new Date().toISOString() }, paying && paying.stage ? { stage: paying.stage, stages: paying.stages } : {}, was || {}, receipt ? { receipt } : {}));
      }
      store.set('pending', p.slice(0, 50));
      /* 原来那一页还在等：把结果交给它，这一页关掉 */
      if (fresh && await A.handTo('pay:' + qs.get('id'), location.href)) return A.closeTab(() => box.replaceChildren(tabDone()));
      if (want > 1) { const done = [...new Set([...(paying.done || []), ...batch])]; paidN = done.length; store.set('paying', paidN >= want ? null : Object.assign({}, paying, { done })); }
    }
    const restLink = it && want > paidN ? (((paying && paying.part && (it.parts || []).find(p => p.id === paying.part) || it.phases[0]).listings.find(l => l.chain === chain) || {}).payLink || null) : null;
    /* 标题说的是链上读到的，不是回跳链接自称的。读不到链时才用 Eravon 带回的状态，并注明未能核对 */
    const mark = el('div', { class: 'pmark' }), head = el('h1', {}), note = el('p', { class: 'hint center' });
    const show = (good, text, sub) => { mark.className = 'pmark' + (good ? ' ok' : ''); mark.innerHTML = good ? ICON.check : ICON.clock; head.textContent = text; note.textContent = sub || ''; note.hidden = !sub; };
    const steps = on => $$('.nextstep', box).forEach(x => { x.hidden = !on; });
    /* 回来时没有带上是哪一单（例如从钱包按「返回」）：不下「尚未付款」的结论，请他去「我的订单」看 */
    const claimed = () => !st ? show(false, S.st_lost, S.lostS) : show(ok, ok ? (st === 'opened' ? S.st_opened : S.st_paid) : S.st_none, ok && !A.CAT.sample ? S.unchecked : '');
    /* 这一批各单付的是什么：服务器按回执里的条款答复，与链上一致；答复之前先用点付款时记下的 */
    let sold = batch.map(o => ({ order: o, title: (paying && paying.title) || (it ? L(it, 'title') : ''), price: (paying && paying.price) || (it ? it.phases[0].price : ''), stage: paying && paying.stage, stages: paying && paying.stages }));
    const sum = l => String(+l.reduce((a, x) => a + Number(x), 0).toFixed(6));
    const what = el('div', {}), drawWhat = () => {
      const f = sold[0]; if (!f || !f.title) return what.replaceChildren();
      const n = Math.max(sold.length, 1), part = it && (it.parts || []).find(p => p.title === f.title), pic = part && part.pic && it.images[part.pic - 1] || (it && it.images[0]), src = f.image || (pic && pic.sha256) || null;
      what.replaceChildren(el(it ? 'a' : 'div', { class: 'oitem', href: it ? 'item.html?id=' + it.id : null }, src ? el('img', { src: imgSha(src, 480), alt: '' }) : el('span', { class: 'noimg' }, icon('box', 24)),
        el('div', { class: 'ot' }, el('b', {}, f.title), el('span', { class: 'faint' }, [it ? shopOf(sellerOf(it)).nickname : S.of.btn, f.stages > 1 ? S.stageOf(f.stage, f.stages) : null, n > 1 ? `${num(f.price)} USDC × ${n}` : null].filter(Boolean).join(S.sep))),
        el('div', { class: 'price' }, el('b', {}, num(sum(sold.map(x => x.price || 0)))), el('small', {}, 'USDC'))));
    };
    let back = 0;
    if (ok && !A.CAT.sample && window.AMVerify) {
      show(false, S.reading);
      let n = 0;
      const look = async () => {
        const cs = await Promise.all(batch.map(o => window.AMVerify.order(A.CAT, A.CONF, chain, o).catch(() => null))), c = cs[0], due = i => Number((sold[i] || {}).price) || 0;
        const at = cs.map((x, i) => !x ? null : x.phase >= 1 ? 'on' : x.balance > 0 && x.balance >= due(i) ? 'paid' : x.balance > 0 ? 'part' : 'none');
        if (at.some(x => x == null)) { if (n === 0) claimed(); }
        else if (cs.every(x => x.ended) && (cs.every(x => x.ended === 4) || ++back >= 3)) { show(true, S.cause[c.ended]); $$('.rcline', box).forEach(x => { x.hidden = true; }); return steps(false); }
        else if (at.every(x => x === 'on')) { show(true, c.status === 'closed' ? S.outShort[c.outcome] : S.stLine[c.status]); steps(c.status !== 'closed'); }
        else if (at.every(x => x === 'on' || x === 'paid')) { show(true, S.st_paid, S.paidSeen(num(sum(cs.filter((x, i) => at[i] === 'paid').map(x => x.balance))))); steps(true); }
        else { const got = Number(sum(cs.map(x => x.balance || 0))), all = Number(sum(batch.map((o, i) => due(i)))); show(false, S.st_none, got > 0 && got < all ? S.payPart(num(String(got)), A.numUp(all - got)) : S.paidNot); steps(false); }
        /* 到账与开案之前接着看，至多两分钟 */
        if (++n < 60 && !at.every(x => x === 'on')) setTimeout(look, 2000);
      };
      setTimeout(look);
    } else claimed();
    const told = l => {
      const by = batch.map(o => l.find(x => x.order === o)).filter(Boolean);
      if (by.length) { sold = by.concat(sold.filter(x => !by.some(y => y.order === x.order))); drawWhat(); }
      if (by.length && (mine || !it && !pm && qs.get('t') === A.payToken())) notePending(by, receipt);
      markTold(l.filter(x => x.state === 'told').map(x => x.order));
    };
    drawWhat();
    box.replaceChildren(el('div', { class: 'paid' },
      mark, head, note, receipt ? receiptLine(receipt, told) : ok && st === 'paid' && !A.CAT.sample ? toldLine(order, () => location.assign('orders.html')) : null,
      what,
      ok ? el('div', { class: 'cbox' }, crow(S.network, netName(chain), { mono: false }), batch.map(o => crow(S.orderAddr, o, { copy: o, link: scan('address', o, chain) })),
        want > 1 ? crow(S.qty, S.paidOf(Math.min(paidN, want), want), { mono: false }) : null) : null,
      ok && it && it.delivery === 'digital' ? el('div', { class: 'nextstep', id: 'digstep' }, el('b', {}, S.digT), el('p', {}, S.digNext), isIOS ? null : el('a', { class: 'btn sm toeravon', href: 'eravon://', onclick: e => { if (A.CAT.sample) { e.preventDefault(); toast(S.sampleOpen); } } }, S.toEravon)) : null,
      ok && A.needsAddr(it, pm && pm.digital ? 'digital' : !it) ? el('div', { class: 'nextstep', id: 'addrstep' }, el('b', {}, S.addrT), el('p', {}, S.addrNext),
        el('span', { class: 'pkjoin' }, isIOS ? null : el('a', { class: 'btn sm toeravon', href: 'eravon://', onclick: e => { if (A.CAT.sample) { e.preventDefault(); toast(S.sampleOpen); } } }, S.toEravon),
          A.aiKey(() => orderAI({ order: batch[0], orders: batch, chain }, ['addr'])))) : null,
      qs.get('t') !== A.payToken() && A.appKey() ? el('div', { class: 'acts' }, A.appKey()) : null,
      el('div', { class: 'acts' }, restLink && !A.locked() ? el('a', { class: 'btn primary', id: 'payrest', href: A.payHref(restLink, it.id, want - paidN, A.needsAddr(it)) }, S.payRest(want - paidN)) : null,
        el('a', { class: 'btn' + (restLink && !A.locked() ? '' : ' primary'), href: 'orders.html' }, S.goOrders), el('a', { class: 'btn', href: 'index.html' }, S.goOn))));
  }
  /* 结果已交给原来那一页，而浏览器不让这一页自己关 */
  const tabDone = () => el('div', { class: 'paid', id: 'tabdone' }, el('div', { class: 'pmark ok', html: ICON.check }), el('h1', {}, S.tabDone), el('p', { class: 'hint center' }, S.tabDoneSub));

  /* ---------- 上架页 ---------- */
  const hex = buf => [...new Uint8Array(buf)].map(b => b.toString(16).padStart(2, '0')).join('');
  const sha256 = async u8 => hex(await crypto.subtle.digest('SHA-256', u8));
  /* 长边缩到 1600 像素，重新编码成 JPEG(质量 0.82)；重新编码即去掉照片里的拍摄信息(含定位) */
  async function shrink(file) {
    const bmp = await createImageBitmap(file, { imageOrientation: 'from-image' });
    const k = Math.min(1, 1600 / Math.max(bmp.width, bmp.height)), w = Math.round(bmp.width * k), h = Math.round(bmp.height * k);
    const cv = document.createElement('canvas'); cv.width = w; cv.height = h;
    const cx = cv.getContext('2d'); cx.fillStyle = '#fff'; cx.fillRect(0, 0, w, h); cx.drawImage(bmp, 0, 0, w, h);
    const blob = await new Promise(r => cv.toBlob(r, 'image/jpeg', 0.82));
    const u8 = new Uint8Array(await blob.arrayBuffer());
    return { u8, sha: await sha256(u8), url: URL.createObjectURL(blob), w, h };
  }
  A.shrink = shrink;
  const newItemId = () => { const a = new Uint8Array(10); crypto.getRandomValues(a); return [...a].map(b => 'abcdefghijklmnopqrstuvwxyz0123456789'[b % 36]).join(''); };
  /* 发货地的选择器：一个可搜的列表，「不设置」之下是国内省份与全部国家或地区。值是地点码，空串是不设置 */
  A.placePicker = placePicker;
  function placePicker(id) {
    let v = '';
    const btn = el('button', { type: 'button', class: 'inp sel pick', id });
    const paint = () => { btn.textContent = v ? A.placeName(v) : S.fromNone; btn.classList.toggle('unset', !v); btn.dataset.v = v; };
    const wrap = A.gd.placeList({ id, value: () => v, none: S.fromNone, specials: ['CN'], btn, onpick: x => { v = x; paint(); wrap.dispatchEvent(new Event('change', { bubbles: true })); } });
    paint();
    return { el: wrap, get value() { return v; }, set value(x) { v = x || ''; paint(); } };
  }
  async function pageSell() {
    const f = $('#sellform');
    try { await A.loadCatalog(); } catch (e) { return fail($('.sell')); }
    await A.me();
    const CAT = A.CAT, GD = A.gd, GT = GD.T;
    /* 修改与续期沿用原商品号，「复制一件」另取一个号；三样都带出原内容。原内容向服务器要：不在售、没通过审核的也有 */
    const mode = ['edit', 'renew', 'copy'].find(k => qs.get(k)) || null; let was = null;
    if (mode) { if (!A.session.account) return sellerLogin($('.sell').parentElement, S.gsl.title[mode]); try { was = await A.api('GET', '/me/items/' + encodeURIComponent(qs.get(mode))); } catch (e) { return $('.sell').replaceWith(emptyState(e.code === 'E_NOT_FOUND' ? S.gsl.gone : S.netErr, null, el('a', { class: 'btn', href: 'seller-items.html' }, S.zItems))); } }
    let itemId = was && mode !== 'copy' ? was.item : newItemId(), packed = false;
    const how = { get value() { return $('input[name=how]:checked', f).value; }, set value(v) { $$('input[name=how]', f).forEach(i => { i.checked = i.value === v; }); } };
    const imgs = [], sel = $('#f-ref');
    const fromPick = placePicker('f-from'); $('#f-fromslot').replaceWith(fromPick.el);
    sel.append(...CAT.referrers.map(r => el('option', { value: r.address }, `${L(r, 'name') || short(r.address)} · ${short(r.address)}`)));
    /* 账号经谁的链接来的。是行会名单里的中间人：固定选它，写进标记块。是推广人：不写进商品，也不在这里出；
       服务器按账号的记录认推广人。登录之后才知道，所以生成商品包之前再看一遍 */
    const cameBy = () => (A.REC && A.REC.referredBy) || '';
    const refField = sel.closest('.field');
    const paintRef = () => {
      const by = cameBy(), formal = CAT.referrers.some(r => r.address === by);
      sel.disabled = formal; if (formal) sel.value = by;
      if (isAddr(by) && !formal) sel.value = '';
      /* 经链接来的已经定了，名单里一位都没有的无从选：两样都不出这一栏。推广人写在「我的」里 */
      refField.hidden = isAddr(by) || !CAT.referrers.length;
    };
    paintRef();
    $('#f-cat').append(...CAT.categories.map(c => el('optgroup', { label: c.label }, c.subs.map(s => el('option', { value: c.id + '/' + s.id }, s.label)))));
    /* 报价：从一条代购请求过来时，带着它的编号、链接与规格；这一版限购一件、不进目录，图片可以不放 */
    const quoting = (() => { const ref = mode ? null : qs.get('quote'), q = ref ? A.draft.get('quote') : null; return q && q.ref === ref && (q.link || q.parcel || (q.links && q.links.length)) ? q : null; })();
    /* 带着请求编号来、却没有那条请求的内容（换了标签页或账号）：不变成普通上架，请人回会话里重点「报价」 */
    if (!quoting && qs.get('quote')) { $('main').replaceChildren(emptyState(S.quoteGone, S.quoteGoneSub, el('a', { class: 'btn primary', href: 'seller-messages.html' }, S.quoteBack))); return; }
    /* 这一页的内容是给打开它的账号的：中途换了账号，生成商品包之前重新读 */
    const openedBy = A.session.account ? A.session.account.address : null;
    /* 报价的链接（请求可带几条）与收货地；收货地在海外时多一组：报价方式、运费、重量、含税 */
    const BU = A.bu, U = BU.T, parcel = quoting && quoting.parcel ? quoting.parcel : null;
    const asked = quoting && !parcel ? BU.reqLinks(quoting) : [];
    /* 这张报价包含请求里的哪几件：已经报过的不再勾。寄往海外的先勾一件，一件一张货款单，之后合箱寄 */
    const quotedUrls = new Set((quoting && quoting.done) || []), covered = new Set();
    if (quoting && !parcel) { try { const r = await A.api('GET', '/quotes?ref=' + quoting.ref), up = r.quotes.filter(q => q.onSale || q.order || q.paid); up.forEach(q => (q.covers || []).forEach(n => covered.add(n - 1))); up.filter(q => q.source && !q.covers).forEach(q => [q.source.url, ...(q.source.more || []).map(m => m.url)].forEach(u => quotedUrls.add(u))); } catch (e) { } }
    /* 没有链接的几件：报过价的来源链接里，不属于请求里任何一条的，就是替它们找到的 */
    let foundN = covered.size ? 0 : [...quotedUrls].filter(u => !asked.some(l => l.url === u)).length;
    const quotedItem = new Map(asked.map((l, i) => [i, covered.has(i) || (l.url ? quotedUrls.has(l.url) : foundN > 0 && !!foundN--)]));
    const chosen = new Set(); { const todo = asked.map((l, i) => i).filter(i => !quotedItem.get(i)); const from = todo.length ? todo : asked.map((l, i) => i); (quoting && quoting.country && quoting.country !== 'CN' ? from.slice(0, 1) : from).forEach(i => chosen.add(i)); }
    const qLinks = asked.filter((l, i) => chosen.has(i));
    const abroad = quoting && quoting.country && quoting.country !== 'CN' ? quoting.country : null;
    /* 隐私：买家在请求里勾的。商品信息不公开的，商品说明只以哈希上链；自己的商品由卖家先同意「买家要求即可」 */
    const wish = (quoting && quoting.private) || {}, hide = !!wish.goods;
    const askRuling = el('input', { type: 'checkbox', id: 'f-ruling' }); askRuling.checked = was ? was.ruling === 'ask' : true;
    const askRow = el('label', { class: 'pvopt', id: 'fw-ruling' }, askRuling, el('span', {}, el('b', {}, A.pv.T.sell.ask)));
    const endQuote = () => { A.draft.del('quote'); location.href = 'sell.html'; };
    /* 货源：自有，或代购。代购要来源链接（平台按链接认）、可填平台标价、勾选承诺交付的凭证 */
    const G = S.src, PROOFS = ['waybill', 'invoice', 'serial', 'record'];
    const kindSel = el('select', { class: 'sel', id: 'f-kind' }, el('option', { value: 'own' }, G.kOwn), el('option', { value: 'buy' }, G.kBuy));
    const srcIn = el('input', { class: 'inp', id: 'f-src', placeholder: G.linkPh, spellcheck: 'false', autocomplete: 'off' });
    const platTag = el('span', { class: 'plattag', hidden: true });
    const srcPrice = el('input', { class: 'inp', id: 'f-srcprice', inputmode: 'decimal', placeholder: '1899' });
    const proofBox = el('div', { class: 'netcks', id: 'f-proofs' }, PROOFS.map(k => el('label', { class: 'netck' }, el('input', { type: 'checkbox', value: k }), G.proof[k])));
    const c2c = el('p', { class: 'hint', hidden: true }, G.c2cHint);
    let moreLinks = qLinks.slice(1).map(l => l.url).filter(Boolean);
    const moreHost = el('div', { class: 'links', id: 'f-more' });
    const drawMore = () => moreHost.replaceChildren(...(moreLinks.length ? [el('div', { class: 'lab' }, el('span', {}, S.ag.moreLinksK)), ...moreLinks.map(u => el('div', { class: 'linkbox' },
      el('span', { class: 'plattag' }, A.platName((A.platformOfUrl(u) || {}).id || 'other')), el('a', { class: 'mono', href: u, target: '_blank', rel: 'noopener noreferrer nofollow' }, u),
      el('button', { type: 'button', class: 'linkbtn', onclick: () => { moreLinks = moreLinks.filter(x => x !== u); drawMore(); upd(); } }, S.ag.removeLink)))] : []));
    drawMore();
    const findHint = el('p', { class: 'hint', hidden: true }, U.findSrc);
    const linkField = el('div', { class: 'field' }, el('div', { class: 'lab' }, el('label', { for: 'f-src' }, G.link), platTag), srcIn, findHint, el('div', { class: 'err', 'data-for': 'src' }), moreHost);
    const priceField = el('div', { class: 'field' }, el('label', { for: 'f-srcprice' }, G.priceL), srcPrice, el('div', { class: 'err', 'data-for': 'srcprice' }));
    const srcMore = el('div', { id: 'fw-src', class: 'srcmore', hidden: true },
      linkField,
      el('div', { class: 'grid2' },
        priceField,
        el('div', { class: 'field' }, el('div', { class: 'lab' }, el('span', {}, G.proofsL)), proofBox, el('div', { class: 'err', 'data-for': 'proofs' }))),
      c2c);
    const kindLab = el('label', { for: 'f-kind' }, G.kind);
    $('#f-source').append(kindLab, kindSel, srcMore);
    const AG = S.ag, stageSel = el('select', { class: 'sel', id: 'f-stage' }, (parcel ? ['freight'] : ['goods', 'all']).map(k => el('option', { value: k }, AG.stage[k])));
    const freightIn = el('input', { class: 'inp', id: 'f-freight', inputmode: 'decimal', placeholder: '260' });
    const weightIn = el('input', { class: 'inp', id: 'f-weight', inputmode: 'decimal', placeholder: '2.4' });
    const dutyCk = el('input', { type: 'checkbox', id: 'f-duty' });
    const freightF = el('div', { class: 'field' }, el('label', { for: 'f-freight' }, AG.freightL), freightIn, el('div', { class: 'err', 'data-for': 'freight' }));
    const weightF = el('div', { class: 'field' }, el('label', { for: 'f-weight' }, AG.weightL), weightIn, el('div', { class: 'err', 'data-for': 'weight' }));
    const dutySay = GD.dutyNote('f-qdutynote', 'qdutynote', () => upd()), dutyF = el('div', { class: 'dutybox' }, el('label', { class: 'netck' }, dutyCk, AG.dutyL), dutySay.el);
    const paintDuty = () => { dutySay.hidden = !dutyCk.checked; }; dutyCk.addEventListener('change', paintDuty); paintDuty();
    const one = (id, label, input) => el('div', { class: 'field' }, el('label', { for: input.id }, label), input, el('div', { class: 'err', 'data-for': id }));
    /* 货款单：写明将来开运费单的运价、有效期与免费仓储天数。运费表里有这个目的地的就从表里带出，也可以手动填 */
    const mineAg = (A.session.account && A.session.account.agent) || {}, myRows = abroad ? BU.ratesFor(mineAg.terms, abroad) : [];
    const inpD = (id, v, ph) => el('input', { class: 'inp', id, inputmode: 'decimal', value: v == null ? '' : v, placeholder: ph || '' });
    const rateSel = el('select', { class: 'sel', id: 'f-ratesel' }, myRows.map((r, i) => el('option', { value: i }, BU.rateLine(r.rate))), el('option', { value: 'x' }, U.custom));
    const rCh = el('select', { class: 'sel', id: 'f-rch' }, ['express', 'post', 'line'].map(k => el('option', { value: k }, U.channel[k])));
    const rF = inpD('f-rfirst', null, '0.5'), rFP = inpD('f-rfirstp', null, '17'), rS = inpD('f-rstep', null, '0.5'), rSP = inpD('f-rstepp', null, '6.5'), rV = inpD('f-rvol', null, U.volPh);
    const unitU = x => el('div', { class: 'unit' }, x, el('em', {}, 'USDC'));
    const rateMore = el('div', { class: 'ratemore' }, el('div', { class: 'grid2' }, el('div', { class: 'field' }, el('label', { for: 'f-rch' }, U.chL), rCh), el('div', { class: 'field' }, el('label', { for: 'f-rvol' }, U.volL), rV)),
      el('div', { class: 'grid2' }, el('div', { class: 'field' }, el('label', { for: 'f-rfirst' }, U.firstL), rF), el('div', { class: 'field' }, el('label', { for: 'f-rfirstp' }, U.firstPL), unitU(rFP)), el('div', { class: 'field' }, el('label', { for: 'f-rstep' }, U.stepL2), rS), el('div', { class: 'field' }, el('label', { for: 'f-rstepp' }, U.stepPL), unitU(rSP))));
    const day = n => new Date(Date.now() + n * 864e5).toISOString().slice(0, 10);
    const storeIn = el('input', { class: 'inp', id: 'f-store', type: 'number', min: 7, max: 365, step: 1, value: Math.max(7, (mineAg.ship && mineAg.ship.storage) || 30) });
    const untilIn = el('input', { class: 'inp', id: 'f-until', type: 'date', value: day(+storeIn.value + 60) });
    const goodsF = el('div', { class: 'ratebox', id: 'fw-rate' }, el('div', { class: 'field' }, el('label', { for: 'f-ratesel' }, U.qRate), rateSel, el('div', { class: 'err', 'data-for': 'rate' }), el('p', { class: 'hint' }, U.qRateHint)), rateMore,
      el('div', { class: 'grid2' }, one('store', U.qStore + S.inDays, storeIn), one('until', U.qUntil, untilIn)));
    const paintRate = () => { rateMore.hidden = rateSel.value !== 'x'; };
    rateSel.value = myRows.length ? '0' : 'x'; if (!myRows.length) rateSel.hidden = true; rateSel.addEventListener('change', paintRate); paintRate();
    const readRate = () => {
      if (rateSel.value !== 'x') return myRows[+rateSel.value].rate;
      const W2 = /^\d{1,3}(\.\d{1,3})?$/, v = x => x.value.trim(), g = x => Math.round(+v(x) * 1000), vol = v(rV);
      if (![rF, rS].every(x => W2.test(v(x)) && g(x) > 0) || ![rFP, rSP].every(x => BU.MONEY.test(v(x))) || (vol && !(/^\d{4,5}$/.test(vol) && +vol >= 1000 && +vol <= 20000))) return null;
      return { channel: rCh.value, first: g(rF), firstPrice: v(rFP), step: g(rS), stepPrice: v(rSP), volume: vol ? +vol : null };
    };
    /* 运费单：一个包裹的。实际重量先按入库重量合计带出；运价带体积重的再看箱子尺寸；应收运费按约定运价算好，填进价格 */
    const pw = inpD('f-pw', parcel ? String(parcel.orders.reduce((a, o) => a + o.weight, 0) / 1000) : ''), dim = [0, 1, 2].map(i => el('input', { class: 'inp', id: 'f-box' + i, inputmode: 'decimal', placeholder: U.pBoxPh[i], 'aria-label': U.pBoxPh[i] }));
    const pRates = parcel ? parcel.orders.map(o => o.rate).filter(Boolean) : [], today = day(0), lapsed = pRates.some(r => r.until && r.until < today);
    const vols = pRates.map(r => r.volume).filter(Boolean);
    const charged = () => {
      const w = pw.value.trim(); if (!(/^\d{1,4}(\.\d{1,3})?$/.test(w) && +w > 0)) return null;
      let g = Math.round(+w * 1000); const v = dim.map(x => x.value.trim());
      if (v.some(Boolean)) { if (!v.every(x => /^\d{1,3}(\.\d)?$/.test(x) && +x > 0)) return null; if (vols.length) g = Math.max(g, Math.ceil(v.reduce((a, x) => a * +x, 1) / Math.min(...vols) * 1000)); }
      return g;
    };
    const dueOf = g => pRates.length && !lapsed ? Math.max(...pRates.map(r => BU.cost(r, g))) : null;
    const chargeEl = el('p', { class: 'hint', id: 'f-charge' });
    const paintCharge = fill => { const g = charged(), due = g ? dueOf(g) : null; chargeEl.textContent = g == null ? '' : due == null ? `${AG.weightK} ${BU.kg(g)}${lapsed ? S.sep + U.agreedOff : ''}` : U.pCharge(BU.kg(g), num(BU.usdc(due))); if (fill && due != null) $('#f-price').value = BU.usdc(due); if (fill && g) $('#f-name').value = U.freightName(A.ccName(abroad), BU.kg(g)); };
    const parcelF = el('div', { class: 'ratebox', id: 'fw-parcel' },
      parcel ? el('div', { class: 'field' }, el('div', { class: 'lab' }, el('span', {}, U.inside)), el('ul', { class: 'inbox' }, parcel.orders.map(o => el('li', {}, el('span', {}, o.title), el('small', {}, BU.kg(o.weight)))))) : null,
      el('div', { class: 'grid2' }, one('pw', U.pWeight, pw), vols.length ? el('div', { class: 'field' }, el('label', { for: 'f-box0' }, U.pBox), el('div', { class: 'dims' }, dim), el('div', { class: 'err', 'data-for': 'box' })) : null), chargeEl);
    [pw, ...dim].forEach(x => x.addEventListener('input', () => paintCharge(true)));
    const stageLab = el('label', { for: 'f-stage' }, AG.stageL), stageHint = el('p', { class: 'hint' }, AG.abroadSellHint);
    if (abroad) $('#f-source').append(el('div', { id: 'fw-abroad', class: 'srcmore' }, el('div', { class: 'lab' }, el('b', {}, AG.abroadT(A.ccName(abroad)))),
      el('div', { class: 'field', id: 'fw-stage' }, stageLab, stageSel, stageHint), el('div', { class: 'grid2' }, freightF, weightF), goodsF, parcelF, dutyF));
    /* 代购（有来源链接，或寄往海外的运费单）不填交付方式与发货地：货从平台卖家或代购的仓库发出，这一栏换成代购类型。
       自有货源照旧：数字交付没有发货地，这一栏收起，标记块里也不写 ship-from */
    const buyKind = el('input', { class: 'inp', id: 'f-buykind', readonly: true, tabindex: -1 });
    const buyKindF = el('div', { class: 'field', id: 'fw-buykind', hidden: true }, el('label', { for: 'f-buykind' }, AG.buyKindL), buyKind);
    const howF = $('#fw-how'); howF.after(buyKindF);
    /* 演练站：期限可以按分钟计，隔天才到的事几分钟就看得到。正式站没有这一枚 */
    const fast = el('input', { type: 'checkbox', role: 'switch', id: 'f-fast' });
    if (A.CONF.rehearsal) { $('#fw-times').before(el('div', { class: 'field' }, el('label', { class: 'switch' }, fast, el('span', { class: 'knob', 'aria-hidden': 'true' }), GT.fast))); fast.addEventListener('change', () => { syncFrom(); upd(); }); }
    /* 数字商品的交付内容、规格、寄往与运费、店铺条款 */
    const digital = GD.digitalFields(), variants = GD.variantEditor(imgs, () => { syncVar(); upd(); }), freight = GD.freightEditor(() => { retime(); upd(); }, () => fromPick.value || A.pl.region.get());
    /* 交付说明的开头：照这一页填的与公开声明的写。报价时去「做代购」改声明，自己的商品就地改店铺条款 */
    const terms = GD.pubBox(() => previewGoods(), quoting ? el('a', { class: 'linkbtn', id: 'editterms', href: 'seller-agent.html', target: '_blank' }, GT.tEdit) : el('button', { type: 'button', class: 'linkbtn', id: 'editterms', onclick: () => A.needLogin(() => setTerms()) }, GT.tEdit), hide ? { label: A.pv.T.sell.terms, hint: '' } : null);
    if (quoting) { const w = hide ? A.pv.T.sell.note : wish.ruling ? A.pv.T.sell.ruled : null; if (w) f.prepend(el('p', { class: 'pvnote', role: 'note' }, icon('shield', 15), el('span', {}, w))); } else (refField.closest('.grid2, .grid3') || refField).after(el('div', { class: 'field' }, askRow));
    terms.on(() => paintAgain(read()));
    /* 没设过退货条例的：顶上先说，键当场打开设置 */
    const noTerms = d => d.how !== 'digital' && !(d.abroad && d.stage === 'freight') && !!A.session.account && !GD.timed(A.session.account.terms);
    const setTerms = () => GD.termsSheet((A.session.account || {}).terms || null, () => { terms.ask(true); upd(); });
    const firstT = el('div', { class: 'bindrow', id: 'needterms', hidden: true }, el('div', {}, el('span', { class: 'tag warm' }, A.rt.T.unset), el('small', {}, GT.tFirst)), el('button', { type: 'button', class: 'btn sm primary', id: 'setterms', onclick: setTerms }, GT.tSet));
    f.prepend(firstT);
    document.addEventListener('visibilitychange', async () => { if (document.hidden || firstT.hidden) return; await A.me(true); terms.ask(true); upd(); });
    $('#f-digslot').replaceWith(digital.el); $('#f-varslot').append(el('div', { class: 'lab' }, el('span', {}, GT.optT)), variants.el); $('#f-freightslot').append(freight.el); $('#f-termslot').append(terms.el, el('div', { class: 'err', 'data-for': 'terms' }));
    if (quoting) { $('#f-varslot').hidden = true; }
    /* 发货地先填账号所在地。交付与确认期限按发货地到最远收货地的路程给默认值，卖家自己改过的不再动 */
    if (!was && !quoting && A.pl.region.get()) { fromPick.value = A.pl.region.get(); freight.moved(); }
    fromPick.el.addEventListener('change', () => { freight.moved(); retime(); upd(); });
    let ownDays = !!was, ownConf = !!was;
    const farHint = el('p', { class: 'hint farhint', id: 'f-far', hidden: true }); $('#fw-times').after(farHint);
    /* 选中的条款模板（templates 的一套；「网站默认值」是空的一套；修改旧商品没换选时是 null）：没自己改过的期限照它填。货款单的交付期限跟着仓储天数走，不用它 */
    let house = null, tplId = was ? '' : 'site';
    const awayNow = () => { if (quoting) return !!abroad; const w = GD.windowFor(fromPick.value || A.pl.region.get() || 'CN', freight.value.tiers.flatMap(t => t.serves)); return w.confirm === GD.CONFIRM.abroad; };
    const kindNow = () => how.value === 'digital' ? 'digital' : !bought() || quoting ? (awayNow() ? 'abroad' : 'home') : 'home';
    function houseTimes() {
      if (!house || fast.checked) return; const k = kindNow(), D = house.deliver[k], C = house.confirm[k], unit = $('#f-ddu').dataset.u || 'd';
      if (D && !ownDays && !(abroad && stageSel.value === 'goods') && (unit === 'h') === (k === 'digital')) $('#f-dd').value = D;
      if (C && !ownConf) $('#f-cd').value = C;
    }
    function retime() {
      const off = quoting || bought() || how.value === 'digital' || fast.checked || $('#f-phased').checked, dd = $('#f-dd'), cd = $('#f-cd'); if (off) { farHint.hidden = true; houseTimes(); return; }
      const w = GD.windowFor(fromPick.value || A.pl.region.get() || 'CN', freight.value.tiers.flatMap(t => t.serves));
      if (!ownDays) dd.value = w.days; if (!ownConf) cd.value = w.confirm; houseTimes();
      farHint.hidden = !w.to && !w.any; if (farHint.hidden) return;
      const same = +dd.value === w.days && +cd.value === w.confirm;
      farHint.replaceChildren(w.any ? GT.farAny(w.days, w.confirm) : GT.far(A.pl.wordOf(w.to), num(w.km), w.days, w.confirm), ...(same ? [] : [' ', el('button', { type: 'button', class: 'linkbtn', id: 'f-faruse', onclick: () => { ownDays = ownConf = !!house; dd.value = w.days; cd.value = w.confirm; retime(); upd(); } }, GT.farUse)]));
    }
    if (quoting && abroad && !fast.checked) $('#f-cd').value = GD.CONFIRM.abroad;
    $('#f-cd').closest('.field').append(el('p', { class: 'hint', id: 'f-cdhint' }, GT.cdHint));
    GD.centersP().then(() => { retime(); upd(); });
    $('#f-dd').addEventListener('input', () => { ownDays = true; retime(); }); $('#f-cd').addEventListener('input', () => { ownConf = true; retime(); });
    /* 有规格时，价格与限单在规格表里填；分期商品不分规格 */
    function syncVar() {
      const on = variants.on, ph = $('#f-phased').checked;
      $('#f-varslot').hidden = !!quoting || ph; $('#f-phased').closest('.field').hidden = !!quoting || on;
      $('#f-price').closest('.field').hidden = on && !ph; $('#f-limit').closest('.field').hidden = !!quoting || (on && !ph);
    }
    const bought = () => kindSel.value === 'buy' || !!abroad;
    function syncFrom() {
      const b = bought();
      howF.hidden = b; buyKindF.hidden = !b || !!quoting; if (b) how.value = 'physical';
      buyKind.value = abroad ? AG.sc.abroad + S.sep + AG.abroadT(A.ccName(abroad)) : AG.sc.home;
      const dig = how.value === 'digital';
      $('#fw-from').hidden = b || dig; $('#f-source').hidden = dig; digital.el.hidden = !dig; $('#fw-del').hidden = dig;
      freight.el.closest('.field').hidden = dig || !!quoting;
      if (dig) kindSel.value = 'own'; if (dig) srcMore.hidden = true;
      /* 数字商品按小时算交付期限，实物按天 */
      const u = $('#f-ddu'), un = fast.checked ? 'm' : dig && !$('#f-phased').checked ? 'h' : 'd'; if ((u.dataset.u || 'd') !== un) { u.dataset.u = un; u.textContent = GD.unitWord(un); $('#f-dd').value = { m: 30, h: 24, d: 7 }[un]; $('#f-cd').value = un === 'm' ? 20 : dig ? 7 : quoting && abroad ? GD.CONFIRM.abroad : GD.CONFIRM.home; ownConf = !!was && ownConf; ownDays = !!was && ownDays; }
      $('#f-cd').nextElementSibling.textContent = fast.checked ? GT.minute : GT.dayU; $('#f-open').nextElementSibling.textContent = fast.checked ? GT.minute : GT.hour;
      $$('.phu').forEach(e => { e.textContent = fast.checked ? GT.minute : S.dayU; }); $('#f-open').placeholder = fast.checked ? 60 : 24;
      const oh = $('#f-open').closest('.field').querySelector('.hint'); if (!oh.dataset.h) oh.dataset.h = oh.textContent; oh.textContent = ($('#f-phased').checked ? S.phaseOpenHint + (EN ? ' ' : '') : '') + (fast.checked ? oh.dataset.h.replace('24 小时，至多 72 小时', '60 分钟，至多 72 分钟').replace('24 hours, at most 72', '60 minutes, at most 72').replace('24 horas, máximo 72', '60 minutos, máximo 72').replace('24 heures, 72 au plus', '60 minutes, 72 au plus').replace('24 jam, paling lama 72', '60 menit, paling lama 72').replace('24 ساعة، والحد 72', '60 دقيقة، والحد 72') : oh.dataset.h);
      retime();
    }
    $$('input[name=how]', f).forEach(i => i.addEventListener('change', () => { syncFrom(); const c = $('#f-cat'), d = c.value.split('/')[0]; if (how.value === 'digital' && d !== 'digital' && d !== 'services') c.value = 'digital/software'; if (how.value === 'physical' && d === 'digital') c.selectedIndex = 0; upd(); }));
    let lastPlat = null, ownProofs = false; /* 凭证是自己声明过、勾过或原商品带来的：换平台不再动它 */
    proofBox.addEventListener('change', () => { ownProofs = true; });
    /* 粘贴的可以是一段分享文字：取出其中的链接，按主机名认平台；换了平台就按它的习惯重设凭证 */
    function readSource() {
      const link = A.findLink(srcIn.value), p = link ? A.platformOfUrl(link) : null;
      platTag.hidden = !p; if (p) platTag.textContent = A.platName(p.id);
      c2c.hidden = !p || p.shops;
      if (p && p.id !== lastPlat) { lastPlat = p.id; if (ownProofs) return { link, p }; const def = p.shops ? ['waybill', 'invoice'] : ['waybill', 'record']; $$('input', proofBox).forEach(i => { i.checked = def.includes(i.value); }); }
      return { link, p };
    }
    srcIn.addEventListener('change', () => { const { link } = readSource(); if (link) srcIn.value = link; });
    srcIn.addEventListener('input', readSource);
    kindSel.addEventListener('change', () => { srcMore.hidden = kindSel.value !== 'buy'; syncFrom(); });
    /* 按自己的加价算一遍，写在标价下面 */
    const feeHint = el('p', { class: 'hint', id: 'f-feehint', hidden: true }); srcPrice.after(feeHint);
    const paintFee = () => { const f = (mineAg.terms || {}).fee, v = srcPrice.value.trim(), on = !!quoting && !!f && BU.MONEY.test(v); feeHint.hidden = !on; if (on) { const t = BU.cents(v), x = BU.feeOf(f, t); feeHint.textContent = U.byFee(BU.yuan(t), BU.yuan(x), BU.yuan(t + x)); } };
    srcPrice.addEventListener('input', paintFee);
    storeIn.addEventListener('input', () => { if (/^\d+$/.test(storeIn.value)) { untilIn.value = day(+storeIn.value + 60); if (stageSel.value === 'goods' && !ownDays && !fast.checked) $('#f-dd').value = +storeIn.value + 60; } });
    /* 自己填过的交付期限，改仓储天数不再带走它 */
    /* 本报价包含哪几件：勾选即改来源链接、名称与说明里的规格 */
    let autoName = '', autoDesc = '';
    const coverErr = el('div', { class: 'err', 'data-for': 'cover' });
    const applyCover = () => {
      const on = asked.filter((l, i) => chosen.has(i));
      /* 请求里没带链接的：链接由代购填，换选别的商品时不丢 */
      const urls = on.map(l => l.url).filter(Boolean), open_ = on.some(l => !l.url), was = srcIn.value.trim();
      linkField.hidden = !open_; findHint.hidden = !open_;
      if (!open_ || !was || asked.some(l => l.url === was)) srcIn.value = open_ ? '' : urls[0] || '';
      moreLinks = open_ ? urls : urls.slice(1); readSource(); drawMore();
      const nm = $('#f-name'), ds = $('#f-desc'), words = on.map(l => [l.platform ? A.platName(l.platform) : null, l.spec, l.qty > 1 ? `× ${l.qty}` : null].filter(Boolean).join(' '));
      const name = words.join(EN ? '; ' : '；').slice(0, 60), desc = on.map(l => [l.url, BU.itemWords(l)].filter(Boolean).join('\n')).join('\n\n');
      if (!nm.value.trim() || nm.value === autoName) nm.value = autoName = name;
      if (!ds.value.trim() || ds.value === autoDesc) ds.value = autoDesc = desc;
    };
    if (quoting && !parcel) {
      kindSel.value = 'buy'; srcMore.hidden = false; linkField.hidden = true;
      $('#f-source').prepend(el('div', { class: 'field cover', id: 'fw-cover' }, el('div', { class: 'lab' }, el('span', {}, U.covers)), el('div', { class: 'covers' }, asked.map((l, i) => el('label', { class: 'coverrow' }, el('input', { type: 'checkbox', checked: chosen.has(i), disabled: asked.length === 1, onchange: e => { if (e.target.checked) chosen.add(i); else chosen.delete(i); if (packed) { itemId = newItemId(); packed = false; } applyCover(); upd(); } }),
        BU.reqItems({ links: [l] }), quotedItem.get(i) ? el('span', { class: 'tag ok' }, U.quoted) : null))), coverErr));
      applyCover();
      const mine = A.session.account && A.session.account.agent; if (mine) { ownProofs = true; $$('input', proofBox).forEach(i => { i.checked = mine.proofs.includes(i.value); }); }
    }
    if (quoting) {
      /* 这一页此刻是报价：标题照写，审核与上架两步、分期与限单都用不上；包含哪几件排在最前 */
      $('.pagehead h1').textContent = parcel ? AG.stageShort.freight : S.ag.quote; $('.pagehead .steps').hidden = true;
      const imgF = $('#f-img').closest('.field'); $('label', imgF).textContent += S.optional;
      if (parcel) { imgF.hidden = true; srcMore.before($('#fw-abroad')); } imgF.before($('#f-source'));
      syncVar();
      $('#f-limit').value = 1; $('#f-limit').disabled = true;
      $('#sellform').prepend(el('div', { class: 'bindrow quoting' }, el('div', {}, el('span', { class: 'tag ok' }, parcel ? U.quotingF : S.ag.quoting), el('small', {}, [abroad ? S.ag.abroadT(A.ccName(abroad)) : null, quoting.spec, quoting.city, quoting.note].filter(Boolean).join(S.sep))),
        el('button', { type: 'button', class: 'linkbtn', onclick: endQuote }, U.endF)));
    }
    syncFrom();
    /* 默认勾 Base；这台服务器不读 Base 时勾第一条链 */
    const defNet = ((parcel && CAT.chains.find(c => c.id === parcel.chain)) || CAT.chains.find(c => c.id === 8453) || CAT.chains[0] || {}).id;
    $('#f-nets').append(A.chainCards(CAT.chains.map(c => c.id), { role: 'seller', multi: true, checked: [defNet] }));
    const tiersHost = $('#tiers');
    const addTier = (pct, when) => { tiersHost.append(GD.tierRow(pct, when, () => upd())); };
    /* 代购报价用代购的退款档位：凭证不全、核对不上、货物因购货资金来路被追缴，各有其档；寄往海外的按报价方式另有一套 */
    (quoting && !abroad ? S.ag.tiers : S.defTiers).forEach(t => addTier(...t));
    /* 报价方式：运费单没有来源链接与平台标价，分类是国际寄送；货款单不写运费、重量与含税 */
    function applyStage() {
      const st = stageSel.value, fr = st === 'freight';
      kindLab.hidden = kindSel.hidden = true; kindSel.value = fr ? 'own' : 'buy';
      srcMore.hidden = false; linkField.hidden = !!parcel || !asked.some((l, i) => chosen.has(i) && !l.url); priceField.hidden = fr;
      freightF.hidden = weightF.hidden = st !== 'all'; dutyF.hidden = st === 'goods';
      goodsF.hidden = stageHint.hidden = st !== 'goods'; parcelF.hidden = !fr; $('#fw-stage').hidden = fr;
      if (fr) { $('#f-cat').value = 'services/shipping'; paintCharge(true); $$('input', proofBox).forEach(i => { i.checked = i.value === 'waybill'; }); }
      syncFrom();
      $('#f-dd').value = { all: 45, goods: +storeIn.value + 60, freight: 45 }[st];
      tiersHost.replaceChildren(); AG.tiersAbroad[st].forEach(t => addTier(...t)); houseTimes();
    }
    if (abroad) { stageSel.value = parcel ? 'freight' : 'goods'; stageSel.addEventListener('change', () => { applyStage(); upd(); }); applyStage(); }
    $('#addtier').onclick = () => { addTier('', ''); upd(); };
    const phHost = $('#phases');
    const addPhase = () => { phHost.append(el('div', { class: 'phaserow' }, el('input', { class: 'inp', placeholder: S.phaseWhat, 'aria-label': S.phaseWhat }), el('div', { class: 'unit' }, el('input', { class: 'inp', type: 'number', min: 0, step: 'any', placeholder: S.phaseAmt, 'aria-label': S.phaseAmt }), el('em', {}, 'USDC')), el('div', { class: 'unit' }, el('input', { class: 'inp', type: 'number', min: 1, step: 1, placeholder: S.phaseDays, 'aria-label': S.phaseDays }), el('em', { class: 'phu' }, fast.checked ? GT.minute : S.dayU)), el('input', { class: 'inp note', placeholder: S.phaseNote, 'aria-label': S.phaseNote }))); };
    $('#f-phased').onchange = e => { $('#phasebox').hidden = !e.target.checked; if (e.target.checked && !phHost.children.length) { addPhase(); addPhase(); } $('#f-price').readOnly = e.target.checked; $('#f-dd').closest('.field').hidden = e.target.checked; syncVar(); syncFrom(); upd(); };
    $('#addphase').onclick = () => { addPhase(); upd(); };
    const drop = $('#drop'), picker = $('#f-img'), cnt = $('#imgcount');
    const drawThumbs = () => { $$('.thumb', drop).forEach(n => n.remove()); imgs.forEach((im, i) => drop.insertBefore(el('div', { class: 'thumb' }, el('img', { src: im.url, alt: '' }), el('button', { class: 'x', type: 'button', 'aria-label': S.remove, html: ICON.x, onclick: () => { imgs.splice(i, 1); drawThumbs(); upd(); } }), i === 0 ? el('span', { class: 'cover' }, S.cover) : null), $('.addimg', drop))); $('.addimg', drop).hidden = imgs.length >= 9; cnt.textContent = `${imgs.length}/9`; variants.redraw(); };
    const take = async files => { for (const file of files) { if (!file.type.startsWith('image/') || imgs.length >= 9) continue; try { const im = await shrink(file); if (!imgs.some(x => x.sha === im.sha)) imgs.push(im); } catch (e) { toast(S.badImg); } } drawThumbs(); upd(); };
    picker.onchange = () => { take([...picker.files]); picker.value = ''; };
    drop.addEventListener('dragover', e => { e.preventDefault(); drop.classList.add('over'); });
    drop.addEventListener('dragleave', () => drop.classList.remove('over'));
    drop.addEventListener('drop', e => { e.preventDefault(); drop.classList.remove('over'); take([...e.dataTransfer.files]); });

    function read() {
      const phased = $('#f-phased').checked;
      const phases = phased ? $$('.phaserow', phHost).map(r => { const v = $$('input', r).map(i => i.value.trim()); return { name: v[0], price: +v[1], days: +v[2], notes: v[3] }; }) : null;
      const price = phased ? +phases.reduce((a, p) => a + (p.price || 0), 0).toFixed(6) : +$('#f-price').value;
      if (phased) $('#f-price').value = price || '';
      const [category, sub] = $('#f-cat').value.split('/');
      const lim = $('#f-limit').value.trim();
      return {
        name: $('#f-name').value.trim(), category, sub, unit: GD.UNIT[$('#f-ddu').dataset.u || 'd'], unitC: fast.checked ? 60 : 86400, unitO: fast.checked ? 60 : 3600, variants: !phased && !quoting && variants.on ? variants.value : null, ship2: how.value === 'digital' || bought() && !!abroad || quoting ? null : freight.value, terms: quoting ? null : (A.session.account && A.session.account.terms) || null, description: $('#f-desc').value.trim(), delivery: how.value === 'digital' ? digital.text : $('#f-del').value.trim(), price,
        deliveryDays: +$('#f-dd').value, confirmDays: +$('#f-cd').value, openHours: $('#f-open').value.trim() === '' ? (fast.checked ? 60 : 24) : +$('#f-open').value, how: bought() ? 'physical' : how.value, shipFrom: bought() || how.value === 'digital' ? '' : fromPick.value, limitText: lim, limit: lim ? Math.floor(+lim) : null,
        tiers: GD.readTiers(tiersHost),
        phases, referrer: sel.value, chains: $$('#f-nets input:checked').map(i => +i.value),
        buy: kindSel.value === 'buy', srcLink: A.findLink(srcIn.value), srcPlat: (A.platformOfUrl(A.findLink(srcIn.value) || '') || {}).id || null, srcPrice: srcPrice.value.trim(), proofs: $$('input:checked', proofBox).map(i => i.value),
        moreLinks: kindSel.value === 'buy' ? moreLinks : [], abroad, stage: abroad ? stageSel.value : null, freight: freightIn.value.trim(), weightKg: weightIn.value.trim(), duty: dutyCk.checked, dutyNote: abroad && stageSel.value !== 'goods' && dutyCk.checked ? dutySay.value : null, rate: abroad ? readRate() : null, until: untilIn.value, store: +storeIn.value, grams: parcel ? charged() : null,
      };
    }
    function check(d) {
      const errs = {};
      if (!d.name) errs.name = S.eName;
      if (!d.sub) errs.cat = S.gsl.eCat;
      if (d.buy) {
        if (!d.srcLink || d.srcLink.length > 300) errs.src = $('#f-src') && $('#f-src').value.trim() || !$('#f-src') ? G.eLink : G.eLinkNone;
        if (d.srcPrice && !/^(0|[1-9]\d{0,8})(\.\d{1,2})?$/.test(d.srcPrice)) errs.srcprice = G.ePrice;
        if (!d.proofs.length) errs.proofs = G.eProof;
      }
      if (d.abroad) {
        if (d.stage === 'freight' && !d.proofs.length) errs.proofs = G.eProof;
        if (d.stage === 'all' && !/^(0|[1-9]\d{0,8})(\.\d{1,2})?$/.test(d.freight)) errs.freight = S.ag.eFreight;
        if (d.stage !== 'goods' && d.duty && !d.dutyNote) errs.qdutynote = GD.T.dn.e;
        if (d.stage === 'goods') {
          if (!d.rate) errs.rate = U.eRate;
          if (!(Number.isInteger(d.store) && d.store >= 7 && d.store <= 365)) errs.store = U.eStore;
          else if (!d.until || d.until < day(d.store)) errs.until = U.eUntil;
        }
        if (d.stage === 'freight') {
          if (!(/^\d{1,4}(\.\d{1,3})?$/.test(pw.value.trim()) && +pw.value > 0)) errs.pw = U.ePw;
          else if (!d.grams) errs.box = U.eBox;
          else { const due = dueOf(d.grams); if (due != null && BU.cents(d.price) > due) errs.price = U.eOver(num(BU.usdc(due))); }
        }
        if (d.stage === 'all' && d.weightKg && !(/^\d{1,4}(\.\d{1,3})?$/.test(d.weightKg) && +d.weightKg > 0)) errs.weight = S.ag.eWeight;
      }
      if (quoting && !parcel && !chosen.size) { errs.cover = U.ePick; delete errs.src; }
      if (d.how === 'digital' && !digital.what.value.trim()) errs.what = GT.eWhat;
      const nT = d.ship2 ? d.ship2.tiers.length : 1;
      if (d.ship2) { const m = freight.check() || (d.phases && nT > 1 ? S.gsl.ePhShip : null); if (m) errs.freight2 = m; if (d.ship2.duty === 'paid' && !d.ship2.dutyNote) errs.dutynote = GD.T.dn.e; }
      if (d.variants) { const m = variants.check(nT); if (m) errs.variants = m; }
      if (!imgs.length && !quoting) errs.img = S.eImg;
      if (!d.chains.length) errs.nets = S.eNet;
      if (!d.variants && !(d.price > 0)) errs.price = d.phases ? S.ePricePh : S.ePrice;
      if (!d.variants && !quoting && d.limitText !== '' && !/^[1-9]\d{0,5}$/.test(d.limitText)) errs.limit = +d.limitText === 0 ? GT.eOut : GT.eLimit;
      if (!d.phases && !(d.deliveryDays >= 1)) errs.dd = S.eDd;
      if (!Number.isInteger(d.openHours) || d.openHours < 1 || d.openHours > 72) errs.open = S.eOpen;
      if (!(d.confirmDays >= 1)) errs.cd = S.eCd;
      /* 退货条例是条款全文的一部分：没设过的，实物不能上架、不能报价。运费单上没有要退的东西 */
      if (noTerms(d)) errs.terms = GT.tFirst;
      { const m = GD.badTiers(d.tiers); if (m) errs.tiers = m; }
      if (d.phases && (d.phases.length < 2 || d.phases.some(p => !p.name || !(p.price > 0) || !(p.days >= 1)))) errs.phases = S.ePh;
      return errs;
    }
    let shown = false, ready = false;
    function upd() {
      const d = read(), errs = shown ? check(d) : {}; firstT.hidden = !noTerms(d); if (ready) paintKeep(d);
      $$('.err[data-for]').forEach(e => { const m = errs[e.dataset.for]; e.textContent = m || ''; e.classList.toggle('on', !!m); });
      const me_ = A.session.account;
      const blank = 'data:image/svg+xml,' + encodeURIComponent('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 3 4"><rect width="3" height="4" fill="#ededea"/></svg>');
      const fake = { address: '0x0000000000000000000000000000000000000000', account: null };
      const prev = { id: 'preview', seller: fake.address, category: d.category, sub: d.sub, price: d.variants ? String(Math.min(...d.variants.rows.filter(r => r.on).map(r => +r.price || 0), Infinity) === Infinity ? 0 : Math.min(...d.variants.rows.filter(r => r.on).map(r => +r.price || 0))) : String(d.price || 0), priceTo: d.variants && new Set(d.variants.rows.filter(r => r.on && r.price).map(r => +r.price)).size > 1 ? 'x' : null, title: d.name || S.itemName, delivery: d.how, shipFrom: d.shipFrom, chains: d.chains, limit: null, source: d.buy && d.srcPlat ? { platform: d.srcPlat } : null, ship: abroad ? { to: abroad } : null, assurance: !d.buy || !d.srcPlat ? 'own' : d.proofs.includes('invoice') || d.proofs.includes('serial') ? 'verifiable' : d.proofs.includes('record') ? 'recorded' : 'sourced',
        images: [{ url: imgs[0] ? imgs[0].url : blank, w: 3, h: 4 }], phases: d.phases && d.phases.length > 1 ? d.phases.map(p => ({ deliveryWindow: (p.days || 0) * 86400 })) : [{ deliveryWindow: (d.deliveryDays || 0) * d.unit }] };
      CAT._sellers.set(fake.address, fake); A.PROF[''] = {};
      const c = card(prev); /* 与目录里的卡片同一个函数 */
      c.removeAttribute('href'); c.classList.remove('rise'); $('.fav', c).remove();
      $('.who b', c).textContent = me_ ? (me_.nickname || short(me_.address)) : S.yourShop;
      $('#preview').replaceChildren(c);
      paintAgain(d); terms.ask();
    }
    f.addEventListener('submit', e => e.preventDefault());
    f.addEventListener('input', upd);
    f.addEventListener('change', upd);
    /* 随填随变的公开条款要一份标记块才写得出：这里照填到一半的内容拼一份，只作预览。商品包里的由服务器写 */
    function blocks(d, acct) {
      paintRef();
      const by = cameBy(), ref = CAT.referrers.find(r => r.address === (CAT.referrers.some(x => x.address === by) ? by : d.referrer));
      const more = d.buy ? d.moreLinks.map(u => ({ platform: (A.platformOfUrl(u) || {}).id || 'other', url: u })) : [];
      const src = d.buy ? Object.assign({ platform: d.srcPlat, url: d.srcLink, price: d.srcPrice || null }, more.length ? { more } : {}) : null;
      const proofs = d.buy || d.stage === 'freight' ? PROOFS.filter(k => d.proofs.includes(k)) : [];
      /* 寄往海外的报价：与服务器读出的 ship 同形，等待面板拿来对照 */
      const goodsOnly = d.stage === 'goods';
      const ship = d.abroad ? { to: d.abroad, stage: d.stage, freight: d.stage === 'all' ? d.freight : null, weight: d.stage === 'freight' ? d.grams : goodsOnly || !d.weightKg ? null : Math.round(+d.weightKg * 1000), dutyPaid: !goodsOnly && d.duty, dutyNote: d.dutyNote || null,
        rate: goodsOnly ? Object.assign({}, d.rate, { until: d.until }) : null, storage: goodsOnly ? d.store : null, parcel: parcel ? parcel.number : null } : null;
      const opts = d.variants ? d.variants.options : [], tiers2 = d.ship2 ? d.ship2.tiers : [null], many = opts.length > 0 || tiers2.length > 1;
      const rows = d.variants ? d.variants.rows.filter(r => r.on) : [{ values: [], picks: [], price: String(d.price), stock: d.limit > 0 ? String(d.limit) : '', pic: null }];
      const idOf = (r, i) => (r.picks.join('.') || '0') + '-' + (i + 1);
      const all = tiers2.flatMap((t, i) => rows.map(r => idOf(r, i)));
      const blockOf = (r, t, i) => ['```akhuzan.market/1', 'item ' + itemId, 'category ' + d.category + '/' + d.sub, d.shipFrom ? 'ship-from ' + d.shipFrom : null, d.how === 'digital' ? 'delivery digital' : null, 'account ' + acct.address,
        ref ? 'referrer ' + ref.address : null,
        ...(d.phases ? ['title ' + d.name] : many ? ['title ' + d.name, ...opts.map(o => `option ${o.name}=${o.values.join('|')}`), 'part ' + idOf(r, i), 'parts ' + all.join(' '), r.pic ? 'pic ' + (r.pic + 1) : null] : []),
        ...(t ? ['serves ' + t.serves.join(' '), t.postage !== '0' ? 'postage ' + t.postage : null, d.ship2.ask ? 'elsewhere ask' : null, d.ship2.duty ? 'duty ' + d.ship2.duty : null, d.ship2.dutyNote ? 'duty-note ' + d.ship2.dutyNote : null] : []),
        r.stock !== '' ? 'limit ' + r.stock : null,
        ...(src ? ['source ' + src.platform + ' ' + src.url, ...more.map(m => 'source ' + m.platform + ' ' + m.url), src.price ? 'source-price ' + src.price : null] : []),
        proofs.length ? 'proof ' + proofs.join(' ') : null, quoting ? 'quote ' + quoting.ref : null, quoting ? (wish.ruling && !hide ? 'ruling digest' : null) : askRuling.checked ? 'ruling ask' : null, quoting && !parcel && asked.length > 1 ? 'covers ' + [...chosen].sort((x, y) => x - y).map(i => i + 1).join(' ') : null,
        ...(ship ? ['ship-to ' + ship.to, 'stage ' + ship.stage, ship.freight ? 'freight ' + ship.freight : null, ship.weight ? 'weight ' + ship.weight : null, ship.dutyPaid ? 'duty paid' : null, ship.dutyNote ? 'duty-note ' + ship.dutyNote : null,
          ...(ship.rate ? [`rate ${ship.rate.channel} ${ship.rate.first} ${ship.rate.firstPrice} ${ship.rate.step} ${ship.rate.stepPrice}`, 'rate-until ' + ship.rate.until, ship.rate.volume ? 'volume ' + ship.rate.volume : null, 'storage ' + ship.storage] : []), ship.parcel ? 'parcel ' + ship.parcel : null] : []),
        '```'].filter(Boolean).join('\n');
      return d.phases ? [d.name + ' · ' + d.phases[0].name + '\n\n' + blockOf(rows[0], d.ship2 ? d.ship2.tiers[0] : null, 0)]
        : tiers2.flatMap((t, i) => rows.filter(r => r.stock !== '0').map(r => (many ? GD.partTitle(d.name, r.values, t ? t.postage : '0') : d.name) + '\n\n' + blockOf(r, t, i)));
    }
    const noteLang = () => was ? GD.lawLang(was.delivery) : A.DL;
    /* 这一页填的，写成交给服务器的那份描述（goods.rs）：商品包由它照同一套规则写，AI 代理上架走的也是它 */
    const spanOf = sec => sec % 86400 === 0 ? sec / 86400 + 'd' : sec % 3600 === 0 ? sec / 3600 + 'h' : Math.round(sec / 60) + 'm';
    function describe(d) {
      const dig = d.how === 'digital', by = cameBy(), ref = CAT.referrers.find(r => r.address === (CAT.referrers.some(x => x.address === by) ? by : d.referrer));
      const goods = { name: d.name, description: d.description, category: d.category + '/' + d.sub, pictures: imgs.map(im => im.sha), digital: dig ? digital.value : null, note: dig ? '' : d.delivery, ship_from: d.shipFrom,
        shipping: d.ship2 ? d.ship2.tiers.map(t => ({ to: t.serves, freight: t.postage })) : [], elsewhere: d.ship2 && d.ship2.ask ? 'ask' : 'no', duty: d.ship2 && d.ship2.duty || '', duty_note: (d.ship2 ? d.ship2.dutyNote : d.dutyNote) || '',
        price: d.phases || d.variants ? '' : String(d.price), stock: !d.variants && !quoting && d.limit > 0 ? d.limit : null,
        options: d.variants ? d.variants.options : [], variants: d.variants ? d.variants.rows.filter(r => r.on).map(r => ({ values: r.values, price: String(r.price), stock: r.stock === '' ? null : +r.stock, picture: r.pic == null ? null : r.pic + 1 })) : [],
        phases: d.phases ? d.phases.map(p => ({ name: p.name, price: String(p.price), deliver_within: spanOf(p.days * d.unitC), note: p.notes })) : [],
        deliver_within: d.phases ? '' : spanOf(d.deliveryDays * d.unit), confirm_within: spanOf(d.confirmDays * d.unitC), open_within: spanOf(d.openHours * d.unitO),
        refunds: d.tiers.map(t => ({ percent: t.pct, when: t.when })), chains: d.chains, source: d.buy && d.srcLink ? { url: d.srcLink, price: d.srcPrice } : null, proofs: d.buy || d.stage === 'freight' ? d.proofs : [], private_ruling: quoting ? null : askRuling.checked, referrer: ref ? ref.address : '' };
      const body = { lang: noteLang(), goods, code: itemId }; if (was && mode !== 'copy') body.item = was.id;
      if (quoting) body.quote = { request: quoting.ref, covers: [...chosen].sort((x, y) => x - y).map(i => i + 1), stage: parcel ? '' : d.stage || '', freight: d.stage === 'all' ? d.freight : '', duty_paid: !!d.duty, parcel: parcel ? parcel.number : '',
        weight: parcel ? d.grams : d.stage === 'all' && d.weightKg ? Math.round(+d.weightKg * 1000) : null, rate: d.stage === 'goods' ? d.rate : null, rate_until: d.stage === 'goods' ? d.until : '', storage_days: d.stage === 'goods' ? d.store : null };
      return body;
    }
    /* 预览用：还没填的先用占位的字，写不成一份有效标记块时不问 */
    function previewGoods() {
      try {
        const d = read(), c = CAT.categories[0]; d.name = d.name || 'x'; if (!d.sub) { d.category = c.id; d.sub = c.subs[0].id; }
        if (d.ship2 && (freight.check() || !d.ship2.tiers.length)) d.ship2 = null; if (d.variants && variants.check(1)) d.variants = null;
        const seen = new Map(); blocks(d, A.session.account).forEach(g => { const k = (/\nserves [^\n]*/.exec(g) || [''])[0]; if (!seen.has(k)) seen.set(k, g); });
        return { goods: [...seen.values()].slice(0, 3), lang: noteLang() };
      } catch (e) { return null; }
    }
    const out = $('#pkgout'), status = $('#zipname');
    async function build(then) {
      if (noTerms(read())) await A.me(true);
      shown = true; const d = read(), errs = check(d); upd();
      if (Object.keys(errs).length) { const first = $('.err.on'); if (first) first.scrollIntoView({ behavior: 'smooth', block: 'center' }); return; }
      A.needLogin(async acct => {
        if (openedBy && acct.address !== openedBy) return location.reload();
        /* 登录之后才知道这个账号设过退货条例没有 */
        if (check(d).terms) { upd(); $('.err[data-for="terms"]').scrollIntoView({ behavior: 'smooth', block: 'center' }); return; }
        status.textContent = S.uploading;
        try { for (const im of imgs) { if (im.up) continue; const r = await A.api('POST', '/images', im.u8, 'image/jpeg'); if (r.sha256 !== im.sha) throw new A.ApiError('E_FORM', 400); im.up = true; } }
        catch (e) { status.textContent = e.code === 'E_RATE' ? S.rate : S.uploadErr; return; }
        status.textContent = '';
        let b; try {
          const r = await A.api('POST', '/me/package', describe(d));
          if (r.problems) { status.textContent = r.problems.map(p => p.say).join(' '); return; }
          b = { d, acct, drafts: r.drafts, description: r.drafts[0].description, watch: r.watch, packs: await GD.packsOf(r.packages), sums: r.goodsSha || null };
          /* 隐私报价：链上只有哈希，原件服务器已先存好。这里照草稿重算一遍，对得上才给包 */
          if (r.hidden && JSON.stringify(await Promise.all(r.drafts.map(x => A.pv.sha(x.name + '\n\n' + x.description)))) !== JSON.stringify(b.sums)) { status.textContent = A.pv.T.sell.eKeep; return; }
        } catch (e) { status.textContent = e.code === 'E_RATE' ? S.rate : e.code === 'E_NOT_FOUND' ? S.gsl.gone : S.netErr; return; }
        const pre = el('pre', { class: 'code', tabindex: '0' }, b.description);
        out.replaceChildren(el('div', { class: 'lab' }, el('span', {}, S.pkgText), el('button', { type: 'button', class: 'linkbtn', onclick: e => copyText(b.description, null, pre).then(ok => ok && toast(S.copied)) }, S.pkgCopy)), pre);
        out.hidden = false; upd();
        then(b);
      });
    }
    /* 包已交到卖家或他的 AI 手里：记下它，等链上出现 */
    async function handed(b) {
      const packs = b.packs;
      const names = packs.map(p => p.name); store.set('lastzip', names.join(' '));
      status.textContent = S.zipDone(names.length > 1 ? S.gsl.packs(names.length) : names[0]);
      /* 改商品时链上已有旧版：记下它们，等待面板只看这次之后的 */
      let old = []; if (mode && mode !== 'copy') { try { old = (await A.api('GET', `/postings?account=${b.acct.address}&item=${itemId}`)).postings.map(p => p.chain + ':' + p.termsHash); } catch (e) { } }
      /* 包已交到卖家手里：记下它，进入等待面板，每秒读一次链上的发布 */
      const rec = { item: itemId, account: b.acct.address, at: Date.now(), zip: names.join(' '), product: b.watch, conv: quoting ? quoting.conv : null, sums: b.sums || null, old, kept: mode === 'edit' && !!(b.watch.parts && b.watch.parts.length > 1), id: was && mode !== 'copy' ? was.id : null };
      packed = true; pubAdd(rec);
      /* 刷新这一页仍是这条报价：报过的记下，余下的接着报 */
      if (quoting) A.draft.set('quote', Object.assign({}, quoting, { done: [...new Set([...quotedUrls, ...asked.filter((l, i) => chosen.has(i)).map(l => l.url)])] }));
      const panel = pubWatch(rec);
      const rest = asked.length - new Set([...asked.map((l, i) => i).filter(i => chosen.has(i) || quotedUrls.has(asked[i].url))]).size;
      $('#pubwatch').replaceChildren(panel, rest > 0 ? el('button', { type: 'button', class: 'btn', id: 'quotenext', onclick: () => { const q = Object.assign({}, quoting, { keep: { fast: fast.checked, tpl: tplId, nets: $$('#f-nets input:checked').map(i => +i.value), v: ['f-store', 'f-until', 'f-dd', 'f-cd', 'f-open'].map(k => ($('#' + k) || {}).value) }, done: [...quotedUrls, ...asked.filter((l, i) => chosen.has(i)).map(l => l.url)] }); A.bu.startQuote(q); } }, U.next(rest)) : '');
      panel.scrollIntoView({ behavior: 'smooth', block: 'nearest' });
    }
    $('#dl').onclick = () => build(async b => { await A.savePacks(b.packs); await handed(b); });
    /* 备好了包再发：分享菜单只在按下的那一刻打得开 */
    $('#pk').replaceWith(Object.assign(A.aiKey(() => build(b => {
      const p = { zip: b.packs.map(x => x.name).join(' '), links: b.sums ? null : b.packs.map(x => x.url), guild: EN ? CAT.guild.nameEn : CAT.guild.name, chains: b.d.chains.map(id => ({ id, name: netName(id) })), old: !!was && mode !== 'copy' };
      const go = Object.assign(A.aiKey(async () => { if (await A.sendAI('publish', p, b.sums ? b.packs : null)) { sh.close(); await handed(b); } }, 'lead'), { id: 'pk-go' });
      const sh = sheetOf(S.toai.ready, el('p', { class: 'hint' }, p.zip), go);
    }), 'lg'), { id: 'pk' }));
    /* 进了页面才登录的：还没动手填，就补上他默认的那套模板 */
    document.addEventListener('am:account', () => { if (ready) { if (!was && tplId === 'site' && !$('#f-name').value.trim() && !imgs.length) useDefault(); else fillSel(); } terms.ask(true); upd(); });
    /* 改的只是价格、库存与运费，就不用重新审核；别的一动就要。先说清楚，免得改完才发现商品暂时不展示 */
    function paintAgain(d) {
      const n = $('#f-again'); if (!was || mode === 'copy' || !A.session.account) { n.hidden = true; return; }
      if (terms.text == null) { n.hidden = true; return; }
      const by = cameBy(), ref = CAT.referrers.find(r => r.address === (CAT.referrers.some(x => x.address === by) ? by : d.referrer));
      const w = { name: d.name, description: d.description, category: d.category, sub: d.sub, deliveryKind: d.how, shipFrom: d.shipFrom || '', images: imgs.map(im => im.sha), deliverySeconds: d.deliveryDays * d.unit, confirmSeconds: d.confirmDays * d.unitC, openWindowSeconds: d.openHours * d.unitO,
        tiers: d.tiers.slice().sort((a, b) => a.pct - b.pct), source: d.buy ? { url: d.srcLink } : null, proofs: d.buy ? PROOFS.filter(k => d.proofs.includes(k)) : [], referrer: ref ? ref.address : '' };
      const same = (a, b) => JSON.stringify(a) === JSON.stringify(b), t = x => normText(x || '');
      const note = t(GD.plainNote(was.delivery)), now = t(GD.plainNote(GD.noteOf(terms.text, d.delivery, noteLang())));
      const keep = !d.phases && !was.phases.length && w.name === was.title && t(w.description) === t(was.description) && now === note && w.category === was.category && w.sub === was.sub && w.deliveryKind === was.how && (w.shipFrom || null) === was.shipFrom
        && same(w.images, was.images.map(i => i.sha256)) && same(d.variants ? d.variants.options : [], was.options) && w.deliverySeconds === was.deliveryWindow && w.confirmSeconds === was.confirmWindow && w.openWindowSeconds === was.openWindow
        && same(w.tiers.map(x => [Math.round(x.pct * 100), t(x.when)]), was.tiers.map(x => [x.bps, t(x.note)]).sort((a, b) => a[0] - b[0])) && (w.source && w.source.url || null) === (was.source && was.source.url || null) && same(w.proofs, was.proofs) && (w.referrer || null) === was.referrer;
      n.hidden = false; n.classList.toggle('ok', keep); n.textContent = keep ? S.gsl.keep : S.gsl.again;
    }
    /* 带出原内容 */
    async function fill() {
      const w = was, big = u => Math.round(u / (fast.checked ? 60 : 86400)); if (A.CONF.rehearsal && (w.confirmWindow % 86400 || w.openWindow % 3600)) fast.checked = true;
      $('.pagehead h1').textContent = S.gsl.title[mode]; document.title = S.gsl.title[mode] + ' · ' + BRAND;
      how.value = w.how; $('#f-name').value = w.title; $('#f-cat').value = w.category + '/' + w.sub; $('#f-desc').value = w.description; fromPick.value = w.shipFrom || '';
      const note = GD.ownNote(w.delivery); if (w.how === 'digital') digital.text = note; else $('#f-del').value = note;
      if (w.source) { ownProofs = true; kindSel.value = 'buy'; srcMore.hidden = false; srcIn.value = w.source.url; readSource(); srcPrice.value = w.source.price || ''; $$('input', proofBox).forEach(i => { i.checked = w.proofs.includes(i.value); }); }
      if (w.referrer && !sel.disabled && [...sel.options].some(o => o.value === w.referrer)) sel.value = w.referrer;
      if (w.chains.length) $$('#f-nets input').forEach(i => { i.checked = w.chains.includes(+i.value); });
      $('#f-cd').value = big(w.confirmWindow); $('#f-open').value = w.openWindow === 86400 ? '' : Math.round(w.openWindow / (fast.checked ? 60 : 3600));
      tiersHost.replaceChildren(); w.tiers.forEach(t => addTier(t.bps / 100, t.note));
      syncFrom(); $('#f-cd').value = big(w.confirmWindow); $('#f-dd').value = Math.max(1, Math.round(w.deliveryWindow / GD.UNIT[$('#f-ddu').dataset.u || 'd']));
      /* 还剩几件，与买家看到的同一个算法：卖家另设的库存比上架时的限单数新，就用卖家设的。剩 0 就写 0 */
      const left = (ps, opt) => {
        const own = opt != null && w.options.length > 0, opened = own ? Math.max(0, ...ps.map(p => p.optionOpened || 0)) : w.opened, caps = ps.filter(p => p.limit != null).map(p => Math.max(0, p.limit - opened));
        const n = A.leftOfSet(A.STOCK[own ? w.id + '#' + opt : w.id], opened, caps.length ? Math.min(...caps) : null, ps.map(p => p.postedAt).sort().pop()); return n == null ? '' : String(n);
      };
      if (w.phases.length) {
        $('#f-phased').checked = true; $('#f-phased').onchange({ target: $('#f-phased') }); phHost.replaceChildren(); w.phases.forEach(() => addPhase());
        $$('.phaserow', phHost).forEach((r, i) => { const p = w.phases[i], v = $$('input', r); v[0].value = p.title; v[1].value = p.price; v[2].value = big(p.deliveryWindow); v[3].value = GD.ownNote(p.delivery); }); $('#f-limit').value = left([w]); if (w.freight) freight.value = { tiers: [w.freight], ask: w.elsewhere === 'ask', duty: w.duty, dutyNote: mode === 'copy' ? '' : w.dutyNote };
      } else if (w.parts.length) {
        const base = p => p.freight ? GD.usdc(GD.units(p.price) - GD.units(p.freight.postage)) : p.price, tiers = new Map(); w.parts.forEach(p => { if (p.freight) tiers.set(p.tier, p.freight); });
        if (tiers.size) freight.value = { tiers: [...tiers.entries()].sort((a, b) => a[0] - b[0]).map(e => e[1]), ask: w.elsewhere === 'ask', duty: w.duty, dutyNote: mode === 'copy' ? '' : w.dutyNote };
        if (w.options.length) {
          const by = new Map(w.parts.map(p => [p.option, p])), combos = w.options.reduce((l, o) => l.flatMap(a => o.values.map((v, i) => [...a, i + 1])), [[]]);
          variants.value = { options: w.options, rows: combos.map(pk => { const p = by.get(pk.join('.')), stock = p ? left(w.parts.filter(x => x.option === p.option), p.option) : ''; return { values: pk.map((n, i) => w.options[i].values[n - 1]), price: p ? base(p) : '', stock, out: mode !== 'copy' && stock === '0', pic: p && p.pic ? p.pic - 1 : null, on: !!p && !(mode === 'copy' && stock === '0') }; /* 复制时，卖完的那一种先关着，件数写 0：要卖得自己填 */ }) };
        } else { $('#f-price').value = base(w.parts[0]); $('#f-limit').value = left(w.parts); }
      } else { $('#f-price').value = w.freight ? GD.usdc(GD.units(w.price) - GD.units(w.freight.postage)) : w.price; $('#f-limit').value = left([w]); if (w.freight) freight.value = { tiers: [w.freight], ask: w.elsewhere === 'ask', duty: w.duty, dutyNote: mode === 'copy' ? '' : w.dutyNote }; }
      /* 图片本站都存着：取回原字节，哈希不变 */
      for (const im of w.images) { try { const r = await fetch(imgSha(im.sha256)); if (!r.ok) continue; const u8 = new Uint8Array(await r.arrayBuffer()); if (await sha256(u8) !== im.sha256) continue; imgs.push({ u8, sha: im.sha256, url: URL.createObjectURL(new Blob([u8], { type: 'image/jpeg' })), up: true }); } catch (e) { } }
      syncVar(); drawThumbs();
      if (mode === 'edit') $('#sellform').prepend(el('div', { class: 'bindrow' }, el('div', {}, el('small', {}, GD.updates() ? S.oldLink2 : S.gsl.oldLink))));
    }
    /* 条款模板：选一套，这几项就照它换过来；它没写的，新商品按网站默认，旧商品照原来的 */
    const F = GT.df, tplSel = el('select', { class: 'sel', id: 'f-tpl' }), tplEdit = el('button', { type: 'button', class: 'linkbtn', id: 'edittpl', onclick: () => { const t = GD.templates().find(x => x.id === tplId); if (t) GD.templateSheet(t, n => { fillSel(); useSet(n.id); }); } }, GT.tEdit), tplAdd = el('button', { type: 'button', class: 'linkbtn', id: 'addtpl', onclick: () => A.needLogin(() => GD.templateSheet(null, n => { fillSel(); useSet(n.id); })) }, F.addK);
    const tplF = el('div', { class: 'field', id: 'fw-tpl', hidden: true }, el('div', { class: 'lab' }, el('label', { for: 'f-tpl' }, F.t), el('span', { class: 'tplacts' }, tplEdit, tplAdd)), tplSel);
    $('#fw-terms h2').after(tplF);
    const fillSel = () => {
      const l = GD.templates().slice().sort((a, b) => b.default - a.default); tplSel.replaceChildren(...[was ? el('option', { value: '' }, F.orig) : null, ...l.map(t => el('option', { value: t.id }, t.name + (t.default ? S.sep + F.isDef : ''))), el('option', { value: 'site' }, F.site)].filter(Boolean));
      if (tplId && tplId !== 'site' && !l.some(t => t.id === tplId)) tplId = was ? '' : 'site'; tplSel.value = tplId; tplF.hidden = !!CAT.sample; tplAdd.hidden = l.length >= 20; tplEdit.hidden = !tplId || tplId === 'site';
    };
    const siteTimes = () => { if (how.value === 'digital') return [24, 7]; if (abroad) return [{ all: 45, goods: +storeIn.value + 60, freight: 45 }[stageSel.value], GD.CONFIRM.abroad]; if (bought()) return [7, GD.CONFIRM.home]; const w = GD.windowFor(fromPick.value || regionWas || 'CN', freight.value.tiers.flatMap(t => t.serves)); return [w.days, w.confirm]; };
    const regionWas = A.pl.region.get() || '', netsNow = () => $$('#f-nets input:checked').map(i => +i.value), setNets = l => $$('#f-nets input').forEach(i => { i.checked = l.includes(+i.value); });
    let first = null, lastNote = '';
    const snap = () => ({ dd: $('#f-dd').value, cd: $('#f-cd').value, open: $('#f-open').value, note: $('#f-del').value, from: fromPick.value, nets: netsNow(), tiers: GD.readTiers(tiersHost).map(t => [t.pct, t.when]), ship: freight.value, proofs: proofsNow(), ruling: askRuling.checked, ref: sel.value });
    const proofsNow = () => $$('input:checked', proofBox).map(i => i.value), setProofs = l => $$('input', proofBox).forEach(i => { i.checked = l.includes(i.value); });
    /* 报价本来带着自己声明的凭证；别的照平台的习惯 */
    const usualProofs = () => { if (quoting) return setProofs(((A.session.account && A.session.account.agent) || {}).proofs || []); ownProofs = false; lastPlat = null; setProofs([]); readSource(); };
    const setTiers = l => { tiersHost.replaceChildren(); l.forEach(t => addTier(...t)); };
    function useSet(id) {
      const last = house || GD.NOD; tplId = id; house = id === 'site' ? GD.NOD : GD.templates().find(t => t.id === id) || null; fillSel();
      const h = house || GD.NOD, o = was && id !== 'site' ? first : null, k = () => kindNow(), nt = $('#f-del');
      /* 自己写的补充说明不替他换掉；上一套模板带来的才换 */
      if (!hide && how.value !== 'digital' && (!nt.value.trim() || nt.value === lastNote || !house)) nt.value = h.note || (o ? o.note : ''); lastNote = nt.value;
      if (!quoting && !bought() && how.value !== 'digital') { fromPick.value = h.shipFrom || (o ? o.from : regionWas); freight.moved(); }
      /* 货源：来源链接已经填了的、改旧商品的，不替他换 */
      if (!quoting && !was && how.value !== 'digital' && !srcIn.value.trim() && (h.bought || last.bought)) { kindSel.value = h.bought ? 'buy' : 'own'; srcMore.hidden = !h.bought; syncFrom(); }
      if (h.proofs.length) { ownProofs = true; setProofs(h.proofs); } else if (o) setProofs(o.proofs); else if (last.proofs.length) usualProofs();
      /* 寄送与运费、判决书、中间人只用于自己上架的 */
      if (!quoting) {
        if (h.shipping.length || h.elsewhere || h.duty) freight.value = GD.shipIn(h); else if (o) freight.value = o.ship; else if (last.shipping.length || last.elsewhere || last.duty || id === 'site') freight.reset();
        askRuling.checked = h.privateRuling == null ? (o ? o.ruling : true) : h.privateRuling;
        if (!sel.disabled && !sel.hidden) { const there = h.referrer && [...sel.options].some(x => x.value === h.referrer); sel.value = there ? h.referrer : o ? o.ref : ''; }
      }
      /* 数字商品的格式与授权：自己写的不换，上一套带来的才换 */
      [[digital.form, 'format'], [digital.lic, 'licence']].forEach(([x, k]) => { if (!x.value.trim() || x.value === last[k]) x.value = h[k]; });
      if (!quoting) setTiers(h.refunds.length ? h.refunds.map(r => [r.percent, r.when]) : o ? o.tiers : S.defTiers);
      const nets = h.chains.filter(c => CAT.chains.some(x => x.id === c)); if (!parcel) setNets(nets.length ? nets : o ? o.nets : [defNet]);
      if (!fast.checked) {
        $('#f-open').value = h.open || (o ? o.open : ''); ownDays = ownConf = false; const [d, c] = siteTimes(); $('#f-dd').value = d; $('#f-cd').value = c; retime();
        if (o) { if (!h.deliver[k()]) { $('#f-dd').value = o.dd; ownDays = true; } if (!h.confirm[k()]) { $('#f-cd').value = o.cd; ownConf = true; } }
      }
      upd();
    }
    tplSel.addEventListener('change', () => useSet(tplSel.value));
    /* 这一页改过的几项：更新选中的那一套，或另存一套。与网站默认一样的不存，免得日后网站的建议到不了他 */
    const updK = el('button', { type: 'button', class: 'linkbtn', id: 'updtpl' }), newK = el('button', { type: 'button', class: 'linkbtn', id: 'savetpl' }, F.saveAs);
    const keepF = el('div', { class: 'field', id: 'fw-keep', hidden: true }, el('div', { class: 'keeps' }, updK, newK), el('p', { class: 'hint' }, F.keepHint));
    $('#f-again').before(keepF);
    const blank = { home: null, abroad: null, digital: null }, whole = t => { const v = Object.assign({}, GD.NOD, t ? GD.bare(t) : {}); v.deliver = Object.assign({}, blank, v.deliver); v.confirm = Object.assign({}, blank, v.confirm); v.elsewhere = v.elsewhere === 'ask' ? 'ask' : ''; v.duty = v.duty === 'paid' ? 'paid' : ''; return v; };
    const mine = () => GD.templates().find(t => t.id === tplId) || null;
    function toKeep(d) {
      const v = whole(mine()), k = kindNow(), site = siteTimes(), or = (x, own, usual) => own == null && x === usual ? null : x, same = (a, b) => JSON.stringify(a) === JSON.stringify(b);
      if (!d.phases) v.deliver[k] = or(d.deliveryDays, v.deliver[k], site[0]); v.confirm[k] = or(d.confirmDays, v.confirm[k], site[1]); v.open = or(d.openHours, v.open, 24);
      const l = d.tiers.map(t => ({ percent: t.pct, when: t.when })).sort((a, b) => a.percent - b.percent); if (v.refunds.length || !same(l.map(t => [t.percent, t.when]), S.defTiers)) v.refunds = l;
      if (d.how !== 'digital') v.note = d.delivery; if (d.how !== 'digital' && !d.buy && (v.shipFrom || d.shipFrom !== regionWas)) v.shipFrom = d.shipFrom || '';
      if (v.chains.length || !same(d.chains, [defNet])) v.chains = d.chains.slice().sort((a, b) => a - b);
      v.privateRuling = askRuling.checked ? null : false; if (!sel.disabled && !sel.hidden) v.referrer = sel.value;
      if (d.how === 'digital') { v.format = digital.form.value.trim(); v.licence = digital.lic.value.trim(); return v; }
      /* 运费在模板里留空的，这一件填了多少都不算改动 */
      const ship = freight.value, now = GD.shipOut(ship), leftOpen = (t, i) => v.shipping[i] && !v.shipping[i].freight && same(v.shipping[i].to, t.to) ? { to: t.to, freight: '' } : t;
      v.shipping = freight.plain && !v.shipping.length ? [] : now.shipping.map(leftOpen); v.elsewhere = now.elsewhere; if (ship.duty) v.duty = now.duty;
      v.bought = !!d.buy; if (d.buy && ownProofs) v.proofs = PROOFS.filter(k => d.proofs.includes(k)); return v;
    }
    const norm = v => JSON.stringify([v.deliver.home, v.deliver.abroad, v.deliver.digital, v.confirm.home, v.confirm.abroad, v.confirm.digital, v.open, v.refunds.map(r => [r.percent, r.when]), v.note, v.shipFrom, v.chains, v.shipping.map(t => [t.to, t.freight]), v.elsewhere, v.duty, v.bought, v.proofs, v.format, v.licence, v.privateRuling === false, v.referrer]);
    function paintKeep(d) {
      const t = mine(), off = !!quoting || fast.checked || !A.session.account || !!A.CAT.sample; keepF.hidden = off || norm(toKeep(d)) === norm(whole(t));
      updK.hidden = !t; updK.textContent = t ? F.upd(t.name) : ''; newK.hidden = GD.templates().length >= 20;
    }
    const keeping = f => () => { const d = read(), e = check(d), bad = e.dd || e.cd || e.open || e.tiers || e.nets || (d.how !== 'digital' && freight.check(true)); if (bad) return toast(bad); f(toKeep(d)); };
    updK.onclick = keeping(async v => { const t = mine(); updK.disabled = true; try { await GD.setTemplates('PUT', '/' + t.id, { name: t.name, terms: v }); house = mine(); toast(S.saved); } catch (x) { toast(x.code === 'E_RATE' ? S.rate : S.netErr); } updK.disabled = false; upd(); });
    newK.onclick = keeping(v => GD.templateSheet(v, t => { tplId = t.id; house = t; lastNote = $('#f-del').value; fillSel(); upd(); }));
    ready = true;
    const useDefault = () => { const t = GD.templates().find(x => x.default); fillSel(); if (t) useSet(t.id); };
    syncVar(); if (was) { await fill(); first = snap(); lastNote = first.note; fillSel(); } else useDefault();
    /* 继续报下一件：上一件填的仓储天数、网络与期限接着用 */
    if (quoting && quoting.keep) {
      const k = quoting.keep; if (k.tpl && k.tpl !== tplId && (k.tpl === 'site' || GD.templates().some(t => t.id === k.tpl))) useSet(k.tpl); if (k.fast !== fast.checked) { fast.checked = k.fast; syncFrom(); }
      if (k.nets.length) $$('#f-nets input').forEach(i => { i.checked = k.nets.includes(+i.value); });
      ['f-store', 'f-until', 'f-dd', 'f-cd', 'f-open'].forEach((id, i) => { const x = $('#' + id); if (x && k.v[i] != null) x.value = k.v[i]; }); ownDays = ownConf = true;
    }
    upd();
  }

  /* ---------- 上手页 ---------- */
  function pageStart() {
    const tabs = $$('.seg button[data-k]'), panes = $$('.guide');
    const pick = k => { tabs.forEach(b => { b.classList.toggle('on', b.dataset.k === k); b.setAttribute('aria-selected', b.dataset.k === k); }); panes.forEach(p => { p.hidden = p.dataset.k !== k; }); history.replaceState(null, '', '#' + k); };
    tabs.forEach(b => { b.onclick = () => pick(b.dataset.k); });
    const have = tabs.map(b => b.dataset.k);
    pick(have.includes(location.hash.slice(1)) ? location.hash.slice(1) : have[0]);
    addEventListener('hashchange', () => { const k = location.hash.slice(1); if (have.includes(k)) pick(k); });
    /* 买家区的上手页让 AI 装买家席，卖家区的装卖家席 */
    $('#deploy').onclick = () => A.sendAI('deploy', { role: A.ZONE });
    $$('[data-goagent]').forEach(a => { a.onclick = e => { e.preventDefault(); pick('agent'); scrollTo({ top: 0, behavior: 'smooth' }); }; });
    A.loadCatalog().catch(() => { });
  }

  /* ---------- 开店页（join.html，推广链接打开的就是它）：注册、填店铺、开张清单，接在同一页里 ---------- */
  async function pageJoin() {
    const box = $('#join'), O = S.op, G = S.lg; let inv = null, acct;
    try { await A.loadCatalog(); } catch (e) { return fail(box); }
    const who = qs.get('by') || qs.get('ref'); let gone = false;
    if (who) try { inv = await A.api('GET', '/invite/' + encodeURIComponent(who)); } catch (e) { gone = e.code === 'E_NOT_FOUND'; }
    acct = await A.me(); if (acct) await A.syncRecords();
    const go = k => { history.pushState(null, '', k ? '#' + k : location.pathname + location.search); draw(); scrollTo(0, 0); };
    const took = a => { acct = a; A.session.account = a; };
    addEventListener('popstate', draw); addEventListener('focus', async () => { if (acct && at() === 'list') { const a = await A.me(true).catch(() => null); if (a) { acct = a; draw(); } } });
    const at = () => !acct ? 'in' : location.hash === '#shop' || (!acct.opening && !acct.nickname) || location.hash !== '#list' && !acct.opening ? 'shop' : 'list';
    const bar = n => el('div', { class: 'opbar', 'aria-hidden': 'true' }, [1, 2, 3].map(k => el('i', { class: k <= n ? 'on' : '' })));
    const inviter = () => inv ? el('div', { class: 'opinv', id: 'op-inv' }, avatarOf({ address: '0x' + inv.tail.repeat(10), nickname: inv.nickname || '', avatar: inv.avatar ? A.ROOT + inv.avatar.replace(/^\//, '') : null }, 'lg'), el('div', {}, el('b', { dir: 'auto' }, inv.nickname || O.someone(inv.tail)), el('small', {}, O.by))) : null;
    const field = (id, label, attrs) => { const i = el('input', Object.assign({ class: 'inp', id, spellcheck: 'false' }, attrs)); return [el('label', { for: id }, label, i), i]; };
    let seq = 0;
    async function draw() {
      const my = ++seq, k = at(); if (k === 'in') return box.replaceChildren(landing());
      if (k === 'shop') return box.replaceChildren(shop());
      const v = await list(); if (my === seq) box.replaceChildren(v);
    }
    const after = a => { took(a); if (a.nickname && a.opening) go('list'); else go('shop'); };
    function landing() {
      const err = errBox(), [lu, u] = field('op-user', G.user, { placeholder: O.userPh, autocomplete: 'username', maxlength: 24, autocapitalize: 'off' }), [lp, p] = field('op-pass', G.pass, { type: 'password', placeholder: O.passPh, autocomplete: 'new-password' });
      const make = el('button', { type: 'submit', class: 'btn primary', id: 'op-make' }, O.make);
      const form = el('form', { class: 'form opform', novalidate: true, onsubmit: async e => {
        e.preventDefault(); err.classList.remove('on'); const name = u.value.trim().toLowerCase(), bad = t => { err.textContent = t; err.classList.add('on'); };
        if (!A.userOk(name)) { bad(G.eUser); return u.focus(); } if (p.value.length < 8) { bad(G.ePass); return p.focus(); }
        make.disabled = true; make.textContent = G.working; try { const a = await A.register(name, p.value); await A.syncRecords(true); after(a); } catch (x) { bad(A.loginErr(x)); make.disabled = false; make.textContent = O.make; }
      } }, el('h2', {}, O.reg), lu, lp, err, make);
      const other = id => () => { A.openLogin(after); if (id) { const b = $(id); if (b && !b.disabled) b.click(); } };
      form.append(el('div', { class: 'or' }, O.or), el('div', { class: 'opways' }, A.CONF.eravonLogin && !isIOS ? el('button', { type: 'button', class: 'btn', id: 'op-ev', onclick: other('#lg-eravon') }, O.ev) : null, el('button', { type: 'button', class: 'btn', id: 'op-wal', onclick: other('#lg-wallet') }, O.wal)), el('p', { class: 'swap' }, O.had, ' ', el('button', { type: 'button', class: 'linkbtn', id: 'op-in', onclick: other() }, S.login)));
      return el('div', { class: 'opin' }, el('div', { class: 'oplead' }, inviter(), gone ? el('p', { class: 'hint', id: 'op-gone' }, O.gone) : null, el('h1', {}, O.h), el('p', { class: 'lead' }, O.lead), el('ul', { class: 'oppts' }, O.pts.map(([t, s]) => el('li', {}, el('b', {}, t), el('span', {}, s))))), el('div', { class: 'opcardin login' }, form));
    }
    function shop() {
      const err = errBox(), [ln, n] = field('op-name', O.name, { maxlength: 24, value: acct.nickname || '' }), [lc, c] = field('op-city', O.city, { maxlength: 24, value: acct.city || '' }); let kind = acct.opening || (acct.agent ? 'agent' : 'sell');
      const pick = el('input', { type: 'file', accept: 'image/jpeg,image/png,image/webp', hidden: true }), slot = el('span', { class: 'avslot' }), face = () => slot.replaceChildren(acct.avatar ? avatarOf(A.shopProfile(acct), 'xl') : el('span', { class: 'opava' }, icon('plus', 22))); face();
      pick.onchange = async () => { const f = pick.files[0]; if (!f) return; try { took(await A.api('PUT', '/me/avatar', await A.avatarBlob(f), 'image/jpeg')); face(); } catch (e) { toast(e.code === 'E_TOO_LARGE' || e.code === 'E_FORM' ? S.badImg : S.netErr); } pick.value = ''; };
      const kinds = el('div', { class: 'opkind', role: 'radiogroup', 'aria-label': O.how }), paint = () => kinds.replaceChildren(...['sell', 'agent'].map(k => el('button', { type: 'button', role: 'radio', 'aria-checked': String(k === kind), class: k === kind ? 'on' : '', 'data-kind': k, onclick: () => { kind = k; paint(); } }, el('span', {}, el('b', {}, O[k][0]), el('small', {}, O[k][1])), el('i', {})))); paint();
      const save = async full => { err.classList.remove('on'); if (full && !n.value.trim()) { err.textContent = O.eName; err.classList.add('on'); return n.focus(); } cont.disabled = true; try { took(await A.api('PUT', '/me', { nickname: n.value.trim(), city: c.value.trim(), opening: kind })); go('list'); } catch (e) { cont.disabled = false; toast(S.netErr); } };
      const cont = el('button', { type: 'button', class: 'btn primary', id: 'op-cont', onclick: () => save(true) }, O.cont);
      return el('div', { class: 'opstep', id: 'op-shop' }, bar(2), el('h1', {}, O.shopT), el('div', { class: 'form' }, el('label', { class: 'opface' }, pick, slot, el('span', { class: 'faint' }, O.ava)), ln, err, lc, el('div', { class: 'opq' }, O.how), kinds, cont, el('button', { type: 'button', class: 'linkbtn opskip', id: 'op-skip', onclick: () => save(false) }, O.skip)));
    }
    async function list() {
      const l = await A.openSteps(acct), left = l.filter(x => !x.done), first = left[0], agent = acct.opening === 'agent';
      const li = (x, i) => el('li', { class: x.done ? 'ok' : x === first ? 'now' : '', 'data-step': x.k }, el('em', { 'aria-hidden': 'true' }, x.done ? icon('check', 13) : String(i + 1)), el('div', {}, el('b', {}, x.t), !x.done && x.s ? el('small', {}, x.s) : null), x.done ? el('span', { class: 'sr' }, O.done) : el('a', { class: 'btn sm' + (x === first ? ' primary' : ''), href: x.href, onclick: x.k === 'shop' ? e => { e.preventDefault(); go('shop'); } : null }, x.go));
      const words = acct.wordsKept ? null : el('ul', { class: 'oplist', id: 'op-words' }, el('li', {}, el('em', { 'aria-hidden': 'true' }, icon('lock', 13)), el('div', {}, el('b', {}, O.words), el('small', {}, O.wordsS)), el('button', { type: 'button', class: 'btn sm', id: 'op-backup', onclick: () => A.backupWords(acct, a => { took(a); draw(); }) }, O.backup)));
      return el('div', { class: 'opstep', id: 'op-list' }, bar(3), el('h1', {}, left.length ? O.left(left.length) : O.all), left.length ? null : el('p', { class: 'lead' }, agent ? O.allA : O.allS), el('ul', { class: 'oplist' }, l.map(li)), words, el('div', { class: 'opend' }, el('a', { class: left.length ? 'linkbtn' : 'btn primary', id: 'op-look', href: 'seller.html' }, left.length ? O.look : O.enter)));
    }
    draw();
  }
  /* 从清单出去办事的几页：顶上一行，回到清单 */
  if (['sell', 'sagent', 'sitems'].includes(PAGE)) A.me().then(async a => { const b = await A.openCard(a, true); if (b) $('main').prepend(b); }).catch(() => { });

  A.notifyBar = notifyBar; A.notified = notified; A.tokensBox = tokensBox; A.bindForm = bindForm;
  A.statusLine = statusLine;
  A.pages = Object.assign(A.pages || {}, { orders: pageOrders, me: pageMe, messages: pageMessages, sitems: pageSeller, sorders: pageSeller, sshop: pageSellerShop, sagent: pageSellerAgent, rulings: pageRulings, data: pageData, fees: pageFees, promote: pagePromote, paid: pagePaid, proven: pageProven, support: pageSupport, mailoff: pageMailOff, signin: pageSignin, join: pageJoin, sell: pageSell, start: pageStart, legal: () => { A.loadCatalog().catch(() => { }); } });
  (A.pages[PAGE] || (() => { }))();
})();
