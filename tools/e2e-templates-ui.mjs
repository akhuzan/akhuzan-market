#!/usr/bin/env node
// 验收：条款模板里一般不变的那些——寄送与运费、货源与凭证、数字商品的格式与授权、判决书。
// 存进模板、上架时自动填好、换选、只改这一件、存回去，都从界面走。环境由 tools/buying-env.mjs 起，不联网。
//
//   node tools/e2e-templates-ui.mjs [--bin <akhuzan-market>] [--shots <存截图的目录>]
import { join } from 'node:path';
import { start, REPO, SELLER } from './buying-env.mjs';
import { browser, step, ok } from './ui-tab.mjs';

const arg = (k, d) => { const i = process.argv.indexOf(k); return i > 0 ? process.argv[i + 1] : d; };
const J = JSON.stringify;
const env = await start({ port: 20000 + process.pid % 20000 * 2, bin: arg('--bin', join(REPO, 'target/debug/akhuzan-market')) }), SITE = env.site;
const { tab, kill, rough } = browser(SITE, arg('--shots'));
let code = 1;
try {
  const A = await tab(); await A.signUp({ nickname: '南山杂货' }); await A.api('PUT', '/me/sellers/' + SELLER);
  await A.ev(`localStorage.setItem('am.region', JSON.stringify('CN'))`); await A.api('PUT', '/me/records', { place: 'CN' });
  const V = q => A.ev(`document.querySelector(${J(q)}).value`), on = q => A.ev(`document.querySelector(${J(q)}).checked`), gone = () => A.until('窗已关', `!document.querySelector('.mask')`);
  const pickT = n => A.ev(`(() => { const s = document.querySelector('#f-tpl'); s.value = [...s.options].find(o => o.textContent.startsWith(${J(n)})).value; s.dispatchEvent(new Event('change', { bubbles: true })); })()`);
  const kept = n => A.ev(`JSON.stringify(AM.session.account.templates.find(t => t.name === ${J(n)}))`).then(JSON.parse);
  const places = i => A.text(`#fw-freight [data-tier="${i}"] .dests`);
  const country = async (btn, ...l) => { await A.click(btn); await A.until('选择器', `!!document.querySelector('.ppick')`); for (const c of l) { await A.set({ '#pl-q': c.toLowerCase() }); await A.until(c, `!!document.querySelector('.ppick [data-cc=${c}]')`); await A.click(`.ppick [data-cc=${c}]`); } await A.ev(`[...document.querySelectorAll('.sheet footer .btn')].find(b => b.textContent.trim() === '完成').click()`); await A.until('收起', `!document.querySelector('.ppick')`); };

  step('卖家的「我的」：手机上先是菜单，电脑上左边栏目');
  { const P = await tab(); await P.signUp({ nickname: '北岸陶舍', terms: false }); const phone = () => P.cdp('Emulation.setDeviceMetricsOverride', { width: 375, height: 760, deviceScaleFactor: 1, mobile: true }); await phone();
    await P.go('/seller-shop.html', `!!document.querySelector('.setlist')`); ok(await P.ev(`!document.querySelector('#p-nick') && [...document.querySelectorAll('.setlist [data-sec]')].map(x => x.dataset.sec).join() === 'shop,terms,account,notify,security'`), '一屏菜单，不铺内容'); await P.has('[data-sec=account].row', '未绑定'); await P.has('.tabbar', '我的'); await P.shot('m1-menu', 375, 760); await phone(); await P.until('回到手机宽度', `innerWidth === 375 && !!document.querySelector('.setlist [data-sec=terms]')`);
    await P.click('.setlist [data-sec=terms]'); await P.until('进到条款', `!!document.querySelector('#terms') && location.hash === '#terms' && !document.querySelector('#p-nick')`); await P.shot('m2-terms', 375, 760); await phone(); await P.until('回到手机宽度', `innerWidth === 375`); await P.ev('history.back()'); await P.until('手机自带的返回回到菜单', `!!document.querySelector('.setlist') && !location.hash`);
    await P.click('.setlist [data-sec=shop]'); await P.until('进到店铺', `!!document.querySelector('#p-nick')`); await P.set({ '#p-city': '景德镇' }); await P.ev(`[...document.querySelectorAll('.acctmain .btn.primary')].find(b => b.textContent === '保存').click()`); await P.has('body', '已保存'); await P.shot('m3-shop', 375, 760); await phone(); await P.until('回到手机宽度', `innerWidth === 375`); await P.click('.acctup'); await P.until('左上角返回', `!!document.querySelector('.setlist')`); await P.has('.whocard', '景德镇');
    await P.go('/seller-shop.html#mykeys', `!!document.querySelector('#mykeys')`); ok(await P.ev(`!document.querySelector('.setlist')`), '旧地址照样到卖家地址那一页'); await P.shot('m4-account', 375, 760); await phone(); await P.until('回到手机宽度', `innerWidth === 375`);
    await P.cdp('Emulation.setDeviceMetricsOverride', { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false }); await P.go('/seller-shop.html', `!!document.querySelector('.acctnav') && !!document.querySelector('#p-nick')`); await P.click('.acctnav [data-sec=terms]'); await P.until('换到条款', `!!document.querySelector('#terms') && document.querySelector('.acctnav .on').dataset.sec === 'terms'`); await P.has('.acctnav [data-sec=terms]', '未设置'); await P.click('#editterms'); await P.until('弹窗', `!!document.querySelector('#t-give')`); await P.click('#t-save'); await P.until('左边的状况跟着变', `!document.querySelector('.acctnav [data-sec=terms]').innerText.includes('未设置')`); await P.click('#addtemplate'); await P.set({ '#d-name': '国内小件' }); await P.click('#d-save'); await P.has('.acctnav [data-sec=terms]', '1 套模板'); await P.until('窗已关', `!document.querySelector('.mask')`); await P.shot('m5-wide'); ok(!P.errs.length, '没有报错 ' + P.errs.join(' ')); }

  step('存一套：分组填写，运费可以留空');
  await A.go('/seller-shop.html#terms', `!!document.querySelector('#addtemplate')`); await A.click('#addtemplate'); await A.until('窗', `!!document.querySelector('#dfform')`); await A.shot('t1-new'); await A.shot('t1-new', 375, 812);
  ok(await A.ev(`document.querySelector('#dg-time').open && !document.querySelector('#dg-ship').open && document.querySelectorAll('.tplg').length === 4`), '四组，先开着「期限」');
  await A.ev(`document.querySelectorAll('.tplg').forEach(g => { g.open = true; })`); await A.set({ '#d-name': '亚洲小件', '#d-dda': '20' }); await A.click('#d-ownship');
  await A.click('#d-addserve'); await A.click('[data-tier="1"] .dests .gchip > button:last-child'); await A.click('#d-save'); await A.has('.sheet .err.on', '请为每一档选择寄往的地区');
  await country('#d-serve1-add', 'JP', 'KR'); await A.set({ '#d-post1': 'x' }); await A.click('#d-save'); await A.has('.sheet .err.on', '运费'); await A.set({ '#d-post1': '', '#d-elsewhere': 'ask', '#d-duty2': 'paid', '#d-form': 'PDF', '#d-lic': '可商用，不得转售' });
  await A.has('.sheet', '税费说明在每次上架时填写。'); ok(!(await A.ev(`document.querySelector('.sheet .dutynote')`)), '模板里不存税费说明');
  await A.click('#d-ruling'); await A.shot('t2-full', 1280, 2000); await A.shot('t2-full', 375, 2600); await A.click('#d-save'); await gone();
  await A.has('#templates', '中国境内 · 包邮'); await A.has('#templates', '日本、韩国 · 上架时填'); await A.has('#templates', '其他地区 · 先询价'); await A.has('#templates', '进口税费 · 已含在价格内'); await A.has('#templates', 'PDF · 可商用，不得转售'); await A.has('#templates', '公布全文'); await A.shot('t3-shop'); await A.shot('t3-shop', 375, 812);
  { const t = await kept('亚洲小件'); ok(t.shipping.length === 2 && t.shipping[1].freight === '' && t.elsewhere === 'ask' && t.duty === 'paid' && t.privateRuling === false && !t.bought, '存下的就是填的'); }

  step('上架：自动填好，留空的运费当场填，不算改了模板');
  await A.go('/sell.html', `document.querySelectorAll('#fw-freight [data-tier]').length === 2`); ok((await places(1)).includes('日本') && (await V('#f-post0')) === '0' && (await V('#f-post1')) === '' && (await V('#f-elsewhere')) === 'ask' && (await V('#f-duty2')) === 'paid' && !(await on('#f-ruling')), '寄送、运费、关税与判决书都照模板'); ok((await V('#f-dd')) === '20', '有寄往国外的，期限用国外那一项');
  ok(await A.ev(`document.querySelector('#fw-keep').hidden`), '没改过，不出现存模板的键'); await A.shot('t4-sell'); await A.shot('t4-sell', 375, 812);
  await A.addImages(['#345678']); await A.set({ '#f-name': '帆布鞋', '#f-cat': 'apparel/shoes', '#f-desc': '鞋面为帆布。', '#f-price': '20' }); await A.click('#dl'); await A.has('[data-for=freight2]', '运费'); await A.set({ '#f-post1': '6' }); ok(await A.ev(`document.querySelector('#fw-keep').hidden`), '填上这一件的运费，不当作改了模板');
  await A.click('#dl'); await A.has('[data-for=dutynote]', '请填写税费说明'); await A.set({ '#f-dutynote': '寄往日本与韩国，按成交价申报，含关税与消费税，2026-12-31 查自两国海关' }); ok(await A.ev(`document.querySelector('#fw-keep').hidden`), '税费说明每次现填，不当作改了模板');
  const l = (await A.packs())[0].doc.drafts; ok(l.length === 2 && l[1].price === '26' && l[1].deliveryNote.includes('日本') && l[1].deliveryNote.includes('卖家的税费说明：') && !l[0].deliveryNote.includes('哈希摘要') && /elsewhere ask/.test(l[0].description) && !/ruling ask/.test(l[0].description), '商品包照模板生成');
  await A.click('input[name=how][value=digital]'); ok((await V('#f-form')) === 'PDF' && (await V('#f-lic')) === '可商用，不得转售', '改成数字商品，格式与授权也填好了'); await A.set({ '#f-form': 'ABR' }); await pickT('网站默认值'); ok((await V('#f-form')) === 'ABR' && (await V('#f-lic')) === '', '自己写的留着，模板带来的收走'); await A.click('input[name=how][value=physical]');

  step('换选与存回');
  await A.go('/sell.html', `document.querySelectorAll('#fw-freight [data-tier]').length === 2`); await pickT('网站默认值'); ok((await A.ev(`document.querySelectorAll('#fw-freight [data-tier]').length`)) === 1 && (await V('#f-elsewhere')) === 'no' && (await on('#f-ruling')), '网站默认值：寄本国、包邮'); await pickT('亚洲小件'); ok((await A.ev(`document.querySelectorAll('#fw-freight [data-tier]').length`)) === 2, '换回来');
  await A.set({ '#f-post0': '2' }); await A.until('出现存模板的键', `!document.querySelector('#fw-keep').hidden`); await A.click('#updtpl'); await A.until('存下后收起', `document.querySelector('#fw-keep').hidden`); { const t = await kept('亚洲小件'); ok(t.shipping[0].freight === '2' && t.shipping[1].freight === '' && t.licence === '可商用，不得转售', '只改了那一项，别的都在'); }

  step('代购的店：货源与凭证');
  await A.click('#addtpl'); await A.until('窗', `!!document.querySelector('#dfform')`); await A.ev(`document.querySelector('#dg-more').open = true`); await A.set({ '#d-name': '京东代购', '#d-kind': 'buy' }); await A.click('#d-proofs input[value=invoice]'); await A.click('#d-proofs input[value=serial]'); await A.click('#d-save'); await gone();
  await A.until('选上并换成代购', `document.querySelector('#f-kind').value === 'buy' && !document.querySelector('#fw-src').hidden`); const proofs = () => A.ev(`[...document.querySelectorAll('#f-proofs input:checked')].map(i => i.value).join()`); ok((await proofs()) === 'invoice,serial', '凭证照模板勾好');
  await A.set({ '#f-src': 'https://item.taobao.com/item.htm?id=123456' }); ok((await proofs()) === 'invoice,serial', '填了来源链接，凭证不被平台的习惯换掉'); await pickT('亚洲小件'); ok((await V('#f-kind')) === 'buy', '来源链接已经填了的，货源不替他换');
  await A.set({ '#f-src': '' }); await pickT('京东代购'); await pickT('亚洲小件'); ok((await V('#f-kind')) === 'own' && await A.ev(`document.querySelector('#fw-src').hidden`), '没填链接的，跟着换回自有');
  await A.go('/seller-shop.html#terms', `document.querySelectorAll('#templates .tpl').length === 2`); await A.has('#templates', '代购'); await A.has('#templates', '发票');
  for (const g of ['en', 'es', 'ar', 'fr', 'id']) { await A.go('/' + g + '/seller-shop.html#terms', `document.querySelectorAll('#templates .tpl').length === 2`); await A.shot('t5-' + g, 375, 812); await A.click('#templates [data-edit]'); await A.until('窗', `!!document.querySelector('#dfform')`); await A.ev(`document.querySelectorAll('.tplg').forEach(x => { x.open = true; })`); await A.shot('t6-' + g, 1280, 2000); await A.shot('t6-' + g, 375, 2600); }
  step('店铺资料填了没保存，切到别的一节再回来，字还在；没带订单信息回来的付款页，不说「尚未付款」');
  {
    const to = async (k, q) => { await A.click(`[data-sec=${k}]`); await A.until('到了 ' + k, q); }, shopP = `!!document.querySelector('#p-nick')`; await A.cdp('Emulation.setDeviceMetricsOverride', { width: 1280, height: 900, deviceScaleFactor: 1, mobile: false });
    await A.go('/seller-shop.html#shop', shopP); const was = await A.ev(`document.querySelector('#p-nick').value`); await A.set({ '#p-nick': '还没保存的名字', '#p-bio': '写到一半' });
    await to('terms', `!!document.querySelector('#terms') && !document.querySelector('#p-nick')`); await to('shop', shopP); ok(await A.ev(`document.querySelector('#p-nick').value === '还没保存的名字' && document.querySelector('#p-bio').value === '写到一半'`), '字还在');
    await A.cdp('Page.navigate', { url: 'about:blank' }); await A.go('/seller-shop.html#shop', shopP); ok(await A.ev(`document.querySelector('#p-nick').value`) === was, '没有保存的不会自己存进去');
    await A.go('/paid.html?id=x&t=y', `!!document.querySelector('.paid h1')`); const x = await A.text('.paid'); ok(x.includes('请在「我的订单」中查看') && !x.includes('尚未付款'), '不下结论');
  }
  ok(!A.errs.length, '页面没有报错 ' + A.errs.join(' ')); ok(!rough.length, '排版 ' + rough.join('；')); code = 0; console.log('全部通过');
} catch (e) { console.error(e); } finally { kill(); await env.stop(); process.exit(code); }
