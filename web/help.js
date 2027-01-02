/* 圣山市场 · 客服：每页右下角的小窗（问 AI、问客服由用户自己选），与只给客服账号看的后台（desk.html）。 */
(function () {
  'use strict';
  const A = window.AM;
  const { $, $$, PAGE, ROOT, LANG, S, ICON, el, icon, short, toast, fmtTime, copyText, avatarOf, emptyState, segOf, sheetOf } = A;
  const H = S.hp, U = S.sup;
  const errBox = () => el('div', { class: 'err', role: 'alert' });
  /* 正看着末尾时，新来的内容跟着留在末尾 */
  const atEnd = log => log.scrollHeight - log.scrollTop - log.clientHeight < 60;
  /* 停在底部的，内容后来变高（订单卡片补上进度）或窗口变矮时仍停在底部；自己往上翻过的不动 */
  function stay(log) {
    let end = true; log.addEventListener('scroll', () => { end = atEnd(log); }, { passive: true });
    const hold = () => { if (end) log.scrollTop = log.scrollHeight; };
    new ResizeObserver(hold).observe(log); new MutationObserver(() => requestAnimationFrame(hold)).observe(log, { childList: true, subtree: true });
    return log;
  }

  /* 边写边读的回答。on(全文) 随到随画；交回 { text, end }，end 是 ok、cut、declined 或 error */
  async function streamed(path, body, on, signal, cards) {
    const r = await fetch('/api' + path, { method: 'POST', signal, headers: Object.assign({ 'Content-Type': 'application/json' }, A.session.token ? { Authorization: 'Bearer ' + A.session.token } : {}), body: JSON.stringify(body) });
    if (!r.ok) { const j = await r.json().catch(() => null); throw Object.assign(new Error('http'), { code: j && j.error && j.error.code }); }
    const rd = r.body.getReader(), dec = new TextDecoder(); let buf = '', text = '', end = 'error';
    for (;;) {
      const { done, value } = await rd.read(); if (done) break;
      buf += dec.decode(value, { stream: true });
      for (let i; (i = buf.indexOf('\n\n')) >= 0;) {
        const l = buf.slice(0, i); buf = buf.slice(i + 2); if (!l.startsWith('data: ')) continue;
        const d = JSON.parse(l.slice(6)); if (d.again) { text = ''; on(text); } else if (d.orders) { if (cards) cards(d.orders, d.ask); } else if (d.t) { text += d.t; on(text); } else if (d.end) end = d.end;
      }
    }
    return { text: text.trim(), end };
  }
  /* 输入区：回车发送，Shift 加回车换行；随内容长高 */
  /* letter 为真的是写信：回车只换行，点「发送」才发出 */
  function composer(ph, run, label, most = 120, letter = false) {
    const ta = el('textarea', { class: 'ta', rows: 1, maxlength: 1000, placeholder: ph, 'aria-label': ph }), send = el('button', { type: 'button', class: 'btn primary', 'aria-label': S.send, title: S.send }, label || icon('up', 18));
    const fit = () => { ta.style.height = ''; ta.style.height = Math.min(most, ta.scrollHeight) + 'px'; };
    const go = async () => { const t = ta.value.trim(); if (!t || send.disabled) return; send.disabled = true; ta.value = ''; fit(); try { if (await run(t) === false) { ta.value = t; fit(); } } finally { send.disabled = false; } };
    send.addEventListener('click', go); ta.addEventListener('input', fit);
    ta.addEventListener('keydown', e => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing && !letter) { e.preventDefault(); go(); } });
    return { el: el('div', { class: 'composer' }, ta, send), ta, fit, go, set: t => { ta.value = t; fit(); } };
  }
  const bubble = (mine, text, at) => el('div', { class: 'msg' + (mine ? ' mine' : '') }, el('div', { class: 'b', dir: 'auto' }, text), at ? el('small', {}, fmtTime(at).slice(5)) : null);

  /* ---------- 小窗 ---------- */
  const KEY = 'am.help', box_ = () => window.AkhuzanApp || window.AMN ? localStorage : sessionStorage, kept = (() => { try { return JSON.parse(box_().getItem(KEY)) || {}; } catch (e) { return {}; } })();
  /* 与 AI 的对话显示在这个标签页里；服务器存 90 天供客服查看，不带账号。chat 是这个标签页给它起的编号，清除时一并删掉服务器上的 */
  const st = { view: kept.view || 'pick', turns: Array.isArray(kept.turns) ? kept.turns : [], chat: /^[0-9a-f]{32}$/.test(kept.chat) ? kept.chat : null, open: !!kept.open };
  const keep = () => { try { box_().setItem(KEY, JSON.stringify(st)); } catch (e) { } };
  /* 从桌面打开的，几屏同时开着：小窗每次打开时，对话从存着的那一份读起 */
  const reread = () => { if (window.AMN) try { const k = JSON.parse(box_().getItem(KEY)); if (k) { st.turns = Array.isArray(k.turns) ? k.turns : []; st.chat = k.chat || null; } } catch (e) { } };
  let key, panel, stop = null, offers = {};
  const leave = () => { if (stop) { stop(); stop = null; } };

  function mount() {
    key = el('button', { type: 'button', class: 'hpkey', 'aria-label': H.t, title: H.t, 'aria-expanded': 'false', onclick: () => toggle() }, icon('help', 24), /* 只为客服的回复亮，不随别的未读 */ el('i', { class: 'unread', 'data-own': '', hidden: true }));
    panel = el('section', { class: 'hppanel', role: 'dialog', 'aria-label': H.t, hidden: true });
    panel.addEventListener('keydown', e => { if (e.key === 'Escape') toggle(false); });
    document.body.append(panel, key); document.body.classList.add('has-help');
    if (st.open && innerWidth > 760) toggle(true, true);
    news(); setInterval(() => { if (!document.hidden && panel.hidden) news(); }, 60000);
  }
  /* 客服有了回复：小圆点 */
  async function news() {
    if (!A.session.token || !offers.chat) return;
    try { const l = await A.api('GET', '/conversations'); $('.unread', key).hidden = !l.some(c => c.support && c.role === 'buyer' && c.unread); } catch (e) { }
  }
  function toggle(on = panel.hidden, still) {
    reread(); st.open = on; keep(); key.setAttribute('aria-expanded', on); key.classList.toggle('on', on); $('.ic', key).replaceWith(icon(on ? 'x' : 'help', on ? 20 : 24));
    clearTimeout(toggle.t);
    if (on) { panel.hidden = false; panel.classList.toggle('still', !!still); requestAnimationFrame(() => panel.classList.add('on')); show(); }
    else { leave(); panel.classList.remove('on', 'still'); toggle.t = setTimeout(() => { panel.hidden = true; }, 180); key.focus({ preventScroll: true }); }
  }
  function show(v) {
    leave(); reread(); if (v) st.view = v;
    if (st.view === 'ai' && !offers.ai || st.view === 'man' && !offers.chat) st.view = 'pick';
    keep(); panel.dataset.view = st.view; ({ pick, ai, man })[st.view]();
  }
  const head = (t, back, ...acts) => el('header', {}, back ? el('button', { type: 'button', class: 'iconbtn hpback', 'aria-label': H.back, title: H.back, html: ICON.left, onclick: () => show('pick') }) : null, el('b', {}, t), ...acts, el('button', { type: 'button', class: 'iconbtn hpx', 'aria-label': S.close, title: S.close, html: ICON.x, onclick: () => toggle(false) }));

  function pick() {
    const way = (id, ic, t, s, go) => el('button', { type: 'button', class: 'hpway', id, onclick: go }, el('span', { class: 'hpic' }, icon(ic, 20)), el('span', { class: 'm' }, el('b', {}, t), el('small', {}, s)), icon('right', 14));
    panel.replaceChildren(head(H.t), el('div', { class: 'hpbody hppick' }, el('p', { class: 'hphi' }, H.hi),
      offers.ai ? way('hp-ai', 'bot', H.ai, H.aiS, () => show('ai')) : null, offers.chat ? way('hp-man', 'chat', H.man, H.manS, () => show('man')) : null,
      el('p', { class: 'hint' }, U.safe)));
  }

  /* 小窗里的一栏。「消息」页用大屏接着聊时，画进那边的一栏（见 fill） */
  const small = () => ({ el: panel, at: () => !panel.hidden, wide: false, head: (t, ...acts) => head(t, true, ...acts), man: () => show('man') });
  const wideKey = go => el('button', { type: 'button', class: 'iconbtn', id: 'hp-wide', 'aria-label': H.wide, title: H.wide, html: ICON.wide, onclick: go });
  /* 离开小窗去「消息」页：小窗收起，话留着 */
  const depart = to => { leave(); st.open = false; keep(); location.href = to; };
  /* 客服会话在「消息」页里就是一段普通会话：没有的先开一段。text 是还没发出的话，带过去 */
  async function toManual(text) {
    if (!A.session.token) return A.openLogin(() => toManual(text));
    try { const id = (await A.api('POST', '/support', {})).id; if (text) A.draft.set('say', { id, text: text.slice(0, 2000) }); if (PAGE === 'messages' && A.ZONE === 'buyer') { leave(); if (location.hash === '#c=' + id) location.reload(); else location.hash = 'c=' + id; } else depart('messages.html#c=' + id); } catch (e) { toast(e.code === 'E_RATE' ? S.rate : S.netErr); }
  }

  /* 气泡里的长编号只露头尾；模型偶尔写的星号去掉 */
  const neat = s => String(s || '').replace(/\*\*/g, '').replace(/0x[0-9a-fA-F]{40,64}/g, short);

  /* AI 查到的订单，一张卡一单：图、商品名、店铺、价格、进度、期限与结果。内容取自本站公开的订单记录，不是 AI 写的，AI 也没有这张卡。
     登录后看自己的单，补上只有当事人看得到的：隐私订单的商品名与图、代购填的进度与运单 */
  const SEND = new Set(['ordered', 'packed', 'quoted', 'paid', 'stored', 'checked']), OUT = new Set(['shipped', 'sent', 'customs']);
  let mineP = null; const mineOf = () => mineP || (mineP = A.session.token ? A.api('GET', '/buying').catch(() => null) : Promise.resolve(null));
  function orderCard(o, foot) {
    const box = el('article', { class: 'hpord', 'data-order': o.order }), usdc = n => `${A.num(String(+Number(n).toFixed(6)))} USDC`;
    const paint = (mine, all) => {
      const sp = A.shopOf(A.sellerOf(o.seller) || { address: o.seller }), it = A.itemOf(o.item), closed = o.status === 'closed', price = Number(o.price);
      const due = o.status === 'opened' ? [S.deliver, o.deliverBy] : o.status === 'delivered' ? [S.confirm, o.confirmBy] : null, secs = due && due[1] ? (Date.parse(due[1]) - Date.now()) / 1000 : null;
      const said = (o.steps || []).filter(s => OUT.has(s.step) || s.step === 'received').map(s => ({ step: s.step === 'received' ? 'received' : 'shipped', at: s.at })), one = said.filter((s, i) => said.findIndex(x => x.step === s.step) === i);
      const track = foot || o.stages > 1 && !mine ? null : mine && !A.bu.shipsOwn(mine.kind) && mine.kind !== 'digital' ? A.bu.track(mine, all) : A.bu.ownTrack(Object.assign({}, o, { steps: one }), !!mine && mine.kind === 'digital', mine && A.bu.shipsOwn(mine.kind) ? mine : null);
      const bps = closed && o.refundBps != null && !['released', 'refunded', 'resigned'].includes(o.outcome) ? o.refundBps : null;
      box.replaceChildren(...[
        el('div', { class: 'hpot' }, o.image ? el('img', { src: A.imgSha(o.image, 480), alt: '', loading: 'lazy' }) : el('span', { class: 'noimg' }, icon(o.hidden ? 'shield' : 'box', 22)),
          el('div', { class: 'm' }, el(it ? 'a' : 'b', { class: 't', dir: 'auto', href: it ? 'item.html?id=' + it.id : null }, o.title || (o.hidden ? S.pv.order : H.ord)),
            el('span', { class: 'by' }, avatarOf(sp), el('span', { dir: 'auto' }, sp.nickname)),
            el('span', { class: 'pr' }, el('b', {}, A.num(o.price)), ' USDC'))),
        el('div', { class: 'hpos' }, el('span', { class: 'st' + (closed ? ' end' : o.status === 'disputed' ? ' hot' : '') }, closed ? A.outcomeText(o) : S.stLine[o.status] || ''), secs == null ? null : el('span', { class: 'due' + (secs < 86400 ? ' hot' : '') }, due[0] + S.sep + (secs > 0 ? S.leftT(A.dur(secs >= 2 * 86400 ? Math.floor(secs / 86400) * 86400 : secs >= 7200 ? Math.floor(secs / 3600) * 3600 : Math.max(60, Math.floor(secs / 60) * 60))) : S.overdue))),
        bps == null ? null : el('div', { class: 'hpsplit' }, el('i', { 'aria-hidden': 'true' }, el('u', { style: `width:${bps / 100}%` })), el('span', {}, `${H.toBuyer} `, el('b', {}, usdc(price * bps / 1e4))), el('span', {}, `${H.toSeller} `, el('b', {}, usdc(price - price * bps / 1e4)))),
        track ? el('div', { class: 'hptrack' }, track) : null,
        el('div', { class: 'hpof' }, el('a', { class: 'net', href: A.scan('address', o.order, o.chain), target: '_blank', rel: 'noopener', title: S.scan || S.open }, A.netName(o.chain), icon('ext', 12)), o.events.length ? el('span', { class: 'when' }, A.fmtDate(o.events[0].at)) : null,
          foot || (mine ? el('a', { class: 'btn sm', href: mine.role === 'buyer' ? 'orders.html' : 'seller-orders.html?k=' + o.seller }, A.bu.T.seeOrder) : null))].filter(Boolean));
    };
    paint();
    if (A.session.token) mineOf().then(async d => { const m = d && d.orders.find(x => x.order === o.order && x.chain === o.chain); if (o.hidden) await A.pv.fill([o]).catch(() => { }); if (m || o.hidden) paint(m, d); });
    return box;
  }
  /* pickOne 有的，是在问「是哪一张」：每张卡一枚「是这张」 */
  function orderCards(l, pickOne) {
    return el('div', { class: 'hpords' }, l.map(o => orderCard(Object.assign({}, o), pickOne ? el('button', { type: 'button', class: 'btn sm primary', onclick: () => pickOne(H.isIt(o.order), `${H.yes}${H.colon}${o.title || (o.hidden ? S.pv.order : H.ord)}`) }, H.yes) : null)),
      pickOne ? el('button', { type: 'button', class: 'linkbtn', onclick: () => pickOne(H.notIt) }, H.no) : null);
  }

  function ai(h = small()) {
    const log = stay(el('div', { class: 'log', 'aria-live': 'polite' })), err = errBox();
    const over = el('button', { type: 'button', class: 'linkbtn', id: 'hp-over', onclick: () => handOver(h) }, H.over);
    const wipe = el('button', { type: 'button', class: 'iconbtn', id: 'hp-wipe', 'aria-label': H.wipe, title: H.wipe, html: ICON.trash, onclick: () => { leave(); if (st.chat) A.api('DELETE', '/support/ask/' + st.chat).catch(() => toast(S.netErr)); st.turns = []; st.chat = null; keep(); ai(h); } });
    const eg = el('div', { class: 'hpeg' }, H.eg.map(q => el('button', { type: 'button', class: 'chip', onclick: () => { box.set(q); box.go(); } }, q)));
    const paint = () => { wipe.hidden = !st.turns.length; eg.hidden = !!st.turns.length; over.hidden = !offers.chat || !st.turns.length; };
    const fail = m => { err.textContent = m; err.classList.add('on'); log.scrollTop = log.scrollHeight; };
    /* 最后一次回答带着的卡片才有键；往下聊了就只留卡片 */
    let shows = null;
    const pickOne = (q, show) => { if (st.turns.at(-1)?.from !== 'ai') return; shows = show || null; box.set(q); box.go(); };
    const cardsOf = (t, last) => t.orders ? orderCards(t.orders, last && t.ask ? pickOne : null) : null, words = t => neat(t.show || t.text);
    const box = composer(H.ph, async q => {
      const show = shows; shows = null; $$('.hpords button', log).forEach(b => b.remove());
      err.classList.remove('on'); const ctl = new AbortController(); leave(); stop = () => ctl.abort();
      const was = st.turns.slice(); st.turns.push(Object.assign({ from: 'me', text: q }, show ? { show } : {})); if (!st.chat) st.chat = [...crypto.getRandomValues(new Uint8Array(16))].map(b => b.toString(16).padStart(2, '0')).join(''); keep(); paint();
      const mine = bubble(true, neat(show || q)), out = bubble(false, ''), b = $('.b', out); b.classList.add('wait'); b.setAttribute('aria-label', H.busy); b.append(el('i'), el('i'), el('i')); log.append(mine, out); log.scrollTop = log.scrollHeight; let orders = null, shown = null, ask = false;
      let r; try { r = await streamed('/support/ask', { lang: LANG, turns: st.turns.slice(-20).map(t => ({ from: t.from, text: t.text })), chat: st.chat }, t => { const end = atEnd(log); if (t) { b.classList.remove('wait'); b.textContent = neat(t); } if (end) log.scrollTop = log.scrollHeight; }, ctl.signal, (l, a) => { ask = !!a; orders = (orders || []).concat(l).filter((o, i, a) => a.findIndex(x => x.order === o.order) === i).slice(0, 3); const n = orderCards(orders, ask ? () => { } : null); $$('button', n).forEach(b => { b.disabled = true; }); if (shown) shown.replaceWith(n); else out.after(n); shown = n; }); }
      catch (e) { if (e.name === 'AbortError') { st.turns = was; keep(); return; } r = { text: '', end: e.code === 'E_RATE' ? 'day' : 'error' }; }
      if ((r.end === 'ok' || r.end === 'cut') && r.text) { b.classList.remove('wait'); b.textContent = neat(r.text); const t = { from: 'ai', text: r.text.slice(0, 6000) }; if (orders) { t.orders = orders; t.ask = ask; } st.turns.push(t); keep(); if (shown) { shown.replaceWith(cardsOf(t, true)); log.scrollTop = log.scrollHeight; } if (r.end === 'cut') fail(H.cut); return; }
      /* 没答成：问题留在输入框里，可以再试或转给客服 */
      mine.remove(); out.remove(); if (shown) shown.remove(); st.turns = was; keep(); paint(); fail(r.end === 'declined' ? H.eNo : r.end === 'day' ? H.eDay : H.eAi); return false;
    });
    log.append(el('p', { class: 'hint hpnote' }, H.aiNote), ...st.turns.flatMap((t, i) => [bubble(t.from === 'me', words(t)), cardsOf(t, i === st.turns.length - 1)]).filter(Boolean), eg);
    if (h.wide) { box.ta.placeholder = H.ph; $('.btn', box.el).replaceChildren(S.send); }
    h.el.replaceChildren(h.head(H.ai, h.wide ? null : wideKey(() => { const t = box.ta.value.trim(); if (t) A.draft.set('ask', t); depart('messages.html#ai'); }), wipe), log, err, over, box.el);
    if (h.wide) { const t = A.draft.get('ask'); if (t) { A.draft.del('ask'); box.set(t); } } paint(); log.scrollTop = log.scrollHeight; if (innerWidth > 760) box.ta.focus();
  }
  /* 转给客服：把这次与 AI 的对话放进输入框，由用户看过再发 */
  function handOver(h) {
    const t = H.gave + '\n' + st.turns.slice(-6).map(x => (x.from === 'me' ? H.me : 'AI') + H.colon + x.text).join('\n');
    if (h.wide) return toManual(t);
    show('man'); man.fill = t.slice(0, 1000); if (man.box) { man.box.set(man.fill); man.fill = null; }
  }

  function man() {
    man.box = null; const at = () => st.view === 'man' && !panel.hidden;
    const letter = offers.email ? el('p', { class: 'hint' }, H.orMail, ' ', el('a', { href: 'mailto:' + offers.email, dir: 'ltr' }, offers.email)) : null;
    if (!A.session.token) return panel.replaceChildren(head(H.man, true), el('div', { class: 'hpbody hpin' }, el('p', {}, H.needIn), el('button', { type: 'button', class: 'btn primary', id: 'hp-login', onclick: () => A.openLogin(() => { A.paintAccount(); if (at()) show('man'); }) }, S.login), letter));
    const log = el('div', { class: 'log', 'aria-live': 'polite' }), err = errBox(), tip = el('p', { class: 'hint hpnote' }, H.wait), more = el('p', { class: 'hint hpnote', hidden: true }, el('a', { href: 'me.html#notify' }, H.noti));
    let id = null, last = 0, timer = null, me = null, gone = false;
    stop = () => { gone = true; clearInterval(timer); };
    const fail = m => { err.textContent = m; err.classList.add('on'); };
    const add = l => { const end = atEnd(log); for (const m of l) { if (m.id <= last) continue; last = m.id; log.append(bubble(m.from === me, m.text, m.at)); } if (end) log.scrollTop = log.scrollHeight; };
    const poll = async () => { if (id == null) return; try { add((await A.api('GET', `/conversations/${id}?after=${last}`)).messages); err.classList.remove('on'); } catch (e) { if (e.code === 'E_AUTH') show('man'); } };
    man.box = composer(S.msgPh, async t => {
      err.classList.remove('on');
      try { if (id == null) id = (await A.api('POST', '/support', {})).id; await A.api('POST', `/conversations/${id}/messages`, { text: t }); await poll(); log.scrollTop = log.scrollHeight; return true; }
      catch (e) { fail(e.code === 'E_RATE' ? S.rate : S.netErr); return false; }
    });
    log.append(tip, more); panel.replaceChildren(head(H.man, true, wideKey(() => toManual(man.box.ta.value.trim()))), log, err, el('p', { class: 'hint cnote' }, U.note), man.box.el); if (man.fill) { man.box.set(man.fill); man.fill = null; } if (innerWidth > 760) man.box.ta.focus();
    (async () => {
      try {
        const a = await A.me(); if (gone) return; if (!a) { A.session.account = null; return show('man'); } me = a.address;
        const c = (await A.api('GET', '/conversations')).find(x => x.support && x.role === 'buyer'); if (gone) return;
        if (c) { id = c.id; await poll(); log.scrollTop = log.scrollHeight; $('.unread', key).hidden = true; A.paintUnread(); }
        more.hidden = A.notified(await A.api('GET', '/me/notify'));
      } catch (e) { if (!gone) fail(S.netErr); }
      if (!gone) timer = setInterval(() => { if (!document.hidden) poll(); }, 3000);
    })();
  }
  /* 「消息」页里的一段：与小窗是同一段对话 */
  const fill = (paneEl, back) => { offers = (A.CONF && A.CONF.support) || {}; leave(); ai({ el: paneEl, wide: true, head: (t, ...acts) => el('header', { class: 'chead' }, back, el('span', { class: 'hpic' }, icon('bot', 18)), el('b', {}, t), ...acts) }); };
  A.help = { fill, leave, last: () => (reread(), st.turns.filter(t => t.from === 'me').at(-1) || {}).text, open: v => { if (!panel) return false; if (panel.hidden) { st.view = v; toggle(true); } else show(v); return true; } };
  if (!['messages', 'desk', 'judge', 'signin', 'paid', 'proven', 'mailoff'].includes(PAGE)) A.loadCatalog().then(() => { offers = (A.CONF && A.CONF.support) || {}; if (offers.ai || offers.chat) mount(); }, () => { });

  /* ---------- 后台：只有配置里写明的客服账号打得开，别的账号看到的是没有这一页 ---------- */
  async function desk() {
    const box = $('#desk'), D = DW[LANG === 'zh' ? 'zh' : 'en'];
    try { await A.loadCatalog(); } catch (e) { return box.replaceChildren(emptyState(S.loadErr)); }
    const me = await A.me();
    if (!me) return box.replaceChildren(emptyState(D.in, null, el('button', { type: 'button', class: 'btn primary', id: 'dk-login', onclick: () => A.openLogin(() => location.reload()) }, S.login)));
    let info; try { info = await A.api('GET', '/desk'); } catch (e) { return box.replaceChildren(emptyState(e.code === 'E_NOT_FOUND' ? D.none : S.netErr, null, el('a', { class: 'btn', href: 'index.html' }, S.home))); }
    let convs = [], only = 'wait', cur = null, last = 0, draftStop = null;
    const listEl = el('div', { class: 'clist' }), pane = el('div', { class: 'cpane' }), bar = el('div', { class: 'dkbar' }), filt = el('div', {}), wrap = el('div', { class: 'msgs dk' }, el('div', { class: 'dkside' }, filt, listEl), pane);
    const name = p => p.nickname || short(p.address), prof = p => ({ address: p.address, nickname: name(p), avatar: p.avatar ? ROOT + p.avatar.replace(/^\//, '') : null });
    const waiting = () => convs.filter(c => c.waiting);
    function drawBar() {
      const a = info.ai, sw = a ? el('input', { type: 'checkbox', role: 'switch', id: 'dk-ai', checked: a.on, 'aria-label': D.ai, onchange: async e => { const want = e.target.checked; try { info = await A.api('PUT', '/desk', { ai: want }); toast(want ? D.aiOn : D.aiOff); } catch (x) { toast(S.netErr); } drawBar(); } }) : null;
      bar.replaceChildren(el('div', { class: 'box' },
        el('label', { class: 'row swrow' }, el('span', { class: 'k' }, D.ai), el('span', { class: 'v' }, a ? el('span', { class: 'faint' }, D.used(a.today, a.perDay)) : el('span', { class: 'faint' }, D.noAi), sw ? el('span', { class: 'switch solo' }, sw, el('span', { class: 'knob', 'aria-hidden': 'true' })) : null)),
        el('div', { class: 'row' }, el('span', { class: 'k' }, D.mcp), el('span', { class: 'v' }, el('button', { type: 'button', class: 'btn sm', id: 'dk-mcp', onclick: () => A.sendAI('desk', { site: (A.CONF && A.CONF.siteOrigin) || location.origin }) }, S.toai.k), el('a', { class: 'btn sm', href: 'me.html#security' }, D.token))),
        el('div', { class: 'row' }, el('span', { class: 'k' }, S.nt.k), el('span', { class: 'v' }, el('a', { class: 'btn sm', href: 'me.html#notify' }, D.noti)))));
    }
    /* 站内会话与邮件排在一起：邮件的编号前加 m */
    const mailRow = m => ({ id: 'm' + m.id, mail: true, peer: { address: m.address, nickname: m.name || m.address }, lastText: [D.mail, m.subject, m.lastText].filter(Boolean).join(S.sep), lastAt: m.lastAt, waiting: m.waiting });
    const hashOf = id => String(id)[0] === 'm' ? '#m=' + String(id).slice(1) : '#c=' + id;
    function drawList() {
      const w = waiting().length, l = only === 'wait' ? waiting() : convs;
      filt.replaceChildren(segOf([['wait', D.wait + (w ? ' ' + w : '')], ['all', D.all], ...(info.ai ? [['ai', D.chats]] : [])], only, k => { only = k; drawList(); if (k === 'ai') loadChats(); }));
      if (only === 'ai') return listEl.replaceChildren(...(chats && chats.length ? chats.map(c => el('a', { class: 'crow2' + ('a' + c.id === cur ? ' on' : ''), href: '#a=' + c.id }, el('div', { class: 'meta' }, el('b', { dir: 'auto' }, c.first), el('span', {}, [D.asked(c.asked), LANGS[c.lang] || c.lang].join(S.sep))), el('div', { class: 'side' }, el('small', {}, fmtTime(c.lastAt).slice(5))))) : [el('div', { class: 'empty-s' }, chats ? D.noChats : S.readingList)]));
      listEl.replaceChildren(...(l.length ? l.map(c => el('a', { class: 'crow2' + (c.id === cur ? ' on' : ''), href: hashOf(c.id) }, avatarOf(prof(c.peer), 'lg'), el('div', { class: 'meta' }, el('b', {}, name(c.peer)), el('span', { dir: 'auto' }, c.lastText || '')), el('div', { class: 'side' }, el('small', {}, fmtTime(c.lastAt).slice(5)), c.waiting ? el('i', { class: 'dkdot', title: D.wait }) : null)))
        : [el('div', { class: 'empty-s' }, only === 'wait' ? D.clear : D.empty)]));
    }
    /* 用户与 AI 的对话：只看，不能回。没有账号，不知道是谁问的 */
    let chats = null; const LANGS = { zh: '中文', en: 'English', es: 'Español', ar: 'العربية', fr: 'Français', id: 'Indonesia' };
    async function loadChats() { try { chats = (await A.api('GET', '/desk/ai')).chats; } catch (e) { toast(S.netErr); } if (only === 'ai') drawList(); }
    async function openChat(id) {
      let t; try { t = await A.api('GET', '/desk/ai/' + id.slice(1)); } catch (e) { return pane.replaceChildren(emptyState(e.code === 'E_NOT_FOUND' ? D.chatGone : S.netErr)); } if (id !== cur) return;
      const ENDS = { cut: D.endCut, declined: D.endNo, error: D.endBad, left: D.endLeft };
      log = el('div', { class: 'log' }, el('p', { class: 'hint hpnote' }, D.chatNote), ...t.turns.map(x => { const n = bubble(x.from === 'ai', neat(x.text) || '—', x.at); if (ENDS[x.end]) $('.b', n).append(el('p', { class: 'dkf warn' }, ENDS[x.end])); return n; }));
      pane.replaceChildren(el('header', { class: 'chead' }, el('a', { class: 'back iconbtn', href: '#', 'aria-label': H.back, html: ICON.left }), el('div', { class: 'dkwho' }, el('b', {}, D.chats), el('small', {}, LANGS[t.lang] || t.lang))), log); log.scrollTop = 0;
    }
    async function load() {
      try {
        const [l, m] = await Promise.all([A.api('GET', '/conversations'), info.mail ? A.api('GET', '/desk/mail') : { mail: [] }]);
        convs = l.filter(c => c.support && c.role === 'seller' && c.lastText).concat(m.mail.map(mailRow)).sort((a, z) => String(z.lastAt).localeCompare(String(a.lastAt))); drawList();
      } catch (e) { if (!convs.length) listEl.replaceChildren(el('div', { class: 'empty-s' }, S.netErr)); }
    }
    let log, reply;
    const add = l => { const end = atEnd(log); for (const m of l) { if (m.id <= last) continue; last = m.id; log.append(bubble(m.from === me.address, m.text, m.at)); } if (end) log.scrollTop = log.scrollHeight; };
    async function poll() { if (cur == null) return; const id = cur; if (String(id)[0] === 'a') return; if (String(id)[0] === 'm') return pollMail(id); try { const r = await A.api('GET', `/conversations/${id}?after=${last}`); if (id === cur) add(r.messages); } catch (e) { } }
    /* 「AI 拟稿」：写进输入框，由客服改过再发。what 是 { id } 或 { mail } */
    const drafter = (what, fail, err, most) => !info.ai ? null : el('button', { type: 'button', class: 'btn', id: 'dk-draft', onclick: async e => {
      const ai = e.currentTarget, box_ = reply, ctl = new AbortController(); err.classList.remove('on'); ai.disabled = true; ai.textContent = D.drafting; draftStop = () => ctl.abort();
      try { const r = await streamed('/desk/draft', what, x => box_.set(x), ctl.signal); if (r.end === 'ok' || r.end === 'cut') box_.set(r.text.slice(0, most)); else { box_.set(''); fail(r.end === 'declined' ? D.eNo : D.eAi); } }
      catch (x) { if (x.name !== 'AbortError') fail(x.code === 'E_FORM' ? D.answered : x.code === 'E_RATE' ? D.eDay : D.eAi); }
      draftStop = null; ai.disabled = false; ai.textContent = D.draft; box_.ta.focus();
    } }, D.draft);
    /* 一封来信：引用的旧信收起来；发件人没通过核对的写明 */
    const quoteAt = s => { const m = /\n(?=>|On [^\n]{5,200} wrote:\s*(\n|$)|在[^\n]{4,200}写道[:：]|-{3,}\s*(原始邮件|Original Message)|发件人[:：])/.exec(s); return m && m.index > 0 ? m.index : -1; };
    function mailBubble(l) {
      const at = l.out ? -1 : quoteAt(l.text), n = bubble(l.out, at < 0 ? l.text || D.noText : l.text.slice(0, at).trim(), l.at), b = $('.b', n);
      if (at >= 0) b.append(el('details', { class: 'dkq' }, el('summary', {}, D.quoted), el('div', {}, l.text.slice(at).trim())));
      if (l.files.length) b.append(el('p', { class: 'dkf' }, icon('save', 13), D.files(l.files.join(S.comma))));
      if (l.verified === false) b.append(el('p', { class: 'dkf warn' }, D.unverified));
      return n;
    }
    const addMail = l => { const end = atEnd(log); for (const m of l) { if (m.id <= last) continue; last = m.id; log.append(mailBubble(m)); } if (end) log.scrollTop = log.scrollHeight; };
    async function pollMail(id) { try { const t = await A.api('GET', '/desk/mail/' + id.slice(1)); if (id === cur) addMail(t.letters); } catch (e) { } }
    async function openMail(id) {
      let t; try { t = await A.api('GET', '/desk/mail/' + id.slice(1)); } catch (e) { return pane.replaceChildren(emptyState(e.code === 'E_NOT_FOUND' ? D.gone : S.netErr)); } if (id !== cur) return;
      log = el('div', { class: 'log' }); const err = errBox(), fail = m => { err.textContent = m; err.classList.add('on'); }, who = t.name || t.address;
      reply = composer(D.phMail, async x => { err.classList.remove('on'); try { await A.api('POST', '/desk/mail/' + id.slice(1), { text: x }); await pollMail(id); log.scrollTop = log.scrollHeight; toast(D.sent); load(); return true; } catch (e) { fail(e.code === 'E_FORM' ? D.eBox : e.code === 'E_RATE' ? D.eMany : D.eMail); return false; } }, S.send, 300, true);
      reply.ta.maxLength = 2600;
      const ai = drafter({ mail: +id.slice(1) }, fail, err, 2600); if (ai) reply.el.lastChild.before(ai);
      let sure = null; const del = el('button', { type: 'button', class: 'iconbtn', id: 'dk-del', 'aria-label': D.del, title: D.del, html: ICON.trash, onclick: () => { const go = el('button', { type: 'button', class: 'btn danger', id: 'dk-del-go', onclick: async () => { go.disabled = true; try { await A.api('DELETE', '/desk/mail/' + id.slice(1)); sure.close(); toast(D.deleted); location.hash = ''; load(); } catch (e) { go.disabled = false; toast(S.netErr); } } }, D.del); sure = sheetOf(D.del, el('p', {}, D.delSure(who)), go); } });
      pane.replaceChildren(el('header', { class: 'chead' }, el('a', { class: 'back iconbtn', href: '#', 'aria-label': H.back, html: ICON.left }), avatarOf(prof({ address: t.address, nickname: who })), el('div', { class: 'dkwho' }, el('b', { dir: 'auto' }, t.subject || D.noSubject), el('small', { dir: 'auto' }, t.name ? `${t.name} <${t.address}>` : t.address)), el('button', { type: 'button', class: 'iconbtn', 'aria-label': D.copyMail, title: D.copyMail, html: ICON.copy, onclick: e => copyText(t.address, e.currentTarget) }), del), log, err, reply.el);
      addMail(t.letters); log.scrollTop = log.scrollHeight;
    }
    async function open(id) {
      if (draftStop) draftStop(); cur = id; last = 0; wrap.classList.toggle('open', id != null); drawList();
      if (String(id)[0] === 'm') return openMail(id);
      if (String(id)[0] === 'a') return openChat(id);
      if (id == null) return pane.replaceChildren(el('div', { class: 'empty' }, el('p', {}, S.pickConv)));
      let t; try { t = await A.api('GET', '/conversations/' + id); } catch (e) { return pane.replaceChildren(emptyState(S.netErr)); } if (id !== cur) return;
      if (!t.support) return location.replace('seller-messages.html#c=' + id);
      log = el('div', { class: 'log' }); const err = errBox(), fail = m => { err.textContent = m; err.classList.add('on'); };
      reply = composer(D.ph, async x => { err.classList.remove('on'); try { await A.api('POST', `/conversations/${id}/messages`, { text: x }); await poll(); log.scrollTop = log.scrollHeight; load(); return true; } catch (e) { fail(e.code === 'E_RATE' ? S.rate : S.netErr); return false; } }, S.send, 260);
      reply.ta.maxLength = 2000;
      const ai = drafter({ id }, fail, err, 2000);
      if (ai) reply.el.lastChild.before(ai);
      pane.replaceChildren(el('header', { class: 'chead' }, el('a', { class: 'back iconbtn', href: '#', 'aria-label': H.back, html: ICON.left }), avatarOf(prof(t.peer)), el('b', {}, name(t.peer)), el('button', { type: 'button', class: 'iconbtn', 'aria-label': D.copy, title: D.copy, html: ICON.copy, onclick: e => copyText(t.peer.address, e.currentTarget) })), log, err, reply.el);
      add(t.messages); log.scrollTop = log.scrollHeight; A.paintUnread();
    }
    const go = () => { const m = /([cma])=(\d+)/.exec(location.hash); if (m && m[1] === 'a' && only !== 'ai') { only = 'ai'; loadChats(); } open(m ? m[1] === 'c' ? +m[2] : m[1] + m[2] : null); };
    box.replaceChildren(el('div', { class: 'pagehead' }, el('h1', {}, D.t)), bar, wrap); drawBar(); await load(); addEventListener('hashchange', go); go();
    setInterval(() => { if (!document.hidden) { poll(); load(); if (only === 'ai') loadChats(); } }, 4000);
  }
  /* 后台只有运营方自己看，两种语言 */
  const DW = {
    zh: { t: '客服后台', in: '请登录客服账号', none: '未找到该页面', ai: '允许用户问 AI', aiOn: '用户可以问 AI', aiOff: '用户只能问客服', used: (n, m) => `今日 ${n} / ${m} 次`, noAi: '未配置', mcp: '接入 MCP', token: '新建令牌', noti: '设置通知', wait: '待回复', all: '全部', clear: '没有待回复的消息', empty: '暂无消息', ph: '输入回复', draft: 'AI 拟稿', drafting: '正在拟稿', copy: '复制账号地址', answered: '最后一条已是客服的回复。', eNo: 'AI 未能拟稿。请手动回复。', eAi: '拟稿失败。请稍后重试。', eDay: '今日 AI 次数已达上限。', mail: '邮件', phMail: '输入回信', quoted: '引用的原信', files: n => `附件：${n}。请在客服邮箱转发到的邮箱中查看。`, unverified: '发件人未通过核对，可能是冒用的地址。', noText: '（没有正文）', noSubject: '（没有标题）', gone: '这封邮件已删除', copyMail: '复制邮箱', del: '删除邮件', delSure: n => `与 ${n} 的往来邮件将从客服后台永久删除，无法恢复。转发到邮箱的那一份不受影响。`, deleted: '已删除', sent: '已发出', eBox: '对方邮箱拒收，或回信过长。', eMany: '今日发信数已达上限。', eMail: '没有发出。请稍后重试。', chats: 'AI 记录', asked: n => `${n} 个问题`, noChats: '暂无 AI 对话记录', chatGone: '这段对话已清除', chatNote: '对话不带账号信息，保存 90 天；用户清除对话时一并删除。', endCut: '回答过长，没有写完。', endNo: 'AI 拒绝回答。', endBad: '回答中断。', endLeft: '用户在回答写完之前离开。' },
    en: { t: 'Support desk', in: 'Please sign in with the support account', none: 'Page not found', ai: 'Let users ask the AI', aiOn: 'Users can ask the AI', aiOff: 'Users can only ask support', used: (n, m) => `${n} of ${m} today`, noAi: 'Not configured', mcp: 'Connect MCP', token: 'New token', noti: 'Notifications', wait: 'Waiting', all: 'All', clear: 'Nothing is waiting for a reply', empty: 'No messages yet', ph: 'Write a reply', draft: 'AI draft', drafting: 'Drafting', copy: 'Copy account address', answered: 'The last message is already support’s.', eNo: 'The AI could not draft this. Please reply yourself.', eAi: 'Drafting failed. Please try again later.', eDay: 'Today’s AI answers are used up.', mail: 'Mail', phMail: 'Write a reply by mail', quoted: 'Quoted letter', files: n => `Files: ${n}. Open them in the mailbox support mail is forwarded to.`, unverified: 'The sender did not pass the check; the address may be forged.', noText: '(no text)', noSubject: '(no subject)', gone: 'This mail was deleted', copyMail: 'Copy mail address', del: 'Delete mail', delSure: n => `All mail with ${n} will be deleted from the support desk for good. The copy forwarded to your mailbox stays.`, deleted: 'Deleted', sent: 'Sent', eBox: 'The mailbox refused it, or the reply is too long.', eMany: 'Today’s letters are used up.', eMail: 'Not sent. Please try again later.', chats: 'AI chats', asked: n => n === 1 ? '1 question' : `${n} questions`, noChats: 'No AI chats yet', chatGone: 'This chat was cleared', chatNote: 'Chats carry no account and are kept for 90 days, or until the user clears them.', endCut: 'The answer was too long and is not complete.', endNo: 'The AI declined to answer.', endBad: 'The answer broke off.', endLeft: 'The user left before the answer was complete.' },
  };
  if (PAGE === 'desk') desk();
})();
