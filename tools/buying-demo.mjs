// 给 buying-env.mjs --demo 用的一套例子：两个账号、一位代购的各项数字、几张处在不同阶段的单。全是编的，只在本机的临时服务器里。
import { createRequire } from 'node:module';
import * as secp from '../web/vendor/noble-secp256k1.js';
createRequire(import.meta.url)('../web/keys.js');
const K = globalThis.AMKeys; K._use(secp);
const sleep = ms => new Promise(r => setTimeout(r, ms));

export async function demo({ site, chain, cli, seller: SELLER }) {
  const http = async (m, p, body, token) => { const r = await fetch(site + '/api' + p, { method: m, headers: { 'content-type': 'application/json', ...(token ? { authorization: 'Bearer ' + token } : {}) }, body: body === undefined ? undefined : JSON.stringify(body) }), j = await r.json().catch(() => null); if (!r.ok) throw new Error(`${m} ${p} ${r.status} ${JSON.stringify(j)}`); return j; };
  const signIn = async () => { const k = await K.generate(), c = await http('POST', '/auth/challenge', { address: k.address }); return { address: k.address, token: (await http('POST', '/auth/login', { address: k.address, nonce: c.nonce, signature: await K.signPersonal(k.priv, c.message) })).token }; };
  const agent = await signIn(), buyer = await signIn(), as = who => (m, p, b) => http(m, p, b, who.token), A = as(agent), B = as(buyer);
  await A('PUT', '/me', { nickname: '木棉代购', bio: '深圳集运仓，日本与美国每周两班。', city: '深圳' }); await B('PUT', '/me', { buyerNickname: '旅人' });
  await A('PUT', '/me/sellers/' + SELLER); await A('PUT', '/me/terms', { terms: { give: 3, send: 7, check: 3, days: 0, freight: 'buyer', fault: 'seller' } });
  const me = await A('PUT', '/me/agent', { platforms: ['jd', 'tmall', 'taobao', 'xiaohongshu'], rule: '大件与高价值商品另议', fee: { bps: 800, min: '20' }, proofs: ['waybill', 'invoice'], home: true, cap: 8000, ship: { to: ['JP', 'US', 'SG'], channels: ['express', 'line'], forwarder: '深圳福田集运仓', merge: true, storage: 30 } });
  cli('agent', 'pass', me.agent.key);
  const rate = { channel: 'express', first: 500, firstPrice: '12', step: 500, stepPrice: '4.5', volume: 6000 };
  await A('PUT', '/me/agent/terms', { rates: [{ to: ['JP', 'SG'], rate, days: [4, 7] }, { to: ['US'], rate: { ...rate, firstPrice: '17', stepPrice: '6.5' }, days: [6, 10] }],
    banned: [{ to: [], text: '单独的锂电池与充电宝\n喷雾、香水与其他液体\n仿冒品牌的商品' }, { to: ['JP'], text: '含肉制品的食品\n植物种子与未处理的木制品' }] });
  for (let i = 0; i < 60 && !(await (await fetch(site + '/data/agents.json')).json().catch(() => ({ agents: [] }))).agents.length; i++) await sleep(250);
  const until = new Date(Date.now() + 90 * 864e5).toISOString().slice(0, 10);
  const send = async (country, items) => { const [r] = await B('POST', '/requests', { agents: [agent.address], country, city: country === 'JP' ? '大阪' : '成都', note: '', links: items.map(i => ({ url: i.url, spec: i.spec, qty: i.qty })) }); return { ...r, country, items }; };
  let seq = 0;
  const quote = (r, i, { stage, lines = [], price, days = 90, title, notes = '' }) => {
    const plat = i && (i.url.includes('jd.com') ? 'jd' : i.url.includes('taobao') ? 'taobao' : 'xiaohongshu'), block = ['```akhuzan.market/1', `item demo${String(++seq).padStart(5, '0')}`, 'category ' + (i ? i.cat : 'services/shipping'), 'account ' + agent.address, 'limit 1', ...(i ? [`source ${plat} ${i.url}`, `source-price ${i.yuan}`] : []), 'proof waybill', 'quote ' + r.ref, ...(r.country === 'CN' ? [] : ['ship-to ' + r.country, 'stage ' + stage, ...lines]), '```'].join('\n');
    const goods = stage === 'goods', tiers = goods ? [[0, '照约定送达，凭证核对无误；或代购已按约定运价开出运费单，买家逾免费仓储期仍未付款'], [50, '送达时部分破损，或约定的凭证不全'], [100, '未送达、丢件、商品与描述不符、被海关扣留或退运、属目的国禁寄']] : [[0, '照约定交付'], [50, '约定的凭证不全'], [100, '未交付、丢件或商品与描述不符']];
    return chain.publish({ name: title, description: (i ? `${i.spec} × ${i.qty}\n\n` : '') + block, goodsRefs: '```eravon.goods-refs/1\n```', price, deliveryDays: days, confirmDays: 7, openWindowSeconds: 86400, deliveryNotes: notes, tiers: tiers.map(([pct, when]) => ({ pct, when })) });
  };
  const goodsLines = ['rate express 500 12 500 4.5', 'rate-until ' + until, 'volume 6000', 'storage 30'];
  const step = (o, s, more = {}) => A('PUT', '/progress', { chain: 8453, order: o, step: s, ...more });
  const orders = async n => { for (let i = 0; i < 80; i++) { const d = await B('GET', '/buying'); if (d.orders.length >= n) return d; await sleep(250); } throw new Error('订单没读到'); };

  /* 一箱已寄出 */
  const r1 = await send('JP', [{ url: 'https://item.jd.com/100038004359.html', spec: '曜石黑 65W', qty: 1, cat: 'electronics/phones', yuan: 169, usd: 25.7 }, { url: 'https://item.taobao.com/item.htm?id=684215', spec: '靛蓝，大号', qty: 2, cat: 'home/tableware', yuan: 236, usd: 35.9 }]);
  const a1 = r1.items.map((i, k) => quote(r1, i, { stage: 'goods', lines: goodsLines, price: i.usd, title: ['氮化镓充电器 65W 曜石黑', '扎染桌布 靛蓝 大号 × 2'][k] })), o1 = a1.map(q => chain.open(q)); await orders(2);
  for (const [k, w] of [[0, 210], [1, 940]]) { await step(o1[k], 'ordered'); await step(o1[k], 'stored', { weight: w }); await step(o1[k], 'checked'); }
  const p1 = (await B('POST', '/parcels', { orders: o1.map(order => ({ chain: 8453, order })) })).number, f1 = quote(r1, null, { stage: 'freight', lines: ['weight 1500', 'parcel ' + p1], price: 21, days: 45, title: '国际运费 · 寄往日本 · 1.5 kg' }), fo = chain.open(f1); await orders(3);
  await step(fo, 'sent', { link: 'https://t.17track.net/zh-cn#nums=EA204518377CN', number: 'EA204518377CN', note: '国际快递，预计 5 天' });
  /* 三件：两件在库、一件还在路上 */
  const r2 = await send('JP', [{ url: 'https://item.jd.com/100012043978.html', spec: '黑色', qty: 1, cat: 'electronics/audio', yuan: 1099, usd: 166 }, { url: 'https://www.xiaohongshu.com/goods-detail/65f2c1', spec: '手冲壶 600 ml', qty: 1, cat: 'home/tableware', yuan: 218, usd: 33.4 }, { url: 'https://item.taobao.com/item.htm?id=771903', spec: '灰色 L', qty: 2, cat: 'apparel/accessories', yuan: 398, usd: 60.6 }]);
  const o2 = r2.items.map((i, k) => chain.open(quote(r2, i, { stage: 'goods', lines: goodsLines, price: i.usd, title: ['降噪耳机 黑色', '手冲壶 600 ml', '羊毛围巾 灰色 × 2'][k] }))); await orders(6);
  for (const o of o2) await step(o, 'ordered'); await step(o2[0], 'stored', { weight: 420 }); await step(o2[0], 'checked', { note: '序列号已拍照，发在案内消息里' }); await step(o2[1], 'stored', { weight: 760 });
  /* 国内一单已发货；一条请求还没报价 */
  const r3 = await send('CN', [{ url: 'https://item.jd.com/100066912345.html', spec: '512GB', qty: 1, cat: 'electronics/phones', yuan: 5299, usd: 787 }]), o3 = chain.open(quote(r3, r3.items[0], { price: 787, days: 7, title: '手机 512GB' })); await orders(7);
  await step(o3, 'ordered'); await step(o3, 'shipped', { number: 'JD0128834455190', link: 'https://www.jdl.com/orderSearch/?waybillCodes=JD0128834455190' });
  await send('JP', [{ url: 'https://item.taobao.com/item.htm?id=905117', spec: '樱花款，大号', qty: 2 }, { url: 'https://item.jd.com/100080214477.html', spec: '白色', qty: 1 }]);
  /* 求购：一条有人报了价，一条刚公开，一条在审核 */
  const want = async (w, up = true) => { const r = await B('POST', '/wants', w); if (up) for (const l of cli('review', 'export').trim().split('\n').filter(Boolean)) { const x = JSON.parse(l); if (x.kind === 'want' && x.title === w.title) cli('review', 'pass', x.key); } return r.id; };
  const w1 = await want({ title: '手冲咖啡壶 细口 600 ml', country: 'JP', budget: '45', qty: 2, within: 15, note: '不锈钢的，不要塑料壶盖。', links: ['https://item.taobao.com/item.htm?id=773301'], proofs: ['waybill'] });
  await A('PUT', `/wants/${w1}/bid`, { price: '28', freight: '12', days: 12, note: '304 不锈钢，壶盖也是金属的。' }); await want({ title: '老式打字机 能打字的', country: 'FR', condition: 'used' }); await want({ title: '一条等审核的求购', country: 'CN', budget: '30' }, false);
  return { buyer, agent };
}
