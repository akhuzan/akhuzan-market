/* 圣山市场 · 求购：买家公开写下想买的，卖家浏览、报价、发商品、问一句；报价只有买家看得到，买家选中后那一家才上链。
   在 goods.js 之后、pages2.js 之前载入。服务器那一半在 wants.rs；字卡在 cards.js，只有发布页载入。 */
(function () {
  'use strict';
  const A = window.AM;
  const { $, $$, el, icon, ICON, S, B, PAGE, ZONE, EN, L, qs, store, num, short, toast, fmtTime, sheetOf, emptyState, avatarOf, segOf } = A;
  const T = A.words({ en: {
    t: 'Wanted', mineT: 'My requests', post: 'Post a request', edit: 'Edit request', postP: 'Say what you want and let shops name a price', noHit: 'Post a request and let shops name a price.', wantIt: q => `Request “${q}”`,
    search: 'Search requests', count: n => n === 1 ? '1 request' : `${n} requests`, all: 'All', myBids: 'My prices', saved: 'Saved requests', reach: 'Only where I ship', rec: 'For you', latest: 'Newest', budget: 'Budget', anyPlace: 'All countries and regions', anyKind: 'Goods and digital', goods: 'Goods', digital: 'Digital', least: 'Lowest budget',
    ask: 'Shops name a price', incl: 'with freight', qty: n => n === 1 ? '1 piece' : `${n} pieces`, within: n => `within ${n} days`, bids: n => n ? (n === 1 ? '1 price so far' : `${n} prices so far`) : 'No prices yet', left: n => n === 1 ? '1 day left' : `${n} days left`, today: 'ends today',
    cond: { any: 'New or used', new: 'New only', used: 'Used is fine' }, condShort: { new: 'new', used: 'used' }, exact: 'This one only', similar: 'Something similar is fine', dealt: 'Has bought here before', fresh: 'No purchases here yet',
    k: { qty: 'Quantity', within: 'Arrive by', cond: 'Condition', match: 'Model', proofs: 'Proofs asked for', buyer: 'Buyer', note: 'Details', links: 'Reference links', kind: 'Delivery' }, withinV: n => `within ${n} days of payment`, digitalV: 'As files or text',
    bid: 'Name a price', bidAgain: 'Change price', sendItem: 'Send my item', askQ: 'Ask', bidNote: 'Only the buyer sees your price.', full: 'This request has all the prices it can take.', gone: 'This request is not public', own: 'This is your own request', manage: 'Manage', goBid: 'Name a price as a seller', goBidP: 'Only this buyer sees the price.', others: 'All requests',
    needKey: 'Link your shop’s Eravon address to name a price.', needTerms: 'Set your return policy to name a price.', link: 'Link address', setTerms: 'Set return policy',
    price: 'Goods', freight: 'Freight', days: 'Days to arrive', valid: 'Price stands for', day: 'days', bidWords: 'Notes', bidPh: 'Condition, what comes with it', pics: 'Photos', opt: 'Optional', send: 'Send to buyer', sent: 'Sent to the buyer', over: b => `Above the budget of ${b} USDC`,
    ePrice: 'Enter a price with at most two decimals.', eFreight: 'Enter the freight; 0 if it is free.', eDays: 'Enter 1 to 365 days.', eValid: 'Enter 1 to 30 days.', eTimes: 'You have changed this price ten times.', noItems: 'No item of yours ships there', pickItem: 'Choose an item', askPh: 'What size do you need?', askHint: 'One message until the buyer answers.', wait: 'You can write again once the buyer answers.',
    st: { live: 'Public', pending: 'In review', rejected: 'Not approved', found: 'Found', withdrawn: 'Taken down', expired: 'Expired' }, bst: { waiting: 'Waiting for the buyer', picked: 'Picked', over: 'Over', expired: 'Price expired', ordered: 'Paid · in progress', done: 'Completed', withdrawn: 'Withdrawn' },
    none: 'No requests yet', noneMine: 'You have no requests', noneBids: 'You have not named a price yet', noneSaved: 'Nothing saved', noMatch: 'No request matches', offers: n => n === 1 ? '1 price' : `${n} prices`, byPrice: 'Total', byDays: 'Arrival', noOffers: 'No prices yet', toAgent: 'Send it to a buying agent',
    record: (n, d) => `${n} completed · ${d ? (d === 1 ? '1 dispute' : `${d} disputes`) : 'no disputes'}`, newShop: 'No orders here yet', free: 'free shipping', arrive: n => n === 1 ? '1 day' : `${n} days`, chat: 'Chat', pick: 'Choose', buy: 'Go to item', ofShop: 'An item in this shop', until: d => `Stands until ${d}`, gonePrice: 'Expired', changed: 'Changed',
    pickT: n => `Choose ${n}?`, pickP: 'The shop publishes this price in Eravon; you then pay in the conversation. Your request comes down, and you can put it up again at any time.', picked: 'Chosen · waiting for the shop to publish', ready: 'Published · ready to pay', openChat: 'Open conversation',
    take: 'Take down', editB: 'Edit', view: 'Public page', moveL: 'Move left', found: 'Mark as found', reopen: 'Put up again', reopened: 'Public again for 30 days', taken: 'Taken down', marked: 'Marked as found', why: 'Reason', more: 'More',
    f: { what: 'What do you want?', whatPh: '87-key mechanical keyboard, brown switches', links: 'Reference links', linksMax: 'Optional, up to 10', linkPh: 'Paste an item link or shared text', add: 'Add', place: 'Country or region', placePick: 'Choose', placeHint: 'Your full address goes to the shop only after you pay.', budget: 'Budget', askShops: 'Let shops name a price', note: 'Details', notePh: 'Size, colour, what will not do', more: 'More conditions', moreP: 'Quantity, arrival, condition, model, proofs', qty: 'Quantity', within: 'Days to arrive', withinPh: 'Any', cond: 'Condition', match: 'Model', proofs: 'Proofs', go: 'Post', save: 'Save', hint: 'It goes public after review and comes down after 30 days. Your name stays private; until you order, a shop sees only the last four characters of your account address.', noShip: 'No shipping',
      photo: 'Upload', card: 'Make a card', mixed: 'Optional, up to 9', eWhat: 'Say what you want, up to 60 characters.', ePlace: 'Choose a country or region.', eBudget: 'Enter a budget, or let shops name a price.', eQty: 'Enter 1 to 999.', eWithin: 'Enter 1 to 365 days.', eLink: 'No link found in that text.', eMany: n => `At most ${n} requests can be up at once. Take one down first.`, done: 'Sent for review', saved: 'Saved', ePic: 'One photo cannot be read. Choose another.', login: 'Sign in to post a request.' },
    c: { card: 'Price', total: 'Total', goods: 'Goods', freight: 'Freight', arrive: 'Arrives in', note: 'Notes', until: 'Stands until', waitS: 'Waiting for the buyer to choose', waitB: 'Not chosen yet', old: 'Replaced by a newer price', gone: 'Withdrawn', other: 'The buyer stopped looking or chose another', publish: 'Publish in Eravon', pubHint: 'The buyer pays once it is published.', pickedB: 'You chose this price', pickedS: 'Chosen by the buyer', posted: 'Published', agreed: 'Price you chose', buyer: 'Buyer', head: 'Request' },
    next: 'Next', p: { t: 'Publish the price', cat: 'Category', catPick: 'Choose a category', eCat: 'Choose a category.', from: 'Ships from', net: 'Network', desc: 'Description', hint: 'Price, freight and time are those the buyer chose.' }, withdraw: 'Withdraw price', withdrawn: 'Price withdrawn',
  }, zh: {
    t: '求购', mineT: '我的求购', post: '发布求购', edit: '修改求购', postP: '写下想买的，让卖家来报价', noHit: '发布求购，让卖家来报价。', wantIt: q => `求购「${q}」`,
    search: '搜索求购', count: n => `${n} 条`, all: '全部', myBids: '我的报价', saved: '收藏的求购', reach: '只看我能寄到的', rec: '推荐', latest: '最新', budget: '预算', anyPlace: '全部国家和地区', anyKind: '全部类型', goods: '实物', digital: '数字', least: '最低预算',
    ask: '请卖家报价', incl: '含运费', qty: n => `${n} 件`, within: n => `${n} 天内`, bids: n => n ? `${n} 家已报价` : '还没有报价', left: n => `剩 ${n} 天`, today: '今天截止',
    cond: { any: '全新、二手都行', new: '只要全新', used: '二手也行' }, condShort: { new: '全新', used: '二手' }, exact: '只要这一款', similar: '类似的也行', dealt: '在本站成交过', fresh: '还没有成交记录',
    k: { qty: '件数', within: '最晚收到', cond: '新旧', match: '款式', proofs: '要的凭证', buyer: '买家', note: '要求', links: '参考链接', kind: '交付方式' }, withinV: n => `付款后 ${n} 天内`, digitalV: '文件或文字',
    bid: '报价', bidAgain: '改报价', sendItem: '发我的商品', askQ: '问一句', bidNote: '你的报价只有买家看得到。', full: '这条求购的报价已满。', gone: '这条求购目前没有公开', own: '这是你的求购', manage: '管理', goBid: '去卖家区报价', goBidP: '报价只有这位买家看得到。', others: '全部求购',
    needKey: '绑定店铺的 Eravon 地址后才能报价。', needTerms: '设置退货条例后才能报价。', link: '绑定地址', setTerms: '设置退货条例',
    price: '商品价格', freight: '运费', days: '几天送到', valid: '报价有效', day: '天', bidWords: '说明', bidPh: '成色、附带的东西', pics: '图片', opt: '选填', send: '发给买家', sent: '已发给买家', over: b => `高于预算 ${b} USDC`,
    ePrice: '请填写价格，最多两位小数。', eFreight: '请填写运费，包邮填 0。', eDays: '请填写 1 到 365 天。', eValid: '请填写 1 到 30 天。', eTimes: '这份报价已改过十次，不能再改。', noItems: '没有能寄到那里的在售商品', pickItem: '选择商品', askPh: '要多大的尺寸？', askHint: '买家回复前只能发一条。', wait: '买家回复后才能继续发。',
    st: { live: '已公开', pending: '审核中', rejected: '未通过', found: '已找到', withdrawn: '已撤下', expired: '已过期' }, bst: { waiting: '等买家选', picked: '买家选了你', over: '已结束', expired: '报价已过期', ordered: '已付款 · 进行中', done: '已成交', withdrawn: '已撤回' },
    none: '还没有求购', noneMine: '还没有发布过求购', noneBids: '还没有报过价', noneSaved: '还没有收藏', noMatch: '没有符合条件的求购', offers: n => `${n} 家报价`, byPrice: '总价', byDays: '到货', noOffers: '还没有报价', toAgent: '改发给代购',
    record: (n, d) => `成交 ${n} 单 · ${d ? `争议 ${d} 次` : '无争议'}`, newShop: '还没有成交记录', free: '包邮', arrive: n => `${n} 天`, chat: '聊一聊', pick: '选这家', buy: '去购买', ofShop: '店里现有的商品', until: d => `有效至 ${d}`, gonePrice: '已过期', changed: '已改价',
    pickT: n => `选${n}？`, pickP: '卖家会在 Eravon 中发布这份报价，之后你在会话里付款。求购随之撤下，随时可以重新公开。', picked: '已选中 · 等卖家发布', ready: '已发布 · 可以付款', openChat: '打开会话',
    take: '撤下', editB: '修改', view: '公开页', moveL: '左移一位', found: '标为已找到', reopen: '重新公开', reopened: '已重新公开 30 天', taken: '已撤下', marked: '已标为已找到', why: '原因', more: '更多',
    f: { what: '想买什么', whatPh: '87 键机械键盘 茶轴', links: '参考链接', linksMax: '选填，最多 10 条', linkPh: '粘贴商品链接或分享文字', add: '添加', place: '国家或地区', placePick: '选择国家或地区', placeHint: '详细地址付款后才发给卖家。', budget: '预算', askShops: '请卖家报价', note: '要求', notePh: '尺寸、颜色、不能接受的', more: '更多条件', moreP: '件数、最晚收到、新旧、款式、凭证', qty: '件数', within: '几天内收到', withinPh: '不限', cond: '新旧', match: '款式', proofs: '要的凭证', go: '发布求购', save: '保存', hint: '审核通过后公开，30 天后自动下架。你的名字不公开，下单前卖家只看到账号地址的末四位。', noShip: '不用寄送',
      photo: '传图片', card: '做字卡', mixed: '选填，最多 9 张', eWhat: '请写想买什么，最多 60 个字。', ePlace: '请选择国家或地区。', eBudget: '请填写预算，或选「请卖家报价」。', eQty: '请填写 1 到 999。', eWithin: '请填写 1 到 365 天。', eLink: '没有找到链接。', eMany: n => `最多同时公开 ${n} 条。请先撤下一条。`, done: '已提交审核', saved: '已保存', ePic: '有一张图片无法读取。请更换。', login: '登录后发布求购。' },
    c: { card: '报价', total: '共', goods: '商品', freight: '运费', arrive: '到货', note: '说明', until: '有效至', waitS: '等买家选', waitB: '尚未选中', old: '已有更新的报价', gone: '已撤回', other: '买家已不再求购，或选了别家', publish: '在 Eravon 中发布报价', pubHint: '发布后买家就能付款。', pickedB: '你选了这份报价', pickedS: '买家已选中', posted: '已发布', agreed: '选中时的价格', buyer: '买家', head: '求购' },
    next: '下一步', p: { t: '发布报价', cat: '分类', catPick: '选择分类', eCat: '请选择分类。', from: '发货地', net: '网络', desc: '商品描述', hint: '价格、运费与时间照买家选中的报价。' }, withdraw: '撤回报价', withdrawn: '已撤回报价',
  } }, 'wants');
  const F = T.f, DAY = 86400e3, MONEY = /^\d{1,9}(\.\d{1,2})?$/;
  const errBox = () => el('div', { class: 'err', role: 'alert' });
  const said = (box, m) => { box.textContent = m || ''; box.classList.toggle('on', !!m); return !!m; };
  const picOf = (w, size = 480) => w.images[0] ? el('img', { src: A.img(w.images[0], size), alt: '', loading: 'lazy', decoding: 'async', width: w.images[0].w, height: w.images[0].h }) : null;
  /* 与发布时选的说法一致：中国写「中国境内」 */
  const spot = c => c === 'CN' ? A.pl.T.home : A.gd.placeWord(c);
  const place = w => w.digital ? T.digital : spot(w.country);
  const leftOf = w => { const n = Math.ceil((Date.parse(w.until) - Date.now()) / DAY); return n > 1 ? T.left(n) : T.today; };
  const thing = w => w.images[0] ? picOf(w) : el('div', { class: 'wtext' }, el('span', { dir: 'auto' }, w.title));
  const facts = w => [place(w), T.qty(w.qty), w.within ? T.within(w.within) : T.condShort[w.condition]].filter(Boolean).join(S.sep);
  const priceEl = w => el('div', { class: 'price' }, w.budget ? [el('span', { class: 'bud' }, T.budget), el('b', {}, num(w.budget)), el('small', {}, 'USDC')] : el('b', { class: 'ask' }, T.ask));

  /* ---------- 收藏：记在账号上 ---------- */
  const marks = () => (A.REC && A.REC.wants) || [];
  function heart(w, big) {
    const b = el('button', { type: 'button', class: big ? 'wact' : 'fav', id: big ? 'w-fav' : null, 'aria-label': big ? null : S.fav, html: big ? null : ICON.heart, onclick: async e => {
      e.preventDefault(); e.stopPropagation();
      if (!A.session.token) return A.openLogin(() => location.reload());
      const on = !marks().includes(w.id);
      try { const r = await A.api(on ? 'PUT' : 'DELETE', '/me/want/' + encodeURIComponent(w.id)); if (A.REC) A.REC.wants = r.wants; paint(); toast(on ? S.favOn : S.favOff); } catch (x) { toast(S.netErr); }
    } });
    const paint = () => { const on = marks().includes(w.id); b.classList.toggle('on', on); b.setAttribute('aria-pressed', on); if (big) b.replaceChildren(icon('heart', 16), on ? S.favOn : S.fav); };
    paint(); return b;
  }

  /* 两区各有一页：买家区的看得到、发得出，报价在卖家区 */
  const BUYER = ZONE === 'buyer', pageOf = w => (BUYER ? 'wants.html?id=' : 'want.html?id=') + w.id, HOME = BUYER ? 'wants.html' : 'seller.html';
  function card(w, tag) {
    return el('a', { class: 'card rise want', href: pageOf(w), 'data-want': w.id },
      el('div', { class: 'ph' }, thing(w), tag ? el('span', { class: 'wtag' }, tag) : null),
      el('div', { class: 'body' }, el('h3', { dir: 'auto' }, w.title), el('div', { class: 'pr' }, priceEl(w), BUYER ? null : heart(w)),
        el('div', { class: 'terms' }, facts(w)), el('div', { class: 'who' }, `${T.bids(w.bids)}${S.sep}${leftOf(w)}`)));
  }

  /* 这家店寄得到哪些地方：默认条款模板里写的，加上在售商品写的。都没有时不替它筛 */
  function reachOf() {
    const acct = A.session.account; if (!acct) return null;
    const out = new Set(), t = A.gd.templates().find(x => x.default) || null;
    for (const s of (t && t.shipping) || []) s.to.forEach(p => out.add(p));
    for (const it of A.CAT.items.filter(i => (acct.sellers || []).includes(i.seller))) for (const p of it.parts && it.parts.length ? it.parts : [it]) ((p.freight && p.freight.serves) || []).forEach(x => out.add(x));
    return out.size ? out : null;
  }
  const fits = (set, w) => w.digital || set.has('*') || set.has(w.country) || [...set].some(p => p.split('-')[0] === w.country);

  /* ---------- 求购页：两区同一页；买家区多「发布求购」与「我的求购」，不按寄送范围筛 ---------- */
  async function pageBoard() {
    const box = $('#wants'), old = (qs.get('k') || '').toLowerCase();
    /* 「商品」页的旧地址都带着卖家地址 */
    if (old) return location.replace('seller-items.html' + location.search + location.hash);
    const host = el('div', { class: 'feed' }); box.replaceChildren(host); A.skeleton(host);
    let all = [], mine = null;
    try { await A.loadCatalog(); await A.me(); all = (await A.api('GET', '/wants')).wants; } catch (e) { return box.replaceChildren(emptyState(S.netErr, null, el('button', { type: 'button', class: 'btn', onclick: () => location.reload() }, S.retry))); }
    const acct = A.session.account, reach = BUYER ? null : reachOf();
    /* v：从「我的」进来的两份清单，我的报价与收藏；平时是全部 */
    const v = !BUYER && ['mine', 'saved'].includes(qs.get('v')) ? qs.get('v') : '', st = { q: qs.get('q') || '', to: qs.get('to') || '', min: qs.get('min') || '', kind: qs.get('kind') || '', sort: qs.get('sort') === 'latest' ? 'latest' : 'rec', reach: !!reach && store.get('wantReach', true) };
    if (v && !acct) return box.replaceChildren(emptyState(S.needLoginSeller, null, el('button', { type: 'button', class: 'btn primary', onclick: () => A.openLogin(() => location.reload()) }, S.login)));
    if (v === 'mine') try { mine = (await A.api('GET', '/me/bids')).bids; } catch (e) { return box.replaceChildren(emptyState(S.netErr)); }
    if (acct) await A.syncRecords();
    const cnt = el('span', { class: 'cnt' });
    if (v) {
      const title = v === 'mine' ? T.myBids : T.saved, l = v === 'mine' ? mine : marks().map(id => ({ want: all.find(w => w.id === id) })).filter(x => x.want); document.title = title;
      cnt.textContent = T.count(l.length); host.replaceChildren(...l.map(x => card(x.want, x.state ? T.bst[x.state] : null))); if (!l.length) host.append(emptyState(v === 'mine' ? T.noneBids : T.noneSaved, null, el('a', { class: 'btn', href: 'seller.html' }, T.t)));
      return box.replaceChildren(el('a', { class: 'acctup wback', href: 'seller-shop.html' }, icon('left', 16), S.acctMenu), el('div', { class: 'lhead wlh' }, el('h1', {}, title), cnt), host);
    }
    const q = el('input', { class: 'inp', id: 'w-q', type: 'search', placeholder: T.search, 'aria-label': T.search, value: st.q, enterkeyhint: 'search' });
    let timer; q.addEventListener('input', () => { clearTimeout(timer); timer = setTimeout(() => { st.q = q.value.trim(); draw(); }, 200); });
    const head = el('div', { class: 'lhead wtop' }, el('h1', {}, T.t), cnt, BUYER ? el('div', { class: 'wown' }, el('a', { class: 'btn', id: 'w-mine', href: 'my-wants.html' }, T.mineT), el('a', { class: 'btn primary', id: 'w-post', href: 'want-new.html' }, icon('plus', 15), T.post)) : null), find = el('div', { class: 'wsearch' }, icon('search', 18), q);
    /* 一行：搜索、推荐与最新、筛选；手机上搜索独占一行。其余条件都收在筛选里 */
    const pick = (id, k, any, l) => el('select', { class: 'sel sm', id, 'aria-label': any, onchange: e => { st[k] = e.target.value; draw(); } }, el('option', { value: '' }, any), l.map(([x, t]) => el('option', { value: x, selected: x === st[k] }, t)));
    const panel = el('div', { class: 'wfilter', id: 'w-filter', hidden: true }, el('input', { class: 'inp sm', id: 'w-min', type: 'number', min: 0, inputmode: 'decimal', placeholder: T.least, 'aria-label': T.least, value: st.min, onchange: e => { st.min = e.target.value; draw(); } }),
      A.pl.placeBtn({ id: 'w-to', value: () => st.to, home: true, any: T.anyPlace, plain: true, onpick: c => { st.to = c; draw(); } }), pick('w-kind', 'kind', T.anyKind, [['goods', T.goods], ['digital', T.digital]]),
      reach ? el('label', { class: 'switch sm' }, el('input', { type: 'checkbox', role: 'switch', id: 'w-reach', checked: st.reach, onchange: e => { st.reach = e.target.checked; store.set('wantReach', st.reach); draw(); } }), el('span', { class: 'knob', 'aria-hidden': 'true' }), T.reach) : null);
    const fbtn = el('button', { type: 'button', class: 'fbtn', id: 'w-fbtn', 'aria-expanded': 'false', 'aria-controls': 'w-filter', onclick: () => { panel.hidden = !panel.hidden; fbtn.setAttribute('aria-expanded', !panel.hidden); fbtn.classList.toggle('on', !panel.hidden); } }, icon('filter'), el('span', {}, S.filter)), bar = el('div', { class: 'wone' }, find, fbtn);
    function draw() {
      const p = new URLSearchParams(); for (const k of ['q', 'to', 'min', 'kind']) if (st[k]) p.set(k, st[k]); if (st.sort !== 'rec') p.set('sort', st.sort);
      history.replaceState(null, '', location.pathname + (String(p) ? '?' + p : ''));
      const words = st.q.toLowerCase().split(/\s+/).filter(Boolean), at = w => Date.parse(w.at), like = w => -Math.min(w.bids, 10) * 0.4 - (Date.now() - at(w)) / DAY * 0.5;
      const l = all.filter(w => words.every(x => (w.title + ' ' + w.note).toLowerCase().includes(x)) && (!st.to || w.country === st.to) && (!st.kind || (st.kind === 'digital') === w.digital) && (!st.min || !w.budget || +w.budget >= +st.min) && (!st.reach || fits(reach, w))).sort((a, b) => (st.sort === 'latest' ? 0 : like(b) - like(a)) || at(b) - at(a));
      const seg = segOf([['rec', T.rec], ['latest', T.latest]], st.sort, k => { st.sort = k; draw(); }), was = $('.seg', bar); if (was) was.replaceWith(seg); else fbtn.before(seg);
      fbtn.classList.toggle('act', !!(st.to || st.min || st.kind || st.reach)); cnt.textContent = T.count(l.length); host.replaceChildren(...l.map(w => card(w)));
      if (!l.length) host.append(emptyState(all.length ? T.noMatch : T.none, null, all.length && st.reach ? el('button', { type: 'button', class: 'btn', onclick: () => { $('#w-reach').click(); } }, T.all) : null));
    }
    box.replaceChildren(head, bar, panel, host); draw();
    document.addEventListener('visibilitychange', async () => { if (document.hidden) return; try { all = (await A.api('GET', '/wants')).wants; draw(); } catch (e) { } });
  }

  /* ---------- 图片：上传的照片与字卡混着放，拖动不需要，左移一位就够 ---------- */
  function pictures({ max = 9, cards = false, was = [] }) {
    const list = was.map(i => ({ sha: i.sha256, url: A.img(i, 480), w: i.w, h: i.h, up: true })), wrap = el('div', { class: 'wpics' }), err = errBox();
    const input = el('input', { type: 'file', accept: 'image/*', multiple: max > 1, hidden: true });
    input.onchange = async () => { said(err); for (const f of [...input.files]) { if (list.length >= max) break; try { const im = await A.shrink(f); if (!list.some(x => x.sha === im.sha)) list.push(im); } catch (e) { said(err, F.ePic); } } input.value = ''; draw(); };
    const move = (i, d) => { const j = i + d; if (j < 0 || j >= list.length) return; [list[i], list[j]] = [list[j], list[i]]; draw(); };
    function draw() {
      wrap.replaceChildren(...list.map((im, i) => el('div', { class: 'thumb' }, el('img', { src: im.url, alt: '' }), i === 0 && max > 1 ? el('span', { class: 'cover' }, S.cover) : null,
        el('button', { type: 'button', class: 'x', 'aria-label': S.remove, html: ICON.x, onclick: () => { list.splice(i, 1); draw(); } }),
        i > 0 ? el('button', { type: 'button', class: 'mv', 'aria-label': T.moveL, html: ICON.left, onclick: () => move(i, -1) }) : null)),
        list.length < max ? el('label', { class: 'addimg', id: 'w-photo' }, input, icon('pic', 22), F.photo) : '',
        cards && list.length < max ? el('button', { type: 'button', class: 'addimg', id: 'w-card', onclick: () => A.cards.open(cards(), im => { list.push(im); draw(); }) }, el('b', { class: 'zi', 'aria-hidden': 'true' }, EN ? 'Aa' : '字'), F.card) : '');
      wrap.dispatchEvent(new Event('change', { bubbles: true }));
    }
    draw();
    return { el: el('div', {}, wrap, err), list, async up() { for (const im of list) { if (im.up) continue; const r = await A.api('POST', '/images', im.u8, 'image/jpeg'); if (r.sha256 !== im.sha) throw new A.ApiError('E_FORM', 400); im.up = true; } return list.map(i => i.sha); } };
  }

  /* ---------- 卖家的三件事 ---------- */
  const field = (label, x, { unit, opt, hint } = {}) => el('div', { class: 'f' }, el('div', { class: 'lab' }, el('label', { for: x.id }, label), opt ? el('small', {}, opt) : null), unit ? el('div', { class: 'unit' }, x, el('em', {}, unit)) : x, hint ? el('p', { class: 'hint' }, hint) : null);
  const inp = (id, value, mode, more) => el('input', Object.assign({ class: 'inp', id, value: value == null ? '' : value, inputmode: mode }, more));
  const about = w => el('div', { class: 'wabout' }, el('span', { class: 'wph' }, thing(w)), el('div', {}, el('b', { dir: 'auto' }, w.title), el('small', {}, `${w.budget ? `${T.budget} ${num(w.budget)} USDC` : T.ask}${S.sep}${place(w)}`)));
  const failed = e => e.code === 'E_WAIT' ? T.wait : e.code === 'E_FULL' ? T.full : e.code === 'E_RATE' ? (/ten|10 times/.test(e.message || '') ? T.eTimes : S.rate) : e.code === 'E_FORM' && /no longer up/.test(e.message || '') ? T.gone : S.netErr;

  function bidSheet(w, was, done) {
    const own = was && !was.item ? was : null, price = inp('b-price', own && own.goods, 'decimal'), freight = inp('b-freight', own && own.freight, 'decimal'), days = inp('b-days', own && own.days, 'numeric'), valid = inp('b-valid', own ? Math.min(30, Math.max(1, Math.round((Date.parse(own.until) - Date.parse(own.at)) / DAY))) : 7, 'numeric');
    const note = el('textarea', { class: 'ta sm', id: 'b-note', maxlength: 300, placeholder: T.bidPh }); note.value = own ? own.note : '';
    const pics = pictures({ max: 9, was: own ? own.pictures.map(s => ({ sha256: s })) : [] }), err = errBox(), over = el('p', { class: 'hint warn', id: 'b-over', hidden: true });
    const sum = () => { const p = price.value.trim(), f = freight.value.trim() || '0', t = MONEY.test(p) && MONEY.test(f) ? +p + +f : 0; over.hidden = !(w.budget && t > +w.budget); over.textContent = w.budget ? T.over(num(w.budget)) : ''; };
    [price, freight].forEach(x => x.addEventListener('input', sum));
    const go = el('button', { type: 'button', class: 'btn primary', id: 'b-go', onclick: async () => {
      const p = price.value.trim(), f = w.digital ? '0' : freight.value.trim(), d = +days.value, v = +valid.value, whole = (n, a, b) => Number.isInteger(n) && n >= a && n <= b;
      if (said(err, !MONEY.test(p) || !(+p > 0) ? T.ePrice : !MONEY.test(f) ? T.eFreight : !whole(d, 1, 365) ? T.eDays : !whole(v, 1, 30) ? T.eValid : '')) return;
      go.disabled = true;
      try { const r = await A.api('PUT', `/wants/${w.id}/bid`, { price: p, freight: f, days: d, valid: v, note: note.value.trim(), pictures: await pics.up() }); sh.close(); toast(T.sent); done(r); } catch (e) { go.disabled = false; said(err, failed(e)); }
    } }, T.send);
    const sh = sheetOf(own ? T.bidAgain : T.bid, el('div', { class: 'form gtform', id: 'bidform' }, about(w), el('div', { class: 'grid2' }, field(T.price, price, { unit: 'USDC' }), w.digital ? null : field(T.freight, freight, { unit: 'USDC' }), field(T.days, days, { unit: T.day }), field(T.valid, valid, { unit: T.day })), over,
      field(T.bidWords, note, { opt: T.opt }), el('div', { class: 'f' }, el('div', { class: 'lab' }, el('span', {}, T.pics), el('small', {}, T.opt)), pics.el), el('p', { class: 'hint' }, T.bidNote), err), go);
    sum();
  }
  function itemSheet(w, done) {
    const acct = A.session.account, l = A.CAT.items.filter(i => (acct.sellers || []).includes(i.seller) && !A.soldOut(i)).map(i => ({ i, at: w.digital ? A.priceSpan(i) : A.gd.reach(i, w.country) === 1 ? A.gd.spanAt(i, w.country) || A.priceSpan(i) : null })).filter(x => x.at);
    const err = errBox();
    const sh = sheetOf(T.pickItem, el('div', { class: 'form' }, about(w), l.length ? el('div', { class: 'witems' }, l.map(({ i, at }) => el('button', { type: 'button', class: 'witem', 'data-item': i.id, onclick: async e => {
      e.currentTarget.disabled = true; try { const r = await A.api('PUT', `/wants/${w.id}/bid`, { item: i.id }); sh.close(); toast(T.sent); done(r); } catch (x) { e.target.closest('button').disabled = false; said(err, failed(x)); }
    } }, el('span', { class: 'wph' }, i.images[0] ? el('img', { src: A.img(i.images[0], 480), alt: '' }) : null), el('span', { class: 'm' }, el('b', {}, L(i, 'title')), el('small', {}, `${num(+(at.from * w.qty).toFixed(2))} USDC${w.qty > 1 ? S.sep + T.qty(w.qty) : ''}`)), icon('right', 15)))) : el('div', { class: 'empty-s' }, T.noItems), err));
  }
  function askSheet(w, done) {
    const ta = el('textarea', { class: 'ta sm', id: 'a-text', maxlength: 1000, placeholder: T.askPh }), err = errBox();
    const go = el('button', { type: 'button', class: 'btn primary', id: 'a-go', onclick: async () => {
      const text = ta.value.trim(); if (!text) return ta.focus(); go.disabled = true;
      try { const r = await A.api('POST', `/wants/${w.id}/ask`, { text }); sh.close(); toast(T.sent); done(r); } catch (e) { go.disabled = false; said(err, failed(e)); }
    } }, S.send);
    const sh = sheetOf(T.askQ, el('div', { class: 'form' }, about(w), ta, el('p', { class: 'hint' }, T.askHint), err), go); ta.focus();
  }

  /* ---------- 求购详情 ---------- */
  async function pageWant() {
    const box = $('#want') || $('#wants'), id = qs.get('id') || '';
    let d; try { await A.loadCatalog(); await A.me(); d = await A.api('GET', '/wants/' + encodeURIComponent(id)); if (A.session.account) await A.syncRecords(); } catch (e) { return box.replaceChildren(emptyState(e.code === 'E_NOT_FOUND' ? T.gone : S.netErr, null, el('a', { class: 'btn', href: HOME }, T.t))); }
    const w = d.want, acct = A.session.account, tr = A.tr.session('w' + w.id, () => w.lang);
    document.title = `${T.t} · ${w.title}`;
    const chat = r => { location.href = 'seller-messages.html#c=' + r.conversation; };
    const row = (k, v) => v ? el('div', { class: 'row' }, el('span', { class: 'k' }, k), el('span', { class: 'v' }, v)) : null;
    const live = w.state === 'live', mine = d.mine;
    /* 能不能报价：先登录，再有卖家地址，再有退货条例（数字交付的不要） */
    const gate = !acct ? null : !(acct.sellers || []).length ? [T.needKey, 'seller-shop.html#account', T.link] : !w.digital && !A.gd.timed(acct.terms) ? [T.needTerms, 'seller-shop.html#terms', T.setTerms] : null;
    const act = f => () => { if (!acct) return A.openLogin(() => location.reload()); if (gate) { location.href = gate[1]; return; } f(); };
    const has = d.bid && !d.bid.item;
    const keys = () => [el('button', { type: 'button', class: 'btn primary', 'data-act': 'bid', onclick: act(() => bidSheet(w, d.bid, chat)) }, has ? T.bidAgain : T.bid), el('button', { type: 'button', class: 'btn', 'data-act': 'item', onclick: act(() => itemSheet(w, chat)) }, T.sendItem),
      d.conversation ? el('a', { class: 'btn', href: 'seller-messages.html#c=' + d.conversation }, T.openChat) : el('button', { type: 'button', class: 'btn', 'data-act': 'ask', onclick: act(() => askSheet(w, chat)) }, T.askQ)];
    const undo = el('button', { type: 'button', class: 'linkbtn', id: 'unbid', onclick: async () => { try { await A.api('DELETE', `/wants/${w.id}/bid`); toast(T.withdrawn); location.reload(); } catch (e) { toast(S.netErr); } } }, T.withdraw);
    const side = el('aside', { class: 'pcard wside' }, el('h2', {}, BUYER ? T.t : T.bid), el('p', { class: 'hint' }, `${T.bids(w.bids)}${live ? S.sep + leftOf(w) : ''}`),
      mine ? [el('p', {}, T.own), el('a', { class: 'btn primary', href: 'my-wants.html#w=' + w.id }, T.manage)] : BUYER ? [live ? null : el('p', { class: 'tag warm' }, T.st[w.state]), el('div', { class: 'wkeys' }, el('a', { class: 'btn primary', href: 'want-new.html' }, icon('plus', 15), T.post), live ? el('a', { class: 'btn', id: 'w-tobid', href: 'want.html?id=' + w.id }, T.goBid) : null), live ? el('p', { class: 'hint' }, T.goBidP) : null] : !live ? el('p', { class: 'tag warm' }, T.st[w.state]) : [
        d.bid ? el('div', { class: 'mybid' }, el('b', {}, `${num(d.bid.price)} USDC`), el('small', {}, d.bid.expired ? T.gonePrice : T.until(A.fmtDate(d.bid.until))), undo) : null,
        gate ? el('div', { class: 'wgate' }, el('p', {}, gate[0]), el('a', { class: 'btn primary sm', href: gate[1] }, gate[2])) : el('div', { class: 'wkeys' }, keys()), el('p', { class: 'hint' }, T.bidNote)]);
    box.replaceChildren(el('a', { class: 'acctup wback', href: HOME }, icon('left', 16), T.t), el('div', { class: 'wdet' },
      el('div', { class: 'wgal' }, w.images.length ? A.gallery(w.images) : el('div', { class: 'main' }, thing(w))),
      el('div', { class: 'wmain' }, el('h1', { dir: 'auto' }, w.title), tr ? tr.below(w.title + (w.note ? '\n' + w.note : '')) : null, el('div', { class: 'wprice' }, priceEl(w), w.budget ? el('small', { class: 'faint' }, w.digital ? '' : T.incl) : null), el('p', { class: 'wplace' }, icon(w.digital ? 'dl' : 'pin', 16), place(w)),
        el('div', { class: 'wkit' }, mine || BUYER ? null : heart(w, true), el('button', { type: 'button', class: 'wact', onclick: async () => { if (await A.copyText(location.href)) toast(S.linkCopied); } }, icon('link', 16), S.share), mine ? null : el('button', { type: 'button', class: 'wact', onclick: () => A.openReport('want', w.id) }, icon('flag', 16), S.report)),
        el('div', { class: 'box' }, row(T.k.qty, T.qty(w.qty)), row(T.k.within, w.within ? T.withinV(w.within) : null), w.digital ? row(T.k.kind, T.digitalV) : row(T.k.cond, T.cond[w.condition]), row(T.k.match, w.similar ? T.similar : T.exact), row(T.k.proofs, w.proofs.map(p => S.src.proof[p]).join(S.comma)), row(T.k.buyer, w.dealt ? T.dealt : T.fresh)),
        w.note ? [el('h2', {}, T.k.note), el('p', { class: 'wnote', dir: 'auto' }, w.note)] : null,
        w.links.length ? [el('h2', {}, T.k.links), el('div', { class: 'wlinks' }, w.links.map(l => el('a', { class: 'srclink', href: l.url, target: '_blank', rel: 'noopener noreferrer nofollow' }, icon('link', 15), `${A.platName(l.platform)}${S.sep}${A.hostOf(l.url)}`, icon('ext', 13))))] : null), side),
      live && !mine && !gate && !BUYER ? el('div', { class: 'buybar wantbar', id: 'wbar' }, keys().reverse()) : '');
  }

  /* ---------- 我的求购：买家 ---------- */
  async function pageMine() {
    const box = $('#mywants'); let l = [], max = 5, by = 'price';
    try { await A.loadCatalog(); } catch (e) { return box.replaceChildren(emptyState(S.netErr)); }
    const head = (up, href, t, ...more) => [el('a', { class: 'acctup wback', href }, icon('left', 16), up), el('div', { class: 'pagehead flat' }, el('h1', {}, t), more)];
    const newBtn = () => el('a', { class: 'btn primary sm', href: 'want-new.html' }, icon('plus', 15), T.post);
    if (!await A.me()) return box.replaceChildren(...head(S.acctMenu, 'me.html', T.mineT), emptyState(F.login, null, el('button', { type: 'button', class: 'btn primary', onclick: () => A.openLogin(() => location.reload()) }, S.login)));
    const load = async () => { const d = await A.api('GET', '/me/wants'); l = d.wants; max = d.max; };
    try { await load(); } catch (e) { return box.replaceChildren(emptyState(S.netErr)); }
    const at = () => { const m = /w=([\w-]+)/.exec(location.hash); return m ? l.find(w => w.id === m[1]) : null; };
    const act = async (w, what, ok) => { try { await A.api('POST', `/wants/${w.id}/state`, { do: what }); await load(); toast(ok); draw(); } catch (e) { toast(e.code === 'E_RATE' ? F.eMany(max) : S.netErr); } };
    const line = w => { const p = w.offers.find(o => o.picked); return w.state === 'found' ? (p ? (p.order ? T.bst[p.order === 'done' ? 'done' : 'ordered'] : p.posted ? T.ready : T.picked) : T.st.found) : w.state === 'live' ? leftOf(w) : w.state === 'expired' ? T.st.expired : fmtTime(w.at).slice(0, 10); };
    const rowOf = w => el('a', { class: 'wrow', href: '#w=' + w.id, 'data-want': w.id }, el('span', { class: 'wph' }, thing(w)), el('div', { class: 'm' }, el('b', { dir: 'auto' }, w.title), el('small', {}, `${w.budget ? `${T.budget} ${num(w.budget)} USDC` : T.ask}${S.sep}${place(w)}`), el('small', {}, line(w))),
      el('span', { class: 'tag ' + (w.state === 'live' && w.offers.length ? 'ok' : w.state === 'rejected' ? 'warm' : '') }, w.state === 'live' && w.offers.length ? T.offers(w.offers.length) : T.st[w.state]), icon('right', 15));
    const why = w => (w.codes || []).map(c => /^R\d+$/.test(c) ? S.rcR(c) : S.rc[c] || c).join(EN ? '; ' : '；') + (w.reviewNote ? ' · ' + w.reviewNote : '');
    function offer(w, o) {
      const p = { address: o.shop.address, nickname: o.shop.nickname || short(o.shop.address), avatar: o.shop.avatar ? A.ROOT + o.shop.avatar.replace(/^\//, '') : null }, bit = (k, v) => el('div', {}, el('span', {}, k), el('b', {}, v)), late = o.expired && !o.picked && !o.order;
      return el('article', { class: 'woffer' + (late ? ' off' : ''), 'data-ref': o.ref }, el('div', { class: 'hd' }, avatarOf(p, 'lg'), el('div', { class: 'm' }, el('b', {}, p.nickname), el('small', {}, o.completed || o.disputes ? T.record(o.completed, o.disputes) : T.newShop)), el('div', { class: 'tot' }, el('b', {}, num(o.price), el('i', {}, ' USDC')), el('small', {}, w.digital ? '' : +o.freight ? T.incl : T.free))),
        o.item ? el('div', { class: 'wabout' }, el('span', { class: 'wph' }, o.pictures[0] ? el('img', { src: A.imgSha(o.pictures[0], 480), alt: '' }) : null), el('div', {}, el('b', {}, o.itemTitle), el('small', {}, T.ofShop))) : el('div', { class: 'ln' }, bit(T.c.goods, num(o.goods)), w.digital ? null : bit(T.c.freight, num(o.freight)), bit(T.c.arrive, T.arrive(o.days))),
        o.note ? el('p', { dir: 'auto' }, o.note) : null, !o.item && o.pictures.length ? el('div', { class: 'wshots' }, o.pictures.map(s => el('button', { type: 'button', 'aria-label': T.pics, onclick: () => sheetOf(p.nickname, el('img', { class: 'wbig', src: A.imgSha(s, 960), alt: '' })) }, el('img', { src: A.imgSha(s, 480), alt: '', loading: 'lazy' })))) : null,
        el('div', { class: 'ks' }, el('small', { class: 'faint' }, o.order ? T.bst[o.order === 'done' ? 'done' : 'ordered'] : late ? T.gonePrice : o.picked ? (o.posted ? T.ready : T.picked) : [o.changed ? T.changed : '', o.item ? '' : T.until(A.fmtDate(o.until))].filter(Boolean).join(S.sep)), el('a', { class: 'btn sm', href: 'messages.html#c=' + o.conversation }, o.picked || o.order ? T.openChat : T.chat),
          o.item ? el('a', { class: 'btn sm primary', href: 'item.html?id=' + o.item }, T.buy) : w.state === 'live' && !late && !o.order ? el('button', { type: 'button', class: 'btn sm primary', 'data-pick': o.ref, onclick: () => pickSheet(w, o, p.nickname) }, T.pick) : null));
    }
    function draw() {
      const w = at(); document.title = w ? w.title : T.mineT;
      if (!w) return box.replaceChildren(...head(S.acctMenu, 'me.html', T.mineT, el('div', { class: 'wown' }, el('a', { class: 'btn sm', id: 'w-all', href: 'wants.html' }, T.others), newBtn())), l.length ? el('div', { class: 'wlist' }, l.map(rowOf)) : emptyState(T.noneMine, T.postP, newBtn()));
      const os = w.offers.slice().sort(by === 'price' ? (a, b) => a.price - b.price : (a, b) => (a.days || 999) - (b.days || 999)).sort((a, b) => b.picked - a.picked || a.expired - b.expired), btn = (t, f, cls = '') => el('button', { type: 'button', class: 'btn sm ' + cls, onclick: f }, t), up = w.state === 'live' || w.state === 'pending' || w.state === 'rejected';
      box.replaceChildren(el('a', { class: 'acctup wback', href: 'my-wants.html', onclick: e => { e.preventDefault(); history.pushState(null, '', location.pathname); draw(); } }, icon('left', 16), T.mineT),
        el('div', { class: 'wrow big' }, el('span', { class: 'wph' }, thing(w)), el('div', { class: 'm' }, el('b', { dir: 'auto' }, w.title), el('small', {}, `${w.budget ? `${T.budget} ${num(w.budget)} USDC` : T.ask}${S.sep}${place(w)}`), el('small', {}, line(w))), el('span', { class: 'tag ' + (w.state === 'live' ? 'ok' : w.state === 'rejected' ? 'warm' : '') }, T.st[w.state])),
        w.state === 'rejected' ? el('p', { class: 'hint warn' }, `${T.why}${EN ? ': ' : '：'}${why(w)}`) : null,
        el('div', { class: 'acts wacts2' }, up ? [el('a', { class: 'btn sm', href: 'want-new.html?edit=' + w.id }, T.editB), w.state === 'live' ? btn(T.found, () => act(w, 'found', T.marked)) : null, btn(T.take, () => act(w, 'withdraw', T.taken))] : [btn(T.reopen, () => act(w, 'reopen', T.reopened), 'primary'), w.state === 'found' && w.offers.some(o => o.picked && !o.order) ? btn(T.take, () => act(w, 'withdraw', T.taken)) : null], w.state === 'live' ? el('a', { class: 'btn sm', href: pageOf(w) }, T.view) : null),
        w.state === 'pending' || w.state === 'rejected' ? '' : el('section', { class: 'sec' }, el('div', { class: 'sechead' }, el('h2', {}, os.length ? T.offers(os.length) : T.noOffers), os.length > 1 ? segOf([['price', T.byPrice], ['days', T.byDays]], by, k => { by = k; draw(); }) : null),
          os.length ? el('div', { class: 'woffers' }, os.map(o => offer(w, o))) : w.state === 'live' && !w.digital ? el('a', { class: 'btn sm', href: 'agents.html?to=' + w.country }, T.toAgent) : null));
    }
    function pickSheet(w, o, name) {
      const err = errBox(), go = el('button', { type: 'button', class: 'btn primary', id: 'pick-go', onclick: async () => { go.disabled = true; try { const r = await A.api('POST', `/wants/${w.id}/pick`, { ref: o.ref }); location.href = 'messages.html#c=' + r.conversation; } catch (e) { go.disabled = false; said(err, S.netErr); await load().catch(() => { }); } } }, T.pick);
      sheetOf(T.pickT(name), el('div', { class: 'form' }, about(w), el('div', { class: 'box' }, [[T.c.total, `${num(o.price)} USDC`], [T.c.arrive, T.arrive(o.days)]].map(([k, v]) => el('div', { class: 'row' }, el('span', { class: 'k' }, k), el('span', { class: 'v' }, v)))), el('p', { class: 'hint' }, T.pickP), err), go);
    }
    addEventListener('hashchange', draw); addEventListener('popstate', draw); draw();
    /* 新报价自己出现 */
    setInterval(async () => { if (document.hidden || $('.mask')) return; const was = JSON.stringify(l); try { await load(); if (JSON.stringify(l) !== was) draw(); } catch (e) { } }, 8000);
  }

  /* ---------- 发布与修改 ---------- */
  async function pageNew() {
    const box = $('#wantnew'), edit = qs.get('edit'); let was = null;
    try { await A.loadCatalog(); await A.me(); } catch (e) { return box.replaceChildren(emptyState(S.netErr)); }
    if (edit) { try { was = (await A.api('GET', '/wants/' + encodeURIComponent(edit))).want; } catch (e) { return box.replaceChildren(emptyState(T.gone, null, el('a', { class: 'btn', href: 'my-wants.html' }, T.mineT))); } }
    /* 填到一半去登录，回来还在 */
    const kept = !was && A.draft.get('want') || {}, v = was ? { title: was.title, country: was.country, digital: was.digital, budget: was.budget || '', ask: !was.budget, qty: was.qty, within: was.within || '', condition: was.condition, similar: was.similar, proofs: was.proofs, links: was.links.map(l => l.url), note: was.note }
      : Object.assign({ title: (qs.get('q') || '').slice(0, 60), country: (A.pl && A.pl.region.get()) || '', digital: false, budget: '', ask: false, qty: 1, within: '', condition: 'any', similar: false, proofs: [], links: [], note: '' }, kept);
    if (!was && qs.get('q')) v.title = qs.get('q').slice(0, 60); v.country = (v.country || '').split('-')[0]; const link0 = A.findLink(qs.get('u') || ''); if (link0 && !v.links.includes(link0)) v.links.push(link0);
    const title = inp('w-title', v.title, null, { maxlength: 60, placeholder: F.whatPh });
    const note = el('textarea', { class: 'ta sm', id: 'w-note', maxlength: 1000, placeholder: F.notePh }); note.value = v.note;
    const picker = A.pl.placeBtn({ id: 'w-place', value: () => v.country, home: true, any: F.placePick, plain: true, onpick: x => { v.country = x; keep(); $$('.err.on', box).forEach(e => said(e)); } });
    const budget = inp('w-budget', v.budget, 'decimal'), askBox = el('input', { type: 'checkbox', id: 'w-ask', checked: v.ask }), qty = inp('w-qty', v.qty, 'numeric'), within = inp('w-within', v.within, 'numeric', { placeholder: F.withinPh });
    const radio = (id, l, cur, on) => { const s = segOf(l, cur, k => { on(k); $$('button', s).forEach((b, i) => { const y = l[i][0] === k; b.classList.toggle('on', y); b.setAttribute('aria-selected', y); }); keep(); }); s.id = id; return s; };
    const cond = radio('w-cond', [['any', T.cond.any], ['new', T.cond.new], ['used', T.cond.used]], v.condition, k => { v.condition = k; }), match = radio('w-match', [['no', T.exact], ['yes', T.similar]], v.similar ? 'yes' : 'no', k => { v.similar = k === 'yes'; });
    const proofs = el('div', { class: 'wproofs' }, ['waybill', 'invoice', 'serial', 'record'].map(p => el('label', { class: 'gchip' }, el('input', { type: 'checkbox', value: p, checked: v.proofs.includes(p) }), S.src.proof[p])));
    /* 参考链接：贴进来的整段分享文字，只取里面的链接 */
    const linkIn = inp('w-link', '', 'url', { placeholder: F.linkPh }), links = el('div', { class: 'wlinks edit' }), eLink = errBox();
    const paintL = () => { links.replaceChildren(...v.links.map((u, i) => el('div', { class: 'wlk' }, icon('link', 15), el('span', { dir: 'ltr' }, u), el('button', { type: 'button', class: 'mini', 'aria-label': S.remove, html: ICON.x, onclick: () => { v.links.splice(i, 1); paintL(); keep(); } })))); linkF.hidden = v.links.length >= 10; };
    const addL = () => { const t = linkIn.value.trim(); if (!t) return true; const u = A.findLink(t); if (said(eLink, u && u.length <= 300 ? '' : F.eLink)) return false; if (!v.links.includes(u)) v.links.push(u); linkIn.value = ''; paintL(); keep(); return true; };
    linkIn.addEventListener('paste', () => setTimeout(addL)); linkIn.addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); addL(); } });
    const linkF = el('div', { class: 'waddlink' }, linkIn, el('button', { type: 'button', class: 'btn', id: 'w-addlink', onclick: addL }, F.add));
    const read = () => ({ title: title.value.trim(), note: note.value.trim() });
    const pics = pictures({ max: 9, cards: read, was: was ? was.images : [] });
    const e = {}, errOf = k => (e[k] = errBox());
    const more = el('details', { class: 'wmore', open: !!was && (was.qty > 1 || was.within || was.condition !== 'any' || was.similar || was.proofs.length > 0) || null }, el('summary', {}, el('span', {}, el('b', {}, F.more), el('small', {}, F.moreP)), icon('down', 17)),
      el('div', { class: 'grid2' }, el('div', {}, field(F.qty, qty), errOf('qty')), el('div', {}, field(F.within, within, { unit: T.day }), errOf('within'))), el('div', { class: 'f shiponly' }, el('span', { class: 'lb' }, F.cond), cond), el('div', { class: 'f' }, el('span', { class: 'lb' }, F.match), match), el('div', { class: 'f' }, el('span', { class: 'lb' }, F.proofs), proofs));
    const noShip = el('input', { type: 'checkbox', id: 'w-digital', checked: v.digital }), placeF = el('div', { class: 'f' }, el('div', { class: 'lab' }, el('label', { for: 'w-place' }, F.place)), el('div', { class: 'wbud' }, picker, el('label', { class: 'gchip' }, noShip, F.noShip)), el('p', { class: 'hint shiponly' }, F.placeHint), errOf('place'));
    const err = errBox(), go = el('button', { type: 'button', class: 'btn primary', id: 'w-go', onclick: send }, was ? F.save : F.go);
    /* 文件或文字交付的：不用填地方，新旧也不问 */
    function sync() { v.digital = noShip.checked; picker.classList.toggle('off', v.digital); $$('button', picker).forEach(b => { b.disabled = v.digital; }); [...$$('.shiponly', more), ...$$('.shiponly', placeF), ...$$('#w-blab small', box)].forEach(x => { x.hidden = v.digital; }); budget.disabled = askBox.checked; }
    const now = () => Object.assign({}, v, { title: title.value.trim(), budget: budget.value.trim(), ask: askBox.checked, qty: qty.value.trim(), within: within.value.trim(), note: note.value.trim(), proofs: $$('input:checked', proofs).map(i => i.value) });
    function keep() { if (!was) A.draft.set('want', now()); }
    async function send() {
      if (!addL()) return; const n = now(), whole = (x, a, b) => /^\d+$/.test(x) && +x >= a && +x <= b;
      const bad = [said(e.title, n.title ? '' : F.eWhat), said(e.place, n.digital || n.country ? '' : F.ePlace), said(e.budget, n.ask || (MONEY.test(n.budget) && +n.budget > 0) ? '' : F.eBudget), said(e.qty, whole(String(n.qty), 1, 999) ? '' : F.eQty), said(e.within, !n.within || whole(n.within, 1, 365) ? '' : F.eWithin)];
      if (bad[3] || bad[4]) more.open = true;
      if (bad.some(Boolean)) return $('.err.on', box).closest('.f, .fld, div').scrollIntoView({ block: 'center', behavior: 'smooth' });
      if (!A.session.token) { keep(); return A.openLogin(() => send()); }
      go.disabled = true; said(err);
      try {
        const body = { title: n.title, country: n.digital ? '' : n.country, digital: n.digital, budget: n.ask ? '' : n.budget, qty: +n.qty, within: n.within ? +n.within : null, condition: n.condition, similar: n.similar, proofs: n.proofs, links: n.links, note: n.note, pictures: await pics.up(), lang: was ? was.lang : A.LANG };
        const r = was ? await A.api('PUT', '/wants/' + was.id, body) : await A.api('POST', '/wants', body); A.draft.del('want'); store.set('wantsaid', was ? F.saved : F.done); location.href = 'my-wants.html#w=' + (was ? was.id : r.id);
      } catch (x) { go.disabled = false; said(err, x.code === 'E_RATE' ? (/a day/.test(x.message || '') ? S.rate : F.eMany(5)) : S.netErr); }
    }
    const lab = (t, o, id) => el('div', { class: 'lab' }, el(id ? 'label' : 'span', id ? { for: id } : {}, t), o ? el('small', {}, o) : null);
    box.replaceChildren(el('a', { class: 'acctup wback', href: 'my-wants.html' }, icon('left', 16), T.mineT), el('div', { class: 'pagehead' }, el('h1', {}, was ? T.edit : T.post)), el('div', { class: 'wform' },
      el('div', { class: 'f' }, lab(T.pics, F.mixed), pics.el), el('div', { class: 'f' }, lab(F.what, '', 'w-title'), title, errOf('title')), el('div', { class: 'f' }, lab(F.links, F.linksMax, 'w-link'), links, linkF, eLink), placeF,
      el('div', { class: 'f' }, Object.assign(lab(F.budget, T.incl, 'w-budget'), { id: 'w-blab' }), el('div', { class: 'wbud' }, el('div', { class: 'unit' }, budget, el('em', {}, 'USDC')), el('label', { class: 'gchip' }, askBox, F.askShops)), errOf('budget')), el('div', { class: 'f' }, lab(F.note, T.opt, 'w-note'), note), more, el('p', { class: 'hint' }, F.hint), err, el('div', { class: 'wsend' }, el('a', { class: 'btn', href: was ? 'my-wants.html#w=' + was.id : 'my-wants.html' }, S.cancel), go)));
    [askBox, noShip].forEach(x => x.addEventListener('change', () => { sync(); keep(); })); box.addEventListener('input', () => { $$('.err.on', box).forEach(x => said(x)); keep(); }); paintL(); sync();
  }

  /* ---------- 会话里的报价卡 ---------- */
  /* thread.want 是服务器此刻的说法：哪一份报价还立着、有没有被选中、求购还在不在 */
  const stateOf = (r, w) => w.bid !== r.ref ? (w.bid ? 'old' : 'gone') : w.picked ? 'picked' : w.state !== 'live' ? 'other' : Date.parse(r.until) < Date.now() ? 'expired' : 'open';
  function bidCard(r) {
    const Q = (k, v) => v ? el('div', { class: 'q' }, el('span', {}, k), el('span', { dir: 'auto' }, v)) : null;
    return el('div', { class: 'reqcard offer wbid', 'data-ref': r.ref }, el('div', { class: 'rh' }, el('b', {}, r.item ? r.itemTitle : T.c.card)), r.pictures.length ? el('div', { class: 'wshots' }, r.pictures.slice(0, 4).map(s => el('img', { src: A.imgSha(s, 480), alt: '', loading: 'lazy' }))) : null,
      el('div', { class: 'two' }, el('div', {}, el('span', {}, T.c.total), el('b', {}, num(r.price)), el('small', {}, 'USDC')), r.days ? el('div', {}, el('span', {}, T.c.arrive), el('b', {}, T.arrive(r.days))) : null), Q(T.c.goods, `${num(r.goods)} USDC`), r.digital ? null : Q(T.c.freight, +r.freight ? `${num(r.freight)} USDC` : T.free), Q(T.c.note, r.note), r.item ? null : Q(T.c.until, A.fmtDate(r.until)), el('div', { class: 'rfoot' }));
  }
  /* 卡脚：走到哪一步，此刻能按什么 */
  function bidFoot(r, thread, posted, hooks) {
    const w = thread.want, buyer = ZONE === 'buyer', s = stateOf(r, w), key = (t, f, cls = 'primary') => el('button', { type: 'button', class: 'btn sm ' + cls, onclick: f }, t);
    if (posted) return [el('span', { class: 'ok' }, T.c.posted)];
    if (s === 'picked') return [el('span', { class: 'ok' }, buyer ? T.c.pickedB : T.c.pickedS), buyer ? null : Object.assign(key(T.c.publish, () => hooks.publish(r)), { id: 'bid-publish' })];
    if (r.item && s === 'open') return [el('span', {}, T.ofShop), buyer ? el('a', { class: 'btn sm primary', href: 'item.html?id=' + r.item }, T.buy) : null];
    if (s !== 'open') return [el('span', {}, s === 'expired' ? T.gonePrice : T.c[s])];
    return [el('span', {}, buyer ? T.c.waitB : T.c.waitS), buyer ? el('a', { class: 'btn sm primary', href: 'my-wants.html#w=' + w.id }, T.pick) : null];
  }
  /* 会话顶上的一行：是哪一条求购 */
  function headLine(w) {
    const go = ZONE === 'buyer' ? 'my-wants.html#w=' + w.id : 'want.html?id=' + w.id;
    return el(w.title ? 'a' : 'div', { class: 'citem', href: w.title ? go : null }, w.image ? el('img', { src: A.ROOT + w.image.replace(/^\//, ''), alt: '' }) : el('span', { class: 'wph none' }, icon('want', 18)), el('span', { class: 'one', dir: 'auto' }, w.title || T.gone), el('span', { class: 'tag ' + (w.picked || w.order ? 'ok' : '') }, w.order ? T.bst[w.order === 'done' ? 'done' : 'ordered'] : w.picked ? (ZONE === 'buyer' ? T.picked.split(S.sep)[0] : T.bst.picked) : T.st[w.state]));
  }
  /* 分类由发布的那一家选：买家写求购时不用管 */
  const catSel = id => el('select', { class: 'sel', id }, el('option', { value: '' }, T.p.catPick), A.CAT.categories.map(c => el('optgroup', { label: c.label }, c.subs.filter(s => s.id !== 'shipping').map(s => el('option', { value: c.id + '/' + s.id }, s.label)))));
  const entry = () => el('a', { class: 'linkbtn nolink wentry', href: 'want-new.html' }, icon('want', 16), T.post);
  const noHit = q => el('div', { class: 'wnohit' }, el('p', {}, T.noHit), el('a', { class: 'btn primary', id: 'want-it', href: 'want-new.html?q=' + encodeURIComponent(q) }, T.wantIt(q)));

  A.wants = { spot, T, card, bidCard, bidFoot, headLine, entry, noHit, bidSheet, catSel, stateOf };
  A.pages = Object.assign(A.pages || {}, { seller: pageBoard, wants: () => qs.get('id') ? pageWant() : pageBoard(), want: pageWant, mywants: pageMine, wantnew: pageNew });
  const told = store.get('wantsaid', ''); if (told && PAGE === 'mywants') { store.set('wantsaid', ''); toast(told); }
})();
