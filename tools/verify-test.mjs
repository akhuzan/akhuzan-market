/* 商品页「链上核对」的测试：一条编出来的上架记录，节点由本档顶替。运行：node tools/verify-test.mjs [verify.js 的路径] */
import assert from 'node:assert'; import { createHash } from 'node:crypto'; import { createRequire } from 'node:module'; import { resolve } from 'node:path';
const { item } = createRequire(import.meta.url)(resolve(process.argv[2] || new URL('../web/verify.js', import.meta.url).pathname));
const sha = s => '0x' + createHash('sha256').update(s).digest('hex'), addr = b => '0x' + b.repeat(20), word = n => BigInt(n).toString(16).padStart(64, '0');
const seller = addr('a1'), C = { board: addr('b0'), logic: addr('c0'), proxyCodeHash: '0x' + 'cc'.repeat(32) }, usdc = addr('dd'), guild = addr('ee');
const cat = { chains: [{ id: 8453, usdc }], contracts: C, guild: { address: guild } }, conf = { rpc: { 8453: ['http://node.test'] } };

async function check(first, lines, it, phase, part) {
  const T = { v: 'eravon.terms/1', chainId: 8453, token: usdc, sellerKey: seller, sellerFund: seller, amount: '5000000', deliveryWindow: 86400, confirmWindow: 259200, ladder: [{ buyerBps: 0 }], guilds: [{ pointer: `galeed:guild:8453:${guild}` }], expiry: Math.floor(Date.now() / 1000) + 9999, goods_md: `${first}\n\n说明文字。\n\n\`\`\`akhuzan.market/1\nitem design-01\ncategory services/design\n${lines}\`\`\`` };
  const md = '```eravon.terms/1\n' + JSON.stringify(T) + '\n```', termsHash = sha(md), doc = JSON.stringify({ v: 'eravon.listing/1', chainId: 8453, logic: C.logic, proxyCodeHash: C.proxyCodeHash, terms: { hash: termsHash, inline_md: md } }), hash = sha(doc), raw = Buffer.from(doc);
  const receipt = { status: '0x1', logs: [{ address: C.board, topics: ['0xca08031897382908b25024f5c37159ed851efd7da524f9c97c2c18aded6a0c50', '0x' + seller.slice(2).padStart(64, '0'), termsHash, hash], data: '0x' + word(32) + word(raw.length) + raw.toString('hex').padEnd(Math.ceil(raw.length / 32) * 64, '0') }] };
  globalThis.fetch = async (u, o) => { const q = JSON.parse(o.body); return { ok: true, json: async () => ({ result: q.method === 'eth_getTransactionReceipt' ? receipt : '0x' + word(q.params[0].data.startsWith('0xe46e3846') ? 0 : 9e6) }) }; };
  const full = { id: 'x', seller, title: '样品设计', description: '说明文字。', category: 'services', sub: 'design', delivery: 'physical', proofs: [], images: [], phases: [{ title: phase || first, amount: T.amount, deliveryWindow: 86400, confirmWindow: 259200, tiers: [{ buyerBps: 0 }] }], ...it };
  const r = await item(cat, conf, full, { chain: 8453, tx: '0x1', termsHash, hash, fund: seller }, '/', null, part);
  return r.checks.filter(c => c.ok !== true).map(c => c.k).join(' ');
}
assert.equal(await check('样品设计', ''), '', '一件一口价');
assert.equal(await check('初稿', '', { title: '初稿' }), '', '没有起名的分期商品');
assert.equal(await check('样品设计 · 初稿', 'title 样品设计\n', {}, '初稿'), '', '起了名的分期商品');
assert.equal(await check('别的设计 · 初稿', 'title 别的设计\n', {}, '初稿'), 'text', '名称不是这一件的');
assert.equal(await check('样品设计 · 初稿', 'title 样品设计\n', {}, '定稿'), 'text', '这一期的名称不符');
assert.equal(await check('样品设计', '', { description: '改过' }), 'text', '说明被改');
const part = { id: '1-0', title: '样品设计 · 白' };
assert.equal(await check('样品设计 · 白', 'title 样品设计\npart 1-0\n', {}, null, part), '', '多规格');
console.log('ok');
