/* 圣山市场 · 判官后台（judge.html）：只有配置里写的判官账号打得开。
   「审核」列出等着公开的商品、求购与代购声明，看完全文再通过或驳回；「举报」列出用户举报的内容，当场处理；
   「争议」列出全部争议订单，隐私订单附原件；「推广」列出要在 Galeed 里上链的分成声明与客户，上链后由服务器从链上认出来。
   在 private.js 之后载入，只有这一页载入。服务器那一半在 moderate.rs、reports.rs、originals.rs 与 shares.rs。 */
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
    ms: { 'M-PAUSED': '暂不上架的品类（贵金属与宝石的实物，见条款页）', 'M-MISMATCH': '图文与实际不符，或信息不足', 'M-IMAGE': '没有可用的图片', 'M-CATEGORY': '分类不对', 'M-OTHER': '其他，请写在说明里' },
    bell: '有新的待审核内容、举报或推广分成时提醒你', bellGo: '开启通知',
    rp: { t: '举报', open: '待处理', past: '已处理', empty: '没有待处理的举报', emptyPast: '没有处理过的举报', k: { item: '商品', shop: '店铺', agent: '代购声明', message: '消息', review: '买家评价', want: '求购' }, n: c => `${c} 人次举报`, said: '举报内容', at: '举报时间', noNote: '没有补充说明', none: '找不到被举报的内容，可能已删除',
      up: '仍在公开', down: { item: '已下架', want: '已下架', shop: '已停用', message: '发送的店铺已停用', review: '已删除', agent: '声明已下架' }, gone: '已不在公开', by: { shop: '店铺发出', buyer: '买家发出' }, see: '查看页面', shop: '店铺', addr: '地址', text: { message: '消息原文', review: '评价原文', agent: '加价说明' },
      keep: '不处理', close: '结案', act: { down: '下架', stop: '停用店铺', stopAgent: '停用代购', remove: '删除评价' }, again: '再点一次', out: { down: '已下架', stop: '已停用店铺', remove: '已删除评价', keep: '未处理', gone: '已结案，内容已不在公开', undone: '已撤销处理', '': '已结案' }, undo: { stop: '恢复店铺', remove: '恢复评价' }, undid: '已恢复',
      done: '已处理，将通知举报人', kept: '已结案，将通知举报人', stopT: n => `停用「${n}」`, stopHint: '停用后，该店铺的商品、代购名片和求购不再显示，也不能再回应买家。地址与说明会在停用名单中公示。', stopNote: '停用原因', stale: '举报已处理，或内容有变化。清单已更新，请重新查看。' },
    sh: { t: '推广', declare: '发布分成声明', add: '登记客户', done: '已登记', empty: '没有等待上链的分成', d1: '在 Galeed 行会窗口打开「工具 › 中间人 › 新声明」，照下面填写并发布。', d2: '声明成立后不可修改，请先核对地址。', a1: '在 Galeed 行会窗口的「工具 › 中间人」打开这份声明，点「添加客户」，填入卖家地址。', a2: '登记上链之后开案的订单才计入分成。', auto: '上链后约一分钟，本页自动更新。', broker: '中间人地址', seller: '卖家地址', decl: '声明编号', nets: '网络', share: '分成', shareV: (p, d) => `${p}%，每位客户 ${d} 天`, term: '合同期', termV: '建议 180 天', pay: '收款方式', payV: '公共分账合约', n: c => `名下 ${c} 位卖家已上架或报价`, since: '最早一次', promoter: '推广人', partner: '中间人', err: '上次没有发成', on: t => `登记程序运行中，会自动处理 · 最近检查 ${t}`, off: t => `登记程序已停，请照下面手动处理 · 最近检查 ${t}`, at: '登记时间', tx: '查看交易' },
  } : {
    t: 'Review', dis: 'Disputes', wait: 'Waiting', pass: 'Passed', reject: 'Turned down', all: 'All', k: { item: 'Item', want: 'Request', agent: 'Agent declaration' }, none: 'Nothing is waiting for review', nonePass: 'Nothing passed yet', noneReject: 'Nothing turned down', back: 'Back to the list',
    first: 'First time', again: 'Changed and sent again', sent: 'Sent', done: 'Decided', ago: (n, u) => `${n} ${{ m: 'min', h: 'h', d: n === 1 ? 'day' : 'days' }[u]} ago`, now: 'just now',
    who: 'Posted by', past: (p, r) => p || r ? `${p} passed and ${r} turned down before` : 'Nothing reviewed before', addr: 'Account address', seller: 'Seller address', noAcct: 'No account linked here',
    price: 'Price', cat: 'Category', from: 'Ships from', to: 'Ships to', freight: 'Freight', free: 'included', nets: 'Networks', src: 'Source', srcPrice: v => `${v} CNY there`, proofs: 'Proofs', times: 'Windows', timesV: (d, c, o) => `delivery ${d} · confirmation ${c} · opening ${o}`, tiers: 'Refund tiers', tier: p => `${p}% back`, desc: 'Description', full: 'Full terms', noDesc: 'No description', budget: 'Budget', ask: 'Shops name a price', noPic: 'The picture has not reached this site', stages: n => `${n} phases`,
    ok: 'Pass', no: 'Turn down', toOk: 'Pass after all', toNo: 'Turn down after all', okT: { item: 'Passed; the item is public in a few seconds', want: 'Passed; the request is public', agent: 'Passed; in the agents list in a few seconds' }, noT: 'Turned down', gone: 'It was changed or taken down. The list is up to date now; please look again.', changed: 'It was just changed; this is the newest version',
    noTitle: t => `Turn down “${t}”`, why: 'Reason', rules: 'Kinds the covenant does not cover', rulePick: 'Choose a kind', other: 'Other reasons', note: 'Explanation', opt: 'Optional', notePh: 'Say what needs to change', noHint: 'The person who posted it sees the reason and the explanation, and can change it and send it again.', eWhy: 'No reason chosen. Please choose at least 1.', reason: 'Turned down for', law: 'Read the covenant',
    ms: { 'M-PAUSED': 'Not accepted for now: physical precious metals and gemstones (see Terms)', 'M-MISMATCH': 'Not as pictured, or too little information', 'M-IMAGE': 'No usable picture', 'M-CATEGORY': 'Wrong category', 'M-OTHER': 'Other: say so in the explanation' },
    bell: 'Get a reminder when something is waiting here', bellGo: 'Turn on',
    rp: { t: 'Reports', open: 'Open', past: 'Settled', empty: 'No open reports', emptyPast: 'No settled reports', k: { item: 'Item', shop: 'Shop', agent: 'Agent’s declaration', message: 'Message', review: 'Buyer’s review', want: 'Request' }, n: c => c === 1 ? 'Reported once' : `Reported ${c} times`, said: 'What was reported', at: 'Reported', noNote: 'No explanation given', none: 'What was reported is not to be found; it may have been deleted',
      up: 'Still public', down: { item: 'Taken down', want: 'Taken down', shop: 'Stopped', message: 'The shop that sent it is stopped', review: 'Removed', agent: 'Declaration taken down' }, gone: 'No longer public', by: { shop: 'Sent by the shop', buyer: 'Sent by the buyer' }, see: 'Open the page', shop: 'Shop', addr: 'Address', text: { message: 'The message', review: 'The review', agent: 'What it says of the markup' },
      keep: 'Leave as is', close: 'Close', act: { down: 'Take down', stop: 'Stop the shop', stopAgent: 'Stop the agent', remove: 'Remove the review' }, again: 'Press again', out: { down: 'Taken down', stop: 'Shop stopped', remove: 'Review removed', keep: 'Left as is', gone: 'Closed; no longer public', undone: 'Undone', '': 'Closed' }, undo: { stop: 'Restore the shop', remove: 'Restore the review' }, undid: 'Restored',
      done: 'Done; whoever reported it will be told', kept: 'Closed; whoever reported it will be told', stopT: n => `Stop “${n}”`, stopHint: 'Its items, agent card and requests are no longer shown, and it can no longer answer buyers. The address and the explanation are published in the stop list.', stopNote: 'Reason', stale: 'It was settled already, or it has changed. The list is up to date now; please look again.' },
    sh: { t: 'Promotion', declare: 'Declare a share', add: 'Add a client', done: 'Added', empty: 'No shares waiting to go on chain', d1: 'In the Galeed guild window open Tools › Brokers › New declaration, fill in what is below and publish it.', d2: 'A declaration in force cannot be changed: check the address first.', a1: 'In the Galeed guild window open this declaration under Tools › Brokers, choose Add client and enter the seller’s address.', a2: 'Only orders opened after the client is on chain count.', auto: 'This page updates by itself about a minute after it is on chain.', broker: 'Broker address', seller: 'Seller address', decl: 'Declaration ID', nets: 'Networks', share: 'Share', shareV: (p, d) => `${p}%, ${d} days per client`, term: 'Term', termV: '180 days suggested', pay: 'Payout method', payV: 'Public split', n: c => c === 1 ? '1 seller has listed or quoted' : `${c} sellers have listed or quoted`, since: 'The first', promoter: 'Promoter', partner: 'Broker', err: 'Last attempt failed', on: t => `The registering program is running and will do these · last check ${t}`, off: t => `The registering program has stopped: do these by hand as below · last check ${t}`, at: 'Added', tx: 'View transaction' },
  };
  const ago = iso => { const m = (Date.now() - Date.parse(iso)) / 60e3; return m < 1 ? R.now : m < 60 ? R.ago(Math.floor(m), 'm') : m < 1440 ? R.ago(Math.floor(m / 60), 'h') : R.ago(Math.floor(m / 1440), 'd'); };
  const none = t => el('div', { class: 'empty-s' }, t), codeText = c => { return /^R\d+$/.test(c) ? `${c} · ${S.rcN[c.slice(1) - 1]}` : R.ms[c] || S.rc[c] || c; };
  const box = $('#judge'), get = () => A.api('GET', '/judge/reviews');

  /* 选原因、写说明的弹层：审核里驳回与举报里下架是同一张 */
  function refuse(title, kind, verb, hint, then) {
    const err = el('div', { class: 'err', role: 'alert' }, R.eWhy), note = el('textarea', { class: 'ta sm', id: 'rj-note', maxlength: 500, placeholder: R.notePh, 'aria-label': R.note }), tick = (c, t) => el('label', { class: 'radio' }, el('input', { type: 'checkbox', name: 'rj', value: c, onchange: () => err.classList.remove('on') }), el('span', {}, t));
    const rule = el('select', { class: 'sel', id: 'rj-rule', 'aria-label': R.rules, onchange: () => err.classList.remove('on') }, el('option', { value: '' }, R.rulePick), S.rcN.map((t, i) => el('option', { value: 'R' + (i + 1) }, `R${i + 1} · ${t}`)));
    const go = el('button', { type: 'button', class: 'btn primary', id: 'rj-go', onclick: () => {
      const codes = [rule.value, ...A.$$('input[name=rj]:checked', sh.mask).map(i => i.value)].filter(Boolean); if (!codes.length) return err.classList.add('on');
      then({ codes, note: note.value.trim() }, go, sh);
    } }, verb);
    const sh = sheetOf(title, el('div', { class: 'form rjform' },
      el('div', { class: 'lab' }, el('label', { for: 'rj-rule' }, R.rules), el('a', { class: 'more', href: A.GUILD_SITE + 'covenant.html', target: '_blank', rel: 'noopener' }, R.law, icon('ext', 13))), rule,
      el('div', { class: 'lab' }, el('label', {}, R.other)), el('div', { class: 'radios' }, Object.entries(R.ms).filter(([c]) => kind === 'item' || c !== 'M-CATEGORY').filter(([c]) => kind !== 'agent' || c !== 'M-IMAGE').map(([c, t]) => tick(c, t))),
      el('div', { class: 'lab' }, el('label', { for: 'rj-note' }, R.note), el('small', {}, R.opt)), note, el('p', { class: 'hint' }, hint), err), go);
  }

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
      agent: x => [A.ap.view(x.agent), x.description ? words(x, x.description, S.ag.rule) : null],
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
    const turnDown = x => refuse(R.noTitle(x.title || short(x.key)), x.kind, R.no, R.noHint, (more, go, sh) => send(x, Object.assign({ result: 'reject' }, more), go, sh));
    host.replaceChildren(filt, wrap); draw();
    return { async tick() {
      const n = await get(), s = JSON.stringify(n); if (s === was) return;
      /* 正在看的这一条被发布者改了：跟到改过的那一份，说一声 */
      const x = now().find(y => y.key === cur), y = x && st === 'pending' && !n.pending.some(z => z.key === cur) ? n.pending.find(z => sameOf(z) === sameOf(x)) : null;
      was = s; d = n; if (y) { cur = y.key; toast(R.changed, 4000); } draw();
    } };
  }

  /* ---------- 举报 ---------- */
  function reports(host, first, told) {
    const Q = R.rp; let d = first, only = 'open', was = JSON.stringify(first); const list = el('div', { class: 'jdlist' }), filt = el('div', { class: 'rvbar' });
    const refresh = async () => { d = await getReports(); was = JSON.stringify(d); draw(); };
    async function settle(g, more, key, sh, say) {
      key.disabled = true;
      try { await A.api('POST', '/judge/reports', Object.assign({ kind: g.kind, target: g.target, ids: g.ids }, more)); if (sh) sh.close(); toast(say); await refresh(); }
      catch (e) { key.disabled = false; if (e.code !== 'E_NOT_FOUND') return toast(S.netErr); if (sh) sh.close(); toast(Q.stale, 5000); try { await refresh(); } catch (y) { } }
    }
    const act = (g, a) => {
      const word = a === 'stop' && g.kind === 'agent' ? Q.act.stopAgent : Q.act[a];
      const b = el('button', { type: 'button', class: 'btn sm' + (a === g.subject.acts[0] ? ' primary' : ''), 'data-act': a, onclick: () => {
        const name = g.subject.title || (g.subject.shop && (g.subject.shop.nickname || short(g.subject.shop.address))) || Q.k[g.kind];
        if (a === 'down') return refuse(`${Q.act.down} · ${name}`, g.kind, Q.act.down, R.noHint, (more, go, sh) => settle(g, Object.assign({ result: 'down' }, more), go, sh, Q.done));
        if (a === 'stop') {
          const s = g.subject.shop, note = el('textarea', { class: 'ta sm', id: 'st-note', maxlength: 500, 'aria-label': Q.stopNote }), go = el('button', { type: 'button', class: 'btn primary', id: 'st-go', onclick: () => settle(g, { result: 'stop', note: note.value.trim() }, go, sh, Q.done) }, word);
          const sh = sheetOf(Q.stopT(s.nickname || short(s.address)), el('div', { class: 'form' }, el('p', {}, Q.stopHint), el('div', { class: 'lab' }, el('label', { for: 'st-note' }, Q.stopNote), el('small', {}, R.opt)), note), go); return;
        }
        /* 删评价没有弹层：点两下 */
        if (!b.dataset.sure) { b.dataset.sure = '1'; b.textContent = Q.again; setTimeout(() => { if (b.isConnected && !b.disabled) { delete b.dataset.sure; b.textContent = word; } }, 4000); return; }
        settle(g, { result: a }, b, null, Q.done);
      } }, word);
      return b;
    };
    const card = g => {
      const x = g.subject, open = only === 'open', s = x.shop, pic = x.image ? el('img', { class: 'rppic', src: A.imgSha(x.image, 480), alt: '', loading: 'lazy' }) : null, title = x.title || (s && (s.nickname || short(s.address))) || '';
      const state = x.state === 'up' ? Q.up : x.state === 'down' ? Q.down[g.kind] : Q.gone;
      return el('article', { class: 'rul jd rpt', 'data-kind': g.kind, 'data-target': g.target },
        el('header', {}, el('span', { class: 'when' }, fmtTime(open ? g.at : g.closedAt)), el('b', { class: 'what' }, Q.k[g.kind], title && g.kind !== 'message' ? [S.sep, el('span', { dir: 'auto' }, title)] : null), el('span', { class: 'tag' + (open && x.state === 'up' ? ' warm' : '') }, open ? state : Q.out[g.outcome] || Q.out[''])),
        el('div', { class: 'rpbody' }, pic, el('div', {},
          x.state === 'gone' && !x.title && !x.text ? el('p', { class: 'faint' }, Q.none) : null,
          x.text ? el('section', { class: 'rvtext' }, el('h3', {}, Q.text[g.kind], x.fromShop == null ? null : el('small', {}, S.sep, x.fromShop ? Q.by.shop : Q.by.buyer)), el('p', { dir: 'auto' }, x.text), A.tr.session('rp' + g.ids[0], () => null).below(x.text)) : null,
          el('section', { class: 'rvtext' }, el('h3', {}, Q.said, el('small', {}, S.sep, Q.n(g.reports.length))), g.reports.map(r => el('div', { class: 'rpsaid' }, el('b', {}, S['rp_' + r.reason]), el('span', { class: 'faint' }, fmtTime(r.at)), r.note ? el('p', { dir: 'auto' }, r.note) : null))))),
        s || x.page && x.state === 'up' ? el('div', { class: 'rpshop' }, s ? el('div', { class: 'cbox' }, A.crow((w => s.nickname ? `${w}${S.sep}${s.nickname}` : w)(g.kind === 'agent' ? S.ag.nav : Q.shop), s.address, { copy: s.address })) : null,
          x.page && x.state === 'up' ? el('a', { class: 'more', href: x.page, target: '_blank', rel: 'noopener' }, Q.see, icon('ext', 13)) : null) : null,
        open ? el('div', { class: 'acts' }, el('button', { type: 'button', class: 'btn sm', 'data-act': 'keep', onclick: e => settle(g, { result: 'keep' }, e.currentTarget, null, Q.kept) }, x.state === 'up' ? Q.keep : Q.close), el('span', { class: 'sp' }), [...x.acts].reverse().map(a => act(g, a)))
          : Q.undo[g.outcome] && x.state === 'down' ? el('div', { class: 'acts' }, el('button', { type: 'button', class: 'btn sm', 'data-act': 'undo', onclick: e => settle(g, { result: 'undo' }, e.currentTarget, null, Q.undid) }, Q.undo[g.outcome])) : null);
    };
    function draw() {
      told(d.open.length); const l = only === 'open' ? d.open : d.settled;
      filt.replaceChildren(segOf([['open', Q.open + (d.open.length ? ' ' + d.open.length : '')], ['settled', Q.past]], only, k => { only = k; draw(); }));
      list.replaceChildren(...(l.length ? l.map(card) : [none(only === 'open' ? Q.empty : Q.emptyPast)]));
    }
    host.replaceChildren(filt, list); draw();
    return { async tick() { const n = await getReports(), s = JSON.stringify(n); if (s === was || $('[data-sure]', host)) return; was = s; d = n; draw(); } };
  }

  /* ---------- 推广 ---------- */
  function shares(host, first, told) {
    const Q = R.sh; let d = first, was = JSON.stringify(first); const box_ = el('div', { class: 'jdlist shl' });
    const nets = l => [...new Set(l)].map(netName).join(S.sep), row = (k, v) => A.crow(k, v, { copy: v }), say = (k, v) => A.crow(k, v, { mono: false }), pct = b => num(String(b / 100));
    const part = (t, l, tips, card) => l.length ? el('section', { class: 'shsec' }, el('h2', {}, t), tips.map(x => el('p', { class: 'hint' }, x)), l.map(card)) : null;
    const toDeclare = x => el('article', { class: 'rul jd', 'data-declare': x.promoter }, el('div', { class: 'cbox' }, row(Q.broker, x.promoter), say(Q.share, Q.shareV(pct(d.terms.bps), d.terms.days)), say(Q.term, Q.termV), say(Q.pay, Q.payV), say(Q.nets, nets(x.chains))), el('p', { class: 'faint' }, `${Q.n(x.sellers)}${S.sep}${Q.since} ${fmtTime(x.since)}`), x.error ? el('p', { class: 'jdsame bad' }, `${Q.err}${S.sep}${x.error}`) : null);
    const toAdd = x => el('article', { class: 'rul jd', 'data-client': x.client }, el('header', {}, el('b', { class: 'what', dir: 'auto' }, x.nickname || short(x.client)), el('span', { class: 'faint' }, `${pct(x.bps)}%${S.sep}${x.promo ? Q.promoter : Q.partner} ${short(x.referrer)}`)), el('div', { class: 'cbox' }, row(Q.seller, x.client), row(Q.decl, x.declaration), say(Q.nets, nets(x.chains.map(c => c.chain)))), x.error ? el('p', { class: 'jdsame bad' }, `${Q.err}${S.sep}${x.error}`) : null);
    const added = x => el('article', { class: 'rul jd', 'data-done': x.client }, el('header', {}, el('span', { class: 'when' }, fmtTime(x.doneAt)), el('b', { class: 'what', dir: 'auto' }, x.nickname || short(x.client)), el('span', { class: 'faint' }, `${pct(x.bps)}%${S.sep}${x.promo ? Q.promoter : Q.partner} ${short(x.referrer)}`)), el('div', { class: 'cbox' }, x.chains.map(c => A.crow(netName(c.chain), c.tx || '—', c.tx ? { copy: c.tx, link: scan('tx', c.tx, c.chain) } : {}))));
    function draw() {
      told(d.declare.length + d.add.length);
      const g = d.program;
      box_.replaceChildren(...[g ? el('p', { class: 'jdsame' + (g.running ? '' : ' bad'), id: 'sh-program' }, (g.running ? Q.on : Q.off)(fmtTime(g.seenAt))) : null, part(Q.declare, d.declare, [Q.d1, Q.d2, Q.auto], toDeclare), part(Q.add, d.add, [Q.a1, Q.a2, Q.auto], toAdd), d.declare.length || d.add.length ? null : none(Q.empty), part(Q.done, d.done, [], added)].filter(Boolean));
    }
    host.replaceChildren(box_); draw();
    return { async tick() { const n = await getShares(), s = JSON.stringify(n); if (s !== was) { was = s; d = n; draw(); } } };
  }
  const getReports = () => A.api('GET', '/judge/reports'), getShares = () => A.api('GET', '/judge/shares');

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
    const all = () => Promise.all([get(), getReports(), cases(), getShares()]);
    let q, r, c, h; try { [q, r, c, h] = await all(); } catch (e) { return box.replaceChildren(emptyState(e.code === 'E_NOT_FOUND' ? J.none : S.netErr, null, el('a', { class: 'btn', href: 'index.html' }, S.home))); }
    const seg = el('div', {}), host = el('div', {}), waits = {}; let view = null;
    const count = () => { waits.review = q.pending.length; waits.reports = r.open.length; waits.disputes = c.filter(o => o.status === 'disputed' && !(o.talks && o.talks.state === 'settling')).length; waits.shares = h.declare.length + h.add.length; };
    const TABS = [['review', R.t], ['reports', R.rp.t], ['disputes', R.dis], ['shares', R.sh.t]], tab = () => { const k = location.hash.slice(1); return TABS.some(t => t[0] === k) ? k : 'review'; };
    const paint = () => seg.replaceChildren(segOf(TABS.map(([k, t]) => [k, t + (waits[k] ? ' ' + waits[k] : '')]), tab(), k => { location.hash = k === 'review' ? '' : k; }));
    const go = async fresh => {
      if (fresh) try { [q, r, c, h] = await all(); } catch (e) { } count(); box.classList.remove('rvone');
      const k = tab(), told = n => { waits[k] = n; paint(); };
      view = k === 'disputes' ? disputes(host, c) : k === 'reports' ? reports(host, r, told) : k === 'shares' ? shares(host, h, told) : reviews(host, q, told); paint();
    };
    document.title = J.t; const bell = el('div', {}); box.replaceChildren(el('div', { class: 'pagehead flat rvtop' }, el('h1', {}, J.t), seg), bell, host); await go();
    addEventListener('hashchange', () => go(true));
    /* 一个通知渠道都没开的，说一声在哪里开 */
    A.api('GET', '/me/notify').then(n => { if (!(n.push.devices || n.app.devices || (n.telegram && n.telegram.linked) || (n.email && n.email.address))) bell.replaceChildren(el('div', { class: 'previewnote', id: 'rv-bell' }, el('span', {}, R.bell), el('a', { class: 'btn sm', href: 'me.html#notify' }, R.bellGo, icon('right', 14)))); }).catch(() => { });
    setInterval(async () => { if (document.hidden || $('.mask:not(.bye)')) return; try { await view.tick(); } catch (e) { } }, 5000);
  }
  judge();
})();
