#!/usr/bin/env node
// 验收：判官后台的审核，从界面走到底。环境同 tools/e2e-buying-ui.mjs（本机模拟链加一台临时服务器），不联网。
//
//   node tools/e2e-judge-ui.mjs [--bin <akhuzan-market>] [--shots <存截图的目录>]
//
// 卖家上架一件商品、买家发一条求购、代购交一份声明，三样都等着 → 判官后台列出三样，内容齐全 → 通过、驳回，发布的人看得到结论与原因
// → 内容在看的时候改了，旧的那一份通过不了 → 已通过的能改为驳回 → 别人打不开，代理令牌也不行 → 有新的就提醒判官
import { readFileSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { createRequire } from 'node:module';
import { join } from 'node:path';
import * as secp from '../web/vendor/noble-secp256k1.js';
import { start, REPO, SELLER } from './buying-env.mjs';
import { browser, step, ok } from './ui-tab.mjs';
createRequire(import.meta.url)('../web/keys.js'); const K = globalThis.AMKeys; K._use(secp);
const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; }, J = JSON.stringify, sleep = ms => new Promise(r => setTimeout(r, ms));
const who = await K.generate(), env = await start({ port: 20000 + process.pid % 20000 * 2, bin: arg('--bin', join(REPO, 'target/debug/akhuzan-market')), extra: `[judge]\naccount = "${who.address}"\n` }), { tab, rough, kill } = browser(env.site, arg('--shots'));
let code = 1;
try {
  const A = await tab(), B = await tab(), Q = await tab();
  const wide = t => t.cdp('Emulation.setDeviceMetricsOverride', { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false }), phone = t => t.cdp('Emulation.setDeviceMetricsOverride', { width: 375, height: 812, deviceScaleFactor: 1, mobile: true });
  const both = async (t, n) => { await t.ev('scrollTo(0, 0)'); await t.shot(n); await t.shot(n, 375, 812); await wide(t); await sleep(200); };
  const photo = (t, n, at) => t.ev(`(async () => { const u = Uint8Array.from(atob(${J(readFileSync(join(REPO, `sample/photos/${n}.jpg`)).toString('base64'))}), c => c.charCodeAt(0)), dt = new DataTransfer(); dt.items.add(new File([u], 'p.jpg', { type: 'image/jpeg' })); const i = document.querySelector(${J(at)}); i.files = dt.files; i.dispatchEvent(new Event('change', { bubbles: true })); })()`);
  const keys = () => Q.ev(`[...document.querySelectorAll('.rvrow')].map(r => r.innerText.replace(/\\s+/g, ' '))`), open = t => Q.ev(`[...document.querySelectorAll('.rvrow')].find(r => r.innerText.includes(${J(t)})).click()`);

  step('三样都等着：商品、求购、代购声明');
  const seller = await A.signUp({ nickname: '木棉代购', city: '深圳', bio: '深圳集运仓，日本与美国每周两班。' }); await A.api('PUT', '/me/sellers/' + SELLER);
  /* 推广人要先登记，卖家在上架之前就是他带来的：上过架的不再算给别人 */
  await Q.go('/'); await Q.ev(`(async () => { const j = (p, b) => fetch('/api' + p, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(b) }).then(r => r.json()), ch = await j('/auth/challenge', { address: '${who.address}' }), r = await j('/auth/login', { address: '${who.address}', nonce: ch.nonce, signature: await AMKeys.signPersonal('${who.priv}', ch.message) }); localStorage.setItem('am.session', JSON.stringify(r.token)); })()`);
  ok((await Q.api('PUT', '/me/promoter', { address: who.address })).status === 200, '推广人登记'); await A.api('PUT', '/me/records', { referredBy: who.address });
  const ship = { to: ['JP', 'US', 'SG'], channels: ['express', 'line'], forwarder: '', merge: true, storage: 30 }, decl = { platforms: ['jd', 'tmall', 'taobao'], rule: '大件与高价值商品另议', fee: { bps: 800, min: '20' }, proofs: ['waybill', 'invoice'], home: true, cap: 8000, ship };
  ok((await A.api('PUT', '/me/agent', decl)).status === 200, '声明交了');
  await B.signUp({ buyerNickname: '海边的人' }); await B.go('/want-new.html', `!!document.querySelector('#w-go')`); await photo(B, 'w7-1', '#w-photo input'); await B.until('图放进来', `document.querySelectorAll('.wpics .thumb').length === 1`);
  await B.set({ '#w-title': '入门古琴 伏羲式', '#w-budget': '260', '#w-note': '带琴包，琴弦已上好。练习用，漆味不要太重。', '#w-link': 'https://item.taobao.com/item.htm?id=5566' }); await B.pick('#w-place', 'JP'); await B.click('#w-addlink'); await B.click('#w-go'); await B.until('交上去了', `location.pathname.endsWith('/my-wants.html') && !!document.querySelector('.wrow.big')`);
  await A.go('/sell.html', `!!document.querySelector('#fw-variants') && !!document.querySelector('#pubterms')`); for (const n of ['i08-1', 'i08-2']) { const had = await A.ev(`document.querySelectorAll('#drop .thumb').length`); await photo(A, n, '#drop input[type=file]'); await A.until('图片', `document.querySelectorAll('#drop .thumb').length === ${had + 1}`); }
  await A.set({ '#f-name': '羊毛围巾 米白', '#f-cat': 'apparel/accessories', '#f-desc': '纯羊毛，200 × 70 厘米，未拆封。\n如需礼盒请在消息里说明。', '#f-price': '38' }); await A.click('#f-from'); await A.ev(`document.querySelector('.pickrow[data-v=CN-GD]').click()`);
  const doc = await A.pack(); env.chain.publish(doc); await A.has('.pubwatch', '待审核', 25); ok(true, '卖家看到「待审核」');

  step('判官后台：只有判官打得开；没开通知的提一句');
  await B.go('/judge.html', `!!document.querySelector('#judge .empty')`); await B.has('#judge', '未找到该页面'); ok((await B.api('GET', '/judge/reviews')).status === 404 && (await B.api('POST', '/judge/reviews', { kind: 'want', key: 'x', result: 'pass' })).status === 404, '别人读不到也判不了');
  await Q.go('/me.html', `!!document.querySelector('#me-judge')`); ok(await Q.ev(`document.querySelector('#me-judge').getAttribute('href') === 'judge.html'`), '判官的「我的」里有入口'); await A.go('/me.html', `!!document.querySelector('#me-wants')`); ok(!(await A.ev(`document.querySelector('#me-judge')`)), '别人的没有');
  await Q.go('/judge.html', `document.querySelectorAll('.rvrow').length === 3`); await Q.has('#rv-bell', '有新的待审核内容、举报或推广分成时提醒你'); await Q.has('.rvtop', '审核 3'); const l = await keys(); ok(l[0].includes('木棉代购') && l[1].includes('入门古琴') && l[2].includes('羊毛围巾'), '等得最久的排在最前');
  for (const w of ['京东', '天猫', '淘宝']) await Q.has('.rvpane .ap', w); await Q.has('.rvpane', '大件与高价值商品另议'); await Q.has('.rvwho', '没有审核记录'); await both(Q, 'r1-agent');

  step('商品：图片、条款、来源与发布者齐全');
  await open('羊毛围巾'); await Q.until('大图', `document.querySelectorAll('.rvgal .track img').length === 2`); for (const t of ['38 USDC', '服饰鞋包', '广东', '交付', '退还 100%', '纯羊毛，200 × 70 厘米']) await Q.has('.rvpane', t);
  ok(await Q.ev(`document.querySelector('.rvfull pre').textContent.includes('akhuzan.market/1')`), '条款全文看得到'); await both(Q, 'r2-item'); await phone(Q); await Q.ev(`document.querySelector('.rvrow').click()`); await Q.until('手机上打开一条', `getComputedStyle(document.querySelector('.rvlist')).display === 'none'`); await Q.shot('r3-one', 375, 812);
  await phone(Q); await Q.click('.rvback'); await Q.until('回到清单', `getComputedStyle(document.querySelector('.rvpane')).display === 'none'`); await wide(Q);

  step('驳回求购：品类是一个下拉框，每个序号一项');
  await open('入门古琴'); await Q.has('.rvpane', '260 USDC'); await Q.has('.rvpane', 'item.taobao.com'); ok(!(await Q.ev(`document.querySelector('.rvpane').innerText.includes('海边的人')`)), '不写是谁发的'); await both(Q, 'r4-want');
  await Q.click('#rv-no'); await Q.click('#rj-go'); await Q.has('.sheet .err.on', '尚未选择原因'); ok(await Q.ev(`[...document.querySelectorAll('#rj-rule option')].slice(1).map(o => o.value).join() === 'R1,R2,R3,R4,R5,R6,R7,R8,R9,R10'`), 'R1 至 R10 各一项'); await Q.shot('r5-reject'); await Q.shot('r5-reject', 375, 812); await wide(Q);
  await Q.set({ '#rj-rule': 'R9', '#rj-note': '参考链接里的是仿品，请换一条。' }); await Q.click('#rj-go'); await Q.until('少了一条', `document.querySelectorAll('.rvrow').length === 2`); await Q.has('.rvtop', '审核 2');
  await B.go('/my-wants.html', `!!document.querySelector('.wrow')`); await B.click('.wrow'); await B.has('#mywants', '约法 R9 · 赃物与仿冒品'); await B.has('#mywants', '参考链接里的是仿品，请换一条。'); ok(true, '买家看得到原因与说明');

  step('看的时候内容改了：旧的那一份通过不了');
  await open('木棉代购'); await Q.until('声明', `!!document.querySelector('.rvpane .ap')`); await Q.ev(`document.hasFocus = () => true; window.__hold = setInterval(() => { }, 1e6)`); const key = await Q.ev(`document.querySelector('.rvrow.on').dataset.key`);
  await A.api('PUT', '/me/agent', { ...decl, rule: '大件与高价值商品另议，酒类不接' }); const stale = await Q.api('POST', '/judge/reviews', { kind: 'agent', key, result: 'pass' }); ok(stale.status === 404, '旧的一份已经不在');
  await Q.until('换成新的', `document.querySelector('.rvpane').innerText.includes('酒类不接')`, 12); ok(true, '页面自己换成新内容');
  await open('木棉代购'); await Q.click('#rv-pass'); await A.until('进了名单', `fetch('/data/agents.json', { cache: 'no-store' }).then(r => r.json()).then(j => j.agents.length === 1)`, 20); ok(true, '通过后进代购名单');

  step('通过商品：几秒内公开');
  await Q.until('只剩商品', `document.querySelectorAll('.rvrow').length === 1 && !!document.querySelector('.rvgal')`); await Q.click('#rv-pass'); await A.until('目录里有了', `fetch('/data/catalog.json', { cache: 'no-store' }).then(r => r.json()).then(j => j.items.length === 1)`, 25); await Q.has('#judge', '没有等待审核的内容'); await both(Q, 'r6-none');

  step('已处理的：能改判；都写了原因的才能驳回');
  await Q.press('.rvbar .seg button', '已通过'); await Q.until('两条', `document.querySelectorAll('.rvrow').length === 2`); await open('羊毛围巾'); await Q.press('.rvacts .btn', '改为驳回'); await Q.ev(`document.querySelector('input[name=rj][value=M-MISMATCH]').click()`); await Q.click('#rj-go');
  await A.until('撤下了', `fetch('/data/catalog.json', { cache: 'no-store' }).then(r => r.json()).then(j => j.items.length === 0)`, 25); await Q.press('.rvbar .seg button', '已驳回'); await Q.until('两条', `document.querySelectorAll('.rvrow').length === 2`); await open('羊毛围巾'); await Q.has('.rvwhy', '图文与实际不符'); await both(Q, 'r7-rejected');
  for (const b of [{ kind: 'item', key: 'x', result: 'reject' }, { kind: 'item', key: 'x', result: 'pass', codes: ['R1'] }, { kind: 'item', key: 'x', result: 'reject', codes: ['R99'] }]) ok((await Q.api('POST', '/judge/reviews', b)).status === 400, '不合规矩的不收 ' + J(b).slice(24, 60));

  step('争议一栏还在；英文与排版');
  await Q.go('/judge.html#disputes', `!!document.querySelector('.jdlist')`); await Q.has('#judge', '没有待裁决的订单'); await Q.press('.rvtop .seg button', '审核'); await Q.until('回到审核', `!!document.querySelector('.rvgrid')`);
  await Q.go('/en/judge.html', `!!document.querySelector('.rvgrid')`); await Q.press('.rvbar .seg button', 'Passed'); await Q.until('一条', `document.querySelectorAll('.rvrow').length === 1`); await both(Q, 'r8-en');
  step('推广：先发声明，再登记客户，链上有了页面自己更新');
  await Q.go('/judge.html', `!!document.querySelector('.rvgrid')`); await Q.press('.rvbar .seg button', '已驳回'); await Q.until('两条', `document.querySelectorAll('.rvrow').length === 2`); await open('羊毛围巾'); await Q.press('.rvacts .btn', '改为通过'); await A.until('又公开了', `fetch('/data/catalog.json', { cache: 'no-store' }).then(r => r.json()).then(j => j.items.length === 1)`, 25);
  await Q.press('.rvtop .seg button', '推广'); await Q.until('等着发声明', `document.querySelectorAll('[data-declare]').length === 1`, 15); await Q.has('.rvtop', '推广 1'); for (const t of ['发布分成声明', '30%，每位客户 180 天', '公共分账合约', 'Base', '名下 1 位卖家']) await Q.has('#judge', t); await both(Q, 's1-declare');
  /* 行会电脑上的程序来问过：写明它在跑；没发成的写原因；久不来的写已停 */
  { const at = Math.floor(Date.now() / 1000), run = q => execFileSync('sqlite3', ['-cmd', '.timeout 8000', join(env.dir, 'data', 'akhuzan-market.db'), q]); run(`INSERT INTO share_program VALUES (1, ${at}); INSERT INTO share_failures VALUES ('${who.address.toLowerCase()}', 'covenant-names-no-venue', ${at})`); await Q.until('程序在跑', `(document.querySelector('#sh-program') || {}).innerText?.includes('登记程序运行中')`, 40); await Q.has('[data-declare]', '上次没有发成 · covenant-names-no-venue'); await both(Q, 's1b-program'); run(`UPDATE share_program SET seen_at = ${at - 7200}; DELETE FROM share_failures`); await Q.until('程序停了', `document.querySelector('#sh-program.bad')?.innerText.includes('登记程序已停')`, 40); }
  const G = '0x86d87a330940576b3d33e09add32542412b45931', now = Math.floor(Date.now() / 1000), base = { guild: G, issued: now, kind: 'galeed.payout/1' };
  const id = env.chain.paper({ act: 'referral', broker: who.address.toLowerCase(), chainId: 8453, from: now - 60, ...base, schedule: [{ bps: 3000, days: 180 }], split: {}, until: now + 180 * 86400 });
  await Q.until('等着登记客户', `document.querySelectorAll('[data-client]').length === 1 && !document.querySelector('[data-declare]')`, 25); await Q.has('#judge', '木棉代购'); await Q.has('#judge', '登记上链之后开案的订单才计入分成'); ok(await Q.ev(`document.querySelector('[data-client] .cbox').innerText.includes(${J(id.slice(0, 6))})`), '写着是哪一份声明'); await both(Q, 's2-client');
  env.chain.paper({ act: 'client', client: SELLER, declaration: id, ...base }); await Q.until('已登记', `document.querySelectorAll('[data-done]').length === 1 && !document.querySelector('[data-client]')`, 25); await Q.has('#judge', '没有等待上链的分成'); ok(!(await Q.text('.rvtop')).includes('推广 1'), '数字消了'); await both(Q, 's3-done');

  step('举报：从商品页报上来，判官当场处理，能撤销');
  const item = await A.ev(`fetch('/data/catalog.json', { cache: 'no-store' }).then(r => r.json()).then(j => j.items[0].id)`), me = await A.ev(`AM.session.account.address`);
  await B.go('/item.html?id=' + item, `!!document.querySelector('.reportlink')`); await B.click('.reportlink'); await B.click('.sheet input[value=mismatch]'); await B.set({ '.sheet textarea': '图片是网图，和详情里的材质对不上。' }); await B.click('.sheet .btn.primary'); await B.has('body', '已提交举报');
  ok((await B.api('POST', '/reports', { kind: 'shop', target: me, reason: 'scam', note: '让我加微信转账' })).status === 200, '店铺也报一条');
  await Q.go('/judge.html#reports', `document.querySelectorAll('.rpt').length === 2`); await Q.has('.rvtop', '举报 2'); for (const t of ['羊毛围巾', '图文与实际不符', '图片是网图', '仍在公开', '诈骗或引导站外交易', '让我加微信转账']) await Q.has('#judge', t); ok(!(await Q.text('#judge')).includes('海边的人'), '不写是谁举报的'); await both(Q, 't1-reports');
  await Q.click('[data-kind=item] [data-act=down]'); await Q.click('#rj-go'); await Q.has('.sheet .err.on', '尚未选择原因'); await Q.ev(`document.querySelector('input[name=rj][value=M-MISMATCH]').click()`); await both(Q, 't2-down'); await Q.click('#rj-go'); await Q.until('少了一条', `document.querySelectorAll('.rpt').length === 1`); await A.until('下架了', `fetch('/data/catalog.json', { cache: 'no-store' }).then(r => r.json()).then(j => j.items.length === 0)`, 25); ok(true, '几秒内下架');
  const listed = `fetch('/data/stops.json', { cache: 'no-store' }).then(r => r.json()).then(j => j.stops.length)`;
  await Q.click('[data-act=stop]'); await Q.has('.sheet', '停用名单中公示'); await Q.set({ '#st-note': '引导买家站外转账' }); await both(Q, 't3-stop'); await Q.click('#st-go'); await Q.has('#judge', '没有待处理的举报'); await A.until('进了停用名单', `${listed}.then(n => n === 1)`, 20);
  await Q.press('.rvbar .seg button', '已处理'); await Q.until('两条', `document.querySelectorAll('.rpt').length === 2`); await Q.has('#judge', '已停用店铺'); await both(Q, 't4-settled'); await Q.click('[data-act=undo]'); await A.until('撤销了', `${listed}.then(n => n === 0)`, 20); await Q.has('#judge', '已撤销处理'); ok(!(await Q.ev(`!!document.querySelector('[data-act=undo]')`)), '撤销只一次');
  await Q.go('/en/judge.html#reports', `!!document.querySelector('.jdlist')`); await Q.press('.rvbar .seg button', 'Settled'); await both(Q, 't5-en');
  ok((await B.api('GET', '/judge/reports')).status === 404 && (await B.api('GET', '/judge/shares')).status === 404, '别人读不到这两栏');

  step('代购页：先问一句、收藏、屏蔽、举报；判官下架');
  const agp = '/agent.html?a=' + me, listedA = `fetch('/data/agents.json', { cache: 'no-store' }).then(r => r.json()).then(j => j.agents.some(a => a.account === ${J(me)}))`; await A.until('在名单里', listedA, 25);
  await B.go(agp, `!!document.querySelector('.apacts')`); ok((await B.ev(`[...document.querySelectorAll('.apacts > *')].map(b => b.className.match(/aptalk|apsave|apmore/)?.[0] || b.dataset.share).join()`)) === 'aptalk,apsave,agent,apmore', '咨询、收藏、分享、更多'); await both(B, 'u1-page');
  await B.click('.apacts .apsave'); await B.has('.apacts .apsave', '已收藏'); await B.until('存到账号上', `AM.api('GET', '/me/saved').then(r => r.agents.length === 1 && r.agents[0] === ${J(me)})`); await B.go('/me.html#fav', `!!document.querySelector('#favs .shoprow')`); await B.has('#favs', '木棉代购'); await both(B, 'u2-saved'); await B.go('/agents.html', `!!document.querySelector('.ag .agsaved')`); ok(true, '「我的」里有，名单里有记号');
  await B.click('.ag'); await B.until('弹窗', `!!document.querySelector('.apmask footer .aptalk')`); ok(await B.ev(`document.querySelectorAll('.apmask header .x').length`) === 2, '弹窗上分享与关闭'); await both(B, 'u3-popup'); await B.click('.apmask footer .aptalk'); await B.until('进了会话', `/messages\\.html#c=\\d+/.test(location.href) && !!document.querySelector('.composer textarea')`); await B.has('.clist', '咨询');
  await B.set({ '.composer textarea': '一台冰箱能买吗？加价怎么算？' }); await B.click('.composer .btn.primary'); await B.has('.log', '一台冰箱'); const conv = await B.ev('location.hash'); ok((await B.api('POST', '/conversations', { agent: me })).body.id === +conv.slice(3), '再问还是同一段'); await both(B, 'u4-talk');
  ok((await A.api('POST', '/conversations', { agent: me })).status === 403, '不能问自己'); await A.go('/seller-messages.html' + conv, `!!document.querySelector('.log')`); await A.has('.log', '一台冰箱'); ok(true, '代购收到了');
  await B.go(agp, `!!document.querySelector('#ag-more')`); await B.click('#ag-more'); await B.until('菜单', `!document.querySelector('.apmenu').hidden`); await both(B, 'u5-more'); await B.click('#blockagent'); await B.has('#agentpage .rnote', '屏蔽'); await B.click('#ag-more'); await B.has('.apmenu', '取消屏蔽'); await B.click('#blockagent');
  await B.click('#ag-more'); await B.click('#ag-report'); await B.until('举报', `!!document.querySelector('.sheet input[value=scam]')`); await B.click('.sheet input[value=scam]'); await B.set({ '.sheet textarea': '要我先转账' }); await B.click('.sheet .btn.primary'); await B.has('body', '已提交举报');
  await Q.go('/judge.html#reports', `document.querySelectorAll('.rpt').length === 1`); for (const t of ['代购声明', '木棉代购', '大件与高价值商品另议', '要我先转账', '仍在公开']) await Q.has('.rpt', t); await both(Q, 'u6-report'); await Q.click('[data-act=down]'); await Q.ev(`document.querySelector('#rj-rule').value = 'R10'; 0`); await Q.click('#rj-go'); await Q.has('#judge', '没有待处理的举报'); await A.until('出了名单', `${listedA}.then(x => !x)`, 25);
  ok((await B.api('POST', '/conversations', { agent: me })).status === 404, '下架后不能再咨询'); await Q.press('.rvbar .seg button', '已处理'); await Q.has('#judge', '已下架'); const dk = (await Q.api('GET', '/judge/reviews')).body.decided.find(x => x.kind === 'agent').key; ok((await Q.api('POST', '/judge/reviews', { kind: 'agent', key: dk, result: 'pass' })).status === 200, '改判回来'); await A.until('又在名单里', listedA, 25);

  step('代购自己的一侧：修改与撤回都在状态旁边');
  await A.go('/seller-agent.html', `!!document.querySelector('#ag-edit')`); await A.has('.bindrow', '已在代购名单'); await A.has('#ag-note', '改动后需重新审核'); await both(A, 'r9-mine');
  await A.click('#ag-edit'); await A.until('到了声明那一段', `document.querySelector('#ag-decl').getBoundingClientRect().top < 200 && document.activeElement.id === 'ag-home'`);
  await A.set({ '#ag-rule': '大件另议' }); await A.press('#ag-decl .acts .btn', '提交声明').catch(() => A.click('#ag-decl .acts .btn.primary')); await A.has('.bindrow', '待审核'); await Q.go('/judge.html', `document.querySelectorAll('.rvrow').length === 1`); await Q.has('.rvpane', '改动后重新提交'); await Q.has('.rvwho', '以往通过 1 条'); ok(true, '改过的重新排进待审核，写明以往的结果');
  await A.click('#ag-withdraw'); ok((await A.text('#ag-withdraw')) === '再点一次撤回', '撤回要点两下'); await A.click('#ag-withdraw'); await A.until('撤回了', `!document.querySelector('#ag-withdraw')`); await Q.until('清单里也没了', `!document.querySelector('.rvrow')`, 12); ok(true, '撤回后不用再审');
  for (const t of [A, B, Q]) ok(!t.errs.length, '页面没有报错 ' + (t.errs[0] || '')); ok(!rough.length, '排版 ' + rough.slice(0, 3).join('；'));
  console.log('判官后台全检通过'); code = 0;
} catch (e) { console.error(e.message); } finally { kill(); env.stop(); process.exit(code); }
