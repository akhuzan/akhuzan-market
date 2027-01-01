/* 分享面板（规范 §5.16）：先看见要发出去的样子，再选发到哪里。图与文字都由服务器给（/api/share），与聊天软件自己读到的是同一份。
   微信、朋友圈与小红书不让网页直接发过去：交出带二维码的海报，由手机的分享菜单发，或存好图、复制好文字再去发 */
(function () {
  const A = window.AM, { $, el, ICON, sheetOf, toast, copyText, isMobile, LANG, ROOT } = A;
  const T = A.words({
    en: {
      t: 'Share', card: 'Link preview', poster: 'Poster', more: 'More apps', copy: 'Copy link', copied: 'Text and link copied', save: 'Save picture', saving: 'Saving', qr: 'QR code', qrT: 'Scan to view',
      making: 'Making the poster', go: n => `Poster saved and text copied. Open ${n} to send them.`, fail: 'Not finished. Please try again.', none: 'This page cannot be shared right now.', file: 'Akhuzan Market',
      way: { wechat: 'WeChat', moments: 'Moments', xhs: 'RedNote', qq: 'QQ', weibo: 'Weibo', tg: 'Telegram', wa: 'WhatsApp', x: 'X', fb: 'Facebook', line: 'LINE', mail: 'Email' },
    },
    zh: {
      t: '分享', card: '链接卡片', poster: '海报', more: '更多应用', copy: '复制链接', copied: '已复制文字与链接', save: '保存图片', saving: '正在保存', qr: '二维码', qrT: '扫码查看',
      making: '正在做海报', go: n => `海报已保存，文字已复制，打开${n}即可发送`, fail: '没有完成。请重试。', none: '这一页暂时不能分享。', file: '圣山市场',
      way: { wechat: '微信', moments: '朋友圈', xhs: '小红书', qq: 'QQ', weibo: '微博', tg: 'Telegram', wa: 'WhatsApp', x: 'X', fb: 'Facebook', line: 'LINE', mail: '邮件' },
    },
  }, 'share');
  const full = p => `<svg viewBox="0 0 24 24" fill="#fff" aria-hidden="true">${p}</svg>`, line = p => `<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${p}</svg>`;
  /* 渠道：[底色, 图形, 去处]。{u} 网址、{t} 文字、{a} 文字连网址、{p} 图；没有去处的是只收图的 */
  const WAY = {
    wechat: ['#2aae67', full('<path d="M9.5 4.5c-4 0-7 2.600-7 5.900 0 1.900 1 3.500 2.600 4.600l-.6 2 2.300-1.200c.8.2 1.700.4 2.700.4h.5a5.400 5.400 0 0 1-.2-1.500c0-3.100 2.900-5.500 6.500-5.500h.4c-.7-2.800-3.600-4.700-7.200-4.700ZM7.200 9.300a.9.9 0 1 1 0-1.800.9.9 0 0 1 0 1.800Zm4.700 0a.9.9 0 1 1 0-1.800.9.9 0 0 1 0 1.800Z"/><path d="M21.800 14.600c0-2.700-2.600-4.900-5.700-4.900s-5.700 2.200-5.700 4.900 2.600 4.900 5.700 4.900c.7 0 1.400-.1 2-.3l1.900 1-.5-1.700c1.400-.9 2.300-2.300 2.300-3.900Zm-7.600-.9a.8.800 0 1 1 0-1.500.8.800 0 0 1 0 1.500Zm3.800 0a.8.800 0 1 1 0-1.500.8.800 0 0 1 0 1.500Z"/>')],
    moments: ['#3f8fd1', line('<circle cx="12" cy="12" r="8.500"/><circle cx="12" cy="12" r="3.300"/><path d="M12 3.500 14.400 9.700M20.500 12l-6.200 2.400M12 20.500l-2.400-6.200M3.500 12l6.200-2.400"/>')],
    xhs: ['#ef3b4c', '<b>小红书</b>'],
    qq: ['#3a9bdc', full('<path d="M12 3c-3.300 0-5.300 2.500-5.300 5.600v1.700C5.500 12 4.500 14 4.700 16c.1.8.7.700 1.500-.4.3 1 .9 1.900 1.700 2.600-.9.300-1.400.8-1.400 1.300 0 .9 1.700 1.300 3.300 1.300 1 0 1.800-.2 2.200-.6.4.4 1.200.6 2.200.6 1.600 0 3.300-.4 3.300-1.300 0-.5-.5-1-1.400-1.300.8-.7 1.400-1.600 1.700-2.600.8 1.100 1.400 1.200 1.500.4.2-2-.8-4-2-5.700V8.600C17.300 5.500 15.300 3 12 3Z"/>'), 'https://connect.qq.com/widget/shareqq/index.html?url={u}&title={t}&pics={p}'],
    weibo: ['#e6463d', full('<path d="M10.200 19c-4 0-7.200-1.900-7.200-4.700 0-1.500 1-3.200 2.600-4.800 2.200-2.200 4.700-3.200 5.700-2.200.4.4.5 1.200.2 2.100 1.700-.7 3.300-.7 3.900.1.3.5.3 1.100 0 1.900 1.500.4 2.600 1.300 2.600 2.700 0 2.500-3.400 4.900-7.800 4.900Zm-.3-7.800c-2.800.3-4.900 2-4.700 3.800.2 1.800 2.600 3 5.400 2.700 2.800-.3 4.900-2 4.700-3.800-.2-1.800-2.600-3-5.400-2.700Z"/><path d="M16.300 4.600c2.700-.5 5.200 2 4.700 4.700M16.600 7.200c1.100-.1 2 .8 1.900 1.900" fill="none" stroke="#fff" stroke-width="1.500" stroke-linecap="round"/><circle cx="9.200" cy="14.700" r="1.700"/>'), 'https://service.weibo.com/share/share.php?url={u}&title={t}&pic={p}'],
    tg: ['#2f9fd8', full('<path d="M20.700 4.300 3.500 11c-.9.4-.9 1 0 1.300l4.300 1.400 1.700 5.100c.2.6.7.7 1.100.3l2.400-2.200 4.500 3.300c.6.4 1.200.2 1.400-.6l2.900-13.900c.2-1-.4-1.700-1.100-1.400ZM9 13.300l8.300-5.300c.4-.2.7 0 .4.3l-6.900 6.300-.3 3L9 13.300Z"/>'), 'https://t.me/share/url?url={u}&text={t}'],
    wa: ['#27b862', full('<path d="M12 3a9 9 0 0 0-7.700 13.600L3 21l4.500-1.200A9 9 0 1 0 12 3Zm5 12.400c-.2.6-1.200 1.100-1.700 1.200-.5 0-1 .2-3.300-.7-2.700-1.100-4.500-3.900-4.600-4.100-.1-.2-1.100-1.500-1.100-2.800s.7-2 1-2.300c.2-.2.5-.3.7-.3h.5c.2 0 .4 0 .6.500l.8 1.900c.1.2.1.3 0 .5l-.7.900c-.1.2-.3.3-.1.6.2.3.7 1.200 1.600 1.900 1.100 1 2 1.300 2.300 1.400.2.1.4.1.5-.1l.9-1c.2-.2.4-.2.6-.1l1.800.9c.3.1.4.2.5.3 0 .2 0 .6-.3 1.200Z"/>'), 'https://wa.me/?text={a}'],
    x: ['#24282b', full('<path d="M4 4h4.600l4 5.500L17.300 4h2.300l-6 6.800L20.300 20h-4.600l-4.400-6-5.200 6H3.800l6.500-7.400L4 4Zm3.300 1.700 9.300 12.600h1.300L8.600 5.700H7.300Z"/>'), 'https://x.com/intent/post?url={u}&text={t}'],
    fb: ['#3b6fd6', full('<path d="M13.600 21v-7.700h2.600l.5-3.200h-3.100V8.200c0-1 .4-1.700 1.800-1.700h1.500V3.700c-.7-.1-1.500-.2-2.300-.2-2.500 0-4.100 1.500-4.100 4.200v2.400H7.700v3.200h2.800V21h3.100Z"/>'), 'https://www.facebook.com/sharer/sharer.php?u={u}'],
    line: ['#1fb84f', '<b>LINE</b>', 'https://social-plugins.line.me/lineit/share?url={u}&text={t}'],
    mail: ['#8a6f3d', line('<rect x="3.500" y="5.500" width="17" height="13" rx="2.400"/><path d="m4.500 7.500 7.500 5.500 7.500-5.500"/>'), 'mailto:?subject={t}&body={a}'],
  };
  const ORDER = LANG === 'zh' ? ['wechat', 'moments', 'xhs', 'qq', 'weibo', 'tg', 'wa', 'x', 'fb', 'line', 'mail'] : ['wa', 'tg', 'x', 'fb', 'line', 'mail', 'wechat'];
  const DOWN = line('<path d="M12 4v11m0 0 4-4m-4 4-4-4M5 19.500h14"/>'), OUT = line('<path d="M12 14.500V3.500m0 0L8 7.500m4-4 4 4M6.500 11h-1A1.500 1.500 0 0 0 4 12.500V19a1.500 1.500 0 0 0 1.500 1.500h13A1.500 1.500 0 0 0 20 19v-6.500a1.500 1.500 0 0 0-1.500-1.500h-1"/>');
  const app = () => window.AkhuzanApp;

  /* kind：item、shop、agent、want */
  async function open(kind, id) {
    let d; try { d = await A.api('GET', `/share/${kind}/${encodeURIComponent(id)}?lang=${LANG}`); } catch (e) { return toast(e.code === 'E_NOT_FOUND' ? T.none : A.S.netErr); }
    const pic = p => ROOT + p.replace(/^\//, ''), words = `${d.look}\n${d.say}`, all = `${words}\n${d.url}`, name = `${T.file}-${d.say.replace(/[\\/:*?"<>|\s]+/g, ' ').slice(0, 24).trim()}.jpg`;
    let tall = false;
    const blobOf = async t => { const r = await fetch(pic(t ? d.poster : d.image)); if (!r.ok) throw new Error(r.status); return r.blob(); };
    const keep = async t => { const a = el('a', { href: URL.createObjectURL(await blobOf(t)), download: name }); document.body.append(a); a.click(); a.remove(); setTimeout(() => URL.revokeObjectURL(a.href), 60000); };
    const img = el('img', { alt: d.say }), face = el('div', { class: 'shface' }, img), seg = el('div', { class: 'seg shseg', role: 'radiogroup', 'aria-label': T.t });
    const draw = () => { seg.replaceChildren(...[false, true].map(v => el('button', { type: 'button', role: 'radio', 'aria-checked': v === tall, class: v === tall ? 'on' : '', onclick: () => { tall = v; draw(); } }, v ? T.poster : T.card))); face.classList.toggle('tall', tall); face.classList.add('wait'); img.onload = () => face.classList.remove('wait'); img.src = pic(tall ? d.poster : d.image); };
    /* 只收图的渠道：手机能把图交给分享菜单的就交；不能的，存图并复制文字 */
    const send = async (k, b) => {
      const n = T.way[k], a = app(), big = d.poster ? new URL(pic(d.poster), location.href).href : ''; b.disabled = true;
      try {
        /* 应用里：装了那个应用的直接进去，没有的交给系统的选择单。它们多半丢掉随图带的文字，先复制好 */
        /* 还不会交图的旧版应用，只发文字 */
        if (a && !(big && a.sharePicture)) a.share(all);
        else if (a) { await copyText(all); toast(T.making); if (!(a.shareTo && a.shareTo(k, all, big))) a.sharePicture(big, all); }
        else if (!d.poster) { if (await copyText(all)) toast(T.copied); }
        else {
          toast(T.making); const f = new File([await blobOf(true)], name, { type: 'image/jpeg' });
          if (isMobile && navigator.canShare && navigator.canShare({ files: [f] })) await navigator.share({ files: [f], text: all }).catch(e => { if (e.name !== 'AbortError') throw e; });
          else { await copyText(all); await keep(true); toast(T.go(n)); }
        }
      } catch (e) { toast(T.fail); }
      b.disabled = false;
    };
    const url = to => to.replace(/\{(\w)\}/g, (_, k) => encodeURIComponent({ u: d.url, t: words.replace('\n', ' · '), a: all, p: d.image ? new URL(pic(d.image), location.href).href : '' }[k]));
    const face2 = k => [el('i', { style: k === 'more' ? '' : 'background:' + WAY[k][0], class: k === 'more' ? 'sys' : '', html: k === 'more' ? OUT : WAY[k][1] }), el('span', {}, k === 'more' ? T.more : T.way[k])];
    const menu = app() && app().share ? () => app().share(all) : navigator.share ? () => navigator.share({ title: d.say, text: words, url: d.url }).catch(() => { }) : null;
    const ways = el('div', { class: 'shways' }, menu ? el('button', { type: 'button', class: 'shway', 'data-way': 'more', onclick: menu }, face2('more')) : null,
      ORDER.map(k => WAY[k][2] ? el('a', { class: 'shway', 'data-way': k, href: url(WAY[k][2]), target: '_blank', rel: 'noopener noreferrer', onclick: e => { const a = app(); if (a && a.shareTo && a.shareTo(k, all, '')) e.preventDefault(); } }, face2(k)) : el('button', { type: 'button', class: 'shway', 'data-way': k, onclick: e => send(k, e.currentTarget) }, face2(k))));
    const act = (ic, t, id, go) => el('button', { type: 'button', class: 'shact', id, onclick: go }, el('span', { html: ic }), t);
    sheetOf(T.t, el('div', { class: 'shsheet' }, d.image ? [seg, face] : null, el('div', { class: 'shtext' }, el('b', {}, d.look), el('span', { dir: 'auto' }, d.say)), ways,
      el('div', { class: 'shacts' }, act(ICON.link, T.copy, 'sh-copy', async () => { if (await copyText(all)) toast(T.copied); }),
        d.image && !(app() && !app().savePicture) ? act(DOWN, T.save, 'sh-save', async () => { if (!app()) toast(T.saving); try { if (app()) app().savePicture(new URL(pic(tall ? d.poster : d.image), location.href).href, name); else await keep(tall); } catch (e) { toast(T.fail); } }) : null,
        window.AMQR ? act(ICON.qr, T.qr, 'sh-qr', () => sheetOf(T.qrT, el('div', { class: 'qrbox', html: window.AMQR.svg(d.url, 264) }))) : null)));
    if (d.image) draw();
  }
  /* 分享键：cls 是样式，带 label 的写出字来 */
  const key = (cls, label, kind, id) => el('button', { type: 'button', class: cls, 'data-share': kind, 'aria-label': T.t, title: T.t, onclick: e => { e.preventDefault(); e.stopPropagation(); open(kind, id); } }, label === 'link' ? T.t : [el('span', { class: 'shic', html: ICON.share }), label ? el('span', {}, T.t) : null]);
  /* 这一页分享的是什么；不是这四种详情页的，没有 */
  function here() {
    const own = { item: ['item', 'id'], shop: ['shop', 's'], agent: ['agent', 'a'], want: ['want', 'id'] }[(/([^/]+)\.html$/.exec(location.pathname) || [])[1]], id = own && new URLSearchParams(location.search).get(own[1]);
    return id ? [own[0], id] : null;
  }
  A.sh = { T, open, key, here };
})();
