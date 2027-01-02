/* 圣山市场 · 卖家自己的商品：规格、运费、店铺条款与交给 Eravon 的商品包；买家在商品页选规格与收货地。
   在 buying.js 之后、pages2.js 之前载入；别的页从 AM.gd 里取部件。 */
(function () {
  'use strict';
  const A = window.AM;
  const { $, $$, el, icon, ICON, S, LANG, EN, num, store, sheetOf } = A;
  const T = A.words({ en: {
    optT: 'Variants', addOpt: 'Add a variant', optName: 'Variant name', optNamePh: ['Color', 'Size'], optVal: 'Add an option', optValPh: ['Black', '41'], rmOpt: 'Remove variant', rmVal: v => `Remove ${v}`,
    combo: 'Combination', cPrice: 'Price', cStock: 'Stock', cPic: 'Picture', cOn: 'For sale', stockPh: 'No limit', fill: 'Fill all', fillP: 'Price', fillS: 'Stock', picT: 'Choose a picture', picNone: 'First picture',
    eOpt: 'Name each variant and give it at least one option.', eRow: 'Give each combination for sale a price above 0.', eNoRow: 'Put at least one combination on sale.', eStock: 'Stock is a whole number from 1. Switch off what you no longer sell.', eLimit: 'A whole number from 1. Leave it empty for no limit.', eOut: 'Out of stock. Enter the number of pieces after restocking.', eMany: n => `${n} combinations with freight tiers; at most 64.`, eName: 'Names and options cannot contain | or =.',
    frT: 'Shipping', to: 'Ships to', postage: 'Freight', postagePh: '0 for free', addTier: 'Add a freight tier', other: 'Other places', otherNo: 'Not shipped', otherAsk: 'Ask first', mainland: 'Mainland China', every: 'Everywhere else', addPlace: 'Add places', find: 'Search', noPlace: 'No results', placeN: (l, n) => `${l} and ${n} more`,
    eServe: 'Choose at least one place for each tier.', eTwice: p => `${p} is in two tiers.`, ePost: 'Enter the freight of each tier with at most two decimals; 0 for free.',
    duty: { buyer: 'Paid by the buyer', paid: 'Included in the price' }, dutyT: 'Import taxes', dutyShort: 'import taxes paid by you', dutyIn: 'import taxes included', dutyWhat: 'The destination’s customs duty, import VAT and clearance fees.', dn: { t: 'Tax note', ph: 'For example: to Japan, declared at the sale price, duty and consumption tax included, looked up with Japan Customs on 2026-12-31', hint: 'Look this up and write it yourself. The destination’s customs rules prevail. This site gives no tax rates and does not check them.', e: 'Please write the tax note.', later: 'The tax note is written each time you list.', agent: 'Written by the agent', seller: 'Written by the seller' }, far: (p, km, d, c) => `${p} is about ${km} km away. Suggested: ${d} days to deliver, ${c} to confirm.`, farAny: (d, c) => `For places anywhere, suggested: ${d} days to deliver, ${c} to confirm.`, farUse: 'Use these', free: 'Free shipping', incl: v => `Includes ${v} USDC freight`, ships: 'Ships to', pickPlace: 'Choose where to ship', pickOpt: 'Choose a variant', notThere: 'Not shipped there', askFirst: 'Ask for a price first', askThere: 'Ask about shipping there', from: 'from', choose: 'Choose variant',
    df: { gTime: 'Times', gShip: 'Dispatch and freight', gBack: 'Refunds and notes', gMore: 'Other', ownShip: 'Set my own places and freight', later: 'Set when listing', quoteS: 'Not used in buying quotes.', proofsK: 'Proofs', proofsS: 'Used for goods from another platform and for quotes.', ref: 'Referrer', noRef: 'None', ruleK: 'Rulings', ruleNo: 'Published in full', t: 'Terms templates', hint: 'New listings and quotes start with the default one. You can choose another, or change any part of a listing. Published items and existing orders stay as they are.', none: 'No templates yet. New listings use the site’s defaults.', addK: 'Add a template', name: 'Name', namePh: 'Small parcels', isDef: 'Default', mkDef: 'Make default', del_: 'Delete', del2: 'Click again to delete', gone: 'Deleted', site: 'Site defaults', orig: 'As the item has them', saveAs: 'Save as a new template', keepHint: 'Keeps what stays the same on this page, such as times, freight, refund tiers and notes, for later listings.', eName: 'Enter a name of up to 24 characters.', eSame: 'Another template has this name.', dd: 'Delivery', cd: 'Confirmation', open: 'Opening the case', tiers: 'Refund tiers', note: 'Delivery notes', from: 'Ships from', nets: 'Networks', home: 'In your country', abroad: 'Abroad', dig: 'Digital goods', blank: 'Anything left empty uses the site’s default. Leave room for a return in the time to confirm; if the buyer never confirms, you are paid when it ends.', own: 'Use my own refund tiers', quoteT: 'Not used in buying quotes, which have tiers of their own.', eTime: 'Times are whole numbers: 1 to 365 days to deliver or confirm, 1 to 2160 hours to deliver digital goods, 1 to 72 hours to open.', addT: '＋ Add a tier', upd: n => `Update “${n}”` },
    tEdit: 'Edit', tSet: 'Set the return policy', tFirst: 'Set your return policy before you list or quote goods. It is part of the terms both sides sign.', tGive: 'Give a return address', tSend: 'Buyer sends it back', tCheck: 'Check and refund', tTimes: 'For returns without a dispute. A partial refund is answered within the first time, and settled within the third. Keep the three together shorter than the time to confirm.', tHint: 'Shown on your page and added to the terms of every item you publish. A change applies to items published afterwards.', noAsk: 'Promise returns without a reason', plat: 'Let buyers send goods straight back to the platform’s shop', backL: 'Refund for a return without a reason', back: { plat: 'What the platform gives back', full: 'The whole price' }, wordsPhA: 'What happens when the platform no longer takes returns, or goods cannot be sent back from abroad', cdHint: 'If the buyer never confirms, you are paid when this time ends, and your deposit stays locked until then.', tInto: 'Added to this item’s terms',
    days: 'Days from delivery', daysU: 'days', wFreight: 'Return freight, no reason', wFault: 'Return freight, not as described', who: { buyer: 'Buyer pays', seller: 'Seller pays' }, keep: 'No need to send back below', keepPh: 'Optional', words: 'Other terms', wordsPh: 'Warranty, invoices, what cannot be returned', tClear: 'Remove shop terms',
    note: 'Delivery notes', pub: 'Public terms', pubHint: 'Made from what you have declared in public. They go into the delivery note, are imported into Eravon with the package, and are written on chain when you publish.', pubWait: 'Shown once you have signed in and filled in the form.', pubNone: 'Nothing declared yet.', full: 'Read in full', eDays: 'Enter 1 to 90 days.', eKeep: 'Enter an amount in USDC with at most two decimals.',
    
    dT: 'What the buyer receives', dWhat: 'Contents', dWhatPh: '120-page e-book, 3 brush packs', dForm: 'Format', dFormPh: 'PDF, ZIP', dLic: 'Licence', dLicPh: 'Personal use. No resale.', eWhat: 'Describe what the buyer receives.', hour: 'hours', dayU: 'days', minute: 'min', fast: 'Rehearsal: all windows in minutes',
    kindT: 'Type', phys: 'Physical goods', dig: 'Digital goods', physS: 'Shipped to the buyer', digS: 'Sent in Eravon messages',
  }, zh: {
    optT: '规格', addOpt: '添加规格', optName: '规格名', optNamePh: ['颜色', '尺码'], optVal: '添加选项', optValPh: ['黑色', '41'], rmOpt: '删除规格', rmVal: v => `删除${v}`,
    combo: '组合', cPrice: '价格', cStock: '库存', cPic: '图片', cOn: '出售', stockPh: '不限', fill: '统一填写', fillP: '价格', fillS: '库存', picT: '选择图片', picNone: '第一张图',
    eOpt: '请填写规格名，并至少添加一个选项。', eRow: '请为出售的每个组合填写大于 0 的价格。', eNoRow: '请至少出售一个组合。', eStock: '库存须为不小于 1 的整数。不再出售的规格请关闭「出售」。', eLimit: '件数须为不小于 1 的整数。不限请留空。', eOut: '已无货。请填写补货后的件数。', eMany: n => `规格与运费共 ${n} 个组合，最多 64 个。`, eName: '规格名与选项不能含有 | 或 =。',
    frT: '寄送', to: '寄往', postage: '运费', postagePh: '0 为包邮', addTier: '添加一档运费', other: '其他地区', otherNo: '不寄', otherAsk: '先询价', mainland: '中国境内', every: '其余所有地区', addPlace: '添加地区', find: '搜索', noPlace: '没有结果', placeN: (l, n) => `${l}等 ${n} 处`,
    eServe: '请为每一档选择寄往的地区。', eTwice: p => `${p}出现在两档里。`, ePost: '请填写每一档的运费，最多两位小数；包邮填 0。',
    duty: { buyer: '买家自付', paid: '已含在价格内' }, dutyT: '进口税费', dutyShort: '进口税费自付', dutyIn: '已含进口税费', dutyWhat: '包括目的国的关税、进口增值税与清关手续费。', dn: { t: '税费说明', ph: '例如：寄往日本，按成交价申报，含关税与消费税，2026-12-31 查自日本海关', hint: '由你查询并填写，以目的国海关的规定为准。本站不提供税率，也不核对。', e: '请填写税费说明。', later: '税费说明在每次上架时填写。', agent: '由代购填写', seller: '由卖家填写' }, far: (p, km, d, c) => `距${p}约 ${km} 公里，建议交付 ${d} 天、确认 ${c} 天。`, farAny: (d, c) => `寄往其余所有地区，建议交付 ${d} 天、确认 ${c} 天。`, farUse: '采用建议', free: '包邮', incl: v => `含运费 ${v} USDC`, ships: '寄往', pickPlace: '选择收货地', pickOpt: '选择规格', notThere: '暂不寄往该地', askFirst: '需先询价', askThere: '询问能否寄送', from: '起', choose: '选择规格',
    df: { gTime: '期限', gShip: '发货地与运费', gBack: '退款与说明', gMore: '其他', ownShip: '自定寄送地区与运费', later: '上架时填', quoteS: '不用于代购报价。', proofsK: '承诺的凭证', proofsS: '用于代购的商品与报价。', ref: '中间人', noRef: '不登记', ruleK: '判决书', ruleNo: '公布全文', t: '条款模板', hint: '上架新商品与报价时自动填入默认的一套，可以换选其他模板，也可以逐件修改。已发布的商品与已有的订单不变。', none: '还没有模板。上架时按网站默认值填写。', addK: '添加模板', name: '名称', namePh: '国内小件', isDef: '默认', mkDef: '设为默认', del_: '删除', del2: '再点一次删除', gone: '已删除', site: '网站默认值', orig: '照原商品', saveAs: '另存为新模板', keepHint: '保存这一页的期限、运费、退款档位、补充说明等固定项，以后上架时套用。', eName: '请填写名称，最多 24 个字。', eSame: '已有同名的模板。', dd: '交付期限', cd: '确认期限', open: '开案期限', tiers: '退款档位', note: '补充说明', from: '发货地', nets: '发布网络', home: '国内', abroad: '国外', dig: '数字商品', blank: '留空的项目按网站默认值填写。确认期限须容得下退货；买家一直未确认的，到期才能收款。', own: '自定退款档位', quoteT: '不用于代购报价，报价的档位按报价方式填写。', eTime: '期限须为整数：交付与确认 1 至 365 天，数字商品交付 1 至 2160 小时，开案 1 至 72 小时。', addT: '＋ 添加一档', upd: n => `更新模板「${n}」` },
    tEdit: '修改', tSet: '设置退货条例', tFirst: '上架或报价实物前，请先设置退货条例。它是双方签署的条款全文的一部分。', tGive: '卖家提供退货地址', tSend: '买家寄回', tCheck: '卖家核对并退款', tTimes: '适用于没有争议的退货。部分退款的答复按第一项，发出和解按第三项。三项相加请短于确认期限。', tHint: '显示在你的页面，并写入此后发布的每件商品的条款。修改只对之后发布的商品生效。', noAsk: '承诺无理由退货', plat: '允许买家直接退货给原平台', backL: '无理由退货的退款', back: { plat: '原平台实际退回的金额', full: '全部货款' }, wordsPhA: '原平台已过退货期、海外寄不回时怎样处理', cdHint: '买家一直未确认的，到期才能收款，押金同时锁定。', tInto: '写入本商品的条款',
    days: '签收后', daysU: '天', wFreight: '无理由退货的寄回运费', wFault: '商品与描述不符的寄回运费', who: { buyer: '买家承担', seller: '卖家承担' }, keep: '低于此价格不用寄回', keepPh: '选填', words: '其他条款', wordsPh: '保修、发票、不能退的情况', tClear: '删除店铺条款',
    note: '交付说明', pub: '公开条款', pubHint: '由你公开声明的条款自动生成，写在交付说明的开头，随商品包导入 Eravon，发布时上链。', pubWait: '登录并填好各项后显示。', pubNone: '尚未声明任何条款。', full: '查看全文', eDays: '天数为 1 至 90。', eKeep: '请填写 USDC 金额，最多两位小数。',
    
    dT: '交付内容', dWhat: '内容', dWhatPh: '120 页电子书，附 3 组笔刷', dForm: '格式', dFormPh: 'PDF、ZIP', dLic: '授权范围', dLicPh: '个人使用，不得转售', eWhat: '请写明买家会收到什么。', hour: '小时', dayU: '天', minute: '分钟', fast: '演练：三个期限都按分钟计',
    kindT: '类型', phys: '实物', dig: '数字商品', physS: '寄送给买家', digS: '在 Eravon 消息中交付',
  } }, 'goods');
  /* 交付说明的固定格式：先是公开条款（由服务器照标记块与公开声明写，src/pledge.rs），再是卖家自己的补充。
     中英各一套标题：改一件用另一种语言发布过的商品时，照原来的语言写。old 是从前的写法，只用来认旧商品 */
  const NOTE = { en: { head: '[Public terms]', own: '[Additional notes]' }, zh: { head: '【公开条款】', own: '【补充说明】' } };
  const OLD = { en: ['[Shop terms]', 'Import duties outside the country of dispatch are paid by the buyer.', 'Import duties are included in the price and paid by the seller.'], zh: ['【店铺条款】', '寄往境外的进口关税由买家承担。', '进口关税已含在价格内，由卖家承担。'] };
  const MONEY = /^(0|[1-9]\d{0,8})(\.\d{1,2})?$/;

  /* ---------- 金额：USDC 的字符串按 6 位小数的整数算，不经浮点 ---------- */
  const units = v => { const [a, b = ''] = String(v == null ? '' : v).trim().split('.'); return /^\d+$/.test(a || '0') && /^\d{0,6}$/.test(b) && (a || b) ? BigInt((a || '0') + b.padEnd(6, '0')) : null; };
  const usdc = u => { const s = String(u).padStart(7, '0'), f = s.slice(-6).replace(/0+$/, ''); return s.slice(0, -6) + (f ? '.' + f : ''); };
  const plus = (a, b) => usdc((units(a) || 0n) + (units(b) || 0n));

  /* 秒数合哪一种整单位，就按哪一种显示 */
  const UNIT = { d: 86400, h: 3600, m: 60 }, unitOf = sec => sec % 86400 === 0 ? 'd' : sec % 3600 === 0 ? 'h' : 'm', unitWord = u => ({ d: T.dayU, h: T.hour, m: T.minute })[u];

  /* ---------- 地区 ---------- */
  const EVERY = '*';
  const placeWord = c => c === EVERY ? T.every : c === 'CN' ? T.mainland : A.placeName(c);
  /* 一串地区写成一句：凑满一洲的写「非洲全部」，其余逐个写，太多时只写前几个 */
  const placesWord = (l, max = 3) => l.length > max ? A.pl.coverText(l, max) : l.map(placeWord).join(S.comma || '、');
  const landOf = c => (c || '').startsWith('CN-') ? 'CN' : c;
  /* 一档运费对某个收货地：写了这个地方的最贴切，其次写了中国境内的，再次其余所有地区；0 是不寄 */
  const fit = (serves, code) => serves.includes(code) ? 3 : code.startsWith('CN-') && serves.includes('CN') ? 2 : serves.includes(EVERY) ? 1 : 0;

  /* 可搜的地点列表。multi 为真时点一下选上、再点一下去掉，列表不收起 */
  function placeList({ id, value, none, specials, multi, onpick, btn }) {
    const q = el('input', { class: 'inp', id: id + '-q', placeholder: T.find, 'aria-label': T.find, autocomplete: 'off', spellcheck: 'false' });
    const list = el('div', { class: 'picklist', role: 'listbox', 'aria-multiselectable': multi ? 'true' : null });
    const pop = el('div', { class: 'pickpop', hidden: true }, q, list), wrap = el('div', { class: 'picker' }, btn, pop), all = A.places();
    const has = v => multi ? value().includes(v) : value() === v;
    const close = () => { pop.hidden = true; btn.setAttribute('aria-expanded', 'false'); };
    const row = o => el('button', { type: 'button', class: 'pickrow' + (has(o.v) ? ' on' : ''), role: 'option', 'aria-selected': has(o.v), 'data-v': o.v, onclick: () => { onpick(o.v); if (multi) { const y = list.scrollTop; draw(); list.scrollTop = y; } else { close(); btn.focus(); } } }, o.t);
    function draw() {
      const k = q.value.trim().toLowerCase(), f = l => k ? l.filter(o => o.k.includes(k)) : l;
      const sp = f((specials || []).map(c => ({ v: c, t: placeWord(c), k: (placeWord(c) + ' cn mainland 中国大陆 境内').toLowerCase() }))), pr = f(all.provinces), cs = f(all.countries.filter(o => o.v !== 'CN'));
      list.replaceChildren(...[!k && none ? row({ v: '', t: none }) : null, ...sp.map(row), pr.length ? el('div', { class: 'pickh' }, S.fromProv) : null, ...pr.map(row),
        cs.length ? el('div', { class: 'pickh' }, S.fromCountry) : null, ...cs.map(row), sp.length || pr.length || cs.length ? null : el('div', { class: 'empty-s' }, T.noPlace)].filter(Boolean));
    }
    btn.setAttribute('aria-haspopup', 'listbox'); btn.setAttribute('aria-expanded', 'false');
    /* 在弹窗里，清单浮在弹窗之上，不受它的边框裁切；下面不够高就向上展开 */
    function place() {
      const box = btn.closest('.sheet'); pop.style.cssText = ''; list.style.maxHeight = ''; if (!box) return;
      const r = btn.getBoundingClientRect(), w = Math.min(Math.max(r.width, 300), innerWidth - 24), hd = $('header', box), under = innerHeight - r.bottom - 18, over = r.top - (hd ? hd.getBoundingClientRect().bottom : 0) - 12, up = under < 300 && over > under;
      list.style.maxHeight = Math.min(320, Math.max(120, (up ? over : under) - 64)) + 'px';
      Object.assign(pop.style, { position: 'fixed', width: w + 'px', right: 'auto', left: '0', top: '0' });
      /* fixed 从哪个框算起随祖先的样式而变：先放在原点量一次，再移过去 */
      const o = pop.getBoundingClientRect(), x = Math.max(12, Math.min(r.left, innerWidth - w - 12)), y = up ? r.top - 6 - o.height : r.bottom + 6;
      pop.style.left = x - o.left + 'px'; pop.style.top = y - o.top + 'px';
    }
    btn.addEventListener('click', () => { if (!pop.hidden) return close(); pop.hidden = false; btn.setAttribute('aria-expanded', 'true'); q.value = ''; draw(); place(); if (!btn.closest('.sheet')) pop.scrollIntoView({ block: 'nearest', behavior: 'smooth' }); const sb = btn.closest('.sbody'); if (sb) sb.addEventListener('scroll', close, { once: true, passive: true }); /* 手机上先让人选：光标放进搜索框，键盘就弹出来挡住清单 */ if (!A.isMobile) q.focus({ preventScroll: true }); });
    /* 点了搜索框、键盘弹出来的：清单挪到键盘上边的空处 */
    addEventListener('resize', () => { if (pop.hidden || !pop.isConnected) return; place(); if (!btn.closest('.sheet') && document.activeElement === q) pop.scrollIntoView({ block: 'start' }); });
    pop.addEventListener('keydown', e => {
      const l = $$('.pickrow', list), k = l.indexOf(document.activeElement);
      const to = { ArrowDown: k + 1, ArrowUp: k - 1, Home: k < 0 ? null : 0, End: k < 0 ? null : l.length - 1 }[e.key];
      if (e.key === 'Escape' && k >= 0) { e.stopPropagation(); close(); return btn.focus(); }
      if (to == null || !l.length) return; e.preventDefault(); if (to < 0) return q.focus(); const n = l[Math.min(to, l.length - 1)]; n.focus({ preventScroll: true }); n.scrollIntoView({ block: 'nearest' });
    });
    q.addEventListener('input', e => { e.stopPropagation(); draw(); place(); });
    q.addEventListener('keydown', e => { if (e.key === 'Escape') { e.stopPropagation(); close(); btn.focus(); } if (e.key === 'Enter') { e.preventDefault(); const first = $('.pickrow', list); if (first && q.value.trim()) first.click(); } });
    const out = e => { if (!wrap.isConnected) return document.removeEventListener('click', out); if (!e.composedPath().includes(wrap)) close(); };
    document.addEventListener('click', out);
    return Object.assign(wrap, { shut: close });
  }

  /* ---------- 税费说明：谁付税谁去查，由卖家或代购自己写；本站只写明由谁负责，不写税率 ---------- */
  function dutyNote(id, key, onchange) {
    const inp = el('textarea', { class: 'ta sm', id, maxlength: 200, rows: 2, placeholder: T.dn.ph, oninput: () => onchange && onchange() });
    return { el: el('div', { class: 'field dutynote', id: id + '-w' }, el('label', { for: id }, T.dn.t), inp, el('p', { class: 'hint' }, T.dn.hint), el('div', { class: 'err', 'data-for': key })),
      get value() { return inp.value.replace(/\s+/g, ' ').trim(); }, set value(v) { inp.value = v || ''; }, set hidden(v) { this.el.hidden = v; } };
  }
  /* 写给买家看的：说明原文，注明是谁写的 */
  const dutySaid = (note, agent) => note ? el('span', { class: 'dutysaid' }, el('span', { dir: 'auto' }, note.replace(/(\d)-(?=\d)/g, '$1\u2011')), el('small', {}, agent ? T.dn.agent : T.dn.seller)) : null;
  /* ---------- 上架：寄往哪里、运费多少 ---------- */
  /* 几档，每档一组地区一个运费。地区按大洲或逐个国家选；中国卖家还能按省选 */
  /* p 是编号的前缀：上架页用 f，条款模板的窗用 d；later 为真时，运费可以留空，上架时再填 */
  function freightEditor(onchange, start, p = 'f', later) {
    const first = () => [{ serves: start && start() ? [landOf(start())] : LANG === 'zh' ? ['CN'] : [], postage: '0' }];
    let tiers = first(), ask = false, duty = 'buyer', own = false, fields = [];
    const host = el('div', { class: 'gfreight', id: p + 'w-freight' }), said = later ? null : dutyNote(p + '-dutynote', 'dutynote', onchange);
    const set = () => { own = true; draw(); onchange(); };
    const read = () => { fields.forEach((f, i) => { if (tiers[i]) tiers[i].serves = f.value; }); };
    const abroad = () => { const from = landOf(start && start()) || 'CN'; return tiers.some(t => t.serves.some(c => c === EVERY || landOf(c) !== from)); };
    function draw() {
      const other = el('select', { class: 'sel', id: p + '-elsewhere', onchange: e => { ask = e.target.value === 'ask'; onchange(); } }, el('option', { value: 'no' }, T.otherNo), el('option', { value: 'ask' }, T.otherAsk));
      other.value = ask ? 'ask' : 'no';
      fields = tiers.map((t, i) => {
        const f = A.pl.destField({ id: p + '-serve' + i, value: t.serves, title: T.addPlace, home: true, every: true, provs: true }); f.el.classList.add('gplaces');
        /* 一个地方只在一档里：在这一档选上，就从别的档里拿掉 */
        f.el.addEventListener('change', e => { e.stopPropagation(); own = true; fields.forEach((x, k) => { if (k !== i) x.drop(f.value); }); read(); paintDuty(); onchange(); });
        return f;
      });
      host.replaceChildren(el('div', { class: 'lab' }, el('span', {}, T.frT)),
        ...tiers.map((t, i) => {
          const pay = el('input', { class: 'inp', id: p + '-post' + i, inputmode: 'decimal', value: t.postage, placeholder: later ? T.df.later : T.postagePh, 'aria-label': T.postage, oninput: e => { t.postage = e.target.value.trim(); } });
          return el('div', { class: 'gtier', 'data-tier': i }, fields[i].el,
            el('div', { class: 'gpost' }, el('span', {}, T.postage), el('div', { class: 'unit' }, pay, el('em', {}, 'USDC'))),
            tiers.length > 1 ? el('button', { type: 'button', class: 'grm', 'aria-label': S.remove, html: ICON.x, onclick: () => { read(); tiers.splice(i, 1); set(); } }) : null);
        }),
        el('div', { class: 'gfoot' }, tiers.length < 3 ? el('button', { type: 'button', class: 'linkbtn', id: p + '-addserve', onclick: () => { read(); tiers.push({ serves: tiers.some(t => t.serves.includes(EVERY)) ? [] : [EVERY], postage: '' }); set(); } }, '＋ ' + T.addTier) : null),
        /* 两项各占一行，名称与选项各对齐成一列 */
        el('div', { class: 'gelse' },
          el('label', { class: 'gother' }, el('span', {}, T.other), other),
          el('label', { class: 'gother gduty', id: p + 'w-duty2' }, el('span', {}, T.dutyT), el('select', { class: 'sel', id: p + '-duty2', onchange: e => { duty = e.target.value; paintDuty(); onchange(); } }, ['buyer', 'paid'].map(k => el('option', { value: k, selected: k === duty }, T.duty[k]))))),
        el('p', { class: 'hint gdutywhat' }, T.dutyWhat, later ? el('span', { class: 'gdutylater' }, (EN ? ' ' : '') + T.dn.later) : null), said ? said.el : '',
        el('div', { class: 'err', 'data-for': 'freight2' }));
      paintDuty();
    }
    /* 只寄本国时不涉及关税 */
    function paintDuty() { const far = abroad(), paid = far && duty === 'paid'; $('.gduty', host).hidden = $('.gdutywhat', host).hidden = !far; if (said) said.hidden = !paid; else $('.gdutylater', host).hidden = !paid; }
    draw();
    return { el: host, get value() { read(); return { tiers: tiers.map(t => ({ serves: t.serves.slice(), postage: t.postage })), ask, duty: abroad() ? duty : null, dutyNote: said && abroad() && duty === 'paid' ? said.value : null }; },
      set value(v) { own = true; tiers = v.tiers.length ? v.tiers.map(t => ({ serves: t.serves.slice(), postage: t.postage })) : first(); ask = !!v.ask; duty = v.duty || 'buyer'; if (said) said.value = v.dutyNote; draw(); },
      /* 发货地换了：卖家自己还没动过寄送的，跟着改成新的所在国 */
      moved() { if (!own) tiers = first(); else read(); draw(); },
      /* 回到没填过的样子；是不是还是那个样子 */
      reset() { own = false; tiers = first(); ask = false; duty = 'buyer'; if (said) said.value = ''; draw(); },
      get plain() { read(); return JSON.stringify(tiers.map(t => [t.serves, t.postage])) === JSON.stringify(first().map(t => [t.serves, t.postage])); },
      check(open) { const v = this.value, seen = new Set(); for (const t of v.tiers) { if (!t.serves.length) return T.eServe; if (!MONEY.test(t.postage) && !(open && !t.postage)) return T.ePost; for (const c of t.serves) { if (seen.has(c)) return T.eTwice(placeWord(c)); seen.add(c); } } return null; } };
  }

  /* ---------- 上架：按路程给期限的默认值 ----------
     发货地到最远一处收货地的球面距离（两国中心点之间），折成交付与确认的天数；本国之内用 7 天。确认期限要容得下退货：本国之内 30 天，寄往国外 90 天。都只是默认值，可以随意改 */
  const CONFIRM = { home: 30, abroad: 90 };
  let centers = null; const centersP = () => centers ? Promise.resolve(centers) : fetch(A.ROOT + 'centers.json').then(r => r.json()).then(c => (centers = c), () => null);
  function km(a, b) {
    const p = centers && centers[a], q = centers && centers[b]; if (!p || !q) return null;
    const r = Math.PI / 180, h = Math.sin((q[0] - p[0]) * r / 2) ** 2 + Math.cos(p[0] * r) * Math.cos(q[0] * r) * Math.sin((q[1] - p[1]) * r / 2) ** 2; return 6371 * 2 * Math.asin(Math.sqrt(h));
  }
  const WAY = [[2500, 15], [5000, 25], [9000, 35], [12500, 45], [Infinity, 60]];
  function windowFor(from, serves) {
    const a = landOf(from), l = serves.filter(c => c !== EVERY && landOf(c) !== a), any = serves.includes(EVERY);
    if (!a || (!l.length && !any)) return { days: 7, confirm: CONFIRM.home };
    if (any) return { days: 60, confirm: CONFIRM.abroad, any: true };
    const far = l.map(c => [km(a, c), c]).filter(x => x[0] != null).sort((x, y) => y[0] - x[0])[0]; if (!far) return { days: 45, confirm: CONFIRM.abroad, any: true };
    const w = WAY.find(x => far[0] < x[0]); return { days: w[1], confirm: CONFIRM.abroad, to: far[1], km: Math.round(far[0] / 100) * 100 };
  }

  /* ---------- 上架：规格 ---------- */
  function variantEditor(imgs, onchange) {
    let opts = [], cells = {}, fresh = true;
    const host = el('div', { class: 'gvar', id: 'fw-variants' }), grid = el('div', { class: 'ggrid' });
    const key = vals => vals.join('\u0001');
    const combos = () => { const ok = opts.filter(o => o.values.length); if (!ok.length) return []; let l = [[]]; ok.forEach(o => { l = l.flatMap(a => o.values.map(v => [...a, v])); }); return l; };
    const cell = vals => cells[key(vals)] || (cells[key(vals)] = { price: '', stock: '', pic: null, on: true, at: null });
    const set = () => { draw(); onchange(); };
    function drawGrid() {
      const l = combos();
      if (!l.length) return grid.replaceChildren();
      const inp = (c, k, ph, unit) => { const i = el('input', { class: 'inp', inputmode: k === 'price' ? 'decimal' : 'numeric', value: c[k], placeholder: ph, disabled: !c.on, 'aria-label': k === 'price' ? T.cPrice : T.cStock, 'data-k': k, oninput: e => { c[k] = e.target.value.trim(); } }); return unit ? el('div', { class: 'unit' }, i, el('em', {}, unit)) : i; };
      const allIn = (k, ph) => { const i = el('input', { class: 'inp', inputmode: 'decimal', placeholder: ph, 'aria-label': `${T.fill} ${ph}`, 'data-fill': k }); i.addEventListener('input', e => { e.stopPropagation(); l.forEach(v => { if (cell(v).on) cell(v)[k] = i.value.trim(); }); $$(`[data-k="${k}"]`, grid).forEach(x => { if (!x.disabled) x.value = i.value.trim(); }); onchange(); }); return i; };
      grid.replaceChildren(
        el('div', { class: 'grow ghead' }, el('span', {}, T.cPic), el('span', {}, T.combo), el('span', {}, T.cPrice), el('span', {}, T.cStock), el('span', {}, T.cOn)),
        l.length > 1 ? el('div', { class: 'grow gfill' }, el('span', {}), el('span', { class: 'faint' }, T.fill), allIn('price', T.fillP), allIn('stock', T.fillS), el('span', {})) : null,
        ...l.map(v => { const c = cell(v), im = imgs[c.pic != null && c.pic < imgs.length ? c.pic : 0];
          return el('div', { class: 'grow' + (c.on ? '' : ' off'), 'data-combo': v.join(' / ') },
            el('button', { type: 'button', class: 'gpic', 'aria-label': `${T.picT} ${v.join(' / ')}`, disabled: !imgs.length, onclick: () => pickPic(c) }, im ? el('img', { src: im.url, alt: '' }) : icon('plus', 14)),
            el('b', {}, v.join(' / ')), inp(c, 'price', '0', 'USDC'), inp(c, 'stock', T.stockPh),
            el('label', { class: 'switch solo' }, el('input', { type: 'checkbox', role: 'switch', checked: c.on, 'aria-label': `${T.cOn} ${v.join(' / ')}`, onchange: e => { c.on = e.target.checked; drawGrid(); onchange(); } }), el('span', { class: 'knob', 'aria-hidden': 'true' }))); }));
    }
    function pickPic(c) {
      const sh = sheetOf(T.picT, el('div', { class: 'gpics' }, imgs.map((im, i) => el('button', { type: 'button', class: (c.pic || 0) === i ? 'on' : '', onclick: () => { c.pic = i; sh.close(); drawGrid(); onchange(); } }, el('img', { src: im.url, alt: String(i + 1) })))));
    }
    function draw() {
      host.replaceChildren(
        ...opts.map((o, i) => {
          const name = el('input', { class: 'inp gname', id: 'f-opt' + i, maxlength: 12, value: o.name, placeholder: T.optNamePh[i], 'aria-label': T.optName, oninput: e => { o.name = e.target.value.trim(); } });
          const add = el('input', { class: 'inp gval', id: 'f-val' + i, maxlength: 24, placeholder: o.values.length ? T.optVal : T.optValPh[i], 'aria-label': T.optVal });
          const put = again => { const vs = add.value.split(/[,，、|=]/).map(x => x.trim().slice(0, 24)).filter(Boolean).filter(v => !o.values.includes(v)).slice(0, 20 - o.values.length); add.value = ''; if (!vs.length) return; o.values.push(...new Set(vs)); set(); if (again) { const n = $('#f-val' + i, host); if (n) n.focus(); } };
          add.addEventListener('keydown', e => { if (e.key === 'Enter' && !e.isComposing) { e.preventDefault(); put(true); } });
          add.addEventListener('input', e => { e.stopPropagation(); if (/[,，、]/.test(add.value) && !e.isComposing) put(true); });
          add.addEventListener('blur', () => put(false));
          return el('div', { class: 'gopt' }, name, el('div', { class: 'gvals' }, o.values.map(v => el('span', { class: 'gchip' }, v, el('button', { type: 'button', 'aria-label': T.rmVal(v), html: ICON.x, onclick: () => { o.values = o.values.filter(x => x !== v); set(); } }))), o.values.length < 20 ? add : null),
            el('button', { type: 'button', class: 'grm', 'aria-label': T.rmOpt, title: T.rmOpt, html: ICON.x, onclick: () => { opts.splice(i, 1); set(); } }));
        }),
        opts.length < 2 ? el('button', { type: 'button', class: 'linkbtn', id: 'f-addopt', onclick: () => { opts.push({ name: '', values: [] }); set(); $('#f-opt' + (opts.length - 1), host).focus(); } }, '＋ ' + T.addOpt) : null,
        grid, el('div', { class: 'err', 'data-for': 'variants' }));
      drawGrid();
    }
    draw();
    return {
      el: host, redraw: drawGrid, T,
      get on() { return opts.length > 0; },
      get value() { const rows = combos().map(v => Object.assign({ values: v, picks: v.map((x, i) => opts.filter(o => o.values.length)[i].values.indexOf(x) + 1) }, cell(v))); return { options: opts.filter(o => o.values.length).map(o => ({ name: o.name, values: o.values.slice() })), rows }; },
      set value(v) { opts = v.options.map(o => ({ name: o.name, values: o.values.slice() })); cells = {}; v.rows.forEach(r => { cells[key(r.values)] = { price: r.price, stock: r.stock, pic: r.pic, on: r.on, out: !!r.out }; }); draw(); },
      check(tiers) {
        if (opts.some(o => !o.name || !o.values.length)) return T.eOpt;
        if (opts.length === 2 && opts[0].name === opts[1].name) return T.eOpt;
        if (opts.some(o => /[|=]/.test(o.name + o.values.join('')))) return T.eName;
        const on = this.value.rows.filter(r => r.on);
        if (!on.length) return T.eNoRow;
        if (on.some(r => !(units(r.price) > 0n))) return T.eRow;
        if (on.some(r => r.stock !== '' && !(/^[1-9]\d{0,5}$/.test(r.stock)) && !(r.out && r.stock === '0'))) return T.eStock;
        if (on.every(r => r.stock === '0')) return T.eOut;
        if (on.length * tiers > 64) return T.eMany(on.length * tiers);
        return null;
      },
    };
  }

  /* ---------- 数字商品：买家收到什么，写成交付说明里的几行 ---------- */
  function digitalFields() {
    const mk = (id, ph, area) => el(area ? 'textarea' : 'input', { class: area ? 'ta sm' : 'inp', id, placeholder: ph, maxlength: area ? 1500 : 200 });
    const what = mk('f-what', T.dWhatPh, true), form = mk('f-form', T.dFormPh), lic = mk('f-lic', T.dLicPh);
    const f = (l, x, k) => el('div', { class: 'field' }, el('label', { for: x.id }, l), x, k ? el('div', { class: 'err', 'data-for': k }) : null);
    const host = el('div', { id: 'fw-digital', class: 'gdig' }, f(T.dT, what, 'what'), el('div', { class: 'grid2' }, f(T.dForm, form), f(T.dLic, lic)));
    const KEYS = { zh: ['内容：', '格式：', '授权范围：'], en: ['Contents: ', 'Format: ', 'Licence: '] }; let lang = A.DL;
    return { el: host, what, form, lic, get value() { return { contents: what.value.trim(), format: form.value.trim(), licence: lic.value.trim() }; }, get text() { return [what, form, lic].map((x, i) => x.value.trim() ? KEYS[lang][i] + x.value.trim() : null).filter(Boolean).join('\n'); },
      /* 从交付说明读回：认得中英两种写法；认不出的整段放进「内容」 */
      set text(t) {
        lang = (t || '').startsWith(KEYS.zh[0]) ? 'zh' : (t || '').startsWith(KEYS.en[0]) ? 'en' : A.DL;
        const keys = [0, 1, 2].map(i => [KEYS.zh[i], KEYS.en[i]]), got = ['', '', '']; let at = 0;
        (t || '').split('\n').forEach(l => { const i = keys.findIndex(k => k.some(p => l.startsWith(p))); if (i >= 0) { at = i; got[i] = l.slice(keys[i].find(p => l.startsWith(p)).length); } else got[at] += (got[at] ? '\n' : '') + l; });
        [what, form, lic].forEach((x, i) => { x.value = got[i].trim(); });
      } };
  }

  /* ---------- 店铺条款 ---------- */
/* 几份上架记录各自的公开条款。goods 是每份的第一行加标记块；shop 是还没存的店铺条款，用来预览 */
  const publicTerms = async (goods, lang = A.DL, shop) => (await A.api('POST', '/me/public-terms', Object.assign({ goods, lang }, shop ? { shop } : {}))).texts;
  const noteOf = (pub, own, lang = A.DL) => [pub || null, (own || '').trim() ? NOTE[lang].own + '\n' + own.trim() : null].filter(Boolean).join('\n\n');
  /* 原先发布时用的是哪一种语言的条款；没有条款的照这一页的 */
  const lawLang = text => Object.keys(NOTE).find(k => [NOTE[k].head, NOTE[k].own, ...OLD[k]].some(x => (text || '').includes(x))) || A.DL;
  const noLead = text => (text || '').replace(/^(?:[^\n]*内交付 · 交付后 [^\n]*内确认|Delivery within [^\n]* · confirmation within [^\n]* of delivery)(\n\n|$)/, '');
  /* 链上交付说明里卖家自己写的那一段：去掉 Eravon 写在开头的期限与公开条款 */
  function ownNote(text) {
    const s = noLead(text), at = (x, h) => x.startsWith(h) ? 0 : (i => i < 0 ? -1 : i + 1)(x.indexOf('\n' + h));
    for (const k of Object.keys(NOTE)) { const i = at(s, NOTE[k].own + '\n'); if (i >= 0) return s.slice(i + NOTE[k].own.length + 1).trim(); }
    if (Object.values(NOTE).some(n => at(s, n.head) >= 0)) return '';
    let o = s; for (const [h] of Object.values(OLD)) { const i = o.lastIndexOf(h); if (i === 0 || (i > 0 && o[i - 1] === '\n')) o = o.slice(0, i); }
    return o.split('\n').filter(l => !Object.values(OLD).some(x => x.includes(l))).join('\n').trim();
  }
  /* 交付说明拆成三段：开头的期限一行、公开条款逐条、卖家的补充。从前的写法也认得 */
  function splitNote(text) {
    const s = text || '', rest = noLead(s), own = ownNote(s), k = Object.keys(NOTE).find(x => rest.startsWith(NOTE[x].head + '\n')) || null;
    const lead = s.length > rest.length ? s.slice(0, s.length - rest.length).trim() : '';
    let body = ''; if (k) { const i = rest.indexOf('\n' + NOTE[k].own + '\n'); body = rest.slice(NOTE[k].head.length + 1, i < 0 ? undefined : i); }
    else for (const [h, ...d] of Object.values(OLD)) { const i = rest.indexOf(h + '\n'); if (i >= 0) body = rest.split('\n').filter(l => d.includes(l)).concat(rest.slice(i + h.length + 1).split('\n')).join('\n'); }
    return { lead, own, rows: body.split('\n').filter(l => l.trim()).map(l => { const m = /^([^：:。]{1,40})(：|: )(.+)$/.exec(l); return m ? [m[1], m[3]] : ['', l]; }) };
  }
  /* 签署的条款里讲退货的几行：公开条款里的，或隐私报价写进商品说明的约定条款里的 */
  const BACK = ['退货', '商品与描述不符', '无理由退货', '寄回原平台', '免寄回', 'Returns', 'Goods not as described', 'Returns without a reason', 'Back to the platform', 'No need to send back'];
  function backRows(text) {
    const l = (text || '').split('\n'), i = l.findIndex(x => ['【公开条款】', '【约定条款】', '[Public terms]', '[Agreed terms]'].includes(x)); if (i < 0) return [];
    const j = l.findIndex((x, k) => k > i && Object.values(NOTE).some(n => n.own === x));
    return l.slice(i + 1, j < 0 ? undefined : j).map(x => /^([^：:。]{1,40})(?:：|: )(.+)$/.exec(x)).filter(m => m && BACK.includes(m[1])).map(m => [m[1], m[2]]);
  }
  const backView = rows => el('div', { class: 'notedoc' }, el('dl', {}, rows.map(([k, v]) => el('div', {}, el('dt', {}, k), el('dd', {}, v)))));
  /* 一句话：承诺了无理由退货的写天数，没有承诺的只写不符可退 */
  const backWord = rows => { const r = rows.find(([k]) => k === BACK[2] || k === BACK[7]), d = r && /\d+/.exec(r[1]); return d ? A.rt.T.brief.days(+d[0]) : A.rt.T.brief.bad; };
  /* 一条上架记录的三份原文，向本站要；摘要在这台设备上重算，所以不必相信本站 */
  const textsP = new Map();
  const textsOf = l => { const k = l.chain + ':' + l.termsHash; if (!textsP.has(k)) { const p = A.api('GET', `/texts?chain=${l.chain}&terms=${l.termsHash}`); p.catch(() => textsP.delete(k)); textsP.set(k, p); } return textsP.get(k); };
  function openRaw(l, k, sha) {
    const R = S.raw, pre = el('pre', { class: 'code rawtext', tabindex: '0' }), st = el('p', { class: 'rawstate', role: 'status' }, R.running), copy = el('button', { type: 'button', class: 'btn primary copy', disabled: true, onclick: e => A.copyText(pre.textContent, e.currentTarget, pre) }, R.copy);
    sheetOf(R.t[k], el('div', { class: 'rawdoc' }, el('p', {}, R.what[k]), el('div', { class: 'cbox' }, A.crow('SHA-256', sha, { copy: sha })), st, pre), copy).mask.classList.add('wide');
    textsOf(l).then(async t => {
      const x = t[k]; if (x == null) { st.textContent = R.none; pre.remove(); copy.remove(); return; }
      pre.textContent = x; copy.disabled = false; const ok = '0x' + hex(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(x))) === sha.toLowerCase();
      st.classList.add(ok ? 'ok' : 'bad'); st.replaceChildren(icon(ok ? 'check' : 'x', 14), ok ? R.same : R.diff);
    }, () => { st.textContent = S.netErr; });
  }
  /* 申请退款要押多少、谁出：amount 是最小单位的成交价，tiers 是退款档位（buyerBps、feeBearer：1 为卖家）。now 是正要申请的那一单，只写这一步要什么 */
  function claimFacts(amount, tiers, now) {
    const D = S.fd, f = A.litigationFee(amount), v = f == null ? null : A.numUp(Number(f) / 1e6), up = (tiers || []).filter(t => t.buyerBps > 0);
    return el('ul', { class: 'claimfacts' }, [v ? el('b', {}, D.both(v)) : null, v ? (up.length && up.every(t => t.feeBearer === 1) ? D.own : D.tier) : null, now ? null : D.late, v ? (now ? D.need : D.keep)(v) : null].filter(Boolean).map(x => el('li', {}, x)));
  }
  /* 一条上架记录的退款档位，取自它的条款原文 */
  const ladderOf = l => textsOf(l).then(t => JSON.parse(t.terms.split('\n').slice(1, -2).join('\n')).ladder || []);
  /* 商品的寄送与关税两行照标记块写，改运费时跟着变，不算改了内容（与服务器的审核同一规矩） */
  const plainNote = text => noLead(text).split('\n').filter(l => !/^(寄送：|进口税费：|进口关税：|Shipping: |Import taxes: |Import duties: )/.test(l)).join('\n').trim();
  const bodyOf = t => (t || '').split('\n').slice(1).join('\n');
  function termsSheet(cur, done) {
    /* 没选的承诺不写进条款，也不提没有这一项 */
    const t = Object.assign({ give: 0, send: 0, check: 0, days: 0, freight: 'buyer', fault: 'seller', keep: null, platform: false, full: false, words: '' }, cur), agent = !!(A.session.account && A.session.account.agent);
    const sw = (id, on, label) => { const x = el('input', { type: 'checkbox', role: 'switch', id, checked: on }); return [x, el('label', { class: 'switch' }, x, el('span', { class: 'knob', 'aria-hidden': 'true' }), label)]; };
    const [free, freeL] = sw('t-free', t.days > 0, T.noAsk), [plat, platL] = sw('t-plat', t.platform, T.plat), full = el('select', { class: 'sel', id: 't-full' }, el('option', { value: '' }, T.back.plat), el('option', { value: '1' }, T.back.full)); full.value = t.full ? '1' : '';
    const whoSel = (id, v) => { const s = el('select', { class: 'sel', id }, ['buyer', 'seller'].map(k => el('option', { value: k }, T.who[k]))); s.value = v; return s; };
    const days = el('input', { class: 'inp', id: 't-days', inputmode: 'numeric', value: t.days || 7 }), fr = whoSel('t-freight', t.freight), fa = whoSel('t-fault', t.fault);
    const keep = el('input', { class: 'inp', id: 't-keep', inputmode: 'decimal', value: t.keep || '', placeholder: T.keepPh }), words = el('textarea', { class: 'ta sm', id: 't-words', maxlength: 800, placeholder: agent ? T.wordsPhA : T.wordsPh }); words.value = t.words || '';
    const span = (id, v) => el('input', { class: 'inp', id, inputmode: 'numeric', maxlength: 2, value: v }), give = span('t-give', t.give || 3), send = span('t-send', t.send || 7), check = span('t-check', t.check || 3), okDay = x => /^\d{1,2}$/.test(x.value.trim()) && +x.value >= 1 && +x.value <= 90;
    const err = el('div', { class: 'err' }), view = el('div', { class: 'gterms' });
    const read = () => ({ give: +give.value.trim() || 0, send: +send.value.trim() || 0, check: +check.value.trim() || 0, days: free.checked ? +days.value.trim() : 0, freight: fr.value, fault: fa.value, keep: keep.value.trim() || null, platform: agent && plat.checked, full: agent && free.checked && !!full.value, words: words.value.trim() });
    const paint = () => { freeBox.hidden = !free.checked; view.replaceChildren(A.rt.rulesView(read(), agent)); };
    const put = async v => { go.disabled = true; try { A.session.account = await A.api('PUT', '/me/terms', { terms: v }); sh.close(); A.toast(S.saved); done(A.session.account.terms); } catch (e) { go.disabled = false; err.textContent = e.code === 'E_RATE' ? S.rate : S.netErr; err.classList.add('on'); } };
    const go = el('button', { type: 'button', class: 'btn primary', id: 't-save', onclick: () => {
      const v = read(), bad = ![give, send, check].every(okDay) ? T.eDays : free.checked && !(/^\d{1,2}$/.test(days.value.trim()) && v.days >= 1 && v.days <= 90) ? T.eDays : v.keep && (!MONEY.test(v.keep) || v.keep === '0') ? T.eKeep : null;
      err.textContent = bad || ''; err.classList.toggle('on', !!bad); if (!bad) put(v);
    } }, S.save);
    const f = (l, x, unit) => el('div', { class: 'f' }, el('label', { for: x.id }, l), unit ? el('div', { class: 'unit' }, x, el('em', {}, unit)) : x);
    const freeBox = el('div', { class: 'grid2' }, f(T.days, days, T.daysU), f(T.wFreight, fr), agent ? f(T.backL, full) : null);
    const body = el('div', { class: 'form gtform' }, el('div', { class: 'grid3' }, f(T.tGive, give, T.daysU), f(T.tSend, send, T.daysU), f(T.tCheck, check, T.daysU)), el('p', { class: 'hint' }, T.tTimes), freeL, freeBox, agent ? platL : null, el('div', { class: 'grid2' }, f(T.wFault, fa), f(T.keep, keep, 'USDC')), f(T.words, words), view, err,
      cur ? el('button', { type: 'button', class: 'linkbtn', id: 't-clear', onclick: () => put(null) }, T.tClear) : null);
    ['input', 'change'].forEach(k => body.addEventListener(k, () => { err.classList.remove('on'); paint(); }));
    const sh = sheetOf(A.rt.T.rules, body, go); paint();
    return sh;
  }
  /* 三个退货期限设过没有：没有的，实物上不了架、报不了价 */
  const timed = t => !!(t && t.give && t.send && t.check);
  /* 店铺设置里的一块：现在的条款与「修改」 */
  function termsBox(get, onchange) {
    const host = el('div', { class: 'gtbox', id: 'shopterms' });
    const draw = () => {
      const t = get(), agent = !!(A.session.account && A.session.account.agent);
      host.replaceChildren(...[el('div', { class: 'gterms' }, A.rt.rulesView(t, agent)), el('p', { class: 'hint' }, timed(t) ? T.tHint : T.tFirst), el('div', { class: 'acts' }, el('button', { type: 'button', class: 'btn sm' + (timed(t) ? '' : ' primary'), id: 'editterms', onclick: () => A.needLogin(() => termsSheet(get(), () => { draw(); onchange && onchange(); })) }, timed(t) ? T.tEdit : T.tSet))]);
    };
    draw(); return { el: host, draw };
  }
  /* ---------- 条款模板：像收货地址那样存几套，一套是默认；空着的按网站默认 ---------- */
  const NOD = { deliver: {}, confirm: {}, open: null, refunds: [], note: '', shipFrom: '', chains: [], shipping: [], elsewhere: '', duty: '', bought: false, proofs: [], format: '', licence: '', privateRuling: null, referrer: '' };
  /* 模板里的寄送与运费 ↔ 运费编辑框里的 */
  const shipIn = t => ({ tiers: t.shipping.map(x => ({ serves: x.to, postage: x.freight })), ask: t.elsewhere === 'ask', duty: t.duty === 'paid' ? 'paid' : 'buyer' });
  const shipOut = v => ({ shipping: v.tiers.map(x => ({ to: x.serves, freight: x.postage })), elsewhere: v.ask ? 'ask' : '', duty: v.duty === 'paid' ? 'paid' : '' });
  const shipWords = t => t.shipping.map(x => `${placesWord(x.to)}${S.sep}${x.freight === '' ? T.df.later : x.freight === '0' ? T.free : num(x.freight) + ' USDC'}`).concat(t.elsewhere === 'ask' ? T.other + S.sep + T.otherAsk : [], t.duty === 'paid' ? T.dutyT + S.sep + T.duty.paid : []);
  /* 账号经中间人或推广人的链接来的，那一位已经定下，模板里不再选 */
  const refsToPick = () => (A.REC && A.REC.referredBy) ? [] : A.CAT.referrers;
  const templates = () => (A.session.account && A.session.account.templates) || [];
  /* 存、设默认、删除都交回全部模板 */
  const setTemplates = async (method, path, body) => { const r = await A.api(method, '/me/templates' + path, body); if (A.session.account) A.session.account.templates = r.templates; return r.templates; };
  const bare = t => { const { id, name, default: d, at, ...v } = t; return v; };
  /* 一行退款档位；上架页与设置窗同一种 */
  const tierRow = (pct, when, after) => { const row = el('div', { class: 'tierrow' }, el('div', { class: 'unit' }, el('input', { class: 'inp', type: 'number', min: 0, max: 100, step: 1, value: pct, 'aria-label': S.tierPct }), el('em', {}, '%')), el('input', { class: 'inp', value: when, placeholder: S.tierWhen, 'aria-label': S.tierWhen }), el('button', { type: 'button', class: 'rm', 'aria-label': S.rmTier, html: ICON.x, onclick: () => { row.remove(); after(); } })); return row; };
  const readTiers = host => $$('.tierrow', host).map(r => ({ pct: +$$('input', r)[0].value, when: $$('input', r)[1].value.trim(), raw: $$('input', r)[0].value }));
  const badTiers = l => l.length < 2 ? S.eT2 : l.some(t => t.raw === '' || !(t.pct >= 0 && t.pct <= 100) || !t.when) ? S.eT : new Set(l.map(t => t.pct)).size !== l.length ? S.eTdup : !l.some(t => t.pct === 0) || !l.some(t => t.pct === 100) ? S.eTends : null;
  /* cur 是已有的一套（改它），或一份还没名字的内容（另存）；done 交回存好的那一套 */
  function templateSheet(cur, done) {
    const F = T.df, had = cur && cur.id ? cur : null, d = Object.assign({}, NOD, cur), CAT = A.CAT, first = !templates().length;
    const n = (id, v, ph) => el('input', { class: 'inp', id, inputmode: 'numeric', maxlength: 4, value: v == null ? '' : v, placeholder: ph });
    const x = { ddH: n('d-ddh', d.deliver.home, '7'), ddA: n('d-dda', d.deliver.abroad, '15–60'), ddD: n('d-ddd', d.deliver.digital, '24'), cdH: n('d-cdh', d.confirm.home, CONFIRM.home), cdA: n('d-cda', d.confirm.abroad, CONFIRM.abroad), cdD: n('d-cdd', d.confirm.digital, '7'), open: n('d-open', d.open, '24') };
    const f = (l, i, unit) => el('div', { class: 'f' }, el('label', { for: i.id }, l), unit ? el('div', { class: 'unit' }, i, el('em', {}, unit)) : i);
    const name = el('input', { class: 'inp', id: 'd-name', maxlength: 24, value: had ? had.name : '', placeholder: F.namePh });
    const own = el('input', { type: 'checkbox', role: 'switch', id: 'd-own', checked: d.refunds.length > 0 }), host = el('div', { id: 'd-tiers' }), add = (p, w) => host.append(tierRow(p, w, () => err.classList.remove('on')));
    (d.refunds.length ? d.refunds.map(r => [r.percent, r.when]) : S.defTiers).forEach(t => add(...t));
    const box = el('div', {}, host, el('button', { type: 'button', class: 'linkbtn', onclick: () => add('', '') }, F.addT)), show = () => { box.hidden = !own.checked; }; own.addEventListener('change', show); show();
    const note = el('textarea', { class: 'ta sm', id: 'd-note', maxlength: 800 }); note.value = d.note;
    const from = A.placePicker('d-from'); from.value = d.shipFrom || '';
    const nets = el('div', { class: 'netcks', id: 'd-nets' }, CAT.chains.map(c => el('label', { class: 'netck' }, el('input', { type: 'checkbox', value: c.id, checked: d.chains.includes(c.id) }), A.netName(c.id))));
    /* 第一套就是默认；已是默认的也不再问 */
    const def = first || (had && had.default) ? null : el('input', { type: 'checkbox', id: 'd-def' });
    const err = el('div', { class: 'err' }), say = m => { err.textContent = m || ''; err.classList.toggle('on', !!m); return m; };
    const go = el('button', { type: 'button', class: 'btn primary', id: 'd-save', onclick: async () => {
      const int = (i, max) => { const v = i.value.trim(); if (!v) return null; return /^[1-9]\d{0,3}$/.test(v) && +v <= max ? +v : NaN; }, nm = name.value.trim();
      const v = { deliver: { home: int(x.ddH, 365), abroad: int(x.ddA, 365), digital: int(x.ddD, 2160) }, confirm: { home: int(x.cdH, 365), abroad: int(x.cdA, 365), digital: int(x.cdD, 365) }, open: int(x.open, 72), note: note.value.trim(), shipFrom: from.value || '', chains: $$('input:checked', nets).map(i => +i.value),
        bought: kind.value === 'buy', proofs: $$('input:checked', proofs).map(i => i.value), format: form.value.trim(), licence: lic.value.trim(), privateRuling: rule.checked ? null : false, referrer: ref.value };
      Object.assign(v, ships.checked ? shipOut(freight.value) : { shipping: [], elsewhere: '', duty: '' });
      const l = own.checked ? readTiers(host) : [];
      if (say(!nm || nm === 'none' ? F.eName : templates().some(t => t.name === nm && !(had && t.id === had.id)) ? F.eSame : [...Object.values(v.deliver), ...Object.values(v.confirm), v.open].some(Number.isNaN) ? F.eTime : (ships.checked && freight.check(true)) || (own.checked ? badTiers(l) : null))) { $$('.tplg', body).forEach(g => { if ([['dg-time', F.eTime], ['dg-ship', ships.checked && freight.check(true)], ['dg-back', own.checked && badTiers(l)]].some(([id, m]) => g.id === id && m === err.textContent)) g.open = true; }); if (err.textContent === F.eName || err.textContent === F.eSame) name.focus(); return; }
      v.refunds = l.map(t => ({ percent: t.pct, when: t.when })); go.disabled = true;
      try { const all = await setTemplates(had ? 'PUT' : 'POST', had ? '/' + had.id : '', { name: nm, terms: v, default: !!(def && def.checked) }); sh.close(); A.toast(S.saved); done(all.find(t => t.name === nm)); }
      catch (e) { go.disabled = false; say(e.code === 'E_RATE' ? S.rate : S.netErr); }
    } }, S.save);
    const lab = t => el('div', { class: 'lab' }, el('b', {}, t));
    /* 寄送与运费：打开才算自己定；不打开的按网站默认，寄发货地所在的国家，包邮 */
    const ships = el('input', { type: 'checkbox', role: 'switch', id: 'd-ownship', checked: !!(d.shipping.length || d.elsewhere || d.duty) }), freight = freightEditor(() => say(''), () => from.value || A.pl.region.get(), 'd', true);
    if (ships.checked) freight.value = shipIn(d); const shipBox = el('div', { class: 'dship' }, freight.el), showShip = () => { shipBox.hidden = !ships.checked; }; ships.addEventListener('change', showShip); showShip(); from.el.addEventListener('change', () => freight.moved());
    const kind = el('select', { class: 'sel', id: 'd-kind' }, el('option', { value: 'own' }, S.src.kOwn), el('option', { value: 'buy' }, S.src.kBuy)); kind.value = d.bought ? 'buy' : 'own';
    const proofs = el('div', { class: 'netcks', id: 'd-proofs' }, ['waybill', 'invoice', 'serial', 'record'].map(k => el('label', { class: 'netck' }, el('input', { type: 'checkbox', value: k, checked: d.proofs.includes(k) }), S.src.proof[k])));
    const line = (id, v, ph) => el('input', { class: 'inp', id, maxlength: 200, value: v, placeholder: ph }), form = line('d-form', d.format, T.dFormPh), lic = line('d-lic', d.licence, T.dLicPh);
    const rule = el('input', { type: 'checkbox', id: 'd-ruling', checked: d.privateRuling !== false });
    const refs = refsToPick(), ref = el('select', { class: 'sel', id: 'd-ref' }, el('option', { value: '' }, F.noRef), refs.map(r => el('option', { value: r.address }, `${A.L(r, 'name') || A.short(r.address)} · ${A.short(r.address)}`))); ref.value = refs.some(r => r.address === d.referrer) ? d.referrer : '';
    /* 几组各自收起；有内容的那几组打开就看得到 */
    const group = (id, t, open, ...kids) => el('details', { class: 'tplg', id, open }, el('summary', {}, el('b', {}, t), icon('down', 16)), el('div', { class: 'in' }, kids));
    const agent = !!(A.session.account && A.session.account.agent);
    const body = el('div', { class: 'form gtform', id: 'dfform' }, f(F.name, name), el('p', { class: 'hint' }, F.blank),
      group('dg-time', F.gTime, true, el('div', {}, lab(F.dd), el('div', { class: 'grid3' }, f(F.home, x.ddH, T.daysU), f(F.abroad, x.ddA, T.daysU), f(F.dig, x.ddD, T.hour))),
        el('div', {}, lab(F.cd), el('div', { class: 'grid3' }, f(F.home, x.cdH, T.daysU), f(F.abroad, x.cdA, T.daysU), f(F.dig, x.cdD, T.daysU))), f(F.open, x.open, T.hour)),
      group('dg-ship', F.gShip, ships.checked || !!d.shipFrom, el('div', { class: 'f' }, el('label', { for: 'd-from' }, F.from), from.el),
        el('label', { class: 'switch' }, ships, el('span', { class: 'knob', 'aria-hidden': 'true' }), F.ownShip), shipBox, agent ? el('p', { class: 'hint' }, F.quoteS) : null),
      group('dg-back', F.gBack, d.refunds.length > 0 || !!d.note, el('div', {}, lab(F.tiers), el('label', { class: 'switch' }, own, el('span', { class: 'knob', 'aria-hidden': 'true' }), F.own), box, agent ? el('p', { class: 'hint' }, F.quoteT) : null), f(F.note, note)),
      group('dg-more', F.gMore, d.chains.length > 0 || d.bought || d.proofs.length > 0 || !!(d.format || d.licence || d.referrer) || d.privateRuling === false, el('div', {}, lab(F.nets), nets),
        f(S.src.kind, kind), el('div', {}, lab(S.src.proofsL), proofs, el('p', { class: 'hint' }, F.proofsS)),
        el('div', { class: 'grid2' }, f(F.dig + S.sep + T.dForm, form), f(F.dig + S.sep + T.dLic, lic)), refs.length ? f(F.ref, ref) : null,
        el('label', { class: 'pvopt' }, rule, el('span', {}, el('b', {}, A.pv.T.sell.ask)))),
      def ? el('label', { class: 'pvopt' }, def, el('span', {}, el('b', {}, F.mkDef))) : null, err);
    body.addEventListener('input', () => say(''));
    const sh = sheetOf(had ? had.name : F.addK, body, go); return sh;
  }
  /* 店铺页的一块：各套模板，默认的在前 */
  /* changed：增删改之后告诉这一页，好把别处写的套数也换过来 */
  function templatesBox(changed) {
    const again = () => { draw(); if (changed) changed(); };
    const F = T.df, host = el('div', { class: 'tplbox', id: 'templates' });
    const times = (t, u) => [[F.home, t.home, T.daysU], [F.abroad, t.abroad, T.daysU], [F.dig, t.digital, u]].filter(r => r[1] != null).map(([k, v, un]) => `${k} ${num(v)} ${un}`).join(S.sep);
    const act = f => async e => { const k = e.currentTarget; k.disabled = true; try { await f(); again(); } catch (x) { k.disabled = false; A.toast(x.code === 'E_RATE' ? S.rate : S.netErr); } };
    function draw() {
      const l = templates().slice().sort((a, b) => b.default - a.default), row = (k, v) => v ? el('div', { class: 'dfrow' }, el('span', {}, k), el('div', {}, v)) : null;
      host.replaceChildren(l.length ? el('div', { class: 'tpls' }, l.map(d => {
        const rows = [row(F.dd, times(d.deliver, T.hour)), row(F.cd, times(d.confirm, T.daysU)), row(F.open, d.open ? `${num(d.open)} ${T.hour}` : ''), row(F.tiers, d.refunds.length ? d.refunds.map(r => el('p', { dir: 'auto' }, `${num(r.percent)}% ${r.when}`)) : null), row(F.note, d.note ? el('p', { dir: 'auto' }, d.note) : null), row(F.from, d.shipFrom ? placeWord(d.shipFrom) : ''), row(T.frT, (l => l.length ? l.map(t => el('p', {}, t)) : null)(shipWords(d))), row(F.nets, d.chains.map(A.netName).join(S.comma)),
          row(S.src.kind, d.bought ? S.src.kBuy : ''), row(F.proofsK, d.proofs.map(k => S.src.proof[k]).join(S.comma)), row(F.dig, [d.format, d.licence].filter(Boolean).join(S.sep)), row(F.ref, (r => r ? A.L(r, 'name') || A.short(r.address) : '')(A.CAT.referrers.find(r => r.address === d.referrer))), row(F.ruleK, d.privateRuling === false ? F.ruleNo : '')].filter(Boolean);
        let sure = false; const del = el('button', { type: 'button', class: 'linkbtn', 'data-del': d.id, onclick: e => { if (!sure) { sure = true; del.textContent = F.del2; return; } act(async () => { await setTemplates('DELETE', '/' + d.id); A.toast(F.gone); })(e); } }, F.del_);
        return el('article', { class: 'tpl', 'data-tpl': d.id }, el('header', {}, el('b', {}, d.name), d.default ? el('span', { class: 'tag ok' }, F.isDef) : null,
          el('span', { class: 'act' }, d.default ? null : el('button', { type: 'button', class: 'linkbtn', 'data-def': d.id, onclick: act(() => setTemplates('PUT', '/' + d.id + '/default')) }, F.mkDef), el('button', { type: 'button', class: 'linkbtn', 'data-edit': d.id, onclick: () => templateSheet(d, again) }, T.tEdit), del)),
          el('div', { class: 'dfrows' }, rows.length ? rows : F.site));
      })) : el('div', { class: 'gterms' }, F.none), el('p', { class: 'hint' }, F.hint),
        templates().length < 20 ? el('div', { class: 'acts' }, el('button', { type: 'button', class: 'btn sm', id: 'addtemplate', onclick: () => A.needLogin(() => templateSheet(null, again)) }, F.addK)) : '');
    }
    draw(); return { el: host, draw };
  }
  /* 上架页的一块：这一件的公开条款，随填随变。ask 交回每一档运费各一份的 [第一行加标记块]，填不全时交回 null；
     edit 是去改声明的那枚键。text 是第一份的全文，供「要不要重新审核」对照 */
  function pubBox(ask, edit, as) {
    const view = el('pre', { class: 'gterms', id: 'pubterms' }), hint = el('p', { class: 'hint' }), host = el('div', { class: 'gtbox' }, el('div', { class: 'lab' }, el('span', {}, as ? as.label : T.pub), edit), view, hint);
    let was = '', seq = 0, tm, tell = () => { }; const say = (t, none) => { view.hidden = !t; view.textContent = t || ''; hint.textContent = t ? (as ? as.hint : T.pubHint) : none ? T.pubNone : T.pubWait; };
    say('');
    const box = { el: host, text: null, on(f) { tell = f; }, ask(force) {
      const q = A.session.account ? ask() : null, key = JSON.stringify(q); if (!q) return; if (key === was && !force) return; was = key;
      clearTimeout(tm); tm = setTimeout(async () => { const n = ++seq; try { const l = await publicTerms(q.goods, q.lang); if (n !== seq) return; box.text = l[0];
        /* 几档运费只有「寄送」与关税不同：合在一处列出 */
        const head = bodyOf(l[0]).split('\n'), rest = [...new Set(l.slice(1).flatMap(x => bodyOf(x).split('\n')))].filter(y => !head.includes(y)); if (rest.length) head.splice(1, 0, ...rest);
        say(head.join('\n'), true); tell(); } catch (e) { } }, 250);
    } };
    return box;
  }

  /* ---------- 买家：选规格与收货地 ---------- */
  const optOf = p => p.id.split('-')[0];
  /* 目录里的一件商品拆成可买的几份；只有一种卖法的也按同一形状给出 */
  const partsOf = it => it.parts && it.parts.length ? it.parts : null;
  const needsPlace = it => { const l = (partsOf(it) || [it]).map(p => p.freight).filter(Boolean); if (!l.length) return false; const seen = new Set(l.map(f => f.serves.join(' ') + '|' + f.postage)); return seen.size > 1 || !l[0].serves.includes(EVERY); };
  /* 一件商品寄不寄得到一个国家：1 寄到，'ask' 先询价，0 寄不到。数字商品与没写寄送的照常列出 */
  function reach(it, cc) {
    if (it.delivery === 'digital') return 1; const l = (partsOf(it) || [it]).map(p => p.freight).filter(Boolean);
    /* 没写寄送范围的：本国的照常列，别国的要先问 */
    if (!l.length) return !it.shipFrom || landOf(it.shipFrom) === cc ? 1 : 'ask';
    if (l.some(f => f.serves.some(c => c === EVERY || landOf(c) === cc))) return 1; return it.elsewhere === 'ask' ? 'ask' : 0;
  }
  /* 寄到那里的价格从多少起：每种规格取寄得到那里的一档。分不出差别的交回 null，照目录的价写 */
  function spanAt(it, cc) {
    const l = partsOf(it); if (!l || !l.some(p => p.freight) || reach(it, cc) !== 1) return null; const best = new Map();
    for (const p of l) { if (p.soldOut || A.optionLeft(it, optOf(p)) === 0 || !p.freight) continue; const k = fit(p.freight.serves, cc) || (p.freight.serves.some(c => landOf(c) === cc) ? 1 : 0), was = best.get(optOf(p)); if (k && (!was || k > was[0] || (k === was[0] && +p.price < +was[1]))) best.set(optOf(p), [k, p.price]); }
    const v = [...best.values()].map(x => x[1]).sort((a, b) => a - b); return v.length ? { from: v[0], to: v[v.length - 1] } : null;
  }
  /* 商品列表按所在地筛：寄不到的收起来，写明有几件，点一下看全部（只在这个标签页里、直到关掉） */
  const wide = () => { try { return sessionStorage.getItem('am.wide') === '1'; } catch (e) { return false; } };
  function nearBy(items) { const cc = A.pl.region.get(); if (!cc || wide()) return { keep: items, far: 0 }; const keep = items.filter(it => reach(it, cc)); return { keep, far: items.length - keep.length }; }
  function nearNote(far) {
    const cc = A.pl.region.get(), w = wide(), P = A.pl.T; if (!cc || (!far && !w)) return null; const name = A.pl.wordOf(cc);
    return el('div', { class: 'rnote', id: 'nearnote' }, el('span', {}, w ? P.all_ : P.only(name, far)), el('button', { type: 'button', class: 'linkbtn', onclick: () => { try { w ? sessionStorage.removeItem('am.wide') : sessionStorage.setItem('am.wide', '1'); } catch (e) { } location.reload(); } }, w ? P.showNear(name) : P.showAll));
  }
  function chooser(it, start) {
    const parts = partsOf(it), options = it.options || [], place = needsPlace(it);
    const st = { picks: options.map(o => o.values.length === 1 ? 1 : 0), place: A.pl.place.any() };
    if (start && parts) { const p = parts.find(x => x.id === start); if (p) st.picks = p.picks.slice(); }
    const outOf = p => p.soldOut || A.optionLeft(it, optOf(p)) === 0;
    /* 不看某一项时，其余各项选定下还有哪几份 */
    const among = (skip, pick) => parts.filter(p => p.picks.every((v, i) => i === skip ? (pick ? v === pick : true) : !st.picks[i] || v === st.picks[i]));
    function view() {
      const need = st.picks.some(x => !x) ? 'option' : place && !st.place ? 'place' : null;
      const pool = parts ? parts.filter(p => p.picks.every((v, i) => !st.picks[i] || v === st.picks[i])) : [Object.assign({ id: null, picks: [], listings: it.phases[0].listings, price: it.phases[0].price }, { freight: it.freight })];
      let l = pool, refused = false;
      if (place && st.place) { const best = Math.max(0, ...pool.map(p => p.freight ? fit(p.freight.serves, st.place) : 1)); l = best ? pool.filter(p => (p.freight ? fit(p.freight.serves, st.place) : 1) === best) : []; refused = !l.length && pool.length > 0; }
      const from = l.length ? l : pool;
      const stocked = parts ? from.filter(x => !outOf(x)) : from, pick_ = stocked.length ? stocked : from, p = pick_.slice().sort((a, b) => Number(a.price) - Number(b.price))[0] || null;
      const left = !parts ? A.stockLeft(it) : p && !st.picks.some(x => !x) ? A.optionLeft(it, optOf(p)) : null;
      return { part: p, id: p && p.id, need, refused, ask: it.elsewhere === 'ask', from: new Set(pick_.map(x => x.price)).size > 1, price: p ? p.price : it.price, freight: p && p.freight, listings: p ? p.listings : it.phases[0].listings, out: parts ? !!p && !st.picks.some(x => !x) && outOf(p) : A.soldOut(it), left, pic: p && p.pic, title: p && p.title };
    }
    const host = el('div', { class: 'gchoose', id: 'choose' }); let tell = () => { };
    const placeBtn = el('button', { type: 'button', class: 'inp sel pick', id: 'c-place' });
    const picker = place ? placeList({ id: 'c-place', value: () => st.place, btn: placeBtn, onpick: v => { st.place = v; store.set('place', v); go(); } }) : null;
    const note = el('span', { class: 'gfnote' });
    const rows = options.map((o, i) => el('div', { class: 'gline' }, el('span', { class: 'lb' }, o.name), el('div', { class: 'gopts', role: 'group', 'aria-label': o.name })));
    if (options.length) host.append(...rows);
    if (place) host.append(el('div', { class: 'gline' }, el('span', { class: 'lb' }, T.ships), el('div', { class: 'gplace' }, picker, note)));
    function draw() {
      const v = view();
      options.forEach((o, i) => $('.gopts', rows[i]).replaceChildren(...o.values.map((x, k) => {
        const l = among(i, k + 1), off = !l.length, out = !off && l.every(outOf);
        return el('button', { type: 'button', class: 'gsel' + (st.picks[i] === k + 1 ? ' on' : '') + (off || out ? ' nil' : ''), 'aria-pressed': st.picks[i] === k + 1, disabled: off || out, title: out ? S.soldOut : null, onclick: () => { st.picks[i] = st.picks[i] === k + 1 && o.values.length > 1 ? 0 : k + 1; go(); } }, x);
      })));
      if (place) {
        placeBtn.textContent = st.place ? A.placeName(st.place) : T.pickPlace; placeBtn.classList.toggle('unset', !st.place);
        note.textContent = !st.place ? '' : v.refused ? (v.ask ? T.askFirst : T.notThere) : v.freight ? [v.freight.postage === '0' ? T.free : T.incl(num(v.freight.postage)), it.duty && landOf(st.place) !== landOf(it.shipFrom || (it.source ? 'CN' : null)) /* 代购自国内平台的不写发货地，就是从中国境内寄出 */ ? (it.duty === 'paid' ? T.dutyIn : T.dutyShort) : null].filter(Boolean).join(S.sep) : ''; note.classList.toggle('no', v.refused);
      }
    }
    function go() {
      const on = document.activeElement, row_ = rows.findIndex(r => r.contains(on)), at = row_ < 0 ? -1 : [...$('.gopts', rows[row_]).children].indexOf(on);
      draw(); if (at >= 0) $('.gopts', rows[row_]).children[at].focus({ preventScroll: true }); tell(view());
    }
    draw();
    return { el: host, any: options.length > 0 || place, view, place, on(f) { tell = f; }, focus() { const v = view(); const t = v.need === 'place' ? placeBtn : $('.gopts button:not(:disabled)', rows[st.picks.findIndex(x => !x)] || host); if (t) { t.scrollIntoView({ behavior: 'smooth', block: 'center' }); t.focus({ preventScroll: true }); host.classList.remove('call'); void host.offsetWidth; host.classList.add('call'); if (t === placeBtn) setTimeout(() => { if (placeBtn.getAttribute('aria-expanded') !== 'true') placeBtn.click(); }); /* 等这一次点击走完：选单见到外面的点击会收起 */ } } };
  }
  /* 寄往哪里、运费多少：商品页「交付」一节的几行 */
  function freightRows(it) {
    const seen = new Map(); (partsOf(it) || [it]).forEach(p => { if (p.freight) seen.set(p.freight.postage + '|' + p.freight.serves.join(' '), p.freight); });
    return { list: [...seen.values()].map(f => [placesWord(f.serves, 6), f.postage === '0' ? T.free : `${num(f.postage)} USDC`]), other: seen.size && it.elsewhere ? (it.elsewhere === 'ask' ? T.otherAsk : T.otherNo) : null };
  }

  const hex = b => [...new Uint8Array(b)].map(x => x.toString(16).padStart(2, '0')).join('');
  /* ---------- 商品包：服务器写好的，照它给的链接取回（package.rs） ---------- */
  const updates = () => !!A.CONF.eravonUpdate;
  const packsOf = l => Promise.all(l.map(async p => { const r = await fetch(new URL(p.url).pathname); if (!r.ok) throw new A.ApiError('E_HTTP', r.status); return { name: p.name, url: p.url, print: p.fingerprint, blob: new Blob([await r.arrayBuffer()], { type: 'application/zip' }) }; }));
  /* 一份草稿的第一行：名称、规格、含运费 */
  const partTitle = (title, values, postage) => title + (values.length ? ' · ' + values.join(' / ') : '') + (postage !== '0' ? (EN ? ` · incl. freight ${postage} USDC` : ` · 含运费 ${postage} USDC`) : '');

  A.gd = { dutyNote, dutySaid, NOD, tierRow, readTiers, badTiers, templates, setTemplates, templateSheet, templatesBox, bare, shipIn, shipOut, T, CONFIRM, reach, spanAt, nearBy, nearNote, landOf, centersP, windowFor, publicTerms, timed, noteOf, plainNote, pubBox, splitNote, BACK, backRows, backView, backWord, textsOf, openRaw, claimFacts, ladderOf, UNIT, unitOf, unitWord, MONEY, units, usdc, plus, EVERY, placeWord, placesWord, fit, placeList, freightEditor, variantEditor, digitalFields, lawLang, termsSheet, termsBox, ownNote, partsOf, optOf, chooser, freightRows, needsPlace, packsOf, updates, partTitle };
})();
