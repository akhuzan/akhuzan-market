/* 圣山市场 · 接入 AI：接入页（地址、各家 AI 怎么添加、已接入的），AI 来接时的同意书，和只用来选图的一页。
   在 goods.js 之后、pages2.js 之前载入。服务器那一半在 connect.rs 与 pictures.rs。 */
(function () {
  'use strict';
  const A = window.AM;
  const { $, $$, el, icon, ICON, S, EN, sheetOf } = A;
  const T = A.words({ en: {
    t: 'Connect your AI', lede: 'Once connected, tell your own AI to find items and buying agents, compare quotes and handle orders. If you sell, it can also list items, change prices and answer buyers.', addr: 'Address', addT: 'Add it to your AI', openApp: a => `Open ${a}`, other: 'Other',
    claude: ['On the Connectors page in Claude, choose Add, then a custom connector.', 'Paste the address and choose Add.', 'Choose Connect, then agree on this site. It then works in Claude on your phone too.'],
    chatgpt: ['On the Plugins page of ChatGPT on the web, choose the plus button, then Add custom MCP server.', 'Paste the address and create it, then agree on this site.', 'In a new chat, type @ and choose it.'], chatgptNote: 'OpenAI offers this on Business, Enterprise and Edu plans.',
    grok: ['In the Grok Bot desktop app, open Connect apps in the sidebar and choose Add a custom connector at the bottom.', 'Set Type to Remote HTTPS, paste the address and choose Add plugin.', 'Open the new app, choose Authenticate and agree on this site. In a chat, type @ to use it; it works on your phone too.'], grokNote: 'Grok Bot needs a Premium, Super or Ultra subscription on X. Grok on the web works too: on the Connectors page choose New Connector, then Custom.',
    gemini: ['In Gemini on the web, open Settings › Connected Apps and choose Add a custom app.', 'Paste the address, choose Next, tick the notice and choose Connect.', 'Agree on this site. In a chat, type @ to use it; it works on your phone too.'], geminiNote: 'Google offers this to personal accounts in the US, aged 18 or over, with Gemini in English and History on.',
    antigravity: ['In Antigravity, open Plugins › Installed, choose + next to MCP Servers, then + Custom.', 'Paste the address, choose Continue, check the name and choose Add.', 'Choose Authenticate and agree on this site.', 'Copy the authorization code from the page, paste it into Antigravity and choose Submit.'], antigravityNote: 'If MCP Servers is not there, choose Software Engineering under Settings › General › Interface Layout.',
    otherSteps: ['Add a remote MCP server (Streamable HTTP) with the address above.', 'If it runs on this computer and can open a browser, agree on the page that opens. If not, make an agent token below and send it in the header Authorization: Bearer <token>.'], otherNote: 'To connect a second account on the same computer, give it another name in the program. Under the same name it takes the first one’s place.',
    evT: 'Connect Eravon', evP: 'Eravon signs whatever pays, publishes an item, opens a case, delivers or refunds. With Eravon and the AI on the same computer, the AI can do these too.',
    ev: ['In Eravon, open Settings › Command line and AI control and turn on Through the desktop app.', 'Under Connect an AI app, choose Copy config and paste it into the AI app’s settings.', 'Keep Eravon open and unlocked.'],
    evNote: 'An AI in the browser or on a phone cannot reach Eravon: you pay and publish in Eravon yourself. When listing items, an AI that can run commands on your computer can do every step; other AI apps need you to click the package’s download link.',
    conT: 'Connected', none: 'No AI connected', acts: 'Acts for you', reads: 'Reads only', used: t => `last used ${t}`, unused: 'not used yet', off: 'Disconnect', off2: 'Click again to disconnect', offDone: 'Disconnected', tkT: 'Agent tokens', here: 'A program on this computer',
    askT: a => `${a} asks to connect to your account`, askHere: a => a ? `The program “${a}” on this computer asks to connect to your account` : 'A program on this computer asks to connect to your account', acct: 'Account', change: 'Change', mode: 'What it may do',
    m: { reads: ['Read only', 'Items, agents, your shop, orders and conversations'], acts: ['Act for me', 'Also send messages and requests, prepare listings and prices, change the shop profile, return policy and terms templates, answer returns, change stock, write reviews, manage saved items, followed shops and notifications'] },
    never: 'It can never move money, change your password or linked addresses, or delete the account. Paying and publishing are signed in Eravon.', goes: a => `What it reads, conversations and orders included, goes to ${a}.`, goesHere: 'What it reads, conversations and orders included, goes to that program and the AI behind it.',
    yes: 'Connect', no: 'Cancel', eMode: 'Choose what it may do.', signFirst: 'Sign in to go on.', shopK: 'Eravon address of your shop', shopNone: 'Not linked · needed to list items', link: 'Link', busy: 'Connecting', back: 'You can close this page and go back to the AI.',
    badApp: ['This app cannot be connected', 'This site connects ChatGPT, Grok Bot, Grok on the web, Gemini, Claude, Antigravity and programs on your own computer. For another AI, use an agent token.'], grokWeb: 'Grok on the web', badLink: ['The link is not complete', 'Please connect again from the AI.'], gone: ['This request has expired', 'Please connect again from the AI.'], full: 'You have 10 AIs connected. Please disconnect one first.', set: 'Open “Connect your AI”',
    phT: 'Choose photos', phAdd: 'Choose photos', phMore: 'Add more', phBusy: (n, m) => `Uploading ${n} of ${m}`, phDone: n => n === 1 ? '1 photo handed over · go back to the AI' : `${n} photos handed over · go back to the AI`, phBad: n => n === 1 ? '1 photo could not be read. Please choose another.' : `${n} photos could not be read. Please choose others.`, phGone: ['This link has expired', 'Please ask the AI for a new one.'], phFull: 'This link is full. Please ask the AI for a new one.',
    short: 'Your own AI finds items, handles orders and runs your shop', rowN: n => n === 1 ? '1 connected' : `${n} connected`,
  }, zh: {
    t: '接入 AI', lede: '接入后，在自己的 AI 里说一声，就能找商品、找代购、看报价、处理订单。开店的还可以上架、改价、回复咨询。', addr: '接入地址', addT: '在 AI 中添加', openApp: a => `打开 ${a}`, other: '其他',
    claude: ['在 Claude 的「Connectors」页点「Add」，选自定义连接器（Custom）。', '粘贴接入地址，点「Add」。', '点「Connect」，在本站同意接入。之后手机上的 Claude 也可使用。'],
    chatgpt: ['在 ChatGPT 网页版的「Plugins」页点加号，选「Add custom MCP server」。', '粘贴接入地址并创建，在本站同意接入。', '新建对话，输入 @ 并选中它。'], chatgptNote: 'OpenAI 目前向商业版、企业版与教育版提供此功能。',
    grok: ['在 Grok Bot 桌面版的侧栏打开「Connect apps」，点底部的「Add a custom connector」。', '「Type」选「Remote HTTPS」，粘贴接入地址，点「Add plugin」。', '打开新添的应用，点「Authenticate」，在本站同意接入。对话中输入 @ 选用，手机上也可使用。'], grokNote: 'Grok Bot 需要 X 的 Premium、Super 或 Ultra 订阅。网页版 Grok 也可添加：在「Connectors」页点「New Connector」，选「Custom」。',
    gemini: ['在 Gemini 网页版打开「Settings › Connected Apps」，点「Add a custom app」。', '粘贴接入地址，点「Next」，勾选说明后点「Connect」。', '在本站同意接入。对话中输入 @ 选用，手机上也可使用。'], geminiNote: 'Google 目前只向美国境内、年满 18 岁的个人账号提供，界面须为英语，并开启「History」。',
    antigravity: ['在 Antigravity 打开「Plugins › Installed」，在「MCP Servers」点「+」，选「+ Custom」。', '粘贴接入地址，点「Continue」，确认名称后点「Add」。', '点「Authenticate」，在本站同意接入。', '复制页面给出的授权码，粘贴回 Antigravity，点「Submit」。'], antigravityNote: '找不到「MCP Servers」时，在「Settings › General › Interface Layout」选「Software Engineering」。',
    otherSteps: ['添加远程 MCP 服务器（Streamable HTTP），地址填上面的接入地址。', '在这台电脑上运行且能打开浏览器的，在打开的页面同意接入；不能的，在下面新建代理令牌，放在请求头 Authorization: Bearer <令牌>。'], otherNote: '在同一台电脑上接入第二个账号时，请在程序中另取一个名称；名称相同，会取代第一个账号。',
    evT: '接上 Eravon', evP: '付款、发布、开案、交付与退款由 Eravon 签名。Eravon 与 AI 在同一台电脑上时，这几步也可以交给 AI。',
    ev: ['在 Eravon 中打开「设置 › 命令行与 AI 控制」，开启「经桌面 App 操作」。', '在「接入 AI 应用」点「复制配置」，粘贴到 AI 应用的设置中。', '让 Eravon 开着并保持解锁。'],
    evNote: '网页与手机上的 AI 无法连接 Eravon：付款与发布由你在 Eravon 中完成。上架时，能在电脑上运行命令的 AI 可以完成全部步骤，其他 AI 应用需要你点一下商品包的下载链接。',
    conT: '已接入', none: '暂无', acts: '替我办事', reads: '只看', used: t => `最近使用 ${t}`, unused: '尚未使用', off: '断开', off2: '再点一次断开', offDone: '已断开', tkT: '代理令牌', here: '这台电脑上的程序',
    askT: a => `${a} 请求接入你的账号`, askHere: a => a ? `这台电脑上的程序「${a}」请求接入你的账号` : '这台电脑上的程序请求接入你的账号', acct: '账号', change: '更换', mode: '允许它做什么',
    m: { reads: ['只看', '商品、代购、你的店铺、订单与会话'], acts: ['替我办事', '另可发送消息与代购请求，准备上架与报价，修改店铺资料、退货条例与条款模板，处理退货，修改库存，写评价，管理收藏、关注与通知'] },
    never: '它无法动用资金、修改密码、更换绑定的地址或删除账号。付款与发布在 Eravon 中签名。', goes: a => `它读到的内容，包括会话与订单，会发给 ${a}。`, goesHere: '它读到的内容，包括会话与订单，会发给该程序及其使用的 AI。',
    yes: '同意接入', no: '取消', eMode: '请选择允许它做什么。', signFirst: '请先登录。', shopK: '店铺的 Eravon 地址', shopNone: '尚未绑定 · 绑定后才能上架', link: '绑定', busy: '正在接入', back: '可以关闭此页，返回 AI。',
    badApp: ['无法接入该应用', '本站可接入 ChatGPT、Grok Bot、网页版 Grok、Gemini、Claude、Antigravity 与你电脑上的程序。其他 AI 请使用代理令牌。'], grokWeb: 'Grok 网页版', badLink: ['链接不完整', '请在 AI 中重新接入。'], gone: ['该接入请求已过期', '请在 AI 中重新接入。'], full: '已接入 10 个 AI。请先断开一个。', set: '打开「接入 AI」',
    phT: '选择照片', phAdd: '选择照片', phMore: '继续添加', phBusy: (n, m) => `正在上传 ${n}/${m}`, phDone: n => `已上传 ${n} 张 · 可返回 AI`, phBad: n => `${n} 张无法读取。请更换照片。`, phGone: ['该链接已过期', '请让 AI 重新给出链接。'], phFull: '该链接已满。请让 AI 重新给出链接。',
    short: '让自己的 AI 找商品、处理订单、打理店铺', rowN: n => `已接入 ${n} 个`,
  } }, 'connect');
  const errBox = t => el('div', { class: 'err' + (t ? ' on' : ''), role: 'alert' }, t || '');
  const at = () => location.origin + '/mcp', MAKER = { chatgpt: ['ChatGPT', 'OpenAI'], grok: ['Grok Bot', 'SpaceXSI (xAI)'], grokweb: ['Grok', 'SpaceXSI (xAI)'], gemini: ['Gemini', 'Google'], antigravity: ['Antigravity', 'Google'], claude: ['Claude', 'Anthropic'] };
  const steps = l => el('ol', { class: 'guide side aisteps' }, l.filter(Boolean).map((x, i) => el('li', { class: 'gstep' }, el('span', { class: 'num' }, String(i + 1)), el('div', {}, x))));

  /* ---------- 接入页 ---------- */
  const told = (l, note) => [steps(l.map(x => el('p', {}, x))), note ? el('p', { class: 'hint' }, note) : ''];
  const ways = { chatgpt: () => told(T.chatgpt, T.chatgptNote), grok: () => told(T.grok, T.grokNote), gemini: () => told(T.gemini, T.geminiNote), claude: () => told(T.claude), antigravity: () => told(T.antigravity, T.antigravityNote), other: () => told(T.otherSteps, T.otherNote) };
  const NAMES = { chatgpt: 'ChatGPT', grok: 'Grok Bot', gemini: 'Gemini', claude: 'Claude', antigravity: 'Antigravity' }, SITES = { chatgpt: ['https://chatgpt.com/plugins'], grok: ['https://grok.com/connectors', T.grokWeb], gemini: ['https://gemini.google.com/apps'], claude: ['https://claude.ai/customize/connectors'] };
  async function pageSet(box) {
    const acct = await A.me(), addr = el('code', { class: 'mono', id: 'ai-addr', tabindex: '0' }, at()), pane = el('div', { class: 'aiway' });
    const tabs = el('div', { class: 'seg', role: 'tablist' }, ['chatgpt', 'grok', 'gemini', 'claude', 'antigravity', 'other'].map(k => el('button', { type: 'button', role: 'tab', 'data-k': k, onclick: () => pick(k) }, NAMES[k] || T.other)));
    const pick = k => { $$('button', tabs).forEach(b => { const on = b.dataset.k === k; b.classList.toggle('on', on); b.setAttribute('aria-selected', on); }); pane.replaceChildren(...[ways[k]()].flat(), SITES[k] ? el('div', { class: 'acts' }, el('a', { class: 'btn', href: SITES[k][0], target: '_blank', rel: 'noopener' }, T.openApp(SITES[k][1] || NAMES[k]), icon('ext', 14))) : ''); };
    const con = el('div', { id: 'ai-list' }), tok = el('div', { class: 'stack', id: 'tokens' });
    box.replaceChildren(el('a', { class: 'acctup', href: 'me.html' }, icon('left', 16), S.acctMenu), el('div', { class: 'pagehead' }, el('h1', {}, T.t), el('p', { class: 'lede' }, T.lede)),
      acct ? el('section', { class: 'sec first' }, el('h2', {}, T.conT), con) : null,
      el('section', { class: 'sec' + (acct ? '' : ' first') }, el('h2', {}, T.addr), el('div', { class: 'box' }, el('div', { class: 'row' }, addr, el('button', { type: 'button', class: 'btn sm primary', id: 'ai-copy', onclick: e => A.copyText(at(), e.currentTarget, addr) }, S.copy)))),
      el('section', { class: 'sec' }, el('h2', {}, T.addT), tabs, pane),
      el('section', { class: 'sec', id: 'ai-eravon' }, el('h2', {}, T.evT), el('p', { class: 'evp' }, T.evP), steps(T.ev.map(x => el('p', {}, x))), el('p', { class: 'hint' }, T.evNote)),
      acct ? el('section', { class: 'sec', id: 'ai-tokens' }, tok) : '');
    pick('chatgpt');
    if (acct) { conBox(con); A.tokensBox(tok, T.tkT); }
  }
  async function conBox(host) {
    let l = [], armed = null; try { l = (await A.api('GET', '/me/connections')).connections; } catch (e) { host.replaceChildren(el('p', { class: 'note' }, S.netErr)); return; }
    const draw = () => host.replaceChildren(l.length ? el('div', { class: 'box' }, l.map(c => el('div', { class: 'row', 'data-con': c.id }, el('span', { class: 'k' }, c.name || T.here),
      el('span', { class: 'v' }, el('span', { class: 'faint' }, [c.acts ? T.acts : T.reads, c.usedAt ? T.used(A.fmtTime(c.usedAt)) : T.unused].join(S.sep)),
        el('button', { type: 'button', class: 'btn sm' + (armed === c.id ? ' danger' : ''), onclick: async () => {
          if (armed !== c.id) { armed = c.id; draw(); setTimeout(() => { if (armed === c.id) { armed = null; draw(); } }, 4000); return; }
          armed = null; try { l = (await A.api('DELETE', '/me/connections/' + c.id)).connections; A.toast(T.offDone); } catch (e) { A.toast(S.netErr); } draw();
        } }, armed === c.id ? T.off2 : T.off))))) : el('p', { class: 'faint', id: 'ai-none' }, T.none));
    draw();
  }

  /* ---------- 同意书：AI 把浏览器送来的那一页 ---------- */
  const stop = (box, [h, p], ...acts) => box.replaceChildren(el('div', { class: 'paid' }, el('div', { class: 'pmark', html: ICON.x }), el('h1', {}, h), el('p', { class: 'hint center' }, p), acts.length ? el('div', { class: 'acts' }, acts) : ''));
  const setLink = () => el('a', { class: 'btn', href: 'connect-ai.html' }, T.set);
  async function pageAsk(box, id) {
    let q; try { q = await A.api('GET', '/connect/' + encodeURIComponent(id)); } catch (e) { return e.code === 'E_NOT_FOUND' ? stop(box, T.gone) : stop(box, [S.netErr, ''], el('button', { type: 'button', class: 'btn primary', onclick: () => location.reload() }, S.retry)); }
    let acct = await A.me(), mode = null; const [name, maker] = MAKER[q.maker] || [q.name, null], err = errBox();
    const leave = async (m, body) => {
      go.disabled = no.disabled = true; err.classList.remove('on');
      try { const r = await A.api(m, '/connect/' + encodeURIComponent(id), body); box.replaceChildren(el('div', { class: 'paid' }, el('div', { class: 'pmark' + (body ? ' ok' : ''), html: body ? ICON.check : ICON.clock }), el('h1', {}, body ? T.busy : T.no), el('p', { class: 'hint center' }, T.back))); location.href = r.to; }
      catch (e) { if (e.code === 'E_NOT_FOUND') return stop(box, T.gone); no.disabled = false; paint(); err.textContent = e.code === 'E_FORBIDDEN' ? T.full : e.code === 'E_RATE' ? S.rate : S.netErr; err.classList.add('on'); if (e.code === 'E_AUTH') { acct = null; draw(); } }
    };
    const go = el('button', { type: 'button', class: 'btn primary', id: 'ai-yes', onclick: () => leave('POST', { acts: mode === 'acts' }) }, T.yes), no = el('button', { type: 'button', class: 'btn', id: 'ai-no', onclick: () => leave('DELETE') }, T.no);
    const paint = () => { go.disabled = !acct || !mode; };
    A.backTo = q.maker; /* 从哪个 AI 的授权窗口来：去钱包 app 签完要回那里 */
    const sign = () => A.openLogin(a => { acct = a; draw(); });
    function shopRow() {
      const l = acct.sellers || [];
      return el('div', { class: 'row', id: 'ai-shop' }, el('span', { class: 'k' }, T.shopK), l.length ? el('span', { class: 'v mono' }, l.map(A.short).join(S.sep)) : el('span', { class: 'v' }, el('span', { class: 'faint' }, T.shopNone),
        el('button', { type: 'button', class: 'linkbtn', id: 'ai-bind', onclick: () => { const sh = sheetOf(T.shopK, A.bindForm(() => { sh.close(); acct = A.session.account; draw(); }, { title: false })); } }, T.link)));
    }
    function draw() {
      box.replaceChildren(el('div', { class: 'askai' }, el('h1', {}, maker ? T.askT(name) : T.askHere(name)),
        acct ? el('div', { class: 'box' }, el('div', { class: 'row' }, el('span', { class: 'k' }, T.acct), el('span', { class: 'v' }, el('span', {}, acct.nickname || acct.buyerNickname || acct.username || A.short(acct.address)), el('button', { type: 'button', class: 'linkbtn', id: 'ai-change', onclick: async () => { await A.logout(); acct = null; draw(); sign(); } }, T.change))),
          mode === 'acts' ? shopRow() : null) : el('div', { class: 'bindrow' }, el('div', {}, el('small', {}, T.signFirst)), el('button', { type: 'button', class: 'btn primary', id: 'ai-login', onclick: sign }, S.login)),
        el('div', { class: 'field' }, el('div', { class: 'lab' }, el('span', { id: 'ai-mode' }, T.mode)), el('div', { class: 'gkinds one', role: 'radiogroup', 'aria-labelledby': 'ai-mode' }, ['reads', 'acts'].map(k => el('label', { class: 'gkind' }, el('input', { type: 'radio', name: 'aimode', value: k, checked: mode === k, onchange: () => { mode = k; draw(); const x = $(`input[value=${k}]`, box); if (x) x.focus({ preventScroll: true }); } }), el('b', {}, T.m[k][0]), el('small', {}, T.m[k][1]))))),
        el('ul', { class: 'asknotes' }, el('li', {}, T.never), el('li', {}, maker ? T.goes(maker) : T.goesHere)), err, el('div', { class: 'acts ends' }, no, go)));
      paint();
    }
    draw();
  }
  function pageConnect() {
    const box = $('#connectai'), q = new URLSearchParams(location.search), e = q.get('e'), r = q.get('r');
    /* 从 AI 那边带过来的：服务器按请求头选语言，中间经 AI 的服务器转过一手的没有那一项，落到英文。照浏览器自己的语言再认一次；在本站里换过语言的不动 */
    if ((e || r) && !document.referrer.startsWith(location.origin + '/')) {
      const mine = (navigator.languages || [navigator.language || '']).map(l => l.toLowerCase().split('-')[0]).find(l => ['zh', 'en', 'es', 'ar', 'fr', 'id'].includes(l)) || A.LANG;
      if (mine !== A.LANG) return location.replace((mine === 'zh' ? '/' : `/${mine}/`) + 'connect-ai.html' + location.search);
    }
    if (e) return stop(box, e === 'app' ? T.badApp : T.badLink, setLink());
    A.loadCatalog().catch(() => { }).then(() => r ? pageAsk(box, r) : pageSet(box));
  }

  /* ---------- 选图页：AI 传不了照片时，用这一页交给它。不用登录，链接只收图 ---------- */
  async function pagePhotos() {
    const box = $('#photos'), key = new URLSearchParams(location.search).get('k') || '', path = '/api/pictures/' + encodeURIComponent(key);
    let shown = [], most = 40;
    const load = async () => { const r = await fetch(path); if (!r.ok) throw r.status; const v = await r.json(); shown = v.pictures; most = v.most; };
    try { await load(); } catch (e) { return stop(box, e === 404 ? T.phGone : [S.netErr, '']); }
    const inp = el('input', { type: 'file', accept: 'image/*', multiple: true, hidden: true, id: 'ph-in' }), grid = el('div', { class: 'phgrid' }), say = el('p', { class: 'hint center', role: 'status', id: 'ph-say' }), err = errBox();
    const word = el('span', {}, T.phAdd), key_ = el('label', { class: 'btn primary lg', id: 'ph-pick' }, inp, word);
    const draw = () => { grid.replaceChildren(...shown.map(p => el('img', { src: p.url, alt: '' }))); word.textContent = shown.length ? T.phMore : T.phAdd; say.textContent = shown.length ? T.phDone(shown.length) : ''; };
    /* 照片先在这台设备上缩小再传：省流量，也认得手机拍的各种格式；缩不了的原样交给服务器 */
    const small = async f => { try { const b = await createImageBitmap(f, { imageOrientation: 'from-image' }), k = Math.min(1, 1600 / Math.max(b.width, b.height)), c = document.createElement('canvas'); c.width = Math.round(b.width * k); c.height = Math.round(b.height * k); const x = c.getContext('2d'); x.fillStyle = '#fff'; x.fillRect(0, 0, c.width, c.height); x.drawImage(b, 0, 0, c.width, c.height); return await new Promise(r => c.toBlob(r, 'image/jpeg', .82)) || f; } catch (e) { return f; } };
    inp.onchange = async () => {
      const l = [...inp.files]; inp.value = ''; if (!l.length) return; err.classList.remove('on'); key_.classList.add('off'); inp.disabled = true; let bad = 0, full = false, net = false;
      for (const [i, f] of l.entries()) {
        if (shown.length >= most) { full = true; break; } say.textContent = T.phBusy(i + 1, l.length);
        try { const r = await fetch(path, { method: 'POST', body: await small(f) }); if (r.status === 429) { full = true; break; } if (r.status === 400 || r.status === 413) bad++; else if (!r.ok) throw r.status; else { const p = await r.json(); if (!shown.some(x => x.sha256 === p.sha256)) shown.push(p); draw(); } } catch (e) { net = true; break; }
      }
      key_.classList.remove('off'); inp.disabled = false; draw();
      const m = net ? S.uploadErr : full ? T.phFull : bad ? T.phBad(bad) : ''; if (m) { err.textContent = m; err.classList.add('on'); }
    };
    box.replaceChildren(el('div', { class: 'paid photos' }, el('h1', {}, T.phT), grid, say, err, key_)); draw();
  }

  /* 「我的」里的入口：买家与卖家同一处。已接入的写出个数 */
  function entry(acct) {
    const n = el('span', { class: 'faint', id: 'ai-count' }, '');
    if (acct) A.api('GET', '/me/connections').then(r => { if (r.connections.length) n.textContent = T.rowN(r.connections.length); }, () => { });
    return el('a', { class: 'aicard', id: 'ai-entry', href: 'connect-ai.html' }, el('span', { class: 'meta' }, el('b', {}, T.t), el('small', {}, T.short)), n, icon('right', 14));
  }
  A.ai = { T, entry };
  A.pages = Object.assign(A.pages || {}, { connectai: pageConnect, photos: pagePhotos });
})();
