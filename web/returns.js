/* 退货与部分退款：买家申请、卖家给地址、寄回、收到后退款；或商定退多少，在 Eravon 和解（规范 §5.14）。钱仍由卖家在 Eravon 里退；这里记下每一步与期限，到期没做的写明 */
(function () {
  const A = window.AM, { el, icon, toast, sheetOf, S, api = A.api } = A;
  const T = A.words({ en: {
    t: 'Return', ask: 'Return or refund', askPart: 'Ask for a partial refund', whyL: 'Reason', pick: 'Choose a reason', noteL: 'Details', notePh: 'What is wrong with it', eWhy: 'Choose a reason.', eNote: 'Write the reason.', submit: 'Send', asked: 'Return requested',
    why: { wrong: 'Wrong item sent', broken: 'Arrived damaged', differs: 'Not as described', missing: 'Items or parts missing', quality: 'Poor quality', fake: 'Suspected fake', unwanted: 'No longer wanted', size: 'Size or style does not suit', other: 'Other' },
    mind: 'This kind of return needs the seller’s agreement.', toPlat: 'Send it straight back to the platform’s shop',
    clock: t => `${t} left to confirm receipt. Asking does not extend this time, so finish before then.`,
    prove: 'Show that the buyer address is yours, then ask.', proveGo: 'Verify the address',
    way: { back: 'Return and refund', part: 'Partial refund' }, soon: t => `Only ${t} left to confirm receipt, and the refund is not finished. Open a dispute before then: afterwards you can no longer ask for a refund.`, sue: 'Open a dispute', sueWhy: 'If the ruling is a refund, or you both settle, the litigation fee you put down comes back to you.',
    b: {
      asked: ['Waiting for a return address', d => `The seller gives it in your Eravon messages by ${d}.`], askedOver: ['The seller is late with the address', 'You can open a dispute and ask for a refund.'],
      given: ['Send the goods back', d => `The return address is in the order’s Eravon messages. Send the goods by ${d}, then enter the tracking number. Use a service that can be tracked and keep the proof: loss or damage on the way back is yours.`],
      late: ['Return closed', (d, p, L) => `The goods were not sent within ${L.send}. You can ask again.`], sent: ['Goods on their way back', (d, p, L) => `The seller refunds within ${L.check} of receiving them.`],
      got: ['The seller has the goods', d => `The refund is due by ${d}.`], gotOver: ['The seller is late with the refund', 'You can open a dispute and ask for a refund.'],
      objected: ['The seller objects to what came back', 'You can talk to the seller, or open a dispute before the time to confirm runs out.'],
      declined: ['The seller turned the return down', 'You can talk to the seller, or open a dispute before the time to confirm runs out.'],
      part: ['Waiting for the seller’s answer', d => `The answer is due by ${d}.`], partOver: ['The seller is late with the answer', 'You can open a dispute and ask for a refund.'], partNo: ['The seller turned the partial refund down', 'You can talk to the seller, or open a dispute before the time to confirm runs out.'],
      settleSent: ['The seller has sent the settlement', (d, p) => `Check in Eravon that the buyer share is ${p}% and choose “Accept settlement”: the refund is paid. It is good until ${d}.`], settle: ['Waiting for the seller’s settlement', (d, p) => `The seller sends it by ${d}. Then check in Eravon that the buyer share is ${p}% and choose “Accept settlement”: the refund is paid.`], settleFull: ['Waiting for the refund', d => `The seller refunds the whole price by ${d}.`], settleOver: ['The seller is late with the settlement', 'You can open a dispute and ask for a refund.'],
    },
    s: {
      asked: ['The buyer asks for a return', d => `Give the return address in the order’s Eravon messages by ${d}, then choose “Address sent”.`], askedOver: ['The return address is overdue', 'The buyer can open a dispute. Give the address now.'],
      given: ['Waiting for the buyer to send', d => `The buyer has until ${d}.`], late: ['Return closed', (d, p, L) => `The buyer did not send the goods within ${L.send}.`],
      sent: ['The buyer has sent the goods', (d, p, L) => `Once they arrive, choose “Goods received”, then refund within ${L.check}.`], sentPlat: ['The buyer has sent the goods to the platform’s shop', (d, p, L) => `Once the platform has taken them back, choose “Goods received”, then refund within ${L.check}.`],
      got: ['Refund the buyer', d => `The refund is due by ${d}.`], gotOver: ['The refund is overdue', 'The buyer can open a dispute. Refund now.'], declined: ['Return turned down', ''],
      part: ['The buyer asks for a partial refund', d => `Nothing is sent back. Answer by ${d}.`], partOver: ['The answer is overdue', 'The buyer can open a dispute. Answer now.'], partNo: ['Partial refund turned down', ''], bid: ['Waiting for the buyer’s answer', ''],
      settleSent: ['Settlement sent, waiting for the buyer', d => `The order closes when the buyer accepts. It is good until ${d}.`], settle: ['Send the settlement', d => `It is due by ${d}.`], settleOver: ['The settlement is overdue', 'The buyer can open a dispute. Send it now.'],
      objected: ['Objection sent', 'Keep photos of the opened parcel and other evidence. The buyer can open a dispute, and the judge rules.'],
    },
    platWish: 'The buyer wants to send it straight back to the platform’s shop.', whyNot: 'Reason given', track: 'Tracking number', cancel: 'Withdraw', cancelled: 'Withdrawn', sentGo: 'Enter tracking number', sentEdit: 'Change tracking number', linkL: 'Tracking page', opt: 'Optional', eNum: 'Enter the tracking number: letters and digits.', eLink: 'The link is not valid.',
    decline: 'Turn down', declineT: 'Turn the return down', declineL: 'Reason, shown to the buyer', eDecline: 'Write the reason.', given: 'Address sent', givenT: 'Return address sent', givenS: L => `First send the address in the order’s Eravon messages, then choose “Address sent”. The buyer has ${L.send} from then to send the goods.`, whose: 'Whose address', mine: 'Mine', plats: 'The platform’s shop',
    object: 'Object', objectT: 'Object to what came back', objectL: 'What is wrong, shown to the buyer', eObject: 'Write what is wrong.', whyObj: 'The seller’s objection', got: 'Goods received', gotS: L => `Check the goods. The refund is due within ${L.check} from now; if they are not what was sent, object.`, saved: 'Saved', late409: 'The other side has just acted. The page has been updated.',
    full: v => `Open the order in Eravon and choose “Issue a refund”. The judge’s standby fee of ${v} USDC comes out of your deposit; the rest of the deposit returns to you.`, fullD: 'Open the order in Eravon, choose “Settle” and enter 100% as the buyer share.',
    how: { t: 'How much to refund', full: 'Refund in full', part: 'Refund a part' }, partL: 'Amount to refund', toBuyer: 'To the buyer', kept: 'You keep', toYou: 'To you', theirs: 'The seller keeps', share: 'Share of the price', ePart: 'Enter an amount below the price.', eAmt: 'Enter an amount up to the price.', eNone: 'Choose or enter an amount.', offer: 'Send to the buyer',
    partHow: 'Nothing is sent back. Once the seller agrees, the seller sends a settlement in Eravon; you accept it there and the refund is paid.', partAsked: 'Partial refund requested',
    steps: [() => 'Send the amount to the buyer.', p => `When the buyer agrees, choose “Settle” in Eravon and enter ${p}% as the buyer share.`, () => 'The buyer chooses “Accept settlement” in Eravon and the order closes.'],
    stepS: (p, v) => `Open the order in Eravon, choose “Settle” and enter ${p}% as the buyer share. The order closes when the buyer accepts. The judge’s standby fee of ${v} USDC comes out of your deposit; the rest of the deposit returns to you.`,
    bid: [x => `The seller offers to refund ${x} USDC`, (p, k) => `That is ${p}% of the price; the seller keeps ${k} USDC. If you agree, the seller sends the settlement in Eravon.`],
    agree: 'Agree', counter: 'Offer another amount', change: 'Change the amount', declinePT: 'Turn the partial refund down',
    suit: { t: 'Returns once in dispute', by: 'The Akhuzan covenant applies.', now: ['In dispute', 'The judge rules on both sides’ evidence.'], ev: 'Both sides hand in all their evidence within 20 days of the dispute.', evBy: d => `Both sides hand in all their evidence by ${d}.`, soon: 'Once it is all in, the ruling usually comes within 10 days. In special cases it can take longer, up to 90 days after the dispute is opened.', l: ['Opening a dispute asks for a return and refund; nothing else needs to be requested.', 'Within 3 days, the seller gives a return address in Eravon’s case messages, or writes why the return is refused.', 'Within 7 days of getting the address, the buyer sends the goods and hands in the waybill.', 'Within 3 days of delivery, the seller checks them. If they are right, or no objection comes in time, the refund the terms provide is ruled.', 'If the seller refuses, does not answer in time or will not take the parcel, the judge rules on the evidence, and a refund no longer depends on sending the goods back.', 'The risk on the way back is the buyer’s, who also shows that the parcel arrived. The two sides settle the return freight between them under the terms.'], no: 'These steps do not apply to disputes with nothing to send back, such as goods that never arrived.', till: d => `If the goods are to go back, the seller gives the address or a reason by ${d}.` },
    nd: n => `${n} day${n === 1 ? '' : 's'}`, unset: 'No return policy yet.', brief: { days: d => `Within ${d} days, no reason needed`, bad: 'If not as described' },
    rules: 'Return policy', r: {
      flow: ['Returns', L => `Ask before the time to confirm runs out. The seller gives an address within ${L.give}, the buyer sends the goods within ${L.send} of it, and the seller checks and refunds within ${L.check} of receiving them. Loss or damage on the way back is the buyer’s.`],
      fault: ['Not as described', w => `Refunded in full once sent back. ${w} pays the return freight.`],
      days: ['No reason needed', (d, w) => `Within ${d} days of delivery. ${w} pays the return freight.`], daysFull: 'The whole price is refunded.', daysPlat: 'The refund is what the platform gives back. The agent’s markup and freight already paid are kept.',
      plat: ['Back to the platform', 'You may send the goods straight to the platform’s shop. The agent refunds once the platform has refunded it.'], keep: ['No need to send back', k => `Goods below ${k} USDC.`], words: 'Other terms' },
    who: { buyer: 'The buyer', seller: 'The seller' },
  }, zh: {
    t: '退货', ask: '申请退货退款', askPart: '申请部分退款', whyL: '申请原因', pick: '请选择原因', noteL: '具体情况', notePh: '写明商品有什么问题', eWhy: '请选择原因。', eNote: '请写明原因。', submit: '提交申请', asked: '已提交退货申请',
    why: { wrong: '发错商品', broken: '收到时已破损', differs: '与描述不符', missing: '少件或缺配件', quality: '质量问题', fake: '疑似假货', unwanted: '不想要了', size: '尺码或款式不合适', other: '其他原因' },
    mind: '这类退货须经卖家同意。', toPlat: '直接寄回原平台的商家',
    clock: t => `确认期限剩余 ${t}。申请不延长这一期限，请在到期前办完。`,
    prove: '请先验证买家地址归你所有，再提交申请。', proveGo: '前往验证',
    way: { back: '退货退款', part: '部分退款' }, soon: t => `确认期限只剩 ${t}，退款还没有办完。请在到期前发起争议，过期后不能再申请退款。`, sue: '发起争议', sueWhy: '裁决退款或双方和解的，垫付的诉讼费会返还给你。',
    b: {
      asked: ['等待卖家提供退货地址', d => `卖家须在 ${d} 前，在 Eravon 的订单消息中提供。`], askedOver: ['卖家发送地址逾期', '可发起争议申请退款。'],
      given: ['请寄出退货', d => `退货地址在 Eravon 的订单消息中。请在 ${d} 前寄出，并填写运单号。请用可以查询物流的方式寄出并保留凭证，途中丢失或损坏由买家承担。`],
      late: ['退货申请已关闭', (d, p, L) => `超过 ${L.send}未寄出。仍需退货的，可以重新申请。`], sent: ['退货运输中', (d, p, L) => `卖家收到后 ${L.check}内退款。`],
      got: ['卖家已收到退货', d => `卖家须在 ${d} 前退款。`], gotOver: ['卖家退款逾期', '可发起争议申请退款。'],
      objected: ['卖家对退货有异议', '可以与卖家协商，或在确认期限内发起争议申请退款。'],
      declined: ['卖家驳回了退货申请', '可以与卖家协商，或在确认期限内发起争议申请退款。'],
      part: ['等待卖家答复', d => `卖家须在 ${d} 前答复。`], partOver: ['卖家答复逾期', '可发起争议申请退款。'], partNo: ['卖家驳回了部分退款申请', '可以与卖家协商，或在确认期限内发起争议申请退款。'],
      settleSent: ['卖家已发出和解', (d, p) => `请在 Eravon 中核对退给买家的比例为 ${p}%，点「同意和解」，退款即到账。有效期至 ${d}。`], settle: ['等待卖家发出和解', (d, p) => `卖家须在 ${d} 前发出。收到后，在 Eravon 中核对退给买家的比例为 ${p}%，点「同意和解」，退款即到账。`], settleFull: ['等待卖家退款', d => `卖家须在 ${d} 前全额退款。`], settleOver: ['卖家发出和解逾期', '可发起争议申请退款。'],
    },
    s: {
      asked: ['买家申请退货', d => `请在 ${d} 前，在 Eravon 的订单消息中把退货地址发给买家，再点「已发送地址」。`], askedOver: ['提供退货地址已逾期', '买家可以发起争议。请尽快提供。'],
      given: ['等待买家寄出', d => `买家须在 ${d} 前寄出。`], late: ['退货申请已关闭', (d, p, L) => `买家超过 ${L.send}未寄出。`],
      sent: ['买家已寄出退货', (d, p, L) => `收到后点「已收到退货」，并在 ${L.check}内退款。`], sentPlat: ['买家已寄回原平台的商家', (d, p, L) => `原平台确认收货后点「已收到退货」，并在 ${L.check}内退款。`],
      got: ['请退款给买家', d => `须在 ${d} 前完成。`], gotOver: ['退款已逾期', '买家可以发起争议。请尽快退款。'], declined: ['已驳回退货申请', ''],
      part: ['买家申请部分退款', d => `商品不寄回。请在 ${d} 前答复。`], partOver: ['答复已逾期', '买家可以发起争议。请尽快答复。'], partNo: ['已驳回部分退款申请', ''], bid: ['等待买家答复', ''],
      settleSent: ['和解已发出，等待买家同意', d => `买家同意后结案。有效期至 ${d}。`], settle: ['请发出和解', d => `须在 ${d} 前完成。`], settleOver: ['发出和解已逾期', '买家可以发起争议。请尽快发出。'],
      objected: ['已对退货提出异议', '请保留开箱照片等证据。买家可以发起争议，由判官裁决。'],
    },
    platWish: '买家希望直接寄回原平台的商家。', whyNot: '驳回理由', track: '退货运单号', cancel: '撤回申请', cancelled: '已撤回申请', sentGo: '填写运单号', sentEdit: '修改运单号', linkL: '物流查询链接', opt: '选填', eNum: '请填写运单号，只含字母与数字。', eLink: '链接格式不正确。',
    decline: '驳回', declineT: '驳回退货申请', declineL: '驳回理由，买家可见', eDecline: '请填写驳回理由。', given: '已发送地址', givenT: '已发送退货地址', givenS: L => `请先在 Eravon 的订单消息中发送退货地址，再点「已发送地址」。买家从此刻起有 ${L.send}寄出。`, whose: '退货寄往', mine: '我的地址', plats: '原平台的商家',
    object: '提出异议', objectT: '对退货提出异议', objectL: '问题所在，买家可见', eObject: '请写明问题。', whyObj: '卖家的异议', got: '已收到退货', gotS: L => `请核对商品。从此刻起，须在 ${L.check}内退款；与寄出的不符的，请提出异议。`, saved: '已保存', late409: '对方刚刚操作过，页面已更新。',
    full: v => `在 Eravon 中打开该订单，点「发起退款」。判官的待命费 ${v} USDC 从你的押金中支付，其余押金退回。`, fullD: '在 Eravon 中打开该订单，点「达成和解」，退给买家的比例填 100%。',
    how: { t: '退款方式', full: '全额退款', part: '只退一部分' }, partL: '退款金额', toBuyer: '退给买家', kept: '你保留', toYou: '退给你', theirs: '卖家保留', share: '占货款', ePart: '请填写低于货款的金额。', eAmt: '退款金额须在货款以内。', eNone: '请选择或填写退款金额。', offer: '发给买家确认',
    partHow: '商品不寄回。卖家同意后在 Eravon 发出和解，你在 Eravon 中同意，退款即到账。', partAsked: '已提交部分退款申请',
    steps: [() => '发给买家确认。', p => `买家同意后，你在 Eravon 中点「达成和解」，退给买家的比例填 ${p}%。`, () => '买家在 Eravon 中点「同意和解」后结案。'],
    stepS: (p, v) => `在 Eravon 中打开该订单，点「达成和解」，退给买家的比例填 ${p}%。买家同意后结案。判官的待命费 ${v} USDC 从你的押金中支付，其余押金退回。`,
    bid: [x => `卖家提出退还 ${x} USDC`, (p, k) => `占货款的 ${p}%，其余 ${k} USDC 归卖家。你同意后，由卖家在 Eravon 发出和解。`],
    agree: '同意', counter: '提出其他金额', change: '修改金额', declinePT: '驳回部分退款申请',
    suit: { t: '进入争议后的退货', by: '以圣山契约行会约法为准。', now: ['争议中', '由判官依双方证据裁决。'], ev: '双方须在争议提出后 20 天内交齐证据。', evBy: d => `双方须在 ${d} 前交齐证据。`, soon: '证据交齐后，一般 10 天内判决；特殊情况可以延后，最长为争议提出后 90 天。', l: ['提出争议即为要求退货退款，不用另行申请。', '卖家须在 3 天内，经 Eravon 的案内消息提供退货地址，或写明不同意退货的理由。', '买家得到地址后，须在 7 天内寄出并提交运单。', '商品送达后，卖家须在 3 天内核对。核对无误，或逾期没有提出异议的，判给条款约定的退款。', '卖家不同意、逾期不答复或拒收的，由判官依证据裁决；判退款的，不再以寄回为条件。', '寄回途中的风险由买家承担，是否送达由买家证明。寄回运费由双方按条款自行结清。'], no: '没有收到商品等不需要寄回的争议，不适用以上步骤。', till: d => `需要寄回的，卖家须在 ${d} 前提供地址或说明理由。` },
    nd: n => `${n} 天`, unset: '尚未设置退货条例。', brief: { days: d => `签收后 ${d} 天内无理由退货`, bad: '与描述不符可退' },
    rules: '退货条例', r: {
      flow: ['退货流程', L => `买家在确认期限内申请。卖家 ${L.give}内提供退货地址，买家收到地址后 ${L.send}内寄出，卖家收到退货后 ${L.check}内核对并退款。退回途中丢失或损坏的，由买家承担。`],
      fault: ['商品与描述不符', w => `寄回后全额退款，寄回运费由${w}承担。`],
      days: ['无理由退货', (d, w) => `签收后 ${d} 天内，寄回运费由${w}承担。`], daysFull: '退还全部货款。', daysPlat: '退款为原平台实际退回的金额，代购加价与已付运费不退。',
      plat: ['寄回原平台', '可以把商品直接寄给原平台的商家，代购收到原平台的退款后退款。'], keep: ['免寄回', k => `价格低于 ${k} USDC 的商品。`], words: '其他条款' },
    who: { buyer: '买家', seller: '卖家' },
  } }, 'returns');
  const FAULTS = ['wrong', 'broken', 'differs', 'missing', 'quality', 'fake'], MINDS = ['unwanted', 'size'];
  /* 三个期限的天数写成词；进了争议的，一律照约法的 3、7、3 天 */
  const COV = { give: 3, send: 7, check: 3, proof: 20 }, lim = x => ({ give: T.nd(x.give), send: T.nd(x.send), check: T.nd(x.check) });
  const NONE = { give: 0, send: 0, check: 0, days: 0, freight: 'buyer', fault: 'seller', keep: null, platform: false, full: false, words: '' };
  const fail = (err, m) => { err.textContent = m; err.classList.add('on'); };
  const said = e => e.code === 'E_RATE' ? S.rate : e.code === 'E_FORM' || e.code === 'E_NOT_FOUND' ? T.late409 : S.netErr;
  const row = (k, v) => el('div', {}, el('dt', {}, k), el('dd', {}, v));

  /* 退货条例：每家店与每位代购的页面、店铺设置里同一份。没有承诺的不写 */
  function rulesView(t, agent) {
    const v = Object.assign({}, NONE, t || {}), R = T.r, w = x => T.who[x], gap = A.EN ? ' ' : '';
    if (!v.give) return el('p', { class: 'hint' }, T.unset);
    return el('dl', { class: 'retrules' }, row(R.flow[0], R.flow[1](lim(v))), row(R.fault[0], R.fault[1](w(v.fault))),
      v.days > 0 ? row(R.days[0], R.days[1](v.days, w(v.freight)) + (agent ? gap + (v.full ? R.daysFull : R.daysPlat) : '')) : null,
      agent && v.platform ? row(...R.plat) : null, v.keep ? row(R.keep[0], R.keep[1](A.num(v.keep))) : null, v.words ? row(R.words, v.words) : null);
  }

  const cents = v => A.num(String(Math.round(v * 100) / 100)), pctOf = bps => String(bps / 100), premium = o => A.num(String(Math.round(Number(o.price) * (((A.STATE && A.STATE.deposit) || {}).premiumBps || 0)) / 1e4));
  const steps = (l, ...a) => el('ol', { class: 'rtsteps' }, l.map(f => el('li', {}, f(...a))));
  /* 金额与比例的一览：退给谁多少、另一方留多少、占货款几成（要填进 Eravon 的，带复制键） */
  function sumOf(price, bps, mine, copy) {
    const p = pctOf(bps), back = Math.round(price * bps / 100) / 100;
    return el('dl', { class: 'rtsum' }, row(mine ? T.toYou : T.toBuyer, el('b', {}, cents(back) + ' USDC')), row(mine ? T.theirs : T.kept, el('b', {}, cents(price - back) + ' USDC')),
      row(T.share, el('span', {}, el('b', {}, p + '%'), copy ? el('button', { type: 'button', class: 'mini', title: S.copyV, 'aria-label': S.copyV, html: A.ICON.copy, onclick: e => A.copyText(p, e.currentTarget) }) : null)));
  }
  /* 选退多少：条款里的退款档位，或自己填金额。keep 里记着填过的（页面自己重画时不丢）；full 为真时可以退到全额 */
  function picker(o, keep, full, mine, changed) {
    const price = Number(o.price), top = full ? 10000 : 9999, id = 'rt-part-' + o.order + (mine ? '-b' : '');
    const inp = el('input', { class: 'inp', id, inputmode: 'decimal', autocomplete: 'off', value: keep.v || '' }), chips = el('div', { class: 'claimpick' }), out = el('div', { class: 'rtout', role: 'status' });
    const paint = () => {
      chips.replaceChildren(...(keep.tiers || []).filter(b => b <= top).map(b => el('button', { type: 'button', class: 'chip' + (b === keep.bps ? ' on' : ''), 'aria-pressed': b === keep.bps, onclick: () => { keep.bps = b; inp.value = keep.v = cents(price * b / 1e4).replace(/,/g, ''); paint(); changed(); } }, S.refundPct(b / 100))));
      out.replaceChildren(...(keep.v && !keep.bps ? [el('p', { class: 'warnp' }, full ? T.eAmt : T.ePart)] : keep.bps ? [sumOf(price, keep.bps, mine)] : []));
    };
    inp.addEventListener('input', () => { const v = inp.value.trim(), ok = /^\d{1,9}(\.\d{1,2})?$/.test(v) && +v > 0 && (full ? +v <= price : +v < price); keep.v = v; keep.bps = ok ? Math.min(top, Math.max(1, Math.round(+v / price * 1e4))) : 0; paint(); changed(); });
    if (!keep.tiers) A.gd.ladderOf(o).then(l => { keep.tiers = [...new Set(l.map(x => x.buyerBps).filter(b => b > 0))].sort((a, z) => a - z); paint(); }).catch(() => { keep.tiers = [3000, 5000]; paint(); });
    paint(); changed();
    return el('div', { class: 'rtpart' }, el('label', { for: id }, T.partL), chips, el('div', { class: 'unit' }, inp, el('em', {}, 'USDC')), out);
  }

  /* 第一级：退货退款，或部分退款（商品不寄回）。争议收在最下面一行，dispute 打开第二级。back 为假：数字商品，或确认期限已过，只有部分退款 */
  async function openAsk(o, b, now, back, done, dispute) {
    /* 进度还没读到就点了的：现在读一次，再断定这个地址归不归他 */
    if (!b) try { b = (await api('GET', '/buying')).orders.find(x => x.chain === o.chain && x.order === o.order) || null; } catch (e) { return toast(said(e)); }
    const by = o.confirmBy || (b && b.confirmBy), left = by ? Math.floor((Date.parse(by) - now) / 1000) : null, title = back ? T.ask : T.askPart, foot = o.status !== 'disputed' && (left == null || left > 0) ? stuck(() => { sh.close(); dispute(); }) : null; let sh;
    if (!b || b.role !== 'buyer') { sh = sheetOf(title, el('div', { class: 'claimdoc' }, el('section', {}, el('p', {}, T.prove), el('a', { class: 'btn', href: 'me.html#security' }, T.proveGo)), foot)); return; }
    const p = b.promise || {}, why = el('select', { class: 'sel', id: 'rt-why' }, el('option', { value: '' }, T.pick), FAULTS.concat(MINDS, 'other').map(k => el('option', { value: k }, T.why[k])));
    const note = el('textarea', { class: 'ta sm', id: 'rt-note', maxlength: 300, placeholder: T.notePh }), plat = el('input', { type: 'checkbox', id: 'rt-plat' }), mind = el('p', { class: 'hint', hidden: true }, T.mind), err = el('div', { class: 'err' }), keep = {};
    let part = !back; const clear = () => err.classList.remove('on'), minds = () => { mind.hidden = part || !MINDS.includes(why.value) || p.days > 0; };
    why.addEventListener('change', () => { minds(); clear(); });
    const go = el('button', { type: 'button', class: 'btn primary', id: 'rt-go', onclick: async () => {
      if (part && !keep.bps) return fail(err, keep.v ? T.eAmt : T.eNone); if (!why.value) return fail(err, T.eWhy); if (why.value === 'other' && !note.value.trim()) return fail(err, T.eNote);
      go.disabled = true;
      try { await api('POST', '/returns', Object.assign({ chain: o.chain, order: o.order, reason: why.value, note: note.value.trim() }, part ? { bps: keep.bps } : { platform: plat.checked })); sh.close(); toast(part ? T.partAsked : T.asked); done(); } catch (e) { go.disabled = false; fail(err, said(e)); }
    } }, T.submit);
    const amount = el('div', { class: 'rtask' }, el('p', { class: 'hint' }, T.partHow), picker(o, keep, !back, true, clear)), box = p.platform ? el('label', { class: 'netck' }, plat, T.toPlat) : null;
    const show = () => { amount.hidden = !part; if (box) box.hidden = part; minds(); clear(); }; show();
    const way = back ? el('div', { class: 'waypick', role: 'radiogroup', 'aria-label': title }, ['back', 'part'].map(k => el('label', { class: 'netck' }, el('input', { type: 'radio', name: 'rt-way', value: k, checked: k === 'back', onchange: () => { part = k === 'part'; show(); } }), T.way[k]))) : null;
    sh = sheetOf(title, el('div', { class: 'claimdoc' }, way, el('div', { class: 'form' }, left > 0 ? el('p', { class: 'hint' }, T.clock(A.leftDur(left))) : null, amount, el('label', { for: 'rt-why' }, T.whyL), why, mind, el('label', { for: 'rt-note' }, T.noteL), note, box, err), foot), go);
  }
  /* 第二级的入口：一行小字 */
  const stuck = go => el('p', { class: 'hint stuck' }, S.fd.stuck, ' ', el('button', { type: 'button', class: 'linkbtn', 'data-dispute': '', onclick: go }, S.fd.k));
  /* 进入争议后的退货：约法的步骤与期限。买卖双方看到的是同一份 */
  const suitRules = open => el('details', { class: 'suit', open }, el('summary', {}, T.suit.t), el('ol', { class: 'rtsteps' }, T.suit.l.map(x => el('li', {}, x))), el('p', { class: 'hint' }, T.suit.no), el('p', { class: 'hint' }, el('a', { href: A.GUILD_SITE + 'covenant.html', target: '_blank', rel: 'noopener' }, T.suit.by)));
  /* 交证据的期限与多久判：有争议起始时间的写到哪一刻，还没发起的写天数 */
  const suitProof = at => el('p', { class: 'suitproof' }, at ? T.suit.evBy(A.fmtTime(new Date(at + COV.proof * 864e5).toISOString())) : T.suit.ev, document.documentElement.lang.startsWith('zh') ? '' : ' ', T.suit.soon);
  /* 每张单的步骤只建一次，列表重画时放回同一份：展开着的不会自己收起 */
  const suits = new Map(), suitOf = o => { if (!suits.has(o.order)) suits.set(o.order, suitRules(false)); return suits.get(o.order); };
  /* 争议中的订单，买卖双方的卡上各一块。没有退货记录的，写明第一步该谁做、什么时候到期；没有东西可寄回的（数字商品、运费单），只写证据与裁决的时间 */
  function suitBox(o, b) {
    if (o.status !== 'disputed' || !b) return null;
    const r = b.return, began = b.disputedAt && Date.parse(b.disputedAt), goods = b.kind !== 'digital' && b.kind !== 'freight';
    return el('section', { class: 'rtbox', 'data-suit': '' }, el('h4', {}, icon('shield', 15), T.suit.now[0]), el('p', {}, T.suit.now[1]), suitProof(began), goods && began && !(r && !['ended', 'late', 'declined'].includes(r.phase)) ? el('p', {}, T.suit.till(A.fmtTime(new Date(began + COV.give * 864e5).toISOString()))) : null, goods ? suitOf(o) : null);
  }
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
  function openDecline(act, obj, part) {
    const ta = el('textarea', { class: 'ta sm', id: 'rt-no', maxlength: 300 }), err = el('div', { class: 'err' });
    const go = el('button', { type: 'button', class: 'btn primary', id: 'rt-go', onclick: async () => { if (!ta.value.trim()) return fail(err, obj ? T.eObject : T.eDecline); go.disabled = true; const m = await act({ do: obj ? 'object' : 'decline', note: ta.value.trim() }); if (m) { go.disabled = false; fail(err, m); } else sh.close(); } }, obj ? T.object : T.decline);
    const sh = sheetOf(obj ? T.objectT : part ? T.declinePT : T.declineT, el('div', { class: 'form' }, el('label', { for: 'rt-no' }, obj ? T.objectL : T.declineL), ta, err), go);
  }
  /* 已发送地址、已收到退货：各确认一次 */
  function openGiven(r, p, act, L) {
    const sel = p.platform ? el('select', { class: 'sel', id: 'rt-whose' }, el('option', { value: '' }, T.mine), el('option', { value: '1' }, T.plats)) : null, err = el('div', { class: 'err' }); if (sel) sel.value = r.platform ? '1' : '';
    const go = el('button', { type: 'button', class: 'btn primary', id: 'rt-go', onclick: async () => { go.disabled = true; const m = await act(Object.assign({ do: 'given' }, sel ? { platform: !!sel.value } : {})); if (m) { go.disabled = false; fail(err, m); } else sh.close(); } }, T.given);
    const sh = sheetOf(T.givenT, el('div', { class: 'form' }, el('p', {}, T.givenS(L)), sel ? [el('label', { for: 'rt-whose' }, T.whose), sel] : null, err), go);
  }
  function openGot(act, L) {
    const err = el('div', { class: 'err' }), go = el('button', { type: 'button', class: 'btn primary', id: 'rt-go', onclick: async () => { go.disabled = true; const m = await act({ do: 'got' }); if (m) { go.disabled = false; fail(err, m); } else sh.close(); } }, T.got);
    const sh = sheetOf(T.got, el('div', { class: 'form' }, el('p', {}, T.gotS(L)), err), go);
  }
  /* 卖家收到退货之后：全额直接退；只退一部分的，定好金额发给买家 */
  const parts = new Map();
  function refundHow(o, act) {
    const sued = o.status === 'disputed'; let keep = parts.get(o.order); if (!keep) parts.set(o.order, keep = { part: false });
    const full = el('p', {}, sued ? T.fullD : T.full(premium(o))), how = el('div', {});
    const send = el('button', { type: 'button', class: 'btn sm primary', 'data-rt': 'offer', onclick: async () => { send.disabled = true; const m = await act({ do: 'offer', bps: keep.bps }); if (m) { send.disabled = false; toast(m); } else parts.delete(o.order); } }, T.offer);
    const pick = picker(o, keep, false, false, () => { send.disabled = !keep.bps; how.replaceChildren(...(keep.bps ? [steps(T.steps, pctOf(keep.bps))] : [])); });
    const part = el('div', { class: 'rtask' }, pick, how, el('div', { class: 'acts' }, send)), show = () => { full.hidden = keep.part; part.hidden = !keep.part; }; show();
    return el('div', { class: 'rthow' }, el('div', { class: 'waypick', role: 'radiogroup', 'aria-label': T.how.t }, ['full', 'part'].map(k => el('label', { class: 'netck' }, el('input', { type: 'radio', name: 'rt-how-' + o.order, value: k, checked: (k === 'part') === keep.part, onchange: () => { keep.part = k === 'part'; show(); } }), T.how[k]))), full, part);
  }
  /* 卖家提出或修改金额 */
  function openCounter(o, act, title) {
    const keep = {}, err = el('div', { class: 'err' }), go = el('button', { type: 'button', class: 'btn primary', id: 'rt-go', onclick: async () => { if (!keep.bps) return fail(err, keep.v ? T.ePart : T.eNone); go.disabled = true; const m = await act({ do: 'offer', bps: keep.bps }); if (m) { go.disabled = false; fail(err, m); } else sh.close(); } }, T.offer);
    const sh = sheetOf(title, el('div', { class: 'form' }, picker(o, keep, false, false, () => err.classList.remove('on')), err), go);
  }

  /* 订单里的一块：退到哪一步、轮到谁、什么时候到期。seller 为真时是卖家那一面 */
  function panel(o, b, seller, done, sue, talk) {
    const r = b && b.return, paid_ = b && b.settlement;
    /* 没在本站申请退款、卖家直接在 Eravon 里发出的和解：一样写明轮到买家 */
    if (paid_ && o.status !== 'closed' && !(r && r.phase === 'settle')) {
      const [h, t] = (seller ? T.s : T.b).settleSent, price = Number(o.price);
      return el('section', { class: 'rtbox', 'data-return': 'sent' }, el('h4', {}, icon('box', 15), h), el('p', {}, t(A.fmtTime(paid_.until), pctOf(paid_.bps))), sumOf(price, paid_.bps, !seller, false));
    }
    if (!r || r.phase === 'ended' || o.status === 'closed') return null;
    const W = seller ? T.s : T.b, sued = o.status === 'disputed', price = Number(o.price), bps = r.offer ? r.offer.bps : 0, all = r.phase === 'settle' && bps === 10000, late = r.over && ['asked', 'got', 'settle'].includes(r.phase);
    /* 部分退款与退货共用同一套阶段，只有「待答复」与「驳回」两处的话不同；全额的部分退款就是一次退款 */
    const sentS = r.phase === 'settle' && !all ? r.settlement : null, at = sentS ? 'settleSent' : r.part && r.phase === 'asked' ? 'part' : r.part && r.phase === 'declined' ? 'partNo' : r.phase;
    let [head, text] = r.phase === 'bid' && !seller ? T.bid : W[r.phase === 'sent' && seller && r.platform ? 'sentPlat' : all && seller ? (late ? 'gotOver' : 'got') : late ? at + 'Over' : all ? 'settleFull' : at];
    if (typeof head === 'function') { const back = Math.round(price * bps / 100) / 100; head = head(cents(back)); text = text(pctOf(bps), cents(price - back)); }
    const L = lim(sued ? COV : Object.assign({}, COV, b.promise));
    /* 已经在争议里的，不再劝他发起争议 */
    if (late && sued) text = '';
    /* 确认期限快到而还没办完：争议这一步提到最前 */
    const secs = !seller && o.status === 'delivered' && o.confirmBy ? Math.floor((Date.parse(o.confirmBy) - Date.now()) / 1000) : null, short = secs != null && secs > 0 && secs <= 3 * 86400 && ['asked', 'given', 'sent', 'got', 'bid', 'settle'].includes(r.phase);
    const act = async body => { try { await api('PUT', '/returns/' + r.id, body); toast(body.do === 'cancel' ? T.cancelled : T.saved); done(); return null; } catch (e) { if (e.code === 'E_FORM' || e.code === 'E_NOT_FOUND') done(); return said(e); } };
    const btn = (t, f, main, id) => el('button', { type: 'button', class: 'btn sm' + (main ? ' primary' : ''), 'data-rt': id, onclick: f }, t), once = body => async e => { const k = e.currentTarget; k.disabled = true; const m = await act(body); if (m) { k.disabled = false; toast(m); } }, can = [];
    if (!seller) {
      if (r.phase === 'given') can.push(btn(T.sentGo, () => openSent(r, act), true, 'sent')); if (r.phase === 'sent') can.push(btn(T.sentEdit, () => openSent(r, act), false, 'sent'));
      if (r.phase === 'bid') can.push(btn(T.agree, once({ do: 'agree', bps }), true, 'agree'));
      const stop = late || r.phase === 'declined' || r.phase === 'objected';
      if ((stop || short) && o.status === 'delivered' && sue && !(secs != null && secs <= 0)) can.push(btn(T.sue, sue, r.phase !== 'bid', 'sue')); if ((stop || r.phase === 'bid') && talk) can.push(btn(S.fd.talk, talk, false, 'talk'));
      if (r.phase === 'asked' || r.phase === 'given' || (r.part && r.phase === 'bid')) can.push(btn(T.cancel, once({ do: 'cancel' }), false, 'cancel'));
    } else {
      if (r.phase === 'asked' && r.part) can.push(btn(T.agree, once({ do: 'agree', bps }), true, 'agree'), btn(T.counter, () => openCounter(o, act, T.counter), false, 'counter')); else if (r.phase === 'asked') can.push(btn(T.given, () => openGiven(r, b.promise || {}, act, L), true, 'given'));
      if (r.canDecline) can.push(btn(T.decline, () => openDecline(act, false, r.part), false, 'decline')); if (r.phase === 'bid') can.push(btn(T.change, () => openCounter(o, act, T.change), false, 'counter'));
      if (r.phase === 'sent') can.push(btn(T.got, () => openGot(act, L), true, 'got')); if (r.phase === 'sent' || r.phase === 'got') can.push(btn(T.object, () => openDecline(act, true), false, 'object'));
    }
    const words = [T.why[r.reason] || T.why.other, r.note].filter(Boolean).join(S.sep), body = typeof text === 'function' ? text(A.fmtTime(sentS ? sentS.until : r.due), pctOf(bps), L) : text;
    return el('section', { class: 'rtbox' + (late ? ' late' : ''), 'data-return': r.phase }, el('h4', {}, icon('box', 15), head), body ? el('p', {}, body) : null, !seller && late && !sued ? el('p', {}, T.sueWhy) : null, short ? el('p', { class: 'warnp' }, T.soon(A.leftDur(secs))) : null,
      el('dl', {}, row(T.whyL, words), r.why ? row(r.phase === 'objected' ? T.whyObj : T.whyNot, r.why) : null, r.number ? row(T.track, el('span', { class: 'mono' }, r.number, r.link ? [' ', el('a', { class: 'mini', href: r.link, target: '_blank', rel: 'noopener noreferrer nofollow', title: S.open, 'aria-label': S.open, html: A.ICON.ext })] : null)) : null),
      bps && !all && !(r.phase === 'bid' && !seller) ? sumOf(price, bps, !seller, seller && r.phase === 'settle') : null, seller && r.phase === 'settle' ? el('p', {}, all ? sued ? T.fullD : T.full(premium(o)) : sentS ? null : T.stepS(pctOf(bps), premium(o))) : null,
      r.platform && r.phase === 'asked' && seller ? el('p', {}, T.platWish) : null, seller && r.phase === 'got' ? refundHow(o, act) : null, can.length ? el('div', { class: 'acts' }, can) : null);
  }
  /* 能申请什么由服务器答（与它收不收同一条规矩）：back 退货退款，part 部分退款。登录了的照自己这张单的，正在走一次的不再给 */
  const asksOf = (o, b) => (b && b.asks) || o.asks || [];
  A.rt = { T, NONE, rulesView, openAsk, panel, asksOf, stuck, suitRules, suitProof, suitBox };
})();
