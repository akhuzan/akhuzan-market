// 演示环境里另加的几样：客服、AI、邮箱与判官的配置，两张隐私报价（一张已开案、在争议中，一张等着付款）。
// tidy.mjs 与 device.mjs 共用；全是编的，只在本机的临时服务器里。
import { createRequire } from 'node:module'; import { createServer } from 'node:http'; import * as secp from '../../web/vendor/noble-secp256k1.js';
createRequire(import.meta.url)('../../web/keys.js'); const K = globalThis.AMKeys; K._use(secp);
const sleep = ms => new Promise(r => setTimeout(r, ms));
export async function scene() {
  /* AI 的替身：问句里有 0x 的就去查订单，查到了出卡片；别的分几段答同一句 */
  const model = createServer((q, r) => { let b = ''; q.on('data', d => { b += d; }); q.on('end', async () => {
    const v = JSON.parse(b), last = v.messages.at(-1).content, said = String(v.messages.filter(m => m.role === 'user' && typeof m.content === 'string').at(-1).content), ev = o => r.write('data: ' + JSON.stringify(o) + '\n\n');
    const end = why => { ev({ type: 'message_delta', delta: { stop_reason: why }, usage: { output_tokens: 5 } }); ev({ type: 'message_stop' }); r.end(); };
    const use = (name, input) => { ev({ type: 'content_block_start', content_block: { type: 'tool_use', id: 't1', name, input: {} } }); ev({ type: 'content_block_delta', delta: { type: 'input_json_delta', partial_json: JSON.stringify(input) } }); ev({ type: 'content_block_stop' }); end('tool_use'); };
    r.writeHead(200, { 'content-type': 'text/event-stream' }); ev({ type: 'message_start', message: { usage: { input_tokens: 9 } } });
    const n = /0x[0-9a-f]+/.exec(said); let found = null; if (Array.isArray(last)) try { found = JSON.parse(last[0].content.split('\n')[0]); } catch (e) { }
    if (n && !Array.isArray(last)) return use('find_orders', { number: n[0] });
    if (found && found.orders && found.orders.length && !found.card) return use('show_orders', { orders: found.orders.slice(0, 3).map(o => o.order), ask: found.orders.length > 1 });
    const say = said.startsWith('是这张') ? ['这张订单', '已开案。'] : n ? ['是下面', '哪一张？'] : ['在商品页或报价上点付款键，', '核对条款后付款。'];
    ev({ type: 'content_block_start', content_block: { type: 'text', text: '' } }); for (const t of say) { await sleep(200); ev({ type: 'content_block_delta', delta: { type: 'text_delta', text: t } }); } ev({ type: 'content_block_stop' }); end('end_turn');
  }); }).listen(0, '127.0.0.1');
  await new Promise(r => model.on('listening', r)); const desk = await K.generate(), judge = await K.generate();
  const extra = `[mail]\nsmtp = "smtp://127.0.0.1:9"\nuser = "u"\npassword = "p"\nfrom = "noreply@example.org"\n[support]\naccount = "${desk.address}"\nemail = "support@example.org"\n[judge]\naccount = "${judge.address}"\n[ai]\nkey = "test"\napi = "http://127.0.0.1:${model.address().port}"\n`;
  /* demo() 之后叫它：who 里添上 desk 与 judge 两个登录 */
  async function fill(env, who) {
    const http = async (m, p, body, token) => { const r = await fetch(env.site + '/api' + p, { method: m, headers: { 'content-type': 'application/json', ...(token ? { authorization: 'Bearer ' + token } : {}) }, body: body === undefined ? undefined : JSON.stringify(body) }), j = await r.json().catch(() => null); if (!r.ok) throw new Error(`${m} ${p} ${r.status} ${JSON.stringify(j)}`); return j; };
    for (const [n, k] of [['desk', desk], ['judge', judge]]) { const c = await http('POST', '/auth/challenge', { address: k.address }); who[n] = { address: k.address, token: (await http('POST', '/auth/login', { address: k.address, nonce: c.nonce, signature: await K.signPersonal(k.priv, c.message) })).token }; }
    const quote = async (name, spec, n) => {
      const url = `https://item.jd.com/10003800435${n}.html`, [r] = await http('POST', '/requests', { agents: [who.agent.address], country: 'CN', city: '成都', note: '', links: [{ url, spec, qty: 1 }], private: { goods: true, ruling: true } }, who.buyer.token);
      const block = ['```akhuzan.market/1', 'item priv0000' + n, 'category electronics/phones', 'account ' + who.agent.address, 'limit 1', 'source jd ' + url, 'source-price 169', 'proof waybill', 'quote ' + r.ref, '```'].join('\n'), body = `${spec} × 1\n\n`;
      const t = await http('POST', '/me/public-terms', { goods: [`${name}\n\n${body}${block}`], lang: 'zh', private: true }, who.agent.token), description = body + t.texts[0] + '\n\n' + block;
      await http('POST', '/me/originals', { goods: [name + '\n\n' + description] }, who.agent.token);
      return env.chain.publish({ name, description, goodsPrivate: true, price: 25.7, deliveryDays: 10, confirmDays: 7, openWindowSeconds: 86400, deliveryNotes: t.clause, tiers: [{ pct: 0, when: '照约定交付' }, { pct: 100, when: '未送达' }] });
    };
    const o = env.chain.open(await quote('降噪耳机 黑色', '黑色', 1)); await sleep(3000); env.chain.dispute(o); await quote('机械键盘 87 键', '白色 茶轴', 2); await sleep(2500);
    await http('POST', `/conversations/${(await http('POST', '/support', {}, who.buyer.token)).id}/messages`, { text: '怎样更换收货国家？' }, who.buyer.token); return who;
  }
  return { extra, fill, stop: () => model.close() };
}
