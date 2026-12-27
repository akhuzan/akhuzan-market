/* 圣山市场 · 客服：每页右下角的小窗（问 AI、问客服由用户自己选），与只给客服账号看的后台（desk.html）。 */
(function () {
  'use strict';
  const A = window.AM;
  const { $, $$, PAGE, ROOT, LANG, S, ICON, el, icon, short, toast, fmtTime, copyText, avatarOf, emptyState, segOf, sheetOf } = A;
  const H = S.hp, U = S.sup;
  const errBox = () => el('div', { class: 'err', role: 'alert' });
  /* 正看着末尾时，新来的内容跟着留在末尾 */
  const atEnd = log => log.scrollHeight - log.scrollTop - log.clientHeight < 60;

  /* 边写边读的回答。on(全文) 随到随画；交回 { text, end }，end 是 ok、cut、declined 或 error */
  async function streamed(path, body, on, signal) {
    const r = await fetch('/api' + path, { method: 'POST', signal, headers: Object.assign({ 'Content-Type': 'application/json' }, A.session.token ? { Authorization: 'Bearer ' + A.session.token } : {}), body: JSON.stringify(body) });
    if (!r.ok) { const j = await r.json().catch(() => null); throw Object.assign(new Error('http'), { code: j && j.error && j.error.code }); }
    const rd = r.body.getReader(), dec = new TextDecoder(); let buf = '', text = '', end = 'error';
    for (;;) {
      const { done, value } = await rd.read(); if (done) break;
      buf += dec.decode(value, { stream: true });
      for (let i; (i = buf.indexOf('\n\n')) >= 0;) {
        const l = buf.slice(0, i); buf = buf.slice(i + 2); if (!l.startsWith('data: ')) continue;
        const d = JSON.parse(l.slice(6)); if (d.again) { text = ''; on(text); } else if (d.t) { text += d.t; on(text); } else if (d.end) end = d.end;
      }
    }
    return { text: text.trim(), end };
  }
  /* 输入区：回车发送，Shift 加回车换行；随内容长高 */
  function composer(ph, run, label, most = 120) {
    const ta = el('textarea', { class: 'ta', rows: 1, maxlength: 1000, placeholder: ph, 'aria-label': ph }), send = el('button', { type: 'button', class: 'btn primary', 'aria-label': S.send, title: S.send }, label || icon('up', 18));
    const fit = () => { ta.style.height = ''; ta.style.height = Math.min(most, ta.scrollHeight) + 'px'; };
    const go = async () => { const t = ta.value.trim(); if (!t || send.disabled) return; send.disabled = true; ta.value = ''; fit(); try { if (await run(t) === false) { ta.value = t; fit(); } } finally { send.disabled = false; } };
    send.addEventListener('click', go); ta.addEventListener('input', fit);
    ta.addEventListener('keydown', e => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); go(); } });
    return { el: el('div', { class: 'composer' }, ta, send), ta, fit, go, set: t => { ta.value = t; fit(); } };
  }
  const bubble = (mine, text, at) => el('div', { class: 'msg' + (mine ? ' mine' : '') }, el('div', { class: 'b', dir: 'auto' }, text), at ? el('small', {}, fmtTime(at).slice(5)) : null);

  /* ---------- 小窗 ---------- */
  const KEY = 'am.help', kept = (() => { try { return JSON.parse(sessionStorage.getItem(KEY)) || {}; } catch (e) { return {}; } })();
  /* 与 AI 的对话只在这个标签页里：关掉即没有，服务器不存 */
  const st = { view: kept.view || 'pick', turns: Array.isArray(kept.turns) ? kept.turns : [], open: !!kept.open };
  const keep = () => { try { sessionStorage.setItem(KEY, JSON.stringify(st)); } catch (e) { } };
  let key, panel, stop = null, offers = {};
  const leave = () => { if (stop) { stop(); stop = null; } };

  function mount() {
    key = el('button', { type: 'button', class: 'hpkey', 'aria-label': H.t, title: H.t, 'aria-expanded': 'false', onclick: () => toggle() }, icon('help', 24), el('i', { class: 'unread', hidden: true }));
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
    st.open = on; keep(); key.setAttribute('aria-expanded', on); key.classList.toggle('on', on); $('.ic', key).replaceWith(icon(on ? 'x' : 'help', on ? 20 : 24));
    clearTimeout(toggle.t);
    if (on) { panel.hidden = false; panel.classList.toggle('still', !!still); requestAnimationFrame(() => panel.classList.add('on')); show(); }
    else { leave(); panel.classList.remove('on', 'still'); toggle.t = setTimeout(() => { panel.hidden = true; }, 180); key.focus({ preventScroll: true }); }
  }
  function show(v) {
    leave(); if (v) st.view = v;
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

  function ai() {
    const log = el('div', { class: 'log', 'aria-live': 'polite' }), err = errBox();
    const over = el('button', { type: 'button', class: 'linkbtn', id: 'hp-over', onclick: handOver }, H.over);
    const wipe = el('button', { type: 'button', class: 'iconbtn', id: 'hp-wipe', 'aria-label': H.wipe, title: H.wipe, html: ICON.trash, onclick: () => { leave(); st.turns = []; keep(); ai(); } });
    const eg = el('div', { class: 'hpeg' }, H.eg.map(q => el('button', { type: 'button', class: 'chip', onclick: () => { box.set(q); box.go(); } }, q)));
    const paint = () => { wipe.hidden = !st.turns.length; eg.hidden = !!st.turns.length; over.hidden = !offers.chat || !st.turns.length; };
    const fail = m => { err.textContent = m; err.classList.add('on'); log.scrollTop = log.scrollHeight; };
    const box = composer(H.ph, async q => {
      err.classList.remove('on'); const ctl = new AbortController(); leave(); stop = () => ctl.abort();
      const was = st.turns.slice(); st.turns.push({ from: 'me', text: q }); paint();
      const mine = bubble(true, q), out = bubble(false, ''), b = $('.b', out); b.classList.add('wait'); b.setAttribute('aria-label', H.busy); b.append(el('i'), el('i'), el('i')); log.append(mine, out); log.scrollTop = log.scrollHeight;
      let r; try { r = await streamed('/support/ask', { lang: LANG, turns: st.turns.slice(-20) }, t => { const end = atEnd(log); if (t) { b.classList.remove('wait'); b.textContent = t; } if (end) log.scrollTop = log.scrollHeight; }, ctl.signal); }
      catch (e) { if (e.name === 'AbortError') { st.turns = was; keep(); return; } r = { text: '', end: e.code === 'E_RATE' ? 'day' : 'error' }; }
      if ((r.end === 'ok' || r.end === 'cut') && r.text) { b.classList.remove('wait'); b.textContent = r.text; st.turns.push({ from: 'ai', text: r.text.slice(0, 6000) }); keep(); if (r.end === 'cut') fail(H.cut); return; }
      /* 没答成：问题留在输入框里，可以再试或转给客服 */
      mine.remove(); out.remove(); st.turns = was; keep(); paint(); fail(r.end === 'declined' ? H.eNo : r.end === 'day' ? H.eDay : H.eAi); return false;
    });
    log.append(el('p', { class: 'hint hpnote' }, H.aiNote), ...st.turns.map(t => bubble(t.from === 'me', t.text)), eg);
    panel.replaceChildren(head(H.ai, true, wipe), log, err, over, box.el); paint(); log.scrollTop = log.scrollHeight; if (innerWidth > 760) box.ta.focus();
  }
  /* 转给客服：把这次与 AI 的对话放进输入框，由用户看过再发 */
  function handOver() {
    const t = H.gave + '\n' + st.turns.slice(-6).map(x => (x.from === 'me' ? H.me : 'AI') + H.colon + x.text).join('\n');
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
    log.append(tip, more); panel.replaceChildren(head(H.man, true), log, err, el('p', { class: 'hint cnote' }, U.note), man.box.el); if (man.fill) { man.box.set(man.fill); man.fill = null; } if (innerWidth > 760) man.box.ta.focus();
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
  A.help = { open: v => { if (!panel) return false; if (panel.hidden) { st.view = v; toggle(true); } else show(v); return true; } };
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
        el('div', { class: 'row' }, el('span', { class: 'k' }, D.mcp), el('span', { class: 'v' }, el('button', { type: 'button', class: 'btn sm', id: 'dk-mcp', onclick: () => A.openPrompt('desk', { site: (A.CONF && A.CONF.siteOrigin) || location.origin }, { title: D.mcp }) }, S.promptKey), el('a', { class: 'btn sm', href: 'me.html#security' }, D.token))),
        el('div', { class: 'row' }, el('span', { class: 'k' }, S.nt.k), el('span', { class: 'v' }, el('a', { class: 'btn sm', href: 'me.html#notify' }, D.noti)))));
    }
    function drawList() {
      const w = waiting().length, l = only === 'wait' ? waiting() : convs;
      filt.replaceChildren(segOf([['wait', D.wait + (w ? ' ' + w : '')], ['all', D.all]], only, k => { only = k; drawList(); }));
      listEl.replaceChildren(...(l.length ? l.map(c => el('a', { class: 'crow2' + (c.id === cur ? ' on' : ''), href: '#c=' + c.id }, avatarOf(prof(c.peer), 'lg'), el('div', { class: 'meta' }, el('b', {}, name(c.peer)), el('span', { dir: 'auto' }, c.lastText || '')), el('div', { class: 'side' }, el('small', {}, fmtTime(c.lastAt).slice(5)), c.waiting ? el('i', { class: 'dkdot', title: D.wait }) : null)))
        : [el('div', { class: 'empty-s' }, only === 'wait' ? D.clear : D.empty)]));
    }
    async function load() { try { convs = (await A.api('GET', '/conversations')).filter(c => c.support && c.role === 'seller' && c.lastText); drawList(); } catch (e) { if (!convs.length) listEl.replaceChildren(el('div', { class: 'empty-s' }, S.netErr)); } }
    let log, reply;
    const add = l => { const end = atEnd(log); for (const m of l) { if (m.id <= last) continue; last = m.id; log.append(bubble(m.from === me.address, m.text, m.at)); } if (end) log.scrollTop = log.scrollHeight; };
    async function poll() { if (cur == null) return; const id = cur; try { const r = await A.api('GET', `/conversations/${id}?after=${last}`); if (id === cur) add(r.messages); } catch (e) { } }
    async function open(id) {
      if (draftStop) draftStop(); cur = id; last = 0; wrap.classList.toggle('open', id != null); drawList();
      if (id == null) return pane.replaceChildren(el('div', { class: 'empty' }, el('p', {}, S.pickConv)));
      let t; try { t = await A.api('GET', '/conversations/' + id); } catch (e) { return pane.replaceChildren(emptyState(S.netErr)); } if (id !== cur) return;
      if (!t.support) return location.replace('seller-messages.html#c=' + id);
      log = el('div', { class: 'log' }); const err = errBox(), fail = m => { err.textContent = m; err.classList.add('on'); };
      reply = composer(D.ph, async x => { err.classList.remove('on'); try { await A.api('POST', `/conversations/${id}/messages`, { text: x }); await poll(); log.scrollTop = log.scrollHeight; load(); return true; } catch (e) { fail(e.code === 'E_RATE' ? S.rate : S.netErr); return false; } }, S.send, 260);
      reply.ta.maxLength = 2000;
      const ai = info.ai ? el('button', { type: 'button', class: 'btn', id: 'dk-draft', onclick: async () => {
        err.classList.remove('on'); ai.disabled = true; ai.textContent = D.drafting; const ctl = new AbortController(); draftStop = () => ctl.abort(); const box_ = reply;
        try { const r = await streamed('/desk/draft', { id }, x => box_.set(x), ctl.signal); if (r.end === 'ok' || r.end === 'cut') box_.set(r.text.slice(0, 2000)); else { box_.set(''); fail(r.end === 'declined' ? D.eNo : D.eAi); } }
        catch (e) { if (e.name !== 'AbortError') fail(e.code === 'E_FORM' ? D.answered : e.code === 'E_RATE' ? D.eDay : D.eAi); }
        draftStop = null; ai.disabled = false; ai.textContent = D.draft; box_.ta.focus();
      } }, D.draft) : null;
      if (ai) reply.el.lastChild.before(ai);
      pane.replaceChildren(el('header', { class: 'chead' }, el('a', { class: 'back iconbtn', href: '#', 'aria-label': H.back, html: ICON.left }), avatarOf(prof(t.peer)), el('b', {}, name(t.peer)), el('button', { type: 'button', class: 'iconbtn', 'aria-label': D.copy, title: D.copy, html: ICON.copy, onclick: e => copyText(t.peer.address, e.currentTarget) })), log, err, reply.el);
      add(t.messages); log.scrollTop = log.scrollHeight; A.paintUnread();
    }
    const go = () => { const m = /c=(\d+)/.exec(location.hash); open(m ? +m[1] : null); };
    box.replaceChildren(el('div', { class: 'pagehead' }, el('h1', {}, D.t)), bar, wrap); drawBar(); await load(); addEventListener('hashchange', go); go();
    setInterval(() => { if (!document.hidden) { poll(); load(); } }, 4000);
  }
  /* 后台只有运营方自己看，两种语言 */
  const DW = {
    zh: { t: '客服后台', in: '请登录客服账号', none: '未找到该页面', ai: '允许用户问 AI', aiOn: '用户可以问 AI', aiOff: '用户只能问客服', used: (n, m) => `今日 ${n} / ${m} 次`, noAi: '未配置', mcp: '接入 MCP', token: '新建令牌', noti: '设置通知', wait: '待回复', all: '全部', clear: '没有待回复的消息', empty: '暂无消息', ph: '输入回复', draft: 'AI 拟稿', drafting: '正在拟稿', copy: '复制账号地址', answered: '最后一条已是客服的回复。', eNo: 'AI 未能拟稿。请手动回复。', eAi: '拟稿失败。请稍后重试。', eDay: '今日 AI 次数已达上限。' },
    en: { t: 'Support desk', in: 'Please sign in with the support account', none: 'Page not found', ai: 'Let users ask the AI', aiOn: 'Users can ask the AI', aiOff: 'Users can only ask support', used: (n, m) => `${n} of ${m} today`, noAi: 'Not configured', mcp: 'Connect MCP', token: 'New token', noti: 'Notifications', wait: 'Waiting', all: 'All', clear: 'Nothing is waiting for a reply', empty: 'No messages yet', ph: 'Write a reply', draft: 'AI draft', drafting: 'Drafting', copy: 'Copy account address', answered: 'The last message is already support’s.', eNo: 'The AI could not draft this. Please reply yourself.', eAi: 'Drafting failed. Please try again later.', eDay: 'Today’s AI answers are used up.' },
  };
  if (PAGE === 'desk') desk();
})();
