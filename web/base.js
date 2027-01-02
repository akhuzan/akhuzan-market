/* 圣山市场 · Akhuzan Market 前端底层：文字、图标、小件、数据、接口、登录、顶栏、卡片。
   代码公开。排序由服务器照公开的代码算（/api/rank）。卖家与买家写的文字一律经 textContent 进页面。 */
(function () {
  'use strict';
  /* 推广链接（?by=<邀请码>，旧的是 ?ref=<地址>）：进站时记在本机，先到的留着；注册或登录时一并交给服务器，写进账号（只记第一个）。
     服务器按账号的这条记录认推广人。旧链接指着上手页，转到开店页 */
  try {
    const q = new URLSearchParams(location.search), r = q.get('by') || q.get('ref');
    if (r && /^(0x[0-9a-fA-F]{40}|[0-9a-f]{8})$/.test(r)) {
      if (!localStorage.getItem('am.ref')) localStorage.setItem('am.ref', JSON.stringify(r.toLowerCase()));
      if (/\/seller-start\.html$/.test(location.pathname)) location.replace('join.html?by=' + r);
    }
  } catch (e) { }
  /* 图片载入后淡入（样式表里用这个开关） */
  document.documentElement.classList.add('imgfx');
  /* 换页：新页先不显示（样式表里 html:not(.ready) 把 body 藏起来），浏览器便一直显示旧页；
     打开时发出的请求都回来、画好之后一次显示，正文轻轻落定。最多等 0.45 秒；样式表另有 0.6 秒的保底，脚本出错也会显示 */
  (function () {
    const root = document.documentElement;
    if (root.classList.contains('ready')) return;
    let pend = 0, done = false, quiet;
    const show = () => { if (done) return; done = true; requestAnimationFrame(() => root.classList.add('ready')); };
    const settle = () => { clearTimeout(quiet); quiet = setTimeout(() => { if (!pend) show(); }, 30); };
    const f0 = window.fetch.bind(window);
    window.fetch = function (...a) {
      if (done) return f0(...a);
      pend++;
      const p = f0(...a);
      p.then(r => r.clone().arrayBuffer().catch(() => {}), () => {}).then(() => { pend--; if (!pend) settle(); });
      return p;
    };
    setTimeout(show, 450);
    document.addEventListener('DOMContentLoaded', () => setTimeout(() => { if (!pend) settle(); }, 0));
    window.addEventListener('pageshow', e => { if (e.persisted) root.classList.add('ready'); });
  })();
  document.addEventListener('load', e => { if (e.target && e.target.tagName === 'IMG') e.target.classList.add('ld'); }, true);
  document.addEventListener('error', e => { if (e.target && e.target.tagName === 'IMG') e.target.classList.add('ld'); }, true);
  /* 页面各处用「条件 ? 节点 : null」拼子节点。原生的 replaceChildren 与 append 会把 null 写成字样「null」，
     这里统一：null、undefined、false 不进页面，数组摊开。本站的页面只跑自己的代码，改这两处不碰别人 */
  for (const name of ['replaceChildren', 'append']) {
    const raw = Element.prototype[name];
    Element.prototype[name] = function (...kids) { return raw.apply(this, kids.flat(Infinity).filter(k => k != null && k !== false)); };
  }
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const qs = new URLSearchParams(location.search);
  const B = document.body.dataset;
  const PAGE = B.page, ROOT = B.root || '';
  /* 两个区：买家区(逛、买、看自己的订单)与卖家区(上架、看店铺的订单与咨询)。一个账号，两组页面，各有各的导航 */
  const ZONE = B.zone === 'seller' ? 'seller' : 'buyer';
  /* 界面语言：中文、英文、西班牙文、阿拉伯文、法文、印尼文。后几种的文字在各自的语言包里（web/lang/<语言>.js；卖家区、费用、
     公开数据等几页另加 <语言>-more.js，都在本文件之前载入），没写到的一条用英文。EN：标点与数字照西文排；DL：商品等数据只有中英两份，读哪一份 */
  const LANG = ['en', 'es', 'ar', 'fr', 'id'].find(l => document.documentElement.lang.startsWith(l)) || 'zh';
  const EN = LANG !== 'zh', DL = EN ? 'en' : 'zh', LOC = { zh: 'zh-Hans', en: 'en', es: 'es', ar: 'ar-u-nu-latn', fr: 'fr', id: 'id' }[LANG];
  const overlay = (a, b) => { if (!b) return a; const plain = x => x && typeof x === 'object' && !Array.isArray(x), o = Object.assign({}, a); for (const k of Object.keys(b)) o[k] = plain(a[k]) && plain(b[k]) ? overlay(a[k], b[k]) : b[k]; return o; };
  const PACK = overlay(window.AMLANG || {}, window.AMLANG2);
  /* 一份文字：{zh, en} 里取一份，再盖上语言包里同名的一节 */
  const words = (both, part) => overlay(both[DL], PACK[part]);

  /* ---------- 界面文字(照产品文案规矩：能不写就不写，状态「状态 · 补充」，报错两段) ---------- */
  const S = words({
    zh: {
      sample: '样张 · 商品、卖家、订单与链上记录均为示例',
      preview: '预览版，尚未开放交易', enterPreview: '进入预览', promoNote: '开站期活动：介绍卖家入驻，6 个月内分得市场仲裁收入的 30%', locked: '尚未开放交易',
      findT: '搜索', findNone: '没有匹配的选项', calPrev: '上个月', calNext: '下个月', favOn: '已收藏', favOff: '已取消收藏', fav: '收藏', close: '关闭', copied: '已复制', copy: '复制', linkCopied: '已复制链接', top: '回到顶部', cancel: '取消', inApp: '在应用中继续', ok: '确定', save: '保存', edit: '编辑', send: '发送', retry: '重试',
      netErr: '无法连接服务器。请稍后重试。', loadErr: '无法读取目录。请刷新页面。',
      toai: { k: '发给 AI 助手', copied: '已复制，粘贴给 AI 助手', filed: '商品包已下载，步骤已复制，请一起发给 AI 助手', ready: '商品包已备好', sign: '由装有 Eravon 的 AI 助手签名，把它给你的链接在本浏览器中打开。', wait: '等待验证', bind: '由装有 Eravon 的 AI 助手签名' }, refund: '退款地址', refundPh: '0x…（选填）', addrErr: '地址格式无效。请填写 0x 开头的 40 位十六进制地址。',
      phases: n => `分 ${n} 期`, priceFrom: 'USDC 起', left: n => n === 1 ? '仅剩 1 件' : `余 ${n} 件`, soldOut: '无货',
      dur: (n, u) => `${n} ${{ d: '天', h: '小时', m: '分钟' }[u]}`, deliverIn: t => `${t}交付`, firstIn: t => `首期 ${t}交付`, howK: '交付方式', depK: '卖家押金', depEnough: '足够开案', depLack: '不足 · 无法开案', fundNeed: '本单所需押金', fullText: '全文', sep: ' · ', comma: '、', digital: '数字交付', physical: '实物交付', fromCity: c => `${c}发货`, fromNone: '不设置', fromSearch: '搜索省份、国家或地区', fromProv: '国内省份', fromCountry: '国家或地区', fromEmpty: '无匹配项', doneN: n => `成交 ${n} 单`, disputesN: n => `争议 ${n} 次`, noDisputes: '无争议', depOk: '押金足够', depShort: '押金不足',
      rec: '推荐', latest: '最新', priceUp: '价格从低到高', priceDn: '价格从高到低', price: '价格', clearHist: '清除浏览记录', histCleared: '已清除浏览记录', code: '排序代码', all: '全部', allCats: '全部分类',
      noFav: '暂无收藏', noSeen: '暂无浏览记录', noFollow: '暂无关注的店铺', noMatch: '没有符合条件的商品', noResult: q => `未找到与「${q}」相关的商品`, tryCats: '请换个关键词，或按分类浏览。', resetF: '清除筛选', noItems: '暂无商品',
      samplePay: '样张数据 · 付款链接不可用', sampleVerify: '样张数据 · 链上无对应记录', payStage: n => `在 Eravon 中支付第 ${n} 期`, firstStage: p => `首期 ${p} USDC`,
      pay: '在 Eravon 中付款', payQr: '扫码付款', payQrT: '用手机上的 Eravon 扫码', reviewed: '已审核',
      deliver: '交付期限', deliverV: t => `判官接案后 ${t}内`, confirm: '确认期限', confirmV: t => `交付后 ${t}内`, shipFrom: '发货地', limitK: '限单', limitV: (m, l) => `共 ${m} 单 · 余 ${l} 单`,
      viewTerms: '查看条款', detail: '详情', delivery: '交付', descT: '商品说明', deliveryT: '交付说明', onBoard: '全文已上链', hashOnly: '仅摘要上链 · 正文由卖家另行提供', descSha: '商品说明全文（含图片）SHA‑256', deliverySha: '交付说明全文 SHA-256', termsSha: '条款全文 SHA-256', pubT: '公开条款', ownT: '补充说明', leadT: '期限',
      raw: { k: '查看原文', copy: '复制原文', same: '已在本机重算，与摘要相符', diff: '与摘要不符', running: '正在重算', none: '卖家只把摘要上链，原文另行提供。',
        t: { goods: '商品说明原文', delivery: '交付说明原文', terms: '条款原文' },
        what: { goods: '商品名、正文、供网站识别的标记，以及每张图片的 SHA-256。换一张图，摘要就变。', delivery: '交付与确认期限、公开条款、卖家的补充说明，三段合在一起。', terms: '商品说明与交付说明全文，加上价格、各项期限、退款档位、判官与收款地址。买家付款认的是这一份，Eravon 中称为条款哈希。' } }, terms: '条款', tiers: '退款档位', refundPct: p => `退 ${p}%`, phaseT: '分期', phaseN: i => `第 ${i} 期`,
      openedOn: d => `${d} 开店`, onSaleK: '在售', doneK: '已完成', alsoAgent: '也接代购', viewAll: '全部',
      enter: '进入店铺', completedV: n => `已完成 ${n} 单`, ask: '咨询', askOff: '该店铺未开通咨询',
      fd: { stuck: '协商不成？', how: '由判官依双方证据裁决。在 Eravon 中打开该订单，点「申请退款」即发起。', t: '申请退款', k: '发起争议', both: v => `双方各预付诉讼费 ${v} USDC，由败诉方支付。`, own: '卖家已在开案时预付，你在申请退款时预付。裁决退款的，由卖家向你补还；裁决不退款的，由你承担。', tier: '卖家已在开案时预付，你在申请退款时预付。承担方以裁决所依的退款档位为准。',
        late: '卖家逾期未提交交付的，可全额取回货款，无需预付。', keep: v => `请在钱包中预留 ${v} USDC 与少量 ETH。`, talk: '与卖家协商', ask: '期望退款比例', deal: '谈好全额退的，由卖家在 Eravon 中直接退款。谈好只退一部分的，在订单中申请部分退款。', go: '联系卖家', off: '该店铺未开通咨询。请在 Eravon 的案内消息中协商。',
        clock: t => `确认期限剩余 ${t}，过期后不能再发起争议。`, claim: '申请退款', need: v => `申请时，钱包中需有 ${v} USDC 与少量 ETH。`, past: '确认期限已过，不能再发起争议。卖家尚未结清货款的，仍可协商。', say: (o, t, p) => `订单 ${o}「${t}」：收到的商品存在问题，希望协商退款 ${p}%。具体情况：` },
      disputesT: '争议', disputesItem: '本商品以往的争议', reviews: '评价', reviewsN: n => `评价 ${n}`, buyerOk: '订单买家', order: '订单',
      noReviews: '暂无评价', chain: '链上记录', boardTx: '公告板交易', termsHash: '条款哈希', listingHash: '上架文档哈希', sellerKey: '卖家地址', catalog: '目录数据', expiry: '链接有效至',
      settle: '结算', g_item: '商品', g_seller: '卖家', g_contracts: '合约', g_review: '审核', g_images: '图片', network: '网络', block: '区块', postedAt: '发布时间', vault: '押金金库', fundAvail: '可用押金', usdc: 'USDC 代币', boardC: '公告板', deployer: '公共部署器', standard: 'Eravon 标准合约', verifierC: '验证器', pass: '通过', imageN: i => `图 ${i}`, open: '在区块浏览器中打开', copyV: '复制', photoSrc: '图片出处', openSrc: '打开出处页', openImg: '打开原图',
      prev: '上一张', next: '下一张', disputes: n => n ? `争议 ${n} 次` : '无争议',
      sameShop: '同店商品', similar: '相似商品', more: '更多', seeAll: n => `全部 ${n} 件`, countN: n => `${n} 件商品`, loadMore: '加载更多',
      follow: '关注', following: '已关注', followOn: '已关注店铺', followOff: '已取消关注', shopItems: '商品', shopReviews: '评价', shopChain: '链上记录', since: '开店', depositU: '押金 USDC', completed: '已完成订单', disputesK: '争议',
      referrer: '中间人', shopAcct: '店铺账号',
      notFound: '未找到该商品，可能已下架。请返回首页。', notFoundShop: '未找到该店铺。请返回首页。', home: '返回首页',
      filter: '筛选', min: '最低', max: '最高', phasedOnly: '分期交付', netAny: '全部网络', apply: '完成',
      recent: '最近搜索', clear: '清除',
      /* 核对 */
      verify: '核对', verifying: '核对中', v_posted: '公告板交易', v_doc: '上架文档哈希', v_terms: '条款哈希', v_fields: '价格、期限与退款档位', v_text: '商品名与说明', v_block: '分类、交付方式与发货地', v_images: '图片哈希', v_live: '未下架、未过期', v_fund: '押金', v_ok: '相符', v_bad: '不符', v_na: '无法读取', v_fundV: a => `可用 ${a} USDC`, v_rpc: n => `来自 ${n} 个节点`,
      /* 登录与账号 */
      login: '登录', logout: '退出', loggedOut: '已退出', loginT: '登录',
     
      sigErr: '签名无效。请确认用该地址对整段消息签名。', walletDenied: '钱包未签名。请重试。',
      needLogin: '请先登录。', delAcct: '删除账号', delAcct2: '再点一次删除', delDone: '已删除账号', profile: '资料', nickname: '昵称', city: '所在地', bio: '简介', avatar: '头像', changeAvatar: '更换头像', avBuyer: '头像', avShop: '店铺头像', avHint: '买家头像只给你咨询过的店铺看；店铺头像公开。', avUploading: '上传中', saved: '已保存', nickPh: '至多 24 字', bioPh: '至多 120 字',
      /* 消息 */
      msgs: '消息', noMsgs: '暂无消息', msgPh: '输入消息', msgNote: '会话可导出为证据 · 收货地址与下单后的沟通请在 Eravon 中进行', msgTooLong: '消息过长。请控制在 2000 字以内。', rate: '操作过于频繁。请稍后重试。', you: '我', pickConv: '选择会话',
      report: '举报', reportT: '举报', rp_prohibited: '不可出售的品类', rp_mismatch: '图文与实际不符', rp_scam: '诈骗或引导站外交易', rp_other: '其他', reportNote: '补充说明（选填）', reported: '已提交举报',
      /* 订单 */
      ordersT: '我的订单', buyerAddr: '买家地址', addAddr: '查看订单', addrPh: 'Eravon 买家地址 0x…', buyerWhy: 'Eravon 买家身份的地址，用于下单。添加后，其链上订单同步到本站。用外部钱包或本站账号登录的，登录地址仅作站内账号，不用于交易。', removeAddr: '移除',
      bw: { on: '已开启', off: '开启通知', turnOn: '为该地址开启订单通知', turnOff: '关闭该地址的订单通知', k: '订单通知的买家地址', none: '未开启',
        hint: '另外添加的地址，开启后服务器会记下它属于你的账号，关闭即删除。登录用的与验证过的地址默认开启，关闭后不再通知。',
        login: '登录后可开启订单通知', noChannel: '已开启 · 请在「我的 › 通知」中开启一种通知方式', full: '订单通知已达 20 个地址。请先关闭不再使用的地址。' },
      noOrders: '暂无订单', ordAll: '进行中的订单', noLive: '没有进行中的订单', st: { pending: '待开案', opened: '待交付', delivered: '待确认', disputed: '争议中', closed: '已结案' },
      outShort: { refunded: '已结案 · 退款', released: '已结案 · 已付给卖家', settled: '已结案 · 和解', ruled: '已结案 · 裁决', resigned: '已结案 · 退款', lapsed: '已结案 · 判官未裁决' },
      tr: { exportT: '导出为证据', exportNote: '下载整段会话，带本站签名。在 Eravon 争议中上交证据时拖入此文件。', marks: '标出订单的开单位置', go: '下载', done: '已下载', orderLine: (t, p, s) => `${t} 开单 · ${p} USDC · ${s}`,
        lede: '会话双方可在消息页把整段会话导出为证据文件，文件带本站签名。在这里核验，文件留在本机。', signerK: '签名地址', pick: '选择文件', drop: '或把文件拖到这里',
        ok: '本站签发 · 内容完整', other: '签名有效 · 非本站签发', bad: { shape: '不是会话记录文件', digest: '内容被改过', signature: '签名无效' },
        conv: '会话', about: { item: '商品', agent: '代购' }, buyer: '买家账号', seller: '卖家账号', at: '导出时间', count: '消息', countV: n => `${n} 条`, orders: '订单',
        link: { quote: '此请求的报价下开单', named: '买家账号登记的地址', given: '导出方指明' }, show: '查看正文', hide: '收起正文', mark: (a, t) => `开单 ${a} · ${t}`, who: { buyer: '买家', seller: '卖家' }, reqT: '代购请求' },
      pd: { t: '公开数据', lede: '',
        nav: { stops: '停用名单', rank: '排序代码', files: '原始文件', verify: '核验会话记录' }, catalog: '商品目录', agents: '代购名单', seeItems: '查看商品', seeAgents: '查看代购', raw: 'JSON 原文', rawJs: '原文件', upd: t => `更新于 ${t}`, more: n => `再显示 ${n} 条`,
        catN: (n, m) => `${n} 件商品 · ${m} 家店铺`,
        heads: '已读取至', headV: (b, t) => `第 ${b} 块 · ${t}`, guildK: '行会地址',
        agN: n => `${n} 位代购`,
        stLede: '被停用的卖家与代购不再显示在本站；链上已有的订单照常进行。', stN: n => `${n} 个地址`, stNone: '暂无停用的地址',
        stTh: ['地址', '依据的订单', '说明', '日期'],
        rkLede: '推荐、搜索与代购名单的次序由服务器按这段代码计算，输入只有公开目录与你账号的记录；成交数、评价、押金与价格不参与。以下为正在运行的源码。', rkN: n => `${n} 字节`, rkOwn: '我的规则', rkSpec: '排序规范', rkRepo: '在 GitHub 查看' },
      rulT: '判决记录', rulLede: '', rulGuild: '查看判决书全文', rulNone: '暂无裁决', rulDecided: p => `退款 ${p}%`, rulRung: n => `第 ${n + 1} 档`, rulTx: '判决交易', rulEntry: '裁决记录编号', rulOrder: '订单地址', rulAll: '全部判决记录', myKeys: '卖家地址',
      zWants: '求购', zItems: '商品', zShop: '店铺', termsT: '条款', unset: '未设置', unbound: '未绑定', onSaleN: n => `在售 ${n} 件`, setsN: n => `${n} 套模板`, buyerNick: '买家昵称', buyerNickHint: '只给你咨询的店铺看；不填显示地址缩写。', buyerFace: '买家资料', buyerAvHint: '头像与昵称只给你咨询的店铺与代购看。', rmAvatar: '移除头像', shopProfileT: '店铺资料', shopName: '店名', shopHint: '以上资料公开显示。', myKeysT: 'Eravon 卖家地址', noKeys: '尚未绑定卖家地址', keyHow: '绑定后，该地址的商品与订单显示在这里。', viewShop: '查看店铺页', depT: '押金', needLoginSeller: '登录后使用卖家区', noConvBuyer: '暂无咨询', noConvSeller: '暂无买家咨询', acctT: '账号', sOrdersT: '店铺订单', sMsgsT: '买家咨询', noSOrders: '暂无订单',
      addBtn: '添加', delBtn: '删除',
      hp: { t: '客服', hi: '请选择咨询方式', back: '返回', ai: '问 AI', aiS: '回答网站使用问题，可按订单地址查询订单', man: '问客服', manS: '由客服人员回复，需要等待', ph: '输入问题', eg: ['怎样付款？', '没收到商品怎么办？', '诉讼费由谁承担？', '怎样出售商品？', '我的订单到哪一步了？'], aiNote: '回答由 AI 生成，可能有误。对话保存 90 天，供客服查看，不带你的账号；点右上角可清除。请勿输入密码、助记词或私钥。', busy: '正在回答', wipe: '清空对话', wide: '在消息页打开', yes: '是这张', no: '都不是', ord: '订单', toBuyer: '退给买家', toSeller: '付给卖家', isIt: a => `是这张订单：${a}`, notIt: '不是这些订单。', over: '转给客服', gave: '以下是我与 AI 的对话：', me: '我', colon: '：', cut: '回答未完整。可继续提问。', eAi: '暂时无法回答。请稍后重试。', eNo: '无法回答这个问题。', eDay: '提问次数已达上限。请稍后再试。', needIn: '登录后可向客服发送消息。', orMail: '也可以写信至', wait: '客服回复后，会显示在这里与「消息」中。', noti: '开启通知' },
      pv: { k: '隐私', order: '隐私订单', goods: '商品信息不公开', goodsS: '链上只公布商品说明的哈希，商品、链接与规格不公开，只提供给你和代购；发生争议时，提供给判官。', ruling: '判决书只公布哈希摘要', rulingS: '发生争议的，链上只公布判决书原件的哈希。',
        def: '默认勾选隐私模式', defS: '发送代购请求与购买商品时，自动勾选隐私选项。', turned: '已按你的设置勾选隐私选项，请核对后再次发送。',
        text: '商品说明', read: '查看', save: '下载原件', sumK: '商品说明摘要', checkT: '付款前核对', compare: '请在 Eravon 付款页打开「商品说明」，展开「详细信息」，核对摘要与下面完全一致；再打开「交付说明」，核对文字与下面一致。不一致的，请勿付款。', differs: '原件与链上的摘要不一致，请勿付款。',
        open: '这条报价没有隐藏商品信息，内容已在链上公开。', noDigest: '这条报价的条款没有写明判决书只公布哈希摘要。', rulingK: '判决书', digest: '只公布哈希摘要', unlinked: '卖家地址未绑定到你的账号，买家看不到这条报价。', link: '绑定卖家地址',
        noText: '本站没有这张订单的原件。', login: '登录后可以下载原件。',
        view: '查看原件', asked: '判官已收到这项要求。', prove: '请先验证这张订单的买家地址，再提出要求。', proveGo: '验证地址', signIn: '登录后可以提出要求。',
        sell: { note: '买家要求商品信息不公开：商品说明、条款与补充说明在链上只公布哈希，交付说明只写固定的隐私条款。退款档位的文字会公开，请勿写入商品信息。', ruled: '买家要求判决书只公布哈希摘要，公开条款会写明。', ask: '买家要求的，判决书只公布哈希摘要', terms: '约定条款', eKeep: '商品说明原件没有存好，请重试。', changed: '链上的商品说明摘要与原件不一致。请在 Eravon 撤下这条报价，重新导入商品包，导入后不要改动。' } },
      sup: { t: '联系客服', lede: '客服解答网站使用问题。', chat: '站内消息', send: '发送消息', mail: '邮箱', desk: '客服', ask: '客服咨询', judge: '圣山契约行会同时担任判官，客服不讨论争议中的案情。请在 Eravon 的案内消息中陈述与举证。', safe: '客服不会索要密码、助记词或私钥。', note: '客服只解答使用问题，不讨论争议中的案情' },
      nt: { k: '通知', push: '浏览器推送', pushOn: '本机已开启', pushOff: '未开启', pushNo: '此浏览器不支持推送', pushDenied: '已在浏览器设置中拒绝', turnOn: '开启', turnOff: '关闭', devices: n => `共 ${n} 台设备`,
        tg: 'Telegram', tgOn: '已绑定', tgOff: '未绑定', tgLink: '绑定', tgUnlink: '解除绑定', tgOpen: '在 Telegram 中打开并点「开始」', tgWait: '等待绑定 · 链接 10 分钟内有效',
        test: '发送测试通知', testSent: '已发送', testNone: '尚未开启通知。请先开启一种通知方式。',
        ml: { k: '邮箱', t: '绑定邮箱', addr: '邮箱地址', send: '发送验证码', code: '验证码', sent: x => `验证码已发送至 ${x}，10 分钟内有效。`, ok: '确认绑定', again: '重新发送', only: '只用于接收通知，不用于登录。', done: '已绑定邮箱', eAddr: '请填写有效的邮箱地址。', eTake: '该邮箱无法接收邮件。请更换邮箱。', eDay: '验证码发送次数已达上限。请明天再试。', eSend: '验证码发送失败。请稍后重试。', eCode: '验证码不正确。', eOld: '验证码已失效。请重新发送。',
          offT: '关闭邮箱通知', offP: '关闭后，邮箱地址从服务器删除。', offDone: '已关闭邮箱通知', offAgain: '需要时可在「我的 › 通知」中重新绑定。', offStale: '链接已失效', offStaleP: '该邮箱可能已解除绑定。' },
        hint: '', ios: 'iPhone 与 iPad 须将本站添加到主屏幕，并从主屏幕打开后开启。',
        bar: '尚未开启通知', barGo: '开启通知', eDenied: '浏览器拒绝了通知权限。请在浏览器的网站设置里允许通知。', eFail: '开启失败。请稍后重试。' },
      tk: { none: '暂无令牌', make: '新建令牌', label: '用途（选填）', labelPh: '我的 AI 代理', nth: n => `令牌 ${n}`, gone: '本机没有保存原文', revoke: '吊销', revoke2: '再点一次吊销', revoked: '已吊销',
        used: t => `最近使用 ${t}`, unused: '尚未使用', until: t => `${t} 到期`, full: '令牌已满 5 枚。请先吊销一枚。',
        hint: '令牌可读写会话、发送代购请求、提交代购声明与评价，管理收藏、关注与通知种类；无法修改资料、退货条例、密码与卖家地址，也无法动用资金。原文只存在本机，退出登录即清除。' },
      tz: { k: '显示时区', sys: '跟随系统', pick: '选择时区', search: '搜索城市、地区或 UTC+8', hint: '', none: '无匹配项' },
      acctMenu: '我的账户', mOrders: '订单', mSettings: '设置', secOverview: '概览', secAccount: '账户', secSecurity: '安全', secPrivacy: '隐私', acctAddr: '账号地址', loginBy: '登录方式', bySig: '钱包签名', sessionK: '登录状态', signedIn: '已登录', notIn: '未登录', delAcctHint: '资料、头像与登录状态随即删除；已发出的咨询消息保留给对方。', clearHint: '清除本设备上的记录、买家地址与登录状态；账号在服务器上的记录不受影响。',
      fe: { t: '费用', guild: '查看行会报价',
        site: '本站', siteV: '本站不收取上架费、展示费与成交佣金，不出售展示位。',
        quote: '判官的报价', quoteBy: '圣山契约行会的统一报价，取自链上。',
        standby: '待命费', standbyV: p => `成交价的 ${p}%`, lit: '诉讼费', litV: p => `成交价的 ${p}%，只在发生争议时产生`,
        accept: '接单期', acceptV: '最长 18 小时', ruling: '裁决期', rulingV: '证据交齐后一般 10 天内；特殊情况可以延后，最长为争议提出后 90 天',
        deposit: '押金与结算', depositBy: '订单的款项由 Eravon 合约保管与分配。',
        d1: '买家只支付货款。',
        d2: p => `开案时，合约从卖家的押金金库划出押金，数额为待命费与诉讼费之和，即成交价的 ${p}%。押金不足时无法开案。`,
        d3: '订单完成、和解、卖家退款或判官裁决时，待命费付给判官。判官未接案、辞任或逾期未裁决时，待命费退回卖家。',
        d4: '未发生争议时，押金中的诉讼费全额退回卖家。',
        d5: 'Eravon 合约无主，协议本身不收取任何费用。',
        dispute: '发生争议时',
        s1: p => `买家申请退款时预付诉讼费，数额为成交价的 ${p}%。`,
        s2: '判官裁决后，买家预付的诉讼费付给判官。',
        s3: '卖家押金中的诉讼费按裁决所依的退款档位处理：该档约定由卖家承担的，转给买家；约定由买家承担的，退回卖家。不退款一档由买家承担，全额退款一档由卖家承担。',
        s4: '未经裁决结案的，买家预付的诉讼费退回买家。',
        ex: '算例', amount: '成交价', buyer: '买家', seller: '卖家', judge: '判官',
        c1: '无争议，买家确认收货', c2: '争议，裁决全额退款', c3: '争议，裁决不退款',
        pays: v => `支付货款 ${v}`, gets: v => `收到货款 ${v}`, back: v => `收回货款 ${v}`, noCost: '不承担费用', costP: v => `承担待命费 ${v}`, costL: v => `承担诉讼费 ${v}`, costPL: v => `承担待命费与诉讼费 ${v}`, getP: v => `收到待命费 ${v}`, getPL: v => `收到待命费与诉讼费 ${v}`,
        gas: '链上手续费', gasV: '由所在链收取。发布、开案与提交交付由卖家支付，付款与确认收货由买家支付。',
        ref: '推广与中间人', refV: '推广分成、中间人分成与行会会费均出自判官的收入，不向买卖双方另行收取。', refGo: '帮助推广' },
      bd: { t: '绑定地址', evHint: '买家或卖家身份均可', wallet: '外部钱包', waitT: '请在 Eravon 中确认', wait: '选择买家或卖家身份并点「登录」。完成后本页自动继续。不花费 Gas。', note: '绑定后，该地址也可登录本账号。', add: '绑定', done: '已绑定', addr: '绑定的地址', doneSub: '可关闭本页，回到原来的页面。', hadT: '该地址此前已绑定', had: '该地址此前已绑定到本账号，本次未新增地址。请重试，并选择要绑定的新地址。' },
      op: { title: '开店', by: '邀请你开店', someone: t => `…${t}`, h: '来圣山市场开店', lead: '卖给世界各地的买家，收 USDC。', pts: [['不收上架费和佣金', '判官的待命费按成交价的 2.5% 收，从订单里扣。'], ['货款先存进这张单的合约', '买家确认收货后付给你，本站不经手。'], ['没有货源也能做', '接代购请求，加价由你自己定。']],
        reg: '注册', make: '注册并开店', userPh: '3 至 24 位，小写字母或数字', passPh: '至少 8 位', or: '或', ev: '用 Eravon', wal: '用钱包', had: '已有账号？', gone: '邀请链接已失效，仍可注册开店。',
        shopT: '你的店铺', ava: '头像，选填', name: '店名', eName: '请填写店名。', city: '所在地', how: '你想怎么做', sell: ['卖自己的商品', '有现货，或自己做的东西'], agent: ['做代购', '替买家从淘宝、京东等平台买'], cont: '继续', skip: '稍后再填', look: '先进入市场，稍后再填',
        left: n => `还差 ${n} 步开张`, all: '都准备好了', allS: '商品审核通过后公开。', allA: '声明审核通过后进代购名单。', enter: '进入卖家区', next: t => `下一步：${t}`, go: '继续', toList: '回到清单', done: '已完成',
        s: { acct: ['注册账号', '', ''], shop: ['店铺资料', '店名与所在地', '填写'], bind: ['绑定卖家地址', '在电脑上安装 Eravon，订单和货款在那里收', '去绑定'], terms: ['退货条例', '已有一份常用的，看过就能用', '设置'], list: ['上架第一件商品', '开案要押金：卖 100 USDC 备 7.5，结案后退回', '上架'], agent: ['提交代购声明', '开案要押金：成交 100 USDC 备 7.5，结案后退回', '填写'] },
        words: '备份助记词', wordsS: '忘记密码时用它找回账号', backup: '备份', kept: '助记词已备份', who: '推广人' },
      rf: { t: '帮助推广', lede: '把卖家或代购介绍到圣山市场。开站期活动：经你的推广链接注册的卖家与代购，自行会登记起 6 个月内每成交一单，圣山契约行会从市场仲裁中所得的收入里，向你分成 30%。',
        share: '分成比例', shareV: '行会登记卖家后 6 个月内 30%', term: '开站期活动', termV: '比例与期限如有调整，在本页公布，只适用于此后登记的卖家；已登记的照原来的分成', from: '分成来源', fromV: '判官的待命费与诉讼费，不向买卖双方另行收取',
        how: '结算方式', howV: '行会在链上发布分成声明，由合约自动分账；行会提取该单费用时到账',
        steps: [['绑定收款地址', '绑定钱包或 Eravon，得到推广链接。'], ['分享推广链接', '卖家或代购通过链接注册本站账号。'], ['卖家上架或报价', '首件商品通过审核，或首次向买家报价后，行会在链上发布分成声明，并登记该卖家。'], ['自动分成', '登记后 6 个月内开案、由本行会仲裁的订单，按声明分账。每个卖家地址只计一次。']],
        card: '我的推广', copyLink: '复制推广链接', copied: '已复制', lockIn: '登录后得到推广链接', lockBind: '绑定后得到推广链接', bind: '绑定钱包或 Eravon', go: '生成推广链接',
        due: '应得分成', accounts: '注册账号', sellers: '开店卖家', orders: '分成订单', addr: '收款地址', change: '更换', other: '绑定其他地址',
        registered: '已生成推广链接', changed: '已更换收款地址', withdraw: '撤回登记', withdraw2: '再点一次撤回', withdrawn: '已撤回登记',
        decls: '分成声明', declV: (net, p, d, u) => `${net} · ${p}% · 每位卖家 ${d} 天 · 有效至 ${u}`, declTx: '查看链上声明',
        eTaken: '该地址已被登记。请更换地址。', eFixed: '行会已为该地址发布分成声明，地址不可更改。', partner: '长期合作的中间人由行会另行约定。', guild: '联系行会', by: '推广人',
        faq: '常见问题', qa: [
          ['可以用推广链接给自己开店吗？', ['可以。用一个账号领取推广链接，再通过这条链接注册另一个账号开店。这家店成交后，判官所得费用的 30% 分到你的推广地址，相当于给自己的店减免。', '已经上过架或提交过代购声明的账号，不能再记到推广链接名下。']],
          ['开站期活动什么时候截止？', ['截止日期还没有定，预计持续几个月到半年，定下后在本页公布。', '截止后不再接受新的登记。截止前已发布的分成声明照常有效，仍按 30% 分满 6 个月。']],
          ['开站期开店，押金可以减免吗？', ['押金不减免，开案时照常划出待命费和诉讼费。通过自己的推广链接开的店，可以拿回其中一部分：', ['待命费：订单完成后付给判官，其中 30% 分到你的推广地址。', '诉讼费：没有争议时全额退回。发生争议的，由败诉方承担：你胜诉时不承担；败诉时，其中 30% 分到你的推广地址。']]],
        ] },
      ru: { t: '我的规则', setK: '当前规则', nameK: '名称', namePh: '规则名称', none: '未设置任何条件', shareB: '复制分享链接', resetB: '恢复默认', reset2: '再点一次恢复', resetDone: '已恢复默认', linkCopied: '已复制分享链接',
        badLink: '无法读取链接中的规则。请向分享者重新获取链接。', spec: '规则格式', colon: '：',
        rank: '排序', filt: '过滤', std: '卖家标准', forAgents: '代购',
        setHint: '',
        filtHint: '过滤掉的商品不显示在列表中；直接打开商品链接仍可查看。',
        stdHint: '',
        agHint: '',
        hideSellers: '屏蔽的店铺', addrPh: '地址 0x…', hideCats: '屏蔽的分类', chains: '只看这些网络', delivery: '交付方式', any: '不限', priceMax: '价格上限', assurance: '只看这些来源',
        depositMin: '押金不低于', completedMin: '成交不少于', noDisputes: '没有争议记录', sinceDays: '经营满', bound: '店铺已绑定账号', onFail: '不符合时', mark: '提示', hide: '隐藏',
        hideAgents: '屏蔽的代购', disputesMax: '争议不多于', agSince: '经营满', unitU: 'USDC', unitN: '单', unitD: '天', unitT: '次',
        hidden: n => `已按我的规则隐藏 ${n} 件`, hiddenAg: n => `已按我的规则隐藏 ${n} 位`, paused: '我的规则已暂停', showAll: '显示全部', resume: '恢复', manage: '管理规则',
        pass: '符合标准', short: w => `未达标准 · ${w}`, stdK: '卖家标准',
        why: { deposit: n => `押金低于 ${n} USDC`, completed: n => `成交少于 ${n} 单`, disputes: '有争议记录', since: n => `经营不满 ${n} 天`, bound: '店铺未绑定账号', disputesMax: n => `争议多于 ${n} 次`, agSince: n => `经营不满 ${n} 天` },
        block: '屏蔽', unblock: '取消屏蔽', blocked: '已屏蔽 · 不再显示在列表中', unblocked: '已取消屏蔽', blockedShop: '已屏蔽该店铺', blockedAgent: '已屏蔽该代购',
        importT: '采用规则', importLede: '将替换当前的过滤与卖家标准；排序方式不变。', adopt: '采用', adopted: '已采用', emptySet: '该规则未设置任何条件',
        sum: { sellers: n => `屏蔽 ${n} 家店铺`, cats: n => `屏蔽 ${n} 个分类`, chains: s => `只看 ${s}`, delivery: s => `只看${s}`, priceMax: n => `价格不超过 ${n} USDC`, assurance: s => `来源只看 ${s}`, std: s => `卖家：${s}`, stdHide: '不符合的不显示', agHide: n => `屏蔽 ${n} 位代购`, ag: s => `代购：${s}`,
          deposit: n => `押金不低于 ${n} USDC`, completed: n => `成交不少于 ${n} 单`, since: n => `经营满 ${n} 天`, disputesMax: n => `争议不多于 ${n} 次` } },
      rk: { t: '推荐算法', k: '排序方式', server: '服务器推荐', local: '自定义排序（本机）', toLocal: '改用自定义排序', toLocal2: '再点一次确认', toServer: '改回服务器推荐', setLocal: '已改用自定义排序', setServer: '已改回服务器推荐',
        hintServer: '服务器按你账号的记录排序，各设备一致；记录加密存放。', hintServerGuest: '',
        hintLocal: '浏览记录只保存在本设备。本设备未填写代码时，使用不含个人记录的服务器排序。',
        hintSwitch: '改用后，服务器上的浏览记录将被删除；收藏与关注不受影响。',
        codeK: '排序代码', codeNone: '未填写', codeSet: '已填写', histK: '浏览记录', exportK: '我的记录', exportV: '导出', source: '排序代码' }, legalK: '条款与隐私', addrNone: '尚未添加买家地址',
      payWait: '等待付款', payCheck: '正在核对付款', payPart: (a, b) => `已到账 ${a} USDC，还差 ${b} USDC`, cancelOnly: '已结案 · 买家取消', readingList: '正在读取',
      depChecking: '正在核对押金', depNoPay: '卖家押金不足', depNoPayHint: '该网络上的卖家押金不足以开案。请换一个网络，或咨询卖家。', depNoQuote: '卖家押金不足，暂时无法付款',
      quoteGone: '这条报价已失效', quoteGoneSub: '请回到会话，在这次请求上重新点「报价」。', quoteBack: '返回会话', tabDone: '已完成，可以关闭本页', tabDoneSub: '原来的页面已接着往下走。', keyLogin: '用它登录', keyLoginHint: '设为登录方式后，可用该地址登录本店。在 Eravon 中换钥后，回到这里换到新地址。', oldLink2: '在 Eravon 中导入后即更新这件商品，旧版随之下架。更早导入的旧版，请在 Eravon 中手动下架一次。', otherShop: n => `该地址是店铺「${n}」的卖家地址，但尚未绑定到那家店的账号，所以登录的是一个新账号。请退出，用原来的方式登录，再在「我的 › 安全」中绑定这个地址。`,
      settling: '确认中', chainNow: '链上状态', chainSame: '相符', chainAhead: s => `链上为「${s}」，页面稍后更新`, chainNone: '无法读取链上状态。请稍后重试。', chainUnopened: '尚未开案', paidSeen: v => `链上已到账 · ${v} USDC`, paidNot: '链上未见款项', reading: '正在读取链上状态', eSettling: '链上最新状态尚在确认中。请稍后重试。', unchecked: '无法核对链上状态',
      /* 回执：买家付款后，卖家凭它认出订单、开案 */
      rcp: {
        busy: '正在通知卖家', told: '已通知卖家开案', wait: '等待链上到账，到账后通知卖家', fail: '未能通知卖家', notyet: '卖家尚未收到回执', late: '已过开案期限，可在 Eravon 中取回货款', lapsed: '已过开案期限，链上未见付款。请重新下单。', low: v => `押金不足 · 该订单需要 ${v} USDC，补足后才能开案`, noshop: '卖家没有在本站收取回执。请复制回执，自行发给卖家。',
        retry: '重试', copy: '复制回执', paste: '贴入回执', pasteT: '贴入付款回执', pasteHint: '付款后没有回到本站的，在 Eravon 的订单页复制回执，贴在这里，卖家才能开案。', ph: 'eravon-receipt:…', go: '通知卖家', bad: '回执格式无效', none: '回执对应的商品不在本站', unpaid: '链上未见款项。请稍后重试。',
        t: '待开案', hint: '在 Eravon 卖家席的「订单」页点「粘贴回执」，订单随即开案。', all: n => `复制全部回执（${n}）`, open: '在 Eravon 中开案', openAll: n => `全部开案（${n}）`, hintOpen: '在 Eravon 中核对后点「开案」。没有打开的，复制回执，在「订单」页点「粘贴回执」。', left: '开案期限', pk: '用 AI 代理开案',
      },
      stLine: { pending: '已付款 · 等待卖家开案', opened: '已开案 · 等待交付', delivered: '已交付 · 等待确认收货', disputed: '争议中 · 等待裁决' },
      leftSeat: p => `已结案 · 判官辞任，退 ${p}%`,
      noJudge: { resigned: '已结案 · 判官辞任，全额退款', declined: '已结案 · 没有判官接案，全额退款', undrawn: '已结案 · 没有赶上抽签，全额退款' },
      out: { released: '已结案 · 已付给卖家', refunded: '已结案 · 全额退款', settled: p => `已结案 · 和解退 ${p}%`, ruled: p => `已结案 · 裁决退 ${p}%`, resigned: '已结案 · 全额退款', lapsed: p => `已结案 · 逾期未判，退 ${p}%` },
      dl: { deliverBy: '交付期限', confirmBy: '确认期限' }, leftT: t => `剩 ${t}`, overdue: '已到期',
      cause: ['已结案 · 交付超期，全额退款', '已结案 · 判官未接案，全额退款', '已结案 · 订单过期，全额退款', '已结案 · 卖家退款', '已结案 · 买家取消，全额退款'],
      evNo: { declined: '判官没有接案', undrawn: '没有赶上抽签' },
      ev: { paid: '付款', opened: '开案', delivered: '交付', confirmed: '确认收货', disputed: '申请退款', settled: '和解', ruled: '裁决', resigned: '判官辞任', lapsed: '未裁决 · 按默认比例', refunded: '退款', closed: '结案' },
      act: { confirm: '确认收货', dispute: '申请退款', cancel: '取消订单', show: '查看订单', addr: '发收货地址', saddr: '看收货地址', claim: '提交交付', refund: '退款', settle: '和解要约' }, timeline: '详情', dRec: '链上记录', dInfo: '订单信息', unread: '尚未核对', hide: '收起', orderAddrK: '订单地址', stageOf: (a, b) => `第 ${a} 期，共 ${b} 期`,
      payNext: n => `支付第 ${n} 期`, writeReview: '写评价', reviewPh: '至多 500 字', reviewDone: '已发布评价', reviewDeny: '无法发布评价。请确认该订单由本账号购买，且尚未评价。',
      kc: { tag: '已在 Eravon 中换钥', go: '换到新地址', t: '换到新的卖家地址', lede: '请在 Eravon 中用新地址确认，不花费 Gas。确认后，店铺由新地址接续，旧地址停用，并留在店铺的地址记录中。', from: '旧地址', to: '新地址', act: '在 Eravon 中确认', copy: '复制确认链接', done: '已换到新地址', doneP: '店铺由新地址接续，旧地址已停用。', shop: '返回店铺', wait: n => `${n} 上尚未换钥，请先在 Eravon 中换完。`, log: '地址更换记录', used: '该地址已停用，请用换钥后的新地址登录。' },
      prove: { t: '验证买家地址', lede: '请在 Eravon 中点「确认」，证明该订单由你购买。不花费 Gas，每个买家地址只需验证一次。', acct: '本站账号', go: '在 Eravon 中验证', qr: '用手机上的 Eravon 扫码', phone: '手机浏览器需登录同一账号；无法登录时，可把返回的地址复制到此浏览器打开。', copy: '复制验证链接', wait: '等待 Eravon 确认', done: '已验证',
        later: '请用该订单的退款地址登录后评价。退款地址在 Eravon 中的，待 Eravon 更新后可评价。', busy: '正在验证', back: '请回到原来的页面继续。', login: '验证后，也可用该 Eravon 身份登录本账号。', taken: '该地址已是本站的另一个账号。请用它登录，或先删除那个账号。', bad: '验证未完成', stale: '链接已失效，请重新验证。', retry: '重试', who: '请登录发起验证的账号', notMine: '无法在此登录时，可复制本页地址，在已登录该账号的浏览器中打开。请勿发给他人。如果不是你本人发起的验证，请关闭此页。', copyPage: '复制本页地址', other: '切换账号' }, pendingGone: '移除',
      inEravon: '下单后的收货地址、沟通、确认收货、申请退款与取消订单请在 Eravon 中操作',
      lv: { pay: '付款', confirm: '确认收货', post: '发布一次', open: '每单开案', claim: '提交交付',
        quick: s => `最快确认 约 ${s} 秒`, none: '暂无数据', loading: '读取中', feeK: '付款手续费',
        sellHint: '手续费按当前链上价格估算，由所在链收取。发布、开案与提交交付由卖家支付，付款与确认收货由买家支付。',
        buyHint: '手续费由所在链收取，从你的 Eravon 钱包以 ETH 支付。' },
      digPay: '卖家在 Eravon 消息中交付。付款前请先在 Eravon 中开通消息。', digT: '在 Eravon 消息中收取', digNext: '开案后，卖家在消息中发来文件或内容。请先开通消息。', digNote: '交付内容：在 Eravon 消息中收取', autoK: '自动交付', autoT: '用 AI 代理自动交付', addrK: '收货地址', addrV: '判官接单后在 Eravon 的加密消息中发给卖家', addrNote: '收货地址不在本站填写。判官接单后，在 Eravon 打开该订单的「消息」，点输入框左边的定位图标，选好地址再点「发送」。判官只看到你发送了地址信息，看不到内容。',
      addrT: '下一步：发收货地址', addrNext: '判官接单后，在 Eravon 打开这笔订单的「消息」，点输入框左边的定位图标，选好地址再点「发送」。收货地址只保存在你自己的设备上，经端到端加密的消息发给卖家。判官只看到你发送了地址信息，看不到内容。',
      qty: '数量', qtyNote: (n, total) => `${n} 笔独立的订单 · 合计 ${total} USDC`, qtyMax: n => `至多 ${n} 件`, paidOf: (k, n) => `已付 ${k} / ${n} 单`, payRest: n => `继续付余下 ${n} 单`,
      phaseOpen: t => `上一期结束后开案。付款后最久等 ${t}，未开案则全额退回；开案前可随时撤单。`, phaseOpenHint: '开案期限只用于第 1 期。其后各期由 Eravon 按上一期推算，上一期结束后才开案。', byPrev: '按上一期推算',
      openK: '开案', openV: t => `付款后 ${t}内开案，否则全额退回\n开案前可随时撤单`, eOpen: '开案期限无效。请填写 1 至 72 的整数，或留空。', buyerOpen: '买家可自行开案',
      stk: { t: '库存', edit: '改库存', unl: '不限', left: n => `剩 ${n} 件`, out: '无货', taken: '已因卖完下架 · 补货后请在 Eravon 中重新发布', leftL: '剩余件数', leftPh: '10',
        step1: '请先在 Eravon 中将该商品的剩余件数改为相同数值。', openE: '打开 Eravon', ok: 'Eravon 中已改为相同数值', save: '提交', saved: '已更新', clear: '取消库存设置',
        hint: '本站与 Eravon 分别计数，均随开案递减，修改时两边须一致。Eravon 中计数用完时会下架该商品。', eNum: '件数无效。请填写 0 至 100000 的整数。', eOk: '请先在 Eravon 中改好并勾选确认。', eDeny: '该商品的上架记录未写明你的账号，或你尚未绑定其卖家地址。请登录对应的账号。', none: '该卖家地址暂无商品' },
      how: { t: '担保交易流程', steps: [['付款', '货款存入该订单的合约，卖家无法动用。开案前可随时撤单，全额退回。'], ['开案', '判官接案，卖家的押金锁定。你在 Eravon 消息里把收货地址发给卖家。'], ['交付', '卖家发货，提交凭证。'], ['确认', '你确认收货，货款付给卖家。'], ['有问题时', '先申请退货退款，或部分退款。协商不成的，发起争议，由判官按约法裁决。']],
        liveT: '链上实时 · 可核对', live: '', check: '' }, toEravon: '前往 Eravon 订单', copyFailT: '复制失败', copyFail: '浏览器不允许网页复制。请手动复制选中的文字。', sampleOpen: '样张数据 · 没有真实订单', reviewPics: '图片（选填，至多 6 张）', addPic: '添加图片', reviewEmpty: '评价内容为空。请填写文字或添加图片。',
      /* 我的 */
      meT: '我的', favT: '收藏', seenT: '足迹', followT: '关注', addrs: n => n ? `${n} 个地址` : '未添加', lang: '语言', langV: '简体中文', 
      rankT: '自定义排序代码', rankPh: 'function rank(items, ctx) {\n  return items;\n}', rankUse: '使用', rankReset: '清空代码', rankBad: '代码无法运行。请检查后重试。', rankOff: '当前站点不支持自定义排序。', rankSet: '已保存排序代码', rankUnset: '已清空排序代码',
      clearAll: '本机记录', clearAll2: '再点一次清除', cleared: '已清除本机记录', notSet: '未填写', sellerCenter: '卖家中心', sellItem: '上架商品',
      /* 付款结果 */
      st_opened: '已开案 · 等待交付', st_paid: '已付款 · 等待卖家开案', st_none: '尚未付款', st_lost: '请在「我的订单」中查看', lostS: '这次返回没有带上订单信息。已付款的订单列在「我的订单」里，请勿重复付款。', orderAddr: '订单地址', goOrders: '查看订单', goOn: '继续浏览',
      /* 卖家中心 */
      oldKeyT: '已解除绑定', oldKeyS: '还有未了结的订单，请在期限内开案、交付。了结后不再显示。',
      bindT: '绑定 Eravon 卖家地址', bindHint: 'Eravon 卖家身份的地址，用于发布商品与接单。绑定后，其上架记录与订单同步到本站。用外部钱包或本站账号登录的，登录地址仅作站内账号，不用于交易。', bindBtn: '绑定', bindDone: '已绑定', addKey: '添加地址', stLive: '已绑定 · 店铺已生效', stWait: '已绑定 · 商品写明本账号后生效', stOther: a => `已绑定 · 商品写的是另一个账号 ${a}`, otherHint: '请登录商品里写的那个账号，或在上架页用本账号重新生成标记块。', keysMax: '卖家地址已达 20 个。请先解除不再使用的地址。', unbind: '解除', unbindDone: '已解除',
      sellerT: '卖家中心', sellerAddr: 'Eravon 卖家地址', sellerPh: '0x…', listingsT: '上架记录', noListings: '该地址暂无上架记录', onSale: '在售', offSale: '未在售', sellerOrders: '订单',
      rv: { pending: '待审核', pass: '已通过', reject: '已驳回', invalid: '格式无效', quote: '报价 · 不进目录' },
      lg: { create: '新建账号', user: '用户名', userHint: '3 至 24 位，小写字母、数字、下划线与短横。', pass: '密码', newPass: '新密码', pass2: '确认密码', passHint: '至少 8 位 · 忘记密码时可用助记词重设', passHint2: '至少 8 位', working: '处理中', next: '下一步', back: '返回',
        forgot: '忘记了？', forgotT: '忘记用户名或密码', forgotHint: '用 Eravon 或钱包登录后重新设置，不需要原来的用户名和密码。', forgotIos: '该账号若用 Eravon 登录过，请在装有 Eravon 的设备上重新设置。', byWords: '用助记词重设', byWordsHint: '在本站新建的账号',
        pw: { k: '用户名和密码', t: '设置用户名和密码', t2: '重新设置用户名和密码', hint: '用于在其他设备上登录。忘记后，用 Eravon 或钱包登录即可重新设置。', skip: '暂不设置', set: '设置', none: '未设置', saved: '已保存', saved2: '已保存。其他设备上的登录随之退出。', removed: '已移除。其他设备上的登录随之退出。', off2: '再点一次移除' },
        noAcct: '没有账号？', or: '或使用用户名和密码', wallet: '用外部钱包登录', walletHint: 'MetaMask、Rabby 等浏览器钱包', walletWait: '请在钱包中确认', noWallet: '未检测到浏览器钱包',
        ph: { hint: 'MetaMask、OKX Wallet 等钱包 app', t: '选择钱包', s: '在钱包 app 里签名，再回到本页。', other: '其他钱包', otherS: '复制链接，在钱包自带的浏览器里打开', waitT: '等待签名', wait: '签名后回到本页，填钱包里显示的六位数字。', waitB: '签名后回到本页，填钱包里显示的六位数字。', again: '再次打开钱包', copyAgain: '再次复制链接', old: '已过期。请重新选择钱包。', codeT: '输入钱包里显示的数字', codeS: '钱包的签名页上有六位数字。只填在这里，不要发给任何人。', codeBad: '数字不对，请看着钱包里的再填一次。' },
        ev: { k: '用 Eravon 登录', hint: '在 Eravon 中选择身份并确认', seen: '你咨询的店铺可看到登录地址，并查到它在链上的订单。', waitT: '请在 Eravon 中确认登录', wait: '选择身份并点「登录」。完成后本页自动登录。', open: '打开 Eravon', none: '没有打开？请先安装或更新 Eravon。', get: '下载 Eravon',
          t: '登录', busy: '正在登录', done: '已登录', doneSub: '可关闭本页，回到原来的页面。', bad: '登录未完成', stale: '登录链接已失效。请重新登录。', sig: '签名无效。请重新登录。', other: '请在开始登录的浏览器中打开', otherSub: '可复制本页地址，粘贴到开始登录的浏览器。请勿发给他人。如果不是你本人在登录，请关闭此页。',
          rowK: '绑定的地址', rowHint: '可用这些地址登录本账号。', removed: '已移除。其他设备上的登录随之退出。', byAddr: 'Eravon 或外部钱包' },
        wordsHint: '请按顺序抄下这 12 个词。本站不保存其明文，忘记密码时只能凭它找回账号。', wrote: '已抄写', checkHint: '请填入你抄下的这两个词。', wordN: n => `第 ${n} 个词`, reveal: '显示', conceal: '隐藏', clearW: '清空', filled: (n, t) => `已填 ${n} / ${t}`, emptyWord: n => `第 ${n} 个词为空。请填写。`, badWord: n => `第 ${n} 个词不在词表里。请检查拼写。`,
        words: '助记词', wordsPh: '12 个英文词，空格分开', recoverT: '用助记词重设密码', recoverHint: '按顺序填入 12 个词，或将整组粘贴到第一格。', resetT: u => `为 ${u} 设新密码`, setT: '设用户名与密码', savePass: '保存',
        wrong: '用户名或密码错误。请重试。', locked: '连续输错 5 次，已锁定 15 分钟。请稍后重试。', taken: '用户名已被使用。请换一个。', eUser: '用户名格式无效。请用 3 至 24 位小写字母、数字、下划线或短横。', ePass: '密码太短。请至少用 8 位。', ePass2: '两次输入的密码不一致。请重新输入。',
        eWord: '助记词不一致。请对照抄写的助记词重新填写。', eWords: '助记词无效。请检查 12 个词的拼写与顺序。',
        byUser: u => `用户名 · ${u}`, byWallet: '钱包签名', change: '修改密码', cur: '当前密码', changed: '已修改密码', showWords: '查看助记词', show: '查看', wordsNote: '请勿将助记词交给任何人，也请勿向该地址转入资产。' },
      ag: { nav: '代购',
        destK: '寄往', home: '中国境内', sc: { home: '国内代购', abroad: '跨境代购', both: '国内 · 跨境' }, scopeL: '代购范围', anyScope: '全部范围', eScope: '尚未选择代购范围。请至少选择 1 项。', buyKindL: '代购类型', noneScope: '暂无该类代购', destL: '收货地', moreDest: n => ` 等 ${n} 地`,
        destHint: '进口税费由买家承担，报价注明含税的除外。', addrAsk: '此处只写城市。收货人、电话与详细地址，请在判官接单后通过 Eravon 的案内消息发给代购。消息端到端加密，判官只看到你发送了地址信息，看不到内容。',
        linksL: '链接', addLink: '添加商品', addBtn: '添加', linkMax: '链接已达 10 条。请分次发送。', removeLink: '移除', linkDup: '该链接已在列表中',
        noneForDest: (p, c) => `暂无接${p}并寄往${c}的代购`,
        ch: { post: '邮政小包与 EMS', express: '国际快递', line: '专线与集运' }, channelsK: '渠道', forwarderK: '合作转运', mergeK: '合箱', storageK: '免费仓储', storageN: n => `${n} 天`, yes: '可以', no: '不可以',
        abroadL: '跨境寄送', destPick: '可寄往的国家或地区', forwarderPh: '合作的转运公司或集运仓（选填）', mergeL: '可以把几单合成一箱寄', storageL: '免费仓储（天）',
        eDest: '尚未选择寄往地。请至少选择 1 个国家或地区。', eChan: '尚未选择渠道。请至少选择 1 种。', eStorage: '免费仓储天数无效。请填写 0 至 365。',
        abroadHint: '禁寄品由你按目的国规定把关，无法寄达的按退款档位退款。',
        stageL: '报价方式', stage: { all: '一口价（货款连运费）', goods: '货款单（签收后放款，运费合箱后另付）', freight: '运费单（合箱称重后）' }, stageShort: { all: '一口价', goods: '货款单', freight: '运费单' },
        abroadT: c => `寄往${c}`, freightL: '国际运费（元）', weightL: '计费重量（千克，选填）', dutyL: '含税：我代付目的国的关税、进口增值税与清关手续费',
        eFreight: '运费无效。请填写以元计、至多两位小数的金额。', eWeight: '重量无效。请填写以千克计、至多三位小数的数值。', moreLinksK: '同单的其他链接',
        freightTitle: c => `国际运费 · 寄往${c}`, abroadSellHint: '货款在海外签收后放款。商品入库、合箱称重后，按下列运价另开运费单。',
        freightK: '国际运费', weightK: '计费重量', dutyK: '进口税费', dutyBuyer: '买家自付', dutyPaid: '含税，代购代付', kg: g => `${(g / 1000).toLocaleString(undefined, { maximumFractionDigits: 3 })} kg`,
        tiersAbroad: {
          all: [[0, '照约定送达，凭证核对无误'], [50, '送达时部分破损，或约定的凭证不全'], [100, '未送达、丢件、商品与描述不符、被海关扣留或退运、属目的国禁寄，或货物因购货资金来路不法被追缴']],
          goods: [[0, '照约定送达，凭证核对无误；或代购已按约定运价开出运费单，买家逾免费仓储期仍未付款'], [50, '送达时部分破损，或约定的凭证不全'], [100, '未送达、丢件、商品与描述不符、被海关扣留或退运、属目的国禁寄，或货物因购货资金来路不法被追缴']],
          freight: [[0, '照约定寄出并送达'], [50, '送达时部分破损'], [100, '丢件、全损、被海关扣留或退运，或属目的国禁寄']] }, hero: '有 USDC，就能从中国买东西', heroSub: '淘宝、京东、拼多多等中国电商平台上的商品，你支付 USDC，由代购买下并寄到你手上。货款存在订单独立的智能合约里，收到之后经你确认，才放给代购。', noLink: '没有链接？上传图片或写几个字', pastePh: '粘贴商品链接或分享文字', find: '找代购',
        eLink: '无法识别链接。请粘贴以 http 或 https 开头的商品链接。', takes: '支持', any: '以及其他平台',
        how: [['找代购', '选收货的国家或地区，联系代购，发送需要购买的商品的链接或图片，计算到手总价'], ['付款', '代购报价后付款，代购购买后对接物流为你发货。订单在途期间，货款安全地放在订单的独立合约里'], ['收货', '收到后确认，货款才放给代购；没收到或不满意，可以向卖家申请全部或部分退款'], ['争议', '如果卖家拒绝申请，可以发起争议。双方各预付诉讼费，诉讼费由败诉方支付。判决记录公开，可在双方同意的情况下仅公布哈希摘要']],
        listT: '代购', page: '代购页', askAgent: '发送给该代购', noAgent: '未找到该代购', noAgentSub: '声明可能已撤回或停用。', notTaken: p => `该代购不接${p}的链接。请更换代购或链接。`, agentLede: '', agentRv: '买家评价', myPage: '你的代购页', all: '全部代购', goods: '本站商品', rule: '加价', capK: '每单上限', capV: v => `${v} 元`, capNone: '不限', proofs: '交付凭证', platsK: '接单平台', none: '暂无代购', noneFor: p => `暂无接${p}的代购`, found: p => `已识别 · ${p}`, anyPlat: '全部平台',
        more: n => ` 等 ${n + 3} 个`, fresh: '尚无成交', dep: v => `押金 ${v} USDC`, viewShop: '查看店铺页', recK: '记录',
        reqT: '代购请求', reqLede: '', linkK: '链接', spec: '规格与数量', specPh: '黑色 256GB，1 件', city: '收货城市', cityPh: '成都', note: '补充说明', notePh: '要官方店发货，开电子发票',
        pick: '选择代购', send: n => n ? `发给 ${n} 位代购` : '发出请求', pickMax: '已选满 5 位代购。请先取消一位。', ePick: '尚未选择代购。请至少选择 1 位。', eSend: '发送失败。请稍后重试。', change: '更换链接', toAgent: '向该代购发送请求',
        quote: '报价', quoting: '正在为一条代购请求报价', platPrice: p => `${p}标价`, quotePrice: '报价', noQuote: '等待代购报价', quoteOff: '已失效 · 不能付款', quoteStopped: '该代购已停用 · 不能付款', quoteBad: '格式无效 · 不能付款',
        endQuote: '不予报价', tiers: [[0, '照约定交付，凭证核对无误'], [50, '货已到，约定的凭证不全'], [100, '未交付、商品与描述不符、凭证校验未通过，或货物因购货资金来路不法被追缴']], reqsT: '收到的请求', noReqs: '暂无请求', view: '查看', quoteReady: '已上链 · 买家可在会话里付款', backConv: '返回会话', network: '网络',
        sT: '做代购', sLede: '', declT: '代购声明', declHint: '声明通过审核后显示在代购名单中。',
        platsL: '接单平台', ruleL: '加价说明', rulePh: '例如：大件与高价值商品另议', capL: '每单金额上限（人民币元，选填）', capPh: '留空为不限', capHint: '按单笔订单的平台标价合计，不含加价与运费。', eCap: '每单金额上限无效。请填 1 至 9,999,999 的整数，或留空。', proofsL: '交付凭证', save: '提交声明', saved: '已提交', withdraw: '撤回声明', withdrawn: '已撤回', editDecl: '修改声明', withdrawSure: '再点一次撤回', editNote: '改动后需重新审核，审核通过前不在代购名单里。只改加价比例的，无需重新审核。',
        st: { pending: '待审核 · 通过后出现在代购名单', pass: '已通过 · 已在代购名单', reject: '已驳回' }, stopped: '已停用 · 本站不再展示', ePlat: '尚未选择平台。请至少选择 1 个。', eRule: '尚未填写加价说明。请用一句话写明怎么加价。',
        steps: [['提交声明', '选择国内代购、跨境代购或两者兼做，写明接哪些平台、怎么加价、交付哪些凭证，等待审核。'], ['绑定卖家地址并备好押金', '报价用 Eravon 卖家地址发布，每笔订单开案时划出押金。'], ['收到请求后报价', '买家的链接显示在本页，逐条报价。'], ['在 Eravon 中发布', '报价上链后，买家在会话中付款。'], ['代买并更新进度', '开案后下单，在「订单 › 更新进度」中逐步更新，买家随即收到通知。运单号等凭证与验货照片经案内消息交给买家。']] },
      src: { k: '来源', own: '自有', price: '平台标价', yuan: v => `${v} 元`, proofsK: '交付凭证', check: '核对凭证', via: '凭证由卖家在 Eravon 案内消息中提供',
        asr: { verifiable: '可核对', recorded: '留证', sourced: '代购', own: '自有' }, asrAll: '全部来源',
        asrHint: { verifiable: '发票或序列号可在官方渠道查验', recorded: '订单与沟通记录已留证', sourced: '卖家在所列平台代为购买', own: '卖家自己的货或服务' },
        proof: { waybill: '运单号', invoice: '发票', serial: '序列号', record: '留证记录' },
        how: { waybill: '在快递公司官网查询签收记录', invoice: '在国家税务总局发票查验平台核对发票号码、开票日期与金额', serial: '在品牌官网查询序列号', record: '用 Zikaron 核对留证记录的哈希' },
        open: '打开查验平台', kind: '货源', kOwn: '自有', kBuy: '代购', link: '来源链接', linkPh: '粘贴商品链接或分享文字', plat: '平台', priceL: '平台标价（元）', proofsL: '承诺交付的凭证',
        eLink: '链接无效。请粘贴以 http 或 https 开头的商品链接。', eLinkNone: '尚未填写来源链接。请粘贴商品链接。', ePrice: '标价格式无效。请填写不超过两位小数的金额。', eProof: '尚未选择凭证。请至少选择 1 项。',
        c2cHint: '个人卖家的平台没有发票。请把确认期限定得短于该平台的确认收货期限，并在下单时留证。' },
      pw: { title: '发布中', name: '商品名称', desc: '商品说明', del: '交付说明', imgs: '图片', count: n => `${n} 张`, price: '价格', deliver: '交付期限', confirm: '确认期限', tiers: '退款档位', cat: '分类', from: '发货地', ref: '中间人', limit: '限单数', stages: '期数', none: '（空）', want: '商品包', got: '链上',
        every: '每秒读取链上记录', item: '商品号', dismiss: '移除', sample: '样张模式 · 不读取链上记录', waitPost: '等待在 Eravon 中发布', check: '核对', review: '审核', list: '上架', posted: '已上链', postedSettling: '已上链 · 确认中',
        good: n => `核对无误 · ${n} 项`, bad: n => `${n} 项与商品包不符`, listed: '已上架', view: '查看商品', listSoon: '已通过 · 确认后上架', listing: '已通过 · 正在写入目录' },
      rc: { 'M-BLOCK': '市场标记块缺失或无效', 'M-CATEGORY': '分类无效', 'M-GUILD': '候选判官中未包含圣山契约行会', 'M-IMAGE': '无可用图片', 'M-TEXT': '文字里有控制字符或改变书写方向的字符', 'M-TOKEN': '结算币不是该链的 USDC', 'M-OPEN': '开案期限超过 3 天', 'M-MISMATCH': '图文与实际不符或信息不足', 'M-PAUSED': '属于暂不上架的品类，见「条款与隐私」', 'M-OTHER': '其他' },
      rcN: ['资金过手、换汇、礼品卡与点卡', '他人数据与身份、证件', '冒充他人完成，如代写、刷评', '入侵与恶意软件', '博彩与成人内容', '毒品、武器、人身交易', '收益承诺、借贷、代币发行', '受全面制裁的人或地区', '赃物与仿冒品', '盗版与破解授权'], rcR: (c, t) => `约法 ${c} · ${t}`,
      /* 上架 */
      badImg: '无法读取该图片。请换一张图片。', remove: '移除', rmTier: '删除', optional: '（选填）', inDays: '（天）', tierWhen: '适用情形', tierPct: '退款比例', cover: '封面', uploading: '正在上传图片', uploadErr: '图片上传失败。请重试。',
      phaseWhat: '本期名称', phaseAmt: '金额', phaseDays: '交付期限', phaseNote: '本期补充说明', dayU: '天',
      defTiers: [[0, '照商品说明交付'], [30, '轻微瑕疵，不影响使用'], [100, '未交付或商品与描述不符']],
      eName: '名称为空。请填写商品名称。', eImg: '尚未添加图片。请至少添加 1 张。', ePrice: '价格无效。请填写大于 0 的价格。', ePricePh: '分期金额无效。请为每期填写大于 0 的金额。', eNet: '尚未选择网络。请至少选择 1 个。',
      eDd: '交付期限无效。请填写至少 1 天。', eCd: '确认期限无效。请填写至少 1 天。', eT2: '退款档位不足。请至少设置 2 档。', eT: '退款档位不完整。请为每档填写 0 至 100 的比例与适用情形。', eTdup: '退款比例重复。请为每档设置不同的比例。', eTends: '退款档位须从 0% 起、到 100% 止。请补上这两档。', ePh: '分期信息不完整。请为每期填写名称、金额与期限。',
      of: { btn: '报价', t: '单独报价', opt: '规格', qty: '件数', total: '总价', to: '寄往', days: '交付期限', note: '备注', notePh: '选填', make: '下载商品包', next: '商品包已下载。请在 Eravon 中导入并发布，买家随即可以在会话里付款。', eOpt: '请选择规格', eQty: '件数为 1 至 99 的整数', ePrice: '请填写大于 0 的总价，最多两位小数', eTo: '请选择收货地', net: '网络',
        card: '报价', waitB: '等待卖家发布', waitS: '尚未发布', again: '重新生成', live: '已发布', ref: '报价编号', hint: '总价含运费。一份报价成交一单。' },
      gapp: { foot: '下载圣山市场应用', go: '正在下载。完成后从通知栏打开；手机询问时，允许本浏览器安装应用。' },
      hs: { k: '添加到桌面', t: '把圣山市场放到桌面', s: '像应用一样打开，不用下载', add: '添加', how: '怎样添加', on: { s26: ['点「···」，再点「共享」', '在右下角；看得到「共享」的，直接点它'], s27: ['点「页面菜单」，再点「共享」', '在地址栏旁；看得到「共享」的，直接点它'], s18: ['点「共享」', '在屏幕底部'], addr: ['点「分享」', '在地址栏右边'], share: ['点浏览器的「分享」', '没看到的，先打开菜单'], dots: ['点「⋮」', '在右上角'], bars: ['点「☰」', '在右下角'], menu: ['点浏览器的菜单', '在右上角或底部'], wx: ['点右上角的「···」', ''], home: ['选「添加到主屏幕」', '往下滑就能找到'], more: ['选「添加到主屏幕」', '往下滑；没看到的，先点「查看更多」（View More）'], inst: ['选「安装并创建快捷方式」', '再选「安装」；有的版本写作「添加到主屏幕」'], sam: ['选「添加页面」，再选「主屏幕」', '地址栏里有安装图标的，直接点它'], edge: ['选「添加到手机」', '再选「安装」'], desk: ['选「添加到桌面」或「安装应用」', '没看到的，在「工具箱」或「更多工具」里找'], out: ['选「在浏览器打开」', '这个应用里加不了'], add: ['点「添加」', '桌面上就有了图标'], app: ['点「添加」', '「作为网页 App 打开」保持打开'], put: ['点「添加」或「安装」', '桌面上就有了图标'], then: ['再点顶上的「怎样添加」', ''], alt: '没有这一项的，用 Safari 打开本站再添加。', web: '打开后还是网页样子的，用 Chrome 或 Edge 再添加一次。' }, note: '第一次从桌面打开，要重新登录一次。', ok: '知道了', done: '已添加到桌面' },
      evq: { t: 'Eravon 是什么？', p: ['Eravon 是一个基于以太坊虚拟机的开源托管交易协议，由圣山契约行会开发，并免费提供给所有人使用。你在 Eravon 使用自己的私钥，安全且隐私地进行买卖交易。', '圣山市场是基于 Eravon 搭建的开源担保交易市场，如果你愿意，你也可以基于 Eravon 开发一座属于自己的市场。'] },
      kinds: { t: '提醒内容', messages: '新消息', trade: '请求与报价', orders: '订单进度', due: '期限提醒', watch: '收藏的商品与关注的店铺', dueT: '关闭期限提醒', dueW: '确认收货的期限将到、商品将到期时，不再通知你。过了确认期限，货款会付给卖家。', dueOff: '关闭提醒' },
      rehearsal: '演练站：只用测试网，这里的代币没有价值，数据随时会清空。', copyLink: '复制链接',
      gsl: { mine: '我的商品', title: { edit: '修改商品', renew: '续期', copy: '复制一件' }, edit: '修改', renew: '续期', copy: '复制一件', gone: '未找到这件商品', expired: '已到期', until: d => `有效至 ${d}`, soon: t => `${t}后到期，到期后不再接单`, packs: n => `${n} 个商品包`, posting: (n, t) => `已发布 ${n}/${t} 条`, allMatch: n => `${n} 条均与商品包一致`,
        keep: '仅改动价格、库存、运费或网络，无需重新审核。', again: '改动了商品内容，发布后需重新审核；审核通过前，本商品暂不展示。', oldLink: '新版发布后，请在 Eravon 中下架旧版。旧的付款链接在下架前仍可付款。', eCat: '请选择分类', ePhShip: '分期商品只能设一档运费。' },
      itemName: '商品名称', yourShop: '你的店铺', zipDone: n => `已生成 · ${n}`,
      pkgText: '商品说明（发布时原样填入 Eravon）', pkgCopy: '复制商品说明',
    },
    en: {
      sample: 'Sample · items, sellers, orders and chain records are examples',
      preview: 'Preview. Trading is not open yet.', enterPreview: 'Open the preview', promoNote: 'Launch offer: bring in a seller and get 30% of the market’s arbitration income for 6 months', locked: 'Trading not open yet',
      findT: 'Search', findNone: 'No option matches', calPrev: 'Previous month', calNext: 'Next month', favOn: 'Saved', favOff: 'Removed', fav: 'Save', close: 'Close', copied: 'Copied', copy: 'Copy', linkCopied: 'Link copied', top: 'Back to top', cancel: 'Cancel', inApp: 'Continue in the app', ok: 'OK', save: 'Save', edit: 'Edit', send: 'Send', retry: 'Retry',
      netErr: 'Unable to reach the server. Please try again later.', loadErr: 'Unable to read the catalog. Please refresh the page.',
      toai: { k: 'Send to AI assistant', copied: 'Copied. Paste it to your AI assistant', filed: 'Package downloaded and steps copied. Send both to your AI assistant', ready: 'The package is ready', sign: 'An AI assistant with Eravon signs it. Open the link it gives you in this browser.', wait: 'Waiting for the proof', bind: 'Signed by an AI assistant that has Eravon' }, refund: 'Refund address', refundPh: '0x… (optional)', addrErr: 'Invalid address. Please enter 0x followed by 40 hex characters.',
      phases: n => `${n} phases`, priceFrom: 'USDC and up', left: n => n === 1 ? 'Only 1 left' : `${n} left`, soldOut: 'Out of stock',
      dur: (n, u) => `${n} ${{ d: 'day', h: 'hour', m: 'minute' }[u]}${n === 1 ? '' : 's'}`, deliverIn: t => `${t} delivery`, firstIn: t => `first phase in ${t}`, howK: 'Delivered as', depK: 'Seller deposit', depEnough: 'Enough to open a case', depLack: 'Short · cannot open', fundNeed: 'Deposit this order needs', fullText: 'Full text', sep: ' · ', comma: ', ', digital: 'Digital delivery', physical: 'Shipped goods', fromCity: c => `Ships from ${c}`, fromNone: 'Not set', fromSearch: 'Search provinces, countries or regions', fromProv: 'Provinces of China', fromCountry: 'Countries and regions', fromEmpty: 'No match', doneN: n => `${n} order${n === 1 ? '' : 's'} completed`, disputesN: n => `${n} dispute${n === 1 ? '' : 's'}`, noDisputes: 'no disputes', depOk: 'deposit sufficient', depShort: 'deposit short',
      rec: 'For you', latest: 'Newest', priceUp: 'Price: low to high', priceDn: 'Price: high to low', price: 'Price', clearHist: 'Clear browsing history', histCleared: 'Browsing history cleared', code: 'Ranking code', all: 'All', allCats: 'All categories',
      noFav: 'No saved items', noSeen: 'No recently viewed items', noFollow: 'Not following any shops', noMatch: 'No items match these filters', noResult: q => `No items found for “${q}”`, tryCats: 'Please try another word, or browse by category.', resetF: 'Clear filters', noItems: 'No items yet',
      samplePay: 'Sample data · payment link unavailable', sampleVerify: 'Sample data · not on chain', payStage: n => `Pay phase ${n} in Eravon`, firstStage: p => `${p} USDC for phase 1`,
      pay: 'Pay in Eravon', payQr: 'Scan to pay', payQrT: 'Scan with Eravon on your phone', reviewed: 'Reviewed',
      deliver: 'Delivery', deliverV: t => `Within ${t} of the judge taking the case`, confirm: 'Confirmation', confirmV: t => `Within ${t} of delivery`, shipFrom: 'Ships from', limitK: 'Order limit', limitV: (m, l) => `${m} orders · ${l} left`,
      viewTerms: 'View terms', detail: 'Details', delivery: 'Delivery', descT: 'Description', deliveryT: 'Delivery notes', onBoard: 'Full text on chain', hashOnly: 'Digest on chain · the seller provides the text', descSha: 'Description, full text and images, SHA-256', deliverySha: 'Delivery notes, full text, SHA-256', termsSha: 'Terms, full text, SHA-256', pubT: 'Public terms', ownT: 'Additional notes', leadT: 'Windows',
      raw: { k: 'View the text', copy: 'Copy the text', same: 'Hashed again on this device: it matches', diff: 'Does not match the hash', running: 'Hashing', none: 'The seller put only the hash on chain and gives the text separately.',
        t: { goods: 'Description as hashed', delivery: 'Delivery notes as hashed', terms: 'Terms as hashed' },
        what: { goods: 'The name, the text, the block this site reads, and the SHA-256 of every picture. Change a picture and the hash changes.', delivery: 'The delivery and confirmation windows, the public terms and the seller’s additional notes, all in one.', terms: 'The full description and delivery notes with the price, the windows, the refund tiers, the judges and the payout address. This is what a buyer agrees to by paying; Eravon calls it the terms hash.' } }, terms: 'Terms', tiers: 'Refund tiers', refundPct: p => `${p}% refund`, phaseT: 'Phases', phaseN: i => `Phase ${i}`,
      openedOn: d => `Since ${d}`, onSaleK: 'On sale', doneK: 'Completed', alsoAgent: 'Also a buying agent', viewAll: 'All',
      enter: 'Visit shop', completedV: n => `${n} orders completed`, ask: 'Ask', askOff: 'This shop does not take enquiries',
      fd: { stuck: 'No agreement?', how: 'The judge rules on both sides’ evidence. Open the order in Eravon and choose “Request refund” to start.', t: 'Requesting a refund', k: 'Open a dispute', both: v => `Each side prepays a litigation fee of ${v} USDC; the losing party pays it.`, own: 'The seller prepaid when the case opened; you prepay when you request a refund. If a refund is ruled, the seller reimburses you; otherwise you bear the fee.', tier: 'The seller prepaid when the case opened; you prepay when you request a refund. The refund tier that is ruled determines who bears the fee.',
        late: 'If the seller misses the delivery deadline, you can reclaim the full price without prepaying.', keep: v => `Please keep ${v} USDC and a little ETH in your wallet.`, talk: 'Talk to the seller', ask: 'Refund requested', deal: 'If you agree on a full refund, the seller makes it directly in Eravon. For part of the price, ask for a partial refund on the order.', go: 'Contact seller', off: 'This shop does not take messages here. Please settle in the order’s messages in Eravon.',
        clock: t => `${t} left to confirm receipt. After that a dispute can no longer be opened.`, claim: 'Request a refund', need: v => `Requesting a refund requires ${v} USDC and a little ETH in your wallet.`, past: 'The confirmation window has passed and a dispute can no longer be opened. You can still agree with the seller until the seller collects the payment.', say: (o, t, p) => `Order ${o}, “${t}”: there is a problem with the item received. I would like to agree on a ${p}% refund. Details: ` },
      disputesT: 'Disputes', disputesItem: 'Past disputes over this item', reviews: 'Reviews', reviewsN: n => `Reviews ${n}`, buyerOk: 'Order’s buyer', order: 'Order',
      noReviews: 'No reviews yet', chain: 'On-chain records', boardTx: 'Board transaction', termsHash: 'Terms hash', listingHash: 'Listing hash', sellerKey: 'Seller address', catalog: 'Catalog data', expiry: 'Link valid until',
      settle: 'Settlement', g_item: 'Item', g_seller: 'Seller', g_contracts: 'Contracts', g_review: 'Review', g_images: 'Images', network: 'Network', block: 'Block', postedAt: 'Posted', vault: 'Deposit vault', fundAvail: 'Deposit available', usdc: 'USDC token', boardC: 'Board', deployer: 'Public deployer', standard: 'Eravon standard', verifierC: 'Verifier', pass: 'Passed', imageN: i => `Image ${i}`, open: 'Open in block explorer', copyV: 'Copy', photoSrc: 'Photo source', openSrc: 'Open source page', openImg: 'Open original',
      prev: 'Previous image', next: 'Next image', disputes: n => n ? `${n} dispute${n > 1 ? 's' : ''}` : 'No disputes',
      sameShop: 'From this shop', similar: 'Similar items', more: 'More', seeAll: n => `All ${n}`, countN: n => `${n} item${n === 1 ? '' : 's'}`, loadMore: 'Load more',
      follow: 'Follow', following: 'Following', followOn: 'Following this shop', followOff: 'Unfollowed', shopItems: 'Items', shopReviews: 'Reviews', shopChain: 'On-chain records', since: 'Open since', depositU: 'Deposit, USDC', completed: 'Orders completed', disputesK: 'Disputes',
      referrer: 'Referrer', shopAcct: 'Shop account',
      notFound: 'Item not found; it may have been unlisted. Please go back home.', notFoundShop: 'Shop not found. Please go back home.', home: 'Back to home',
      filter: 'Filter', min: 'Min', max: 'Max', phasedOnly: 'In phases', netAny: 'Any network', apply: 'Done',
      recent: 'Recent searches', clear: 'Clear',
      verify: 'Verify', verifying: 'Verifying', v_posted: 'Board transaction', v_doc: 'Listing hash', v_terms: 'Terms hash', v_fields: 'Price, windows and refund tiers', v_text: 'Name and description', v_block: 'Category, delivery and origin', v_images: 'Image hashes', v_live: 'Not revoked, not expired', v_fund: 'Deposit', v_ok: 'Matches', v_bad: 'Does not match', v_na: 'Unable to read', v_fundV: a => `${a} USDC available`, v_rpc: n => `From ${n} node${n === 1 ? '' : 's'}`,
      login: 'Sign in', logout: 'Sign out', loggedOut: 'Signed out', loginT: 'Sign in',
     
      sigErr: 'Invalid signature. Please sign the whole message with that address.', walletDenied: 'The wallet did not sign. Please try again.',
      needLogin: 'Please sign in first.', delAcct: 'Delete account', delAcct2: 'Click again to delete', delDone: 'Account deleted', profile: 'Profile', nickname: 'Name', city: 'Location', bio: 'About', avatar: 'Picture', changeAvatar: 'Change picture', avBuyer: 'Picture', avShop: 'Shop picture', avHint: 'Shops you have written to see your buyer picture; the shop picture is public.', avUploading: 'Uploading', saved: 'Saved', nickPh: 'Up to 24 characters', bioPh: 'Up to 120 characters',
      msgs: 'Messages', noMsgs: 'No messages yet', msgPh: 'Write a message', msgNote: 'This chat can be exported as evidence · send your address and talk after ordering in Eravon', msgTooLong: 'Message too long. Please keep it within 2000 characters.', rate: 'Too many requests. Please try again later.', you: 'Me', pickConv: 'Select a conversation',
      report: 'Report', reportT: 'Report', rp_prohibited: 'Item that cannot be sold here', rp_mismatch: 'Not as pictured or described', rp_scam: 'Scam or asking to deal off-site', rp_other: 'Other', reportNote: 'Details (optional)', reported: 'Report submitted',
      ordersT: 'My orders', buyerAddr: 'Buyer address', addAddr: 'View orders', addrPh: 'Eravon buyer address 0x…', buyerWhy: 'The address of your Eravon buyer identity, which places your orders. Once added, its on-chain orders sync here. The wallet or recovery words you sign in with are only your account on this site and are not used for trading.', removeAddr: 'Remove',
      bw: { on: 'On', off: 'Turn on notifications', turnOn: 'Turn on order notifications for this address', turnOff: 'Turn off order notifications for this address', k: 'Buyer addresses with order notifications', none: 'Off',
        hint: 'For an address you add, the server records that it is yours once this is on, and deletes the record when it is off. Addresses you sign in with or have proven are on from the start; turn one off and no more is sent.',
        login: 'Sign in to turn on order notifications', noChannel: 'On · please choose how to be notified under “Me › Notifications”', full: 'Order notifications are on for 20 addresses. Please turn off one you no longer use.' },
      noOrders: 'No orders', ordAll: 'Orders in progress', noLive: 'No orders in progress', st: { pending: 'To open', opened: 'To deliver', delivered: 'To confirm', disputed: 'Disputed', closed: 'Closed' },
      outShort: { refunded: 'Closed · refunded', released: 'Closed · paid to the seller', settled: 'Closed · settled', ruled: 'Closed · ruled', resigned: 'Closed · refunded', lapsed: 'Closed · no ruling' },
      tr: { exportT: 'Export as evidence', exportNote: 'Downloads the whole conversation, signed by this site. Drag the file in when you submit evidence in an Eravon dispute.', marks: 'Mark where orders were opened', go: 'Download', done: 'Downloaded', orderLine: (t, p, s) => `Opened ${t} · ${p} USDC · ${s}`,
        lede: 'Either side of a conversation can export all of it from Messages as an evidence file signed by this site. Verify one here; the file stays on your device.', signerK: 'Signing address', pick: 'Choose file', drop: 'or drop the file here',
        ok: 'Signed by this site · complete', other: 'Valid signature · not signed by this site', bad: { shape: 'Not a transcript file', digest: 'The content was changed', signature: 'Invalid signature' },
        conv: 'Conversation', about: { item: 'Item', agent: 'Buying agent' }, buyer: 'Buyer account', seller: 'Seller account', at: 'Exported', count: 'Messages', countV: n => `${n}`, orders: 'Orders',
        link: { quote: 'Opened under a quote of this request', named: 'Address named by the buyer account', given: 'Pointed at by the exporter' }, show: 'Show messages', hide: 'Hide messages', mark: (a, t) => `Order ${a} opened · ${t}`, who: { buyer: 'Buyer', seller: 'Seller' }, reqT: 'Buying request' },
      pd: { t: 'Open data', lede: '',
        nav: { stops: 'Stop list', rank: 'Ranking code', files: 'Raw files', verify: 'Verify a transcript' }, catalog: 'Catalog', agents: 'Agent list', seeItems: 'Browse items', seeAgents: 'Browse agents', raw: 'Raw JSON', rawJs: 'Original file', upd: t => `Updated ${t}`, more: n => `Show ${n} more`,
        catN: (n, m) => `${n} item${n === 1 ? '' : 's'} · ${m} shop${m === 1 ? '' : 's'}`,
        heads: 'Read up to', headV: (b, t) => `Block ${b} · ${t}`, guildK: 'Guild address',
        agN: n => `${n} agent${n === 1 ? '' : 's'}`,
        stLede: 'Stopped sellers and agents are no longer shown here; orders already on chain run their course.', stN: n => `${n} address${n === 1 ? '' : 'es'}`, stNone: 'No stopped addresses',
        stTh: ['Address', 'Order relied on', 'Note', 'Date'],
        rkLede: 'The server orders recommendations, search and the agent list with this code, from the public catalog and your account’s records only; sales, reviews, deposits and prices play no part. Below is the source the server runs.', rkN: n => `${n} bytes`, rkOwn: 'My rules', rkSpec: 'Ranking spec', rkRepo: 'View on GitHub' },
      rulT: 'Rulings', rulLede: '', rulGuild: 'Read the full judgments', rulNone: 'No rulings yet', rulDecided: p => `${p}% refunded`, rulRung: n => `Tier ${n + 1}`, rulTx: 'Ruling transaction', rulEntry: 'Ruling record ID', rulOrder: 'Order address', rulAll: 'All rulings', myKeys: 'Seller addresses',
      zWants: 'Wanted', zItems: 'Items', zShop: 'Shop', termsT: 'Terms', unset: 'Not set', unbound: 'Not linked', onSaleN: n => `${n} on sale`, setsN: n => `${n} template${n > 1 ? 's' : ''}`, buyerNick: 'Buyer name', buyerNickHint: 'Seen only by shops you write to. Left empty, your short address shows.', buyerFace: 'Buyer profile', buyerAvHint: 'Your picture and name are seen only by the shops and agents you write to.', rmAvatar: 'Remove picture', shopProfileT: 'Shop profile', shopName: 'Shop name', shopHint: 'This profile is public.', myKeysT: 'Eravon seller addresses', noKeys: 'No seller address linked yet', keyHow: 'Once bound, the address’s items and orders appear here.', viewShop: 'View shop page', depT: 'Deposit', needLoginSeller: 'Sign in to use the seller side', noConvBuyer: 'No enquiries yet', noConvSeller: 'No buyer enquiries yet', acctT: 'Account', sOrdersT: 'Shop orders', sMsgsT: 'Buyer enquiries', noSOrders: 'No orders yet',
      addBtn: 'Add', delBtn: 'Delete',
      hp: { t: 'Support', hi: 'Choose how to ask', back: 'Back', ai: 'Ask the AI', aiS: 'Answers questions about the site and looks up orders on chain', man: 'Ask support', manS: 'A person replies; there is a wait', ph: 'Your question', eg: ['How do I pay?', 'What if nothing arrives?', 'Who bears the litigation fee?', 'How do I sell?', 'Where is my order?'], aiNote: 'Answers are written by AI and may be wrong. Chats are kept for 90 days for support to read, without your account; you can clear them at the top right. Never enter a password, recovery words or a private key.', busy: 'Answering', wipe: 'Clear the chat', wide: 'Open in Messages', yes: 'This one', no: 'None of these', ord: 'Order', toBuyer: 'To the buyer', toSeller: 'To the seller', isIt: a => `It is this order: ${a}`, notIt: 'It is none of these orders.', over: 'Pass on to support', gave: 'My chat with the AI:', me: 'Me', colon: ': ', cut: 'The answer is incomplete. You can ask further.', eAi: 'No answer can be given just now. Please try again later.', eNo: 'This question cannot be answered.', eDay: 'You have reached the number of questions allowed. Please try again later.', needIn: 'Sign in to send support a message.', orMail: 'Or write to', wait: 'The reply will appear here and under Messages.', noti: 'Turn on notifications' },
      pv: { k: 'Privacy', order: 'Private order', goods: 'Keep the goods private', goodsS: 'Only the hash of the goods description goes on chain. The goods, links and variants stay unpublished and are given to you and the agent only, and to the judge in a dispute.', ruling: 'Publish any ruling as a hash only', rulingS: 'In a dispute, only the hash of the original ruling goes on chain.',
        def: 'Tick privacy options by default', defS: 'Privacy options start ticked when you send a buying request or buy an item.', turned: 'Your settings ticked the privacy options. Check them, then send again.',
        text: 'Goods description', read: 'View', save: 'Download original', sumK: 'Goods text digest', checkT: 'Check before paying', compare: 'On Eravon’s payment page, open Goods description, expand Details, and check that the digest is exactly the one below. Then open Delivery notes and check that the text is the same as below. If either differs, do not pay.', differs: 'The original does not match the digest on chain. Do not pay.',
        open: 'This quote does not hide the goods; its contents are public on chain.', noDigest: 'The terms of this quote do not say that a ruling is published as a hash only.', rulingK: 'Ruling', digest: 'published as a hash only', unlinked: 'This seller address is not linked to your account, so the buyer cannot see this quote.', link: 'Link seller address',
        noText: 'This site does not hold the original for this order.', login: 'Sign in to download the original.',
        view: 'View original', asked: 'The judge has received this request.', prove: 'Verify the buyer address of this order first, then ask.', proveGo: 'Verify address', signIn: 'Sign in to ask for this.',
        sell: { note: 'The buyer asked to keep the goods private. Only the hash of the description, terms and your notes goes on chain, and the delivery note holds the fixed privacy terms alone. The text of refund tiers is public: do not mention the goods there.', ruled: 'The buyer asked for any ruling to be published as a hash only. The public terms will say so.', ask: 'If the buyer asks, publish any ruling as a hash only', terms: 'Agreed terms', eKeep: 'The original description was not saved. Try again.', changed: 'The digest on chain does not match the original. Take this quote down in Eravon, import the bundle again, and change nothing after importing.' } },
      sup: { t: 'Contact support', lede: 'Support answers questions about using the site.', chat: 'Message on the site', send: 'Send a message', mail: 'Email', desk: 'Support', ask: 'Support enquiry', judge: 'The Akhuzan Covenant Guild is also the judge, so support does not discuss a case in dispute. Please state your case and give evidence in the case messages in Eravon.', safe: 'Support never asks for your password, recovery words or private key.', note: 'Support answers questions about using the site and does not discuss a case in dispute' },
      nt: { k: 'Notifications', push: 'Browser push', pushOn: 'On for this browser', pushOff: 'Off', pushNo: 'This browser has no push', pushDenied: 'Blocked in the browser’s settings', turnOn: 'Turn on', turnOff: 'Turn off', devices: n => `${n} device${n === 1 ? '' : 's'}`,
        tg: 'Telegram', tgOn: 'Linked', tgOff: 'Not linked', tgLink: 'Link', tgUnlink: 'Unlink', tgOpen: 'Open in Telegram and press Start', tgWait: 'Waiting for the link · good for 10 minutes',
        test: 'Send a test notification', testSent: 'Sent', testNone: 'No notifications are on. Please turn one on first.',
        ml: { k: 'Email', t: 'Link an email address', addr: 'Email address', send: 'Send the code', code: 'Code', sent: x => `The code has been sent to ${x}. It is good for 10 minutes.`, ok: 'Link this address', again: 'Send again', only: 'Used for notifications only, never to sign in.', done: 'Email linked', eAddr: 'Please enter a valid email address.', eTake: 'This address cannot receive our mail. Please use another one.', eDay: 'No more codes can be sent today. Please try again tomorrow.', eSend: 'The code could not be sent. Please try again later.', eCode: 'That is not the code.', eOld: 'The code has expired. Please send a new one.',
          offT: 'Turn off email notifications', offP: 'Your address is then deleted from the server.', offDone: 'Email notifications are off', offAgain: 'You can link an address again under “Me › Notifications”.', offStale: 'This link is no longer valid', offStaleP: 'The address may have been unlinked already.' },
        hint: '', ios: 'On iPhone and iPad, add this site to the Home Screen and open it from there to turn this on.',
        bar: 'Notifications are off', barGo: 'Turn on notifications', eDenied: 'The browser refused notification permission. Please allow notifications in the browser’s site settings.', eFail: 'Turning it on failed. Please try again later.' },
      tk: { none: 'No tokens', make: 'New token', label: 'What it is for (optional)', labelPh: 'My AI agent', nth: n => `Token ${n}`, gone: 'Not kept on this device', revoke: 'Revoke', revoke2: 'Click again to revoke', revoked: 'Revoked',
        used: t => `Last used ${t}`, unused: 'Not used yet', until: t => `Expires ${t}`, full: 'You hold 5 tokens already. Please revoke one first.',
        hint: 'A token can read and write conversations, send buying requests, submit declarations and reviews, and manage saved items, followed shops and kinds of notifications. It cannot change your profile, return policy, password or seller addresses, and cannot move money. The token itself is kept only on this device and is cleared when you sign out.' },
      tz: { k: 'Time zone', sys: 'Follow the system', pick: 'Choose a time zone', search: 'Search a city, a region or UTC+8', hint: '', none: 'No match' },
      acctMenu: 'My account', mOrders: 'Orders', mSettings: 'Settings', secOverview: 'Overview', secAccount: 'Account', secSecurity: 'Security', secPrivacy: 'Privacy', acctAddr: 'Account address', loginBy: 'Signed in with', bySig: 'A wallet signature', sessionK: 'Session', signedIn: 'Signed in', notIn: 'Not signed in', delAcctHint: 'Profile, picture and sign-in state are removed at once; enquiries you already sent remain with the other party.', clearHint: 'Clears this device’s records, buyer addresses and sign-in; your account’s records on the server stay.',
      fe: { t: 'Fees', guild: 'See the guild’s quote',
        site: 'This site', siteV: 'This site charges no listing fee, display fee or commission, and sells no placement.',
        quote: 'The judge’s quote', quoteBy: 'The Akhuzan Covenant Guild’s standing quote, read from the chain.',
        standby: 'Standby fee', standbyV: p => `${p}% of the price`, lit: 'Litigation fee', litV: p => `${p}% of the price, only when there is a dispute`,
        accept: 'Time to accept', acceptV: 'Up to 18 hours', ruling: 'Time to rule', rulingV: 'Usually within 10 days of all evidence being in; in special cases up to 90 days after the dispute is opened',
        deposit: 'Deposit and settlement', depositBy: 'The Eravon contract holds and divides an order’s money.',
        d1: 'The buyer pays the price and nothing more.',
        d2: p => `When the order opens, the contract takes a deposit from the seller’s deposit vault: the standby fee plus the litigation fee, ${p}% of the price. An order cannot open while the deposit is short.`,
        d3: 'The standby fee goes to the judge when the order completes, is settled, is refunded by the seller or is ruled on. It returns to the seller when the judge did not accept, resigned or did not rule in time.',
        d4: 'With no dispute, the litigation fee in the deposit returns to the seller in full.',
        d5: 'The Eravon contract has no owner, and the protocol itself charges nothing.',
        dispute: 'When there is a dispute',
        s1: p => `The buyer advances the litigation fee, ${p}% of the price, when asking for a refund.`,
        s2: 'Once the judge rules, the buyer’s advance goes to the judge.',
        s3: 'The litigation fee in the seller’s deposit follows the refund tier the ruling lands on: where that tier puts the fee on the seller, it goes to the buyer; where it puts the fee on the buyer, it returns to the seller. The no-refund tier puts it on the buyer, the full-refund tier on the seller.',
        s4: 'Where the order ends without a ruling, the buyer’s advance returns to the buyer.',
        ex: 'Worked example', amount: 'Price', buyer: 'Buyer', seller: 'Seller', judge: 'Judge',
        c1: 'No dispute, the buyer confirms receipt', c2: 'Dispute, ruled a full refund', c3: 'Dispute, ruled no refund',
        pays: v => `pays the price, ${v}`, gets: v => `receives the price, ${v}`, back: v => `gets the price back, ${v}`, noCost: 'bears no fee', costP: v => `bears the standby fee, ${v}`, costL: v => `bears the litigation fee, ${v}`, costPL: v => `bears both fees, ${v}`, getP: v => `receives the standby fee, ${v}`, getPL: v => `receives both fees, ${v}`,
        gas: 'Chain fees', gasV: 'Charged by the chain. The seller pays to publish, open and submit delivery; the buyer pays to pay and confirm receipt.',
        ref: 'Promotion and referrers', refV: 'Promotion shares, referrer shares and guild dues all come out of the judge’s income and cost buyers and sellers nothing more.', refGo: 'Help promote' },
      bd: { t: 'Link an address', evHint: 'A buyer or seller identity', wallet: 'External wallet', waitT: 'Confirm in Eravon', wait: 'Choose a buyer or seller identity and press “Sign in”. This page then goes on by itself. It costs no gas.', note: 'Once linked, the address can also sign in to this account.', add: 'Link', done: 'Linked', addr: 'Linked address', doneSub: 'You can close this page and go back to the other one.', hadT: 'Already linked', had: 'This address was already linked to this account, so nothing was added. Please try again and choose the new address.' },
      op: { title: 'Open a shop', by: 'invites you to open a shop', someone: t => `…${t}`, h: 'Open a shop on Akhuzan Market', lead: 'Sell to buyers anywhere and get paid in USDC.', pts: [['No listing fee, no commission', 'The judge’s standby fee is 2.5% of the price, taken out of the order.'], ['Payment waits in the order’s own contract', 'It is paid to you once the buyer confirms; this site never holds it.'], ['No stock needed', 'Take buying requests and set your own markup.']],
        reg: 'Sign up', make: 'Sign up and open a shop', userPh: '3 to 24 lower-case letters or digits', passPh: 'At least 8 characters', or: 'or', ev: 'With Eravon', wal: 'With a wallet', had: 'Have an account?', gone: 'This invitation no longer works. You can still open a shop.',
        shopT: 'Your shop', ava: 'Picture, optional', name: 'Shop name', eName: 'Please enter a shop name.', city: 'Location', how: 'What will you do?', sell: ['Sell my own goods', 'Things in stock, or things you make'], agent: ['Buy for others', 'Buy from Taobao, JD and other sites for buyers'], cont: 'Continue', skip: 'Later', look: 'Enter the market now, finish later',
        left: n => n === 1 ? '1 step to go' : `${n} steps to go`, all: 'All set', allS: 'Your item is public once it passes review.', allA: 'You are in the agents list once your declaration passes review.', enter: 'Go to the seller area', next: t => `Next: ${t}`, go: 'Continue', toList: 'Back to the list', done: 'Done',
        s: { acct: ['Sign up', '', ''], shop: ['Shop profile', 'Name and location', 'Fill in'], bind: ['Link your seller address', 'Install Eravon on a computer; orders and payments come in there', 'Link'], terms: ['Return policy', 'A common one is ready; read it and use it', 'Set'], list: ['List your first item', 'Opening a case takes a deposit: 7.5 USDC for a 100 USDC sale, returned when it closes', 'List'], agent: ['Submit your agent declaration', 'Opening a case takes a deposit: 7.5 USDC for a 100 USDC order, returned when it closes', 'Fill in'] },
        words: 'Back up your recovery words', wordsS: 'They get your account back if you forget the password', backup: 'Back up', kept: 'Recovery words backed up', who: 'Promoter' },
      rf: { t: 'Help promote', lede: 'Bring sellers and buying agents to Akhuzan Market. Launch offer: for 6 months after the guild records a seller or agent who signed up through your link, it shares with you 30% of what it earns from market arbitration on every order of theirs.',
        share: 'Share', shareV: '30% for 6 months after the guild records the seller', term: 'Launch offer', termV: 'Any change to the share or the period is announced here and applies only to sellers recorded after it; those already recorded keep theirs', from: 'Paid from', fromV: 'The judge’s standby and litigation fees, at no extra cost to buyers or sellers',
        how: 'Settlement', howV: 'The guild posts a share declaration on chain and a contract divides the money; your share arrives when the guild withdraws the fees of that order',
        steps: [['Link your address', 'Link a wallet or Eravon and get your link.'], ['Share your link', 'Sellers and buying agents sign up for this site through it.'], ['The seller lists or quotes', 'Once the first item passes review, or the first quote goes to a buyer, the guild posts the share declaration on chain and records the seller.'], ['Shares follow by themselves', 'A contract divides every order opened in the 6 months after that and arbitrated by this guild. Each seller address counts once.']],
        card: 'My promotion', copyLink: 'Copy your link', copied: 'Copied', lockIn: 'Sign in to get your link', lockBind: 'Link an address to get your link', bind: 'Link a wallet or Eravon', go: 'Get my link',
        due: 'Share due', accounts: 'Sign-ups', sellers: 'Sellers', orders: 'Orders', addr: 'Payout address', change: 'Change', other: 'Link another address',
        registered: 'Your link is ready', changed: 'Payout address changed', withdraw: 'Withdraw', withdraw2: 'Click again to withdraw', withdrawn: 'Registration withdrawn',
        decls: 'Share declarations', declV: (net, p, d, u) => `${net} · ${p}% · ${d} days per seller · until ${u}`, declTx: 'View the declaration on chain',
        eTaken: 'This address is already registered. Please use a different address.', eFixed: 'The guild has posted declarations for this address; it can no longer change.', partner: 'Long-term referrers arrange their terms with the guild.', guild: 'Contact the guild', by: 'Promoted by',
        faq: 'Questions', qa: [
          ['Can I open my own shop through my own link?', ['Yes. Get a promotion link with one account, then register another account for the shop through that link. When the shop makes a sale, 30% of what the judge earns on it goes to your promotion address, which works as a discount for your own shop.', 'An account that has already listed an item or submitted an agent declaration can no longer be counted under a link.']],
          ['When does the launch offer end?', ['No end date is set yet. We expect it to run for a few months to half a year, and will announce the date on this page.', 'After that date, no new registrations are taken. Share declarations published before it stay valid and still pay 30% for the full 6 months.']],
          ['Is the seller’s deposit reduced during the launch offer?', ['No. The standby fee and the litigation fee are still drawn when a case opens. For a shop opened through your own link, part of them comes back to you:', ['Standby fee: it is paid to the judge once the order is completed, and 30% of it goes to your promotion address.', 'Litigation fee: returned in full when there is no dispute. In a dispute the losing side bears it: you pay nothing if you win, and if you lose, 30% of it goes to your promotion address.']]],
        ] },
      ru: { t: 'My rules', setK: 'Current rules', nameK: 'Name', namePh: 'Name', none: 'No conditions set', shareB: 'Copy share link', resetB: 'Reset', reset2: 'Click again to reset', resetDone: 'Rules reset', linkCopied: 'Share link copied',
        badLink: 'The rules in this link cannot be read. Please ask the sender for the link again.', spec: 'Rules format', colon: ': ',
        rank: 'Ranking', filt: 'Filters', std: 'Seller standard', forAgents: 'Buying agents',
        setHint: '',
        filtHint: 'Filtered items are left out of lists; a direct link to an item still opens.',
        stdHint: '',
        agHint: '',
        hideSellers: 'Blocked shops', addrPh: 'Address 0x…', hideCats: 'Blocked categories', chains: 'Only these networks', delivery: 'Delivered as', any: 'Any', priceMax: 'Highest price', assurance: 'Only these sources',
        depositMin: 'Deposit at least', completedMin: 'Orders completed at least', noDisputes: 'No dispute on record', sinceDays: 'Selling for at least', bound: 'Shop bound to an account', onFail: 'When it falls short', mark: 'Say so', hide: 'Hide',
        hideAgents: 'Blocked agents', disputesMax: 'Disputes at most', agSince: 'Selling for at least', unitU: 'USDC', unitN: 'orders', unitD: 'days', unitT: '',
        hidden: n => `My rules hide ${n} item${n === 1 ? '' : 's'}`, hiddenAg: n => `My rules hide ${n} agent${n === 1 ? '' : 's'}`, paused: 'My rules are paused', showAll: 'Show all', resume: 'Resume', manage: 'Manage rules',
        pass: 'Meets standard', short: w => `Below standard · ${w}`, stdK: 'Seller standard',
        why: { deposit: n => `deposit under ${n} USDC`, completed: n => `fewer than ${n} orders`, disputes: 'has a dispute on record', since: n => `selling for under ${n} days`, bound: 'shop not bound to an account', disputesMax: n => `more than ${n} dispute${n === 1 ? '' : 's'}`, agSince: n => `selling for under ${n} days` },
        block: 'Block', unblock: 'Unblock', blocked: 'Blocked · no longer shown in lists', unblocked: 'Unblocked', blockedShop: 'Shop blocked', blockedAgent: 'Agent blocked',
        importT: 'Take up rules', importLede: 'This replaces your current filters and seller standard; your ranking stays as it is.', adopt: 'Take up', adopted: 'Rules taken up', emptySet: 'These rules set no conditions',
        sum: { sellers: n => `${n} shop${n === 1 ? '' : 's'} blocked`, cats: n => `${n} categor${n === 1 ? 'y' : 'ies'} blocked`, chains: s => `only ${s}`, delivery: s => `only ${s}`, priceMax: n => `price up to ${n} USDC`, assurance: s => `sources: only ${s}`, std: s => `Sellers: ${s}`, stdHide: 'hidden when short', agHide: n => `${n} agent${n === 1 ? '' : 's'} blocked`, ag: s => `Agents: ${s}`,
          deposit: n => `deposit at least ${n} USDC`, completed: n => `at least ${n} orders`, since: n => `selling for ${n}+ days`, disputesMax: n => `at most ${n} dispute${n === 1 ? '' : 's'}` } },
      rk: { t: 'Recommendations', k: 'Ranked by', server: 'The server', local: 'Your own code (this device)', toLocal: 'Use your own code', toLocal2: 'Click again to confirm', toServer: 'Back to the server', setLocal: 'Ranking with your own code', setServer: 'Ranking by the server',
        hintServer: 'The server ranks from your account’s records, the same on every device; the records are stored encrypted.', hintServerGuest: '',
        hintLocal: 'Your browsing record stays on this device. Where no code is set, the server’s order without personal records is used.',
        hintSwitch: 'Switching deletes the browsing record on the server; saved items and follows stay.',
        codeK: 'Ranking code', codeNone: 'Not set', codeSet: 'Set', histK: 'Browsing record', exportK: 'My records', exportV: 'Export', source: 'Ranking code' }, legalK: 'Terms and privacy', addrNone: 'No buyer address added yet',
      payWait: 'Waiting for payment', payCheck: 'Checking the payment', payPart: (a, b) => `${a} USDC received, ${b} USDC to go`, cancelOnly: 'Closed · cancelled by the buyer', readingList: 'Reading',
      depChecking: 'Checking the deposit', depNoPay: 'Seller’s deposit is short', depNoPayHint: 'The seller’s deposit on this network cannot open a case. Choose another network or ask the seller.', depNoQuote: 'The seller’s deposit is short; this cannot be paid now',
      quoteGone: 'This quote has expired', quoteGoneSub: 'Go back to the conversation and choose Quote on that request again.', quoteBack: 'Back to the conversation', tabDone: 'Done. You can close this page.', tabDoneSub: 'The page you came from has gone on.', keyLogin: 'Sign in with it', keyLoginHint: 'Once it is a way to sign in, you can reach this shop with that address. After changing its key in Eravon, come back here to move to the new address.', oldLink2: 'Importing it in Eravon updates this item and takes the old version down. Take down by hand, once, any version imported before this.', otherShop: n => `This address sells for the shop “${n}”, but it is not linked to that shop’s account, so you are in a new account. Sign out, sign in the way you did before, and link this address under Me › Security.`,
      settling: 'Confirming', chainNow: 'On chain', chainSame: 'Matches', chainAhead: s => `On chain: ${s}. This page will follow shortly`, chainNone: 'The chain cannot be read. Please try again later.', chainUnopened: 'Not opened yet', paidSeen: v => `Received on chain · ${v} USDC`, paidNot: 'No payment seen on chain', reading: 'Reading the chain', eSettling: 'The latest step is still being confirmed. Please try again later.', unchecked: 'Not checked against the chain',
      /* Receipts: with one the seller recognises the paid order and opens its case */
      rcp: {
        busy: 'Telling the seller', told: 'The seller has been told to open the case', wait: 'Waiting for the money on chain, then the seller is told', fail: 'The seller could not be told', notyet: 'The seller does not have the receipt yet', late: 'The time to open has passed. Take your money back in Eravon', lapsed: 'The time to open has passed and no payment was seen. Please place a new order.', low: v => `Deposit short · this order needs ${v} USDC; top up before opening`, noshop: 'This seller takes no receipts here. Copy the receipt and send it to the seller yourself.',
        retry: 'Try again', copy: 'Copy receipt', paste: 'Paste a receipt', pasteT: 'Paste a payment receipt', pasteHint: 'If paying did not bring you back here, copy the receipt from the order in Eravon and paste it here, so that the seller can open the case.', ph: 'eravon-receipt:…', go: 'Tell the seller', bad: 'Not a valid receipt', none: 'This receipt is for no item on this market', unpaid: 'No payment seen on chain. Please try again shortly.',
        t: 'To open', hint: 'In Eravon’s seller seat, open Orders and choose Paste receipt: the case opens at once.', all: n => `Copy all receipts (${n})`, open: 'Open in Eravon', openAll: n => `Open all (${n})`, hintOpen: 'Check the card in Eravon and choose Open case. If nothing opens, copy the receipt and use Paste receipt under Orders.', left: 'Time to open', pk: 'Open with an AI agent',
      },
      stLine: { pending: 'Paid · waiting for the seller to open', opened: 'Opened · waiting for delivery', delivered: 'Delivered · waiting for your confirmation', disputed: 'Disputed · waiting for a ruling' },
      leftSeat: p => `Closed · the judge resigned, ${p}% refunded`,
      noJudge: { resigned: 'Closed · the judge resigned, refunded in full', declined: 'Closed · no judge took the case, refunded in full', undrawn: 'Closed · no judge was drawn in time, refunded in full' },
      out: { released: 'Closed · paid to the seller', refunded: 'Closed · refunded in full', settled: p => `Closed · settled, ${p}% refunded`, ruled: p => `Closed · ruled, ${p}% refunded`, resigned: 'Closed · refunded in full', lapsed: p => `Closed · no ruling in time, ${p}% refunded` },
      dl: { deliverBy: 'Delivery', confirmBy: 'Confirmation' }, leftT: t => `${t} left`, overdue: 'Expired',
      cause: ['Closed · delivery overdue, refunded in full', 'Closed · the judge did not take the case, refunded in full', 'Closed · the order expired, refunded in full', 'Closed · refunded by the seller', 'Closed · cancelled by the buyer, refunded in full'],
      evNo: { declined: 'No judge took the case', undrawn: 'No judge drawn in time' },
      ev: { paid: 'Paid', opened: 'Case opened', delivered: 'Delivered', confirmed: 'Receipt confirmed', disputed: 'Refund requested', settled: 'Settled', ruled: 'Ruling', resigned: 'Judge resigned', lapsed: 'No ruling · default split', refunded: 'Refunded', closed: 'Closed' },
      act: { confirm: 'Confirm receipt', dispute: 'Request refund', cancel: 'Cancel order', show: 'View order', addr: 'Send address', saddr: 'Read address', claim: 'Submit delivery', refund: 'Refund', settle: 'Offer settlement' }, timeline: 'Details', dRec: 'On chain', dInfo: 'Order', unread: 'Not checked yet', hide: 'Hide', orderAddrK: 'Order address', stageOf: (a, b) => `Phase ${a} of ${b}`,
      payNext: n => `Pay phase ${n}`, writeReview: 'Write a review', reviewPh: 'Up to 500 characters', reviewDone: 'Review published', reviewDeny: 'Unable to publish. Check that this account bought the order and has not reviewed it yet.',
      kc: { tag: 'Key changed in Eravon', go: 'Move to the new address', t: 'Move to the new seller address', lede: 'Confirm with the new address in Eravon. It costs no gas. The shop then goes on under the new address; the old one stops working and stays in the shop’s address record.', from: 'Old address', to: 'New address', act: 'Confirm in Eravon', copy: 'Copy confirmation link', done: 'Moved to the new address', doneP: 'The shop goes on under the new address. The old one no longer works.', shop: 'Back to the shop', wait: n => `Not changed on ${n} yet. Please finish the change in Eravon first.`, log: 'Address changes', used: 'This address is no longer in use. Please sign in with the one it was changed for.' },
      prove: { t: 'Verify your buyer address', lede: 'Press Confirm in Eravon to show that you bought this order. It costs no gas, and each buyer address is verified once.', acct: 'Account here', go: 'Verify in Eravon', qr: 'Scan with Eravon on your phone', phone: 'Your phone’s browser must be signed in to the same account. If it cannot be, open the return address in this browser instead.', copy: 'Copy verification link', wait: 'Waiting for Eravon', done: 'Verified',
        later: 'Sign in with the order’s refund address to review it. If the refund address is in Eravon, you can review after the next Eravon update.', busy: 'Verifying', back: 'Go back to the page you came from.', login: 'Once verified, that Eravon identity can also sign in to this account.', taken: 'That address is another account here. Sign in with it, or delete that account first.', bad: 'Not verified', stale: 'The link has expired. Please verify again.', retry: 'Try again', who: 'Sign in to the account that asked', notMine: 'If you cannot sign in here, copy this page’s address and open it in the browser where that account is signed in. Do not send it to anyone else. If you did not start this yourself, close this page.', copyPage: 'Copy page address', other: 'Switch account' }, pendingGone: 'Remove',
      inEravon: 'After ordering, please use Eravon to send the address, talk to the seller, confirm receipt, ask for a refund or cancel',
      lv: { pay: 'Pay', confirm: 'Confirm receipt', post: 'Publish once', open: 'Open a case', claim: 'Submit delivery',
        quick: s => `Confirms in about ${s} s`, none: 'No data', loading: 'Reading', feeK: 'Fee to pay',
        sellHint: 'Fees are estimated at current chain prices and go to the chain. The seller pays to publish, open and submit delivery; the buyer pays to pay and confirm receipt.',
        buyHint: 'Fees go to the chain and are paid in ETH from your Eravon wallet.' },
      digPay: 'The seller delivers in Eravon messages. Turn messages on in Eravon before you pay.', digT: 'Receive it in Eravon messages', digNext: 'Once the case opens, the seller sends the files or content in messages. Turn messages on first.', digNote: 'Your purchase: receive it in Eravon messages', autoK: 'Automatic delivery', autoT: 'Deliver automatically with an AI agent', addrK: 'Delivery address', addrV: 'Send it to the seller in Eravon’s encrypted messages after the judge accepts the case', addrNote: 'Your delivery address is not entered on this site. After the judge accepts the case, open this order’s Messages in Eravon, tap the location icon next to the message box, choose an address and tap Send. The judge sees only that you sent address information, not the address itself.',
      addrT: 'Next: send your delivery address', addrNext: 'After the judge accepts the case, open this order’s Messages in Eravon, tap the location icon next to the message box, choose an address and tap Send. Your address is kept only on your own device and goes to the seller in an end-to-end encrypted message. The judge sees only that you sent address information, not the address itself.',
      qty: 'Quantity', qtyNote: (n, total) => `${n} separate orders · ${total} USDC in all`, qtyMax: n => `Up to ${n}`, paidOf: (k, n) => `Paid ${k} of ${n} orders`, payRest: n => `Pay the remaining ${n}`,
      phaseOpen: t => `Opens once the phase before it has ended. At most ${t} after payment, or the money returns in full; you can cancel any time before it opens.`, phaseOpenHint: 'The opening window is for phase 1. Eravon works out the later ones from the phase before; each opens once that phase has ended.', byPrev: 'Worked out from the phase before',
      openK: 'Opening', openV: t => `The case opens within ${t} of payment, or the money returns in full\nYou can cancel any time before it opens`, eOpen: 'Invalid opening window. Please enter a whole number from 1 to 72, or leave it empty.', buyerOpen: 'The buyer may open the case',
      stk: { t: 'Stock', edit: 'Change', unl: 'No limit', left: n => `${n} left`, out: 'Out of stock', taken: 'Taken down sold out · publish again in Eravon after restocking', leftL: 'Pieces left', leftPh: '10',
        step1: 'Please first set the item’s remaining count in Eravon to the same number.', openE: 'Open Eravon', ok: 'Set to the same number in Eravon', save: 'Submit', saved: 'Updated', clear: 'Remove the stock count',
        hint: 'This site and Eravon each keep a count that drops as orders open; keep the two the same when you change it. Eravon takes the item down when its count runs out.', eNum: 'Invalid number. Please enter a whole number from 0 to 100000.', eOk: 'Please change it in Eravon first and tick the box.', eDeny: 'The listing does not name your account, or you have not linked its seller address. Please sign in with the matching account.', none: 'No items for this seller address' },
      how: { t: 'How escrow works', steps: [['Pay', 'The money goes into this order’s own contract, out of the seller’s reach. Before the case opens you can cancel at any time and it returns in full.'], ['Open', 'A judge takes the case and the seller’s deposit is locked. Send your delivery address to the seller in Eravon’s messages.'], ['Deliver', 'The seller ships and submits the proofs.'], ['Confirm', 'You confirm receipt and the money is paid to the seller.'], ['If something is wrong', 'First ask for a return, or for a partial refund. If you cannot agree, open a dispute; the judge rules under the covenant.']],
        liveT: 'Live from the chain · checkable', live: '', check: '' }, toEravon: 'Open the order in Eravon', copyFailT: 'Could not copy', copyFail: 'This browser does not let pages copy. Please copy the selected text yourself.', sampleOpen: 'Sample data · no real order', reviewPics: 'Pictures (optional, up to 6)', addPic: 'Add a picture', reviewEmpty: 'The review is empty. Please add text or a picture.',
      meT: 'Me', favT: 'Saved', seenT: 'Recently viewed', followT: 'Following', addrs: n => n ? `${n} address${n > 1 ? 'es' : ''}` : 'None added', lang: 'Language', langV: 'English', 
      rankT: 'Custom ranking code', rankPh: 'function rank(items, ctx) {\n  return items;\n}', rankUse: 'Use', rankReset: 'Clear the code', rankBad: 'The code does not run. Please check it and try again.', rankOff: 'Custom ranking is not available on this site.', rankSet: 'Ranking code saved', rankUnset: 'Ranking code cleared',
      clearAll: 'Local data', clearAll2: 'Click again to clear', cleared: 'Local data cleared', notSet: 'Not set', sellerCenter: 'Seller centre', sellItem: 'Sell an item',
      st_opened: 'Opened · waiting for delivery', st_paid: 'Paid · waiting for the seller to open', st_none: 'Not paid yet', st_lost: 'See it under My orders', lostS: 'No order came back with you this time. Orders you have paid for are listed under My orders; do not pay again.', orderAddr: 'Order address', goOrders: 'View orders', goOn: 'Keep browsing',
      oldKeyT: 'Unlinked', oldKeyS: 'Orders under it are still open. Open and deliver them in time; it goes away once they close.',
      bindT: 'Link your Eravon seller address', bindHint: 'The address of your Eravon seller identity, which publishes items and takes orders. Once linked, its listings and orders sync here. The wallet or recovery words you sign in with are only your account on this site and are not used for trading.', bindBtn: 'Link', bindDone: 'Linked', addKey: 'Add address', stLive: 'Linked · shop is live', stWait: 'Linked · takes effect once an item names this account', stOther: a => `Linked · the items name another account ${a}`, otherHint: 'Please sign in with the account the items name, or regenerate the block on the sell page with this account.', keysMax: 'This account has 20 seller addresses. Please unbind one you no longer use.', unbind: 'Remove', unbindDone: 'Removed',
      sellerT: 'Seller centre', sellerAddr: 'Eravon seller address', sellerPh: '0x…', listingsT: 'Listings', noListings: 'No listings for this address', onSale: 'On sale', offSale: 'Not on sale', sellerOrders: 'Orders',
      rv: { pending: 'In review', pass: 'Passed', reject: 'Rejected', invalid: 'Invalid format', quote: 'Quote · not in the catalog' },
      lg: { create: 'Create account', user: 'User name', userHint: '3 to 24 lower-case letters, digits, underscores or hyphens.', pass: 'Password', newPass: 'New password', pass2: 'Confirm password', passHint: 'At least 8 characters · the recovery words reset it if you forget', passHint2: 'At least 8 characters', working: 'Working', next: 'Next', back: 'Back',
        forgot: 'Forgotten?', forgotT: 'Forgot your user name or password', forgotHint: 'Sign in with Eravon or your wallet and set both again; the old ones are not needed.', forgotIos: 'If this account signs in with Eravon, please set them again on a device that has Eravon.', byWords: 'Use your recovery words', byWordsHint: 'For accounts created on this site',
        pw: { k: 'User name and password', t: 'Set a user name and password', t2: 'Set a new user name and password', hint: 'For signing in on your other devices. If you forget them, sign in with Eravon or your wallet and set them again.', skip: 'Not now', set: 'Set', none: 'Not set', saved: 'Saved', saved2: 'Saved. Other devices are signed out.', removed: 'Removed. Other devices are signed out.', off2: 'Press again to remove' },
        noAcct: 'No account yet?', or: 'or use a user name and password', wallet: 'Sign in with an external wallet', walletHint: 'MetaMask, Rabby and other browser wallets', walletWait: 'Please confirm in your wallet', noWallet: 'No browser wallet found',
        ph: { hint: 'MetaMask, OKX Wallet and other wallet apps', t: 'Choose a wallet', s: 'Sign in the wallet app, then come back to this page.', other: 'Another wallet', otherS: 'Copy the link and open it in the wallet’s own browser', waitT: 'Waiting for your signature', wait: 'After signing, come back here and enter the six digits your wallet shows.', waitB: 'After signing, come back here and enter the six digits your wallet shows.', again: 'Open the wallet again', copyAgain: 'Copy the link again', old: 'This has expired. Please choose the wallet again.', codeT: 'Enter the digits your wallet shows', codeS: 'The signing page in your wallet shows six digits. Type them only here and never send them to anyone.', codeBad: 'Those are not the digits. Check your wallet and try again.' },
        ev: { k: 'Sign in with Eravon', hint: 'Choose an identity in Eravon and confirm', seen: 'Shops you write to can see the address you sign in with and look up its orders on chain.', waitT: 'Confirm the sign-in in Eravon', wait: 'Choose an identity and press “Sign in”. This page then signs you in.', open: 'Open Eravon', none: 'Nothing opened? Please install or update Eravon first.', get: 'Download Eravon',
          t: 'Sign in', busy: 'Signing in', done: 'Signed in', doneSub: 'You can close this page and go back to the one you came from.', bad: 'Not signed in', stale: 'The sign-in link has expired. Please sign in again.', sig: 'Invalid signature. Please sign in again.', other: 'Open this in the browser where you started', otherSub: 'Copy this page’s address and paste it into the browser where you started signing in. Do not send it to anyone else. If you are not signing in yourself, close this page.',
          rowK: 'Linked addresses', rowHint: 'These addresses can sign in to this account.', removed: 'Removed. Other devices are signed out.', byAddr: 'Eravon or an external wallet' },
        wordsHint: 'Please write these 12 words down in order. This site does not keep them; they are the only way back in if you forget your password.', wrote: 'Written down', checkHint: 'Please enter these two of the words you wrote down.', wordN: n => `Word ${n}`, reveal: 'Show', conceal: 'Hide', clearW: 'Clear', filled: (n, t) => `${n} of ${t} filled`, emptyWord: n => `Word ${n} is empty. Please fill it in.`, badWord: n => `Word ${n} is not in the word list. Please check the spelling.`,
        words: 'Recovery words', wordsPh: '12 English words separated by spaces', recoverT: 'Set a new password with your recovery words', recoverHint: 'Enter the 12 words in order, or paste them all into the first box.', resetT: u => `New password for ${u}`, setT: 'Set a user name and password', savePass: 'Save',
        wrong: 'Wrong user name or password. Please try again.', locked: '5 wrong tries in a row; locked for 15 minutes. Please try again later.', taken: 'That user name is taken. Please choose another.', eUser: 'Invalid user name. Please use 3 to 24 lower-case letters, digits, underscores or hyphens.', ePass: 'The password is too short. Please use at least 8 characters.', ePass2: 'The two passwords differ. Please enter them again.',
        eWord: 'The words do not match. Please check them against the ones you wrote down.', eWords: 'Invalid recovery words. Please check the spelling and order of the 12 words.',
        byUser: u => `User name · ${u}`, byWallet: 'A wallet signature', change: 'Change password', cur: 'Current password', changed: 'Password changed', showWords: 'Show recovery words', show: 'Show', wordsNote: 'Never give these words to anyone, and never send assets to this address.' },
      ag: { nav: 'Agents',
        destK: 'Ships to', home: 'Within China', sc: { home: 'Domestic', abroad: 'Cross-border', both: 'Domestic · Cross-border' }, scopeL: 'Scope', anyScope: 'Any scope', eScope: 'No scope chosen. Please choose at least 1.', buyKindL: 'Kind of buying', noneScope: 'No agents of this kind', destL: 'Deliver to', moreDest: n => ` and ${n} more`,
        destHint: 'The buyer pays the import taxes unless the quote says they are included.', addrAsk: 'Write only the city here. After the judge accepts the case, send the recipient’s name, phone and full address to the agent in Eravon’s case messages. They are end-to-end encrypted, and the judge sees only that you sent address information, not the address itself.',
        linksL: 'Links', addLink: 'Add another item', addBtn: 'Add', linkMax: 'This request has 10 links. Please send the rest separately.', removeLink: 'Remove', linkDup: 'This link is already listed',
        noneForDest: (p, c) => `No agents yet for ${p} who ship to ${c}`,
        ch: { post: 'Postal parcels and EMS', express: 'International express', line: 'Dedicated lines and consolidators' }, channelsK: 'Channels', forwarderK: 'Forwarder', mergeK: 'Packs orders together', storageK: 'Free storage', storageN: n => `${n} days`, yes: 'Yes', no: 'No',
        abroadL: 'Shipping abroad', destPick: 'Destinations', forwarderPh: 'Forwarder or consolidation warehouse (optional)', mergeL: 'I can pack several orders into one parcel', storageL: 'Free storage (days)',
        eDest: 'No destination chosen. Please choose at least 1 country or region.', eChan: 'No channel chosen. Please choose at least 1.', eStorage: 'Free storage days are invalid. Please enter 0 to 365.',
        abroadHint: 'You screen out what the destination forbids; anything that cannot be delivered is refunded by the refund tiers.',
        stageL: 'Quote covers', stage: { all: 'One price (goods and freight)', goods: 'Goods (released on delivery, freight paid after packing)', freight: 'Freight (after packing and weighing)' }, stageShort: { all: 'One price', goods: 'Goods', freight: 'Freight' },
        abroadT: c => `Ship to ${c}`, freightL: 'International freight (CNY)', weightL: 'Chargeable weight (kg, optional)', dutyL: 'Taxes included: I pay the destination’s customs duty, import VAT and clearance fees',
        eFreight: 'The freight is invalid. Please enter yuan with at most two decimals.', eWeight: 'The weight is invalid. Please enter kilograms with at most three decimals.', moreLinksK: 'Other links in this order',
        freightTitle: c => `International freight · to ${c}`, abroadSellHint: 'The price is released after delivery abroad. Once the goods are packed and weighed, the freight is quoted at the rate below.',
        freightK: 'Freight', weightK: 'Chargeable weight', dutyK: 'Import taxes', dutyBuyer: 'Paid by the buyer', dutyPaid: 'Included, paid by the agent', kg: g => `${(g / 1000).toLocaleString('en', { maximumFractionDigits: 3 })} kg`,
        tiersAbroad: {
          all: [[0, 'Delivered as agreed, proofs check out'], [50, 'Partly damaged on arrival, or the agreed proofs incomplete'], [100, 'Not delivered, lost, not as described, held or returned by customs, barred at the destination, or seized because of how the goods were paid for']],
          goods: [[0, 'Delivered as agreed, proofs check out; or the freight order was opened at the agreed rate and the buyer left it unpaid past the free storage'], [50, 'Partly damaged on arrival, or the agreed proofs incomplete'], [100, 'Not delivered, lost, not as described, held or returned by customs, barred at the destination, or seized because of how the goods were paid for']],
          freight: [[0, 'Sent and delivered as agreed'], [50, 'Partly damaged on arrival'], [100, 'Lost, destroyed, held or returned by customs, or barred at the destination']] }, hero: 'Buy from China with USDC', heroSub: 'Pay in USDC, and an agent buys what you want on Taobao, JD, Pinduoduo and other Chinese shopping sites and sends it to you. Your payment stays in the order’s own smart contract, and goes to the agent only after the goods arrive and you confirm.', noLink: 'No link? Add a picture or describe it', pastePh: 'Paste a link', find: 'Find an agent',
        eLink: 'No link found. Please paste an item link that starts with http or https.', takes: 'Works with', any: 'and other platforms',
        how: [['Find an agent', 'Choose the country or region of delivery, contact an agent, send links or pictures of what you want, and work out the total to your door'], ['Pay', 'Pay once the agent has quoted. The agent buys the goods and arranges the shipping to you. While the order is on its way, the money is held safely in the order’s own contract'], ['Receive', 'Confirm once you have it; only then is the agent paid. If it never comes or you are not satisfied, you can ask the seller for a full or partial refund'], ['Dispute', 'If the seller refuses, you can open a dispute. Each side prepays a litigation fee, and the losing party pays it. Rulings are public; if both sides agree, only the hash is published']],
        listT: 'Buying agents', page: 'Agent page', askAgent: 'Send to this agent', noAgent: 'Agent not found', noAgentSub: 'The declaration may have been withdrawn or stopped.', notTaken: p => `This agent does not take ${p} links. Please choose another agent or link.`, agentLede: '', agentRv: 'Buyer reviews', myPage: 'Your agent page', all: 'All agents', goods: 'On this market', rule: 'Markup', capK: 'Most per order', capV: v => `¥${v}`, capNone: 'No cap', proofs: 'Proofs handed over', platsK: 'Platforms', none: 'No agents yet', noneFor: p => `No agents for ${p} yet`, found: p => `Recognised · ${p}`, anyPlat: 'All platforms',
        more: n => ` and ${n} more`, fresh: 'No orders yet', dep: v => `${v} USDC deposit`, viewShop: 'View shop page', recK: 'Record',
        reqT: 'Buying request', reqLede: '', linkK: 'Link', spec: 'Variant and quantity', specPh: 'Black, 256 GB, 1 piece', city: 'Delivery city', cityPh: 'Chengdu', note: 'Notes', notePh: 'Shipped by the official store, with an e-invoice',
        pick: 'Choose agents', send: n => n ? `Send to ${n} ${n === 1 ? 'agent' : 'agents'}` : 'Send the request', pickMax: '5 agents chosen. Please deselect one first.', ePick: 'No agent chosen. Please choose at least 1.', eSend: 'Sending failed. Please try again later.', change: 'Change the link', toAgent: 'Send this agent a request',
        quote: 'Quote', quoting: 'Quoting a buying request', platPrice: p => `${p} price`, quotePrice: 'Quote', noQuote: 'Waiting for a quote', quoteOff: 'No longer on offer · cannot be paid', quoteStopped: 'This agent has been stopped · cannot be paid', quoteBad: 'Invalid format · cannot be paid',
        endQuote: 'Decline to quote', tiers: [[0, 'Delivered as agreed, proofs check out'], [50, 'Goods arrived, promised proofs incomplete'], [100, 'Not delivered, not the item, proofs do not check out, or goods seized because of where the money that bought them came from']], reqsT: 'Requests', noReqs: 'No requests yet', view: 'Open', quoteReady: 'On chain · the buyer can pay from the conversation', backConv: 'Back to the conversation', network: 'Network',
        sT: 'Buying agent', sLede: '', declT: 'Your declaration', declHint: 'The declaration appears in the agent list once reviewed.',
        platsL: 'Platforms you take', ruleL: 'Markup', rulePh: 'For example: large or high-value items by arrangement', capL: 'Most per order (yuan, optional)', capPh: 'Leave empty for no cap', capHint: 'Counted on one order’s listed prices on the platform, without markup or freight.', eCap: 'Invalid cap. Please enter a whole number from 1 to 9,999,999, or leave it empty.', proofsL: 'Proofs you hand over', save: 'Submit', saved: 'Submitted', withdraw: 'Withdraw', withdrawn: 'Withdrawn', editDecl: 'Edit', withdrawSure: 'Press again to withdraw', editNote: 'Changes are reviewed again, and you are off the agents list until they pass. Changing only the markup rate needs no review.',
        st: { pending: 'In review · listed once it passes', pass: 'Passed · in the agent list', reject: 'Rejected' }, stopped: 'Stopped · no longer shown on this market', ePlat: 'No platform chosen. Please choose at least 1.', eRule: 'No markup given. Please say in one line how you mark up.',
        steps: [['Submit your declaration', 'Choose domestic buying, cross-border buying or both, say which platforms you take, how you mark up and which proofs you hand over, then wait for review.'], ['Link a seller address and fund the deposit', 'Quotes are published with your Eravon seller address, and each order takes a deposit when its case opens.'], ['Quote the requests you get', 'Buyers’ links show on this page; quote them one by one.'], ['Publish in Eravon', 'Once the quote is read from the chain, the buyer pays from the conversation.'], ['Buy and report progress', 'After the case opens, place the order and report each step under Orders › Update progress; the buyer is reminded at once. Tracking numbers, other proofs and inspection photos go through case messages.']] },
      src: { k: 'Source', own: 'Seller’s own', price: 'Platform price', yuan: v => `¥${v}`, proofsK: 'Proofs handed over', check: 'Check the proofs', via: 'The seller provides proofs in Eravon case messages',
        asr: { verifiable: 'Verifiable', recorded: 'On record', sourced: 'Bought to order', own: 'Seller’s own' }, asrAll: 'Any source',
        asrHint: { verifiable: 'The invoice or serial number can be checked with the issuer', recorded: 'The order and the exchange are kept on record', sourced: 'The seller buys it on the platform named', own: 'The seller’s own goods or service' },
        proof: { waybill: 'Tracking number', invoice: 'Invoice', serial: 'Serial number', record: 'Kept record' },
        how: { waybill: 'Look up the delivery record on the courier’s site', invoice: 'Check the invoice number, date and amount on the State Taxation Administration’s verification site', serial: 'Look the serial number up on the brand’s site', record: 'Check the record’s hash with Zikaron' },
        open: 'Open the verification site', kind: 'Where it comes from', kOwn: 'My own', kBuy: 'Bought to order', link: 'Source link', linkPh: 'Paste the item link or share text', plat: 'Platform', priceL: 'Platform price (yuan)', proofsL: 'Proofs you promise',
        eLink: 'Invalid link. Please paste an item link that starts with http or https.', eLinkNone: 'The source link is missing. Please paste the item link.', ePrice: 'Invalid price. Please enter an amount with at most two decimals.', eProof: 'No proof chosen. Please choose at least 1.',
        c2cHint: 'Platforms of private sellers issue no invoice. Please keep the confirmation window shorter than that platform’s, and keep a record when you order.' },
      pw: { title: 'Publishing', name: 'Item name', desc: 'Description', del: 'Delivery notes', imgs: 'Images', count: n => `${n}`, price: 'Price', deliver: 'Delivery window', confirm: 'Confirmation window', tiers: 'Refund tiers', cat: 'Category', from: 'Ships from', ref: 'Referrer', limit: 'Order limit', stages: 'Phases', none: '(empty)', want: 'Package', got: 'On chain',
        every: 'Reading the chain every second', item: 'Item', dismiss: 'Remove', sample: 'Sample mode · the chain is not read', waitPost: 'Waiting for you to publish in Eravon', check: 'Check', review: 'Review', list: 'Listing', posted: 'On chain', postedSettling: 'On chain · confirming',
        good: n => `All ${n} checks match`, bad: n => `${n} ${n === 1 ? 'field differs' : 'fields differ'} from the package`, listed: 'Listed', view: 'View item', listSoon: 'Passed · listed once confirmed', listing: 'Passed · being written to the catalog' },
      rc: { 'M-BLOCK': 'Market block missing or invalid', 'M-CATEGORY': 'Invalid category', 'M-GUILD': 'The Akhuzan Covenant Guild is not a candidate judge', 'M-IMAGE': 'No usable image', 'M-TEXT': 'Control or direction-changing characters in the text', 'M-TOKEN': 'Settlement token is not this chain’s USDC', 'M-OPEN': 'Opening window longer than 3 days', 'M-MISMATCH': 'Not as pictured, or too little information', 'M-PAUSED': 'A category not accepted for now (see Terms and privacy)', 'M-OTHER': 'Other' },
      rcN: ['moving money for others, exchange, gift cards', 'other people’s data, identity and papers', 'posing as others: ghostwriting, fake reviews', 'intrusion and malware', 'gambling and adult content', 'drugs, weapons, trade in people', 'promised returns, lending, token offerings', 'people or regions under full sanctions', 'stolen goods and counterfeits', 'pirated works and cracked licences'], rcR: (c, t) => `Covenant ${c} · ${t}`,
      badImg: 'Unable to read this image. Please choose another.', remove: 'Remove', rmTier: 'Delete', optional: ' (optional)', inDays: ' (days)', tierWhen: 'Applies when', tierPct: 'Refund share', cover: 'Cover', uploading: 'Uploading images', uploadErr: 'Image upload failed. Please try again.',
      phaseWhat: 'Phase name', phaseAmt: 'Amount', phaseDays: 'Delivery', phaseNote: 'Additional notes for this phase', dayU: 'days',
      defTiers: [[0, 'Delivered as described'], [30, 'Minor flaw, still usable'], [100, 'Not delivered or not as described']],
      eName: 'Name is empty. Please enter an item name.', eImg: 'No images yet. Please add at least 1.', ePrice: 'Invalid price. Please enter a price above 0.', ePricePh: 'Invalid phase amount. Please enter an amount above 0 for each phase.', eNet: 'No network selected. Please choose at least 1.',
      eDd: 'Invalid delivery window. Please enter at least 1 day.', eCd: 'Invalid confirmation window. Please enter at least 1 day.', eT2: 'Too few refund tiers. Please set at least 2.', eT: 'Incomplete refund tier. Please enter a share from 0 to 100 and when it applies.', eTdup: 'Duplicate refund share. Please use a different share for each tier.', eTends: 'Refund tiers must start at 0% and end at 100%. Please add both.', ePh: 'Incomplete phase. Please enter a name, amount and days for each phase.',
      of: { btn: 'Quote', t: 'Quote for this buyer', opt: 'Variant', qty: 'Quantity', total: 'Total', to: 'Ships to', days: 'Delivery within', note: 'Note', notePh: 'Optional', make: 'Download package', next: 'The package has been downloaded. Import and publish it in Eravon; the buyer can then pay in this conversation.', eOpt: 'Choose a variant', eQty: 'Quantity is a whole number from 1 to 99', ePrice: 'Enter a total above 0 with at most two decimals', eTo: 'Choose where to ship', net: 'Network',
        card: 'Quote', waitB: 'Waiting for the seller to publish', waitS: 'Not published yet', again: 'Create again', live: 'Published', ref: 'Quote number', hint: 'The total includes freight. A quote is for one order.' },
      gapp: { foot: 'Download the market app', go: 'Downloading. Open it from the notification bar; if the phone asks, allow this browser to install apps.' },
      hs: { k: 'Add to home screen', t: 'Keep the market on your home screen', s: 'Opens like an app, no download', add: 'Add', how: 'How', on: { s26: ['Tap ···, then Share', 'At the bottom right; if you see Share, tap it directly'], s27: ['Tap the Page Menu, then Share', 'Next to the address; if you see Share, tap it directly'], s18: ['Tap Share', 'At the bottom of the screen'], addr: ['Tap Share', 'At the right of the address bar'], share: ['Tap Share in the browser', 'If you do not see it, open the menu first'], dots: ['Tap ⋮', 'At the top right'], bars: ['Tap ☰', 'At the bottom right'], menu: ['Open the browser menu', 'At the top right or the bottom'], wx: ['Tap ··· at the top right', ''], home: ['Choose Add to Home Screen', 'Scroll down to find it'], more: ['Choose Add to Home Screen', 'Scroll down; if it is not there, tap View More first'], inst: ['Choose Install and create shortcut', 'Then Install; some versions say Add to Home screen'], sam: ['Choose Add page to, then Home screen', 'If the address bar shows an install icon, tap that'], edge: ['Choose Add to phone', 'Then Install'], desk: ['Choose Add to Home screen or Install app', 'If it is not there, look under Tools or More'], out: ['Choose Open in browser', 'It cannot be added from inside this app'], add: ['Tap Add', 'The icon is then on your home screen'], app: ['Tap Add', 'Leave Open as Web App on'], put: ['Tap Add or Install', 'The icon is then on your home screen'], then: ['Then tap How at the top', ''], alt: 'If the option is missing, open this site in Safari and add it from there.', web: 'If it still opens as a web page, add it again from Chrome or Edge.' }, note: 'You sign in once more the first time you open it from there.', ok: 'Got it', done: 'Added to your home screen' },
      evq: { t: 'What is Eravon?', p: ['Eravon is an open-source escrow trading protocol built on the Ethereum Virtual Machine. It is developed by The Akhuzan Covenant Guild and free for everyone to use. In Eravon you buy and sell with your own private key, safely and privately.', 'Akhuzan Market is an open-source escrow marketplace built on Eravon, and if you wish, you can build a market of your own on Eravon too.'] },
      kinds: { t: 'What to remind me of', messages: 'New messages', trade: 'Requests and prices', orders: 'Order progress', due: 'Deadlines', watch: 'Saved items and followed shops', dueT: 'Switch off deadline reminders', dueW: 'You will no longer hear when the time to confirm receipt, or an item’s listing, is about to end. Once the time to confirm has passed, the payment goes to the seller.', dueOff: 'Switch off' },
      rehearsal: 'Rehearsal site: test networks only. Tokens here are worth nothing and data is cleared at any time.', copyLink: 'Copy link',
      gsl: { mine: 'My items', title: { edit: 'Edit item', renew: 'Renew item', copy: 'Copy item' }, edit: 'Edit', renew: 'Renew', copy: 'Copy', gone: 'Item not found', expired: 'Expired', until: d => `valid to ${d}`, soon: t => `Expires in ${t}; it takes no orders after that`, packs: n => `${n} packages`, posting: (n, t) => `${n} of ${t} posted`, allMatch: n => `All ${n} match the package`,
        keep: 'Only price, stock, freight or networks changed. No new review is needed.', again: 'The item itself changed. It is reviewed again after publishing and is not shown until it passes.', oldLink: 'After publishing the new version, unlist the old one in Eravon. Old payment links work until then.', eCat: 'Choose a category', ePhShip: 'An item in phases takes one freight tier.' },
      itemName: 'Item name', yourShop: 'Your shop', zipDone: n => `Created · ${n}`,
      pkgText: 'Description (enter it in Eravon exactly as shown)', pkgCopy: 'Copy description',
    },
  }, 'base');

  /* ---------- 图标 ---------- */
  const sv = (d, w = 2) => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="${w}" stroke-linecap="round" stroke-linejoin="round">${d}</svg>`;
  const ICON = {
    want: '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M8.5 5.5H7a2 2 0 0 0-2 2V18a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V7.5a2 2 0 0 0-2-2h-1.5"/><circle cx="12" cy="5.2" r="2"/><path d="M8.7 11.6h6.6M8.7 15.4h4"/></svg>',
    search: sv('<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>'),
    bell: sv('<path d="M6 16V11a6 6 0 0 1 12 0v5l1.5 2h-15z"/><path d="M10 20.5a2 2 0 0 0 4 0"/>'),
    pin: sv('<path d="M12 21s-6.5-5.6-6.5-11A6.5 6.5 0 0 1 18.5 10c0 5.4-6.5 11-6.5 11z"/><circle cx="12" cy="10" r="2.3"/>'),
    heart: sv('<path d="M12 20s-7-4.4-7-10a4 4 0 0 1 7-2.6A4 4 0 0 1 19 10c0 5.6-7 10-7 10z"/>'),
    globe: sv('<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.6 2.6 3.9 5.6 3.9 9s-1.3 6.4-3.9 9c-2.6-2.6-3.9-5.6-3.9-9S9.4 5.6 12 3z"/>'),
    dl: sv('<path d="M12 4v11M7 10l5 5 5-5M5 20h14"/>'),
    pic: sv('<rect x="3" y="5" width="18" height="14" rx="2.5"/><circle cx="8.5" cy="10" r="1.6"/><path d="M4 17l5-4.5 4 3.5 3-2.5 4 3.5"/>'),
    home: sv('<path d="M4 10.5 12 4l8 6.5V20H4z"/>', 1.9),
    grid: sv('<rect x="4" y="4" width="7" height="7" rx="2"/><rect x="13" y="4" width="7" height="7" rx="2"/><rect x="4" y="13" width="7" height="7" rx="2"/><rect x="13" y="13" width="7" height="7" rx="2"/>', 1.8),
    plus: sv('<path d="M12 5v14M5 12h14"/>', 2.4),
    orders: sv('<path d="M5.5 3.5h13v17l-2.6-1.6-2.3 1.6-2.1-1.6-2.1 1.6-2.3-1.6-2.6 1.6z"/><path d="M9 8.5h6M9 12.5h6"/>', 1.9),
    me: sv('<circle cx="12" cy="8.5" r="3.8"/><path d="M4.8 20.2a7.2 7.2 0 0 1 14.4 0"/>', 1.9),
    chat: sv('<path d="M4.5 5.5h15v11h-8.2L7 20v-3.5H4.5z"/>', 1.9),
    trash: sv('<path d="M5 7h14M10 7V5h4v2M7 7l.8 12h8.4L17 7"/>', 1.9),
    up: sv('<path d="M12 19V6M6.5 11.5 12 6l5.5 5.5"/>', 2.2),
    help: sv('<path d="M12 4.2c4.7 0 8.3 3.1 8.3 7.2s-3.6 7.2-8.3 7.2c-1 0-2-.1-2.9-.4L5 20l.9-3.5c-1.4-1.3-2.2-3.1-2.2-5.1 0-4.1 3.6-7.2 8.3-7.2z"/><path d="M8.9 12.6c.8 1 1.9 1.6 3.1 1.6s2.3-.6 3.1-1.6"/>', 1.8),
    bot: sv('<rect x="5" y="8" width="14" height="11" rx="3.6"/><path d="M12 8V5.2M2.9 12.4v2.4M21.1 12.4v2.4M10 16h4"/><circle cx="12" cy="4.2" r="1"/><path d="M9.3 12.2v.6M14.7 12.2v.6" stroke-width="2.3"/>', 1.7),
    term: sv('<rect x="3" y="4.5" width="18" height="15" rx="3.5"/><path d="m7.5 10 2.8 2.2-2.8 2.2M13 14.6h3.5"/>'),
    check: sv('<path d="M5 12.5 10 17 19 7"/>', 2.6),
    cal: sv('<rect x="4" y="5.5" width="16" height="14.5" rx="3"/><path d="M4 10h16M8.5 3.5v3.5M15.5 3.5v3.5"/>'),
    left: sv('<path d="m14.5 6-6 6 6 6"/>', 2.2), right: sv('<path d="m9.5 6 6 6-6 6"/>', 2.2),
    down: sv('<path d="m6 9.5 6 6 6-6"/>', 2.2), upc: sv('<path d="m6 14.5 6-6 6 6"/>', 2.2),
    erase: sv('<path d="M4 7h16M9 7V4.5h6V7M6.5 7l1 12.5h9l1-12.5"/>'),
    code: sv('<path d="m8.5 7-5 5 5 5M15.5 7l5 5-5 5"/>'),
    doc: sv('<path d="M6.5 3.5h7l4 4v13h-11z"/><path d="M13.5 3.5v4h4M9 12h6M9 15.5h6"/>'),
    ext: sv('<path d="M14 4h6v6M20 4l-9 9M18 14v4a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h4"/>'),
    eye: sv('<path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z"/><circle cx="12" cy="12" r="3"/>', 1.8),
    eyeoff: sv('<path d="M4 4l16 16"/><path d="M9.9 5.8A9.6 9.6 0 0 1 12 5.5c6 0 9.5 6.5 9.5 6.5a16 16 0 0 1-3 3.6M6.6 7.4A16 16 0 0 0 2.5 12S6 18.5 12 18.5a9 9 0 0 0 4-.9"/><path d="M9.9 9.9a3 3 0 0 0 4.2 4.2"/>', 1.8),
    copy: sv('<rect x="8" y="8" width="12" height="12" rx="2.5"/><path d="M16 8V6a2 2 0 0 0-2-2H6a2 2 0 0 0-2 2v8a2 2 0 0 0 2 2h2"/>'),
    share: sv('<path d="M14 5.500 20.500 12 14 18.500v-3.800c-4.700 0-8 1.300-10.500 4.300.8-5 4-8.900 10.500-9.700Z"/>'),
    link: sv('<path d="M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1"/><path d="M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1"/>'),
    filter: sv('<path d="M4 6.5h16M7 12h10M10 17.5h4"/>'),
    clock: sv('<circle cx="12" cy="12" r="8"/><path d="M12 8v4.2l2.8 1.8"/>'),
    shop: sv('<path d="M4 9.5 5.5 4.5h13L20 9.5"/><path d="M4 9.5a2.7 2.7 0 0 0 5.3 0 2.7 2.7 0 0 0 5.4 0 2.7 2.7 0 0 0 5.3 0"/><path d="M5.5 12v7.5h13V12"/>', 1.9),
    sort: sv('<path d="m8 10 4-4 4 4"/><path d="m8 14 4 4 4-4"/>'),
    dots: sv('<circle cx="5.5" cy="12" r="1.1"/><circle cx="12" cy="12" r="1.1"/><circle cx="18.5" cy="12" r="1.1"/>', 2),
    flag: sv('<path d="M6 21V4.5M6 5h11l-2 4 2 4H6"/>', 1.9),
    wide: sv('<path d="M14 5h5v5M19 5l-6 6M10 19H5v-5M5 19l6-6"/>', 1.9),
    save: sv('<path d="M12 4v11M7.5 10.5 12 15l4.5-4.5M5 19.5h14"/>', 2),
    qr: sv('<rect x="4" y="4" width="6" height="6" rx="1"/><rect x="14" y="4" width="6" height="6" rx="1"/><rect x="4" y="14" width="6" height="6" rx="1"/><path d="M14 14h2v2h-2zM18 14h2M14 18h2v2M20 17v3h-2"/>', 1.8),
    shield: sv('<path d="M12 3.5 5 6v5.5c0 4.2 2.8 7.4 7 9 4.2-1.6 7-4.8 7-9V6z"/><path d="m9 12 2.2 2.2L15 10.5"/>', 1.8),
    x: sv('<path d="M6 6l12 12M18 6 6 18"/>', 2.2),
    lock: sv('<rect x="5.5" y="10.5" width="13" height="9.5" rx="2.2"/><path d="M8.5 10.5V8a3.5 3.5 0 0 1 7 0v2.5"/>', 1.8),
    bag: sv('<path d="M6 8.5h12l-1 11H7z"/><path d="M9 8.5V7.2a3 3 0 0 1 6 0v1.3"/>'),
    truck: sv('<path d="M3 7h10.5v9.5H3z"/><path d="M13.5 10.2h3.8L21 13.4v3.1h-7.5z"/><circle cx="7.2" cy="17.4" r="1.7" fill="var(--node,none)"/><circle cx="17.2" cy="17.4" r="1.7" fill="var(--node,none)"/>'),
    depot: sv('<path d="M4 20V9.6L12 5l8 4.6V20"/><path d="M8 20v-7.2h8V20M8 16.4h8"/>'),
    inspect: sv('<circle cx="10.8" cy="10.8" r="6.3"/><path d="m15.4 15.4 4.6 4.6M8.1 11l1.9 1.9 3.4-3.8"/>'),
    box: sv('<path d="M12 3.6 19.5 7.6v8.8L12 20.4l-7.5-4V7.6z"/><path d="M4.7 7.7 12 11.6l7.3-3.9M12 11.6v8.6"/>'),
    plane: sv('<path d="M20 4 4 10.2l6.4 3.4L13.8 20z"/><path d="M20 4l-9.6 9.6"/>'),
    coin: sv('<circle cx="12" cy="12" r="7.8"/><path d="M14.6 9.4c-.5-.8-1.4-1.2-2.6-1.2-1.5 0-2.6.7-2.6 1.9 0 2.7 5.3 1.1 5.3 3.8 0 1.2-1.1 1.9-2.7 1.9-1.3 0-2.3-.5-2.8-1.4M12 6.8v1.4M12 15.8v1.4"/>'),
    pass: sv('<path d="M6 3.8h8.6L18 7.2v13H6z"/><path d="M14.4 3.8v3.6H18"/><path d="m9.3 13.8 1.9 1.9 3.6-4"/>'),
    homeok: sv('<path d="M4.5 11 12 4.6 19.5 11v8.6h-15z"/><path d="m9.2 13.9 2 2 3.6-4"/>'),
    minus: sv('<path d="M6 12h12"/>', 2.4),
    c_electronics: sv('<path d="M4 15v-3a8 8 0 0 1 16 0v3"/><rect x="3" y="14" width="4.5" height="6.5" rx="1.8"/><rect x="16.5" y="14" width="4.5" height="6.5" rx="1.8"/>', 1.7),
    c_food: sv('<path d="M4 10h13v3.5a5.5 5.5 0 0 1-5.5 5.5h-2A5.5 5.5 0 0 1 4 13.5z"/><path d="M17 11h1.3a2.6 2.6 0 0 1 0 5.2H16.5"/><path d="M8.5 3.5c-.9 1.1.9 2.1 0 3.2M12.5 3.5c-.9 1.1.9 2.1 0 3.2"/>', 1.7),
    c_home: sv('<path d="M5 11V8.5a3 3 0 0 1 3-3h8a3 3 0 0 1 3 3V11"/><path d="M3 13.2a2 2 0 0 1 4 0V15h10v-1.8a2 2 0 0 1 4 0V18.5H3z"/><path d="M6 18.5V20.5M18 18.5V20.5"/>', 1.7),
    c_beauty: sv('<path d="M8.8 12.2h6.4v8.3H8.8z"/><path d="M10 12.2V7.3l4-3.3v8.2"/>', 1.7),
    c_apparel: sv('<path d="M8.5 4 4 6.6l1.7 3.9 2.6-1.1V20h7.4V9.4l2.6 1.1L20 6.6 15.5 4a3.5 3.5 0 0 1-7 0z"/>', 1.7),
    c_books: sv('<path d="M3 5.7C5.2 4.6 8.5 4.6 12 6.7c3.5-2.1 6.8-2.1 9-1V19c-2.2-1.1-5.5-1.1-9 1-3.5-2.1-6.8-2.1-9-1z"/><path d="M12 6.7V20"/>', 1.7),
    c_services: sv('<path d="m14.5 4.5 5 5L9 20H4v-5z"/><path d="m12.5 6.5 5 5"/>', 1.7),
    c_outdoor: sv('<path d="M3 19.5 9.5 7l4 7 2.5-4 5 9.5z"/><path d="M8 12.5l1.5 1.5 1.3-1.6"/>', 1.7),
    c_digital: sv('<path d="M7 3.5h7l4 4v13H7z"/><path d="M14 3.5v4h4"/><path d="M12.5 11v5.5M10 14l2.5 2.5L15 14"/>', 1.7),
  };
  const catIcon = id => ICON['c_' + id] || ICON.grid;

  /* ---------- 小件 ---------- */
  function el(tag, attrs, ...kids) {
    const n = document.createElement(tag);
    for (const [k, v] of Object.entries(attrs || {})) {
      if (v == null || (v === false && !k.startsWith('aria-'))) continue;
      if (k === 'class') n.className = v;
      else if (k === 'html') n.innerHTML = v; /* 只用于本文件里的图标 */
      else if (k.startsWith('on')) n.addEventListener(k.slice(2), v);
      else if (k.startsWith('aria-')) n.setAttribute(k, String(v));
      else n.setAttribute(k, v === true ? '' : v);
    }
    for (const c of kids.flat(3)) if (c != null && c !== false) n.append(c.nodeType ? c : document.createTextNode(String(c)));
    return n;
  }
  const icon = (name, size) => el('span', { class: 'ic', 'data-i': name, 'aria-hidden': 'true', html: size ? ICON[name].replace('<svg', `<svg width="${size}" height="${size}"`) : ICON[name] });
  const short = h => h.length > 16 ? h.slice(0, 8) + '…' + h.slice(-6) : h;
  /* 金额最多写两位小数；不到一分钱的写明，不写成 0 */
  const num = n => { const v = Number(n); return v && Math.abs(v) < 0.005 ? '<\u20600.01' : v.toLocaleString('en-US', { maximumFractionDigits: 2 }); };
  /* 要他备足的数（押金、诉讼费、还差多少）往上进一分：照写出来的数补，就够 */
  const numUp = n => num(Math.ceil(Number(n) * 100 - 1e-6) / 100);
  const toast = (msg, ms = 2400) => {
    let t = $('.toast'); if (!t) { t = el('div', { class: 'toast', role: 'status' }); document.body.append(t); }
    t.textContent = msg; t.classList.add('on'); clearTimeout(t._h); t._h = setTimeout(() => t.classList.remove('on'), ms);
  };
  const store = {
    get(k, d) { try { const v = localStorage.getItem('am.' + k); return v == null ? d : JSON.parse(v); } catch (e) { return d; } },
    set(k, v) { try { localStorage.setItem('am.' + k, JSON.stringify(v)); } catch (e) { } },
    del(k) { try { localStorage.removeItem('am.' + k); } catch (e) { } },
  };
  /* 跟着账号走的东西：写下时记着是哪个账号的，别的账号与没登录时都读不到。没登录时写的，归第一个读到它的账号。
     draft 是没做完的一步（代购请求、报价），只在这个标签页里，退出登录即清；kept 留在这台浏览器上（退款地址） */
  const owner = () => (session.account && session.account.address) || (session.token ? store.get('recOwner', '') : '');
  const owned = box => ({
    get(k) {
      let r; try { r = JSON.parse(box().getItem('am.' + k) || 'null'); } catch (e) { return null; }
      if (typeof r === 'string') r = { who: '', v: r };
      if (!r || typeof r.who !== 'string') return null;
      const me_ = owner(); if (r.who && r.who !== me_) return null;
      if (!r.who && me_) this.set(k, r.v);
      return r.v;
    },
    set(k, v) { try { box().setItem('am.' + k, JSON.stringify({ who: owner(), v })); } catch (e) { } },
    del(k) { try { box().removeItem('am.' + k); } catch (e) { } },
  });
  /* 安卓应用里每一页各开一屏，标签页的存储互不相通；从桌面打开的，收起来再开也是新的一份。草稿改记在本机 */
  const draft = owned(() => window.AkhuzanApp || window.AMN ? localStorage : sessionStorage), kept = owned(() => localStorage);
  const isAddr = v => /^0x[0-9a-fA-F]{40}$/.test(v);
  /* 显示时区：默认跟随系统，可在「我的 › 账号」里改，只记在这台浏览器上。
     服务器、链上与公开数据文件里的时间一律是 UTC；这里只管显示。期限照旧按「还剩多久」算，与时区无关 */
  const sysTz = () => { try { return Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC'; } catch (e) { return 'UTC'; } };
  const tzOk = z => { try { new Intl.DateTimeFormat('en', { timeZone: z }); return true; } catch (e) { return false; } };
  const tzOf = () => { const z = store.get('tz', ''); return z && tzOk(z) ? z : sysTz(); };
  let tzF = null, tzFz = '';
  const tzParts = d => {
    const z = tzOf();
    if (tzFz !== z) { tzF = new Intl.DateTimeFormat('en-CA', { timeZone: z, year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', hourCycle: 'h23' }); tzFz = z; }
    const p = {}; for (const x of tzF.formatToParts(d)) p[x.type] = x.value; return p;
  };
  /* 「2026-12-06 20:28」，按显示时区 */
  const fmtTime = iso => { const d = new Date(iso); if (isNaN(d)) return ''; const p = tzParts(d); return `${p.year}-${p.month}-${p.day} ${p.hour}:${p.minute}`; };
  const fmtDate = iso => fmtTime(iso).slice(0, 10);
  /* 一个时区此刻相对 UTC 的偏移，写成「UTC+8」「UTC−3:30」 */
  const tzOffset = (zone, at) => {
    try {
      const s = new Intl.DateTimeFormat('en', { timeZone: zone || tzOf(), timeZoneName: 'shortOffset' }).formatToParts(at || new Date()).find(x => x.type === 'timeZoneName').value;
      return s.replace('GMT', 'UTC').replace('-', '−').replace(/^UTC$/, 'UTC+0');
    } catch (e) { return 'UTC'; }
  };
  /* 常用城市的中文名，搜「北京」「纽约」能找到；别的时区照英文城市名或偏移搜 */
  const TZ_ZH = { 'Asia/Shanghai': '上海 北京 中国', 'Asia/Hong_Kong': '香港', 'Asia/Macau': '澳门', 'Asia/Taipei': '台北 台湾', 'Asia/Tokyo': '东京 日本', 'Asia/Seoul': '首尔 韩国', 'Asia/Singapore': '新加坡',
    'Asia/Kuala_Lumpur': '吉隆坡 马来西亚', 'Asia/Bangkok': '曼谷 泰国', 'Asia/Ho_Chi_Minh': '胡志明市 越南', 'Asia/Manila': '马尼拉 菲律宾', 'Asia/Jakarta': '雅加达 印度尼西亚', 'Asia/Kolkata': '加尔各答 印度', 'Asia/Dubai': '迪拜 阿联酋',
    'Asia/Riyadh': '利雅得 沙特', 'Asia/Jerusalem': '耶路撒冷 以色列', 'Asia/Almaty': '阿拉木图 哈萨克斯坦', 'Asia/Urumqi': '乌鲁木齐', 'Europe/Istanbul': '伊斯坦布尔 土耳其', 'Europe/Moscow': '莫斯科 俄罗斯', 'Europe/London': '伦敦 英国',
    'Europe/Dublin': '都柏林 爱尔兰', 'Europe/Paris': '巴黎 法国', 'Europe/Berlin': '柏林 德国', 'Europe/Amsterdam': '阿姆斯特丹 荷兰', 'Europe/Brussels': '布鲁塞尔 比利时', 'Europe/Zurich': '苏黎世 瑞士', 'Europe/Vienna': '维也纳 奥地利',
    'Europe/Rome': '罗马 意大利', 'Europe/Madrid': '马德里 西班牙', 'Europe/Lisbon': '里斯本 葡萄牙', 'Europe/Stockholm': '斯德哥尔摩 瑞典', 'Europe/Oslo': '奥斯陆 挪威', 'Europe/Copenhagen': '哥本哈根 丹麦', 'Europe/Helsinki': '赫尔辛基 芬兰',
    'Europe/Warsaw': '华沙 波兰', 'Europe/Prague': '布拉格 捷克', 'Europe/Budapest': '布达佩斯 匈牙利', 'Europe/Athens': '雅典 希腊', 'America/New_York': '纽约 美国东部', 'America/Chicago': '芝加哥 美国中部', 'America/Denver': '丹佛 美国山地',
    'America/Los_Angeles': '洛杉矶 旧金山 美国西部', 'America/Toronto': '多伦多 加拿大', 'America/Vancouver': '温哥华 加拿大', 'America/Mexico_City': '墨西哥城', 'America/Sao_Paulo': '圣保罗 巴西', 'America/Argentina/Buenos_Aires': '布宜诺斯艾利斯 阿根廷',
    'America/Santiago': '圣地亚哥 智利', 'Africa/Johannesburg': '约翰内斯堡 南非', 'Australia/Sydney': '悉尼 澳大利亚', 'Australia/Melbourne': '墨尔本 澳大利亚', 'Australia/Perth': '珀斯 澳大利亚', 'Pacific/Auckland': '奥克兰 新西兰', 'UTC': '协调世界时' };
  /* 全部时区，每个带当地的叫法（如「中国标准时间」），供设置里搜 */
  const tzList = () => {
    let zs; try { zs = Intl.supportedValuesOf('timeZone'); } catch (e) { zs = ['UTC', 'Asia/Shanghai', 'Asia/Hong_Kong', 'Asia/Tokyo', 'Asia/Singapore', 'Europe/London', 'Europe/Berlin', 'America/New_York', 'America/Los_Angeles', 'Australia/Sydney']; }
    if (!zs.includes('UTC')) zs = ['UTC'].concat(zs);
    return zs.map(z => {
      let name = ''; try { name = new Intl.DateTimeFormat(LOC, { timeZone: z, timeZoneName: 'long' }).formatToParts(new Date()).find(x => x.type === 'timeZoneName').value; } catch (e) { }
      const city = TZ_ZH[z] || '';
      return { v: z, name: [...new Set([EN ? '' : city.split(' ')[0], name].filter(Boolean))].join(' · '), off: tzOffset(z), k: (z + ' ' + city + ' ' + name + ' ' + tzOffset(z)).toLowerCase().replace(/_/g, ' ') };
    });
  };
  /* 时长：整天写天，否则整小时写小时，再否则写分钟 */
  function dur(sec) { return sec % 86400 === 0 ? S.dur(sec / 86400, 'd') : sec % 3600 === 0 ? S.dur(sec / 3600, 'h') : sec >= 172800 ? S.dur(Math.round(sec / 86400), 'd') : sec >= 7200 ? S.dur(Math.round(sec / 3600), 'h') : S.dur(Math.max(1, Math.round(sec / 60)), 'm'); }
  /* 设备：安卓与电脑走 Eravon 应用；苹果设备上还没有 Eravon，走 AI 代理。iPadOS 的浏览器自称 Mac，用「Mac 却有触屏」认。 */
  const UA = navigator.userAgent;
  const isAndroid = /Android/i.test(UA);
  const isIOS = !isAndroid && (/iPhone|iPad|iPod/.test(UA) || (/Macintosh/.test(UA) && navigator.maxTouchPoints > 1));
  const isMobile = isAndroid || isIOS;
  /* 复制。剪贴板接口不许用时换旧法再试；仍不成的，把原文选中摆出来，由用户自己复制 */
  async function copyText(text, btn, pre) {
    let ok = false; try { await navigator.clipboard.writeText(text); ok = true; } catch (e) { }
    if (!ok) { const t = el('textarea', { readonly: '', 'aria-hidden': 'true', style: 'position:fixed;top:0;left:0;opacity:0' }), at = document.activeElement; t.value = text; ($('.sheet') || document.body).append(t); t.select(); try { ok = document.execCommand('copy'); } catch (e) { } t.remove(); if (at && at.focus) at.focus({ preventScroll: true }); }
    if (!ok) { const box = pre || el('pre', { class: 'code' }, text); if (!pre) sheetOf(S.copyFailT, el('div', { class: 'form' }, el('p', { class: 'hint' }, S.copyFail), box)); else toast(S.copyFail); const r = document.createRange(); r.selectNodeContents(box); const s = getSelection(); s.removeAllRanges(); s.addRange(r); return false; }
    if (btn) { btn.style.minWidth = btn.offsetWidth + 'px'; btn.style.height = btn.offsetHeight + 'px'; const keep = btn.innerHTML; btn.classList.add('done'); btn.innerHTML = ICON.check; btn.setAttribute('aria-label', S.copied); setTimeout(() => { btn.classList.remove('done'); btn.innerHTML = keep; btn.style.height = ''; btn.removeAttribute('aria-label'); }, 1600); }
    return true;
  }
  const AV_COLORS = ['#3f6553', '#7a5c8a', '#a2643d', '#3d5e7a', '#8a6a3d', '#5b6b4a', '#7a4a4a'];
  /* 头像：有图用图；没有则取名字首字，底色由地址定 */
  /* 头像先在本机裁成正方形、缩到 512 像素，存成 JPEG（重新编码即去掉照片里的拍摄信息与定位），再上传：
     手机拍的几兆大图也很快，服务器再缩成 256 像素 */
  async function avatarBlob(file) {
    const bmp = await createImageBitmap(file, { imageOrientation: 'from-image' });
    const side = Math.min(bmp.width, bmp.height), n = Math.min(512, side);
    const cv = document.createElement('canvas'); cv.width = n; cv.height = n;
    const cx = cv.getContext('2d'); cx.fillStyle = '#fff'; cx.fillRect(0, 0, n, n);
    cx.drawImage(bmp, (bmp.width - side) / 2, (bmp.height - side) / 2, side, side, 0, 0, n, n);
    return new Promise((ok, no) => cv.toBlob(b => b ? ok(b) : no(new Error('encode')), 'image/jpeg', 0.88));
  }
  /* 一行「头像」：现在的头像、「更换头像」、有头像时「移除」。kind 是 buyer（买家头像）或 shop（店铺头像） */
  function avatarRow(kind, acct, took) {
    const path = kind === 'shop' ? '/me/avatar' : '/me/buyer-avatar';
    const face = () => kind === 'shop' ? shopProfile(acct) : buyerProfile(acct);
    const has = () => !!(kind === 'shop' ? acct.avatar : acct.buyerAvatar);
    const pick = el('input', { type: 'file', accept: 'image/jpeg,image/png,image/webp', hidden: true });
    const box = el('div', { class: 'row avline', 'data-av': kind });
    const draw = (busy) => box.replaceChildren(el('span', { class: 'k' }, kind === 'shop' ? S.avShop : S.avBuyer),
      el('span', { class: 'v' }, el('span', { class: 'avslot' + (busy ? ' busy' : '') }, avatarOf(face(), 'lg')),
        el('label', { class: 'linkbtn' }, pick, busy ? S.avUploading : S.changeAvatar),
        has() && !busy ? el('button', { type: 'button', class: 'linkbtn', onclick: async () => { try { acct = await api('DELETE', path); took(acct); draw(); } catch (e) { toast(S.netErr); } } }, S.remove) : null));
    pick.onchange = async () => {
      const f = pick.files[0]; pick.value = ''; if (!f) return;
      let blob; try { blob = await avatarBlob(f); } catch (e) { return toast(S.badImg); }
      draw(true);
      try { acct = await api('PUT', path, blob, 'image/jpeg'); took(acct); toast(S.saved); }
      catch (e) { toast(e.code === 'E_TOO_LARGE' || e.code === 'E_FORM' ? S.badImg : e.code === 'E_RATE' ? S.rate : S.netErr); }
      draw();
    };
    draw();
    return box;
  }
  function avatarOf(p, cls) {
    const c = 'av' + (cls ? ' ' + cls : '');
    if (p && p.avatar) return el('img', { class: c, src: p.avatar, alt: '', loading: 'lazy' });
    const seed = (p && p.address) || '0x0'; let n = 0; for (const ch of seed) n = (n * 31 + ch.charCodeAt(0)) >>> 0;
    const name = (p && p.nickname) || '';
    return el('span', { class: c, style: `background:${AV_COLORS[n % AV_COLORS.length]}`, 'aria-hidden': 'true' }, name ? [...name][0] : seed.slice(2, 3).toUpperCase());
  }
  function crow(label, value, opts = {}) {
    const v = String(value);
    return el('div', { class: 'crow' + (opts.view ? ' longk' : '') },
      el('span', { class: 'k' }, label),
      el('span', { class: 'v' + (opts.mono === false ? '' : ' mono') + (opts.wrap ? ' lines' : ''), title: opts.full || v }, opts.mono === false ? v : (/^(0x)?[0-9a-f]{40,}$/i.test(v) ? short(v) : v)),
      el('span', { class: 'act' }, /* 两个固定位：复制、打开（或查看原文）；没有的留空，图标上下对齐 */
        opts.copy ? el('button', { type: 'button', class: 'mini', 'aria-label': S.copyV, title: S.copyV, html: ICON.copy, onclick: e => copyText(opts.copy, e.currentTarget) }) : el('span', { class: 'mini' }),
        opts.view ? el('button', { type: 'button', class: 'mini', 'data-raw': opts.view.k, 'aria-label': S.raw.k, title: S.raw.k, html: ICON.doc, onclick: opts.view.go }) : opts.link ? el('a', { class: 'mini', href: opts.link, target: '_blank', rel: 'noopener', 'aria-label': opts.linkLabel || S.open, title: opts.linkLabel || S.open, html: ICON.ext }) : el('span', { class: 'mini' })));
  }
  /* 卖家地址换过一次：旧的换成了哪一个，什么时候 */
  const lineageRow = r => crow(fmtDate(r.at), short(r.from) + ' → ' + short(r.to), { full: r.from + ' → ' + r.to, copy: r.from });
  function emptyState(title, sub, ...acts) { return el('div', { class: 'empty' }, el('b', {}, title), sub ? el('p', {}, sub) : null, acts.filter(Boolean).length ? el('div', { class: 'acts' }, acts) : null); }
  const segOf = (opts, cur, onpick) => el('div', { class: 'seg sm', role: 'tablist' }, opts.map(([k, label]) => el('button', { type: 'button', role: 'tab', 'aria-selected': k === cur, class: k === cur ? 'on' : '', onclick: () => onpick(k) }, label)));
  /* 弹层：手机从底部升起，桌面居中 */
  /* 「回到顶部」不压住内容：页面停下来时，它底下有键、输入框或字，就让到一边；滚开了再回来。客服键不让，一直在 */
  function yieldTo(key) {
    const over = () => {
      const r = key.getBoundingClientRect(), w = key.offsetWidth, x = r.right - w / 2, b = innerHeight - parseFloat(getComputedStyle(key).bottom) - w / 2;
      return [[0, 0], [-.42, 0], [.42, 0], [0, -.42], [0, .42]].some(([dx, dy]) => {
        const e = document.elementsFromPoint(x + dx * w, b + dy * w).find(t => t !== key && !key.contains(t) && !t.closest('.hpkey,.totop,.hppanel,.mask,.tabbar,.buybar'));
        if (!e || e.closest('a,button,input,select,textarea,label,summary,[role=button]')) return !!e;
        return [...e.childNodes].some(n => { if (n.nodeType !== 3 || !n.data.trim()) return false; const g = document.createRange(); g.selectNodeContents(n); return [...g.getClientRects()].some(q => q.right > x - w / 2 && q.left < x + w / 2 && q.bottom > b - w / 2 && q.top < b + w / 2); });
      });
    };
    let t; const look = () => { clearTimeout(t); t = setTimeout(() => key.classList.toggle('yields', key.getAttribute('aria-expanded') !== 'true' && over()), 140); };
    addEventListener('scroll', look, { passive: true }); addEventListener('resize', look); new ResizeObserver(look).observe(document.body); look();
  }
  function sheetOf(title, body, foot) {
    let left = null;
    const close = () => { const f = left; left = null; if (f) return f(); mask.classList.remove('on'); mask.classList.add('bye'); if (below) below.classList.remove('under'); document.removeEventListener('keydown', esc); setTimeout(() => mask.remove(), 250); };
    const esc = e => { if (e.key === 'Escape' && $$('.mask').at(-1) === mask) close(); };
    /* 只露最前面的一张：后面那张收下去，关了这张再回来，填着的都在；压暗的底只留最后面那一层 */
    const below = $$('.mask:not(.bye)').at(-1); if (below) below.classList.add('under');
    const mask = el('div', { class: 'mask' + (below ? ' over' : ''), onclick: e => { if (e.target === mask) close(); } },
      el('div', { class: 'sheet', role: 'dialog', 'aria-modal': 'true' },
        el('header', {}, el('b', {}, title), el('button', { class: 'x', type: 'button', 'aria-label': S.close, html: ICON.x, onclick: close })),
        el('div', { class: 'sbody' }, body), foot ? el('footer', {}, foot) : null));
    /* 要办一件事的弹窗，左下角都有「取消」；只给看、给复制的没有可取消的 */
    const ft = $('footer', mask), own = ft && $$('button', ft).find(b => b.textContent === S.cancel);
    const quit = own || (ft && !$('.copy', ft) ? el('button', { type: 'button', class: 'btn', onclick: close }, S.cancel) : null);
    if (quit) { $$('.atleft', ft).forEach(b => b.classList.remove('atleft')); quit.classList.add('ghost', 'atleft'); ft.prepend(quit); }
    document.body.append(mask); document.addEventListener('keydown', esc);
    /* 下面还有内容时底边渐隐；里面亮起一条报错，就把它滚进来 */
    const sb = $('.sbody', mask), more = () => $('.sheet', mask).classList.toggle('below', sb.scrollHeight - sb.scrollTop - sb.clientHeight > 6);
    sb.addEventListener('scroll', more, { passive: true }); new ResizeObserver(more).observe(sb); requestAnimationFrame(more);
    new MutationObserver(l => { more(); const e = l.map(m => m.target).find(t => t.nodeType === 1 && t.matches('.err.on') && t.textContent); if (e) requestAnimationFrame(() => e.scrollIntoView({ block: 'nearest' })); }).observe(sb, { subtree: true, childList: true, characterData: true, attributes: true, attributeFilter: ['class'] });
    requestAnimationFrame(() => mask.classList.add('on'));
    /* 换成另一张：标题与内容都换；onLeave 是用叉、点外面或 Esc 离开时要做的事（由它自己再关） */
    const swap = (t, b, onLeave) => { $('header b', mask).textContent = t; $('.sbody', mask).replaceChildren(b); const f = $('footer', mask); if (f) f.remove(); left = onLeave || null; };
    return { close, mask, swap, quit, left: () => { left = null; } };
  }

  /* 问答的展开与收起：浏览器自己的是一下子弹开的。这里把高度从现在过渡到要去的，半路上再点就从半路折回 */
  const folding = new WeakMap();
  document.addEventListener('click', e => {
    const q = e.target.closest && e.target.closest('.qa>summary'); if (!q || e.defaultPrevented) return;
    if (matchMedia('(prefers-reduced-motion: reduce)').matches || !q.parentNode.animate) return;
    e.preventDefault();
    const d = q.parentNode, was = folding.get(d), from = d.getBoundingClientRect().height, opening = was ? !was.opening : !d.open;
    if (was) was.run.cancel(); d.open = true; d.classList.toggle('shut', !opening);
    const line = d.offsetHeight - d.clientHeight, to = opening ? d.getBoundingClientRect().height : q.getBoundingClientRect().height + line;
    d.style.overflow = 'hidden';
    const run = d.animate({ height: [from + 'px', to + 'px'] }, { duration: Math.min(420, 220 + Math.abs(to - from) * .6), easing: 'cubic-bezier(.3,.7,.2,1)' });
    folding.set(d, { run, opening });
    run.onfinish = () => { folding.delete(d); if (!opening) d.open = false; d.classList.remove('shut'); d.style.overflow = ''; };
  });

  /* ---------- 数据：目录、资料、读数 ---------- */
  let CAT, PROF = {}, STATE = { funds: {} }, CONF = { sample: false, rpc: {}, siteOrigin: location.origin }, PHOTOS = {};
  let loading;
  const getJSON = async (u, opt) => { const r = await fetch(u, { cache: 'no-cache' }); if (!r.ok) { if (opt) return null; throw new Error(u + ' ' + r.status); } return r.json(); };
  /* 库存：卖家在卖家区设的剩余件数（stock.json），此后照这件商品新开的案数递减；没设的看上架时写的限单数；都没有就是不限。
     返回剩余件数，不限时是 null */
  let STOCK = {};
  /* 卖家设的数比上架时写的限单数新，才用卖家设的；之后又改过商品的，以新的限单数为准 */
  const leftOfSet = (s, opened, limitLeft, postedAt) => s && !(limitLeft != null && s.at && postedAt && s.at < postedAt) ? Math.max(0, s.left - Math.max(0, opened - s.opened)) : limitLeft;
  /* 一种规格还剩几件：各档运费共用这一种规格的库存，卖出的按这一种所有版本算，撤下的那档也在内 */
  const optionLeft = (it, opt) => {
    const l = (it.parts || []).filter(p => p.option === opt); if (!l.length) return null;
    const opened = Math.max(0, ...l.map(p => p.optionOpened || 0)), caps = l.filter(p => p.limit).map(p => Math.max(0, p.limit.max - opened));
    return leftOfSet(STOCK[it.options && it.options.length ? it.id + '#' + opt : it.id], it.options && it.options.length ? opened : it.opened || 0, caps.length ? Math.min(...caps) : null, l.flatMap(p => p.listings.map(x => x.postedAt)).sort().pop());
  };
  const stockLeft = it => {
    if (it.parts && it.parts.length) { const l = [...new Set(it.parts.filter(p => !p.soldOut).map(p => p.option))].map(o => optionLeft(it, o)); return l.some(x => x == null) ? null : l.reduce((a, x) => a + x, 0); }
    return leftOfSet(STOCK[it.id], it.opened || 0, it.limit ? it.limit.left : null, it.postedAt);
  };
  /* 起价只算还有货的规格；全卖完了照原来的写 */
  const priceSpan = it => {
    const l = (it.parts || []).filter(p => !p.soldOut && optionLeft(it, p.option) !== 0).map(p => p.price).sort((a, b) => a - b);
    return l.length ? { from: l[0], to: l[l.length - 1] } : { from: it.price, to: it.priceTo || it.price };
  };
  /* 无货：链上已因卖完下架（目录标了 soldOut），或剩余为 0 */
  const soldOut = it => !!it.soldOut || stockLeft(it) === 0;
  /* 演练站：每一处拉起 Eravon 的链接旁放一枚「复制链接」，好交给演练专用的那一份 Eravon，不碰这台电脑上自己装的 */
  let rehearsing = false;
  function rehearse() {
    if (rehearsing) return; rehearsing = true;
    const add = () => $$('a[href^="eravon://"]').forEach(a => {
      if (a.dataset.rl || !a.getAttribute('href').includes('?')) return; a.dataset.rl = '1';
      /* 与它旁边的键同高；放在「付款｜发给 AI 助手」这一对的外面，不插进中间 */
      const at = a.parentElement.classList.contains('pkjoin') ? a.parentElement : a, size = ['lg', 'sm'].find(k => a.classList.contains(k));
      const b = el('button', { type: 'button', class: 'btn rlink' + (size ? ' ' + size : ''), title: S.copyLink, onclick: e => { e.preventDefault(); payStart(a); copyText(a.getAttribute('href'), e.currentTarget); } }, S.copyLink);
      if (at.parentElement.matches('.login .acts')) { const g = el('span', { class: 'rlpair' }); at.replaceWith(g); g.append(b, at); } else at.after(b);
    });
    add(); new MutationObserver(add).observe(document.body, { childList: true, subtree: true });
  }
  function loadCatalog() {
    if (!loading) loading = (async () => {
      const [cat, prof, state, conf, stock] = await Promise.all([
        getJSON(ROOT + 'data/catalog.json'), getJSON(ROOT + 'data/profiles.json', true), getJSON(ROOT + 'data/state.json', true),
        getJSON(ROOT + 'api/config', true).catch(() => null), getJSON(ROOT + 'data/stock.json', true).catch(() => null), syncRecords()]);
      STOCK = (stock && stock.stock) || {};
      const photos = cat.sample ? await getJSON(ROOT + 'data/photos.json', true).catch(() => null) : null; /* 样张图片的出处 */
      /* 分类名记在 label：语言包里有的用它。不能拿语言代码当字段名，印尼文的代码 id 就是编号那一栏 */
      const named = (x, key) => { x.label = (PACK.cats && PACK.cats[key]) || x[DL]; };
      for (const c of cat.categories) { named(c, c.id); for (const x of c.subs) named(x, c.id + '/' + x.id); }
      CAT = cat; PROF = (prof && prof.accounts) || {}; if (state) STATE = state; if (conf) CONF = conf; PHOTOS = (photos && photos.items) || {};
      CAT._items = new Map(CAT.items.map(i => [i.id, i])); CAT._sellers = new Map(CAT.sellers.map(s => [s.address, s]));
      /* 换过钥的店：旧地址也认得出它，旧链接与关注照旧有效 */
      for (const s of CAT.sellers) for (const k of s.keys || []) if (!CAT._sellers.has(k)) CAT._sellers.set(k, s);
      const bar = $('.sample'); if (bar) { bar.textContent = CONF.rehearsal ? S.rehearsal : S.sample; bar.hidden = !CAT.sample && !CONF.rehearsal; }
      if (CONF.rehearsal) rehearse();
      return CAT;
    })();
    return loading;
  }
  /* 带英文版的样张字段：l10n.en 里有就用 */
  const L = (o, k) => (EN && o && o.l10n && o.l10n.en && o.l10n.en[k] != null) ? o.l10n.en[k] : o ? o[k] : undefined;
  /* 代购名单：经审核的代购声明，另一份公开数据文件。次序由服务器照公开的排序代码给（/api/rank/agents），成交数不参与 */
  let AGENTS = null, agentsP;
  function loadAgents() { if (!agentsP) agentsP = getJSON(ROOT + 'data/agents.json', true).then(j => (AGENTS = (j && j.agents) || []), () => (AGENTS = [])); return agentsP; }
  async function rankedAgents(platforms, country, scope) {
    const by = new Map((AGENTS || []).map(a => [a.account, a]));
    if (!by.size) return [];
    try {
      const r = await api('POST', '/rank/agents', { platforms: platforms ? [].concat(platforms) : [], country: country || null, scope: scope || null });
      const sc = screenAgents(r.accounts.map(a => by.get(a)).filter(Boolean));
      /* 收藏过的排在前面，其余照服务器给的次序 */
      const first = sc.keep.filter(a => agentSaved(a.account)), out = first.concat(sc.keep.filter(a => !agentSaved(a.account)));
      out.hidden = sc.hidden;
      return out;
    } catch (e) { toast(S.netErr); return []; }
  }
  const agentName = ag => L(ag, 'nickname') || short(ag.account);
  /* 代购范围：国内、跨境，或两样都做。声明里没有 home 一项的按接国内订单算 */
  const scopeOf = ag => ag.home === false ? 'abroad' : ag.ship ? 'both' : 'home';
  const scopeTag = ag => el('span', { class: 'sctag sc-' + scopeOf(ag) }, S.ag.sc[scopeOf(ag)]);
  const agentProfile = ag => ({ address: ag.account, nickname: agentName(ag), avatar: ag.avatar ? ROOT + ag.avatar.replace(/^\//, '') : null });
  const agentRecord = ag => {
    const fund = Object.entries(ag.funds || {}).map(([c, f]) => fundAvail(c, f)).filter(v => v != null), dep = fund.length ? Math.max(...fund) : null;
    return [ag.completed ? S.doneN(ag.completed) : S.ag.fresh, ag.completed ? (ag.disputes ? S.disputesN(ag.disputes) : S.noDisputes) : null, dep != null ? S.ag.dep(num(String(dep))) : null].filter(Boolean);
  };
  /* 每单金额上限：声明里写了才有，按人民币元；没写就是不限 */
  const capText = ag => ag.cap ? S.ag.capV(num(String(ag.cap))) : S.ag.capNone;
  /* 名片里的换行：分隔点跟着前一项，数与它的量词不拆开 */
  const snug = t => t.replace(/ · /g, '\u00a0· ').replace(/） 等/, '）等').replace(/ ?等 (\d+) 地/, m => (m[0] === ' ' ? ' ' : '') + m.trim().replace(/ /g, '\u00a0')).replace(/ (\d+) 地/g, '\u00a0$1\u00a0地').replace(/最低加价 (\S+) 元/, '最低加价\u00a0$1\u00a0元');
  function agentCard(ag, o = {}) {
    const G = S.ag, U = window.AM.bu, T = U.T, names = ag.platforms.map(platName), est = o.est;
    return el(o.tag || 'button', Object.assign({ class: 'ag' + (o.on ? ' on' : '') }, o.tag ? {} : { type: 'button' }, o.attrs || {}, { onclick: o.onclick || (() => window.AM.ap.open(ag)) }),
      el('div', { class: 'agh' }, avatarOf(agentProfile(ag), 'lg'), el('div', {}, el('b', {}, agentName(ag)), el('small', {}, names.slice(0, 3).join(S.sep) + (names.length > 3 ? G.more(names.length - 3) : ''))), agentSaved(ag.account) ? el('span', { class: 'agsaved', title: S.favOn, 'aria-label': S.favOn, role: 'img', html: ICON.heart }) : null),
      el('div', { class: 'agr' }, el('span', {}, G.rule), el('b', {}, snug(U.feeText(ag.fee)) || (L(ag, 'rule') ? null : '—'), L(ag, 'rule') ? el('i', { class: 'note', dir: 'auto' }, L(ag, 'rule')) : null)),
      ag.cap ? el('div', { class: 'agr agcap' }, el('span', {}, G.capK), el('b', {}, capText(ag))) : null,
      el('div', { class: 'agr' }, el('span', {}, G.proofs), el('b', {}, ag.proofs.length ? snug(ag.proofs.map(k => S.src.proof[k]).join(S.sep)) : '—')),
      o.to && o.to !== 'CN' ? window.AM.pl.shipRows(ag, o.to).map(([k, v]) => el('div', { class: 'agr' }, el('span', {}, k), el('b', {}, v))) : el('div', { class: 'agr' }, el('span', {}, G.destK), el('b', {}, snug(shipText(ag)))),
      o.ban ? el('div', { class: 'agr' }, el('span', {}, T.bansK), o.ban) : null,
      est && est.rows.length ? el('div', { class: 'agest' }, est.rows.map(([k, v, more]) => el('div', { class: 'agr' }, el('span', {}, k, more ? el('small', {}, more) : null), el('b', {}, v))), est.total ? el('div', { class: 'agr agtotal' }, el('span', {}, est.total[0]), el('b', {}, est.total[1])) : null) : null,
      est && est.over ? el('span', { class: 'tag warm' }, T.over) : null,
      el('div', { class: 'agf' }, ag.paused ? el('span', { class: 'agoff' }, T.paused) : el('span', {}, agentRecord(ag).concat(ag.reply ? T.replyShort[ag.reply] : []).join(S.sep)), scopeTag(ag)), verdictTag(agentShort(ag)));
  }
  /* 代购页的地址：发出去就是这位代购的声明，点进来可以直接发链接给他 */
  const agentHref = ag => 'agent.html?a=' + ag.account;
  /* 粘贴链接的框：认出链接与平台后交给 go。链接只记在这个标签页里，不进网址 */
  /* 下载 Eravon 的地方，旁边一个小问号：点开说明它是什么。说明浮在最上面，点别处、按 Esc 或滚动就收起 */
  /* 下载页在 galeed.xyz，各种语言各一页；本站支持的最低版本是 Eravon 0.1.7 正式版 */
  const GET = `https://galeed.xyz/${LANG === 'zh' ? '' : LANG + '/'}download`;
  function evAsk() {
    const Q = S.evq; let pop = null;
    const b = el('button', { type: 'button', class: 'evq', 'aria-label': Q.t, title: Q.t, 'aria-expanded': 'false', onclick: e => { e.preventDefault(); e.stopPropagation(); pop ? shut() : open(); } }, LANG === 'ar' ? '؟' : '?');
    const away = e => { if (e.type === 'keydown') { if (e.key !== 'Escape') return; e.stopPropagation(); } else if (pop.contains(e.target) || b.contains(e.target)) return; shut(); };
    function open() {
      pop = el('div', { class: 'evpop', role: 'note' }, el('b', {}, Q.t), Q.p.map(x => el('p', {}, x))); document.body.append(pop); b.setAttribute('aria-expanded', 'true');
      /* 上下让开整枚下载键，左右对着问号 */
      const r = b.getBoundingClientRect(), row = (b.closest('.evdl') || b).getBoundingClientRect(), w = pop.offsetWidth, h = pop.offsetHeight, under = row.bottom + 8 + h <= innerHeight - 10;
      pop.style.left = Math.max(12, Math.min(innerWidth - w - 12, r.left + r.width / 2 - w / 2)) + 'px'; pop.style.top = Math.max(12, under ? row.bottom + 8 : row.top - 8 - h) + 'px';
      for (const k of ['pointerdown', 'keydown', 'scroll', 'resize']) addEventListener(k, away, true);
    }
    function shut() { for (const k of ['pointerdown', 'keydown', 'scroll', 'resize']) removeEventListener(k, away, true); if (pop) pop.remove(); pop = null; b.setAttribute('aria-expanded', 'false'); }
    return b;
  }
  /* 写在网页里的：上手步骤的，跟在那一段说明的末尾，不夹在两枚键中间；页脚的跟在链接后面 */
  document.querySelectorAll(`a[href="${GET}"]`).forEach(a => {
    const acts = a.closest('.acts'), p = acts && acts.previousElementSibling;
    if (p && p.matches('p')) return p.append(' ', evAsk());
    const s = el('span', { class: 'evdl' }); a.replaceWith(s); s.append(a, evAsk());
  });
  /* 手机的浏览器里：页面顶上一条「放到桌面」，可以关，「我的」里还有一行。浏览器肯代劳的（安卓的 Chrome、Edge）一点就好；别的写出步骤。从桌面打开的不再提 */
  const home = (() => {
    const inHome = matchMedia('(display-mode: standalone)').matches || navigator.standalone === true || !!window.AMN || !!window.AkhuzanApp, inApp = /MicroMessenger|\bQQ\/|Weibo|FBA[NV]|Instagram|\bLine\//i.test(UA), H = S.hs; let ask = null; const rows = [], keys = [];
    const can = () => !inHome && (isMobile || !!ask), paint = () => { rows.forEach(r => { r.hidden = !can(); }); keys.forEach(k => { k.textContent = ask ? H.add : H.how; }); };
    const SHARE = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M12 14.500V3.500M8.300 7 12 3.300 15.700 7M8 10.500H6v10h12v-10h-2"/></svg>';
    /* 各家的步骤。iPhone：Safari 按版本分，别的浏览器的「分享」在地址栏右边；安卓：各家的菜单叫法不同；认不出来的给通用的一份 */
    function steps() {
      if (inApp) return [['wx', 'out', 'then'], []]; const v = +(/Version\/(\d+)/.exec(UA) || [])[1];
      if (isIOS) { const note = [H.note]; if (!/iPhone|iPod/.test(UA)) return [['share', 'more', 'add'], note]; if (/CriOS|FxiOS/.test(UA)) return [['addr', 'more', 'add'], [H.on.alt, ...note]]; if (/EdgiOS|OPT\/|OPiOS|DuckDuckGo|YaBrowser|GSA\//.test(UA) || !v) return [['share', 'more', 'add'], [H.on.alt, ...note]]; return [v >= 27 ? ['s27', 'more', 'app'] : v === 26 ? ['s26', 'more', 'app'] : ['s18', 'home', 'add'], note]; }
      if (/SamsungBrowser/.test(UA)) return [['bars', 'sam', 'put'], []]; if (/EdgA\//.test(UA)) return [['menu', 'edge', 'put'], []]; if (/Firefox\//.test(UA)) return [['menu', 'home', 'add'], []];
      if (/MiuiBrowser|HeyTapBrowser|VivoBrowser|HuaweiBrowser|HonorBrowser|UCBrowser|MQQBrowser|baidu|Quark|OPR\//i.test(UA) || !/Chrome\//.test(UA)) return [['menu', 'desk', 'put'], [H.on.web]]; return [['dots', 'inst', 'put'], []];
    }
    const gone = () => { const b = $('#homebar'); if (b) b.remove(); };
    addEventListener('beforeinstallprompt', e => { e.preventDefault(); ask = e; paint(); }); addEventListener('appinstalled', () => { ask = null; store.set('homeOff', 1); gone(); paint(); toast(H.done); });
    const open = async () => {
      if (ask) { const e = ask; ask = null; e.prompt(); await e.userChoice.catch(() => null); return paint(); }
      const [l, hint] = steps(), O = H.on, at = { s26: 1, s27: 1, s18: 1, addr: 1, share: 1 };
      const sh = sheetOf(H.k, el('div', { class: 'form' }, el('ol', { class: 'guide side' }, l.map((k, i) => el('li', { class: 'gstep' }, el('span', { class: 'num' }, String(i + 1)), el('div', {}, el('h3', {}, O[k][0], at[k] && isIOS ? el('span', { class: 'hsic', html: SHARE }) : null), O[k][1] ? el('p', {}, O[k][1]) : null)))), hint.map(t => el('p', { class: 'hint' }, t))), el('button', { type: 'button', class: 'btn primary copy', onclick: () => sh.close() }, H.ok));
    };
    const row = make => { const r = make(open); r.hidden = !can(); rows.push(r); return r; };
    if (isMobile && !inHome && !store.get('homeOff', 0) && !['paid', 'proven', 'signin', 'mailoff', 'desk', 'judge', 'join'].includes(PAGE)) {
      const key = el('button', { type: 'button', class: 'btn primary sm', id: 'hs-how', onclick: open }, H.how); keys.push(key);
      document.body.prepend(el('aside', { class: 'appbar', id: 'homebar', 'aria-label': H.t }, el('img', { src: ROOT + 'icon-192.png?v=3', alt: '', width: 36, height: 36 }), el('div', { class: 'm' }, el('b', {}, H.t), el('small', {}, H.s)), key,
        el('button', { type: 'button', class: 'iconbtn', 'aria-label': S.close, title: S.close, html: ICON.x, onclick: () => { store.set('homeOff', 1); gone(); } })));
    }
    return { row };
  })();
  /* 安卓手机的浏览器里：页脚一条应用下载。安装包与它的版本由服务器给；还没发布时没有这一条 */
  const appLatest = async () => {
    const at = $('.foot a[href*="//galeed.xyz/"]'); if (!isAndroid || window.AkhuzanApp || !at) return;
    /* 浏览器说得出安卓版本、又低于 11 的，装不上，不提 */
    const v = navigator.userAgentData && navigator.userAgentData.getHighEntropyValues ? await navigator.userAgentData.getHighEntropyValues(['platformVersion']).then(x => parseInt(x.platformVersion, 10), () => 0) : 0;
    if (v && v < 11) return;
    let r; try { const x = await fetch('/app/latest.json', { cache: 'no-cache' }); r = x.ok ? await x.json() : null; } catch (e) { return; }
    if (r) (at.closest('.evdl') || at).after(el('a', { href: r.url, 'data-app': r.name, onclick: () => toast(S.gapp.go, 7000) }, S.gapp.foot));
  };
  appLatest();
  function pasteBox(go, big, label) {
    const G = S.ag, inp = el('input', { class: big ? '' : 'inp', placeholder: G.pastePh, 'aria-label': G.pastePh, spellcheck: 'false', autocomplete: 'off', enterkeyhint: 'go' });
    const err = el('div', { class: 'err' }, G.eLink);
    inp.addEventListener('input', () => err.classList.remove('on'));
    return el('form', { class: 'paste', onsubmit: e => {
      e.preventDefault();
      const link = findLink(inp.value), p = link ? platformOfUrl(link) : null;
      if (!link) { err.classList.add('on'); return; }
      /* 起一条新请求时记下这条链接；往已有的请求里再加一条（给了 label）时由调用方自己记 */
      if (!label) draft.set('req', { link, platform: p ? p.id : 'other' });
      go(link, p ? p.id : 'other');
    } }, el('div', { class: 'pin' }, inp, el('button', { class: 'btn primary', type: 'submit' }, label || G.find)), err);
  }
  const pastedReq = () => draft.get('req');
  const itemOf = id => CAT._items.get(id);
  const sellerOf = it => CAT._sellers.get(typeof it === 'string' ? it : it.seller);
  /* 店铺 = 卖家钥在标记块里写了账号，且该账号也认了这把卖家钥（profiles.json 的 sellers）。只有一头的不算：名字用卖家钥地址的缩写，没有咨询 */
  function shopOf(s) {
    const q = s && s.account && PROF[s.account], bound = !!(q && (q.sellers || []).includes(s.address)), p = bound ? q : {};
    return { address: s ? (bound ? s.account : s.address) : '0x0', nickname: L(p, 'nickname') || (s ? short(s.address) : ''), city: L(p, 'city') || '', bio: L(p, 'bio') || '', avatar: p.avatar ? ROOT + p.avatar.replace(/^\//, '') : null, hasAccount: bound, returns: p.returns || null, lineage: p.lineage || [] };
  }
  const catOf = id => CAT.categories.find(c => c.id === id);
  const catName = id => { const c = catOf(id); return c ? c.label : id; };
  const subOf = (c, s) => { const k = catOf(c); return k && k.subs.find(x => x.id === s); };
  const subName = (c, s) => { const x = subOf(c, s); return x ? x.label : s; };
  const chainOf = id => CAT.chains.find(c => c.id === +id) || CAT.chains[0];
  const netName = id => { const c = chainOf(id); return EN ? c.name : c.nameZh || c.name; };
  /* 来源平台：表在目录数据里（与服务器同一张），按顺序匹配链接的主机名，都不中的归「其他平台」 */
  const platOf = id => (CAT.platforms || []).find(p => p.id === id) || null;
  const platName = id => { const p = platOf(id); return !p ? id : id === 'other' && PACK.base ? S.rp_other : p[DL]; };
  /* 收货地：中国境内是 CN，海外用 ISO 3166-1 两位码；名称取浏览器的地区名，港澳台用短名 */
  const CC_SHORT = { zh: { HK: '香港', MO: '澳门', TW: '台湾' }, en: { HK: 'Hong Kong', MO: 'Macao', TW: 'Taiwan' } };
  const SORT = EN ? LOC : 'zh-Hans-u-co-pinyin';
  let ccNames = null;
  const ccName = cc => {
    if (!cc || cc === 'CN') return S.ag.home;
    if (CC_SHORT[LANG] && CC_SHORT[LANG][cc]) return CC_SHORT[LANG][cc];
    try { ccNames = ccNames || new Intl.DisplayNames([LOC], { type: 'region' }); return ccNames.of(cc) || cc; } catch (e) { return cc; }
  };
  /* 发货地：国家或地区（ISO 3166-1，去掉受美国或欧盟全面制裁的古巴、伊朗与朝鲜），或国内省份（CN- 加 ISO 3166-2 码）。名称两种语言都算进搜索词 */
  const ALL_CC = 'AD AE AF AG AI AL AM AO AQ AR AS AT AU AW AX AZ BA BB BD BE BF BG BH BI BJ BL BM BN BO BQ BR BS BT BV BW BY BZ CA CC CD CF CG CH CI CK CL CM CN CO CR CV CW CX CY CZ DE DJ DK DM DO DZ EC EE EG EH ER ES ET FI FJ FK FM FO FR GA GB GD GE GF GG GH GI GL GM GN GP GQ GR GS GT GU GW GY HK HM HN HR HT HU ID IE IL IM IN IO IQ IS IT JE JM JO JP KE KG KH KI KM KN KR KW KY KZ LA LB LC LI LK LR LS LT LU LV LY MA MC MD ME MF MG MH MK ML MM MN MO MP MQ MR MS MT MU MV MW MX MY MZ NA NC NE NF NG NI NL NO NP NR NU NZ OM PA PE PF PG PH PK PL PM PN PR PS PT PW PY QA RE RO RS RU RW SA SB SC SD SE SG SH SI SJ SK SL SM SN SO SR SS ST SV SX SY SZ TC TD TF TG TH TJ TK TL TM TN TO TR TT TV TW TZ UA UG UM US UY UZ VA VC VE VG VI VN VU WF WS YE YT ZA ZM ZW'.split(' ');
  const PROV = { BJ: ['北京', 'Beijing'], TJ: ['天津', 'Tianjin'], HE: ['河北', 'Hebei'], SX: ['山西', 'Shanxi'], NM: ['内蒙古', 'Inner Mongolia'], LN: ['辽宁', 'Liaoning'], JL: ['吉林', 'Jilin'], HL: ['黑龙江', 'Heilongjiang'], SH: ['上海', 'Shanghai'], JS: ['江苏', 'Jiangsu'], ZJ: ['浙江', 'Zhejiang'], AH: ['安徽', 'Anhui'], FJ: ['福建', 'Fujian'], JX: ['江西', 'Jiangxi'], SD: ['山东', 'Shandong'], HA: ['河南', 'Henan'], HB: ['湖北', 'Hubei'], HN: ['湖南', 'Hunan'], GD: ['广东', 'Guangdong'], GX: ['广西', 'Guangxi'], HI: ['海南', 'Hainan'], CQ: ['重庆', 'Chongqing'], SC: ['四川', 'Sichuan'], GZ: ['贵州', 'Guizhou'], YN: ['云南', 'Yunnan'], XZ: ['西藏', 'Tibet'], SN: ['陕西', 'Shaanxi'], GS: ['甘肃', 'Gansu'], QH: ['青海', 'Qinghai'], NX: ['宁夏', 'Ningxia'], XJ: ['新疆', 'Xinjiang'] };
  let ccBoth = null;
  const regionName = (cc, lang) => {
    if (lang === LANG && !['zh', 'en'].includes(lang)) return cc === 'CN' ? new Intl.DisplayNames([LOC], { type: 'region' }).of('CN') : ccName(cc);
    if (CC_SHORT[lang][cc]) return CC_SHORT[lang][cc];
    try { ccBoth = ccBoth || { zh: new Intl.DisplayNames(['zh-Hans'], { type: 'region' }), en: new Intl.DisplayNames(['en'], { type: 'region' }) }; return ccBoth[lang].of(cc) || cc; } catch (e) { return cc; }
  };
  const placeName = code => {
    if (!code) return '';
    if (code === 'CN' && !EN) return '中国境内';
    if (code.startsWith('CN-')) { const p = PROV[code.slice(3)]; return p ? p[EN ? 1 : 0] : code; }
    return regionName(code, LANG);
  };
  const places = () => {
    const by = (a, b) => a.t.localeCompare(b.t, SORT);
    return {
      provinces: Object.entries(PROV).map(([c, n]) => ({ v: 'CN-' + c, t: n[EN ? 1 : 0], k: (n[0] + ' ' + n[1] + ' cn-' + c).toLowerCase() })).sort(by),
      countries: ALL_CC.map(c => ({ v: c, t: regionName(c, LANG), k: [regionName(c, LANG), regionName(c, 'zh'), regionName(c, 'en'), c].join(' ').toLowerCase() })).sort(by),
    };
  };
  const countries = () => [...window.AM.pl.known].sort((a, b) => ccName(a).localeCompare(ccName(b), SORT));
  /* 一位代购寄往哪里：一行字 */
  const shipText = ag => { const to = (ag.ship && ag.ship.to) || []; return to.length ? window.AM.pl.coverText(to, 3) : S.ag.home; };

  /* 粘贴进来的常是一段分享文字：取其中第一个 http(s) 链接，写成只含 ASCII 的形式 */
  const findLink = text => { const m = String(text || '').match(/https?:\/\/[^\s"'<>，。、）)】」]+/i); if (!m) return null; try { const u = new URL(m[0]); return /^https?:$/.test(u.protocol) && u.hostname.includes('.') ? u.href : null; } catch (e) { return null; } };
  const platformOfUrl = url => { let h; try { h = new URL(url).hostname.toLowerCase(); } catch (e) { return null; } const ps = CAT.platforms || []; return ps.find(p => p.hosts.some(x => h === x || h.endsWith('.' + x))) || ps[ps.length - 1] || null; };
  const hostOf = url => { try { return new URL(url).hostname.replace(/^www\./, ''); } catch (e) { return ''; } };
  /* 卡片与商品页上的来源标记：自有的不标 */
  const asrBadge = it => it.assurance && it.assurance !== 'own' ? el('span', { class: 'asr asr-' + it.assurance, title: S.src.asrHint[it.assurance] }, S.src.asr[it.assurance], it.source ? el('small', {}, platName(it.source.platform)) : null) : null;
  const netShort = id => { const c = chainOf(id); return EN ? c.short || c.name : c.shortZh || c.short || c.name; };
  const prefChain = () => store.get('chain', 8453);
  const scan = (kind, v, cid) => `${chainOf(cid == null ? prefChain() : cid).explorer}/${kind}/${v}`;
  const netSeg = (ids, cur, onpick) => el('div', { class: 'seg sm net', role: 'radiogroup', 'aria-label': S.network }, ids.map(id => el('button', { type: 'button', role: 'radio', 'aria-checked': id === cur, class: id === cur ? 'on' : '', onclick: () => onpick(id) }, el('i', { class: 'dot n-' + chainOf(id).key }), netShort(id))));
  /* 各链的实时读数（规范 §5.11）：服务器每几秒读一次链，页面每 5 秒取一次，每张卡各自跟着更新。
     读数超过 90 秒没换新，按读不到算。上一次取到的读数存在本机：页面一打开先显示它，第一份新读数到了即换上 */
  const LIVE = { by: {}, skew: 0, got: false, subs: new Set(), on: false };
  const liveTell = () => { for (const f of [...LIVE.subs]) { if (f.el.isConnected) { f.seen = true; f(); } else if (f.seen) LIVE.subs.delete(f); } };
  function liveStart() {
    if (LIVE.on) return; LIVE.on = true;
    const kept = store.get('live', null);
    if (kept && Array.isArray(kept.chains)) for (const c of kept.chains) if (c && c.chain && c.steps) LIVE.by[c.chain] = c;
    const take = d => {
      LIVE.by = {}; for (const c of d.chains || []) LIVE.by[c.chain] = c; LIVE.skew = (Date.parse(d.now) || Date.now()) - Date.now(); LIVE.got = true;
      if ((d.chains || []).length) store.set('live', { chains: d.chains });
      liveTell();
    };
    /* 第一次不等那 5 秒；答不上来也算问过了，卡上从「读取中」换成「暂时读不到」 */
    fetch(ROOT + 'api/chains/live', { cache: 'no-store' }).then(r => r.ok ? r.json() : { chains: [] }).then(take, () => take({ chains: [] }));
    watch(() => '/chains/live', take, 5000);
    setInterval(liveTell, 5000);
  }
  /* 卡片做好时常常还没放进页面，那时到的读数要等它进了页面再画一次，免得空等下一轮 */
  const liveSub = (node, fn) => {
    liveStart(); fn.el = node; LIVE.subs.add(fn); fn();
    let n = 0; const kick = () => { if (node.isConnected) fn(); else if (++n < 300) requestAnimationFrame(kick); };
    requestAnimationFrame(kick);
  };
  const liveAge = r => Math.max(0, Math.round((Date.now() + LIVE.skew - Date.parse(r.at)) / 1000));
  /* 第一份新读数到来之前，本机存着的上一次读数照用，不论多旧 */
  const liveOf = id => { const r = LIVE.by[id]; return r && (!LIVE.got || liveAge(r) <= 90) ? r : null; };
  /* 一步的费用：有价源写美元到小数点后六位，没有的写 ETH */
  const tiny = v => Number(v) > 0 || !v ? '$' + v : '< $0.000001';
  const feeText = st => { if (!st) return '—'; if (st.usd != null) return tiny(st.usd); const w = BigInt(st.wei), E = 10n ** 18n; return `${w / E}.${String(w % E).padStart(18, '0').slice(0, 9)} ETH`; };
  const blockText = ms => ms % 1000 ? (ms / 1000).toFixed(1) : String(ms / 1000);
  /* 每条链一张小卡：这一方要付的几步各多少美元，以及一笔交易最快多久确认（一个块的间隔）。
     买家单选（o.cur、o.onpick），卖家多选（o.multi、o.checked；卡里是一个 checkbox，值是链号） */
  function chainCards(ids, o) {
    const V = S.lv, keys = o.role === 'seller' ? ['post', 'open', 'claim'] : ['pay', 'confirm'];
    const wrap = el('div', { class: 'ccards' + (o.multi ? ' multi' : ''), role: o.multi ? 'group' : 'radiogroup', 'aria-label': S.network });
    const cards = ids.map(id => {
      const fees = keys.map(k => ({ k, v: el('b', {}, '') }));
      const meta = el('span', { class: 'cmeta' }), none = el('span', { class: 'cnone' }, V.loading);
      const rows = el('span', { class: 'cfees', hidden: true }, fees.map(f => el('span', { class: 'cfee', 'data-step': f.k }, el('span', {}, V[f.k]), f.v)), meta);
      const head = el('span', { class: 'cnet' }, el('i', { class: 'dot n-' + chainOf(id).key }), el('b', {}, netName(id)));
      /* plain：只给人看的读数（费用页），不是可选项 */
      const card = o.plain ? el('div', { class: 'ccard plain', 'data-chain': id }, head, rows, none) : o.multi
        ? el('label', { class: 'ccard', 'data-chain': id }, el('input', { type: 'checkbox', value: id, checked: (o.checked || []).includes(id), onchange: () => o.onchange && o.onchange() }), head, rows, none)
        : el('button', { type: 'button', class: 'ccard' + (id === o.cur ? ' on' : ''), role: 'radio', 'aria-checked': id === o.cur, 'data-chain': id,
          onclick: () => { for (const c of cards) { const on = c.id === id; c.card.classList.toggle('on', on); c.card.setAttribute('aria-checked', on); } if (o.onpick) o.onpick(id); } }, head, rows, none);
      return { id, card, fees, meta, none, rows };
    });
    wrap.append(...cards.map(c => c.card));
    /* 只换文字，不重建节点：正在点的卡不会被换掉 */
    liveSub(wrap, () => { for (const c of cards) {
      const r = liveOf(c.id);
      c.rows.hidden = !r; c.none.hidden = !!r;
      if (!r) { c.none.textContent = LIVE.got ? V.none : V.loading; continue; }
      for (const f of c.fees) f.v.textContent = feeText(r.steps[f.k]);
      c.meta.textContent = V.quick(blockText(r.blockMs));
    } });
    return wrap;
  }
  const img = (im, w) => ROOT + 'img/' + im.sha256 + (w ? `-${w}.webp` : '.jpg');
  const imgSha = (sha, w) => ROOT + 'img/' + sha + (w ? `-${w}.webp` : '.jpg');
  /* 「最久等多久」：往上取整，不少说 */
  const durUp = sec => { const u = sec > 2 * 86400 ? 86400 : sec > 2 * 3600 ? 3600 : 60; return dur(Math.ceil(sec / u) * u); };
  const staged = it => it.phases.length > 1;
  const fundAvail = (chain, fund) => { const f = STATE.funds && STATE.funds[chain] && STATE.funds[chain][fund]; return f ? Number(f.available) / 1e6 : null; };
  /* 开一个案，卖家的押金要盖住待命费与诉讼费(行会的报价，随 state.json 给出)：amount 是最小单位的十进制串，交回同单位的 BigInt；没有报价时交回 null */
  function depositNeed(amount) {
    const d = STATE.deposit, fee = litigationFee(amount); return fee == null ? null : BigInt(amount) * BigInt(d.premiumBps || 0) / 10000n + fee;
  }
  /* 诉讼费：卖家开案时押一份，买家申请退款时押同样的一份 */
  function litigationFee(amount) {
    const d = STATE.deposit; if (!d) return null;
    try {
      const a = BigInt(amount), big = v => BigInt(v || 0);
      let fee = big(d.feeFixed) + a * BigInt(d.feeBps || 0) / 10000n;
      if (big(d.feeMin) > 0n && fee < big(d.feeMin)) fee = big(d.feeMin);
      if (big(d.feeMax) > 0n && fee > big(d.feeMax)) fee = big(d.feeMax);
      return fee;
    } catch (e) { return null; }
  }
  /* 某条链上这件商品的押金够不够开一个案：true、false；读数或报价缺着时 null */
  function depositOk(it, chain, at) {
    const l = at || (it.phases[0].listings || []).find(x => x.chain === +chain);
    return l ? depositFor(chain, l.amount || it.phases[0].amount, l.fund) : null;
  }
  function depositFor(chain, amount, fund) {
    const need = depositNeed(amount), f = STATE.funds && STATE.funds[chain] && STATE.funds[chain][fund];
    if (need == null || !f) return null;
    try { return BigInt(f.available) >= need; } catch (e) { return null; }
  }
  /* 押金读数再取一次：刚上架的商品要等服务器读到它的金库，补足了押金也由此看到 */
  async function freshState() { try { const r = await fetch(ROOT + 'data/state.json', { cache: 'no-store' }); if (r.ok) STATE = await r.json(); } catch (e) { } }
  /* 可付款的各条链里，有一条够就算够；都读到了且都不够才算不够 */
  function depositAny(it) {
    const r = it.chains.map(c => depositOk(it, c));
    return r.includes(true) ? true : r.length && r.every(x => x === false) ? false : null;
  }
  const BRAND = PACK.brand || (EN ? 'Akhuzan Market' : '圣山市场');

  /* ---------- 接口与会话 ---------- */
  const session = { get token() { return store.get('session', null); }, account: null };
  class ApiError extends Error { constructor(code, status, message) { super(message || code); this.code = code; this.status = status; } }
  async function api(method, path, body, raw) {
    /* 公开数据的查询不带登录令牌：服务器无从把查的地址与账号连起来 */
    /* 凭密码取助记词的那一问也不带：密码不对答的也是 E_AUTH，带着令牌会被当成登录过期，把人登出去 */
    const open_ = path === '/auth/vault/open' || method === 'GET' && /^\/(orders\?|seller\/|config$|health$|accounts\/)/.test(path);
    const h = {}; const t = open_ ? null : session.token; if (t) h.Authorization = 'Bearer ' + t;
    let payload;
    if (raw) { payload = body; h['Content-Type'] = raw; } else if (body !== undefined) { payload = JSON.stringify(body); h['Content-Type'] = 'application/json'; }
    let r;
    try { r = await fetch(ROOT + 'api' + path, { method, headers: h, body: payload, cache: 'no-store' }); }
    catch (e) { throw new ApiError('E_NET', 0); }
    let j = null; try { j = await r.json(); } catch (e) { }
    if (!r.ok) {
      const code = (j && j.error && j.error.code) || 'E_SERVER';
      if (code === 'E_AUTH' && t) { store.del('session'); session.account = null; paintAccount(); }
      throw new ApiError(code, r.status, j && j.error && j.error.message);
    }
    return j;
  }
  const say = e => toast(e && e.code === 'E_RATE' ? S.rate : e && e.code === 'E_AUTH' ? S.needLogin : S.netErr);
  /* ---------- 账号的记录：看过、收藏、关注、时区。登录后以服务器上那份为准（各设备一致），本机留一份副本供页面直接读；
     没登录时只存在本机，登录时并入账号。账号选了「自定义排序（本机）」时，看过的东西只留在本机，服务器不存 ---------- */
  let REC = null, recP;
  const rankLocal = () => session.token ? !!(REC && REC.local) : !!store.get('rankLocal', false);
  function applyRecords(r) {
    REC = r; store.set('recOwner', r.account);
    store.set('fav', r.fav); store.set('follow', r.follow); store.set('agents', r.agents || []);
    if (!r.local) { store.set('seen', r.seen); store.del('hist'); }
    if (r.tz !== store.get('tz', '')) store.set('tz', r.tz);
    if (r.place && r.place !== store.get('region', '')) { store.set('region', r.place); window.AM.pl.paintHead(); }
    r.rules ? store.set('rules', r.rules) : store.del('rules');
    r.private ? store.set('private', true) : store.del('private');
    if (r.referredBy) store.set('ref', r.referredBy);
    return r;
  }
  const REF = /^(0x[0-9a-f]{40}|[0-9a-f]{8})$/, invited = () => { const r = store.get('ref', ''); return REF.test(r) ? { invite: r } : {}; };
  const deviceRecords = local => ({ fav: store.get('fav', []).slice(0, 500), follow: store.get('follow', []).slice(0, 200), agents: store.get('agents', []).slice(0, 200), seen: local ? [] : store.get('seen', []).slice(0, 60), tz: store.get('tz', ''), place: store.get('region', ''), rules: store.get('rules', null) ? rulesOf() : null,
    hist: local ? [] : store.get('hist', []).slice(-200).map(e => ({ c: String(e.c || ''), b: String(e.b || ''), s: String(e.s || ''), t: Number(e.t) || 0, w: e.w === 3 ? 3 : 1 })) });
  function syncRecords(force) {
    if (!session.token) { REC = null; recP = null; return Promise.resolve(null); }
    if (!recP || force) recP = (async () => {
      let r; try { r = await api('GET', '/me/records'); } catch (e) { return null; }
      const owner = store.get('recOwner', '');
      if (owner !== r.account) {
        if (!owner) {
          /* 这台设备在登录前攒下的记录：并入账号 */
          const mine = deviceRecords(r.local);
          if (mine.fav.length || mine.follow.length || mine.agents.length || mine.seen.length || mine.hist.length || mine.tz || mine.place || mine.rules) { try { r = await api('POST', '/me/records/merge', mine); } catch (e) { } }
        } else { store.del('hist'); store.del('seen'); } /* 上一个账号留在本机的 */
      }
      /* 本机记着推广人而账号还没有：记到账号上（只记第一个） */
      const ref = store.get('ref', '');
      if (!r.referredBy && REF.test(ref)) { try { r = await api('PUT', '/me/records', { referredBy: ref }); } catch (e) { } }
      /* 登录前在这台设备上选过所在地而账号还没有：记到账号上 */
      const at = store.get('region', '');
      if (!r.place && at) { try { r = await api('PUT', '/me/records', { place: at }); } catch (e) { } }
      return applyRecords(r);
    })();
    return recP;
  }
  /* 退出登录：账号的清单不留在这台设备上；只在本机的浏览记录（自定义排序时）留着，等同一个账号回来 */
  function dropRecords() {
    draft.del('req'); draft.del('quote'); draft.del('want'); kept.del('tokens');
    const local = !!(REC && REC.local);
    store.del('fav'); store.del('follow'); store.del('agents'); store.del('rules'); store.del('region'); store.del('place'); store.del('private');
    if (!local) { store.del('seen'); store.del('hist'); store.del('recOwner'); }
    REC = null; recP = null;
  }
  /* 换排序方式。local 为真：自定义排序（本机），服务器删掉已存的浏览记录；为假：服务器推荐，本机攒下的并回账号 */
  async function setRankLocal(local) {
    if (!session.token) { local ? store.set('rankLocal', true) : store.del('rankLocal'); return; }
    let r = await api('PUT', '/me/records', { local });
    if (!local) { const mine = deviceRecords(false); if (mine.hist.length || mine.seen.length) r = await api('POST', '/me/records/merge', { hist: mine.hist, seen: mine.seen }); }
    applyRecords(r);
  }
  async function clearHistory() {
    if (session.token && !rankLocal()) applyRecords(await api('DELETE', '/me/records/hist'));
    store.set('hist', []); store.set('seen', []);
  }
  /* 所在地：代购与商品先按它筛。登录后存在账号上，只有本人读得到；空的是没选 */
  function setRegion(v) { v ? store.set('region', v) : store.del('region'); store.del('place'); const q = draft.get('req'); if (q && q.country) { delete q.country; draft.set('req', q); } /* 没发出的请求也跟着换成新选的国家 */ return session.token ? api('PUT', '/me/records', { place: v }).then(applyRecords, () => toast(S.netErr)) : Promise.resolve(); }
  /* 默认勾选隐私选项：存在账号上，换设备也在 */
  const setPrivate = async on => applyRecords(await api('PUT', '/me/records', { private: on }));
  function setTz(v) { store.set('tz', v); if (session.token) api('PUT', '/me/records', { tz: v }).then(applyRecords, () => toast(S.netErr)); }
  /* 关注或取消关注一家店铺；交回现在是否关注 */
  function toggleFollow(address, after) {
    let f = store.get('follow', []); const on = !f.includes(address);
    f = on ? [address].concat(f) : f.filter(x => x !== address); store.set('follow', f);
    toast(on ? S.followOn : S.followOff);
    if (session.token) api(on ? 'PUT' : 'DELETE', '/me/follow/' + address).then(r => { store.set('follow', r.follow); if (REC) REC.follow = r.follow; },
      () => { store.set('follow', on ? f.filter(x => x !== address) : [address].concat(f)); toast(S.netErr); if (after) after(); });
    return on;
  }

  /* ---------- 我的规则 akhuzan.rules/1（spec/rules.md）：不想看到什么（筛），对卖家与代购的标准（标）。
     是设置，不是代码：跟着账号同步，可导出、分享、被别人原样采用。页面在这里套用 ---------- */
  const RULES_FORMAT = 'akhuzan.rules/1', ASSURANCES = ['verifiable', 'recorded', 'sourced', 'own'];
  /* 把任意来的东西（导入的文件、分享链接、本机存的）收成一份合规的规则，不合规的条目丢掉；根本不是规则就交回 null。
     收出来的一定过得了服务器的检查（src/rules.rs） */
  function cleanRules(x) {
    if (!x || typeof x !== 'object' || x.format !== RULES_FORMAT) return null;
    const arr = v => Array.isArray(v) ? v : [], uniq = a => [...new Set(a)];
    const amt = v => { v = Number(v); return Number.isFinite(v) && v > 0 ? Math.min(v, 1e9) : 0; };
    const cnt = (v, max) => { v = Math.floor(Number(v)); return Number.isFinite(v) && v > 0 ? Math.min(v, max) : 0; };
    const addrs = v => uniq(arr(v).map(a => String(a).toLowerCase()).filter(a => /^0x[0-9a-f]{40}$/.test(a))).slice(0, 200);
    const fail = v => v === 'hide' ? 'hide' : 'mark';
    const i = x.items || {}, s = x.standard || {}, a = x.agents || {}, dm = Math.floor(Number(a.disputesMax));
    return { format: RULES_FORMAT, name: [...String(x.name || '').replace(/[\u0000-\u001f\u007f-\u009f]/g, '').trim()].slice(0, 40).join('').trim(),
      items: { hideSellers: addrs(i.hideSellers), hideCategories: uniq(arr(i.hideCategories).map(String).filter(c => /^[a-z0-9_-]{1,32}(\/[a-z0-9_-]{1,32})?$/.test(c))).slice(0, 100),
        chains: uniq(arr(i.chains).map(Number).filter(n => Number.isInteger(n) && n > 0)).sort((p, q) => p - q).slice(0, 20),
        delivery: ['physical', 'digital'].includes(i.delivery) ? i.delivery : '', priceMax: amt(i.priceMax), assurance: uniq(arr(i.assurance).filter(k => ASSURANCES.includes(k))) },
      standard: { depositMin: amt(s.depositMin), completedMin: cnt(s.completedMin, 1e6), noDisputes: !!s.noDisputes, sinceDays: cnt(s.sinceDays, 36500), bound: !!s.bound, onFail: fail(s.onFail) },
      agents: { hide: addrs(a.hide), depositMin: amt(a.depositMin), completedMin: cnt(a.completedMin, 1e6), disputesMax: a.disputesMax != null && Number.isFinite(dm) && dm >= 0 ? Math.min(dm, 1e6) : -1, sinceDays: cnt(a.sinceDays, 36500), onFail: fail(a.onFail) } };
  }
  const RULES0 = cleanRules({ format: RULES_FORMAT });
  let rulesMemo = [undefined, RULES0];
  function rulesOf() {
    let raw = null; try { raw = localStorage.getItem('am.rules'); } catch (e) { }
    if (raw !== rulesMemo[0]) { let v = null; try { v = cleanRules(JSON.parse(raw)); } catch (e) { } rulesMemo = [raw, v || RULES0]; }
    return rulesMemo[1];
  }
  /* 设了条件没有（名字不算） */
  const rulesOn = r => JSON.stringify(Object.assign({}, r || rulesOf(), { name: '' })) !== JSON.stringify(RULES0);
  /* 暂停只管这个标签页：为了看一眼被筛掉的 */
  const rulesPaused = () => { try { return sessionStorage.getItem('am.rulesOff') === '1'; } catch (e) { return false; } };
  const pauseRules = on => { try { on ? sessionStorage.setItem('am.rulesOff', '1') : sessionStorage.removeItem('am.rulesOff'); } catch (e) { } };
  const activeRules = () => rulesPaused() ? RULES0 : rulesOf();
  /* 换成这一套（null 或没有任何内容即恢复默认）。登录时记到账号上；没记成就说明 */
  function setRules(r) {
    const c = r && cleanRules(r), keep = !!c && (rulesOn(c) || !!c.name);
    keep ? store.set('rules', c) : store.del('rules');
    if (REC) REC.rules = keep ? c : null;
    if (!session.token) return Promise.resolve(true);
    return (keep ? api('PUT', '/me/rules', c) : api('DELETE', '/me/rules')).then(() => true, e => { toast(e.code === 'E_RATE' ? S.rate : S.netErr); return false; });
  }
  const depositOf = funds => { const v = Object.entries(funds || {}).map(([c, f]) => fundAvail(c, f)).filter(x => x != null); return v.length ? Math.max(...v) : 0; };
  const daysSince = iso => { const t = Date.parse(iso); return t ? (Date.now() - t) / 864e5 : 0; };
  /* 筛：这件商品该不该藏起来 */
  function itemHidden(it, r) {
    const i = r.items, s = sellerOf(it), acct = s && shopOf(s).hasAccount ? s.account : null;
    return i.hideSellers.includes(it.seller) || (!!acct && i.hideSellers.includes(acct))
      || i.hideCategories.includes(it.category) || i.hideCategories.includes(it.category + '/' + it.sub)
      || (i.chains.length > 0 && !(it.chains || []).some(c => i.chains.includes(Number(c))))
      || (!!i.delivery && it.delivery !== i.delivery)
      || (i.priceMax > 0 && Number(it.price) > i.priceMax)
      || (i.assurance.length > 0 && !i.assurance.includes(it.assurance));
  }
  const stdSet = s => s.depositMin > 0 || s.completedMin > 0 || s.noDisputes || s.sinceDays > 0 || s.bound;
  /* 标：这位卖家够不够我的标准。没设标准交回 null；够交回空表；不够交回各条原因 */
  function sellerShort(address, r) {
    r = r || activeRules(); const st = r.standard; if (!stdSet(st)) return null;
    const s = sellerOf(address), why = [], W = S.ru.why;
    if (st.depositMin > 0 && depositOf(s && s.funds) < st.depositMin) why.push(W.deposit(num(st.depositMin)));
    if (st.completedMin > 0 && ((s && s.completed) || 0) < st.completedMin) why.push(W.completed(st.completedMin));
    if (st.noDisputes && s && s.disputes && s.disputes.length) why.push(W.disputes);
    if (st.sinceDays > 0 && daysSince(s && s.since) < st.sinceDays) why.push(W.since(st.sinceDays));
    if (st.bound && !(s && shopOf(s).hasAccount)) why.push(W.bound);
    return why;
  }
  const agStdSet = a => a.depositMin > 0 || a.completedMin > 0 || a.disputesMax >= 0 || a.sinceDays > 0;
  function agentShort(ag, r) {
    r = r || activeRules(); const a = r.agents; if (!agStdSet(a)) return null;
    const why = [], W = S.ru.why;
    if (a.depositMin > 0 && depositOf(ag.funds) < a.depositMin) why.push(W.deposit(num(a.depositMin)));
    if (a.completedMin > 0 && (ag.completed || 0) < a.completedMin) why.push(W.completed(a.completedMin));
    if (a.disputesMax >= 0 && (ag.disputes || 0) > a.disputesMax) why.push(W.disputesMax(a.disputesMax));
    if (a.sinceDays > 0 && daysSince(ag.since) < a.sinceDays) why.push(W.agSince(a.sinceDays));
    return why;
  }
  /* 一批商品过一遍规则：留下的，和藏起来几件 */
  function screen(items) {
    const r = activeRules(); if (!rulesOn(r)) return { keep: items, hidden: 0 };
    const strict = r.standard.onFail === 'hide' && stdSet(r.standard);
    const keep = items.filter(it => !itemHidden(it, r) && !(strict && sellerShort(it.seller, r).length));
    return { keep, hidden: items.length - keep.length };
  }
  function screenAgents(list) {
    const r = activeRules(); if (!rulesOn(r)) return { keep: list, hidden: 0 };
    const strict = r.agents.onFail === 'hide' && agStdSet(r.agents);
    const keep = list.filter(ag => !r.agents.hide.includes(ag.account) && !(strict && agentShort(ag, r).length));
    return { keep, hidden: list.length - keep.length };
  }
  /* 有东西被规则藏起来（或规则暂停着）时的那一行：说清藏了几件，可以看一眼全部，可以去改规则 */
  function rulesNote(hidden, agents) {
    const paused = rulesPaused() && rulesOn(rulesOf());
    if (!hidden && !paused) return null;
    return el('div', { class: 'rnote' }, el('span', {}, paused ? S.ru.paused : agents ? S.ru.hiddenAg(hidden) : S.ru.hidden(hidden)),
      el('button', { type: 'button', class: 'linkbtn', onclick: () => { pauseRules(!paused); location.reload(); } }, paused ? S.ru.resume : S.ru.showAll),
      el('a', { class: 'linkbtn', href: 'me.html#rules' }, S.ru.manage));
  }
  /* 标的那个小记号：符合，或没达到（写第一条原因，其余在悬停提示里） */
  const verdictTag = why => why == null ? null : why.length ? el('span', { class: 'myv no', title: why.join(S.sep) }, S.ru.short(why[0])) : el('span', { class: 'myv ok' }, icon('check', 12), S.ru.pass);
  /* 屏蔽或取消屏蔽一家店铺（地址是卖家钥，店铺绑定了账号时连账号一起认）、一位代购 */
  function toggleBlock(kind, address) {
    const r = JSON.parse(JSON.stringify(rulesOf())), list = kind === 'agent' ? r.agents.hide : r.items.hideSellers, on = !list.includes(address);
    if (on) list.unshift(address); else list.splice(list.indexOf(address), 1);
    setRules(r); toast(on ? S.ru.blocked : S.ru.unblocked);
    return on;
  }
  /* 规则写进分享链接的 # 之后（不经过服务器），再读回来 */
  const rulesToLink = r => btoa(String.fromCharCode(...new TextEncoder().encode(JSON.stringify(r)))).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
  function rulesFromLink(s) {
    try { const b = atob(s.replace(/-/g, '+').replace(/_/g, '/')); return cleanRules(JSON.parse(new TextDecoder().decode(Uint8Array.from(b, ch => ch.charCodeAt(0))))); } catch (e) { return null; }
  }
  /* 一套规则说成几句话：导入前给人看的就是这个 */
  function rulesSummary(r) {
    const M = S.ru.sum, i = r.items, s = r.standard, a = r.agents, out = [];
    if (i.hideSellers.length) out.push(M.sellers(i.hideSellers.length));
    if (i.hideCategories.length) out.push(M.cats(i.hideCategories.length) + S.ru.colon + i.hideCategories.map(c => { const [k, b] = c.split('/'); return b ? `${catName(k)} › ${subName(k, b)}` : catName(k); }).join(S.sep));
    if (i.chains.length) out.push(M.chains(i.chains.map(netShort).join(S.sep)));
    if (i.delivery) out.push(M.delivery(i.delivery === 'digital' ? S.digital : S.physical));
    if (i.priceMax) out.push(M.priceMax(num(i.priceMax)));
    if (i.assurance.length) out.push(M.assurance(i.assurance.map(k => S.src.asr[k]).join(S.sep)));
    const st = [s.depositMin ? M.deposit(num(s.depositMin)) : null, s.completedMin ? M.completed(s.completedMin) : null, s.noDisputes ? S.ru.noDisputes : null, s.sinceDays ? M.since(s.sinceDays) : null, s.bound ? S.ru.bound : null].filter(Boolean);
    if (st.length) out.push(M.std(st.concat(s.onFail === 'hide' ? [M.stdHide] : []).join(S.sep)));
    if (a.hide.length) out.push(M.agHide(a.hide.length));
    const at = [a.depositMin ? M.deposit(num(a.depositMin)) : null, a.completedMin ? M.completed(a.completedMin) : null, a.disputesMax >= 0 ? M.disputesMax(a.disputesMax) : null, a.sinceDays ? M.since(a.sinceDays) : null].filter(Boolean);
    if (at.length) out.push(M.ag(at.concat(a.onFail === 'hide' ? [M.stdHide] : []).join(S.sep)));
    return out;
  }

  /* ---------- 同一浏览器里两个标签页之间的交接：Eravon 办完事总是新开一个标签，那一页把结果交给还在等的原页，然后自己关掉。
     只说「好了」与要去的本站网址，签名与回执不从这里走 ---------- */
  const CH = 'BroadcastChannel' in window ? new BroadcastChannel('am.tabs') : null, PID = Math.random().toString(36).slice(2), waits = new Map();
  if (CH) CH.addEventListener('message', ({ data: d }) => {
    const w = d && waits.get(d.key); if (!w) return;
    if (d.ask && !w.alive()) waits.delete(d.key);
    else if (d.ask) CH.postMessage({ here: true, key: d.key, page: PID, at: w.at });
    else if (d.go && d.page === PID) { waits.delete(d.key); w.take(d.data); }
  });
  /* alive：这一页是否还在那一步上，或已经由它接着走了 */
  const waitFor = (key, take, alive = () => true) => { waits.set(key, { at: Date.now(), take, alive }); return () => waits.delete(key); };
  /* 有原页在等就交给最后等的那一页，交回真；没有即假 */
  const handTo = (key, data) => new Promise(done => {
    if (!CH) return done(false);
    const l = [], on = ({ data: d }) => { if (d && d.here && d.key === key) l.push(d); };
    CH.addEventListener('message', on); CH.postMessage({ ask: true, key });
    setTimeout(() => { CH.removeEventListener('message', on); const p = l.sort((a, z) => z.at - a.at)[0]; if (p) CH.postMessage({ go: true, key, page: p.page, data }); done(!!p); }, 400);
  });
  /* 系统新开、没有别的历史的标签，脚本关得掉；关不掉的留着，写明可以关 */
  const closeTab = stay => { window.close(); setTimeout(stay, 500); };
  /* 点了付款链接、或把它复制走，就记下在付的是哪一种（链接自己的 onpay），并开始等：回跳页带来结果，这一页就地转到付款结果 */
  const payStart = a => {
    if (a.onpay && !(CAT && CAT.sample)) a.onpay();
    const k = /[?&]back=([\w-]+)/.exec(a.getAttribute('href') || ''); let m = null; if (k) try { m = /paid\.html\?id=([^&]+)/.exec(atob(k[1].replace(/-/g, '+').replace(/_/g, '/'))); } catch (x) { }
    if (m) waitFor('pay:' + decodeURIComponent(m[1]), url => { location.href = url; });
  };
  document.addEventListener('click', e => { const a = e.target.closest && e.target.closest('a[href^="eravon://"]'); if (a) payStart(a); }, true);
  let meP;
  function me(force) {
    if (!session.token) { session.account = null; return Promise.resolve(null); }
    if (!meP || force) meP = api('GET', '/me').then(a => (session.account = a), () => (session.account = null));
    return meP;
  }
  /* 守着一个公开接口：页面看得见时每隔 ms 问一次，带上次答复的标签；没变化时服务器只答 304，不带正文。
     path 是函数，交回此刻要问的路径(没有可问的交回 null)；路径变了就从头问。auth：要登录的接口，带上令牌。 */
  function watch(path, onData, ms, auth) {
    let tag = null, last = null, busy = false, off = false;
    async function tick(force) {
      if (off || busy || (document.hidden && force !== true)) return;
      const p = path(); if (!p) return;
      if (p !== last) { tag = null; last = p; }
      busy = true;
      try {
        const h = tag ? { 'If-None-Match': tag } : {}; if (auth && session.token) h.Authorization = 'Bearer ' + session.token;
        const r = await fetch(ROOT + 'api' + p, { headers: h, cache: 'no-store' });
        if (r.status === 200) { const j = await r.json(); if (!off && path() === p) { tag = r.headers.get('ETag'); onData(j); } }
      } catch (e) { /* 断线时不打扰：下一次再问 */ } finally { busy = false; }
    }
    const timer = setInterval(tick, ms || 2000);
    document.addEventListener('visibilitychange', tick);
    return { now: tick, stop() { off = true; clearInterval(timer); document.removeEventListener('visibilitychange', tick); } };
  }
  /* 一个账号两张脸：店铺资料(店名、头像)是公开的；买东西时用买家昵称，没有头像，不填就是地址的缩写 */
  const shopProfile = a => a ? { address: a.address, nickname: a.nickname || short(a.address), avatar: a.avatar ? ROOT + a.avatar.replace(/^\//, '') : null } : null;
  const buyerProfile = a => a ? { address: a.address, nickname: a.buyerNickname || short(a.address), avatar: a.buyerAvatar ? ROOT + a.buyerAvatar.replace(/^\//, '') : null } : null;
  const myProfile = a => ZONE === 'seller' ? shopProfile(a) : buyerProfile(a);

  /* 助记词的两种窗：看（默认遮住，点「显示」才出明文，复制不必先显示）与填（每格一个词，默认遮住；整组粘贴进任一格会依次分到后面各格；
     空格或回车跳到下一格，空格里退格回到上一格；离开一格时核对词表，前 4 个字母能定下唯一的词就补全） */
  const MASK = '••••••';
  function wordsView(words) {
    const G = S.lg; let open = false;
    const cells = words.map((w, i) => el('li', { 'data-n': i + 1 }, el('span', { class: 'w' })));
    const grid = el('ol', { class: 'words' }, cells);
    const tog = el('button', { type: 'button', class: 'wtool', onclick: () => { open = !open; paint(); } });
    const cp = el('button', { type: 'button', class: 'wtool', onclick: e => copyText(words.join(' '), e.currentTarget) }, icon('copy', 15), el('span', {}, S.copy));
    function paint() {
      cells.forEach((c, i) => { c.firstChild.textContent = open ? words[i] : MASK; });
      grid.classList.toggle('masked', !open);
      tog.replaceChildren(icon(open ? 'eyeoff' : 'eye', 15), el('span', {}, open ? G.conceal : G.reveal)); tog.setAttribute('aria-pressed', String(open));
    }
    paint();
    return el('div', { class: 'wbox' }, el('div', { class: 'wbar' }, el('span', { class: 'wtitle' }, G.words), el('span', { class: 'wtools' }, tog, cp)), grid);
  }
  async function wordsInput(idx, onEnter) {
    const G = S.lg, list = await window.AMKeys.wordList(), known = new Set(list); let open = false;
    const fix = v => { v = v.trim().toLowerCase(); if (v.length >= 4 && !known.has(v)) { const m = list.filter(w => w.startsWith(v)); if (m.length === 1) return m[0]; } return v; };
    const ins = idx.map(n => el('input', { class: 'inp sec', type: 'text', autocomplete: 'off', autocapitalize: 'off', autocorrect: 'off', spellcheck: 'false', 'data-lpignore': 'true', 'data-1p-ignore': 'true', 'aria-label': G.wordN(n + 1) }));
    const grid = el('ol', { class: 'words wordin' + (idx.length < 3 ? ' two' : '') }, ins.map((x, k) => el('li', { 'data-n': idx[k] + 1 }, x)));
    const count = el('span', { class: 'wcount' });
    const mark = x => { x.value = fix(x.value); x.classList.toggle('bad', !!x.value && !known.has(x.value)); };
    const paintCount = () => { count.textContent = idx.length > 2 ? G.filled(ins.filter(x => x.value.trim()).length, idx.length) : ''; };
    ins.forEach((x, k) => {
      x.addEventListener('input', () => {
        x.classList.remove('bad');
        if (/\s/.test(x.value)) {
          const parts = x.value.split(/\s+/).filter(Boolean);
          let j = k; for (const p of parts) { if (j >= ins.length) break; ins[j].value = p.toLowerCase(); mark(ins[j]); j++; }
          if (!parts.length) x.value = '';
          (ins[Math.min(j, ins.length - 1)]).focus();
        }
        paintCount();
      });
      x.addEventListener('keydown', e => {
        if (e.key === 'Enter') { e.preventDefault(); mark(x); if (k + 1 < ins.length) ins[k + 1].focus(); else if (onEnter) onEnter(); }
        else if (e.key === 'Backspace' && !x.value && k > 0) { e.preventDefault(); ins[k - 1].focus(); }
      });
      x.addEventListener('blur', () => { mark(x); paintCount(); });
    });
    const tog = el('button', { type: 'button', class: 'wtool', onclick: () => { open = !open; paint(); } });
    const clr = el('button', { type: 'button', class: 'wtool', onclick: () => { ins.forEach(x => { x.value = ''; x.classList.remove('bad'); }); paintCount(); ins[0].focus(); } }, icon('erase', 15), el('span', {}, G.clearW));
    function paint() {
      ins.forEach(x => x.classList.toggle('sec', !open));
      tog.replaceChildren(icon(open ? 'eyeoff' : 'eye', 15), el('span', {}, open ? G.conceal : G.reveal)); tog.setAttribute('aria-pressed', String(open));
    }
    paint(); paintCount();
    return {
      node: el('div', { class: 'wbox' }, el('div', { class: 'wbar' }, el('span', { class: 'wtitle' }, G.words, count), el('span', { class: 'wtools' }, tog, idx.length > 2 ? clr : null)), grid),
      /* 交出各格的词；有空格或不在词表里的，抛出指明第几个词的错 */
      words() {
        ins.forEach(mark);
        const k = ins.findIndex(x => !x.value || x.classList.contains('bad'));
        if (k >= 0) { ins[k].focus(); throw { userMsg: (ins[k].value ? G.badWord : G.emptyWord)(idx[k] + 1) }; }
        return ins.map(x => x.value);
      },
      focus: () => ins[0].focus(),
    };
  }
  /* 登录：让地址签一段话。三条路：Eravon 身份（经 eravon://login 链接）、浏览器钱包、本站账号（助记词生成的钥，凭用户名与密码登录）。 */
  async function signIn(address, signer) {
    const ch = await api('POST', '/auth/challenge', { address });
    const signature = await signer(ch.message);
    const r = await api('POST', '/auth/login', Object.assign({ address, nonce: ch.nonce, signature }, invited()));
    store.set('session', r.token); session.account = r.account; meP = Promise.resolve(r.account); paintAccount();
    return r.account;
  }
  const took = r => { store.set('session', r.token); session.account = r.account; meP = Promise.resolve(r.account); paintAccount(); return r.account; };
  const userOk = u => /^[a-z0-9][a-z0-9_-]{2,23}$/.test(u);
  /* 本站账号的钥只在浏览器内存里出现：登录时凭密码从服务器取回密文、解开、签名，用完即弃，不落在本机存储里 */
  async function vaultKey(username, password) {
    const K = window.AMKeys, pk = await K.passKeys(username, password);
    const box = await api('POST', '/auth/vault/open', { username, auth: pk.auth });
    const entropy = await K.openEntropy(pk.seal, username, box.boxNonce, box.sealed);
    const key = await K.keyFromWords((await K.entropyToWords(entropy)).join(' '));
    if (key.address !== box.address) throw new ApiError('E_AUTH', 401);
    return key;
  }
  async function vaultLogin(username, password) { const key = await vaultKey(username, password); return signIn(key.address, m => window.AMKeys.signPersonal(key.priv, m)); }
  /* 新建（path 为 create）或重设密码（reset）：用密码封好助记词熵交给服务器保管，由钥签名证明是本人 */
  async function vaultSave(path, key, username, password, later) {
    const K = window.AMKeys, pk = await K.passKeys(username, password), box = await K.sealEntropy(pk.seal, username, key.entropy);
    const ch = await api('POST', '/auth/challenge', { address: key.address });
    const body = Object.assign({ address: key.address, nonce: ch.nonce, signature: await K.signPersonal(key.priv, ch.message), auth: pk.auth }, box, path === 'create' ? Object.assign({ username }, later ? { later: true } : {}, invited()) : {});
    return took(await api('POST', '/auth/vault/' + path, body));
  }
  /* 开店页的注册：先有账号，助记词留到清单里再备份 */
  async function register(username, password) { const K = window.AMKeys, key = await K.keyFromWords((await K.entropyToWords(await K.newEntropy())).join(' ')); return vaultSave('create', key, username, password, true); }
  /* 备份助记词：凭密码当场解开，抄下，验两个词 */
  function backupWords(acct, then) {
    const G = S.lg, body = el('div', { class: 'login' }), err = el('div', { class: 'err', role: 'alert' }), [lp, p] = field(G.pass, { type: 'password', autocomplete: 'current-password' }); let words;
    const put = (...k) => { err.classList.remove('on'); body.replaceChildren(el('div', { class: 'form' }, ...k, err)); };
    const act = (label, f) => { const b = el('button', { type: 'button', class: 'btn primary', onclick: async () => { err.classList.remove('on'); b.disabled = true; try { await f(); } catch (e) { err.textContent = loginErr(e); err.classList.add('on'); } b.disabled = false; } }, label); return b; };
    const acts = (...k) => el('div', { class: 'acts' }, ...k), back = f => el('button', { type: 'button', class: 'btn', onclick: f }, G.back);
    const see = () => put(el('p', { class: 'hint' }, G.wordsHint), wordsView(words), acts(el('span', {}), el('button', { type: 'button', class: 'btn primary', id: 'bw-wrote', onclick: check }, G.wrote)));
    async function check() {
      const pick = [...words.keys()].sort(() => Math.random() - 0.5).slice(0, 2).sort((a, b) => a - b); let go; const wi = await wordsInput(pick, () => go.click());
      go = act(G.next, async () => { if (wi.words().some((w, n) => w !== words[pick[n]])) throw { userMsg: G.eWord }; const a = await api('POST', '/me/words'); session.account = a; meP = Promise.resolve(a); sh.close(); toast(S.op.kept); then(a); }); go.id = 'bw-done';
      put(el('p', { class: 'hint' }, G.checkHint), wi.node, acts(back(see), go)); wi.focus();
    }
    const open = act(G.next, async () => { const key = await vaultKey(acct.username, p.value); words = await window.AMKeys.entropyToWords(key.entropy); see(); }); open.id = 'bw-open';
    p.addEventListener('keydown', e => { if (e.key === 'Enter') open.click(); }); put(lp, acts(el('span', {}), open)); const sh = sheetOf(S.op.words, body); p.focus();
  }
  /* 开店的几步，各做完没有。上架看链上有没有这把卖家钥的任何一份，待审核的也算 */
  async function openSteps(a) {
    const O = S.op, agent = a.opening === 'agent'; let listed = false;
    if (!agent) for (const k of a.sellers || []) { try { const l = await api('GET', '/seller/' + k + '/listings'); if ((l.listings || l.postings || l).length) { listed = true; break; } } catch (e) { } }
    return [['acct', true], ['shop', !!a.nickname, 'join.html#shop'], ['bind', (a.sellers || []).length > 0, 'seller-shop.html#account'], ['terms', !!a.terms, 'seller-shop.html#terms'], agent ? ['agent', !!a.agent, 'seller-agent.html'] : ['list', listed, 'sell.html']]
      .map(([k, done, href]) => ({ k, done, href, t: O.s[k][0], s: O.s[k][1], go: O.s[k][2] }));
  }
  /* 开店没做完的：卖家区「我的」里一张卡，别的几页顶上一行，都回到清单 */
  async function openCard(a, slim) {
    if (!a || !a.opening) return null; const O = S.op, l = await openSteps(a), left = l.filter(x => !x.done);
    if (!left.length) { if (a.wordsKept) { api('PUT', '/me', { opening: '' }).then(x => { session.account = x; }, () => { }); return null; } return slim ? null : el('div', { class: 'opcard', id: 'op-card' }, el('div', { class: 'r' }, el('b', {}, O.words)), el('div', { class: 'r' }, el('span', {}, O.wordsS), el('a', { class: 'btn sm primary', href: 'join.html#list' }, O.backup))); }
    if (slim) return el('a', { class: 'opslim', id: 'op-slim', href: 'join.html#list' }, el('span', {}, O.left(left.length)), el('b', {}, O.toList), icon('right', 14));
    return el('div', { class: 'opcard', id: 'op-card' }, el('div', { class: 'r' }, el('b', {}, O.left(left.length)), el('small', {}, `${l.length - left.length} / ${l.length}`)), el('div', { class: 'opbar', 'aria-hidden': 'true' }, l.map(x => el('i', { class: x.done ? 'on' : '' }))), el('div', { class: 'r' }, el('span', {}, O.next(left[0].t)), el('a', { class: 'btn sm primary', href: 'join.html#list' }, O.go)));
  }
  /* 给用 Eravon 或钱包登录的账号设用户名和密码：另造一把只为它用的钥，封好交给服务器，记在当前账号名下。
     忘了就登录进来再设一次，旧的随即作废。pw 记下时刻，别的标签页据此知道已经设过或跳过 */
  async function passSave(username, password) {
    const K = window.AMKeys, key = await K.keyFromWords((await K.entropyToWords(await K.newEntropy())).join(' '));
    const pk = await K.passKeys(username, password), box = await K.sealEntropy(pk.seal, username, key.entropy);
    const ch = await api('POST', '/auth/challenge', { address: key.address });
    const acct = await api('POST', '/auth/vault/link', Object.assign({ address: key.address, nonce: ch.nonce, signature: await K.signPersonal(key.priv, ch.message), username, auth: pk.auth }, box));
    session.account = acct; meP = Promise.resolve(acct); store.set('pw', Date.now()); return acct;
  }
  const loginErr = e => e instanceof ApiError ? ({ E_NET: S.netErr, E_RATE: S.rate, E_LOCKED: S.lg.locked, E_TAKEN: S.lg.taken, E_AUTH: S.lg.wrong }[e.code] || S.netErr) : (e && e.userMsg) || S.lg.wrong;
  /* 用 Eravon 登录：本浏览器留一个随机秘密，只把它的哈希交给服务器；Eravon 带签名回到 signin.html，那一页凭秘密换到登录。
     没有秘密的浏览器换不到，所以别人发来的登录链接登录不了谁。做完后那一页删去秘密，原来的页面据此知道已登录 */
  const eLogins = () => { const all = store.get('elogin', {}), now = Date.now(); return Object.fromEntries(Object.entries(all).filter(([, e]) => e && e.x > now).slice(-4)); };
  async function eravonLogin(bind, reset) {
    const K = window.AMKeys, secret = K.hex(crypto.getRandomValues(new Uint8Array(32)));
    const challenge = K.hex(new Uint8Array(await crypto.subtle.digest('SHA-256', K.unhex(secret)))), last = bind ? '' : store.get('eaddr', ''); /* 绑定是要添一个新的：不替他预选上次那个 */
    const r = await api('POST', '/auth/eravon/link', Object.assign({ challenge, lang: LANG }, isAddr(last) ? { address: last } : {}));
    store.set('elogin', Object.assign(eLogins(), { [r.nonce]: { s: secret, x: Date.parse(r.expiresAt), to: location.href, bind, reset } }));
    return r;
  }
  async function eravonFinish(nonce, address, signature, seat) {
    const all = eLogins(), mine = all[nonce];
    if (!mine) throw new ApiError('E_OTHER', 0);
    const drop = () => { delete all[nonce]; store.set('elogin', all); };
    const a = address.toLowerCase(), body = { nonce, secret: mine.s, address, signature };
    let acct, had = false;
    try {
      /* 发起时登录着的账号要绑定这个身份：绑进去，不换登录 */
      if (mine.bind) {
        const now = await me(); if (!now || now.address !== mine.bind) throw new ApiError('E_OTHER', 0);
        had = ownAddrs(now).includes(a); await api('POST', '/proofs/eravon', body); acct = await me(true);
      } else acct = took(await api('POST', '/auth/eravon', Object.assign({}, body, invited())));
    } catch (e) { if (['E_NOT_FOUND', 'E_FORBIDDEN', 'E_TAKEN'].includes(e.code)) drop(); throw e; }
    store.set('eaddr', a); if (mine.bind) store.set('ebind', { n: nonce, a, had });
    if (seat === 'buyer' && !store.get('buyers', []).some(x => x.toLowerCase() === a)) store.set('buyers', store.get('buyers', []).concat(a));
    if (seat === 'seller') store.set('eseller', { account: acct.address, address: a });
    if (!mine.bind) await syncRecords(true);
    drop();
    return { acct, to: mine.to, bound: mine.bind ? a : null, had, reset: !!mine.reset };
  }
  /* 登录框与「安全」共用的几格 */
  const field = (label, attrs) => { const i = el('input', Object.assign({ class: 'inp', spellcheck: 'false', autocapitalize: 'off' }, attrs)); return [el('label', {}, label, i), i]; };
  const passPair = short_ => { const [l1, p1] = field(S.lg.pass, { type: 'password', autocomplete: 'new-password' }), [l2, p2] = field(S.lg.pass2, { type: 'password', autocomplete: 'new-password' });
      return { nodes: [l1, l2, el('p', { class: 'hint' }, short_ ? S.lg.passHint2 : S.lg.passHint)], value: () => { if (p1.value.length < 8) throw { userMsg: S.lg.ePass }; if (p1.value !== p2.value) throw { userMsg: S.lg.ePass2 }; return p1.value; } }; };
  const userField = () => { const [l, i] = field(S.lg.user, { autocomplete: 'username', maxlength: 24 }); return { nodes: [l, el('p', { class: 'hint' }, S.lg.userHint)], value: () => { const u = i.value.trim().toLowerCase(); if (!userOk(u)) throw { userMsg: S.lg.eUser }; return u; } }; };
  /* 设置用户名和密码的一张：[标题, 内容, 离开时做的事]。again 为真是重新设置（左下「取消」），否则是登录后问的那一次（左下「暂不设置」，以后不再问）。
     Eravon 登录会开出第二个标签页，两边都摆着这张表：一边设好或跳过，另一边随即接着做 */
  function passForm(acct, again, then) {
    const P = S.lg.pw, u = userField(), p = passPair(true), home = window.AM.pl.regionField(), err = el('div', { class: 'err' }), was = store.get('pw', 0), name = $('input', u.nodes[0]);
    if (acct.username) name.value = acct.username;
    let over = false; const end = a => { if (over) return; over = true; window.removeEventListener('storage', look); document.removeEventListener('visibilitychange', look); then(a); };
    const look = async () => { if (!over && store.get('pw', 0) !== was) end(await me(true) || acct); };
    window.addEventListener('storage', look); document.addEventListener('visibilitychange', look);
    const skip = async () => { if (!again) try { await api('POST', '/auth/vault/skip', {}); acct.askPassword = false; store.set('pw', Date.now()); await home.save(); } catch (e) { } end(acct); };
    const go = el('button', { type: 'button', class: 'btn primary', id: 'pw-save', onclick: async () => {
      err.classList.remove('on'); go.disabled = true; go.textContent = S.lg.working;
      try { const had = acct.username, a = await passSave(u.value(), p.value()); await home.save(); toast(had ? P.saved2 : P.saved); return end(a); }
      catch (e) { err.textContent = loginErr(e); err.classList.add('on'); }
      go.disabled = false; go.textContent = S.save;
    } }, S.save);
    const box = el('div', { class: 'login', id: 'pw-form' }, el('div', { class: 'form' }, el('p', { class: 'hint' }, P.hint), u.nodes, p.nodes, again ? null : home.el, err,
      el('div', { class: 'acts' }, el('button', { type: 'button', class: 'btn', id: 'pw-skip', onclick: skip }, again ? S.cancel : P.skip), go)));
    box.addEventListener('keydown', e => { if (e.key === 'Enter' && e.target.matches('input')) { e.preventDefault(); go.click(); } });
    return [acct.username ? P.t2 : P.t, box, () => end(acct)];
  }
  function openPassword(acct, again, then) {
    const [t, box, leave] = passForm(acct, again, a => { sh.left(); sh.close(); then(a); }), sh = sheetOf(t, box);
    sh.swap(t, box, leave);
  }
  /* ---------- 手机浏览器里没有注入的钱包：到钱包 app 自带的浏览器里打开 /w/<编号> 签名，签完由这一页凭自己手里的秘密领结果。
     链接的写法照各家的开发文档；https 的另开一个标签，没装的落在那家的下载页，这一页还在 ---------- */
  const enc = encodeURIComponent, PHONE = [
    ['MetaMask', u => 'https://link.metamask.io/dapp/' + u.replace(/^https?:\/\//, '')],
    ['OKX Wallet', u => 'https://web3.okx.com/download?deeplink=' + enc('okx://wallet/dapp/url?dappUrl=' + enc(u))],
    ['Trust Wallet', u => 'trust://open_url?coin_id=60&url=' + enc(u)],
    ['Bitget Wallet', u => 'https://bkcode.vip?action=dapp&url=' + enc(u)],
    ['Base', u => 'https://go.cb-w.com/dapp?cb_url=' + enc(u)],
    ['TokenPocket', u => 'tpdapp://open?params=' + enc(JSON.stringify({ url: u, chain: 'ETH', source: 'Akhuzan Market' }))],
    ['imToken', u => 'imtokenv2://navigate/DappView?url=' + enc(u)],
  ];
  const byPhone = () => isMobile && !window.ethereum && !window.AMHOOK;
  /* 这一页开在哪里，钱包里的签名页签完就回哪里（wallet.js 的 BACK）。AI 的授权窗口认它自己的应用；认不出的浏览器留空 */
  const openedIn = () => {
    const to = window.AM.backTo; if (to) return to === 'grok' ? 'grok' : 'app'; if (window.AMN) return ''; /* 从手机桌面打开的：跳回去只到得了浏览器，由人自己切回来 */
    if (isIOS) return /CriOS/.test(UA) ? 'ios-chrome' : /FxiOS/.test(UA) ? 'ios-firefox' : /EdgiOS/.test(UA) ? 'ios-edge' : /Version\/[\d.]+ .*Safari\//.test(UA) ? 'ios-safari' : '';
    return /SamsungBrowser/.test(UA) ? 'samsung' : /EdgA/.test(UA) ? 'edge' : /OPR\//.test(UA) ? 'opera' : /Firefox\//.test(UA) ? 'firefox' : navigator.brave ? 'brave' : /; wv\)|MiuiBrowser|HuaweiBrowser|UCBrowser|MQQBrowser|VivoBrowser|HeyTapBrowser|Quark/.test(UA) ? '' : /Chrome\//.test(UA) ? 'chrome' : '';
  };
  /* 验证码：看着是六个方格，底下是一个输入框，所以整段粘贴、手机自动填入与退格都照常。填满即 done */
  function codeBoxes(id, label, done) {
    const cells = Array.from({ length: 6 }, () => el('i', {})), input = el('input', { id, type: 'text', inputmode: 'numeric', autocomplete: 'one-time-code', maxlength: 6, 'aria-label': label });
    const paint = () => { const v = input.value; cells.forEach((c, i) => { c.textContent = v[i] || ''; c.className = i === Math.min(v.length, 5) ? 'at' : ''; }); };
    const end = () => input.setSelectionRange(input.value.length, input.value.length);
    /* 粘贴来的可能带空格或整句话：只留数字。maxlength 会先截断，所以粘贴自己接 */
    input.addEventListener('paste', e => { e.preventDefault(); input.value = (e.clipboardData.getData('text').match(/\d/g) || []).join('').slice(0, 6); input.dispatchEvent(new Event('input')); });
    input.addEventListener('input', () => { input.value = input.value.replace(/\D/g, '').slice(0, 6); paint(); if (input.value.length === 6) done(); });
    for (const k of ['focus', 'click', 'keyup']) input.addEventListener(k, end);
    paint();
    return { el: el('div', { class: 'otp', dir: 'ltr' }, cells, input), input, clear: () => { input.value = ''; paint(); input.focus(); } };
  }
  /* 领一次结果：还没签的交回 null，要填钱包里那六位数字的交回 {code:true}。领到的登录随即记下 */
  let taking = null;
  const phoneTake = async code => { if (code && taking) await taking.catch(() => {}); return taking = taking || phoneAsk(code); };
  const phoneAsk = code => (async () => {
    const w = store.get('phone', null); if (!w) return null;
    if (w.x < Date.now()) { store.del('phone'); throw new ApiError('E_NOT_FOUND', 404); }
    try {
      const r = await api('POST', `/auth/wallet/${w.id}/take`, Object.assign({ secret: w.s }, code ? { code } : {}, w.bind ? {} : invited()));
      if (r.state) return r.state === 'code' ? { code: true } : null;
      store.del('phone'); store.set('phoneGot', { id: w.id, address: r.address || null }); if (r.token) took(r); else await me(true);
      return r;
    } catch (e) { if (!['E_NET', 'E_RATE', 'E_FORBIDDEN'].includes(e.code)) store.del('phone'); throw e; }
  })().finally(() => { taking = null; });
  /* 填六位数字。done 收领到的结果；试完了次数或过期的走 gone */
  function phoneCode(done, gone) {
    const P = S.lg.ph, err = el('div', { class: 'err' }), box = codeBoxes('ph-code', P.codeT, async () => {
      err.classList.remove('on'); box.input.disabled = true;
      try { const r = await phoneTake(box.input.value); if (r && !r.code) return done(r); } catch (e) { if (e.code === 'E_NOT_FOUND') return gone(e); err.textContent = e.code === 'E_FORBIDDEN' ? P.codeBad : loginErr(e); err.classList.add('on'); }
      box.input.disabled = false; box.clear();
    });
    return [box.el, err];
  }
  /* 选钱包、等签名两步，画在登录或绑定的面板里。alive：面板还开着没有 */
  async function phoneWallet({ put, back, fail, done, alive, bind }) {
    const P = S.lg.ph, r = await api('POST', bind ? '/proofs/phone' : '/auth/wallet', { lang: LANG, from: openedIn() }); let on = true;
    store.set('phone', { id: r.id, s: r.secret, x: Date.parse(r.expiresAt), bind: !!bind }); store.set('phoneBack', location.pathname + location.search + location.hash);
    const out = () => { on = false; document.removeEventListener('visibilitychange', look); store.del('phone'); back(); };
    const look = async () => {
      if (!on || document.hidden) return;
      /* 钱包跳回来时浏览器新开了一页，登录或绑定已经在那一页办完 */
      const got = store.get('phoneGot', null); if (got && got.id === r.id && session.token) { on = false; document.removeEventListener('visibilitychange', look); const acct = await me(true); return acct ? done(bind ? { address: got.address } : { account: acct }) : out(); }
      let v; try { v = await phoneTake(); } catch (e) { if (e.code === 'E_NET' || e.code === 'E_RATE') return; if (!on) return; out(); return fail(e.code === 'E_NOT_FOUND' ? { userMsg: P.old } : e); }
      /* 签好了：换成填数字的一步，这一步里不再轮询。跳回来的链接带着数字，在新开的那一页办完的，这一页跟着做完 */
      if (v && v.code) {
        if (!on) return; on = false; document.removeEventListener('visibilitychange', look);
        const also = () => { if (!alive() || !$('#ph-code')) return document.removeEventListener('visibilitychange', also); const g = store.get('phoneGot', null); if (document.hidden || !g || g.id !== r.id || !session.token) return; document.removeEventListener('visibilitychange', also); me(true).then(acct => { if (acct) done(bind ? { address: g.address } : { account: acct }); }); }; document.addEventListener('visibilitychange', also);
        put(el('div', { class: 'form', id: 'ph-wait' }, el('b', {}, P.codeT), el('p', { class: 'hint' }, P.codeS), phoneCode(done, () => { out(); fail({ userMsg: P.old }); }), el('div', { class: 'acts' }, backKey(), el('span', {}))));
        return setTimeout(() => { const i = $('#ph-code'); if (i) i.focus(); }, 60);
      }
      if (v && on) { on = false; document.removeEventListener('visibilitychange', look); done(v); }
    };
    const tick = () => { if (!on) return; if (!alive()) { on = false; document.removeEventListener('visibilitychange', look); return store.del('phone'); } look(); setTimeout(tick, 2500); };
    const backKey = () => el('button', { type: 'button', class: 'btn', onclick: out }, S.lg.back);
    const link = (href, cls, kids) => el('a', Object.assign({ class: cls, href }, /^https:/.test(href) ? { target: '_blank', rel: 'noopener' } : {}), kids);
    const wait = key => put(el('div', { class: 'form', id: 'ph-wait' }, el('b', {}, P.waitT), el('p', { class: 'hint', role: 'status' }, bind ? P.waitB : P.wait), el('div', { class: 'acts' }, backKey(), key)));
    const copy = () => { copyText(r.url); };
    put(el('div', { class: 'form' }, el('b', {}, P.t), el('p', { class: 'hint' }, P.s)),
      el('div', { class: 'wapps' }, PHONE.map(([name, f]) => { const a = link(f(r.url), 'opt', [el('span', {}, el('b', {}, name)), icon('right', 16)]); a.addEventListener('click', () => setTimeout(() => wait(link(a.href, 'btn primary', P.again)), 0)); return a; }),
        el('button', { type: 'button', class: 'opt', id: 'ph-copy', onclick: () => { copy(); wait(el('button', { type: 'button', class: 'btn primary', onclick: copy }, P.copyAgain)); } }, el('span', {}, el('b', {}, P.other), el('small', {}, P.otherS)), icon('copy', 16))),
      el('div', { class: 'acts' }, backKey(), el('span', {})));
    document.addEventListener('visibilitychange', look); setTimeout(tick, 2500);
  }
  /* 等的时候这一页被系统收掉、回来重新载入的：接着领 */
  if (store.get('phone', null)) { const again = async () => { if (document.hidden || $('#ph-wait') || PAGE === 'signin' || !store.get('phone', null)) return; try { const r = await phoneTake(); if (r && !r.code) return location.reload(); if (r && !$('#ph-code')) { const sh = sheetOf(S.lg.ph.codeT, el('div', { class: 'form', id: 'ph-wait' }, el('p', { class: 'hint' }, S.lg.ph.codeS), phoneCode(() => location.reload(), () => { sh.close(); toast(S.lg.ph.old); }))); } } catch (e) { } }; setTimeout(again, 0); document.addEventListener('visibilitychange', again); }

  async function openLogin(then) {
    if (!CAT) try { CONF = Object.assign({}, CONF, await api('GET', '/config')); } catch (e) { }
    const G = S.lg, done = async acct => { sh.left(); sh.close(); await syncRecords(true); if (then) then(acct); else location.reload(); };
    /* 用 Eravon 或钱包登进来的：没设过用户名和密码的问一次；从「忘记了？」来的直接重新设置 */
    let reset = false;
    const enter = acct => reset || acct.askPassword ? sh.swap(...passForm(acct, reset, done)) : done(acct);
    const body = el('div', { class: 'login' }), err = el('div', { class: 'err' });
    const fail = m => { err.textContent = m; err.classList.add('on'); };
    /* 一步里的主按钮：做的时候停用并写「处理中」，出错写在下面 */
    const act = (label, f) => { const b = el('button', { type: 'button', class: 'btn primary', onclick: async () => { err.classList.remove('on'); const t = b.textContent; b.disabled = true; b.textContent = G.working; try { await f(); } catch (e) { fail(loginErr(e)); } b.disabled = false; b.textContent = t; } }, label); return b; };
    /* 钱包接连收到「连接」与「签名」两个请求：连接的窗口还没关完时，有的钱包不弹第二个窗口，所以中间隔半秒。
       等钱包答复期间按钮上写「请在钱包中确认」：窗口没弹出来的，用户知道去钱包里找 */
    /* 安卓应用里没有注入的钱包：由应用去外部钱包里取签名（android/site/mid.js） */
    const wallet = () => window.AMHOOK ? window.AMHOOK.wallet({ enter, fail, reset: () => reset }) : byPhone() ? el('button', { type: 'button', class: 'opt', id: 'lg-wallet', onclick: async ev => {
      const b = ev.currentTarget; err.classList.remove('on'); b.disabled = true;
      try { await phoneWallet({ put, back: () => show(reset ? 'forgot' : 'in'), fail: e => fail(e.userMsg || loginErr(e)), done: v => enter(v.account), alive: () => sh.mask.isConnected }); } catch (e) { fail(loginErr(e)); b.disabled = false; }
    } }, el('span', {}, el('b', {}, G.wallet), el('small', {}, G.ph.hint)), icon('right', 16)) : window.ethereum ? el('button', { type: 'button', class: 'opt', id: 'lg-wallet', onclick: async ev => {
      const b = ev.currentTarget, tip = $('small', b);
      err.classList.remove('on'); b.disabled = true; tip.textContent = G.walletWait; tip.classList.add('on');
      try {
        let accts; try { accts = await window.ethereum.request({ method: 'eth_requestAccounts' }); } catch (e) { throw { userMsg: S.walletDenied }; }
        const a = accts[0];
        await new Promise(r => setTimeout(r, 500));
        enter(await signIn(a, async m => { try { return await window.ethereum.request({ method: 'personal_sign', params: ['0x' + [...new TextEncoder().encode(m)].map(b => b.toString(16).padStart(2, '0')).join(''), a] }); } catch (e) { throw { userMsg: S.walletDenied }; } }));
      } catch (e) { fail(loginErr(e)); }
      b.disabled = false; tip.textContent = G.walletHint; tip.classList.remove('on');
    } }, el('span', {}, el('b', {}, G.wallet), el('small', {}, G.walletHint)), icon('right', 16)) : el('button', { type: 'button', class: 'opt', id: 'lg-wallet', disabled: true }, el('span', {}, el('b', {}, G.wallet), el('small', {}, G.noWallet)));
    const eravon = () => CONF.eravonLogin && !isIOS ? el('button', { type: 'button', class: 'opt', id: 'lg-eravon', onclick: async ev => {
      const b = ev.currentTarget; err.classList.remove('on'); b.disabled = true;
      try { waitEravon(await eravonLogin(undefined, reset)); } catch (e) { fail(loginErr(e)); b.disabled = false; }
    } }, el('span', {}, el('b', {}, G.ev.k), el('small', {}, G.ev.hint)), icon('right', 16)) : null;
    /* 等 Eravon：签名带回的那一页开在另一个标签页，登录写进本机存储，这里随即接着做 */
    function waitEravon(r) {
      const go = el('a', { class: 'btn primary', id: 'lg-open', href: r.link }, G.ev.open);
      const look = async () => {
        if (!sh.mask.isConnected || !go.isConnected) return stop();
        if (eLogins()[r.nonce] || !session.token) return;
        stop(); gone = true; const acct = await me(true); if (acct) enter(acct);
      };
      let gone = false; waitFor('sign:' + r.nonce, () => look(), () => gone || (sh.mask.isConnected && go.isConnected));
      const stop = () => { window.removeEventListener('storage', look); document.removeEventListener('visibilitychange', look); };
      window.addEventListener('storage', look); document.addEventListener('visibilitychange', look);
      put(el('div', { class: 'form', id: 'lg-wait' }, el('b', {}, G.ev.waitT), el('p', { class: 'hint', role: 'status' }, G.ev.wait),
        el('p', { class: 'hint' }, G.ev.none, ' ', el('span', { class: 'evdl' }, el('a', { class: 'more', href: GET, target: '_blank', rel: 'noopener' }, G.ev.get), evAsk())),
        el('div', { class: 'acts' }, el('button', { type: 'button', class: 'btn', onclick: () => { stop(); show(reset ? 'forgot' : 'in'); } }, G.back), go)));
      go.click();
    }
    const put = (...kids) => { err.classList.remove('on'); body.replaceChildren(...kids.filter(Boolean), err); };
    function show(mode) {
      reset = mode === 'forgot';
      if (mode === 'in') {
        const [lu, u] = field(G.user, { autocomplete: 'username', maxlength: 24 }), [lp, p] = field(G.pass, { type: 'password', autocomplete: 'current-password' });
        const go = act(S.login, async () => { const name = u.value.trim().toLowerCase(); if (!userOk(name) || !p.value) throw { userMsg: G.wrong }; done(await vaultLogin(name, p.value)); });
        go.classList.add('wide');
        p.addEventListener('keydown', e => { if (e.key === 'Enter') go.click(); });
        put(eravon(), wallet(), el('p', { class: 'hint' }, G.ev.seen), el('div', { class: 'or' }, G.or),
          el('div', { class: 'form' }, lu, el('div', { class: 'pwf' }, lp, el('button', { type: 'button', class: 'linkbtn', onclick: () => show('forgot') }, G.forgot)), go,
            el('p', { class: 'swap' }, G.noAcct, ' ', el('button', { type: 'button', class: 'linkbtn', onclick: () => show('new') }, G.create))));
      } else if (mode === 'new') newAccount();
      else if (mode === 'forgot') put(el('div', { class: 'form' }, el('b', {}, G.forgotT), el('p', { class: 'hint' }, G.forgotHint)), eravon(), wallet(),
        el('button', { type: 'button', class: 'opt', id: 'lg-words', onclick: () => show('words') }, el('span', {}, el('b', {}, G.byWords), el('small', {}, G.byWordsHint)), icon('right', 16)),
        isIOS ? el('p', { class: 'hint' }, G.forgotIos) : null,
        el('div', { class: 'acts' }, el('button', { type: 'button', class: 'btn', onclick: () => show('in') }, G.back), el('span', {})));
      else recover();
    }
    /* 新建账号三步：抄下助记词、验两个词、设用户名与密码 */
    async function newAccount() {
      const K = window.AMKeys, entropy = await K.newEntropy(), words = await K.entropyToWords(entropy);
      const view = wordsView(words);
      const step2 = async () => {
        const pick = [...words.keys()].sort(() => Math.random() - 0.5).slice(0, 2).sort((a, b) => a - b);
        let go; const wi = await wordsInput(pick, () => go.click());
        go = act(G.next, async () => { if (wi.words().some((w, n) => w !== words[pick[n]])) throw { userMsg: G.eWord }; step3(); });
        put(el('div', { class: 'form' }, el('b', {}, G.create), el('p', { class: 'hint' }, G.checkHint), wi.node,
          el('div', { class: 'acts' }, el('button', { type: 'button', class: 'btn', onclick: step1 }, G.back), go)));
        wi.focus();
      };
      const step3 = () => {
        const u = userField(), p = passPair(), home = window.AM.pl.regionField();
        put(el('div', { class: 'form' }, el('b', {}, G.create), u.nodes, p.nodes, home.el,
          el('div', { class: 'acts' }, act(G.create, async () => { const name = u.value(), pw = p.value(); const key = await K.keyFromWords(words.join(' ')); await home.save(); done(await vaultSave('create', key, name, pw)); }))));
      };
      const step1 = () => put(el('div', { class: 'form' }, el('b', {}, G.create), el('p', { class: 'hint' }, G.wordsHint), view,
        el('div', { class: 'acts' }, el('button', { type: 'button', class: 'btn', onclick: () => show('in') }, G.back), el('button', { type: 'button', class: 'btn primary', onclick: step2 }, G.wrote))));
      step1();
    }
    /* 用助记词：推出钥、签名登录。已有用户名的重设密码；没有的（这组词还没在本站设过用户名）补设 */
    async function recover() {
      let go; const wi = await wordsInput([...Array(12).keys()], () => go.click());
      go = act(G.next, async () => {
          const ws = wi.words();
          let key; try { key = await window.AMKeys.keyFromWords(ws.join(' ')); } catch (e) { throw { userMsg: G.eWords }; }
          const acct = await signIn(key.address, m => window.AMKeys.signPersonal(key.priv, m));
          const u = acct.words ? null : userField(), p = passPair(); if (u && acct.username) $('input', u.nodes[0]).value = acct.username;
          put(el('div', { class: 'form' }, el('b', {}, acct.words ? G.resetT(acct.username) : G.setT), u ? u.nodes : null, p.nodes,
            el('div', { class: 'acts' }, act(G.savePass, async () => { const pw = p.value(); done(await vaultSave(acct.words ? 'reset' : 'create', key, acct.words ? acct.username : u.value(), pw)); }))));
      });
      put(el('div', { class: 'form' }, el('b', {}, G.recoverT), el('p', { class: 'hint' }, G.recoverHint), wi.node,
        el('div', { class: 'acts' }, el('button', { type: 'button', class: 'btn', onclick: () => show('forgot') }, G.back), go)));
      wi.focus();
    }
    const sh = sheetOf(S.loginT, body);
    show('in');
  }
  /* 审核的原因码写成字：约法的十类带上品类名 */
  const codeText = c => /^R\d+$/.test(c) ? S.rcR(c, S.rcN[c.slice(1) - 1] || '') : S.rc[c] || c;
  /* 归本账号的地址：登录用的钱包或 Eravon 身份，加上绑定过的。本站页面造的钥（用户名账号）不算 */
  const ownAddrs = a => a ? (a.made ? [] : [a.address]).concat(a.proven || []) : [];
  /* 账号自己的、买东西用得上的地址：店铺用的那把不算 */
  const ownBuying = a => ownAddrs(a).filter(x => !(a.sellers || []).includes(x));
  /* 有订单动静就通知这个账号的地址：自己的(关掉的除外)，与另外添加的 */
  const toldAddrs = a => a ? ownAddrs(a).filter(x => !(a.muted || []).includes(x)).concat((a.buyers || []).filter(x => !ownAddrs(a).includes(x))) : [];
  /* 绑定一个地址：在 Eravon 里选一个身份，或用浏览器钱包签名。then(地址) */
  /* any：选到本来就绑着的地址也行（登记推广收款地址用）；别处要的是新添一个，选到旧的就写明并让他重选 */
  async function openBind(then, any) {
    if (!CAT) try { CONF = Object.assign({}, CONF, await api('GET', '/config')); } catch (e) { }
    const acct = await me(); if (!acct) return openLogin(() => openBind(then, any));
    const G = S.lg, B = S.bd, body = el('div', { class: 'login', id: 'bind' }), err = el('div', { class: 'err' });
    const fail = e => { err.textContent = e.userMsg || (e.code === 'E_REPLACED' ? S.kc.used : e.code === 'E_TAKEN' ? S.prove.taken : e.code === 'E_RATE' ? S.rate : e.code === 'E_FORBIDDEN' ? S.sigErr : S.netErr); err.classList.add('on'); };
    const done = (a, had) => { if (had && !any) { pick(); return fail({ userMsg: B.had }); } sh.close(); toast(B.done); then(a); };
    const put = (...kids) => { err.classList.remove('on'); body.replaceChildren(...kids.filter(Boolean), err); };
    const opt = (id, k, hint, off, f) => el('button', { type: 'button', class: 'opt', id, disabled: off, onclick: f }, el('span', {}, el('b', {}, k), el('small', {}, hint)), off ? null : icon('right', 16));
    async function byWallet(ev) {
      const b = ev.currentTarget, tip = $('small', b);
      err.classList.remove('on'); b.disabled = true; tip.textContent = G.walletWait; tip.classList.add('on');
      try {
        let accts; try { accts = await window.ethereum.request({ method: 'eth_requestAccounts' }); } catch (e) { throw { userMsg: S.walletDenied }; }
        const a = accts[0].toLowerCase();
        const had = ownAddrs(acct).includes(a); if (!had) {
          const q = await api('POST', '/proofs/wallet', { address: a });
          await new Promise(r => setTimeout(r, 500));
          let signature; try { signature = await window.ethereum.request({ method: 'personal_sign', params: ['0x' + [...new TextEncoder().encode(q.message)].map(x => x.toString(16).padStart(2, '0')).join(''), a] }); } catch (e) { throw { userMsg: S.walletDenied }; }
          await api('POST', '/proofs', { nonce: q.nonce, signature }); await me(true);
        }
        if (had && !any) { tip.textContent = G.walletHint; tip.classList.remove('on'); }
        return done(a, had);
      } catch (e) { fail(e); }
      b.disabled = false; tip.textContent = G.walletHint; tip.classList.remove('on');
    }
    async function byEravon(ev, ai) {
      const b = ev.currentTarget; err.classList.remove('on'); b.disabled = true;
      let r; try { r = await eravonLogin(acct.address); } catch (e) { fail(e); b.disabled = false; return; }
      const go = ai ? aiKey(() => sendAI('sign', { seat: ZONE, link: r.link, until: r.expiresAt }), 'lead') : el('a', { class: 'btn primary', id: 'bind-open', href: r.link }, G.ev.open); go.id = 'bind-open';
      const stop = () => { window.removeEventListener('storage', look); document.removeEventListener('visibilitychange', look); };
      const look = async () => {
        if (!sh.mask.isConnected || !go.isConnected) return stop();
        if (eLogins()[r.nonce]) return;
        const w = store.get('ebind', null), a = w && w.n === r.nonce ? w.a : '', now = await me(true);
        if (go.isConnected && ownAddrs(now).includes(a)) { stop(); gone = true; done(a, w.had); }
      };
      let gone = false; waitFor('sign:' + r.nonce, () => look(), () => gone || (sh.mask.isConnected && go.isConnected));
      window.addEventListener('storage', look); document.addEventListener('visibilitychange', look);
      put(el('div', { class: 'form' }, el('b', {}, ai ? S.toai.wait : B.waitT), el('p', { class: 'hint', role: 'status' }, ai ? S.toai.sign : B.wait),
        ai ? null : el('p', { class: 'hint' }, G.ev.none, ' ', el('span', { class: 'evdl' }, el('a', { class: 'more', href: GET, target: '_blank', rel: 'noopener' }, G.ev.get), evAsk())),
        el('div', { class: 'acts' }, el('button', { type: 'button', class: 'btn', onclick: () => { stop(); pick(); } }, G.back), go)));
      if (!ai) go.click();
    }
    const pick = () => put(CONF.eravonLogin && !isIOS ? opt('bind-eravon', 'Eravon', B.evHint, false, byEravon) : null, CONF.eravonLogin ? opt('bind-ai', S.toai.k, S.toai.bind, false, ev => byEravon(ev, true)) : null,
      window.AMHOOK ? window.AMHOOK.bindWallet({ acct, done, fail, own: a => ownAddrs(acct).includes(a) }) : byPhone() ? opt('bind-wallet', B.wallet, G.ph.hint, false, async ev => {
        const b = ev.currentTarget, before = ownAddrs(acct); err.classList.remove('on'); b.disabled = true;
        try { await phoneWallet({ put, bind: true, back: pick, fail, done: v => done(v.address, before.includes(v.address)), alive: () => sh.mask.isConnected }); } catch (e) { fail(e); b.disabled = false; }
      }) : opt('bind-wallet', B.wallet, window.ethereum ? G.walletHint : G.noWallet, !window.ethereum, byWallet), el('p', { class: 'hint' }, B.note));
    pick();
    const sh = sheetOf(B.t, body);
  }
  function needLogin(then) { me().then(a => a ? then(a) : openLogin(then)); }
  async function logout() { try { await api('POST', '/auth/logout'); } catch (e) { } store.del('session'); session.account = null; meP = null; dropRecords(); toast(S.loggedOut); paintAccount(); }

  /* 举报 */
  /* 收藏或取消收藏一位代购；交回现在是否收藏 */
  const agentSaved = a => store.get('agents', []).includes(a);
  function toggleAgent(address, after) {
    let f = store.get('agents', []); const on = !f.includes(address);
    f = on ? [address].concat(f) : f.filter(x => x !== address); store.set('agents', f);
    toast(on ? S.favOn : S.favOff);
    if (session.token) api(on ? 'PUT' : 'DELETE', '/me/agents/' + address).then(r => { store.set('agents', r.agents); if (REC) REC.agents = r.agents; },
      () => { store.set('agents', on ? f.filter(x => x !== address) : [address].concat(f)); toast(S.netErr); if (after) after(); });
    return on;
  }
  function openReport(kind, target) {
    needLogin(() => {
      let reason = 'prohibited';
      const note = el('textarea', { class: 'ta sm', placeholder: S.reportNote, maxlength: 500, 'aria-label': S.reportNote });
      const opts = el('div', { class: 'radios' }, ['prohibited', 'mismatch', 'scam', 'other'].map(k => el('label', { class: 'radio' }, el('input', { type: 'radio', name: 'rp', value: k, checked: k === reason, onchange: () => { reason = k; } }), S['rp_' + k])));
      const go = el('button', { type: 'button', class: 'btn primary', onclick: async () => { go.disabled = true; try { await api('POST', '/reports', { kind, target, reason, note: note.value.trim() || undefined }); sh.close(); toast(S.reported); } catch (e) { go.disabled = false; say(e); } } }, S.report);
      const sh = sheetOf(S.reportT, el('div', { class: 'form' }, opts, note), go);
    });
  }

  /* ---------- 发给 AI 助手 ----------
     手机上打开系统的分享菜单，由人选他自己的 AI；没有分享菜单的复制好，粘贴过去。
     packs 是要一起交的商品包（隐私报价：拿到链接的人都能下载，所以只交文件）。
     交回真：发出去了或复制好了；假：人取消了 */
  async function toAI(text, packs) {
    const app = window.AkhuzanApp, share = isMobile && navigator.share ? d => navigator.share(d) : null;
    if (packs && packs.length) {
      const files = packs.map(p => new File([p.blob], p.name, { type: 'application/zip' }));
      if (share && navigator.canShare && navigator.canShare({ files })) try { await share({ text, files }); return true; } catch (e) { if (e.name === 'AbortError') return false; }
      const ok = await copyText(text); await savePacks(packs); if (ok) toast(S.toai.filed); return ok;
    }
    if (app && app.share) { app.share(text); return true; }
    if (share) try { await share({ text }); return true; } catch (e) { if (e.name === 'AbortError') return false; }
    const ok = await copyText(text); if (ok) toast(S.toai.copied); return ok;
  }
  async function savePacks(packs) {
    for (const p of packs) { const a = el('a', { href: URL.createObjectURL(p.blob), download: p.name }); document.body.append(a); a.click(); a.remove(); if (packs.length > 1) await new Promise(r => setTimeout(r, 400)); }
  }
  /* 一件事写成给 AI 的文字，随即发出。样张里的商品与订单在链上没有，锁着交易时付款链接不外给 */
  function sendAI(kind, params, packs) {
    if (kind === 'buy' && locked()) { toast(S.locked); return Promise.resolve(false); }
    if (CAT && CAT.sample && !['deploy', 'desk'].includes(kind)) { toast(kind === 'buy' ? S.samplePay : S.sampleOpen); return Promise.resolve(false); }
    const own = kind === 'buy' && kept.get('refund');
    return window.AM.toAI(window.PROMPTS.make(kind, DL, Object.assign({}, params, own && isAddr(own) ? { refund: own } : {})), packs);
  }
  /* 要收货地址的：实物商品，以及代购报价（报价不进目录，一律当实物） */
  const needsAddr = (it, quote) => it ? it.delivery !== 'digital' : quote !== 'digital';
  /* 贴在主键旁边的一枚；cls 另加样式。地方窄的只写「AI」 */
  const aiKey = (onclick, cls) => el('button', { class: 'pk ai' + (cls ? ' ' + cls : ''), type: 'button', title: S.toai.k, 'aria-label': S.toai.k, onclick }, el('span', { class: 'full' }, S.toai.k), el('span', { class: 'brief' }, 'AI'));

  /* ---------- 顶栏：账号、未读、手机页签、回到顶部、搜索联想 ---------- */
  function paintAccount() {
    const a = session.account, slot = $('.nav .acct');
    if (slot) { slot.replaceChildren(a ? avatarOf(myProfile(a)) : icon('me'), el('span', {}, S.acctMenu)); slot.classList.toggle('in', !!a); }
    /* 「我的账户」下的小菜单：订单排第一，看订单不必登录 */
    const menu = $('.acctmenu');
    if (menu) {
      const link = (href, label) => el('a', { href }, label);
      menu.replaceChildren(...[
        a ? el('div', { class: 'hd' }, myProfile(a).nickname) : null,
        link('orders.html', S.mOrders), link('me.html#fav', S.favT), link('me.html#seen', S.seenT), window.AM.ai ? link('connect-ai.html', window.AM.ai.T.t) : null, link('me.html#account', S.mSettings),
        el('hr'),
        a ? el('button', { type: 'button', onclick: () => logout().then(() => location.reload()) }, S.logout)
          : el('button', { type: 'button', onclick: () => openLogin() }, S.login)].filter(Boolean));
    }
    document.dispatchEvent(new CustomEvent('am:account'));
  }
  async function paintUnread() {
    if (!session.token) return $$('.unread:not([data-own])').forEach(x => { x.hidden = true; });
    /* 未读按区分：这一区的数字标在「消息」上，另一区有未读时开关上亮一个点 */
    try {
      const u = await api('GET', '/unread'), mine = u[ZONE] || 0, other = ZONE === 'seller' ? 'buyer' : 'seller';
      $$('.unread:not([data-own])').forEach(x => { x.hidden = !mine; x.textContent = mine > 99 ? '99+' : String(mine); });
      $$('.zdot').forEach(x => { x.hidden = !(x.dataset.z === other && u[other] > 0); });
    } catch (e) { }
  }
  function chrome() {
    /* 滚动页面不改数字框里的数 */
    document.addEventListener('wheel', () => { const a = document.activeElement; if (a && a.type === 'number') a.blur(); }, { passive: true });
    const top = $('.top');
    if (top) addEventListener('scroll', () => {
      top.classList.toggle('scrolled', scrollY > 4);
      /* 小节导航贴到顶栏下面时，两条并成一整块实底：中间不透出滚过去的内容，也不留分隔线 */
      const nav = $('.subnav:not(.static)');
      document.body.classList.toggle('navstuck', !!nav && nav.getBoundingClientRect().top <= top.getBoundingClientRect().bottom + 1);
    }, { passive: true });
    const tb = $('.tabbar');
    if (tb) {
      const cur = ZONE === 'seller' ? { seller: 'wants', want: 'wants', sitems: 'shop', sell: 'shop', sagent: 'agent', sorders: 'orders', parcels: 'orders', messages: 'messages', sshop: 'shop' }[PAGE]
        : { feed: 'feed', agents: 'agents', agent: 'agents', request: 'agents', category: 'category', list: 'category', item: 'category', shop: 'category', messages: 'messages', orders: 'me', parcels: 'me', me: 'me', wants: 'me', mywants: 'me', wantnew: 'me', connectai: 'me' }[PAGE];
      const tab = (href, k, ic, label, badge) => el('a', { href, class: cur === k ? 'on' : '' }, el('span', { class: 'ti' }, icon(ic), badge ? el('i', { class: 'unread', hidden: true }) : null), el('span', {}, label));
      if (ZONE === 'seller') tb.replaceChildren(tab('seller.html', 'wants', 'want', S.zWants), tab('seller-agent.html', 'agent', 'link', S.ag.nav), tab('seller-orders.html', 'orders', 'orders', B.tOrders), tab('seller-messages.html', 'messages', 'chat', B.tMsgs, true), tab('seller-shop.html', 'shop', 'me', B.tMe));
      else tb.replaceChildren(tab('index.html', 'feed', 'home', B.tFeed), tab('agents.html', 'agents', 'link', S.ag.nav), tab('category.html', 'category', 'grid', S.zItems), tab('messages.html', 'messages', 'chat', B.tMsgs, true), tab('me.html', 'me', 'me', B.tMe));
    }
    /* 语言菜单：换语言时留在同一页、同一处 */
    const lg = $('.langsw'); if (lg) { lg.addEventListener('click', e => { const a = e.target.closest('a'); if (a) { a.href = a.getAttribute('href').split(/[?#]/)[0] + location.search + location.hash; } }); document.addEventListener('click', e => { if (lg.open && !lg.contains(e.target)) lg.open = false; }); lg.addEventListener('keydown', e => { if (e.key === 'Escape') { lg.open = false; $('summary', lg).focus(); } }); }
    const tt = el('button', { class: 'totop', type: 'button', 'aria-label': S.top, title: S.top, html: ICON.upc, onclick: () => scrollTo({ top: 0, behavior: 'smooth' }) });
    document.body.append(tt); yieldTo(tt);
    document.addEventListener('touchstart', () => { }, { passive: true }); /* 有了它，苹果手机的 Safari 才认「按着」的样式 */
    addEventListener('scroll', () => tt.classList.toggle('on', scrollY > 1400), { passive: true });
    me().then(() => { paintAccount(); paintUnread(); });
    setInterval(() => { if (!document.hidden) paintUnread(); }, 60000);
  }
  function searchBox() {
    const f = $('.search'); if (!f) return;
    const inp = $('input', f), box = $('.suggest', f);
    if (PAGE === 'list' && qs.get('q')) inp.value = qs.get('q');
    let rows = [], cur = -1, sgSeq = 0, sgTimer;
    const remember = q => { const r = store.get('qs', []).filter(x => x !== q); r.unshift(q); store.set('qs', r.slice(0, 8)); };
    f.addEventListener('submit', e => { e.preventDefault(); if (cur >= 0 && rows[cur]) { rows[cur].click(); return; } const q = inp.value.trim(); if (!q) return; remember(q); location.href = 'list.html?q=' + encodeURIComponent(q); });
    function draw() {
      const q = inp.value.trim(); cur = -1;
      const parts = [];
      if (!q) {
        const r = store.get('qs', []);
        if (r.length) parts.push(el('div', { class: 'sg-h' }, el('span', {}, S.recent), el('button', { type: 'button', onmousedown: e => { e.preventDefault(); store.set('qs', []); draw(); } }, S.clear)),
          el('div', { class: 'sg-chips' }, r.map(x => el('a', { href: 'list.html?q=' + encodeURIComponent(x), class: 'chip' }, x))));
      } else if (CAT) {
        const ql = q.toLowerCase(), subs = [];
        for (const c of CAT.categories) { if (c.label.toLowerCase().includes(ql)) subs.push([c, null]); for (const s of c.subs) if (s.label.toLowerCase().includes(ql)) subs.push([c, s]); }
        subs.slice(0, 3).forEach(([c, s]) => parts.push(el('a', { class: 'sg-row', href: `list.html?c=${c.id}` + (s ? `&s=${s.id}` : '') }, el('span', { class: 'ic', html: catIcon(c.id) }), el('span', {}, s ? `${c.label} › ${s.label}` : c.label))));
        CAT.sellers.filter(s => shopOf(s).nickname.toLowerCase().includes(ql)).slice(0, 2).forEach(s => parts.push(el('a', { class: 'sg-row', href: 'shop.html?s=' + s.address }, icon('shop'), el('span', {}, shopOf(s).nickname))));
        /* 商品一段由服务器按搜索词给：停手 0.15 秒再问，问的时候又打了字的那一次作废 */
        const mine = ++sgSeq;
        clearTimeout(sgTimer);
        sgTimer = setTimeout(async () => {
          const hits = await ranked(screen(CAT.items).keep, { query: q, quiet: true });
          if (mine !== sgSeq || inp.value.trim() !== q) return;
          hits.slice(0, 6).forEach(it => box.append(el('a', { class: 'sg-row', href: 'item.html?id=' + it.id }, icon('search'), el('span', {}, L(it, 'title')))));
          box.hidden = !box.children.length; rows = $$('a.sg-row', box);
        }, 150);
      }
      box.replaceChildren(...parts); box.hidden = !parts.length;
      rows = $$('a.sg-row', box);
    }
    inp.addEventListener('focus', () => { loadCatalog().then(draw, () => { }); draw(); });
    inp.addEventListener('input', draw);
    inp.addEventListener('blur', () => setTimeout(() => { box.hidden = true; }, 150));
    inp.addEventListener('keydown', e => {
      if (e.key === 'Escape') { box.hidden = true; inp.blur(); }
      if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && rows.length) { e.preventDefault(); cur = (cur + (e.key === 'ArrowDown' ? 1 : -1) + rows.length) % rows.length; rows.forEach((r, i) => r.classList.toggle('on', i === cur)); }
    });
    addEventListener('keydown', e => { if (e.key === '/' && !/INPUT|TEXTAREA|SELECT/.test(document.activeElement.tagName)) { e.preventDefault(); inp.focus(); } });
  }

  /* ---------- 排序：次序由服务器照公开的排序代码算（/api/rank，输入是公开目录与账号的记录）。
     账号选了「自定义排序（本机）」并在这台设备上填了代码时，推荐流改由那段代码在本机算 ---------- */
  function logEvent(it, w) {
    if (session.token && !rankLocal()) {
      if (w === 1) { const s = store.get('seen', []).filter(x => x !== it.id); s.unshift(it.id); store.set('seen', s.slice(0, 60)); }
      api('POST', '/me/records/event', { id: it.id, w }).catch(() => { });
      return;
    }
    const h = store.get('hist', []); h.push({ c: it.category, b: it.sub, s: it.seller, t: Date.now(), w }); store.set('hist', h.slice(-200));
    if (w === 1) { const s = store.get('seen', []).filter(x => x !== it.id); s.unshift(it.id); store.set('seen', s.slice(0, 60)); }
  }
  /* 给服务器的那一小部分商品（items 就是整个目录时不必列号） */
  const idsOf = items => items.length === CAT.items.length ? undefined : items.map(i => i.id);
  async function ranked(items, o = {}) {
    if (!items.length) return [];
    const by = new Map(items.map(i => [i.id, i]));
    try {
      const r = await api('POST', '/rank', { ids: idsOf(items), mode: o.mode || 'local', query: o.query || '', lang: LANG });
      return r.ids.map(id => by.get(id)).filter(Boolean);
    } catch (e) { if (!o.quiet) toast(S.netErr); return o.query ? [] : items; }
  }
  async function similarTo(item, items, n) {
    items = screen(items).keep;
    if (!items.length) return [];
    const by = new Map(items.map(i => [i.id, i]));
    try { return (await api('POST', '/rank/similar', { id: item.id, ids: idsOf(items), n, lang: LANG })).ids.map(id => by.get(id)).filter(Boolean); }
    catch (e) { return []; }
  }
  /* 自定义排序代码在隔离的 Worker 里跑(rank-sandbox.js：没有网络，读不到页面与本机存储)；它收到的是目录条目的精简形与本机的浏览记录 */
  const slim = it => ({ id: it.id, seller: it.seller, category: it.category, sub: it.sub, price: Number(it.price), postedAt: it.postedAt, title: L(it, 'title'), words: [catName(it.category), subName(it.category, it.sub), shopOf(sellerOf(it)).nickname, it.title].join(' ') });
  const ctxOf = o => Object.assign({ mode: 'local', hist: store.get('hist', []), now: Date.now(), day: new Date().toISOString().slice(0, 10), query: '' }, o);
  let sandboxOk;
  async function sandboxReady() {
    if (sandboxOk == null) { try { const r = await fetch(ROOT + 'rank-sandbox.js', { method: 'HEAD', cache: 'no-store' }); sandboxOk = r.ok && /connect-src 'none'/.test(r.headers.get('content-security-policy') || ''); } catch (e) { sandboxOk = false; } }
    return sandboxOk;
  }
  function runCustom(code, items, o) {
    return new Promise((res, rej) => {
      let w; const end = (f, v) => { clearTimeout(tm); if (w) w.terminate(); f(v); };
      const tm = setTimeout(() => end(rej, new Error('timeout')), 2000);
      try { w = new Worker(ROOT + 'rank-sandbox.js'); } catch (e) { return end(rej, e); }
      w.onmessage = e => e.data && e.data.ok ? end(res, e.data.ids) : end(rej, new Error((e.data && e.data.error) || 'bad'));
      w.onerror = e => end(rej, e);
      w.postMessage({ code, items: items.map(slim), ctx: ctxOf(o) });
    });
  }
  /* 页面用的排序入口。自定义排序开着、这台设备上填了代码、又是推荐模式时，先由服务器按搜索词筛出商品，再交给那段代码排；
     代码出错或两秒没交回，用服务器给的次序 */
  async function order(items, o = {}) {
    /* 先过我的规则（o.all 时不过：正在看的就是某一家店铺），藏起来几件记在交回的那一列上，画的时候说明 */
    if (!o.all && session.token) await syncRecords(); /* 所在地以账号里的为准 */
    /* 搜索：先按词找到，再分寄得到与寄不到，写出的件数就是搜到的那些里的 */
    if (o.query && !o.all) { const s = screen(await orderOf(items, o)), n = window.AM.gd.nearBy(s.keep); n.keep.hidden = s.hidden; n.keep.far = n.far; return n.keep; }
    const sc = o.all ? { keep: items, hidden: 0 } : screen(items);
    const at = o.all ? { keep: sc.keep, far: 0 } : window.AM.gd.nearBy(sc.keep);
    const out = await orderOf(at.keep, o);
    out.hidden = sc.hidden; out.far = at.far;
    return out;
  }
  async function orderOf(items, o) {
    const code = store.get('rankCode', '');
    if (rankLocal() && code && (!o.mode || o.mode === 'local') && await sandboxReady()) {
      try {
        const pool = o.query ? await ranked(items, o) : items;
        const ids = await runCustom(code, pool, o);
        const by = new Map(pool.map(i => [i.id, i])), out = [];
        for (const id of ids) if (by.has(id)) { out.push(by.get(id)); by.delete(id); }
        return out.concat([...by.values()]);
      } catch (e) { }
    }
    return ranked(items, o);
  }

  /* ---------- 商品卡片：图在上、占得不多，下面几行字说价格、交付、发货、网络与店铺的底子。一次画一批，滚到底再画下一批 ---------- */
  function card(it) {
    const s_ = sellerOf(it), sp = shopOf(s_), im = it.images[0], favs = store.get('fav', []), ph = it.phases[0], at = window.AM.pl.region.get(), span = (at && window.AM.gd.spanAt(it, at)) || priceSpan(it);
    const fav = el('button', { class: 'fav' + (favs.includes(it.id) ? ' on' : ''), type: 'button', 'aria-label': S.fav, 'aria-pressed': favs.includes(it.id), html: ICON.heart, onclick: e => { e.preventDefault(); e.stopPropagation(); toggleFav(it, fav); } });
    const left_ = stockLeft(it), lim = soldOut(it) ? el('span', { class: 'lim out' }, S.soldOut) : left_ != null && left_ <= 5 ? el('span', { class: 'lim' }, S.left(left_)) : null;
    const how = [staged(it) ? `${S.phases(it.phases.length)}${S.sep}${S.firstIn(dur(ph.deliveryWindow))}` : ph.deliveryWindow ? S.deliverIn(dur(ph.deliveryWindow)) : null,
      at && window.AM.gd.reach(it, at) === 'ask' ? window.AM.gd.T.askFirst : null,
      it.delivery === 'digital' ? S.digital : it.ship ? S.ag.sc.abroad : it.source ? S.ag.sc.home : it.shipFrom ? S.fromCity(placeName(it.shipFrom)) : null].filter(Boolean);
    const nets = (it.chains || []).map(netShort).join(S.comma);
    const dep = it.chains ? depositAny(it) : null, nd = s_ && s_.disputes ? s_.disputes.length : 0;
    const base = s_ ? [s_.completed ? S.doneN(s_.completed) : null, s_.completed || nd ? (nd ? S.disputesN(nd) : S.noDisputes) : null].filter(Boolean) : [];
    return el('a', { class: 'card rise', href: 'item.html?id=' + it.id },
      el('div', { class: 'ph' }, im ? el('img', { src: im.url || img(im, 480), alt: '', loading: 'lazy', decoding: 'async', width: im.w, height: im.h }) : null, asrBadge(it)),
      el('div', { class: 'body' },
        el('h3', {}, L(it, 'title')),
        el('div', { class: 'pr' }, el('div', { class: 'price' }, el('b', {}, Number(span.from) ? num(span.from) : '—'), el('small', {}, span.to !== span.from ? S.priceFrom : 'USDC')), fav),
        el('div', { class: 'terms' }, how.join(S.sep)),
        nets || lim ? el('div', { class: 'terms' }, nets + (nets && lim ? '\u00a0· ' : ''), lim) : null,
        el('div', { class: 'who' }, el('b', {}, sp.nickname)),
        base.length || dep != null ? el('div', { class: 'who' }, base.join(S.sep), base.length && dep != null ? S.sep : null, dep == null ? null : el('span', { class: dep ? '' : 'short' }, dep ? S.depOk : S.depShort)) : null,
        verdictTag(sellerShort(it.seller))));
  }
  function toggleFav(it, btn) {
    let f = store.get('fav', []); const on = !f.includes(it.id);
    f = on ? [it.id].concat(f) : f.filter(x => x !== it.id); store.set('fav', f);
    const paint = v => { if (btn) { btn.classList.toggle('on', v); btn.setAttribute('aria-pressed', v); } };
    paint(on);
    toast(on ? S.favOn : S.favOff);
    if (session.token) {
      /* 账号的收藏记在服务器上（收藏那一下的记录也由它写）；没记成就退回去并说明 */
      api(on ? 'PUT' : 'DELETE', '/me/fav/' + encodeURIComponent(it.id)).then(r => { store.set('fav', r.fav); if (REC) REC.fav = r.fav; },
        () => { store.set('fav', on ? f.filter(x => x !== it.id) : [it.id].concat(f)); paint(!on); toast(S.netErr); });
      if (on && rankLocal()) logEvent(it, 3);
    } else if (on) logEvent(it, 3);
    return on;
  }
  const BATCH = 40;
  /* host 是 .feed：一行几件由样式按宽度定 */
  function feedInto(host, items) {
    host._shown = 0;
    host._more = () => {
      const from = host._shown, to = Math.min(items.length, from + BATCH);
      for (let i = from; i < to; i++) { const c = card(items[i]); c.style.animationDelay = Math.min(i - from, 12) * 20 + 'ms'; host.append(c); }
      host._shown = to;
      if (host._sent) host._sent.hidden = to >= items.length;
    };
    const note = rulesNote(items.hidden || 0), near = window.AM.gd.nearNote(items.far || 0);
    host.replaceChildren(...[near, note].filter(Boolean));
    host._more();
  }
  function skeleton(host, n = 10) {
    host.replaceChildren(...Array.from({ length: n }, () => el('div', { class: 'card sk' }, el('div', { class: 'ph' }), el('div', { class: 'body' }, el('i'), el('i', { class: 's' })))));
  }

  /* 付款：安卓与电脑打开 Eravon；站点是合规的 https 地址时用调起形，付完回到 paid.html */
  /* 付完回跳时带回这个只存在本机的随机数：别人做的回跳链接没有它，记不进本机订单 */
  function payToken() {
    let t = store.get('payToken', '');
    if (!/^[0-9a-f]{32}$/.test(t)) { t = Array.from(crypto.getRandomValues(new Uint8Array(16)), b => b.toString(16).padStart(2, '0')).join(''); store.set('payToken', t); }
    return t;
  }
  /* count 大于 1 时在调起链接上带件数（&n=）：Eravon 照它一单接一单地下；不认这一项的旧版只下一单 */
  /* ship：这件要不要寄送（&ship=1、&ship=0），Eravon 凭它提醒买家发收货地址，或收起那一键 */
  /* 内部锁：服务器配置 trading = false 时本站是预览版，不给任何付款入口。读不到配置也当作锁着 */
  const locked = () => CONF.trading !== true;
  function payHref(link, itemId, count, ship) {
    if (locked()) return null; /* 预览版：任何付款入口都没有去处 */
    const e = link.split('?e=')[1], n = (count > 1 ? '&n=' + count : '') + (ship == null ? '' : ship ? '&ship=1' : '&ship=0');
    const back = `${location.origin}${location.pathname.replace(/[^/]*$/, '')}paid.html?id=${encodeURIComponent(itemId)}&t=${payToken()}`;
    const u = new URL(back);
    const okHost = u.protocol === 'https:' && u.hostname.split('.').length >= 2 && /^[a-z]/i.test(u.hostname.split('.').pop()) && back.length <= 2048;
    if (!okHost) return n ? `eravon://launch?e=${e}${n}` : link;
    const b64 = btoa(back).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
    return `eravon://launch?e=${e}&back=${b64}${n}`;
  }

  /* 安卓应用发起的登录、证明与付款，回跳却开在了浏览器里（系统没把网站链接交给应用）：给一枚回到应用的键，整条地址原样带过去。
     应用发布之前（服务器没配证书指纹）不给：点了没有去处 */
  const appKey = () => {
    if (!isAndroid || window.AkhuzanApp) return null;
    const a = el('a', { class: 'btn primary', id: 'to-app', hidden: !CONF.app, href: `intent://open${location.pathname}${location.search}#Intent;scheme=akhuzanmarket;package=xyz.akhuzanmarket.app;end` }, S.inApp);
    if (CONF.app === undefined) api('GET', '/config').then(c => { CONF = Object.assign({}, CONF, c); a.hidden = !CONF.app; }, () => { });
    return a;
  };

  /* 圣山契约行会的网站，本站的六种语言它都有 */
  const GUILD_SITE = 'https://akhuzan.xyz/' + (LANG === 'zh' ? '' : LANG + '/');
  /* ---------- 下拉选择：全站自己的一份，系统的选项框不出现 ----------
     <select> 照常写、照常读写 value、照常发 change；放进页面的那一刻由这里换成一枚按键，
     点开是自己的单子：电脑上贴着按键，手机上从底下升起。选项多的带搜索。 */
  const optionsOf = sel => [...sel.options].filter(o => !o.hidden && !o.disabled);
  function dressSelect(sel) {
    if (sel._btn) { if (sel._btn.previousSibling !== sel) sel.after(sel._btn); return; }
    const lab = () => sel.getAttribute('aria-label') || (sel.id && ($(`label[for="${sel.id}"]`) || {}).textContent) || (sel.closest('label') && ($('span', sel.closest('label')) || {}).textContent) || '';
    const txt = el('span', { class: 'st', dir: 'auto' }), b = el('button', { type: 'button', 'aria-haspopup': 'listbox', 'aria-expanded': 'false', onclick: e => { e.preventDefault(); e.stopPropagation(); openOptions(sel, b, lab()); } }, txt);
    const paint = () => { const o = sel.selectedOptions[0], w = o ? o.textContent : ''; if (txt.textContent !== w) txt.textContent = w; b.className = sel.className.replace(/\s*\bselx\b/, '') + ' selb' + (o && !o.value ? ' unset' : ''); b.disabled = sel.disabled; b.hidden = sel.hidden; const l = lab().trim(); b.setAttribute('aria-label', l ? `${l} ${w}` : w); if (sel.id) b.dataset.for = sel.id; };
    b.addEventListener('keydown', e => { if (['ArrowDown', 'ArrowUp'].includes(e.key)) { e.preventDefault(); b.click(); } });
    for (const k of ['value', 'selectedIndex']) { const d = Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, k); Object.defineProperty(sel, k, { configurable: true, get() { return d.get.call(this); }, set(v) { d.set.call(this, v); paint(); } }); }
    sel.focus = o => b.focus(o); sel.scrollIntoView = o => b.scrollIntoView(o);
    sel._btn = b; sel._paint = paint; sel.classList.add('selx'); sel.tabIndex = -1; sel.after(b); paint();
    sel.addEventListener('change', paint); new MutationObserver(paint).observe(sel, { childList: true, subtree: true, characterData: true, attributes: true, attributeFilter: ['class', 'disabled', 'hidden', 'aria-label', 'selected'] });
  }
  /* 选项单与日历的外壳：电脑上贴着按键，手机上从底下升起；点别处、滚动、Esc 都收起。交回是不是手机的样子 */
  function float(b, title, pop, keys) {
    const phone = matchMedia('(max-width:720px)').matches; let sh = null, up = false, r;
    const away = e => { if (!pop.contains(e.target) && !b.contains(e.target)) shut(); }, moved = e => { if (!pop.contains(e.target)) shut(); };
    const shut = float.shut = () => { if (float.of !== b) return; float.of = null; b.setAttribute('aria-expanded', 'false'); document.removeEventListener('keydown', keys, true); document.removeEventListener('pointerdown', away, true); removeEventListener('scroll', moved, true); removeEventListener('resize', shut); if (sh) sh.close(); else pop.remove(); };
    float.of = b; b.setAttribute('aria-expanded', 'true'); document.addEventListener('keydown', keys, true);
    if (phone) { sh = sheetOf(title.trim(), pop); sh.mask.classList.add('optsheet'); sh.mask.addEventListener('click', e => { if (e.target === sh.mask || e.target.closest('header .x')) shut(); }); return true; }
    document.body.append(pop); r = b.getBoundingClientRect(); const below = innerHeight - r.bottom - 14, above = r.top - 14, w = Math.max(r.width, Math.min(pop.offsetWidth, innerWidth - 24)); up = below < Math.min(pop.scrollHeight, 300) && above > below;
    if (!pop.classList.contains('cal')) pop.style.minWidth = r.width + 'px'; pop.style.maxHeight = Math.min(380, up ? above : below) + 'px'; pop.style.left = Math.max(12, Math.min(document.dir === 'rtl' ? r.right - w : r.left, innerWidth - w - 12)) + 'px'; pop.style[up ? 'bottom' : 'top'] = (up ? innerHeight - r.top + 6 : r.bottom + 6) + 'px';
    document.addEventListener('pointerdown', away, true); addEventListener('scroll', moved, true); addEventListener('resize', shut); return false;
  }
  /* 已经开着的先收起；开着的就是这一枚，点它即收 */
  float.again = b => { const was = float.of; if (was) float.shut(); return was === b; };

  /* ---------- 日历：<input type="date"> 照常写，值照旧是 2026-12-30，点开是自己的一页月历 ---------- */
  const dayOf = v => { const m = /^(\d{4})-(\d\d)-(\d\d)$/.exec(v || ''); return m ? new Date(Date.UTC(+m[1], m[2] - 1, +m[3])) : null; }, isoDay = d => d.toISOString().slice(0, 10);
  const inUTC = o => new Intl.DateTimeFormat(LOC, Object.assign({ timeZone: 'UTC' }, o));
  function dressDate(inp) {
    if (inp._btn) { if (inp._btn.previousSibling !== inp) inp.after(inp._btn); return; }
    const lab = () => inp.getAttribute('aria-label') || (inp.id && ($(`label[for="${inp.id}"]`) || {}).textContent) || '', txt = el('span', { class: 'st' });
    const b = el('button', { type: 'button', 'aria-haspopup': 'dialog', 'aria-expanded': 'false', onclick: e => { e.preventDefault(); e.stopPropagation(); openMonth(inp, b, lab()); } }, txt, icon('cal', 16));
    const paint = () => { const d = dayOf(inp.value), w = d ? inUTC({ dateStyle: 'medium' }).format(d) : ''; txt.textContent = w; b.className = inp.className.replace(/\s*\bselx\b/, '') + ' selb dateb'; b.disabled = inp.disabled; b.setAttribute('aria-label', `${lab().trim()} ${w}`.trim()); if (inp.id) b.dataset.for = inp.id; };
    const d = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value'); Object.defineProperty(inp, 'value', { configurable: true, get() { return d.get.call(this); }, set(v) { d.set.call(this, v); paint(); } });
    inp.focus = o => b.focus(o); inp.scrollIntoView = o => b.scrollIntoView(o); inp._btn = b; inp.classList.add('selx'); inp.tabIndex = -1; inp.after(b); paint(); inp.addEventListener('change', paint);
    new MutationObserver(paint).observe(inp, { attributes: true, attributeFilter: ['class', 'disabled', 'aria-label', 'value'] });
  }
  function openMonth(inp, b, title) {
    if (float.again(b)) return;
    const now = new Date(Date.now() - new Date().getTimezoneOffset() * 6e4), today = isoDay(now), ok = v => (!inp.min || v >= inp.min) && (!inp.max || v <= inp.max);
    let first = 1; try { const l = new Intl.Locale(LOC), w = l.getWeekInfo ? l.getWeekInfo() : l.weekInfo; if (w) first = w.firstDay % 7; } catch (e) { } if (LANG === 'zh') first = 1;
    let at = dayOf(inp.value) || dayOf(today); const pop = el('div', { class: 'optpop cal', role: 'dialog', 'aria-label': title });
    const add = (d, n) => new Date(d.getTime() + n * 864e5), month = n => { const y = at.getUTCFullYear(), m = at.getUTCMonth() + n, last = new Date(Date.UTC(y, m + 1, 0)).getUTCDate(); at = new Date(Date.UTC(y, m, Math.min(at.getUTCDate(), last))); draw(); };
    const take = v => { if (!ok(v)) return; const was = inp.value; float.shut(); if (v !== was) { inp.value = v; for (const t of ['input', 'change']) inp.dispatchEvent(new Event(t, { bubbles: true })); } b.focus({ preventScroll: true }); };
    const step = (n, i, l) => el('button', { type: 'button', class: 'iconbtn', 'aria-label': l, title: l, html: ICON[i], 'data-step': n, onclick: () => month(n) });
    function draw() {
      const y = at.getUTCFullYear(), m = at.getUTCMonth(), one = new Date(Date.UTC(y, m, 1)), lead = (one.getUTCDay() - first + 7) % 7, from = add(one, -lead), cells = Math.ceil((lead + new Date(Date.UTC(y, m + 1, 0)).getUTCDate()) / 7) * 7, wd = inUTC({ weekday: 'narrow' }), long = inUTC({ dateStyle: 'full' });
      pop.replaceChildren(el('div', { class: 'calh' }, step(-1, 'left', S.calPrev), el('b', { 'aria-live': 'polite' }, inUTC({ year: 'numeric', month: 'long' }).format(one)), step(1, 'right', S.calNext)),
        el('div', { class: 'calg' }, Array.from({ length: 7 }, (_, i) => el('span', { class: 'calw', 'aria-hidden': 'true' }, wd.format(add(from, i)))),
          Array.from({ length: cells }, (_, i) => { const d = add(from, i), v = isoDay(d); return el('button', { type: 'button', tabindex: -1, class: 'cald' + (d.getUTCMonth() !== m ? ' off' : '') + (v === today ? ' now' : '') + (v === inp.value ? ' on' : '') + (v === isoDay(at) ? ' at' : ''), 'data-d': v, 'aria-label': long.format(d), 'aria-pressed': v === inp.value, disabled: !ok(v), onclick: () => take(v) }, num(d.getUTCDate())); })));
    }
    const keys = e => {
      const side = document.dir === 'rtl' ? -1 : 1, n = { ArrowLeft: -side, ArrowRight: side, ArrowUp: -7, ArrowDown: 7 }[e.key];
      if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); float.shut(); b.focus({ preventScroll: true }); }
      else if (n) { e.preventDefault(); at = add(at, n); draw(); }
      else if (e.key === 'PageUp' || e.key === 'PageDown') { e.preventDefault(); month(e.key === 'PageUp' ? -1 : 1); }
      else if (e.key === 'Enter' && !(e.target.closest && e.target.closest('[data-step]'))) { e.preventDefault(); take(isoDay(at)); }
      else if (e.key === 'Tab') float.shut();
    };
    draw(); float(b, title, pop, keys);
  }
  function openOptions(sel, b, title) {
    if (float.again(b)) return;
    const all = optionsOf(sel), many = all.length > 12;
    const list = el('div', { class: 'optlist', role: 'listbox', 'aria-label': title, tabindex: -1 }), q = many ? el('input', { type: 'search', placeholder: S.findT, 'aria-label': S.findT, autocomplete: 'off', spellcheck: 'false' }) : null;
    let rows = [], at = -1;
    const go = i => { if (!rows.length) return; at = (i + rows.length) % rows.length; rows.forEach((r, j) => r.classList.toggle('at', j === at)); rows[at].scrollIntoView({ block: 'nearest' }); };
    const take = o => { const was = sel.value; shut(); if (o.value !== was || !sel.selectedOptions.length) { sel.value = o.value; for (const t of ['input', 'change']) sel.dispatchEvent(new Event(t, { bubbles: true })); } b.focus({ preventScroll: true }); };
    const draw = () => {
      const k = q ? q.value.trim().toLowerCase() : ''; let grp = null; const out = []; rows = [];
      for (const o of all) {
        const g = o.parentNode.tagName === 'OPTGROUP' ? o.parentNode.label : ''; if (k && !(o.textContent + ' ' + g).toLowerCase().includes(k)) continue;
        if (g && g !== grp) out.push(el('div', { class: 'optg', role: 'presentation' }, g)); grp = g;
        const on = o.value === sel.value, r = el('button', { type: 'button', role: 'option', tabindex: -1, class: 'opt1' + (on ? ' on' : ''), 'aria-selected': on, 'data-v': o.value, onclick: () => take(o) }, el('span', { dir: 'auto' }, o.textContent), on ? icon('check', 16) : null); rows.push(r); out.push(r);
      }
      list.replaceChildren(...(out.length ? out : [el('div', { class: 'empty-s' }, S.findNone)]));
    };
    const keys = e => {
      if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); shut(); b.focus({ preventScroll: true }); }
      else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') { e.preventDefault(); go(at + (e.key === 'ArrowDown' ? 1 : -1)); }
      else if (e.key === 'Enter') { e.preventDefault(); if (rows[at]) rows[at].click(); }
      else if (e.key === 'Tab') shut();
    };
    const pop = el('div', { class: 'optpop' }, q ? el('div', { class: 'optq' }, icon('search', 17), q) : null, list), shut = () => float.shut();
    draw(); if (q) q.addEventListener('input', () => { draw(); at = -1; if (q.value) go(0); });
    const phone = float(b, title, pop, keys);
    const i = rows.findIndex(r => r.classList.contains('on')); if (i >= 0) go(i); if (q && !phone) q.focus({ preventScroll: true });
  }
  const dress = n => n.tagName === 'SELECT' ? dressSelect(n) : dressDate(n), dressAll = n => { if (n.nodeType !== 1) return; if (n.matches('select,input[type=date]')) dress(n); else if (n.firstElementChild) n.querySelectorAll('select,input[type=date]').forEach(dress); };
  dressAll(document.documentElement);
  new MutationObserver(l => { for (const m of l) { m.addedNodes.forEach(dressAll); m.removedNodes.forEach(n => { if (n._btn && !n.isConnected && n._btn.isConnected) n._btn.remove(); }); } }).observe(document.documentElement, { childList: true, subtree: true });
  document.addEventListener('click', e => { const l = e.target.closest && e.target.closest('label'), c = l && l.control; if (c && c._btn && !c._btn.contains(e.target)) { e.preventDefault(); c._btn.focus(); } });

  window.AM = { home, phoneTake, phoneCode, codeBoxes, codeText, lineageRow, $, $$, qs, B, PAGE, ROOT, LANG, EN, DL, GUILD_SITE, LOC, SORT, words, S, ICON, catIcon, el, icon, short, num, numUp, toast, store, isAddr, fmtTime, fmtDate, tzOf, sysTz, tzOffset, tzList, dur, isAndroid, isIOS, isMobile, copyText, avatarOf, crow, emptyState, segOf, sheetOf,
    loadCatalog, get CAT() { return CAT; }, get PROF() { return PROF; }, get STATE() { return STATE; }, get CONF() { return CONF; }, get PHOTOS() { return PHOTOS; },
    locked, previewUrl: () => CONF.previewUrl || '', transcriptSigner: () => CONF.transcriptSigner || '', L, itemOf, sellerOf, shopOf, catOf, catName, subOf, subName, chainOf, netName, netShort, prefChain, scan, netSeg, img, imgSha, staged, fundAvail, depositNeed, depositOk, depositAny, BRAND,
    evAsk, GET, platOf, platName, platformOfUrl, findLink, hostOf, asrBadge, loadAgents, rankedAgents, ccName, countries, placeName, places, shipText, scopeOf, capText, needsAddr, avatarRow, avatarBlob, chainCards, liveSub, liveOf, feeText, scopeTag, agentCard, agentSaved, toggleAgent, agentHref, agentName, agentProfile, agentRecord, pasteBox, pastedReq, get AGENTS() { return AGENTS; },
    ZONE, session, api, watch, ApiError, say, me, myProfile, shopProfile, buyerProfile, openLogin, openPassword, openBind, ownAddrs, toldAddrs, ownBuying, needLogin, logout, eravonFinish, vaultKey, vaultSave, wordsView, register, backupWords, openSteps, openCard, userOk, loginErr, openReport, toAI, sendAI, savePacks, aiKey, paintAccount, paintUnread,
    logEvent, ranked, order, similarTo, sandboxReady, runCustom, card, toggleFav, toggleFollow, syncRecords, dropRecords, rankLocal, setRankLocal, clearHistory, setTz, setRegion, setPrivate, get REC() { return REC; },
    waitFor, handTo, closeTab, depositFor, litigationFee, freshState, leftOfSet, durUp, priceSpan, tiny, rehearse, draft, kept, RULES_FORMAT, ASSURANCES, cleanRules, rulesOf, rulesOn, rulesPaused, setRules, screen, sellerShort, agentShort, rulesNote, verdictTag, toggleBlock, rulesToLink, rulesFromLink, rulesSummary, itemHidden, feedInto, skeleton, payHref, payToken, appKey, stockLeft, optionLeft, soldOut, get STOCK() { return STOCK; }, set STOCK(v) { STOCK = v; } };
  chrome(); searchBox();
})();
