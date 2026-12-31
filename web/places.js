/* 圣山市场 · 寄到哪里：选国家的入口与弹层、按国家看代购、没有代购时登记等候；以及安卓手机上装 Eravon、付款的衔接。
   在 base.js 之后、pages.js 之前载入；别的页从 AM.pl 里取部件。 */
(function () {
  'use strict';
  const A = window.AM;
  const { $, $$, el, icon, ICON, S, LANG, store, sheetOf, toast, api, num } = A;
  const T = A.words({ en: {
    where: 'Where should it go?', what: 'What do you want?', ship: 'Freight for 1 kg', low: v => `from ${v} USDC`, count: 'Agents', pick: 'Choose your country', all: 'All countries and regions', any: 'All agents', find: 'Search countries and regions', none: 'No such country or region.',
    agents: n => n === 1 ? '1 agent' : `${n} agents`, no: 'No agent yet', home: 'Within China', noneT: c => `No agent ships to ${c} yet`, noneS: 'Leave your request here and you will be notified once one does.',
    want: 'Notify me', wanted: 'You are on the list. You will be notified once an agent ships there.', unwant: 'Leave the list', wantN: n => `${n} waiting`, waitN: n => `${n} buyers waiting`,
    whole: r => `All of ${r}`, noMe: r => `${r} (Middle East not included)`, pickAll: r => `Select all of ${r}`, dropAll: r => `Clear ${r}`, some: (r, n) => `${r} · ${n}`, more: n => ` and ${n} more`, add: 'Choose destinations', picked: n => n === 1 ? '1 destination' : `${n} destinations`, ok: 'Done', clear: 'Clear selection', chosen: c => `Selected: ${c}`,
    r: { top: 'Common', la: 'Latin America', me: 'Middle East', af: 'Africa', as: 'Asia', eu: 'Europe', na: 'North America', oc: 'Oceania' },
    kg: v => `about ${v} USDC for 1 kg`, freight: 'Freight', time: 'Transit', noRate: 'Asked in the quote',
    appT: 'Install Eravon', appS: 'Paying and confirming receipt happen in Eravon. Until you have the goods, your money stays in the order’s own contract.', app: [['Download Eravon', 'Android 11 or later.'], ['Install it', 'Open the downloaded file. If the phone asks, allow this browser to install apps.'], ['Create a wallet', 'Open Eravon, choose a passcode, then add USDC to the address under Receive.'], ['Come back here', 'Return to this page and go on. Your place is kept.']],
    mine: 'Your country or region', mineS: 'Agents and goods are shown for this place first. Only you see it.', mineNone: 'Not set', every: 'Everywhere else', prov: 'Chinese provinces', only: (c, n) => `Shipping to ${c} · ${n} more ${n === 1 ? 'item does' : 'items do'} not`, all_: 'Showing items for every place', showAll: 'Show all', showNear: c => `Only those shipping to ${c}`,
    pcOs: { mac: ['macOS', 'For a Mac with an Apple chip.'], win: ['Windows', 'For 64-bit Windows.'], linux: ['Linux', 'An AppImage, 64-bit. Make it executable, then open it.'] }, pcDl: os => `Download for ${os}`, pcIn: 'Open the downloaded file and follow the steps.', pcMore: 'Other systems', pcGo: 'Downloading. Open the file when it is done.',
    dl: mb => `Download for Android · ${mb} MB`, sha: 'File check (SHA-256)', pay: 'Open Eravon', nothing: 'Eravon did not open. Please install it first, then come back to this page.', dling: 'Downloading. Open the file from the notification bar when it is done.',
  }, zh: {
    where: '寄到哪里？', what: '要买什么？', ship: '1 kg 国际运费', low: v => `${v} USDC 起`, count: '代购', pick: '选择国家或地区', all: '全部国家和地区', any: '全部代购', find: '搜索国家或地区', none: '没有这个国家或地区。',
    agents: n => `${n} 位代购`, no: '暂无代购', home: '中国境内', noneT: c => `暂无代购寄往${c}`, noneS: '登记后，有代购可以寄到时会通知你。',
    want: '有代购时通知我', wanted: '已登记。有代购可以寄到时会通知你。', unwant: '取消登记', wantN: n => `${n} 人在等`, waitN: n => `${n} 位买家在等`,
    whole: r => `${r}全部`, noMe: r => `${r}（不含中东）`, pickAll: r => `全选${r}`, dropAll: r => `取消${r}`, some: (r, n) => `${r} ${n} 地`, more: n => ` 等 ${n} 地`, add: '选择寄送地', picked: n => `已选 ${n} 地`, ok: '完成', clear: '取消选择', chosen: c => `已选 ${c}`,
    r: { top: '常用', la: '拉丁美洲', me: '中东', af: '非洲', as: '亚洲', eu: '欧洲', na: '北美', oc: '大洋洲' },
    kg: v => `1 kg 约 ${v} USDC`, freight: '国际运费', time: '时效', noRate: '以报价为准',
    appT: '安装 Eravon', appS: '付款与确认收货都在 Eravon 中进行。收到商品之前，货款一直在该订单的合约里。', app: [['下载 Eravon', '需要安卓 11 或更高版本。'], ['安装', '打开下载的文件。手机询问时，允许本浏览器安装应用。'], ['创建钱包', '打开 Eravon，设置口令，再把 USDC 转入「收款」里的地址。'], ['回到本页', '继续刚才的操作，进度会保留。']],
    mine: '所在国家或地区', mineS: '代购与商品先按这里筛选，只有你自己看得到。', mineNone: '未选择', every: '其余所有地区', prov: '中国各省', only: (c, n) => `可寄到${c}的商品，另有 ${n} 件寄不到`, all_: '正在显示全部商品', showAll: '看全部', showNear: c => `只看可寄到${c}的`,
    pcOs: { mac: ['macOS', '需要 Apple 芯片的 Mac。'], win: ['Windows', '需要 64 位 Windows。'], linux: ['Linux', 'AppImage，64 位。加上可执行权限后打开。'] }, pcDl: os => `下载 ${os} 版`, pcIn: '打开下载的文件，按提示完成安装。', pcMore: '其他系统', pcGo: '正在下载。完成后打开该文件。',
    dl: mb => `下载安卓版 · ${mb} MB`, sha: '文件校验（SHA-256）', pay: '打开 Eravon', nothing: '未能打开 Eravon。请先安装，再回到本页。', dling: '正在下载。完成后，从通知栏打开该文件。',
  } }, 'places');

  /* 各洲的国家与地区（ISO 3166-1）。没有常住居民的几处不列 */
  const REG = {
    la: 'AR BO BR BZ CL CO CR DO EC SV GT GF GY HN HT JM MX NI PA PY PE PR SR UY VE AG AI AW BB BL BM BQ BS CW DM FK GD GP KN KY LC MF MQ MS SX TC TT VC VG VI',
    me: 'AE BH CY IL IQ JO KW LB OM PS QA SA SY TR YE',
    af: 'AO BF BI BJ BW CD CF CG CI CM CV DJ DZ EG EH ER ET GA GH GM GN GQ GW KE KM LR LS LY MA MG ML MR MU MW MZ NA NE NG RE RW SC SD SH SL SN SO SS ST SZ TD TG TN TZ UG YT ZA ZM ZW',
    as: 'AF AM AZ BD BN BT GE HK ID IN JP KG KH KR KZ LA LK MM MN MO MV MY NP PH PK SG TH TJ TL TM TW UZ VN',
    eu: 'AD AL AT AX BA BE BG BY CH CZ DE DK EE ES FI FO FR GB GG GI GR HR HU IE IM IS IT JE LI LT LU LV MC MD ME MK MT NL NO PL PT RO RS RU SE SI SJ SK SM UA VA XK',
    na: 'CA GL PM US', oc: 'AS AU CC CK CX FJ FM GU KI MH MP NC NF NR NU NZ PF PG PN PW SB TK TO TV VU WF WS',
  };
  for (const k of Object.keys(REG)) REG[k] = REG[k].split(' ');
/* 每种语言先列说这种语言的国家与地区，之后才是其他的；洲的先后也照这个意思排 */
  const SPOKEN = {
    zh: 'CN HK TW MO SG MY', en: 'US GB CA AU NG GH KE ZA ZW PH IN PK NZ IE UG ZM JM TT',
    es: 'VE AR MX CO PE CL EC BO DO GT HN SV NI CR PA PY UY ES PR GQ', ar: 'EG SY LB IQ JO YE SD DZ MA TN LY SA AE KW QA BH OM PS MR',
    fr: 'FR CI SN CM CD HT MA DZ TN ML BF BJ TG GN NE GA CG MG TD BE CH CA LU', id: 'ID MY SG BN TL',
  }[LANG].split(' ');
  const REGS = { zh: 'as eu na oc la me af', en: 'na eu af as oc la me', es: 'la eu na as af me oc', ar: 'me af eu as na la oc', fr: 'af eu na la me as oc', id: 'as oc me na eu la af' }[LANG].split(' ');
  const COMMON = 'VE AR NG TR LB EG BO PK GH MX BR US DE FR ES JP AU'.split(' ');
  const known = new Set(Object.values(REG).flat());
  /* 国旗用系统自带的表情字；没有旗形的系统（Windows）显示成两个字母，照样认得出 */
  const flag = cc => cc === '*' ? el('span', { class: 'flag globe', html: ICON.globe }) : el('span', { class: 'flag', 'aria-hidden': 'true' }, cc === 'CN' || /^[A-Z]{2}$/.test(cc) ? String.fromCodePoint(...[...cc].map(c => 0x1f1a5 + c.charCodeAt(0))) : '');
  const nameOf = cc => cc === 'CN' ? T.home : A.ccName(cc);

  /* 猜他在哪：只看这台设备自己的语言地区与时区，不问服务器 */
  const TZ = { Caracas: 'VE', Bogota: 'CO', Lima: 'PE', Santiago: 'CL', Mexico_City: 'MX', Monterrey: 'MX', Tijuana: 'MX', La_Paz: 'BO', Guayaquil: 'EC', Montevideo: 'UY', Asuncion: 'PY', Panama: 'PA', Guatemala: 'GT', Tegucigalpa: 'HN', Managua: 'NI', El_Salvador: 'SV', Costa_Rica: 'CR', Santo_Domingo: 'DO', 'Port-au-Prince': 'HT', Sao_Paulo: 'BR', Bahia: 'BR', Fortaleza: 'BR', Manaus: 'BR',
    Lagos: 'NG', Cairo: 'EG', Nairobi: 'KE', Johannesburg: 'ZA', Casablanca: 'MA', Algiers: 'DZ', Tunis: 'TN', Tripoli: 'LY', Accra: 'GH', Abidjan: 'CI', Dakar: 'SN', Addis_Ababa: 'ET', Khartoum: 'SD', Harare: 'ZW', Lusaka: 'ZM', Kampala: 'UG', Dar_es_Salaam: 'TZ', Kinshasa: 'CD', Douala: 'CM', Luanda: 'AO', Maputo: 'MZ', Bamako: 'ML',
    Beirut: 'LB', Damascus: 'SY', Baghdad: 'IQ', Amman: 'JO', Riyadh: 'SA', Dubai: 'AE', Kuwait: 'KW', Qatar: 'QA', Bahrain: 'BH', Muscat: 'OM', Aden: 'YE', Istanbul: 'TR', Jerusalem: 'IL', Gaza: 'PS', Hebron: 'PS', Karachi: 'PK', Kabul: 'AF', Dhaka: 'BD', Colombo: 'LK', Kathmandu: 'NP', Kolkata: 'IN', Calcutta: 'IN', Yangon: 'MM', Rangoon: 'MM', Bangkok: 'TH', Phnom_Penh: 'KH', Vientiane: 'LA', Ho_Chi_Minh: 'VN', Saigon: 'VN', Manila: 'PH', Jakarta: 'ID', Kuala_Lumpur: 'MY', Singapore: 'SG', Tokyo: 'JP', Seoul: 'KR', Hong_Kong: 'HK', Macau: 'MO', Taipei: 'TW', Tashkent: 'UZ', Almaty: 'KZ', Tbilisi: 'GE', Yerevan: 'AM', Baku: 'AZ',
    Shanghai: 'CN', Urumqi: 'CN', Moscow: 'RU', Kiev: 'UA', Kyiv: 'UA', Minsk: 'BY', Warsaw: 'PL', Berlin: 'DE', Paris: 'FR', Madrid: 'ES', Rome: 'IT', London: 'GB', Lisbon: 'PT', Amsterdam: 'NL', Brussels: 'BE', Vienna: 'AT', Zurich: 'CH', Athens: 'GR', Bucharest: 'RO', Budapest: 'HU', Prague: 'CZ', Stockholm: 'SE', Oslo: 'NO', Copenhagen: 'DK', Helsinki: 'FI', Dublin: 'IE', Belgrade: 'RS', Sofia: 'BG',
    New_York: 'US', Chicago: 'US', Denver: 'US', Los_Angeles: 'US', Phoenix: 'US', Toronto: 'CA', Vancouver: 'CA', Sydney: 'AU', Melbourne: 'AU', Brisbane: 'AU', Perth: 'AU', Auckland: 'NZ' };
  function guess() {
    let z = ''; try { z = Intl.DateTimeFormat().resolvedOptions().timeZone || ''; } catch (e) { }
    if (z.startsWith('America/Argentina') || z === 'America/Buenos_Aires') return 'AR';
    const by = TZ[z.split('/').pop()]; if (by) return by; if (/\/(Havana|Tehran|Pyongyang)$/.test(z)) return '';
    for (const l of navigator.languages || []) { const m = /-([A-Z]{2})\b/.exec(l); if (m && known.has(m[1])) return m[1]; }
    return '';
  }
  /* region 是他所在的地方，长期记着；place 是这一趟临时看的别处，回到首页就恢复成 region。'*' 是临时看全部；CN- 开头的是商品页选的省份 */
  const served = v => v === 'CN' || known.has(v);
  const region = { get: () => { const v = store.get('region', ''); return served(v) ? v : ''; }, set: v => A.setRegion(v) };
  const place = {
    any: () => { const v = store.get('place', ''); return served(v) || /^CN-[A-Z]{2}$/.test(v) ? v : v === '*' ? '' : region.get(); },
    get: () => { const v = place.any(); return v.startsWith('CN-') ? 'CN' : v; },
    set: v => { if (v === region.get()) store.del('place'); else store.set('place', v || '*'); }, reset: () => store.del('place'),
  };

  /* 各国有几位代购：从公开的代购名单数出，暂停接单的不算 */
  const serving = () => { const m = new Map(); for (const a of A.AGENTS || []) { if (a.paused) continue; if (a.home !== false) m.set('CN', (m.get('CN') || 0) + 1); for (const c of (a.ship && a.ship.to) || []) m.set(c, (m.get(c) || 0) + 1); } return m; };
  /* 一格：旗、名字、有几位代购。small 是另写的一行小字 */
  const tile = (cc, n, on, onpick, small) => el('button', { type: 'button', class: 'ptile' + (on ? ' on' : '') + (n ? '' : ' none'), 'data-cc': cc, 'aria-pressed': !!on, onclick: () => onpick(cc) }, flag(cc), el('span', {}, el('b', {}, wordOf(cc)), small === null || (!small && n == null) ? null : el('small', {}, small || (n ? T.agents(n) : T.no))));
  const byName = l => l.slice().sort((a, b) => wordOf(a).localeCompare(wordOf(b), A.SORT));
  /* 常用一栏：已选的在最前；然后是说这种语言的（自己所在的先，有代购的先），再是其他有代购的，不够再补几个。
     「中国境内」只有中文版列在这里面，已选了它的各语言都列 */
  function common(n) {
    const m = serving(), g = guess(), more = (a, b) => (m.get(b) || 0) - (m.get(a) || 0), own = SPOKEN.slice().sort(more);
    const rest = [...m.keys()].filter(c => !SPOKEN.includes(c)).sort((a, b) => more(a, b) || nameOf(a).localeCompare(nameOf(b), A.SORT));
    return [...new Set([place.get(), SPOKEN.includes(g) ? g : '', ...own, g, ...rest, ...COMMON].filter(c => c && (c !== 'CN' || LANG === 'zh' || c === place.get())))].slice(0, n);
  }

  /* 选国家的弹层：搜索、按洲翻、一格一国。value 是已选的（multi 时是一组），home 为真时有「中国境内」，notes 给每格另写的小字 */
  const PROVS = () => A.places().provinces.map(o => o.v);
  const wordOf = c => c === '*' ? T.every : c.startsWith('CN-') ? A.placeName(c) : nameOf(c);
  function openPicker({ value, onpick, home, multi, notes, title, only, region, onmany, onclear, every, provs }) {
    let m = serving(); const cur = () => typeof value === 'function' ? value() : value, has = c => multi ? cur().includes(c) : cur() === c;
    const allow = c => !only || only.includes(c), inReg = r => r === 'cn' ? PROVS() : REG[r].filter(allow), regs = REGS.filter(r => inReg(r).length).concat(provs ? ['cn'] : []);
    let reg = region || (only ? regs[0] : 'top');
    const many = el('div', { class: 'pmany' });
    const q = el('input', { class: 'inp', type: 'search', id: 'pl-q', placeholder: T.find, 'aria-label': T.find, autocomplete: 'off', spellcheck: 'false', enterkeyhint: 'search' });
    const tabs = el('div', { class: 'pregs', role: 'tablist' }), grid = el('div', { class: 'pgrid' });
    let sh = null;
    const choose = c => { onpick(c); if (multi) draw(); else sh.close(); };
    const words = new Map(A.places().countries.concat(provs ? A.places().provinces : []).map(o => [o.v, o.k]));
    function draw() {
      const k = q.value.trim().toLowerCase();
      tabs.replaceChildren(...[...(only ? [] : ['top']), ...regs].map(r => { const n = multi && r !== 'top' ? inReg(r).filter(has).length : 0; return el('button', { type: 'button', role: 'tab', class: 'chip' + (!k && r === reg ? ' on' : ''), 'aria-selected': !k && r === reg, 'data-r': r, onclick: () => { reg = r; q.value = ''; draw(); } }, r === 'cn' ? T.prov : T.r[r], n ? el('small', {}, n) : null); }));
      /* 按大洲整个选上或取消，再在下面增减单个国家 */
      if (multi) { const l = !k && reg !== 'top' ? inReg(reg) : [], full = l.length > 0 && l.every(has); many.replaceChildren(...[el('span', {}, T.picked(cur().length)), l.length ? el('button', { type: 'button', class: 'btn sm', id: 'pl-all', onclick: () => { onmany(l, !full); draw(); } }, full ? T.dropAll(reg === 'cn' ? T.prov : T.r[reg]) : reg === 'as' ? T.noMe(T.pickAll(T.r.as)) : T.pickAll(reg === 'cn' ? T.prov : T.r[reg])) : null].filter(Boolean)); }
      let l = k ? byName([...known, ...(provs ? PROVS() : [])].filter(c => allow(c) && (words.get(c) || c.toLowerCase()).includes(k))) : reg === 'top' ? common(17) : byName(inReg(reg));
      if (multi && !k && reg === 'top') l = [...new Set([...cur(), ...l])];
      if (home && ((!k && reg === 'top') || (k && (T.home + ' china 中国 cn').toLowerCase().includes(k)))) l = ['CN', ...l.filter(c => c !== 'CN')];
      if (!home) l = l.filter(c => c !== 'CN');
      if (every && !k && reg === 'top') l = ['*', ...l.filter(c => c !== '*')];
      grid.replaceChildren(...(l.length ? l.map(c => tile(c, A.AGENTS ? m.get(c) || 0 : null, has(c), choose, notes ? notes(c) : undefined)) : [el('div', { class: 'empty-s' }, T.none)]));
    }
    q.addEventListener('input', draw);
    q.addEventListener('keydown', e => { if (e.key === 'Enter') { e.preventDefault(); const f = $('.ptile', grid); if (f && q.value.trim()) f.click(); } });
    draw(); if (!A.AGENTS) A.loadAgents().then(() => { if (A.AGENTS && grid.isConnected) { m = serving(); draw(); } });
    if (!multi && onclear && cur()) many.replaceChildren(el('span', {}, T.chosen(nameOf(cur()))), el('button', { type: 'button', class: 'btn sm', id: 'pl-clear', onclick: () => { onclear(); sh.close(); } }, T.clear));
    sh = sheetOf(title || T.pick, el('div', { class: 'ppick' }, q, tabs, many.childNodes.length ? many : null, grid), multi ? el('button', { type: 'button', class: 'btn primary copy', onclick: () => sh.close() }, T.ok) : null);
    sh.mask.classList.add('wide');
    if (!A.isMobile) requestAnimationFrame(() => q.focus({ preventScroll: true }));
    return sh;
  }
  /* 一组国家归成几块：整洲的写「非洲全部」，中东另是一组，没选满时「亚洲全部」后面注明不含；一洲选了很多的写「亚洲 12 地」，其余逐个写国家 */
  function chunks(to) {
    const set = new Set(to), out = [];
    for (const r of [...REGS, 'cn']) { const all = r === 'cn' ? PROVS() : REG[r], w = r === 'cn' ? T.prov : T.r[r], l = all.filter(c => set.has(c)); if (!l.length) continue; if (l.length === all.length) out.push({ r, l, t: r === 'as' && !REG.me.every(c => set.has(c)) ? T.noMe(T.whole(w)) : T.whole(w), full: true }); else if (l.length > 8) out.push({ r, l, t: T.some(w, l.length) }); else out.push(...l.map(c => ({ c, l: [c], t: r === 'cn' ? wordOf(c) : A.ccName(c) }))); }
    /* 中国境内排在最前，「其余所有地区」排在最后 */
    out.sort((a, b) => b.l.length - a.l.length); return [set.has('CN') ? { c: 'CN', l: ['CN'], t: T.home } : null, ...out, set.has('*') ? { c: '*', l: ['*'], t: T.every } : null].filter(Boolean);
  }
  const coverText = (to, max) => { const l = chunks(to); if (!max || l.length <= max) return l.map(x => x.t).join(S.sep); const rest = l.slice(max).reduce((a, x) => a + x.l.length, 0); return l.slice(0, max).map(x => x.t).join(S.sep) + (LANG === 'zh' ? T.more(to.length) : T.more(rest)); };
  /* 表单里选一组国家：已选的一块块列着，可以整洲去掉；点开按大洲或逐个选。only 限定只能从这些里选，none 是一个没选时写的话 */
  function destField({ id, value, only, title, notes, none, home, every, provs }) {
    let to = value.slice(), wants = new Map(); const host = el('div', { class: 'dests', id });
    const fire = () => { paint(); host.dispatchEvent(new Event('change', { bubbles: true })); };
    const open = region => openPicker({ multi: true, value: () => to, title, only, region, home, every, provs, notes: notes ? c => wants.get(c) ? T.waitN(wants.get(c)) : null : () => null, onpick: c => { to = to.includes(c) ? to.filter(x => x !== c) : to.concat(c); fire(); }, onmany: (l, on) => { to = on ? [...new Set(to.concat(l))] : to.filter(c => !l.includes(c)); fire(); } });
    function paint() {
      host.replaceChildren(...(to.length || !none ? chunks(to).map(x => el('span', { class: 'gchip' }, x.c ? flag(x.c) : null, x.r ? el('button', { type: 'button', class: 'gname', onclick: () => open(x.r) }, x.t) : x.t, el('button', { type: 'button', 'aria-label': S.remove, title: `${S.remove} ${x.t}`, html: ICON.x, onclick: () => { to = to.filter(c => !x.l.includes(c)); fire(); } }))) : [el('span', { class: 'gchip' }, none)]), el('button', { type: 'button', class: 'btn sm adddest', id: id + '-add', onclick: () => open() }, '＋ ' + T.add));
    }
    paint(); if (notes) waiting().then(m => { wants = m; });
    return { el: host, get value() { return to.slice().sort(); }, toggle(c) { to = to.includes(c) ? to.filter(x => x !== c) : to.concat(c); fire(); }, set(l) { to = l.slice(); paint(); }, drop(l) { if (to.some(c => l.includes(c))) { to = to.filter(c => !l.includes(c)); paint(); } } };
  }
  /* 一枚写着已选国家的大按钮，点开就是上面那张 */
  function placeBtn({ id, value, onpick, home, any, plain }) { /* plain：与代购无关的地方，不写有几位代购 */
    const b = el('button', { type: 'button', class: 'pbtn', id, 'aria-haspopup': 'dialog' }), x = el('button', { type: 'button', class: 'px', 'aria-label': T.clear, title: T.clear, html: ICON.x }), box = el('span', { class: 'pbox' }, b, x);
    const paint = () => { const v = value(); b.replaceChildren(v ? flag(v) : el('span', { class: 'flag globe', html: ICON.globe }), el('span', { class: 'pn' }, v ? nameOf(v) : any || T.pick), icon('down', 14)); b.dataset.v = v || ''; x.hidden = !v; };
    const pick = c => { onpick(c); paint(); };
    b.onclick = () => openPicker({ value, home, onpick: pick, onclear: () => pick(''), notes: plain ? () => null : undefined }); x.onclick = () => { pick(''); b.focus(); };
    paint(); box.paint = paint; box.open = () => b.click(); return box;
  }

  /* 选好国家之后的一行数：几位代购、一公斤最低多少、多少天；没选时给几个常用国家，一点就选 */
  function placeFacts(cc, onpick) {
    if (!cc) { const m = serving(); return el('div', { class: 'pgrid pquick' }, common(4).map(c => tile(c, m.get(c) || 0, false, onpick))); }
    const l = (A.AGENTS || []).filter(a => !a.paused && (cc === 'CN' ? a.home !== false : a.ship && a.ship.to.includes(cc))), rows = cc === 'CN' ? [] : l.flatMap(a => A.bu.ratesFor(a, cc)), price = rows.map(r => A.bu.cost(r.rate, 1000)), days = rows.map(r => r.days).filter(Boolean);
    return el('dl', { class: 'pfacts' }, [[T.count, num(l.length)], cc === 'CN' ? null : [T.ship, price.length ? T.low(A.bu.usdc(Math.min(...price))) : T.noRate], cc === 'CN' ? null : [T.time, days.length ? A.bu.T.days([Math.min(...days.map(d => d[0])), Math.max(...days.map(d => d[1]))]) : T.noRate]].filter(Boolean).map(([k, v]) => el('div', {}, el('dt', {}, k), el('dd', {}, v))));
  }

  /* 首页：寄到哪里。选好就去看能寄到那里的代购 */
  function homeEntry(host) {
    /* 第一次选的就是他所在的地方；之后在这里点别的国家，只是这一趟看看 */
    const go = async c => { if (region.get()) place.set(c); else await region.set(c); location.href = 'agents.html?to=' + c; };
    const draw = () => { const m = serving(), l = common(8), cur = place.get();
      host.replaceChildren(el('h3', {}, T.where), el('div', { class: 'pgrid' }, l.map(c => tile(c, m.get(c) || 0, c === cur, go))),
        el('button', { type: 'button', class: 'pmore', id: 'allplaces', onclick: () => openPicker({ value: place.get(), onpick: go, home: true }) }, T.all, icon('right', 14))); };
    /* 回到首页就恢复成所在地：临时看的国家清掉。浏览器提前在后台打开首页时先不动，等人真的到了这一页 */
    const reset = () => { place.reset(); const r = A.draft.get('req'); if (r && r.country) { delete r.country; A.draft.set('req', r); } draw(); };
    if (document.prerendering) { document.addEventListener('prerenderingchange', reset, { once: true }); draw(); } else reset();
    addEventListener('pageshow', e => { if (e.persisted) reset(); }); A.loadAgents().then(draw); A.syncRecords().then(draw);
  }

  /* 页头的一枚键与各处的「所在国家或地区」：点开换，换完这一页照新的地方重画 */
  function openRegion(done) {
    const pick = async c => { await region.set(c); (done || (() => { const u = new URL(location.href); u.searchParams.delete('to'); history.replaceState(null, '', u); location.reload(); }))(c); };
    return openPicker({ title: T.mine, value: region.get(), home: true, onpick: pick, onclear: () => pick('') });
  }
  function paintHead() {
    const b = $('.placesw'); if (!b) return; const v = region.get(), t = v ? `${T.mine}${LANG === 'zh' ? '：' : ': '}${nameOf(v)}` : T.mine;
    b.title = t; b.setAttribute('aria-label', t); b.dataset.v = v; b.replaceChildren(v ? flag(v) : icon('pin', 17)); b.onclick = () => openRegion();
  }
  paintHead(); addEventListener('storage', e => { if (e.key === 'am.region') paintHead(); });
  /* 注册时的一格：没选过的先填上按时区猜的，保存时才记下 */
  function regionField() {
    let v = region.get() || guess(); const btn = placeBtn({ id: 'lg-place', value: () => v, home: true, onpick: c => { v = c; } });
    return { el: el('div', { class: 'field regionf' }, el('span', { class: 'lb' }, T.mine), btn, el('p', { class: 'hint' }, T.mineS)), save: async () => { if (v !== region.get()) await region.set(v); } };
  }

  /* 寄到一个国家：最低的运价折成一公斤多少，连同时效写在代购卡上 */
  function shipRows(ag, cc) {
    if (!cc || cc === 'CN') return [];
    const U = A.bu, l = U.ratesFor(ag, cc).map(r => [U.cost(r.rate, 1000), r]).sort((a, b) => a[0] - b[0]);
    if (!l.length) return [[T.freight, T.noRate]];
    const r = l[0][1]; return [[T.freight, T.kg(U.usdc(l[0][0]))], r.days ? [T.time, U.T.days(r.days)] : null].filter(Boolean);
  }

  /* 还没有代购寄到那里：登记等候。登记的人数公开给代购看，不公开是谁 */
  let waitingP = null;
  const waiting = () => (waitingP = waitingP || api('GET', '/places').then(r => new Map(r.places.map(p => [p.country, p.waiting])), () => new Map()));
  function wantBox(cc) {
    const host = el('div', { class: 'empty wantbox' });
    async function draw() {
      const [m, mine] = await Promise.all([waiting(), A.session.token ? api('GET', '/me/places').then(r => r.waiting, () => []) : []]), on = mine.includes(cc), n = m.get(cc) || 0;
      host.replaceChildren(flag(cc), el('b', {}, T.noneT(nameOf(cc))), el('p', { role: 'status' }, on ? T.wanted : T.noneS), el('div', { class: 'acts' }, el('button', { type: 'button', class: 'btn' + (on ? '' : ' primary'), id: 'pl-want', onclick: () => A.needLogin(() => put(!on)) }, on ? T.unwant : T.want)), n ? el('small', { class: 'faint' }, T.wantN(n)) : null);
      if (on && A.notifyBar) host.append(await A.notifyBar());
    }
    async function put(on) { try { await api(on ? 'PUT' : 'DELETE', '/me/places', { country: cc }); waitingP = null; draw(); } catch (e) { toast(S.netErr); } }
    draw(); return host;
  }

  /* ---------- 人民币折美元：以太坊上 Chainlink 的 CNY/USD，经服务器读。读不到就只写人民币 ---------- */
  let rate = null;
  const rateP = () => fetch(A.ROOT + 'api/chains/live', { cache: 'no-store' }).then(r => r.json()).then(r => { const c = r.chains.find(x => x.cnyUsd); rate = c ? Number(c.cnyUsd) : null; return rate; }).catch(() => null);

  /* ---------- 装 Eravon 与付款、登录的衔接 ----------
     点了拉起 Eravon 的键，先照常拉起。没装的，浏览器什么也不做，所以等一会儿：页面还在前台，就打开安装说明；
     装好回来，同一枚键接着做。安装包直接从 Eravon 的发布页下载，不必跳转 */
  const APK = { v: '0.1.7', mb: 96, url: 'https://github.com/kaptonia/eravon/releases/download/v0.1.7/ERAVON-0.1.7-android-arm64.apk', sha: 'f52426c882ca2f454a23af70cb29488a8fc79c8cdd211ad70a1dbc2e8d939cac' };
  const dlKey = cls => el('a', { class: 'btn ' + (cls || ''), href: APK.url, rel: 'noopener', 'data-apk': APK.v, onclick: () => toast(T.dling) }, icon('dl', 15), T.dl(APK.mb));
  /* 电脑：按这台的系统给安装包，认不出的去下载页 */
  const FILE = { mac: 'macos-arm64.pkg', win: 'windows-x86_64.msi', linux: 'x86_64.AppImage' }, UA = navigator.userAgent;
  const os = A.isAndroid || A.isIOS ? null : /Windows/.test(UA) ? 'win' : /Macintosh/.test(UA) ? 'mac' : /Linux|X11/.test(UA) && !/CrOS/.test(UA) ? 'linux' : null;
  const pcKeys = () => [os ? el('a', { class: 'btn primary', href: `https://github.com/kaptonia/eravon/releases/download/v${APK.v}/ERAVON-${APK.v}-${FILE[os]}`, rel: 'noopener', 'data-pc': os, onclick: () => toast(T.pcGo) }, icon('dl', 15), T.pcDl(T.pcOs[os][0])) : null,
    el('a', { class: os ? 'more' : 'btn primary', href: A.GET, target: '_blank', rel: 'noopener' }, os ? T.pcMore : T.app[0][0])];
  function installSheet(href, failed) {
    if ($('.appsheet')) return;
    const app = A.isAndroid ? T.app : [[T.app[0][0], os ? T.pcOs[os][1] : ''], [T.app[1][0], T.pcIn], T.app[2], T.app[3]];
    const first = () => A.isAndroid ? [dlKey('primary'), el('details', { class: 'sha' }, el('summary', {}, T.sha), el('code', { class: 'mono' }, APK.sha))] : el('div', { class: 'pcdl' }, pcKeys());
    const steps = el('ol', { class: 'appsteps' }, app.map(([h, p], i) => el('li', {}, el('i', {}, String(i + 1)), el('div', {}, el('b', {}, h), p ? el('p', {}, p) : null, i === 0 ? first() : null))));
    const sh = sheetOf(T.appT, el('div', { class: 'appsheet' }, failed ? el('p', { class: 'hint warn', role: 'status' }, T.nothing) : null, el('p', {}, T.appS, ' ', A.evAsk()), steps), href ? el('a', { class: 'btn primary', id: 'app-go', href, 'data-again': '1' }, T.pay) : null);
    return sh;
  }
  /* 安卓上，各处「下载 Eravon」直接下安装包 */
  if (A.isAndroid) document.addEventListener('click', e => { const a = e.target.closest && e.target.closest(`a[href="${A.GET}"]`); if (a) { a.href = APK.url; a.removeAttribute('target'); toast(T.dling); } }, true);
  if (!A.isIOS) document.addEventListener('click', e => {
    const a = e.target.closest && e.target.closest('a[href^="eravon://"]'); if (!a || e.defaultPrevented) return;
    let left = false; const gone = e => { if (document.hidden || !A.isAndroid && e.type === 'blur') { left = true; store.set('eravonHere', 1); } };
    document.addEventListener('visibilitychange', gone); addEventListener('blur', gone);
    setTimeout(() => { document.removeEventListener('visibilitychange', gone); removeEventListener('blur', gone);
      /* 电脑上，浏览器问「要打开 Eravon 吗」时页面失去焦点，也算拉起来了 */
      if (left || document.hidden || !A.isAndroid && !document.hasFocus()) return;
      if (a.dataset.again) return toast(T.nothing);
      installSheet(a.getAttribute('href'), !!store.get('eravonHere', 0)); }, 1800);
  });

  A.pl = { T, served, placeFacts, REG, REGS, chunks, coverText, destField, wordOf, region, openRegion, regionField, paintHead, place, openPicker, placeBtn, homeEntry, flag, nameOf, serving, waiting, wantBox, shipRows, tile, guess, known, APK, dlKey, installSheet, rateP, get cnyUsd() { return rate; } };
})();
