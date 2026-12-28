/* 退货：买家申请、卖家给地址、寄回、收到后退款（规范 §5.14）。钱仍由卖家在 Eravon 里退；这里记下每一步与期限，到期没做的写明 */
(function () {
  const A = window.AM, { el, icon, toast, sheetOf, S, api = A.api } = A;
  const T = A.words({ en: {
    t: 'Return', ask: 'Ask for a return', whyL: 'Reason', pick: 'Choose a reason', noteL: 'Details', notePh: 'What is wrong with it', eWhy: 'Choose a reason.', eNote: 'Write the reason.', submit: 'Send', asked: 'Return requested',
    why: { wrong: 'Wrong item sent', broken: 'Arrived damaged', differs: 'Not as described', missing: 'Items or parts missing', quality: 'Poor quality', fake: 'Suspected fake', unwanted: 'No longer wanted', size: 'Size or style does not suit', other: 'Other' },
    mind: 'This kind of return needs the seller’s agreement.', toPlat: 'Send it straight back to the platform’s shop',
    clock: t => `${t} left to confirm receipt. A return does not extend this time, so finish it before then.`,
    prove: 'Show that the buyer address is yours, then ask for a return.', proveGo: 'Verify the address',
    way: { back: 'Send it back', keep: 'Keep it and talk to the seller' }, soon: t => `Only ${t} left to confirm receipt, and the return is not finished. Open a dispute before then: afterwards you can no longer ask for a refund.`, sue: 'Open a dispute', sueWhy: 'If the ruling is a refund, or you both settle, the litigation fee you put down comes back to you.',
    b: {
      asked: ['Waiting for a return address', d => `The seller gives it in your Eravon messages by ${d}.`], askedOver: ['The seller is late with the address', 'You can open a dispute and ask for a refund.'],
      given: ['Send the goods back', d => `The return address is in the order’s Eravon messages. Send the goods by ${d}, then enter the tracking number. Use a service that can be tracked and keep the proof: loss or damage on the way back is yours.`],
      late: ['Return closed', 'The goods were not sent within 7 days. You can ask again.'], sent: ['Goods on their way back', 'The seller refunds within 3 days of receiving them.'],
      got: ['The seller has the goods', d => `The refund is due by ${d}.`], gotOver: ['The seller is late with the refund', 'You can open a dispute and ask for a refund.'],
      objected: ['The seller objects to what came back', 'You can talk to the seller, or open a dispute before the time to confirm runs out.'],
      declined: ['The seller turned the return down', 'You can talk to the seller, or open a dispute before the time to confirm runs out.'],
    },
    s: {
      asked: ['The buyer asks for a return', d => `Give the return address in the order’s Eravon messages by ${d}, then choose “Address sent”.`], askedOver: ['The return address is overdue', 'The buyer can open a dispute. Give the address now.'],
      given: ['Waiting for the buyer to send', d => `The buyer has until ${d}.`], late: ['Return closed', 'The buyer did not send the goods within 7 days.'],
      sent: ['The buyer has sent the goods', 'Once they arrive, choose “Goods received”, then refund within 3 days.'], sentPlat: ['The buyer has sent the goods to the platform’s shop', 'Once the platform has taken them back, choose “Goods received”, then refund within 3 days.'],
      got: ['Refund the buyer', d => `The refund is due by ${d}.`], gotOver: ['The refund is overdue', 'The buyer can open a dispute. Refund now.'], declined: ['Return turned down', ''],
      objected: ['Objection sent', 'Keep photos of the opened parcel and other evidence. The buyer can open a dispute, and the judge rules.'],
    },
    platWish: 'The buyer wants to send it straight back to the platform’s shop.', whyNot: 'Reason given', track: 'Tracking number', cancel: 'Withdraw', cancelled: 'Return withdrawn', sentGo: 'Enter tracking number', sentEdit: 'Change tracking number', linkL: 'Tracking page', opt: 'Optional', eNum: 'Enter the tracking number: letters and digits.', eLink: 'The link is not valid.',
    decline: 'Turn down', declineT: 'Turn the return down', declineL: 'Reason, shown to the buyer', eDecline: 'Write the reason.', given: 'Address sent', givenT: 'Return address sent', givenS: 'First send the address in the order’s Eravon messages, then choose “Address sent”. The buyer has 7 days from then to send the goods.', whose: 'Whose address', mine: 'Mine', plats: 'The platform’s shop',
    object: 'Object', objectT: 'Object to what came back', objectL: 'What is wrong, shown to the buyer', eObject: 'Write what is wrong.', whyObj: 'The seller’s objection', got: 'Goods received', gotS: 'Check the goods. The refund is due within 3 days from now; if they are not what was sent, object.', saved: 'Saved', late409: 'The other side has just acted. The page has been updated.',
    full: v => `Open the order in Eravon and choose “Issue a refund”. The judge’s standby fee of ${v} USDC comes out of your deposit; the rest of the deposit returns to you.`, fullD: 'The buyer has requested a refund. Open the order in Eravon, choose “Settle” and enter 100% as the buyer share.',
    how: { t: 'How much to refund', full: 'Refund in full', part: 'Refund a part' }, partL: 'Amount to refund', toBuyer: 'To the buyer', kept: 'You keep', share: 'Settlement share', ePart: 'Enter an amount below the price.', offer: 'Send to the buyer', offered: 'Sent to the buyer',
    steps: [() => 'Send the amount to the buyer, who sees it on the order.', () => 'A buyer who agrees requests a refund in Eravon and puts down the litigation fee.', p => `In Eravon, choose “Settle” and offer ${p}%. When the buyer accepts, the order closes and the fee returns to the buyer.`],
    stepD: p => `Open the order in Eravon, choose “Settle” and offer ${p}%. When the buyer accepts, the order closes and the litigation fee returns to the buyer.`,
    sOffer: ['Waiting for the buyer to request the refund', 'The buyer has your offer.'], sOfferD: ['Send the settlement', 'The buyer has requested a refund.'],
    bOffer: [x => `The seller offers to refund ${x} USDC`, (p, k) => `That is ${p}% of the price; the seller keeps ${k} USDC. If you agree, request the refund in Eravon. If not, talk to the seller.`], bOfferD: ['Waiting for the seller’s settlement', p => `Once the seller has sent it, check in Eravon that the share is ${p}%, then choose “Accept settlement”.`],
    agree: 'Agree and request the refund', agreeS: [() => 'Open the order in Eravon, choose “Request refund” and put down the litigation fee.', p => `The seller sends a settlement at ${p}%.`, p => `Under the dispute, check that the share is ${p}%, then choose “Accept settlement”. The refund is paid and the fee comes back to you.`], agreeN: 'If the seller does not send it at this share, the judge rules on both sides’ evidence.',
    rules: 'Return policy', r: {
      flow: ['Returns', 'Ask before the time to confirm runs out. The seller gives an address within 3 days, the buyer sends the goods within 7 days of it, and the seller checks and refunds within 3 days of receiving them. Loss or damage on the way back is the buyer’s.'],
      fault: ['Not as described', w => `Refunded in full once sent back. ${w} pays the return freight.`],
      days: ['No reason needed', (d, w) => `Within ${d} days of delivery. ${w} pays the return freight.`], daysFull: 'The whole price is refunded.', daysPlat: 'The refund is what the platform gives back. The agent’s markup and freight already paid are kept.',
      plat: ['Back to the platform', 'You may send the goods straight to the platform’s shop. The agent refunds once the platform has refunded it.'], keep: ['No need to send back', k => `Goods below ${k} USDC.`], words: 'Other terms' },
    who: { buyer: 'The buyer', seller: 'The seller' },
  }, zh: {
    t: '退货', ask: '申请退货', whyL: '退货原因', pick: '请选择原因', noteL: '具体情况', notePh: '写明商品有什么问题', eWhy: '请选择退货原因。', eNote: '请写明退货原因。', submit: '提交申请', asked: '已提交退货申请',
    why: { wrong: '发错商品', broken: '收到时已破损', differs: '与描述不符', missing: '少件或缺配件', quality: '质量问题', fake: '疑似假货', unwanted: '不想要了', size: '尺码或款式不合适', other: '其他原因' },
    mind: '这类退货须经卖家同意。', toPlat: '直接寄回原平台的商家',
    clock: t => `确认期限剩余 ${t}。退货不延长这一期限，请在到期前办完。`,
    prove: '请先验证买家地址归你所有，再申请退货。', proveGo: '前往验证',
    way: { back: '退货退款', keep: '不寄回，与卖家协商' }, soon: t => `确认期限只剩 ${t}，退货还没有办完。请在到期前发起争议，过期后不能再申请退款。`, sue: '发起争议', sueWhy: '裁决退款或双方和解的，垫付的诉讼费会返还给你。',
    b: {
      asked: ['等待卖家提供退货地址', d => `卖家须在 ${d} 前，在 Eravon 的订单消息中提供。`], askedOver: ['卖家发送地址逾期', '可发起争议申请退款。'],
      given: ['请寄出退货', d => `退货地址在 Eravon 的订单消息中。请在 ${d} 前寄出，并填写运单号。请用可以查询物流的方式寄出并保留凭证，途中丢失或损坏由买家承担。`],
      late: ['退货申请已关闭', '超过 7 天未寄出。仍需退货的，可以重新申请。'], sent: ['退货运输中', '卖家收到后 3 天内退款。'],
      got: ['卖家已收到退货', d => `卖家须在 ${d} 前退款。`], gotOver: ['卖家退款逾期', '可发起争议申请退款。'],
      objected: ['卖家对退货有异议', '可以与卖家协商，或在确认期限内发起争议申请退款。'],
      declined: ['卖家驳回了退货申请', '可以与卖家协商，或在确认期限内发起争议申请退款。'],
    },
    s: {
      asked: ['买家申请退货', d => `请在 ${d} 前，在 Eravon 的订单消息中把退货地址发给买家，再点「已发送地址」。`], askedOver: ['提供退货地址已逾期', '买家可以发起争议。请尽快提供。'],
      given: ['等待买家寄出', d => `买家须在 ${d} 前寄出。`], late: ['退货申请已关闭', '买家超过 7 天未寄出。'],
      sent: ['买家已寄出退货', '收到后点「已收到退货」，并在 3 天内退款。'], sentPlat: ['买家已寄回原平台的商家', '原平台确认收货后点「已收到退货」，并在 3 天内退款。'],
      got: ['请退款给买家', d => `须在 ${d} 前完成。`], gotOver: ['退款已逾期', '买家可以发起争议。请尽快退款。'], declined: ['已驳回退货申请', ''],
      objected: ['已对退货提出异议', '请保留开箱照片等证据。买家可以发起争议，由判官裁决。'],
    },
    platWish: '买家希望直接寄回原平台的商家。', whyNot: '驳回理由', track: '退货运单号', cancel: '撤回申请', cancelled: '已撤回退货申请', sentGo: '填写运单号', sentEdit: '修改运单号', linkL: '物流查询链接', opt: '选填', eNum: '请填写运单号，只含字母与数字。', eLink: '链接格式不正确。',
    decline: '驳回', declineT: '驳回退货申请', declineL: '驳回理由，买家可见', eDecline: '请填写驳回理由。', given: '已发送地址', givenT: '已发送退货地址', givenS: '请先在 Eravon 的订单消息中发送退货地址，再点「已发送地址」。买家从此刻起有 7 天寄出。', whose: '退货寄往', mine: '我的地址', plats: '原平台的商家',
    object: '提出异议', objectT: '对退货提出异议', objectL: '问题所在，买家可见', eObject: '请写明问题。', whyObj: '卖家的异议', got: '已收到退货', gotS: '请核对商品。从此刻起，须在 3 天内退款；与寄出的不符的，请提出异议。', saved: '已保存', late409: '对方刚刚操作过，页面已更新。',
    full: v => `在 Eravon 中打开该订单，点「发起退款」。判官的待命费 ${v} USDC 从你的押金中支付，其余押金退回。`, fullD: '买家已申请退款。在 Eravon 中打开该订单，点「达成和解」，退给买家的比例填 100%。',
    how: { t: '退款方式', full: '全额退款', part: '只退一部分' }, partL: '退款金额', toBuyer: '退给买家', kept: '你保留', share: '和解比例', ePart: '请填写低于货款的金额。', offer: '发给买家确认', offered: '已发给买家',
    steps: [() => '发给买家确认，买家在订单中看到金额。', () => '买家同意的，在 Eravon 申请退款并垫付诉讼费。', p => `你在 Eravon 中点「达成和解」，按 ${p}% 发出。买家同意后结案，诉讼费退还给买家。`],
    stepD: p => `在 Eravon 中打开该订单，点「达成和解」，按 ${p}% 发出。买家同意后结案，诉讼费退还给买家。`,
    sOffer: ['等待买家申请退款', '已把退款金额发给买家。'], sOfferD: ['请发出和解', '买家已申请退款。'],
    bOffer: [x => `卖家提出退还 ${x} USDC`, (p, k) => `占货款的 ${p}%，其余 ${k} USDC 归卖家。同意的，在 Eravon 申请退款；不同意的，可以与卖家协商。`], bOfferD: ['等待卖家发出和解', p => `卖家发出后，在 Eravon 中核对比例为 ${p}%，再点「同意和解」。`],
    agree: '同意并申请退款', agreeS: [() => '在 Eravon 中打开该订单，点「申请退款」，并垫付诉讼费。', p => `卖家按 ${p}% 发出和解。`, p => `在「争议」中核对比例为 ${p}%，再点「同意和解」。退款到账，诉讼费退还给你。`], agreeN: '卖家没有按这一比例发出和解的，由判官依双方证据裁决。',
    rules: '退货条例', r: {
      flow: ['退货流程', '买家在确认期限内申请。卖家 3 天内提供退货地址，买家收到地址后 7 天内寄出，卖家收到退货后 3 天内核对并退款。退回途中丢失或损坏的，由买家承担。'],
      fault: ['商品与描述不符', w => `寄回后全额退款，寄回运费由${w}承担。`],
      days: ['无理由退货', (d, w) => `签收后 ${d} 天内，寄回运费由${w}承担。`], daysFull: '退还全部货款。', daysPlat: '退款为原平台实际退回的金额，代购加价与已付运费不退。',
      plat: ['寄回原平台', '可以把商品直接寄给原平台的商家，代购收到原平台的退款后退款。'], keep: ['免寄回', k => `价格低于 ${k} USDC 的商品。`], words: '其他条款' },
    who: { buyer: '买家', seller: '卖家' },
  } }, 'returns');
  const FAULTS = ['wrong', 'broken', 'differs', 'missing', 'quality', 'fake'], MINDS = ['unwanted', 'size'];
  const NONE = { days: 0, freight: 'buyer', fault: 'seller', keep: null, platform: false, full: false, words: '' };
  const fail = (err, m) => { err.textContent = m; err.classList.add('on'); };
  const said = e => e.code === 'E_RATE' ? S.rate : e.code === 'E_FORM' || e.code === 'E_NOT_FOUND' ? T.late409 : S.netErr;
  const row = (k, v) => el('div', {}, el('dt', {}, k), el('dd', {}, v));

  /* 退货条例：每家店与每位代购的页面、店铺设置里同一份。没有承诺的不写 */
  function rulesView(t, agent) {
    const v = Object.assign({}, NONE, t || {}), R = T.r, w = x => T.who[x], gap = A.EN ? ' ' : '';
    return el('dl', { class: 'retrules' }, row(...R.flow), row(R.fault[0], R.fault[1](w(v.fault))),
      v.days > 0 ? row(R.days[0], R.days[1](v.days, w(v.freight)) + (agent ? gap + (v.full ? R.daysFull : R.daysPlat) : '')) : null,
      agent && v.platform ? row(...R.plat) : null, v.keep ? row(R.keep[0], R.keep[1](A.num(v.keep))) : null, v.words ? row(R.words, v.words) : null);
  }

  /* 第一级：退货，或不寄回、与卖家协商。争议收在最下面一行。talk 是协商那一半（{ el, go }），dispute 打开第二级 */
  async function openAsk(o, b, now, done, talk, dispute) {
    /* 进度还没读到就点了的：现在读一次，再断定这个地址归不归他 */
    if (!b) try { b = (await api('GET', '/buying')).orders.find(x => x.chain === o.chain && x.order === o.order) || null; } catch (e) { return toast(said(e)); }
    /* 退货要先认出买家；协商与争议不用 */
    if (!b || b.role !== 'buyer') { const s0 = sheetOf(T.ask, el('div', { class: 'claimdoc' }, el('section', {}, el('h4', {}, T.way.back), el('p', {}, T.prove), el('a', { class: 'btn', href: 'me.html#security' }, T.proveGo)), el('section', {}, el('h4', {}, T.way.keep), [...talk.el.childNodes]), stuck(() => { s0.close(); dispute(); })), talk.go); return; }
    const p = b.promise || {}, why = el('select', { class: 'sel', id: 'rt-why' }, el('option', { value: '' }, T.pick), FAULTS.concat(MINDS, 'other').map(k => el('option', { value: k }, T.why[k])));
    const note = el('textarea', { class: 'ta sm', id: 'rt-note', maxlength: 300, placeholder: T.notePh }), plat = el('input', { type: 'checkbox', id: 'rt-plat' });
    const mind = el('p', { class: 'hint', hidden: true }, T.mind), err = el('div', { class: 'err' });
    why.addEventListener('change', () => { mind.hidden = !MINDS.includes(why.value) || p.days > 0; err.classList.remove('on'); });
    const go = el('button', { type: 'button', class: 'btn primary', id: 'rt-go', onclick: async () => {
      if (!why.value) return fail(err, T.eWhy); if (why.value === 'other' && !note.value.trim()) return fail(err, T.eNote);
      go.disabled = true;
      try { await api('POST', '/returns', { chain: o.chain, order: o.order, reason: why.value, note: note.value.trim(), platform: plat.checked }); sh.close(); toast(T.asked); done(); } catch (e) { go.disabled = false; fail(err, said(e)); }
    } }, T.submit);
    const by = o.confirmBy || b.confirmBy, left = by ? Math.floor((Date.parse(by) - now) / 1000) : null;
    const back = el('div', { class: 'form' }, left > 0 ? el('p', { class: 'hint' }, T.clock(A.leftDur(left))) : null, el('label', { for: 'rt-why' }, T.whyL), why, mind, el('label', { for: 'rt-note' }, T.noteL), note,
      p.platform ? el('label', { class: 'netck' }, plat, T.toPlat) : null, err);
    talk.el.hidden = talk.go.hidden = true;
    const pick = k => { const y = k === 'back'; back.hidden = go.hidden = !y; talk.el.hidden = talk.go.hidden = y; };
    const way = el('div', { class: 'waypick', role: 'radiogroup', 'aria-label': T.ask }, ['back', 'keep'].map(k => el('label', { class: 'netck' }, el('input', { type: 'radio', name: 'rt-way', value: k, checked: k === 'back', onchange: () => pick(k) }), T.way[k])));
    const sh = sheetOf(T.ask, el('div', { class: 'claimdoc' }, way, back, talk.el, stuck(() => { sh.close(); dispute(); })), [talk.go, go]);
  }
  /* 第二级的入口：一行小字 */
  const stuck = go => el('p', { class: 'hint stuck' }, S.fd.stuck, ' ', el('button', { type: 'button', class: 'linkbtn', 'data-dispute': '', onclick: go }, S.fd.k));
  /* 填运单号 */
  function openSent(r, act) {
    const num = el('input', { class: 'inp mono', id: 'rt-num', maxlength: 40, autocomplete: 'off', spellcheck: 'false', value: r.number || '' }), link = el('input', { class: 'inp', id: 'rt-link', maxlength: 300, placeholder: T.opt, autocomplete: 'off', spellcheck: 'false', value: r.link || '' }), err = el('div', { class: 'err' });
    const go = el('button', { type: 'button', class: 'btn primary', id: 'rt-go', onclick: async () => {
      const n = num.value.trim(), raw = link.value.trim(), u = raw ? A.findLink(raw) : '';
      if (!/^[\x21-\x7e][\x20-\x7e]*$/.test(n)) return fail(err, T.eNum); if (raw && !u) return fail(err, T.eLink);
      go.disabled = true; const m = await act({ do: 'sent', number: n, link: u }); if (m) { go.disabled = false; fail(err, m); } else sh.close();
    } }, S.save);
    const sh = sheetOf(T.sentGo, el('div', { class: 'form' }, el('label', { for: 'rt-num' }, T.track), num, el('label', { for: 'rt-link' }, T.linkL), link, err), go);
  }
  /* 驳回；寄回的东西不对的，提出异议 */
  function openDecline(act, obj) {
    const ta = el('textarea', { class: 'ta sm', id: 'rt-no', maxlength: 300 }), err = el('div', { class: 'err' });
    const go = el('button', { type: 'button', class: 'btn primary', id: 'rt-go', onclick: async () => { if (!ta.value.trim()) return fail(err, obj ? T.eObject : T.eDecline); go.disabled = true; const m = await act({ do: obj ? 'object' : 'decline', note: ta.value.trim() }); if (m) { go.disabled = false; fail(err, m); } else sh.close(); } }, obj ? T.object : T.decline);
    const sh = sheetOf(obj ? T.objectT : T.declineT, el('div', { class: 'form' }, el('label', { for: 'rt-no' }, obj ? T.objectL : T.declineL), ta, err), go);
  }
  /* 已发送地址、已收到退货：各确认一次 */
  function openGiven(r, p, act) {
    const sel = p.platform ? el('select', { class: 'sel', id: 'rt-whose' }, el('option', { value: '' }, T.mine), el('option', { value: '1' }, T.plats)) : null, err = el('div', { class: 'err' }); if (sel) sel.value = r.platform ? '1' : '';
    const go = el('button', { type: 'button', class: 'btn primary', id: 'rt-go', onclick: async () => { go.disabled = true; const m = await act(Object.assign({ do: 'given' }, sel ? { platform: !!sel.value } : {})); if (m) { go.disabled = false; fail(err, m); } else sh.close(); } }, T.given);
    const sh = sheetOf(T.givenT, el('div', { class: 'form' }, el('p', {}, T.givenS), sel ? [el('label', { for: 'rt-whose' }, T.whose), sel] : null, err), go);
  }
  function openGot(act) {
    const err = el('div', { class: 'err' }), go = el('button', { type: 'button', class: 'btn primary', id: 'rt-go', onclick: async () => { go.disabled = true; const m = await act({ do: 'got' }); if (m) { go.disabled = false; fail(err, m); } else sh.close(); } }, T.got);
    const sh = sheetOf(T.got, el('div', { class: 'form' }, el('p', {}, T.gotS), err), go);
  }
  const cents = v => A.num(String(Math.round(v * 100) / 100)), pctOf = bps => String(bps / 100);
  const steps = (l, ...a) => el('ol', { class: 'rtsteps' }, l.map(f => el('li', {}, f(...a))));
  /* 卖家退款：全额直接退；只退一部分的，定好金额与比例发给买家，买家先申请退款，再在 Eravon 里和解 */
  const parts = new Map();
  function refundHow(o, r, act) {
    const price = Number(o.price), d = (A.STATE && A.STATE.deposit) || {}, sued = o.status === 'disputed', given = r.offer ? r.offer.bps : 0;
    let keep = parts.get(o.order); if (!keep || keep.given !== given) { keep = { given, part: !!given, bps: given, v: given ? cents(price * given / 1e4).replace(/,/g, '') : '', tiers: keep && keep.tiers }; parts.set(o.order, keep); }
    const full = el('p', {}, sued ? T.fullD : T.full(A.num(String(Math.round(price * (d.premiumBps || 0)) / 1e4))));
    /* 买家还没申请退款而确认期限已过的，走不了和解，只剩全额退 */
    if (!sued && o.confirmBy && Date.parse(o.confirmBy) <= Date.now()) return el('div', { class: 'rthow' }, full);
    const inp = el('input', { class: 'inp', id: 'rt-part-' + o.order, inputmode: 'decimal', autocomplete: 'off', value: keep.v }), chips = el('div', { class: 'claimpick' }), out = el('div', { class: 'rtout', role: 'status' });
    const send = el('button', { type: 'button', class: 'btn sm primary', 'data-rt': 'offer', onclick: async () => { send.disabled = true; const m = await act({ do: 'offer', bps: keep.bps }); if (m) { send.disabled = false; toast(m); } } });
    const paint = () => {
      const bad = !!keep.v && !keep.bps, p = pctOf(keep.bps || 0);
      chips.replaceChildren(...(keep.tiers || []).map(b => el('button', { type: 'button', class: 'chip' + (b === keep.bps ? ' on' : ''), 'aria-pressed': b === keep.bps, onclick: () => { keep.bps = b; inp.value = keep.v = cents(price * b / 1e4).replace(/,/g, ''); paint(); } }, S.refundPct(b / 100))));
      send.disabled = !keep.bps || keep.bps === given; send.textContent = keep.bps && keep.bps === given ? T.offered : T.offer;
      out.replaceChildren(...(bad ? [el('p', { class: 'warnp' }, T.ePart)] : keep.bps ? [el('dl', { class: 'rtsum' }, row(T.toBuyer, el('b', {}, cents(price * keep.bps / 1e4) + ' USDC')), row(T.kept, el('b', {}, cents(price - Math.round(price * keep.bps / 100) / 100) + ' USDC')),
        row(T.share, el('span', {}, el('b', {}, p + '%'), el('button', { type: 'button', class: 'mini', title: S.copyV, 'aria-label': S.copyV, html: A.ICON.copy, onclick: e => A.copyText(p, e.currentTarget) })))), sued ? el('p', {}, T.stepD(p)) : steps(T.steps, p)] : []));
    };
    inp.addEventListener('input', () => { const v = inp.value.trim(), ok = /^\d{1,9}(\.\d{1,2})?$/.test(v) && +v > 0 && +v < price; keep.v = v; keep.bps = ok ? Math.min(9999, Math.max(1, Math.round(+v / price * 1e4))) : 0; paint(); });
    if (!keep.tiers) { keep.tiers = [3000, 5000]; A.gd.ladderOf(o).then(l => { const t = [...new Set(l.map(x => x.buyerBps).filter(b => b > 0 && b < 10000))].sort((a, z) => a - z); keep.tiers = t; paint(); }).catch(() => { }); }
    paint();
    const part = el('div', { class: 'rtpart' }, el('label', { for: inp.id }, T.partL), el('div', { class: 'rtamt' }, chips, el('div', { class: 'unit' }, inp, el('em', {}, 'USDC'))), out, el('div', { class: 'acts' }, send));
    const show = () => { full.hidden = keep.part; part.hidden = !keep.part; }; show();
    return el('div', { class: 'rthow' }, el('div', { class: 'waypick', role: 'radiogroup', 'aria-label': T.how.t }, ['full', 'part'].map(k => el('label', { class: 'netck' }, el('input', { type: 'radio', name: 'rt-how-' + o.order, value: k, checked: (k === 'part') === keep.part, onchange: () => { keep.part = k === 'part'; show(); } }), T.how[k]))), full, part);
  }

  /* 订单里的一块：退到哪一步、轮到谁、什么时候到期。seller 为真时是卖家那一面 */
  function panel(o, b, seller, done, sue, talk, agree) {
    const r = b && b.return; if (!r || r.phase === 'ended' || o.status === 'closed') return null;
    const W = seller ? T.s : T.b, late = r.over && (r.phase === 'asked' || r.phase === 'got'), key = r.phase === 'sent' && seller && r.platform ? 'sentPlat' : late ? r.phase + 'Over' : r.phase, suit = o.status === 'disputed', bid = r.phase === 'got' ? r.offer : null, price = Number(o.price);
    let [head, text] = bid ? (seller ? suit ? T.sOfferD : T.sOffer : suit ? T.bOfferD : T.bOffer) : W[key];
    /* 卖家提出只退一部分的：轮到买家。已经在争议里的，不再劝他发起争议 */
    if (bid && !seller) { const p = pctOf(bid.bps), back = Math.round(price * bid.bps / 100) / 100, f = text; if (typeof head === 'function') head = head(cents(back)); text = f(p, cents(price - back)); } else if (late && suit && !seller) text = '';
    /* 确认期限快到而退货没办完：争议这一步提到最前 */
    const secs = !seller && o.status === 'delivered' && o.confirmBy ? Math.floor((Date.parse(o.confirmBy) - Date.now()) / 1000) : null, short = secs != null && secs > 0 && secs <= 3 * 86400 && ['asked', 'given', 'sent', 'got'].includes(r.phase);
    const act = async body => { try { await api('PUT', '/returns/' + r.id, body); toast(body.do === 'cancel' ? T.cancelled : T.saved); done(); return null; } catch (e) { if (e.code === 'E_FORM' || e.code === 'E_NOT_FOUND') done(); return said(e); } };
    const btn = (t, f, main, id) => el('button', { type: 'button', class: 'btn sm' + (main ? ' primary' : ''), 'data-rt': id, onclick: f }, t), can = [];
    if (!seller) {
      if (r.phase === 'given') can.push(btn(T.sentGo, () => openSent(r, act), true, 'sent')); if (r.phase === 'sent') can.push(btn(T.sentEdit, () => openSent(r, act), false, 'sent'));
      if (bid && o.status === 'delivered' && agree) { can.push(btn(T.agree, () => agree(bid.bps), true, 'agree')); if (talk) can.push(btn(S.fd.talk, talk, false, 'talk')); }
      const stop = late || r.phase === 'declined' || r.phase === 'objected';
      if ((stop || short) && o.status === 'delivered' && sue) can.push(btn(T.sue, sue, !bid, 'sue')); if (stop && talk) can.push(btn(S.fd.talk, talk, false, 'talk'));
      if (r.phase === 'asked' || r.phase === 'given') can.push(btn(T.cancel, async e => { const k = e.currentTarget; k.disabled = true; const m = await act({ do: 'cancel' }); if (m) { k.disabled = false; toast(m); } }, false, 'cancel'));
    } else {
      if (r.phase === 'asked') { can.push(btn(T.given, () => openGiven(r, b.promise || {}, act), true, 'given')); if (r.canDecline) can.push(btn(T.decline, () => openDecline(act), false, 'decline')); }
      if (r.phase === 'sent') can.push(btn(T.got, () => openGot(act), true, 'got')); if (r.phase === 'sent' || r.phase === 'got') can.push(btn(T.object, () => openDecline(act, true), false, 'object'));
    }
    const words = [T.why[r.reason] || T.why.other, r.note].filter(Boolean).join(S.sep), body = typeof text === 'function' ? text(A.fmtTime(r.due)) : text;
    return el('section', { class: 'rtbox' + (late ? ' late' : ''), 'data-return': r.phase }, el('h4', {}, icon('box', 15), head), body ? el('p', {}, body) : null, !seller && late && !suit ? el('p', {}, T.sueWhy) : null, short ? el('p', { class: 'warnp' }, T.soon(A.leftDur(secs))) : null,
      el('dl', {}, row(T.whyL, words), r.why ? row(r.phase === 'objected' ? T.whyObj : T.whyNot, r.why) : null, r.number ? row(T.track, el('span', { class: 'mono' }, r.number, r.link ? [' ', el('a', { class: 'mini', href: r.link, target: '_blank', rel: 'noopener noreferrer nofollow', title: S.open, 'aria-label': S.open, html: A.ICON.ext })] : null)) : null),
      r.platform && r.phase === 'asked' && seller ? el('p', {}, T.platWish) : null, seller && r.phase === 'got' ? refundHow(o, r, act) : null, can.length ? el('div', { class: 'acts' }, can) : null);
  }
  /* 能不能申请：寄来的商品，已交付，确认期限没过，没有正在走的一次 */
  const canAsk = (o, b, physical, now) => physical && o.status === 'delivered' && !(o.ship && o.ship.stage === 'freight') && !(o.confirmBy && Date.parse(o.confirmBy) <= now) && !(b && b.return && !['ended', 'late', 'declined'].includes(b.return.phase));
  A.rt = { T, NONE, rulesView, openAsk, panel, canAsk, stuck, steps, pctOf };
})();
