/* 圣山市场 · 判官后台（judge.html）：只有配置里写的判官账号打得开。
   「审核」列出等着公开的商品、求购与代购声明，看完全文再通过或驳回；「争议」列出全部争议订单，隐私订单附原件。
   在 private.js 之后载入，只有这一页载入。服务器那一半在 moderate.rs 与 originals.rs。 */
(function () {
  'use strict';
  const A = window.AM;
  if (A.PAGE !== 'judge') return;
  const { $, el, icon, S, L, short, num, toast, fmtTime, sheetOf, emptyState, avatarOf, segOf, scan, netName } = A, { T, read, sumOf, saveKey } = A.pv, ZH = A.LANG === 'zh';
  const J = ZH ? { t: '判官后台', in: '请登录判官账号', none: '未找到该页面', open: '待裁决', talk: '和解中', past: '已结案', empty: '没有待裁决的订单', emptyTalk: '没有和解中的订单', emptyPast: '没有已结案的订单', talks: { settling: (p, d) => `双方已同意退还 ${p}%，卖家须在 ${d} 前发出和解。`, overdue: p => `双方已同意退还 ${p}%，但逾期没有和解，需要裁决。`, offered: p => `卖家提出退还 ${p}%，买家没有同意。`, asked: p => `买家申请退还 ${p}%，卖家没有同意。`, none: '双方没有商定退款比例。' }, order: '订单地址', caseId: '案件编号', at: '申请退款', seller: '卖家', buyer: '买家', chain: '链上摘要', mine: '原件摘要', same: '原件与链上一致', diff: '原件与链上不一致', gone: '本站没有这张订单的原件，请由买卖双方提交', pub: '商品信息公开', rule: '判决书', must: '只公布哈希摘要', may: '买家可以要求只公布哈希摘要，目前没有要求', did: '买家要求只公布哈希摘要' } : { t: 'Judge’s desk', in: 'Please sign in with the judge account', none: 'Page not found', open: 'To rule', talk: 'Settling', past: 'Closed', empty: 'No orders to rule', emptyTalk: 'No orders being settled', emptyPast: 'No closed orders', talks: { settling: (p, d) => `Both sides agree to refund ${p}%. The seller sends the settlement by ${d}.`, overdue: p => `Both sides agreed to refund ${p}%, but no settlement came in time: a ruling is needed.`, offered: p => `The seller offers to refund ${p}%; the buyer has not agreed.`, asked: p => `The buyer asks for ${p}% back; the seller has not agreed.`, none: 'The two sides have agreed on no share.' }, order: 'Order address', caseId: 'Case ID', at: 'Refund requested', seller: 'Seller', buyer: 'Buyer', chain: 'Digest on chain', mine: 'Digest of the original', same: 'The original matches the chain', diff: 'The original does not match the chain', gone: 'This site does not hold the original for this order; ask the two sides for it', pub: 'Goods are public', rule: 'Ruling', must: 'publish as a hash only', may: 'The buyer may ask for a hash only and has not asked', did: 'The buyer asked for a hash only' };
  const R = ZH ? {
    t: '审核', dis: '争议', wait: '待审核', pass: '已通过', reject: '已驳回', all: '全部', k: { item: '商品', want: '求购', agent: '代购声明' }, none: '没有等待审核的内容', nonePass: '没有已通过的内容', noneReject: '没有已驳回的内容', back: '返回清单',
    first: '首次提交', again: '改动后重新提交', sent: '提交时间', done: '处理时间', ago: (n, u) => `${n} ${{ m: '分钟', h: '小时', d: '天' }[u]}前`, now: '刚刚',
    who: '发布者', past: (p, r) => p || r ? `以往通过 ${p} 条，驳回 ${r} 条` : '没有审核记录', addr: '账号地址', seller: '卖家地址', noAcct: '没有绑定本站账号',
    price: '价格', cat: '分类', from: '发货地', to: '寄往', freight: '运费', free: '包邮', nets: '网络', src: '来源', srcPrice: v => `原价 ${v} 元`, proofs: '凭证', times: '期限', timesV: (d, c, o) => `交付 ${d} · 确认 ${c} · 开案 ${o}`, tiers: '退款档位', tier: p => `退还 ${p}%`, desc: '商品描述', full: '条款全文', noDesc: '没有填写描述', budget: '预算', ask: '请卖家报价', noPic: '图片还没有传到本站', stages: n => `分 ${n} 期`,
    ok: '通过', no: '驳回', toOk: '改为通过', toNo: '改为驳回', okT: { item: '已通过，商品将在几秒内公开', want: '已通过，求购已公开', agent: '已通过，将在几秒内进入代购名单' }, noT: '已驳回', gone: '内容已改动或已撤下。清单已更新，请重新查看。', changed: '发布者改动了内容，现在显示的是最新的一份',
    noTitle: t => `驳回「${t}」`, why: '原因', rules: '约法不担保的品类', rulePick: '选择品类', other: '其他原因', note: '说明', opt: '选填', notePh: '写明哪里需要改', noHint: '发布者会看到原因和说明，改好后可以重新提交。', eWhy: '尚未选择原因。请至少选择 1 项。', reason: '驳回原因', law: '查看约法',
    rs: ['资金过手、换汇、礼品卡与点卡', '他人数据与身份、证件', '冒充他人完成，如代写、刷评', '入侵与恶意软件', '博彩与成人内容', '毒品、武器、人身交易', '收益承诺、借贷、代币发行', '受全面制裁的人或地区', '赃物与仿冒品', '盗版与破解授权'], ms: { 'M-MISMATCH': '图文与实际不符，或信息不足', 'M-IMAGE': '没有可用的图片', 'M-CATEGORY': '分类不对', 'M-OTHER': '其他，请写在说明里' },
    bell: '有新的待审核内容时提醒你', bellGo: '开启通知',
  } : {
    t: 'Review', dis: 'Disputes', wait: 'Waiting', pass: 'Passed', reject: 'Turned down', all: 'All', k: { item: 'Item', want: 'Request', agent: 'Agent declaration' }, none: 'Nothing is waiting for review', nonePass: 'Nothing passed yet', noneReject: 'Nothing turned down', back: 'Back to the list',
    first: 'First time', again: 'Changed and sent again', sent: 'Sent', done: 'Decided', ago: (n, u) => `${n} ${{ m: 'min', h: 'h', d: n === 1 ? 'day' : 'days' }[u]} ago`, now: 'just now',
    who: 'Posted by', past: (p, r) => p || r ? `${p} passed and ${r} turned down before` : 'Nothing reviewed before', addr: 'Account address', seller: 'Seller address', noAcct: 'No account linked here',
    price: 'Price', cat: 'Category', from: 'Ships from', to: 'Ships to', freight: 'Freight', free: 'included', nets: 'Networks', src: 'Source', srcPrice: v => `${v} CNY there`, proofs: 'Proofs', times: 'Windows', timesV: (d, c, o) => `delivery ${d} · confirmation ${c} · opening ${o}`, tiers: 'Refund tiers', tier: p => `${p}% back`, desc: 'Description', full: 'Full terms', noDesc: 'No description', budget: 'Budget', ask: 'Shops name a price', noPic: 'The picture has not reached this site', stages: n => `${n} phases`,
    ok: 'Pass', no: 'Turn down', toOk: 'Pass after all', toNo: 'Turn down after all', okT: { item: 'Passed; the item is public in a few seconds', want: 'Passed; the request is public', agent: 'Passed; in the agents list in a few seconds' }, noT: 'Turned down', gone: 'It was changed or taken down. The list is up to date now; please look again.', changed: 'It was just changed; this is the newest version',
    noTitle: t => `Turn down “${t}”`, why: 'Reason', rules: 'Kinds the covenant does not cover', rulePick: 'Choose a kind', other: 'Other reasons', note: 'Explanation', opt: 'Optional', notePh: 'Say what needs to change', noHint: 'The person who posted it sees the reason and the explanation, and can change it and send it again.', eWhy: 'No reason chosen. Please choose at least 1.', reason: 'Turned down for', law: 'Read the covenant',
    rs: ['Moving money for others, exchange, gift cards', 'Other people’s data, identity and papers', 'Posing as others: ghostwriting, fake reviews', 'Intrusion and malware', 'Gambling and adult content', 'Drugs, weapons, trade in people', 'Promised returns, lending, token offerings', 'People or regions under full sanctions', 'Stolen goods and counterfeits', 'Pirated works and cracked licences'], ms: { 'M-MISMATCH': 'Not as pictured, or too little information', 'M-IMAGE': 'No usable picture', 'M-CATEGORY': 'Wrong category', 'M-OTHER': 'Other: say so in the explanation' },
    bell: 'Get a reminder when something is waiting', bellGo: 'Turn on',
  };
  const ago = iso => { const m = (Date.now() - Date.parse(iso)) / 60e3; return m < 1 ? R.now : m < 60 ? R.ago(Math.floor(m), 'm') : m < 1440 ? R.ago(Math.floor(m / 60), 'h') : R.ago(Math.floor(m / 1440), 'd'); };
  const none = t => el('div', { class: 'empty-s' }, t), codeText = c => { const n = /^R(\d+)$/.exec(c); return n ? `${c} · ${R.rs[n[1] - 1]}` : R.ms[c] || S.rc[c] || c; };
  const box = $('#judge'), get = () => A.api('GET', '/judge/reviews');

  /* ---------- 审核 ---------- */
  function reviews(host, first, told) {
    let d = first, st = 'pending', kind = '', cur = '', was = JSON.stringify(first), opened = false;
    const filt = el('div', { class: 'rvbar' }), list = el('div', { class: 'rvlist', role: 'list' }), pane = el('div', { class: 'rvpane' }), wrap = el('div', { class: 'rvgrid' }, list, pane);
    const sameOf = x => x.kind + ':' + (x.kind === 'agent' ? x.by.address : x.item);
    const pool = () => st === 'pending' ? d.pending : d.decided.filter(x => x.status === st), now = () => pool().filter(x => !kind || x.kind === kind);
    const lead = x => x.kind === 'agent' ? avatarOf({ address: x.by.address, nickname: x.title, avatar: x.by.avatar ? A.ROOT + x.by.avatar.replace(/^\//, '') : null }, 'lg') : x.images[0] && x.images[0].present ? el('img', { src: A.imgSha(x.images[0].sha256, 480), alt: '', loading: 'lazy' }) : icon(x.kind === 'want' ? 'want' : 'pic', 20);
    const brief = x => x.kind === 'item' ? `${num(x.price)} USDC` : x.kind === 'want' ? (x.budget ? `${R.budget} ${num(x.budget)} USDC` : R.ask) : S.ag.sc[A.scopeOf(x.agent)];
    const row = x => el('button', { type: 'button', class: 'rvrow' + (x.key === cur ? ' on' : ''), role: 'listitem', 'data-key': x.key, 'aria-current': x.key === cur ? 'true' : null, onclick: () => { cur = x.key; opened = true; draw(); if (innerWidth < 900) scrollTo({ top: 0 }); else pane.scrollTop = 0; } },
      el('span', { class: 'wph' }, lead(x)), el('span', { class: 'm' }, el('b', { dir: 'auto' }, x.title || short(x.key)), el('small', {}, `${R.k[x.kind]}${S.sep}${brief(x)}`), el('small', {}, ago(st === 'pending' ? x.at : x.decidedAt))), icon('right', 15));
    function draw() {
      const n = d.pending.length, l = now(), kinds = ['item', 'want', 'agent'].filter(k => pool().some(x => x.kind === k)); told(n);
      if (!l.some(x => x.key === cur)) { cur = l.length ? l[0].key : ''; opened = false; }
      filt.replaceChildren(segOf([['pending', R.wait + (n ? ' ' + n : '')], ['pass', R.pass], ['reject', R.reject]], st, k => { st = k; kind = ''; cur = ''; draw(); }),
        kinds.length > 1 ? el('div', { class: 'chips rvkinds' }, [['', R.all], ...kinds.map(k => [k, R.k[k]])].map(([k, t]) => el('button', { type: 'button', class: 'chip' + (k === kind ? ' on' : ''), 'aria-pressed': String(k === kind), onclick: () => { kind = k; cur = ''; draw(); } }, t))) : '');
      wrap.classList.toggle('opened', opened); filt.classList.toggle('opened', opened); box.classList.toggle('rvone', opened);
      if (!l.length) return wrap.replaceChildren(none({ pending: R.none, pass: R.nonePass, reject: R.noneReject }[st]));
      if (!list.isConnected) wrap.replaceChildren(list, pane);
      list.replaceChildren(...l.map(row));
      /* 看着的这一条没变就不重画：翻到第几张图、译文开没开都留着 */
      const x = l.find(y => y.key === cur), mark = JSON.stringify([x, st]); if (pane.dataset.mark !== mark) { pane.dataset.mark = mark; pane.replaceChildren(...one(x)); }
    }
    const dl = rows => el('dl', { class: 'rvdl' }, rows.filter(r => r && r[1] != null && r[1] !== '').map(([k, v]) => el('div', {}, el('dt', {}, k), el('dd', {}, v))));
    const outer = (url, text) => el('a', { class: 'srclink', href: url, target: '_blank', rel: 'noopener noreferrer nofollow' }, icon('link', 15), text, icon('ext', 13));
    const words = (x, text, t) => { const tr = A.tr.session('rv' + x.key, () => null).below(text); return el('section', { class: 'rvtext' }, el('h3', {}, t), text.trim() ? el('p', { dir: 'auto' }, text) : el('p', { class: 'faint' }, R.noDesc), tr); };
    const facts = {
      item: x => { const s = x.ship || {}, src = x.source ? [x.source, ...(x.source.more || [])] : [], [c, sub] = (x.category || '/').split('/'), stages = x.postings[0] ? x.postings[0].stages : 1;
        return [dl([[R.price, `${num(x.price)} USDC${stages > 1 ? S.sep + R.stages(stages) : ''}`], [R.cat, `${A.catName(c)}${S.sep}${A.subName(c, sub)}`], [R.from, x.shipFrom ? A.placeName(x.shipFrom) : ''], [R.to, s.to ? A.placeName(s.to) : ''], [R.nets, x.chains.map(netName).join(S.sep)],
          [R.times, R.timesV(A.dur(x.deliveryWindow), A.dur(x.confirmWindow), A.dur(x.openWindow))], [R.tiers, x.tiers.map(t => R.tier(num(String(t.buyerBps / 100)))).join(S.sep)], [R.proofs, x.proofs.map(p => S.src.proof[p]).join(S.sep)],
          [R.src, src.length ? el('div', { class: 'wlinks' }, src.map(l => outer(l.url, `${A.platName(l.platform)}${S.sep}${A.hostOf(l.url)}${l.price ? S.sep + R.srcPrice(num(l.price)) : ''}`))) : '']]),
        words(x, x.description || '', R.desc), el('details', { class: 'rvfull' }, el('summary', {}, R.full), el('pre', { class: 'code rawtext', dir: 'auto' }, [x.goods, x.delivery].filter(Boolean).join('\n\n')))]; },
      want: x => { const W = A.wants.T; return [dl([[R.budget, x.budget ? `${num(x.budget)} USDC` : R.ask], [W.f.place, x.digital ? W.digitalV : A.wants.spot(x.country)], [W.k.qty, W.qty(x.qty)], [W.k.within, x.within ? W.withinV(x.within) : ''], [W.k.cond, x.digital ? '' : W.cond[x.condition]], [W.k.match, x.similar ? W.similar : W.exact], [W.k.proofs, (x.proofs || []).map(p => S.src.proof[p]).join(S.sep)],
        [W.k.links, x.links.length ? el('div', { class: 'wlinks' }, x.links.map(u => outer(u, `${A.platName((A.platformOfUrl(u) || { id: 'other' }).id)}${S.sep}${A.hostOf(u)}`))) : '']]), words(x, x.description || '', W.k.note)]; },
      agent: x => [A.agentView(x.agent), x.description ? words(x, x.description, S.ag.rule) : null],
    };
    function one(x) {
      const have = x.images.filter(i => i.present).map(i => ({ sha256: i.sha256, w: 900, h: 1200 })), b = x.by, name = b.nickname || (b.address ? short(b.address) : b.seller ? short(b.seller) : ''), pend = st === 'pending';
      const pass = el('button', { type: 'button', class: 'btn' + (st === 'reject' ? '' : ' primary'), id: 'rv-pass', onclick: () => send(x, { result: 'pass' }, pass) }, pend ? R.ok : R.toOk), no = el('button', { type: 'button', class: 'btn', id: 'rv-no', onclick: () => turnDown(x) }, pend ? R.no : R.toNo);
      return [el('button', { type: 'button', class: 'acctup rvback', onclick: () => { opened = false; draw(); scrollTo({ top: 0 }); } }, icon('left', 16), R.back),
        el('div', { class: 'rvhead' }, el('div', { class: 'rvtags' }, el('span', { class: 'tag' }, R.k[x.kind]), el('span', { class: 'tag' + (x.again ? ' warm' : '') }, x.kind === 'want' ? '' : x.again ? R.again : R.first), el('span', { class: 'tag', title: fmtTime(x.at) }, ago(x.at))), x.kind === 'agent' ? null : el('h2', { dir: 'auto' }, x.title)),
        x.status === 'reject' ? el('div', { class: 'rvwhy' }, el('b', {}, R.reason), x.codes.map(c => el('p', {}, codeText(c))), x.note ? el('p', { dir: 'auto' }, x.note) : null) : null,
        el('div', { class: 'rvbody' + (x.kind === 'agent' ? ' solo' : '') }, x.kind === 'agent' ? null : have.length ? el('div', { class: 'rvgal' }, A.gallery(have)) : el('div', { class: 'rvgal nopic' }, icon('pic', 26), x.images.length ? R.noPic : ''), el('div', { class: 'rvfacts' }, facts[x.kind](x))),
        el('section', { class: 'rvwho' }, el('h3', {}, R.who), el('div', { class: 'rvby' }, x.kind === 'want' ? null : avatarOf({ address: b.address || b.seller || '0x0', nickname: name, avatar: b.avatar ? A.ROOT + b.avatar.replace(/^\//, '') : null }, 'lg'), el('div', {}, x.kind === 'want' ? null : el('b', { dir: 'auto' }, name), el('small', {}, R.past(b.passed, b.rejected))))
          , x.kind === 'want' ? null : el('div', { class: 'cbox' }, b.address ? A.crow(R.addr, b.address, { copy: b.address }) : null, b.seller ? A.crow(R.seller, b.seller, { copy: b.seller }) : null)),
        el('div', { class: 'rvacts' }, st === 'reject' ? [el('span', {}), pass] : st === 'pass' ? [no, el('span', {})] : [no, pass])].filter(Boolean);
    }
    async function send(x, more, key, sh) {
      key.disabled = true;
      try {
        const l = now(), i = l.findIndex(y => y.key === x.key), next = (l[i + 1] || l[i - 1] || {}).key || '';
        await A.api('POST', '/judge/reviews', Object.assign({ kind: x.kind, key: x.key }, more)); if (sh) sh.close();
        toast(more.result === 'pass' ? R.okT[x.kind] : R.noT); d = await get(); was = JSON.stringify(d); cur = next; opened = opened && !!next; draw(); if (innerWidth < 900) scrollTo({ top: 0 });
      } catch (e) {
        key.disabled = false; if (e.code !== 'E_NOT_FOUND') return toast(S.netErr);
        if (sh) sh.close(); toast(R.gone, 5000); try { d = await get(); draw(); } catch (y) { }
      }
    }
    function turnDown(x) {
      const err = el('div', { class: 'err', role: 'alert' }, R.eWhy), note = el('textarea', { class: 'ta sm', id: 'rj-note', maxlength: 500, placeholder: R.notePh, 'aria-label': R.note }), tick = (c, t) => el('label', { class: 'radio' }, el('input', { type: 'checkbox', name: 'rj', value: c, onchange: () => err.classList.remove('on') }), el('span', {}, t));
      const rule = el('select', { class: 'sel', id: 'rj-rule', 'aria-label': R.rules, onchange: () => err.classList.remove('on') }, el('option', { value: '' }, R.rulePick), R.rs.map((t, i) => el('option', { value: 'R' + (i + 1) }, `R${i + 1} · ${t}`)));
      const go = el('button', { type: 'button', class: 'btn primary', id: 'rj-go', onclick: () => {
        const codes = [rule.value, ...A.$$('input[name=rj]:checked', sh.mask).map(i => i.value)].filter(Boolean); if (!codes.length) return err.classList.add('on');
        send(x, { result: 'reject', codes, note: note.value.trim() }, go, sh);
      } }, R.no);
      const sh = sheetOf(R.noTitle(x.title || short(x.key)), el('div', { class: 'form rjform' },
        el('div', { class: 'lab' }, el('label', { for: 'rj-rule' }, R.rules), el('a', { class: 'more', href: A.GUILD_SITE + 'covenant.html', target: '_blank', rel: 'noopener' }, R.law, icon('ext', 13))), rule,
        el('div', { class: 'lab' }, el('label', {}, R.other)), el('div', { class: 'radios' }, Object.entries(R.ms).filter(([c]) => x.kind === 'item' || c !== 'M-CATEGORY').filter(([c]) => x.kind !== 'agent' || c !== 'M-IMAGE').map(([c, t]) => tick(c, t))),
        el('div', { class: 'lab' }, el('label', { for: 'rj-note' }, R.note), el('small', {}, R.opt)), note, el('p', { class: 'hint' }, R.noHint), err), go);
    }
    host.replaceChildren(filt, wrap); draw();
    return { async tick() {
      const n = await get(), s = JSON.stringify(n); if (s === was) return;
      /* 正在看的这一条被发布者改了：跟到改过的那一份，说一声 */
      const x = now().find(y => y.key === cur), y = x && st === 'pending' && !n.pending.some(z => z.key === cur) ? n.pending.find(z => sameOf(z) === sameOf(x)) : null;
      was = s; d = n; if (y) { cur = y.key; toast(R.changed, 4000); } draw();
    } };
  }

  /* ---------- 争议 ---------- */
  function disputes(host, l) {
    let only = 'open', was = JSON.stringify(l); const list = el('div', { class: 'jdlist' }), filt = el('div', { class: 'rvbar' });
    const card = o => {
      const x = o.original == null ? null : { text: o.original, sha256: o.sum }, same = !!x && o.sum === o.goodsSha;
      return el('article', { class: 'rul jd', 'data-order': o.order }, el('header', {}, el('span', { class: 'when' }, fmtTime(o.disputedAt)), el('b', { class: 'what' }, o.title || T.order), el('span', { class: 'faint' }, `${num(o.price)} USDC${S.sep}${netName(o.chain)}`)),
        el('div', { class: 'cbox' }, [[J.order, o.order, scan('address', o.order, o.chain)], [J.caseId, o.caseId], [J.seller, o.seller], [J.buyer, o.buyer], ...(o.hidden ? [[J.chain, o.goodsSha], x ? [J.mine, o.sum] : null] : [])].filter(Boolean).map(([k, v, link]) => A.crow(k, v, { copy: v, link }))),
        o.status === 'disputed' ? el('p', { class: 'jdtalk' + (o.talks && o.talks.state === 'settling' ? ' ok' : '') }, o.talks ? J.talks[o.talks.state](o.talks.bps / 100, o.talks.by ? fmtTime(o.talks.by) : '') : J.talks.none) : el('p', { class: 'jdtalk' }, A.statusLine(o)),
        el('p', {}, el('b', {}, J.rule), S.sep, o.digest === 'digest' ? J.must : o.digestAsked ? J.did : J.may),
        o.hidden ? el('p', { class: 'jdsame ' + (same ? 'ok' : 'bad') }, icon(same ? 'check' : 'x', 14), x ? (same ? J.same : J.diff) : J.gone) : el('p', { class: 'faint' }, J.pub),
        x ? el('div', { class: 'acts' }, el('button', { type: 'button', class: 'btn sm primary', 'data-read': '', onclick: () => read(x) }, T.view), saveKey(x, 'btn sm')) : null);
    };
    const draw = () => {
      const by = { open: [], talk: [], past: [] }; for (const o of l) by[o.status !== 'disputed' ? 'past' : o.talks && o.talks.state === 'settling' ? 'talk' : 'open'].push(o);
      const now = by[only], n = k => J[k] + (by[k].length ? ' ' + by[k].length : '');
      filt.replaceChildren(segOf([['open', n('open')], ['talk', n('talk')], ['past', J.past]], only, k => { only = k; draw(); }));
      list.replaceChildren(...(now.length ? now.map(card) : [none({ open: J.empty, talk: J.emptyTalk, past: J.emptyPast }[only])]));
    };
    host.replaceChildren(filt, list); draw();
    return { async tick() { const n = await cases(), s = JSON.stringify(n); if (s !== was) { was = s; l = n; draw(); } } };
  }
  const cases = async () => { const r = (await A.api('GET', '/judge')).orders; for (const o of r) o.sum = o.original == null ? null : await sumOf(o.original); return r; };

  async function judge() {
    try { await A.loadCatalog(); } catch (e) { return box.replaceChildren(emptyState(S.loadErr)); }
    if (!await A.me()) return box.replaceChildren(emptyState(J.in, null, el('button', { type: 'button', class: 'btn primary', id: 'jd-login', onclick: () => A.openLogin(() => location.reload()) }, S.login)));
    let q, c; try { [q, c] = await Promise.all([get(), cases()]); } catch (e) { return box.replaceChildren(emptyState(e.code === 'E_NOT_FOUND' ? J.none : S.netErr, null, el('a', { class: 'btn', href: 'index.html' }, S.home))); }
    const open = c.filter(o => o.status === 'disputed' && !(o.talks && o.talks.state === 'settling')).length, seg = el('div', {}), host = el('div', {}); let view = null, waits = q.pending.length;
    const tab = () => location.hash === '#disputes' ? 'disputes' : 'review';
    const paint = () => seg.replaceChildren(segOf([['review', R.t + (waits ? ' ' + waits : '')], ['disputes', R.dis + (open ? ' ' + open : '')]], tab(), k => { location.hash = k === 'disputes' ? 'disputes' : ''; }));
    const go = async fresh => { if (fresh) try { [q, c] = await Promise.all([get(), cases()]); } catch (e) { } view = tab() === 'disputes' ? disputes(host, c) : reviews(host, q, n => { waits = n; paint(); }); paint(); };
    document.title = J.t; const bell = el('div', {}); box.replaceChildren(el('div', { class: 'pagehead flat rvtop' }, el('h1', {}, J.t), seg), bell, host); await go();
    addEventListener('hashchange', () => go(true));
    /* 一个通知渠道都没开的，说一声在哪里开 */
    A.api('GET', '/me/notify').then(n => { if (!(n.push.devices || n.app.devices || (n.telegram && n.telegram.linked) || (n.email && n.email.address))) bell.replaceChildren(el('div', { class: 'previewnote', id: 'rv-bell' }, el('span', {}, R.bell), el('a', { class: 'btn sm', href: 'me.html#notify' }, R.bellGo, icon('right', 14)))); }).catch(() => { });
    setInterval(async () => { if (document.hidden || $('.mask:not(.bye)')) return; try { await view.tick(); } catch (e) { } }, 5000);
  }
  judge();
})();
