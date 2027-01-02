/* 核对：浏览器直接向公共节点读链，把目录里这件商品的一条上架记录逐项对一遍。不经过本站的服务器
   (图片字节除外：图片从本站下载，算出的 SHA-256 须等于卖家发上链的那个)。规则见 spec/market.md 第三节。 */
(function () {
  'use strict';
  const POSTED = '0xca08031897382908b25024f5c37159ed851efd7da524f9c97c2c18aded6a0c50';
  const SEL = { revoked: '0xe46e3846', balanceOf: '0x70a08231', allowance: '0xdd62ed3e' };
  const hex = u8 => [...u8].map(b => b.toString(16).padStart(2, '0')).join('');
  const unhex = h => { h = h.replace(/^0x/, ''); const o = new Uint8Array(h.length / 2); for (let i = 0; i < o.length; i++) o[i] = parseInt(h.substr(i * 2, 2), 16); return o; };
  const sha256 = async u8 => '0x' + hex(new Uint8Array(await crypto.subtle.digest('SHA-256', u8)));
  const pad = a => a.toLowerCase().replace(/^0x/, '').padStart(64, '0');
  const lc = s => String(s || '').toLowerCase();

  async function rpc(url, method, params) {
    const ctl = new AbortController(), tm = setTimeout(() => ctl.abort(), 12000);
    try {
      const r = await fetch(url, { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ jsonrpc: '2.0', id: 1, method, params }), signal: ctl.signal, credentials: 'omit', referrerPolicy: 'no-referrer' });
      const j = await r.json();
      if (j.error || j.result === undefined) throw new Error('rpc');
      return j.result;
    } finally { clearTimeout(tm); }
  }
  /* 向至多两个节点各问一次。answers 是答上来的那些；两个都答了而结果不同，agree 为假 */
  async function ask(urls, method, params, norm) {
    const got = (await Promise.all(urls.slice(0, 2).map(u => rpc(u, method, params).then(v => [v], () => null)))).filter(Boolean).map(x => x[0]);
    const n = norm || JSON.stringify;
    return { answers: got, agree: got.length < 2 || n(got[0]) === n(got[1]) };
  }

  /* eravon.terms/1：恰有一行 ```eravon.terms/1，到恰为 ``` 的一行之间是一个 JSON 对象 */
  function parseTerms(md) {
    const lines = md.split('\n'), a = lines.indexOf('```eravon.terms/1');
    if (a < 0 || lines.indexOf('```eravon.terms/1', a + 1) >= 0) return null;
    const b = lines.indexOf('```', a + 1); if (b < 0) return null;
    try { const t = JSON.parse(lines.slice(a + 1, b).join('\n')); return t && t.v === 'eravon.terms/1' ? t : null; } catch (e) { return null; }
  }
  /* 商品说明拆成：第一行商品名、图片引用块、市场标记块、其余正文。读法与 Eravon(eravon-goods/refs.rs)和本站服务器相同：
     图片引用块取最后一个开头行，块内只许 page(至多一行、不含空白)与 image <64 位十六进制> <文件名>，收尾之后只许空行，否则整段当普通文字；
     市场标记块取第一行之后的第一个开头行。 */
  /* 空白字符照 Rust 的 char::is_whitespace(Unicode White_Space)，与服务器逐字一致；JS 自带的 \s 多一个 U+FEFF、少一个 U+0085 */
  const WS = '\\t\\n\\v\\f\\r \\u0085\\u00a0\\u1680\\u2000-\\u200a\\u2028\\u2029\\u202f\\u205f\\u3000';
  const RE_WS = new RegExp(`[${WS}]`), RE_L = new RegExp(`^[${WS}]+`), RE_R = new RegExp(`[${WS}]+$`);
  const rtrim = s => s.replace(RE_R, ''), trim = s => rtrim(s).replace(RE_L, '');
  function splitGoods(text) {
    const all = text.split('\n'), title = trim(all[0] || '');
    let lines = all, images = [];
    const open = all.lastIndexOf('```eravon.goods-refs/1');
    if (open >= 0) {
      let close = -1, ok = true, page = false; const got = [];
      for (let i = open + 1; i < all.length; i++) {
        const l = all[i];
        if (l === '```') { close = i; break; }
        if (l === '') continue;
        if (l.startsWith('page ')) { const r = l.slice(5); if (page || !r || RE_WS.test(r)) { ok = false; break; } page = true; }
        else if (l.startsWith('image ')) { const r = l.slice(6), sp = r.indexOf(' '); if (sp < 0 || !/^[0-9a-f]{64}$/.test(r.slice(0, sp)) || !trim(r.slice(sp + 1))) { ok = false; break; } got.push(r.slice(0, sp)); }
        else { ok = false; break; }
      }
      if (ok && close >= 0 && all.slice(close + 1).every(l => !trim(l))) { images = got; lines = rtrim(all.slice(0, open).join('\n')).split('\n'); }
    }
    const a = lines.findIndex((l, i) => i >= 1 && l === '```akhuzan.market/1');
    const b = a >= 0 ? lines.indexOf('```', a + 1) : -1;
    const keep = lines.filter((l, i) => i >= 1 && !(a >= 0 && b >= 0 && i >= a && i <= b));
    /* 标记块里的各行：键 值 */
    const block = {}; if (a >= 0 && b >= 0) for (const l of lines.slice(a + 1, b)) { const sp = l.indexOf(' '); if (sp > 0) block[l.slice(0, sp)] = l.slice(sp + 1); }
    return { title, description: trim(keep.join('\n')), images, block };
  }

  /* 交回 { checks: [{ k, ok: true|false|null, value? }], nodes }；ok 为 null 是读不到 */
  /* need：开一个案所需的押金(最小单位的 BigInt)；给了就按它判押金够不够，没给只看有没有 */
  async function item(cat, conf, it, listing, root, need, part) {
    const chain = cat.chains.find(c => c.id === listing.chain), urls = ((conf.rpc || {})[listing.chain] || []).slice(0, 2);
    const ph = it.phases[0], C = cat.contracts;
    const out = [], put = (k, ok, value) => out.push({ k, ok, value });
    const rest = from => { for (const k of ['posted', 'doc', 'terms', 'fields', 'text', 'block', 'images', 'live', 'fund'].slice(from)) put(k, null); return { checks: out, nodes: 0 }; };
    if (!urls.length) return rest(0);

    const rc = await ask(urls, 'eth_getTransactionReceipt', [listing.tx], r => JSON.stringify(r && [r.status, (r.logs || []).map(l => [lc(l.address), l.topics, l.data])]));
    if (!rc.answers.length) return rest(0);
    const nodes = rc.answers.length;
    const receipt = rc.answers[0];
    const log = rc.agree && receipt && receipt.status === '0x1' && (receipt.logs || []).find(l => lc(l.address) === C.board && l.topics.length === 4 && l.topics[0] === POSTED
      && lc(l.topics[1]) === '0x' + pad(it.seller) && lc(l.topics[2]) === lc(listing.termsHash) && lc(l.topics[3]) === lc(listing.hash));
    put('posted', !!log);
    if (!log) { rest(1); return { checks: out, nodes }; }

    const data = unhex(log.data), len = Number(BigInt('0x' + hex(data.slice(32, 64)))), doc = data.slice(64, 64 + len);
    const docOk = (await sha256(doc)) === lc(listing.hash);
    put('doc', docOk);
    let L = null; try { L = JSON.parse(new TextDecoder('utf-8', { fatal: true }).decode(doc)); } catch (e) { }
    const md = L && L.terms && typeof L.terms.inline_md === 'string' ? L.terms.inline_md : null;
    const termsOk = !!md && lc(L.terms.hash) === lc(listing.termsHash) && (await sha256(new TextEncoder().encode(md))) === lc(listing.termsHash);
    put('terms', docOk && termsOk);
    const T = termsOk ? parseTerms(md) : null;
    if (!docOk || !T) { rest(3); return { checks: out, nodes }; }

    const ladder = (T.ladder || []).map(r => r.buyerBps), tiers = ph.tiers.map(t => t.buyerBps);
    put('fields', L.v === 'eravon.listing/1' && L.chainId === listing.chain && T.chainId === listing.chain && lc(L.logic) === C.logic && lc(L.proxyCodeHash) === C.proxyCodeHash
      && lc(T.token) === chain.usdc && lc(T.sellerKey) === it.seller && lc(T.sellerFund) === lc(listing.fund) && String(T.amount) === (listing.amount || ph.amount)
      && T.deliveryWindow === ph.deliveryWindow && T.confirmWindow === ph.confirmWindow && JSON.stringify(ladder) === JSON.stringify(tiers)
      && (T.guilds || []).some(g => g.pointer === `galeed:guild:${listing.chain}:${cat.guild.address}`));
    const G = typeof T.goods_md === 'string' ? splitGoods(T.goods_md) : null;
    /* 多规格的商品：条款第一行是名称加上这一份的规格与运费，名称另写在标记块里 */
    const sold = part && part.id ? part : null;
    /* 分期商品：名称写在标记块里，第一行是「名称 · 这一期」 */
    const name = G && !sold && G.block.title;
    put('text', !!G && (name ? name === it.title && G.title === `${name} · ${ph.title}` : G.title === (sold ? sold.title : it.title)) && (!sold || G.block.title === it.title) && G.description === it.description
      && (!listing.docs || ((await sha256(new TextEncoder().encode(T.goods_md))) === listing.docs.goods && (typeof T.delivery_md === 'string' ? await sha256(new TextEncoder().encode(T.delivery_md)) : lc(T.deliveryHash)) === listing.docs.delivery)));
    /* 分类、交付方式、发货地、来源与承诺的凭证：标记块写了 delivery digital 的是数字交付，其余是实物交付；ship-from 是发货地，可以不写；
       source 一行是「平台 链接」，source-price 是平台标价，proof 是凭证（目录里按 waybill、invoice、serial、record 的次序列） */
    const B = G && G.block;
    const src = it.source || null, bs = B && B.source ? B.source.split(' ') : null;
    const srcOk = B && (bs ? !!src && bs.length === 2 && src.platform === bs[0] && src.url === bs[1] && (src.price || null) === (B['source-price'] || null) : !src);
    const want = B && B.proof ? B.proof.split(' ') : [];
    const proofOk = ['waybill', 'invoice', 'serial', 'record'].filter(k => want.includes(k)).join(' ') === (it.proofs || []).join(' ');
    const fr = sold ? sold.freight : it.freight, shipOk = !!B && (fr ? B.serves === fr.serves.join(' ') && (B.postage || '0') === fr.postage : !B.serves);
    put('block', !!B && B.category === `${it.category}/${it.sub}` && it.delivery === (B.delivery === 'digital' ? 'digital' : 'physical') && (it.shipFrom || null) === (B['ship-from'] || null) && !!srcOk && proofOk && shipOk && (B.part || null) === (sold ? sold.id : null));

    /* 图片：目录里列的每一张都须在卖家的图片引用里，且从本站下载的字节算出同一个哈希 */
    let imgOk = !!G && it.images.every(im => G.images.includes(im.sha256));
    if (imgOk) {
      try { for (const im of it.images) { const r = await fetch(root + 'img/' + im.sha256 + '.jpg', { cache: 'no-store' }); if (!r.ok || (await sha256(new Uint8Array(await r.arrayBuffer()))) !== '0x' + im.sha256) { imgOk = false; break; } } }
      catch (e) { imgOk = null; }
    }
    put('images', imgOk);

    const rv = await ask(urls, 'eth_call', [{ to: C.logic, data: SEL.revoked + pad(it.seller) + listing.termsHash.slice(2) }, 'latest']);
    const expiry = typeof T.expiry === 'number' ? T.expiry : null;
    put('live', rv.answers.length && rv.agree && expiry != null ? (BigInt(rv.answers[0]) === 0n && expiry * 1000 > Date.now()) : null);

    const [bal, alw] = await Promise.all([
      ask(urls, 'eth_call', [{ to: chain.usdc, data: SEL.balanceOf + pad(listing.fund) }, 'latest']),
      ask(urls, 'eth_call', [{ to: chain.usdc, data: SEL.allowance + pad(listing.fund) + pad(C.logic) }, 'latest'])]);
    if (bal.answers.length && alw.answers.length) { const b = BigInt(bal.answers[0]), a = BigInt(alw.answers[0]); const m = b < a ? b : a, v = Number(m) / 1e6; put('fund', need != null ? m >= need : v > 0, v); } /* 押金不够时卖家开不了案 */ else put('fund', null);
    return { checks: out, nodes };
  }

  /* 某地址的 USDC 余额(待开案订单用)；读不到交回 null */
  async function balance(cat, conf, chainId, addr) {
    const chain = cat.chains.find(c => c.id === +chainId), urls = ((conf.rpc || {})[chainId] || []);
    if (!chain || !urls.length) return null;
    const r = await ask(urls, 'eth_call', [{ to: chain.usdc, data: SEL.balanceOf + pad(addr) }, 'latest']);
    return r.answers.length ? Number(BigInt(r.answers[0])) / 1e6 : null;
  }

  /* 订单实例此刻在链上的样子，浏览器直接读，不经本站服务器。status() 的第一个值是阶段(Eravon 标准的 Phase)：
     1 已开案 2 已交付 3 争议中 4 退款 5 放款 6 和解 7 裁决 8 没有判官(辞任、没人接案、没抽到，这里分不出) 9 逾期未判；地址上还没有合约(已付款、未开案)时答的是空，记作 0，另读它的 USDC 余额。
     没开过案就了结的单，链上没有「开案」的记录，由 ended 说明：4 买家撤单，2 过了开案期限、货款已退(实例在、阶段仍是 0、款已不在)。
     两个节点答得不同时取靠后的阶段：节点只会落后，不会超前。读不到交回 null。 */
  const PHASES = [null, ['opened', null], ['delivered', null], ['disputed', null], ['closed', 'refunded'], ['closed', 'released'], ['closed', 'settled'], ['closed', 'ruled'], ['closed', 'resigned'], ['closed', 'lapsed']];
  async function order(cat, conf, chainId, addr) {
    const chain = cat.chains.find(c => c.id === +chainId), urls = ((conf.rpc || {})[chainId] || []);
    if (!chain || !urls.length) return null;
    const [st, bal] = await Promise.all([
      ask(urls, 'eth_call', [{ to: addr, data: '0x200d2ed2' }, 'latest']),
      ask(urls, 'eth_call', [{ to: chain.usdc, data: SEL.balanceOf + pad(addr) }, 'latest'])]);
    if (!st.answers.length) return null;
    const phaseOf = a => { const h = String(a).replace(/^0x/, ''); if (!h) return 0; if (h.length < 64 * 16) return null; const n = Number(BigInt('0x' + h.slice(0, 64))); return n >= 0 && n <= 9 ? n : null; };
    const ps = st.answers.map(phaseOf); if (ps.some(p => p == null)) return null;
    const phase = Math.max(...ps), p = PHASES[phase], full = String(st.answers[ps.indexOf(phase)]).replace(/^0x/, '');
    /* status() 的第 2 个值是席位数，第 13 个是名册指纹；开过案的至少有一样不为 0 */
    const none = i => /^0{64}$/.test(full.slice(64 * i, 64 * i + 64)), empty = bal.answers.length > 0 && bal.answers.every(b => BigInt(b) === 0n);
    const ended = !full || !none(1) || !none(12) ? null : phase === 4 ? 4 : phase === 0 && empty ? 2 : null;
    return { ended, phase, status: p ? p[0] : null, outcome: p ? p[1] : null, balance: bal.answers.length ? Number(BigInt(bal.answers[0])) / 1e6 : null, nodes: st.answers.length };
  }

  /* ---------- 会话记录(spec §5.3)：会话双方导出、交给判官的文件 ----------
     指纹 = SHA-256(各字段依次拼接，每个字段是 4 字节大端长度 + UTF-8 字节)；字段次序固定，见 transcriptFields。
     签名是对「akhuzan-market/transcript/1 <指纹>」的 personal_sign。文件里多一个字段、少一个字段都不算会话记录。 */
  const T_KIND = 'akhuzan-market/transcript/1';
  const T_TOP = ['type', 'site', 'conversation', 'about', 'buyer', 'seller', 'exportedAt', 'timeline', 'digest', 'signer', 'signature'];
  const T_ENTRY = {
    message: ['id', 'from', 'at', 'text'], request: ['id', 'from', 'at', 'request'],
    order: ['chain', 'order', 'termsHash', 'buyer', 'seller', 'amount', 'at', 'status', 'link'],
  };
  const T_INT = { conversation: 1, id: 1, chain: 1 };
  function transcriptFields(t) {
    const bad = () => { throw new Error('shape'); };
    const obj = (o, keys) => { if (!o || typeof o !== 'object' || Array.isArray(o)) bad(); const ks = Object.keys(o); if (ks.length !== keys.length || keys.some(k => !(k in o))) bad(); };
    const val = (o, k, int = T_INT[k]) => { const v = o[k]; if (int ? !(Number.isSafeInteger(v) && v >= 0) : typeof v !== 'string') bad(); return String(v); };
    obj(t, T_TOP); obj(t.about, ['kind', 'id']); if (!Array.isArray(t.timeline)) bad();
    const f = [val(t, 'type'), val(t, 'site'), val(t, 'conversation'), val(t.about, 'kind'), val(t.about, 'id', 0), val(t, 'buyer'), val(t, 'seller'), val(t, 'exportedAt'), String(t.timeline.length)];
    for (const e of t.timeline) {
      const keys = e && T_ENTRY[e.type]; if (!keys) bad();
      obj(e, ['type', ...keys]); f.push(e.type, ...keys.map(k => val(e, k)));
    }
    val(t, 'digest'); val(t, 'signer'); val(t, 'signature');
    return f;
  }
  async function transcriptDigest(t) {
    const parts = transcriptFields(t).map(v => new TextEncoder().encode(v));
    const buf = new Uint8Array(parts.reduce((n, p) => n + 4 + p.length, 0)); let at = 0;
    for (const p of parts) { new DataView(buf.buffer).setUint32(at, p.length); buf.set(p, at + 4); at += 4 + p.length; }
    return sha256(buf);
  }
  /* 交回 {ok: true, signer} 或 {ok: false, why}：why 是 shape(不是会话记录)、digest(内容被改过)、signature(签名不对) */
  async function transcript(t, keys) {
    let d; try { d = await transcriptDigest(t); } catch (e) { return { ok: false, why: 'shape' }; }
    if (t.type !== T_KIND) return { ok: false, why: 'shape' };
    if (d !== t.digest) return { ok: false, why: 'digest' };
    let who; try { who = await (keys || window.AMKeys).recoverPersonal(`${T_KIND} ${t.digest}`, t.signature); } catch (e) { return { ok: false, why: 'signature' }; }
    return who === t.signer.toLowerCase() ? { ok: true, signer: who } : { ok: false, why: 'signature' };
  }

  const api = { item, balance, order, parseTerms, splitGoods, transcript, transcriptDigest };
  if (typeof module === 'object' && module.exports) module.exports = api; else window.AMVerify = api;
})();
