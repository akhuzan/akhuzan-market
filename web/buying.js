/* 圣山市场 · 代购的请求、进度与包裹：买家与代购两边共用的读数、部件，以及代购请求页与包裹页。
   在 base.js 之后、pages2.js 之前载入；别的页从 AM.bu 里取部件。 */
(function () {
  'use strict';
  const A = window.AM;
  const { $, $$, el, icon, ICON, S, LANG, EN, PAGE, ZONE, ROOT, num, short, toast, store, sheetOf, emptyState, avatarOf, fmtDate, fmtTime, copyText, isIOS, api, L } = A;
  const G = S.ag;
  const T = A.words({ en: {
    channel: { post: 'Post and EMS', express: 'International express', line: 'Dedicated line' },
    fee: (p, m) => `${p}% markup${m ? `, minimum ¥${m}` : ''}`, feeMin: m => `¥${m} an order`,
    reply: { '1h': 'Usually replies within 1 hour', '6h': 'Usually replies within 6 hours', '1d': 'Usually replies within a day', slow: 'Usually takes over a day' }, replyK: 'Reply time',
    paused: 'Not taking requests', pausedHint: 'This agent is not taking requests for now.', replyShort: { '1h': 'Replies in 1 h', '6h': 'Replies in 6 h', '1d': 'Replies in a day', slow: 'Replies slowly' },
    ratesK: 'Freight rates', rate: r => `first ${kg(r.first)} ${r.firstPrice} USDC, then ${r.stepPrice} USDC per ${kg(r.step)}`, vol: v => `volumetric ÷ ${num(String(v))}`, days: ([a, b]) => a === b ? `${a} days` : `${a}–${b} days`,
    banSee: 'View list', banT: c => `Restricted items · ${c}`, banAll: 'All destinations', banNote: 'Written by the agent. The destination’s customs rules prevail.', bansK: 'Restricted items', banNone: 'Not stated',
    item: 'Items', spec: 'Variant', specPh: 'Black 256GB', qty: 'Quantity', price: 'Price (¥, optional)', shot: 'Add screenshots', shotMax: 'Each item takes up to 3 screenshots.', shotBad: 'This picture cannot be read. Please choose another.', shotAlt: 'Screenshot', shotNote: 'Only you and the agents you send to can see screenshots.',
    priceNote: 'Prices are used for the estimate on this page only and are not sent.', weight: 'Estimated weight (kg, optional)', weightNote: 'Used to estimate freight only; not sent.',
    eQty: 'The quantity is invalid. Please enter 1 to 999.', ePrice: 'The price is invalid. Please enter yuan with at most two decimals.', eWeight: 'The weight is invalid. Please enter kilograms.',
    sum: v => `Items total about ¥${v}`, estGoods: 'Items and markup', estMiss: n => `No price given for ${n} item${n > 1 ? 's' : ''}`, estFreight: 'Freight', estTotal: 'Total to your door', estNote: 'Estimated at the current exchange rate; the agent’s quote prevails. You pay the import taxes on delivery unless the quote says they are included.', sortDay: 'Default', sortLow: 'Lowest total', noLink: 'No link', what: 'What to buy', whatPh: 'Black 40 L backpack with a laptop pocket', addDesc: 'Add something without a link', eWhat: 'Not described yet. Please write what to buy or add a picture.', eWhere: 'No destination chosen. Please choose your country.', oneOrder: 'Any quantity of one item is one order; the quantity goes in its note.', weightRef: 'For reference: T-shirt 0.3, phone 0.5, sneakers 1.2, small appliance 3.', descHint: 'The agent looks for it and sends you a quote with the source link.', estHint: 'Fill in unit prices and the weight to see the total to your door.', findSrc: 'The buyer has no link. Paste the link of the item you found.', about: v => `about ¥${v}`, aboutU: v => `about ${v} USDC`, noRate: 'Not listed', over: 'Above this agent’s cap',
    declined: 'The agent turned this request down', declineBtn: 'Turn down', declineT: 'Turn this request down', declinePh: 'Reason (optional)', declineGo: 'Turn down', declineWhy: ['Not available', 'Not within what I take', 'Cannot be sent to the destination'], declinedTag: 'Turned down', declinedOk: 'Turned down',
    weighed: w => `Weighed in at ${w}`, quotedN: n => n > 1 ? `Quoted · ${n}` : 'Quoted', toQuote: 'To be quoted', andMore: n => ` and ${n - 1} more`,
    step: { packed: 'Packed', quoted: 'Freight quoted', paid: 'Freight paid', ordered: 'Ordered', shipped: 'Shipped', stored: 'Stored', checked: 'Checked', sent: 'Sent', customs: 'Customs', received: 'Delivered', lost: 'Lost', bought: 'Paid', opened: 'Case open', handed: 'Delivered', done: 'Confirmed', ended: 'Paid out' }, bySeller: 'Shipping is reported by the seller', proveHint: 'Verify this buyer address to see the waybill number.', proveGo: 'Verify', noStep: 'Waiting for the agent to order', byAgent: 'Progress is reported by the agent',
    follow: 'Track parcel', upd: 'Update progress', updT: 'Update progress', stepL: 'Step', linkL: 'Tracking link (optional)', numL: 'Tracking number (optional)', wL: 'Weight (kg)', noteL: 'Note (optional)', back: 'Take back this step', eLink: 'The link is invalid. Please paste one that starts with http or https.', eNum: 'The number is invalid. Please use letters and digits.', eW: 'The weight is invalid. Please enter kilograms with at most three decimals.', eSave: 'Not saved. Please try again later.',
    photos: 'Please send inspection photos in the order’s case messages in Eravon.', claim: 'Once delivered, please submit delivery in Eravon.', lostS: 'Please refund the orders in this parcel in full in Eravon.', lostB: 'Please ask the seller to refund in full in Eravon. If the delivery time runs out first, the money comes back in full.', saved: 'Progress updated', backOk: 'Step taken back',
    parcelNo: 'No.', orders: 'Orders', parcels: 'Parcels', myT: 'My parcels', sT: 'Parcels', needLogin: 'Sign in to see the progress of your buying orders.',
    ready: 'In the warehouse', readyHintB: 'Tick what should go together and ask the agent to send it.', free: n => `${n} days of free storage left`, freeEnd: 'Free storage has ended', freeLate: 'Goods whose freight stays unpaid after free storage count as delivered.', pickSum: (n, w) => `${n} selected · ${kg(w)}`, ask: n => n > 1 ? 'Pack and send' : 'Send', askS: n => n > 1 ? 'Pack and quote freight' : 'Quote freight', pickNone: 'Nothing selected', asked: 'Request sent', how: ['Sending together', [['Buy', 'Each item is an order of its own; the agent buys it and brings it to the warehouse.'], ['Pack', 'Tick what goes together and ask for it to be sent.'], ['Pay the freight', 'The agent weighs the parcel and quotes the freight at the agreed rate.'], ['Receive', 'After delivery, confirm each order in Eravon; only then are goods and freight released.']]], none: 'No parcels yet', noneSubB: 'Goods bought for sending abroad appear here once they reach the agent’s warehouse.', noneSubS: 'Goods orders appear here once they reach your warehouse.',
    way: 'Being bought', wayS: 'To be stored', inParcel: 'Parcels', pst: { quote: 'Waiting for the freight quote', pay: 'Freight to be paid', send: 'Waiting to be sent' }, pstS: { quote: 'Freight to be quoted', pay: 'Waiting for the buyer to pay', send: 'To be sent' }, toPay: 'View freight quote', quoteF: 'Quote freight', cancel: 'Undo packing', cancelled: 'Packing undone', count: n => `${n} order${n === 1 ? '' : 's'}`, done: 'Closed', dest: c => `To ${c}`, deliverBy: 'Deliver by',
    goPack: 'Pack and send',
    seeOrder: 'View order', release: 'Released', releaseV: 'after delivery abroad', rateK: 'Freight rate', untilK: 'Rate valid until', storeK: 'Free storage', storeV: n => `${n} days from arrival in the warehouse`, packK: 'Parcel', agreedK: 'By the agreed rate', agreedOk: 'as agreed', agreedOver: d => `${d} USDC above`, agreedOff: 'the rate has expired', freightPaid: 'The freight is paid separately after packing, at the rate above.',
    ethHint: 'Network fees are paid in ETH.', ethHow: 'How to get some', ethT: 'ETH for network fees', eth: ['Keep a little ETH on the network you pay on, at the same address as your USDC. Current fees are listed on the Fees page.', 'From an exchange: withdraw ETH on the same network to the address shown under Receive in Eravon.', 'With USDC only: use Swap in the Eravon wallet to change some USDC into ETH. On Ethereum and Base, turn on Gas-free when you have no ETH.'], ethFees: 'View fees',
    taking: 'Taking requests', feeL: 'Markup', feePct: 'Share of the listed price', feeMinL: 'Minimum markup per order (optional)', yuan: 'CNY', ruleOpt: 'More on the markup (optional)', eFee: 'The markup is invalid. Please enter 0 to 100 percent.', eMin: 'The least amount is invalid. Please enter yuan with at most two decimals.', eFeeNone: 'No markup given. Please fill in the share or the description.',
    ratesT: 'Freight rates', ratesHint: 'Shown at once, no review. Freight quotes are filled in from here.', addRate: 'Add a rate', rateGap: n => `${n} ${n === 1 ? 'destination has' : 'destinations have'} no rate yet. Buyers there see no freight price and no total to their door.`, rateFill: 'Fill in', daysHint: 'Buyers see the days in transit only when you fill them in.', noDays: 'No days given', editRate: 'Freight rate', toL: 'Destinations', chL: 'Channel', firstL: 'First weight (kg)', firstPL: 'First weight price', stepL2: 'Each further (kg)', stepPL: 'Each further price', volL: 'Volumetric divisor (optional)', volPh: '6000', daysL: 'Days in transit (optional)', daysTo: 'to', eTo: 'No destination chosen. Please choose at least 1.', eRate: 'The rate is incomplete. Please enter weights in kilograms and prices in USDC with at most two decimals.', eVol: 'The volumetric divisor is invalid. Please enter 1000 to 20000.', eDays: 'The days are invalid. Please enter 1 to 120, the smaller first.', eTwice: 'A destination already has a rate for this channel. Please edit that one.', noRates: 'No freight rates yet',
    bansT: 'Restricted items', bansHint: 'Check with your forwarder before filling this in. Buyers open it from your card and from the quote.', addBan: 'Add a note', editBan: 'Restricted items', destL: 'Destination', textL: 'Items that cannot be sent', textPh: 'Batteries, liquids, powders, meat products, copies of brands', eText: 'The note is empty. Please list the restricted items.', eBan2: 'This destination already has a note. Please edit that one.', noBans: 'Nothing listed yet', del: 'Delete', needDecl: 'Submit the declaration first, then fill in freight rates and restricted items.',
    covers: 'This quote covers', quoted: 'Quoted', next: n => `Quote the next item (${n} left)`, ePick: 'Nothing chosen. Please choose at least 1 item.', byFee: (a, b, c) => `By your markup: ${a} + ${b} = ¥${c}`,
    qRate: 'Freight rate', qRateHint: 'The freight order is priced at this rate.', qUntil: 'Rate valid until', qStore: 'Free storage', eUntil: 'The date is invalid. Please choose a day after free storage ends.', eStore: 'Free storage is invalid. Please enter 7 to 365 days.', fromTable: 'From your rates', custom: 'Enter by hand',
    pWeight: 'Actual weight (kg)', pBox: 'Box size (cm, optional)', pBoxPh: ['Length', 'Width', 'Height'], pCharge: (w, p) => `Chargeable weight ${w} · freight by the agreed rate ${p} USDC`, ePw: 'The weight is invalid. Please enter kilograms.', eBox: 'The box size is invalid. Please fill in length, width and height.', eOver: p => `The price is above the agreed rate. Please enter no more than ${p} USDC.`, quotingF: 'Quoting the freight of a parcel', endF: 'Leave', freightName: (c, w) => `International freight · to ${c} · ${w}`, inside: 'In this parcel',
  }, zh: {
    channel: { post: '邮政小包与 EMS', express: '国际快递', line: '专线与集运' },
    fee: (p, m) => `标价的 ${p}%${m ? `，最低加价 ${m} 元` : ''}`, feeMin: m => `每单加价 ${m} 元`,
    reply: { '1h': '通常 1 小时内回复', '6h': '通常 6 小时内回复', '1d': '通常 1 天内回复', slow: '通常超过 1 天回复' }, replyK: '回复时间',
    paused: '暂停接单', pausedHint: '该代购暂停接单。', replyShort: { '1h': '1 小时内回复', '6h': '6 小时内回复', '1d': '1 天内回复', slow: '回复较慢' },
    ratesK: '运费表', rate: r => `首重 ${kg(r.first)} ${r.firstPrice} USDC，续重每 ${kg(r.step)} ${r.stepPrice} USDC`, vol: v => `体积重 ÷ ${v}`, days: ([a, b]) => a === b ? `${a} 天` : `${a} 至 ${b} 天`,
    banSee: '查看清单', banT: c => `禁寄物品 · ${c}`, banAll: '全部目的地', banNote: '由代购填写，以目的国海关规定为准。', bansK: '禁寄物品', banNone: '未填写',
    item: '商品', spec: '规格', specPh: '黑色 256GB', qty: '数量', price: '单价（元，选填）', shot: '添加截图', shotMax: '每件商品至多 3 张截图。', shotBad: '无法读取该图片。请换一张图片。', shotAlt: '截图', shotNote: '截图仅你与收到请求的代购可见。',
    priceNote: '单价仅用于本页估算，不会发送。', weight: '预计重量（千克，选填）', weightNote: '仅用于估算运费，不会发送。',
    eQty: '数量无效。请填 1 至 999 的整数。', ePrice: '单价无效。请填写以元计、至多两位小数的金额。', eWeight: '重量无效。请填写千克数。',
    sum: v => `商品合计约 ${v} 元`, estGoods: '商品与加价', estMiss: n => `另有 ${n} 件未填单价`, estFreight: '国际运费', estTotal: '到手总价', estNote: '按当前汇率估算，以代购报价为准。进口税费由你在收货时支付，报价注明含税的除外。', sortDay: '默认', sortLow: '到手价最低', noLink: '无链接', what: '要买什么', whatPh: '黑色双肩包，40 升，能放电脑', addDesc: '添加没有链接的商品', eWhat: '尚未说明要买什么。请写几个字或添加图片。', eWhere: '尚未选择收货地。请选择国家或地区。', oneOrder: '同一件商品不论买几个，都合成一张单，数量写在备注里。', weightRef: '参考：T 恤 0.3，手机 0.5，运动鞋 1.2，小家电 3。', descHint: '代购找到商品后，会附上来源链接报价。', estHint: '填写单价与重量后，显示到手总价。', findSrc: '买家没有链接。请粘贴你找到的商品链接。', about: v => `约 ${v} 元`, aboutU: v => `约 ${v} USDC`, noRate: '未列', over: '超出该代购每单上限',
    declined: '代购未接这次请求', declineBtn: '不接', declineT: '不接这次请求', declinePh: '原因（选填）', declineGo: '不接', declineWhy: ['暂时买不到', '不在接单范围', '无法寄往目的地'], declinedTag: '未接', declinedOk: '已告知买家',
    weighed: w => `入库重量 ${w}`, quotedN: n => n > 1 ? `已报价 ${n} 张` : '已报价', toQuote: '待报价', andMore: n => ` 等 ${n} 件`,
    step: { packed: '已合箱', quoted: '已报运费', paid: '已付运费', ordered: '已下单', shipped: '已发货', stored: '已入库', checked: '已验货', sent: '已寄出', customs: '清关中', received: '已签收', lost: '已丢失', bought: '已付款', opened: '已开案', handed: '已交付', done: '已确认', ended: '到期放款' }, bySeller: '发货与签收由卖家填写', proveHint: '验证这个买家地址后可查看运单号。', proveGo: '去验证', noStep: '等待代购下单', byAgent: '进度由代购填写',
    follow: '查物流', upd: '更新进度', updT: '更新进度', stepL: '进度', linkL: '物流查询链接（选填）', numL: '运单号（选填）', wL: '重量（千克）', noteL: '备注（选填）', back: '撤回这一步', eLink: '链接无效。请粘贴以 http 或 https 开头的链接。', eNum: '运单号无效。请填写字母与数字。', eW: '重量无效。请填写以千克计、至多三位小数的数值。', eSave: '保存失败。请稍后重试。',
    photos: '验货照片请在 Eravon 的案内消息中发送。', claim: '签收后，请在 Eravon 中提交交付。', lostS: '请在 Eravon 中对该包裹内的订单全额退款。', lostB: '请卖家在 Eravon 中全额退款。过了交付期限仍未交付的，货款全额退回。', saved: '已更新', backOk: '已撤回',
    parcelNo: '包裹号', orders: '订单', parcels: '包裹', myT: '我的包裹', sT: '包裹', needLogin: '登录后查看代购订单的进度。',
    ready: '已入库', readyHintB: '勾选要一起寄的商品，申请合箱寄出。', free: n => `免费仓储剩 ${n} 天`, freeEnd: '免费仓储已到期', freeLate: '运费单逾免费仓储期未付款的，按入库视为交付。', pickSum: (n, w) => `已选 ${n} 件 · ${kg(w)}`, ask: n => n > 1 ? '申请合箱寄出' : '申请寄出', askS: n => n > 1 ? '合箱并开运费单' : '开运费单', pickNone: '尚未选择', asked: '已发送申请', how: ['合箱寄出流程', [['采购入库', '每件商品一张单，代购买下后送入仓库。'], ['申请合箱', '勾选要一起寄的商品，申请寄出。'], ['付运费', '代购称重，按约定运价开运费单。'], ['签收放款', '收到后在 Eravon 中逐单确认，货款与运费此时才放给代购。']]], none: '暂无包裹', noneSubB: '寄往海外的代购商品到达代购仓库后，显示在此处。', noneSubS: '寄往海外的货款单入库后，显示在此处。',
    way: '采购中', wayS: '待入库', inParcel: '包裹', pst: { quote: '等待代购报运费', pay: '待付运费', send: '等待寄出' }, pstS: { quote: '待开运费单', pay: '等待买家付运费', send: '待寄出' }, toPay: '查看运费单', quoteF: '开运费单', cancel: '取消合箱', cancelled: '已取消', count: n => `${n} 单`, done: '已结案', dest: c => `寄往${c}`, deliverBy: '交付截止',
    goPack: '去合箱',
    seeOrder: '查看订单', release: '放款', releaseV: '海外签收后', rateK: '运价', untilK: '运价有效至', storeK: '免费仓储', storeV: n => `自入库起 ${n} 天`, packK: '合箱', agreedK: '按约定运价', agreedOk: '与约定一致', agreedOver: d => `高出 ${d} USDC`, agreedOff: '约定运价已过期', freightPaid: '国际运费在合箱称重后按上述运价另付。',
    ethHint: '链上手续费以 ETH 支付。', ethHow: '如何准备', ethT: '准备 ETH 手续费', eth: ['在付款的网络上留少量 ETH，与 USDC 放在同一地址。当前手续费见「费用」页。', '从交易所提取：网络选择与 USDC 相同的一种，地址填写 Eravon 中「收款」显示的地址。', '只有 USDC：在 Eravon 钱包的「兑换」中把少量 USDC 换成 ETH。在以太坊主网与 Base 上没有 ETH 时，可打开「免 Gas」。'], ethFees: '查看费用',
    taking: '接单中', feeL: '加价', feePct: '标价的百分比', feeMinL: '每单最低加价（选填）', yuan: '元', ruleOpt: '加价补充说明（选填）', eFee: '加价比例无效。请填写 0 至 100 的数值。', eMin: '最低加价无效。请填写以元计、至多两位小数的金额。', eFeeNone: '尚未填写加价。请填写百分比或补充说明。',
    ratesT: '运费表', ratesHint: '保存后立即显示，无需审核。开运费单时自动带出。', addRate: '添加运价', rateGap: n => `还有 ${n} 个寄送地没填运价，那里的买家看不到运费与到手总价。`, rateFill: '去填写', daysHint: '填了时效，买家才看得到天数。', noDays: '未填时效', editRate: '运价', toL: '目的地', chL: '渠道', firstL: '首重（千克）', firstPL: '首重价格', stepL2: '续重每（千克）', stepPL: '续重价格', volL: '体积重除数（选填）', volPh: '6000', daysL: '时效（天，选填）', daysTo: '至', eTo: '尚未选择目的地。请至少选择 1 个。', eRate: '运价不完整。请以千克填写重量，以 USDC 填写价格，价格至多两位小数。', eVol: '体积重除数无效。请填写 1000 至 20000。', eDays: '时效无效。请填写 1 至 120 天，由小到大。', eTwice: '有目的地在该渠道已有运价。请直接编辑那一条。', noRates: '暂无运价',
    bansT: '禁寄物品', bansHint: '请与转运公司核对后填写。买家在代购卡片与报价卡上查看。', addBan: '添加说明', editBan: '禁寄物品', destL: '目的地', textL: '不能寄的物品', textPh: '电池、液体、粉末、肉制品、仿牌', eText: '内容为空。请列出不能寄的物品。', eBan2: '该目的地已有说明。请直接编辑那一条。', noBans: '暂无说明', del: '删除', needDecl: '请先提交代购声明，再填写运费表与禁寄物品。',
    covers: '本报价包含', quoted: '已报价', next: n => `继续报下一件（剩 ${n} 件）`, ePick: '尚未选择商品。请至少选择 1 件。', byFee: (a, b, c) => `按你的加价：${a} + ${b} = ${c} 元`,
    qRate: '运价', qRateHint: '合箱后按此运价开运费单。', qUntil: '运价有效至', qStore: '免费仓储', eUntil: '日期无效。请选择免费仓储期满之后的日期。', eStore: '免费仓储天数无效。请填写 7 至 365。', fromTable: '取自运费表', custom: '手动填写',
    pWeight: '实际重量（千克）', pBox: '箱子尺寸（厘米，选填）', pBoxPh: ['长', '宽', '高'], pCharge: (w, p) => `计费重量 ${w} · 按约定运价 ${p} USDC`, ePw: '重量无效。请填写千克数。', eBox: '箱子尺寸无效。请填写长、宽、高。', eOver: p => `价格高于约定运价。请填写不超过 ${p} USDC 的价格。`, quotingF: '正在为一个包裹开运费单', endF: '离开', freightName: (c, w) => `国际运费 · 寄往${c} · ${w}`, inside: '箱内商品',
  } }, 'buying');
  const kg = g => `${(g / 1000).toLocaleString('en', { maximumFractionDigits: 3 })} kg`;
  const yuan = c => num((c / 100).toFixed(2).replace(/\.00$/, ''));
  const cents = v => Math.round(Number(v) * 100);
  const usdc = c => (c / 100).toFixed(2).replace(/\.?0+$/, '');
  const MONEY = /^(0|[1-9]\d{0,8})(\.\d{1,2})?$/;

  /* ---------- 代购的几样数字 ---------- */
  const feeText = f => !f ? '' : f.bps ? T.fee(String(f.bps / 100), f.min) : f.min ? T.feeMin(f.min) : T.fee('0');
  /* 加价一行：数字在前，补充说明在后 */
  const markup = ag => [feeText(ag.fee), L(ag, 'rule')].filter(Boolean).join(S.sep) || '—';
  /* 按加价算一单：标价合计（分）加上加价（分） */
  const feeOf = (f, total) => !f ? null : Math.max(Math.round(total * f.bps / 10000), f.min ? cents(f.min) : 0);
  const ratesFor = (ag, cc) => ((ag && ag.rates) || []).filter(r => r.to.includes(cc));
  const cost = (r, g) => cents(r.firstPrice) + Math.ceil(Math.max(0, g - r.first) / r.step) * cents(r.stepPrice);
  const rateLine = r => [T.channel[r.channel], T.rate(r), r.volume ? T.vol(r.volume) : null].filter(Boolean).join(S.sep);
  const bansFor = (ag, cc) => ((ag && ag.banned) || []).filter(b => !b.to.length || b.to.includes(cc)).sort((a, b) => b.to.length - a.to.length);
  /* 这位代购写明的禁寄清单：一枚「查看清单」，说的是目的地的规矩，与这一单本身无关 */
  function banLink(ag, cc) {
    const list = cc && cc !== 'CN' ? bansFor(ag, cc) : [];
    if (!list.length) return null;
    return el('button', { type: 'button', class: 'linkbtn banlink', onclick: e => { e.preventDefault(); e.stopPropagation(); sheetOf(T.banT(A.ccName(cc)), el('div', { class: 'bans' }, list.map(b => el('div', { class: 'ban' }, el('b', {}, b.to.length ? A.ccName(cc) : T.banAll), el('p', {}, b.text))), el('p', { class: 'hint' }, T.banNote))); } }, T.banSee);
  }
  /* 名单里还没选收货地：各地的清单一起看 */
  function banAll(ag) {
    const list = (ag && ag.banned) || []; if (!list.length) return null;
    return el('button', { type: 'button', class: 'linkbtn banlink', onclick: e => { e.preventDefault(); e.stopPropagation(); sheetOf(T.bansK, el('div', { class: 'bans' }, list.map(b => el('div', { class: 'ban' }, el('b', {}, b.to.length ? A.pl.coverText(b.to) : T.banAll), el('p', {}, b.text))), el('p', { class: 'hint' }, T.banNote))); } }, T.banSee);
  }
  /* 运费表与禁寄物品：代购页与代购弹层里的两节 */
  function serviceView(ag) {
    if (!ag.ship) return null;
    const rates = ag.rates || [], bans = ag.banned || [];
    return [
      rates.length ? el('section', { class: 'svc' }, el('h3', {}, T.ratesK), el('div', { class: 'svct' }, rates.map(r => el('div', { class: 'svcr' }, el('b', {}, A.pl.coverText(r.to)), el('span', {}, rateLine(r.rate)), r.days ? el('small', {}, T.days(r.days)) : null)))) : null,
      bans.length ? el('section', { class: 'svc' }, el('h3', {}, T.bansK), el('div', { class: 'svct' }, bans.map(b => el('div', { class: 'svcr' }, el('b', {}, b.to.length ? A.pl.coverText(b.to) : T.banAll), el('span', { class: 'pre' }, b.text)))), el('p', { class: 'hint' }, T.banNote)) : null];
  }

  /* ---------- 付款手续费的提示：一句话，点开说怎么准备 ETH ---------- */
  const ethNote = () => el('p', { class: 'hint ethnote' }, T.ethHint, ' ', el('button', { type: 'button', class: 'linkbtn', onclick: () => sheetOf(T.ethT, el('ol', { class: 'plain' }, T.eth.map(t => el('li', {}, t))), el('a', { class: 'btn', href: 'fees.html' }, T.ethFees)) }, T.ethHow));

  /* ---------- 截图：只有会话双方读得到，要带登录令牌取，取到的放进内存 ---------- */
  const shotUrls = new Map();
  function shotUrl(id) {
    if (!shotUrls.has(id)) shotUrls.set(id, fetch(ROOT + 'api/shots/' + id, { headers: A.session.token ? { Authorization: 'Bearer ' + A.session.token } : {}, cache: 'no-store' }).then(r => { if (!r.ok) throw new Error(r.status); return r.blob(); }).then(b => URL.createObjectURL(b)));
    return shotUrls.get(id);
  }
  const look = src => sheetOf(T.shotAlt, el('img', { class: 'bigshot', src, alt: T.shotAlt }));
  function shotThumb(id) {
    const im = el('img', { alt: T.shotAlt }), b = el('button', { type: 'button', class: 'bshot', 'aria-label': T.shotAlt, disabled: true }, im);
    shotUrl(id).then(u => { im.src = u; b.disabled = false; b.onclick = () => look(u); }, () => { shotUrls.delete(id); b.classList.add('gone'); });
    return b;
  }

  /* ---------- 请求里的各件商品：会话里的请求卡与报价页共用 ---------- */
  const reqLinks = r => (r && (r.links || (r.link ? [{ url: r.link, platform: r.platform }] : []))) || [];
  const itemWords = l => [l.spec, l.qty ? `× ${l.qty}` : null].filter(Boolean).join(' ');
  const itemTitle = l => itemWords(l) || (l.platform ? A.platName(l.platform) : T.noLink);
  const reqItems = r => reqLinks(r).map(l => el('div', { class: 'ritem' },
    l.url ? el('div', { class: 'rl' }, el('span', { class: 'plattag' }, A.platName(l.platform)), el('a', { class: 'mono', href: l.url, target: '_blank', rel: 'noopener noreferrer nofollow' }, l.url)) : el('div', { class: 'rl' }, el('span', { class: 'plattag' }, T.noLink)),
    itemWords(l) ? el('p', {}, itemWords(l)) : null, (l.shots || []).length ? el('div', { class: 'bshots' }, l.shots.map(shotThumb)) : null));

  /* ---------- 代购请求页：每件商品一格（链接、规格、数量、单价、截图），收货地，选代购 ---------- */
  async function pageRequest() {
    const box = $('#request');
    try { await A.loadCatalog(); } catch (e) { return box.replaceChildren(emptyState(S.loadErr)); }
    await A.loadAgents();
    /* 请求在这个标签页里记着；截图只在内存里，发送时才上传 */
    let req = A.pastedReq();
    /* 从 Telegram 机器人来的：链接与收货地写在 # 后面，只有这个浏览器看得到 */
    const given = new URLSearchParams(location.hash.slice(1)), gLink = given.get('link') && A.findLink(given.get('link')), gTo = given.get('to');
    if (gLink || gTo) history.replaceState(null, '', location.pathname);
    if (gTo && A.pl.served(gTo)) { A.pl.place.set(gTo); if (req) req.country = gTo; }
    if (gLink && !JSON.stringify(req || {}).includes(JSON.stringify(gLink))) { const p = A.platformOfUrl(gLink); req = Object.assign({}, req, { links: ((req && (req.links || (req.link ? [{ link: req.link, platform: req.platform }] : []))) || []).slice(0, 9).concat({ link: gLink, platform: p ? p.id : 'other' }) }); delete req.link; }
    if (req && req.link && !req.links) req = { links: [{ link: req.link, platform: req.platform }], country: req.country, to: req.to };
    const pics = new Map();
    let n = 0;
    const tag = l => { if (!l.k) l.k = 'k' + (++n) + Math.random().toString(36).slice(2, 6); return l; };
    if (req && req.links) req.links.forEach(tag);
    const keep = r => { req = r; r ? A.draft.set('req', r) : A.draft.del('req'); };
    const save = () => keep(req);
    const picked = new Set(req && req.to ? [req.to] : []);
    const city = el('input', { class: 'inp', id: 'rq-city', maxlength: 40, placeholder: G.cityPh, value: (req && req.city) || '', oninput: e => { req.city = e.target.value; save(); } });
    const note = el('textarea', { class: 'ta sm', id: 'rq-note', maxlength: 500, placeholder: G.notePh, oninput: e => { req.note = e.target.value; save(); } }); note.value = (req && req.note) || '';
    /* 隐私选项：默认照账号的设置，改过的照改过的 */
    const pv = () => { if (req && !req.private) req.private = { goods: A.pv.byDefault(), ruling: A.pv.byDefault(), own: false }; return req.private; };
    let opts = null;
    /* 收货地：这次请求里写的，其次是上次选的 */
    let to = (req && req.country) || A.pl.place.get() || '';
    const dest = A.pl.placeBtn({ id: 'rq-dest', value: () => to, home: true, onpick: c => { to = c; A.pl.place.set(c); if (req) { req.country = c; save(); } if (req && req.links && req.links.length) { paintDest(); refresh(); } } });
    const weight = el('input', { class: 'inp', id: 'rq-weight', inputmode: 'decimal', placeholder: '1.5', value: (req && req.weight) || '', oninput: e => { req.weight = e.target.value.trim(); save(); drawPick(); } });
    const weightF = el('div', { class: 'field2' }, el('label', { for: 'rq-weight' }, T.weight), weight, el('p', { class: 'hint' }, T.weightRef + (EN ? ' ' : '') + T.weightNote));
    const destHint = el('p', { class: 'hint desthint' }, G.destHint);
    const abroad = () => !!to && to !== 'CN';
    const paintDest = () => { weightF.hidden = destHint.hidden = !abroad(); city.placeholder = abroad() ? '' : G.cityPh; };
    const err = el('div', { class: 'err' }), sumEl = el('p', { class: 'reqsum', id: 'rq-sum' }), pickHost = el('div', { class: 'pick' }), sendBtn = el('button', { type: 'button', class: 'btn primary lg' });
    const fail_ = m => { err.textContent = m; err.classList.add('on'); };
    box.addEventListener('input', () => err.classList.remove('on'));
    const plats = () => [...new Set(req.links.map(l => l.platform).filter(Boolean))];
    /* 估价：每件都填了单价才有合计；没填全的不估。一件商品不论几个都是一张单，所以加价与最低加价都按这一件的小计算一次 */
    const lineOf = l => l.price && MONEY.test(l.price) && +(l.qty || 1) >= 1 ? cents(l.price) * Math.floor(+(l.qty || 1)) : null;
    const goodsTotal = () => { let t = 0; for (const l of req.links) { const x = lineOf(l); if (x == null) return null; t += x; } return t; };
    const grams = () => { const v = Number(req.weight); return abroad() && req.weight && v > 0 && v < 1000 ? Math.round(v * 1000) : null; };
    function estimate(ag) {
      const lines = req.links.map(lineOf), t = goodsTotal(), g = grams(), rows = [], cny = A.pl.cnyUsd;
      const known = lines.filter(x => x != null), miss = lines.length - known.length, goods = known.length && ag.fee ? known.reduce((a, x) => a + x + feeOf(ag.fee, x), 0) : null, goodsU = goods != null && cny ? Math.round(goods * cny) : null;
      /* 寄往海外的买家按美元算账：读得到汇率时两行都写 USDC */
      if (goods != null) rows.push([T.estGoods, abroad() && goodsU != null ? T.aboutU(usdc(goodsU)) : T.about(yuan(goods)), miss ? T.estMiss(miss) : null]);
      let ship = abroad() ? null : 0;
      if (g) { const best = ratesFor(ag, to).map(r => cost(r.rate, g)).sort((a, b) => a - b)[0]; ship = best == null ? null : best; rows.push([T.estFreight, best == null ? T.noRate : T.aboutU(usdc(best))]); }
      const sum = !miss && goodsU != null && ship != null ? goodsU + ship : null; /* 还有没填单价的，不合计：合出来的数会被当成全部 */
      return { rows, sum, total: sum == null ? null : [T.estTotal, T.aboutU(usdc(sum))], over: ag.cap && lines.some(x => x != null && x > ag.cap * 100) };
    }
    let low = false;
    let list = null, seq = 0;
    async function refresh() { const mine = ++seq, l = await A.rankedAgents(plats(), to || null); if (mine !== seq) return; const hid = l.hidden || 0; list = l.filter(a => !a.paused); list.hidden = hid; drawPick(); }
    function drawPick() {
      if (!req || !req.links) return;
      const c = to, names = plats().map(A.platName).join(S.sep), t = goodsTotal();
      sumEl.textContent = t == null ? '' : T.sum(yuan(t)); sumEl.hidden = t == null;
      if (!list) return; // 名单还没到
      for (const a of [...picked]) if (!list.some(x => x.account === a)) picked.delete(a);
      sendBtn.textContent = G.send(picked.size);
      const nobody = abroad() && !A.pl.serving().get(c); sendBtn.hidden = nobody;
      const ests = new Map(list.map(a => [a.account, estimate(a)])), can = [...ests.values()].some(e => e.sum != null);
      const shown = low && can ? list.slice().sort((a, b) => (ests.get(a.account).sum ?? 1e15) - (ests.get(b.account).sum ?? 1e15)) : list;
      const toggle = a => { err.classList.remove('on'); if (picked.has(a)) picked.delete(a); else if (picked.size >= 5) return fail_(G.pickMax); else picked.add(a); drawPick(); };
      pickHost.replaceChildren(...[can ? el('div', { class: 'sortline' }, A.segOf([['day', T.sortDay], ['low', T.sortLow]], low ? 'low' : 'day', k => { low = k === 'low'; drawPick(); })) : abroad() && list.length ? el('p', { class: 'hint' }, T.estHint) : null, A.rulesNote(list.hidden || 0, true)].filter(Boolean), ...[].concat(nobody ? A.pl.wantBox(c) : list.length ? shown.map(ag => {
        /* 卡片里还有「查看清单」一枚键，所以整张卡用 role=button，键盘的回车与空格同点击 */
        return A.agentCard(ag, { tag: 'div', on: picked.has(ag.account), est: ests.get(ag.account), to: c, ban: banLink(ag, c), attrs: { role: 'button', tabindex: 0, 'aria-pressed': picked.has(ag.account), onkeydown: e => { if (e.target === e.currentTarget && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); toggle(ag.account); } } }, onclick: () => toggle(ag.account) });
      }) : el('div', { class: 'empty-s' }, !c ? G.none : c === 'CN' ? G.noneFor(names || G.anyPlat) : G.noneForDest(names || G.anyPlat, A.ccName(c))), can ? el('p', { class: 'hint' }, T.estNote) : null).filter(Boolean));
    }
    async function addPics(l, files) {
      const have = pics.get(l.k) || [];
      for (const f of files) {
        if (!f.type.startsWith('image/')) continue;
        if (have.length >= 3) { toast(T.shotMax); break; }
        try { have.push(await shrink(f)); } catch (e) { toast(T.shotBad); }
      }
      pics.set(l.k, have); const paint = shotsOf.get(l.k); paint ? paint() : draw();
    }
    const shotsOf = new Map();
    sendBtn.onclick = () => {
      err.classList.remove('on');
      if (!to) { fail_(T.eWhere); return dest.open(); }
      for (const l of req.links) {
        if (!l.link && !(l.spec || '').trim() && !(pics.get(l.k) || []).length) return fail_(T.eWhat);
        if (l.qty !== undefined && l.qty !== '' && !/^[1-9]\d{0,2}$/.test(String(l.qty))) return fail_(T.eQty);
        if (l.price && !MONEY.test(l.price)) return fail_(T.ePrice);
      }
      if (abroad() && req.weight && !grams()) return fail_(T.eWeight);
      if (!picked.size) { fail_(G.ePick); return pickHost.scrollIntoView({ behavior: 'smooth', block: 'center' }); }
      A.needLogin(async () => {
        /* 刚登录、账号设了默认勾选：替买家勾上，让他看过再发 */
        await A.syncRecords(); const v = pv();
        if (!v.own && A.pv.byDefault() && !(v.goods && v.ruling)) { v.goods = v.ruling = true; save(); if (opts) { opts.remake(); opts.el.scrollIntoView({ behavior: 'smooth', block: 'center' }); } return fail_(A.pv.T.turned); }
        sendBtn.disabled = true;
        try {
          const links = [];
          for (const l of req.links) {
            const shots = [];
            for (const p of pics.get(l.k) || []) { if (!p.id) p.id = (await api('POST', '/shots', p.u8, 'image/jpeg')).id; shots.push(p.id); }
            links.push(Object.assign(l.link ? { url: l.link } : {}, { spec: (l.spec || '').trim(), qty: l.qty ? +l.qty : 1, shots }));
          }
          const made = await api('POST', '/requests', { agents: [...picked], links, lang: LANG, country: to, city: city.value.trim(), note: note.value.trim(), private: { goods: v.goods, ruling: v.goods || v.ruling } });
          keep(null);
          location.href = 'messages.html#c=' + made[0].id;
        } catch (e) { sendBtn.disabled = false; fail_(e.code === 'E_RATE' ? S.rate : G.eSend); }
      });
    };
    function itemBox(l, k) {
      const file = el('input', { type: 'file', accept: 'image/*', multiple: true, hidden: true, onchange: e => { addPics(l, [...e.target.files]); e.target.value = ''; } });
      const f = (label, input, cls) => el('div', { class: 'f ' + (cls || '') }, el('label', { for: input.id }, label), input);
      return el('div', { class: 'reqitem', 'data-k': l.k, onpaste: e => { const im = [...((e.clipboardData || {}).files || [])].filter(x => x.type.startsWith('image/')); if (im.length) { e.preventDefault(); addPics(l, im); } } },
        el('div', { class: 'ih' }, l.link ? [el('span', { class: 'plattag' }, A.platName(l.platform)), el('a', { class: 'mono', href: l.link, target: '_blank', rel: 'noopener noreferrer nofollow' }, l.link)] : [el('span', { class: 'plattag' }, T.noLink), el('span', { class: 'ihint' }, T.descHint)],
          el('button', { type: 'button', class: 'linkbtn', onclick: () => { pics.delete(l.k); req.links = req.links.filter((_, x) => x !== k); save(); draw(); } }, req.links.length > 1 ? G.removeLink : G.change)),
        el('div', { class: 'if' },
          f(l.link ? T.spec : T.what, el('input', { class: 'inp', id: 'rq-spec-' + k, maxlength: 200, placeholder: l.link ? T.specPh : T.whatPh, value: l.spec || '', oninput: e => { l.spec = e.target.value; save(); } }), 'wide'),
          f(T.qty, el('input', { class: 'inp', id: 'rq-qty-' + k, inputmode: 'numeric', maxlength: 3, value: l.qty == null ? '1' : l.qty, oninput: e => { l.qty = e.target.value.trim(); save(); drawPick(); } })),
          f(T.price, el('input', { class: 'inp', id: 'rq-price-' + k, inputmode: 'decimal', placeholder: '1899', value: l.price || '', oninput: e => { l.price = e.target.value.trim().replace(/[,，\s]/g, ''); save(); drawPick(); } }))),
        drawn(l, () => { const shots = pics.get(l.k) || []; return [shots.map((p, x) => el('span', { class: 'shotw' }, el('button', { type: 'button', class: 'bshot', 'aria-label': T.shotAlt, onclick: () => look(p.url) }, el('img', { src: p.url, alt: T.shotAlt })), el('button', { type: 'button', class: 'rm', 'aria-label': S.remove, html: ICON.x, onclick: () => { shots.splice(x, 1); shotsOf.get(l.k)(); } }))),
          shots.length < 3 ? el('label', { class: 'linkbtn addshot' }, file, icon('plus', 13), T.shot) : null]; }));
    }
    function drawn(l, make) { const host = el('div', { class: 'bshots' }), paint = () => host.replaceChildren(...make().flat().filter(Boolean)); shotsOf.set(l.k, paint); paint(); return host; }
    const addItem = l => { keep(Object.assign({ country: to }, req, { links: ((req && req.links) || []).concat(tag(l)) })); draw(); };
    const describe = () => { addItem({ spec: '' }); const k = req.links.length - 1; const i = $('#rq-spec-' + k); if (i) i.focus(); };
    function draw() {
      const empty = !req || !req.links || !req.links.length;
      box.parentElement.classList.toggle('col', empty); // 还没说要买什么时整栏居中，选代购时两栏占满
      const where = el('div', { class: 'whereline' }, el('span', { class: 'wl' }, A.pl.T.where), dest); dest.paint();
      if (empty) {
        return box.replaceChildren(el('div', { class: 'pagehead' }, el('h1', {}, G.reqT)), where,
          el('div', { class: 'askwhat' }, A.pasteBox((link, plat) => addItem({ link, platform: plat })), el('button', { type: 'button', class: 'linkbtn nolink', id: 'rq-desc', onclick: describe }, icon('pic', 16), G.noLink)));
      }
      refresh(); paintDest();
      const v = pv(), host = el('div', {}), put = () => host.replaceChildren(A.pv.options(v, () => { v.own = true; save(); }).el);
      opts = { el: host, remake: put }; put();
      const add = req.links.length < 10 ? el('details', { class: 'more-opt addlink' }, el('summary', {}, G.addLink),
        A.pasteBox((link, plat) => addItem({ link, platform: plat }), false, G.addBtn), el('button', { type: 'button', class: 'linkbtn nolink', id: 'rq-desc', onclick: describe }, icon('pic', 16), T.addDesc)) : el('p', { class: 'hint' }, G.linkMax);
      box.replaceChildren(
        el('div', { class: 'pagehead' }, el('h1', {}, G.reqT)), where, destHint,
        el('div', { class: 'reqpage' },
          el('div', { class: 'form inline' },
            el('div', { class: 'lab' }, el('b', {}, T.item), sumEl), el('div', { class: 'links' }, req.links.map(itemBox)), el('p', { class: 'hint' }, [T.oneOrder, T.priceNote, T.shotNote].join(EN ? ' ' : '')), add,
            weightF,
            el('label', { for: 'rq-city' }, G.city), city, el('p', { class: 'digpay', id: 'rq-addr' }, icon('pin', 15), el('span', {}, G.addrAsk)), el('label', { for: 'rq-note' }, G.note), note,
            el('div', { class: 'lab' }, el('b', {}, A.pv.T.k)), host),
          el('div', {}, el('div', { class: 'sech first' }, el('h2', {}, G.pick), el('span', { class: 'faint' }, plats().map(A.platName).join(S.sep))), pickHost,
            el('div', { class: 'sendline' }, err, el('div', { class: 'acts' }, sendBtn)))));
      drawPick();
    }
    A.pl.rateP().then(() => { if (req && req.links && list) drawPick(); });
    /* 从「没有链接」进来的，直接开一格写要买什么 */
    if (location.hash === '#describe') { history.replaceState(null, '', location.pathname); if (!req || !req.links || !req.links.some(l => !l.link)) { describe(); return; } }
    draw();
  }
  /* 截图缩到至多 1600 像素，再以 JPEG 上传 */
  async function shrink(file) {
    const bmp = await createImageBitmap(file, { imageOrientation: 'from-image' });
    const k = Math.min(1, 1600 / Math.max(bmp.width, bmp.height)), cv = document.createElement('canvas');
    cv.width = Math.max(1, Math.round(bmp.width * k)); cv.height = Math.max(1, Math.round(bmp.height * k));
    const cx = cv.getContext('2d'); cx.fillStyle = '#fff'; cx.fillRect(0, 0, cv.width, cv.height); cx.drawImage(bmp, 0, 0, cv.width, cv.height);
    const blob = await new Promise(r => cv.toBlob(r, 'image/jpeg', 0.85));
    return { u8: new Uint8Array(await blob.arrayBuffer()), url: URL.createObjectURL(blob) };
  }

  /* ---------- 不接这次请求 ---------- */
  function openDecline(ref, done) {
    const inp = el('textarea', { class: 'ta sm', id: 'dc-note', maxlength: 200, placeholder: T.declinePh });
    const err = el('div', { class: 'err' });
    const go = el('button', { type: 'button', class: 'btn primary', onclick: async () => {
      go.disabled = true;
      try { await api('POST', `/requests/${ref}/decline`, { note: inp.value.trim() }); sh.close(); toast(T.declinedOk); done(); }
      catch (e) { go.disabled = false; err.textContent = e.code === 'E_RATE' ? S.rate : S.netErr; err.classList.add('on'); }
    } }, T.declineGo);
    const sh = sheetOf(T.declineT, el('div', { class: 'form' }, el('div', { class: 'chips multi' }, T.declineWhy.map(w => el('button', { type: 'button', class: 'chip', onclick: () => { inp.value = w; } }, w))), inp, err),
      go);
  }

  /* ---------- 进行中的代购订单：一个账号两边的都在一份答复里，页面看得见时每 4 秒跟一次 ---------- */
  const KIND = { own: ['shipped', 'received'], digital: [], home: ['ordered', 'shipped', 'received'], all: ['ordered', 'stored', 'checked', 'sent', 'customs', 'received'], goods: ['ordered', 'stored', 'checked', 'sent', 'customs', 'received'], freight: ['sent', 'customs', 'received'] };
  /* 自己能报的几步：货款单的后三步由运费单带 */
  const OWN = { own: KIND.own, home: KIND.home, all: KIND.all, goods: ['ordered', 'stored', 'checked'], freight: KIND.freight };
  /* 寄出过、还没签收的，可以报丢失：它占「已签收」的位置 */
  const canLose = have => (have.has('shipped') || have.has('sent')) && !have.has('received');
  function buying(onData) {
    let data = null;
    const role = ZONE === 'seller' ? 'seller' : 'buyer';
    const take = d => { data = { now: d.now, orders: d.orders.filter(o => o.role === role && !o.unopened), parcels: d.parcels.filter(p => p.role === role) }; onData(data); };
    const w = A.watch(() => A.session.token ? '/buying' : null, take, 4000, true);
    return { now: () => w.now(true), get data() { return data; }, stop: w.stop };
  }
  const prof = p => ({ address: p.address, nickname: p.nickname || short(p.address), avatar: p.avatar ? ROOT + p.avatar.replace(/^\//, '') : null });
  const keyOf = o => o.chain + ':' + o.order;
  /* 一个包裹的运费订单：按它写的包裹编号找，退款结案的不算 */
  const freightOf = (d, number) => d.orders.find(o => o.kind === 'freight' && o.ship.parcel === number && o.outcome !== 'refunded') || null;
  /* 一张单走过的各步：货款单装进包裹之后，接着看包裹的运费订单 */
  function stepsOf(o, d) {
    const f = o.kind === 'goods' && o.parcel ? freightOf(d, o.parcel) : null;
    return declared(o).concat(f ? declared(f) : []);
  }
  /* 代购没在本站填、但已在 Eravon 中声明交付的，至少走到这一步 */
  const AT_LEAST = { home: 'shipped', all: 'sent', goods: 'stored', freight: 'sent' };
  function declared(o) {
    const all = KIND[o.kind], want = AT_LEAST[o.kind], last = lastStep(o.steps);
    return !o.deliveredAt || !want || last && (last.step === 'lost' || all.indexOf(last.step) >= all.indexOf(want)) ? o.steps : o.steps.concat({ step: want, at: o.deliveredAt });
  }
  const lastStep = steps => steps.length ? steps[steps.length - 1] : null;
  /* 进度：一步一个图标，走过的连成实线，此刻这一步实心；图标下是名称与日期。下面一栏是最近一步的备注，右边是运单号与查物流 */
  const SIGN = { ordered: 'bag', shipped: 'truck', stored: 'depot', checked: 'inspect', packed: 'box', quoted: 'orders', paid: 'coin', sent: 'plane', customs: 'pass', received: 'homeok', lost: 'x', bought: 'coin', opened: 'shield', handed: 'chat', done: 'check', ended: 'check' };
  /* 走过的只画报过的：跳过没报的几步不画。结了案的，没走到的也不画 */
  function drawTrack(all, steps, idle, by, over) {
    const at = new Map(steps.map(s => [s.step, s])), last = lastStep(steps), lost = !!last && last.step === 'lost';
    if (lost) all = all.filter(s => s !== 'done').map(s => s === 'received' ? 'lost' : s);
    const far = last ? all.indexOf(last.step) : -1; all = all.filter((s, i) => at.has(s) || i > far && !over); if (over && all.length < 2) return null;
    const li = last ? all.indexOf(last.step) : -1, from = [...steps].reverse().find(s => s.link || s.number);
    const said = last ? [lost && !over ? (ZONE === 'seller' ? T.lostS : T.lostB) : null, last.weight ? T.weighed(kg(last.weight)) : null, last.note].filter(Boolean).join(S.sep) : '';
    return el('div', { class: 'btrack', role: 'group', 'aria-label': last ? T.step[last.step] : idle, title: by || T.byAgent },
      el('ol', {}, all.map((s, i) => el('li', { class: i < li ? 'on' : i === li ? 'on cur' + (lost ? ' bad' : '') : '' }, el('i', { 'aria-hidden': 'true', html: ICON[SIGN[s]] }), el('b', {}, T.step[s]), el('small', { title: at.has(s) && at.get(s).at ? fmtTime(at.get(s).at) : null }, at.has(s) && at.get(s).at ? fmtTime(at.get(s).at).slice(5, 10) : '')))),
      (!last && idle) || said || from ? el('div', { class: 'tnow' }, el('span', { class: 'said' }, last ? said || (last.at ? fmtTime(last.at) : '') : idle),
        from ? el('span', { class: 'ship' }, from.number ? el('button', { type: 'button', class: 'waybill mono', title: S.copy, 'aria-label': `${S.copy} ${from.number}`, onclick: () => copyText(from.number).then(ok => ok && toast(S.copied)) }, from.number, icon('copy', 13)) : null,
          from.link ? el('a', { class: 'btn sm', href: from.link, target: '_blank', rel: 'noopener noreferrer nofollow' }, T.follow, icon('ext', 12)) : null) : null) : null);
  }
  /* 一个包裹走过的：合箱、报运费、付运费，再接运费订单的三步 */
  const PARCEL = ['packed', 'quoted', 'paid', 'sent', 'customs', 'received'];
  function parcelTrack(p, d, over) {
    const f = freightOf(d, p.number), q = p.quotes.length ? p.quotes[p.quotes.length - 1].postedAt : null;
    return drawTrack(PARCEL, [{ step: 'packed', at: p.at }, q ? { step: 'quoted', at: q } : null, f ? { step: 'paid', at: f.openedAt } : null].filter(Boolean).concat(f ? declared(f) : []), '', '', over || !!f && f.status === 'closed');
  }
  /* 货已经在路上或到了 */
  const onWay = steps => (steps || []).some(s => ['shipped', 'sent', 'customs', 'received', 'lost'].includes(s.step));
  function track(o, d) {
    const p = o.kind === 'freight' && d.parcels.find(x => x.number === o.ship.parcel);
    /* 已全额退款的运费单不借包裹后来的进度 */
    if (p && o.outcome !== 'refunded') return parcelTrack(p, d, o.status === 'closed');
    const l = p ? declared(o) : stepsOf(o, d); return o.status === 'closed' && !l.length ? null : drawTrack(KIND[o.kind], l, T.noStep, '', o.status === 'closed');
  }
  /* 自有商品的进度：付款、开案、交付与确认从链上读，发货与签收由卖家填。
     more 是登录后读到的整份（带运单号）；没有时只有各步的日期 */
  const shipsOwn = k => k === 'own';
  function ownTrack(o, digital, more) {
    const at = k => (o.events.find(e => e.k === k) || {}).at, open = at('opened'), steps = [], said = (more || o).steps || [];
    if (!o.pay) steps.push({ step: 'bought', at: at('paid') || null }); /* 还没付齐的，第一格不亮；链上读不出付款那一刻的，不写时间 */
    if (open) steps.push({ step: 'opened', at: open });
    if (digital) { if (at('delivered')) steps.push({ step: 'handed', at: at('delivered') }); }
    /* 卖家没在本站填发货、但已在 Eravon 中声明交付的，至少已经发货 */
    else { said.forEach(s => steps.push(s)); if (!said.length && at('delivered')) steps.push({ step: 'shipped', at: at('delivered') }); }
    /* 退款、裁决等结束的单，没有发货记录就不画进度：上面的状态已经写明结果 */
    if (o.status === 'closed' && o.outcome !== 'released' && !said.length) return null;
    /* 末格照怎么结的写：买家确认的是「已确认」，到期没人动、由卖家收款的是「到期放款」 */
    const last = o.status === 'closed' && !at('confirmed') ? 'ended' : 'done';
    if (o.status === 'closed' && o.outcome === 'released') steps.push({ step: last, at: at('confirmed') || at('closed') });
    return drawTrack(digital ? ['bought', 'opened', 'handed', last] : ['bought', 'opened', 'shipped', 'received', last], steps, '', T.bySeller, o.status === 'closed');
  }
  /* 代购更新一步：选进度，填物流链接、运单号、重量或备注。报过的一步再存一次是改它；撤回在左下角 */
  function openUpdate(o, d, done) {
    const own = OWN[o.kind], have = new Map(o.steps.map(s => [s.step, s])), lastI = o.steps.length ? own.indexOf(lastStep(o.steps).step) : -1;
    let step = have.has('lost') ? 'lost' : own[Math.min(lastI + 1, own.length - 1)];
    const offer = () => own.concat(have.has('lost') || canLose(have) ? 'lost' : []);
    const seg = el('div', { class: 'netcks steps1', role: 'radiogroup', 'aria-label': T.stepL }), body = el('div', { class: 'form' }), err = el('div', { class: 'err' });
    const inp = (id, a) => el('input', Object.assign({ class: 'inp', id, autocomplete: 'off', spellcheck: 'false' }, a));
    const link = inp('pg-link', { maxlength: 300, placeholder: 'https://' }), number = inp('pg-num', { maxlength: 40, class: 'inp mono' }), weight = inp('pg-w', { inputmode: 'decimal', placeholder: '0.8' }), note = inp('pg-note', { maxlength: 200 });
    const undo = el('button', { type: 'button', class: 'btn ghost atleft', id: 'pg-back', onclick: async () => {
      undo.disabled = true;
      try { await api('DELETE', '/progress', { chain: o.chain, order: o.order, step }); sh.close(); toast(T.backOk); done(); } catch (e) { undo.disabled = false; fail_(e.code === 'E_RATE' ? S.rate : T.eSave); }
    } }, T.back);
    const fail_ = m => { err.textContent = m; err.classList.add('on'); };
    function draw() {
      seg.replaceChildren(...offer().map(s => el('label', { class: 'netck' + (have.has(s) ? ' did' : '') }, el('input', { type: 'radio', name: 'pg-step', value: s, checked: s === step, onchange: () => { step = s; draw(); } }), T.step[s], have.has(s) ? icon('check', 13) : null)));
      const h = have.get(step) || {}, ships = step === 'shipped' || step === 'sent';
      link.value = h.link || ''; number.value = h.number || ''; note.value = h.note || ''; weight.value = h.weight ? String(h.weight / 1000) : '';
      undo.hidden = !have.has(step) || (step === 'stored' && !!o.parcel); err.classList.remove('on');
      body.replaceChildren(...[el('label', {}, T.stepL), seg,
        step === 'stored' ? [el('label', { for: 'pg-w' }, T.wL), weight] : null,
        ships ? [el('label', { for: 'pg-link' }, T.linkL), link, el('label', { for: 'pg-num' }, T.numL), number] : null,
        el('label', { for: 'pg-note' }, T.noteL), note,
        step === 'checked' ? el('p', { class: 'hint' }, T.photos) : step === 'received' ? el('p', { class: 'hint' }, T.claim) : step === 'lost' ? el('p', { class: 'hint' }, T.lostS) : null, err].flat().filter(Boolean));
    }
    const go = el('button', { type: 'button', class: 'btn primary', id: 'pg-save', onclick: async () => {
      err.classList.remove('on');
      const b = { chain: o.chain, order: o.order, step, note: note.value.trim() };
      if (step === 'shipped' || step === 'sent') {
        const raw = link.value.trim(), u = raw ? A.findLink(raw) : '';
        if (raw && !u) return fail_(T.eLink);
        if (!/^[\x20-\x7e]*$/.test(number.value.trim())) return fail_(T.eNum);
        b.link = u; b.number = number.value.trim();
      }
      if (step === 'stored') {
        const v = weight.value.trim();
        if ((v || o.kind === 'goods') && !(/^\d{1,4}(\.\d{1,3})?$/.test(v) && +v > 0)) return fail_(T.eW);
        if (v) b.weight = Math.round(+v * 1000);
      }
      go.disabled = true;
      try { await api('PUT', '/progress', b); sh.close(); toast(T.saved); done(); }
      catch (e) { go.disabled = false; fail_(e.code === 'E_RATE' ? S.rate : T.eSave); }
    } }, S.save);
    draw();
    const sh = sheetOf(T.updT, [el('b', { class: 'shsub' }, o.title), body], [undo, go]);
  }

  /* ---------- 包裹页：买家「我的包裹」与代购「包裹」 ---------- */
  const tabs = on => el('nav', { class: 'subnav static optabs' }, el('div', { class: 'in' }, (ZONE === 'seller' ? [['orders', 'seller-orders.html', T.orders], ['parcels', 'seller-parcels.html', T.parcels]] : [['orders', 'orders.html', T.orders], ['parcels', 'parcels.html', T.parcels]]).map(([k, href, t]) => el('a', { href, class: k === on ? 'on' : '' }, t))));
  /* 去报价：这一份跟着账号走，只有带着请求编号打开的上架页才读它 */
  const startQuote = q => { A.draft.set('quote', q); location.href = 'sell.html?quote=' + encodeURIComponent(q.ref); };
  /* 开运费单：带着包裹的编号、箱内各单的重量与约定运价去报价页 */
  function quoteFreight(p, d) {
    const inside = p.orders.map(x => d.orders.find(o => o.chain === x.chain && o.order === x.order)).filter(Boolean);
    const conv = d.orders.find(o => o.conversation === p.conversation);
    const q = { ref: conv && conv.ref, conv: p.conversation, country: p.country, links: [], parcel: { number: p.number, chain: inside.length ? inside[0].chain : null, orders: inside.map(o => ({ title: o.title, weight: (o.steps.find(s => s.step === 'stored') || {}).weight || 0, rate: o.ship.rate })) } };
    if (!q.ref) return toast(S.netErr);
    if (conv.request && conv.request.private) q.private = conv.request.private;
    startQuote(q);
  }
  async function pageParcels() {
    const box = $('#parcels'), sell = ZONE === 'seller', title = sell ? T.sT : T.myT;
    const head = () => el('div', { class: 'pagehead' }, el('h1', {}, title));
    try { await A.loadCatalog(); } catch (e) { return box.replaceChildren(emptyState(S.loadErr)); }
    if (!await A.me()) return box.replaceChildren(head(), tabs('parcels'), emptyState(T.needLogin, null, el('button', { type: 'button', class: 'btn primary', onclick: () => A.openLogin() }, S.login)));
    const body = el('div', { class: 'parcels', 'aria-live': 'polite' });
    /* 与「订单」页同一副版面：买家这边右侧同样有一栏流程，两页来回切换时左右都不动 */
    const [ht, hs] = T.how;
    box.replaceChildren(head(), tabs('parcels'), sell ? body : el('div', { class: 'opage' }, body, el('aside', { class: 'oside' }, el('div', { class: 'ocardinfo' }, el('h3', {}, ht), el('ol', {}, hs.map(([h, t], i) => el('li', {}, el('i', {}, String(i + 1)), el('div', {}, el('b', {}, h), el('span', {}, t)))))))));
    const picked = new Set();
    const b = buying(draw), again = () => b.now();
    const left = (o, d) => Math.ceil((Date.parse(o.storedUntil) - Date.parse(d.now)) / 864e5);
    const freeTag = (o, d) => { if (!o.storedUntil) return null; const n = left(o, d); return el('span', { class: 'tag ' + (n <= 0 ? 'warm' : n <= 5 ? 'warn' : '') }, n <= 0 ? T.freeEnd : T.free(n)); };
    const updBtn = (o, d, cls) => sell && o.status !== 'closed' ? el('button', { type: 'button', class: 'btn sm ' + (cls || ''), 'data-upd': o.order, onclick: () => openUpdate(o, d, again) }, T.upd) : null;
    const goods = o => el('div', { class: 'bgoods' }, el('b', {}, o.title), el('span', { class: 'faint' }, [`${num(o.price)} USDC`, (o.steps.find(s => s.step === 'stored') || {}).weight ? kg(o.steps.find(s => s.step === 'stored').weight) : null].filter(Boolean).join(S.sep)));
    /* 在库、还没装箱的货款单：按对方与目的地分组，勾选后一起寄 */
    function readyGroup(list, d) {
      const peer = list[0].peer, cc = list[0].ship.to;
      const foot = el('div', { class: 'bfoot' });
      const paint = () => {
        const sel = list.filter(o => picked.has(keyOf(o))), w = sel.reduce((a, o) => a + ((o.steps.find(s => s.step === 'stored') || {}).weight || 0), 0);
        const est = sel.length ? Math.max(...sel.map(o => cost(o.ship.rate, w))) : 0;
        const go = el('button', { type: 'button', class: 'btn primary sm', disabled: !sel.length, onclick: async () => {
          go.disabled = true;
          try {
            const made = await api('POST', '/parcels', { orders: sel.map(o => ({ chain: o.chain, order: o.order })) });
            sel.forEach(o => picked.delete(keyOf(o)));
            if (!sell) toast(T.asked);
            await b.now();
            if (sell) { const p = b.data.parcels.find(x => x.number === made.number); if (p) quoteFreight(p, b.data); }
          } catch (e) { go.disabled = false; toast(e.code === 'E_RATE' ? S.rate : S.netErr); }
        } }, sell ? T.askS(sel.length) : T.ask(sel.length));
        foot.replaceChildren(el('span', {}, sel.length ? T.pickSum(sel.length, w) + S.sep + T.estFreight + (EN ? ' ' : '') + T.aboutU(usdc(est)) : T.pickNone), go);
      };
      paint();
      return el('article', { class: 'bparcel' },
        el('header', {}, avatarOf(prof(peer)), el('b', {}, prof(peer).nickname), el('span', { class: 'pdest' }, T.dest(A.ccName(cc)))),
        el('div', { class: 'blist' }, list.map(o => el('label', { class: 'bitem' }, el('input', { type: 'checkbox', checked: picked.has(keyOf(o)), 'data-pick': o.order, onchange: e => { if (e.target.checked) picked.add(keyOf(o)); else picked.delete(keyOf(o)); paint(); } }), goods(o), el('span', { class: 'bright' }, freeTag(o, d), updBtn(o, d, 'ghost'))))),
        list.some(o => o.storedUntil && left(o, d) <= 5) ? el('p', { class: 'hint pad' }, T.freeLate) : null, foot);
    }
    function parcelCard(p, d) {
      const f = freightOf(d, p.number), live = p.quotes.some(q => q.onSale), st = f ? (f.steps.length ? null : 'send') : live ? 'pay' : 'quote';
      const inside = p.orders.map(x => d.orders.find(o => keyOf(o) === x.chain + ':' + x.order)).filter(Boolean);
      const cancel = !f && !live ? el('button', { type: 'button', class: 'btn sm ghost', onclick: async e => { e.currentTarget.disabled = true; try { await api('DELETE', '/parcels/' + p.number); toast(T.cancelled); } catch (x) { toast(S.netErr); } again(); } }, T.cancel) : null;
      const act = f ? updBtn(f, d, 'primary') : sell ? (live ? null : el('button', { type: 'button', class: 'btn primary sm', 'data-freight': p.number, onclick: () => quoteFreight(p, d) }, T.quoteF))
        : live ? el('a', { class: 'btn primary sm', href: 'messages.html#c=' + p.conversation }, T.toPay) : null;
      return el('article', { class: 'bparcel', 'data-parcel': p.number },
        el('header', {}, avatarOf(prof(p.peer)), el('b', {}, prof(p.peer).nickname), el('span', { class: 'pdest' }, T.dest(A.ccName(p.country)) + S.sep + T.count(p.orders.length)), el('button', { type: 'button', class: 'waybill mono', title: S.copy, 'aria-label': `${T.parcelNo} ${p.number}`, onclick: () => copyText(p.number).then(ok => ok && toast(S.copied)) }, `${T.parcelNo} ${p.number.slice(0, 6)}`, icon('copy', 13)), st ? el('span', { class: 'ost' + (st === 'pay' || (sell && st !== 'pay') ? ' st-delivered' : '') }, (sell ? T.pstS : T.pst)[st]) : null),
        el('div', { class: 'pad' }, parcelTrack(p, d)),
        el('div', { class: 'blist' }, inside.map(o => el('div', { class: 'bitem plain' }, goods(o), el('span', { class: 'bright' }, f ? null : freeTag(o, d))))),
        cancel || act ? el('div', { class: 'bfoot' }, cancel || el('span'), act) : null);
    }
    const wayCard = (o, d) => el('article', { class: 'bparcel' }, el('header', {}, avatarOf(prof(o.peer)), el('b', {}, prof(o.peer).nickname), el('span', { class: 'pdest' }, T.dest(A.ccName(o.ship.to)))),
      el('div', { class: 'blist' }, el('div', { class: 'bitem plain' }, goods(o), el('span', { class: 'bright' }, updBtn(o, d)))), el('div', { class: 'pad' }, track(o, d)));
    let drawn = '';
    function draw(d) {
      const same = JSON.stringify([d.orders, d.parcels]); if (same === drawn) return; drawn = same;
      const open = d.orders.filter(o => o.ship && o.status !== 'closed');
      const ready = open.filter(o => o.kind === 'goods' && !o.parcel && o.steps.some(s => s.step === 'stored'));
      const groups = new Map(); for (const o of ready) { const k = o.peer.address + o.ship.to; groups.set(k, [...(groups.get(k) || []), o]); }
      const way = open.filter(o => (o.kind === 'goods' && !o.parcel && !o.steps.some(s => s.step === 'stored')) || o.kind === 'all');
      /* 箱内各单都已结案的包裹收在最后 */
      const over = p => { const f = freightOf(d, p.number); return !!f && f.status === 'closed'; };
      const act = d.parcels.filter(p => !over(p)), past = d.parcels.filter(over);
      const sec = (t, hint, list, id) => list.length ? el('section', { class: 'sec', id }, el('h2', {}, t), hint ? el('p', { class: 'hint' }, hint) : null, list) : null;
      body.replaceChildren(...(groups.size || act.length || way.length || past.length ? [
        sec(T.ready, sell ? null : T.readyHintB, [...groups.values()].map(g => readyGroup(g, d)), 'p-ready'),
        sec(T.inParcel, null, act.map(p => parcelCard(p, d)), 'p-parcels'),
        sec(sell ? T.wayS : T.way, null, way.map(o => wayCard(o, d)), 'p-way'),
        past.length ? el('details', { class: 'sec past' }, el('summary', {}, `${T.done} ${past.length}`), past.map(p => parcelCard(p, d))) : null].filter(Boolean)
        : [emptyState(T.none, sell ? T.noneSubS : T.noneSubB, sell ? null : el('a', { class: 'btn primary', href: 'agents.html' }, G.find))]));
    }
    b.now();
  }

  /* ---------- 代购的服务数字：接单开关、运费表、禁寄物品。各自保存，立即生效 ---------- */
  function termsForm(acct, took) {
    const d = acct.agent;
    if (!d) return el('p', { class: 'hint' }, T.needDecl);
    const t = d.terms || {}, dests = d.ship ? d.ship.to : [];
    const put = async (body, sh, err) => {
      try { took(await api('PUT', '/me/agent/terms', body)); if (sh) sh.close(); toast(S.saved); return true; }
      catch (e) { const m = e.code === 'E_RATE' ? S.rate : S.netErr; if (err) { err.textContent = m; err.classList.add('on'); } else toast(m); return false; }
    };
    const picker = (sel, id, none) => A.pl.destField({ id, value: sel, only: [...new Set(dests.concat(sel))], title: T.toL, none });
    /* 声明了能寄到、运费表里却没有的地方：提醒一句，点开就把它们带进新的一行 */
    const priced = new Set((t.rates || []).flatMap(r => r.to)), gap = dests.filter(c => !priced.has(c));
    function editRate(i, preset) {
      const r = i == null ? { to: preset || (dests.length === 1 ? dests : []), rate: { channel: d.ship.channels[0] } } : t.rates[i], q = r.rate;
      const to = picker(r.to, 'rt-to'), ch = el('select', { class: 'sel', id: 'rt-ch' }, d.ship.channels.concat(d.ship.channels.includes(q.channel) ? [] : [q.channel]).map(k => el('option', { value: k }, T.channel[k]))); ch.value = q.channel;
      const f = (id, label, v, unit, ph) => { const x = el('input', { class: 'inp', id, inputmode: 'decimal', value: v == null ? '' : v, placeholder: ph || '' }); return [x, el('div', { class: 'f' }, el('label', { for: id }, label), unit ? el('div', { class: 'unit' }, x, el('em', {}, unit)) : x)]; };
      const [a, aF] = f('rt-first', T.firstL, q.first ? q.first / 1000 : null, null, '0.5'), [ap, apF] = f('rt-firstp', T.firstPL, q.firstPrice, 'USDC', '17'), [s, sF] = f('rt-step', T.stepL2, q.step ? q.step / 1000 : null, null, '0.5'), [sp, spF] = f('rt-stepp', T.stepPL, q.stepPrice, 'USDC', '6.5');
      const [v, vF] = f('rt-vol', T.volL, q.volume, null, T.volPh);
      const d1 = el('input', { class: 'inp', id: 'rt-d1', inputmode: 'numeric', value: r.days ? r.days[0] : '', 'aria-label': T.daysL }), d2 = el('input', { class: 'inp', id: 'rt-d2', inputmode: 'numeric', value: r.days ? r.days[1] : '', 'aria-label': T.daysL });
      const err = el('div', { class: 'err' }), fail_ = m => { err.textContent = m; err.classList.add('on'); };
      const go = el('button', { type: 'button', class: 'btn primary', id: 'rt-save', onclick: async () => {
        err.classList.remove('on');
        const cc = to.value, W = /^\d{1,3}(\.\d{1,3})?$/, g = x => Math.round(+x.value.trim() * 1000);
        if (!cc.length) return fail_(T.eTo);
        if (![a, s].every(x => W.test(x.value.trim()) && g(x) > 0) || ![ap, sp].every(x => MONEY.test(x.value.trim()))) return fail_(T.eRate);
        const vol = v.value.trim(); if (vol && !(/^\d{4,5}$/.test(vol) && +vol >= 1000 && +vol <= 20000)) return fail_(T.eVol);
        const n1 = d1.value.trim(), n2 = d2.value.trim() || n1; if ((n1 || n2) && !(/^\d{1,3}$/.test(n1) && /^\d{1,3}$/.test(n2) && +n1 >= 1 && +n2 >= +n1 && +n2 <= 120)) return fail_(T.eDays);
        const rest = (t.rates || []).filter((_, k) => k !== i);
        if (rest.some(x => x.rate.channel === ch.value && x.to.some(c => cc.includes(c)))) return fail_(T.eTwice);
        const row = { to: cc, rate: { channel: ch.value, first: g(a), firstPrice: ap.value.trim(), step: g(s), stepPrice: sp.value.trim(), volume: vol ? +vol : null }, days: n1 ? [+n1, +n2] : null };
        const rates = (t.rates || []).slice(); if (i == null) rates.push(row); else rates[i] = row;
        go.disabled = true; if (!await put({ rates }, sh, err)) go.disabled = false;
      } }, S.save);
      const sh = sheetOf(T.editRate, el('div', { class: 'form' }, el('label', {}, T.toL), to.el, el('label', { for: 'rt-ch' }, T.chL), ch, el('div', { class: 'grid2' }, aF, apF, sF, spF), el('div', { class: 'grid2' }, vF, el('div', { class: 'f' }, el('label', { for: 'rt-d1' }, T.daysL), el('div', { class: 'two2' }, d1, el('span', {}, T.daysTo), d2), el('p', { class: 'hint' }, T.daysHint))), err),
        [el('button', { type: 'button', class: 'btn ghost atleft', onclick: () => i == null ? sh.close() : put({ rates: t.rates.filter((_, k) => k !== i) }, sh, err) }, i == null ? S.cancel : T.del), go]);
    }
    function editBan(i) {
      const b = i == null ? { to: [], text: '' } : t.banned[i], sel = picker(b.to, 'bn-to', T.banAll);
      const ta = el('textarea', { class: 'ta', id: 'bn-text', maxlength: 1000, placeholder: T.textPh }); ta.value = b.text;
      const err = el('div', { class: 'err' }), fail_ = m => { err.textContent = m; err.classList.add('on'); };
      const go = el('button', { type: 'button', class: 'btn primary', id: 'bn-save', onclick: async () => {
        err.classList.remove('on');
        const to = sel.value, text = ta.value.trim();
        if (!text) return fail_(T.eText);
        const rest = (t.banned || []).filter((_, k) => k !== i);
        if (rest.some(x => to.length ? x.to.some(c => to.includes(c)) : !x.to.length)) return fail_(T.eBan2);
        const banned = (t.banned || []).slice(); if (i == null) banned.push({ to, text }); else banned[i] = { to, text };
        go.disabled = true; if (!await put({ banned }, sh, err)) go.disabled = false;
      } }, S.save);
      const sh = sheetOf(T.editBan, el('div', { class: 'form' }, el('label', {}, T.destL), sel.el, el('label', { for: 'bn-text' }, T.textL), ta, err),
        [el('button', { type: 'button', class: 'btn ghost atleft', onclick: () => i == null ? sh.close() : put({ banned: t.banned.filter((_, k) => k !== i) }, sh, err) }, i == null ? S.cancel : T.del), go]);
    }
    const rows = (list, none, title, sub, edit) => list.length ? el('div', { class: 'box' }, list.map((x, i) => el('div', { class: 'lrow' }, el('div', { class: 'lt' }, el('b', {}, title(x)), el('span', { class: 'faint clamp' }, sub(x))), el('div', { class: 'lr flat' }, el('button', { type: 'button', class: 'btn sm', onclick: () => edit(i) }, S.edit))))) : el('div', { class: 'empty-s' }, none);
    return el('div', { id: 'ag-terms' },
      d.ship ? [el('section', { class: 'sec', id: 'ag-rates' }, el('div', { class: 'sech2' }, el('h2', {}, T.ratesT), el('button', { type: 'button', class: 'btn sm', onclick: () => editRate(null) }, icon('plus', 13), T.addRate)),
        gap.length ? el('div', { class: 'gnotice gap', id: 'rt-gap' }, el('div', {}, el('b', {}, A.pl.coverText(gap, 4)), el('span', {}, T.rateGap(gap.length))), el('button', { type: 'button', class: 'btn sm', onclick: () => editRate(null, gap) }, T.rateFill)) : null,
        rows(t.rates || [], T.noRates, r => A.pl.coverText(r.to), r => [rateLine(r.rate), r.days ? T.days(r.days) : T.noDays].filter(Boolean).join(S.sep), i => editRate(i)), el('p', { class: 'hint' }, T.ratesHint)),
      el('section', { class: 'sec', id: 'ag-bans' }, el('div', { class: 'sech2' }, el('h2', {}, T.bansT), el('button', { type: 'button', class: 'btn sm', onclick: () => editBan(null) }, icon('plus', 13), T.addBan)),
        rows(t.banned || [], T.noBans, b => b.to.length ? A.pl.coverText(b.to) : T.banAll, b => b.text, editBan), el('p', { class: 'hint' }, T.bansHint))] : null);
  }
  /* 接单开关：关掉后名单里标「暂停接单」，新请求发不过来；已有的会话与订单照旧 */
  function pauseSwitch(acct, took) {
    const on = !((acct.agent.terms || {}).paused), inp = el('input', { type: 'checkbox', role: 'switch', id: 'ag-taking', checked: on });
    inp.addEventListener('change', async () => { inp.disabled = true; try { took(await api('PUT', '/me/agent/terms', { paused: !inp.checked })); } catch (e) { inp.checked = !inp.checked; inp.disabled = false; toast(e.code === 'E_RATE' ? S.rate : S.netErr); } });
    return el('label', { class: 'switch sm' }, inp, el('span', { class: 'knob', 'aria-hidden': 'true' }), on ? T.taking : T.paused);
  }

  A.bu = { T, startQuote, ownTrack, shipsOwn, kg, yuan, cents, usdc, cost, MONEY, feeText, feeOf, markup, ratesFor, rateLine, bansFor, banLink, banAll, prof, serviceView, ethNote, shotThumb, reqLinks, reqItems, itemWords, itemTitle, openDecline, buying, keyOf, freightOf, stepsOf, lastStep, onWay, track, openUpdate, tabs, quoteFreight, termsForm, pauseSwitch };
  A.pages = Object.assign(A.pages || {}, { request: pageRequest, parcels: pageParcels });
})();
