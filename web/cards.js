/* 圣山市场 · 字卡：填几个字，十二种样式当场排好，挑一张细调，存成一张 JPEG，和照片一样上传、一样过审核。
   预览与成品是同一段画法，只差尺寸。列表里裁成方形，字与图都放在中间那一块里。在 wants.js 之后载入，只有发布求购的页面用。 */
(function () {
  'use strict';
  const A = window.AM, { $, $$, el, icon, ICON, S, EN, LANG, sheetOf } = A;
  const T = A.words({ en: {
    t: 'Make a card', big: 'Large text', bigPh: 'Large text', small: 'Small text', smallPh: 'Small text, optional', start: 'Styles appear as you type.', emoji: 'Pictures', more: 'More pictures', find: 'Search, or type an emoji', none: 'No picture matches', styles: 'Choose a style', recolor: 'New colours', back: 'Other styles', use: 'Use this card', colour: 'Colours', tile: 'Background', tileOn: 'Pictures', tileOff: 'Plain', size: 'Text', sizes: ['Large', 'Medium', 'Small'], align: 'Align', mid: 'Centre', side: 'Side', hint: 'Choose up to 6. Hold one to put it first.', wanted: 'WANTED', paper: 'Akhuzan Market', eBig: 'Write the large text first.',
    n: { post: 'Poster', tile: 'Pattern', note: 'Notice', news: 'Newspaper', shop: 'Shop window', tick: 'Ticket', talk: 'Speech', stamp: 'Stamp', neon: 'Light box', box: 'Parcel', tagc: 'Tag', list: 'List' },
  }, zh: {
    t: '做字卡', big: '大字', bigPh: '大字', small: '小字', smallPh: '小字，选填', start: '输入后显示样式', emoji: '图案', more: '更多图案', find: '搜索，或直接输入 emoji', none: '没有相符的图案', styles: '选一个样式', recolor: '换一组颜色', back: '换个样式', use: '放进求购', colour: '配色', tile: '底纹', tileOn: '图案满铺', tileOff: '纯色', size: '字号', sizes: ['大', '中', '小'], align: '对齐', mid: '居中', side: '靠边', hint: '最多选 6 个。长按一个，把它放到最前。', wanted: '求购', paper: '圣山市场', eBig: '请先写大字。',
    n: { post: '招贴', tile: '满铺', note: '启事', news: '报纸', shop: '橱窗', tick: '票根', talk: '气泡', stamp: '邮票', neon: '灯箱', box: '包裹', tagc: '货签', list: '清单' },
  } }, 'cards');
  const W = 900, H = 1200, U = W / 100, BIG = 20, MAX = 6, RTL = LANG === 'ar';
  const SANS = '"PingFang SC","Hiragino Sans GB","Noto Sans CJK SC","Microsoft YaHei",-apple-system,"Helvetica Neue",Arial,sans-serif', SERIF = '"Songti SC","Noto Serif CJK SC","SimSun",Georgia,"Times New Roman",serif', EMO = '"Apple Color Emoji","Noto Color Emoji","Segoe UI Emoji",sans-serif';
  /* 每套配色：浅、深。各样式先用自己的一套，换色时轮着用下面这些 */
  const PALS = [['#d7e5cf', '#2f5f4c'], ['#f3dfd3', '#a5523d'], ['#dbe4f0', '#35507a'], ['#f3e7c4', '#84652b'], ['#e6e0f1', '#6c5f96'], ['#e3e6e8', '#24282b']];
  const OWN = { post: ['#f6efdd', '#2f5f4c'], tile: ['#d7e5cf', '#2f5f4c'], note: ['#c9a77c', '#b3362d'], news: ['#efe9db', '#2a2620'], shop: ['#f4e3dc', '#c4705c'], tick: ['#e9dcc3', '#8a6f3d'], talk: ['#f2c14e', '#4a3c12'], stamp: ['#e4e0ee', '#6c5f96'], neon: ['#ff9ec4', '#1b2140'], box: ['#d8b48a', '#4a3a26'], tagc: ['#cfe6da', '#3f8a6c'], list: ['#dfe7f1', '#22344b'] };
  const STYLES = Object.keys(OWN);

  /* ---------- 排字 ---------- */
  const parts = s => Array.from(s.matchAll(/[\u2e80-\u9fff\uf900-\ufaff\uff00-\uffef\u3000-\u30ff]|[^\s\u2e80-\u9fff\uf900-\ufaff\uff00-\uffef\u3000-\u30ff]+|\s+/g), m => m[0]);
  const HANG = /^[，。、！？：；）》」』】,.!?:;)]/;
  function wrap(c, s, w) {
    const out = []; let line = '';
    for (const p of parts(s)) {
      if (!line && /^\s+$/.test(p)) continue;
      if (line && c.measureText(line + p).width > w && !HANG.test(p)) { out.push(line.trimEnd()); line = /^\s+$/.test(p) ? '' : p; } else line += p;
      /* 一个词比一行还长：按字拆开 */
      while (c.measureText(line).width > w && [...line].length > 1) { let k = [...line]; let n = k.length - 1; while (n > 1 && c.measureText(k.slice(0, n).join('')).width > w) n--; out.push(k.slice(0, n).join('')); line = k.slice(n).join(''); }
    }
    if (line.trim()) out.push(line.trimEnd());
    return out;
  }
  /* 放得下的最大字号；行数定了以后，把每行匀得差不多宽 */
  function fit(c, s, { w, h, max, min = 26, font = SANS, weight = 700, lead = 1.2, lines = 4 }) {
    for (let z = max; ; z = Math.max(min, z * 0.94)) {
      c.font = `${weight} ${z}px ${font}`; let l = s.split('\n').flatMap(x => wrap(c, x, w));
      if ((l.length <= lines && l.length * z * lead <= h) || z <= min) {
        const n = l.length; let a = w * 0.4, b = w;
        for (let i = 0; i < 9 && n > 1; i++) { const m = (a + b) / 2; s.split('\n').flatMap(x => wrap(c, x, m)).length > n ? a = m : b = m; }
        if (n > 1) l = s.split('\n').flatMap(x => wrap(c, x, b));
        return { l: l.slice(0, Math.max(1, Math.floor(h / (z * lead)))), z, h: Math.min(l.length, Math.floor(h / (z * lead)) || 1) * z * lead, lead, font, weight };
      }
    }
  }
  function put(c, t, x, y, color, align) {
    c.font = `${t.weight} ${t.z}px ${t.font}`; c.fillStyle = color; c.textBaseline = 'middle'; c.textAlign = align === 'mid' ? 'center' : RTL ? 'right' : 'left'; c.direction = RTL ? 'rtl' : 'ltr';
    t.l.forEach((s, i) => c.fillText(s, x, y + (i + 0.5) * t.z * t.lead)); return y + t.h;
  }
  function emo(c, e, x, y, z, rot = 0, alpha = 1) {
    if (!e) return; c.save(); c.translate(x, y); c.rotate(rot); c.globalAlpha = alpha; c.font = `${z}px ${EMO}`; c.textAlign = 'center'; c.textBaseline = 'alphabetic'; c.fillStyle = '#000';
    const m = c.measureText(e), up = m.actualBoundingBoxAscent || z * 0.8, dn = m.actualBoundingBoxDescent || z * 0.15; c.fillText(e, 0, (up - dn) / 2); c.restore();
  }
  /* 报纸上的图案是黑白的：先画在一张小画布上，再逐点去色（Safari 旧版没有 filter） */
  function greyEmo(c, e, x, y, z, k) {
    if (!e) return; const n = Math.max(8, Math.ceil(z * 1.4 * k)), o = document.createElement('canvas'); o.width = o.height = n; const g = o.getContext('2d', { willReadFrequently: true }); g.scale(k, k); emo(g, e, z * 0.7, z * 0.7, z);
    const d = g.getImageData(0, 0, n, n), p = d.data; for (let i = 0; i < p.length; i += 4) { const v = Math.max(0, Math.min(255, (p[i] * 0.3 + p[i + 1] * 0.59 + p[i + 2] * 0.11 - 128) * 1.15 + 128)); p[i] = p[i + 1] = p[i + 2] = v; } g.putImageData(d, 0, 0);
    c.drawImage(o, x - z * 0.7, y - z * 0.7, z * 1.4, z * 1.4);
  }
  const box = (c, x, y, w, h, r) => { c.beginPath(); c.roundRect(x, y, w, h, r); };
  const mix = (hex, to, k) => { const f = h => [1, 3, 5].map(i => parseInt(h.slice(i, i + 2), 16)), a = f(hex), b = f(to); return '#' + a.map((v, i) => Math.round(v + (b[i] - v) * k).toString(16).padStart(2, '0')).join(''); };
  function tiles(c, es, alpha) {
    c.save(); c.translate(W / 2, H / 2); c.rotate(-0.157); let i = 0;
    for (let r = -6; r <= 6; r++) for (let q = -4; q <= 4; q++) emo(c, es[i++ % es.length], (q + (r & 1 ? 0.5 : 0)) * W * 0.21, r * H * 0.115, U * 13.5, 0, alpha);
    c.restore();
  }

  /* o：t 大字、s 小字各行、e 图案、pal 配色、z 字号、mid 居中、tile 满铺；k 是画布比例，只有去色用得到 */
  const M = {
    post(c, o, lite, deep) {
      c.fillStyle = deep; c.fillRect(0, 0, W, H); if (o.tile) tiles(c, o.e, 0.16);
      emo(c, o.e[0], RTL ? W * 0.27 : W * 0.75, H * 0.71, U * 46, RTL ? 0.2 : -0.2);
      const x = o.mid ? W / 2 : RTL ? W * 0.91 : W * 0.09, t = fit(c, o.t, { w: W * 0.82, h: H * 0.39, max: U * 22 * o.z, lead: 1.14 }); put(c, t, x, H * 0.145, lite, o.mid ? 'mid' : 0);
      const s = fit(c, o.s, { w: W * 0.44, h: H * 0.2, max: U * 5.6, weight: 500, lead: 1.45, lines: 6 }); put(c, s, RTL ? W * 0.91 : W * 0.09, H * 0.835 - s.h, mix(lite, deep, 0.12));
    },
    tile(c, o, lite, deep) {
      c.fillStyle = lite; c.fillRect(0, 0, W, H); if (o.tile !== false) tiles(c, o.e, 1); else if (o.e[0]) emo(c, o.e[0], W / 2, H * 0.24, U * 22);
      const t = fit(c, o.t, { w: W * 0.64, h: H * 0.26, max: U * 16 * o.z }), s = fit(c, o.s, { w: W * 0.64, h: H * 0.17, max: U * 5.6, weight: 500, lead: 1.5, lines: 5 }), gap = o.s ? U * 2.6 : 0, h = t.h + s.h + gap + U * 14, y = o.tile !== false ? (H - h) / 2 : H * 0.36;
      c.fillStyle = lite; box(c, W * 0.085, y - U * 2.6, W * 0.83, h + U * 5.2, U * 9); c.fill(); c.fillStyle = deep; box(c, W * 0.11, y, W * 0.78, h, U * 7); c.fill();
      const x = o.mid ? W / 2 : RTL ? W * 0.83 : W * 0.17, y2 = put(c, t, x, y + U * 7, '#fff', o.mid ? 'mid' : 0); put(c, s, x, y2 + gap, 'rgba(255,255,255,.88)', o.mid ? 'mid' : 0);
    },
    note(c, o, lite, deep) {
      c.fillStyle = lite; c.fillRect(0, 0, W, H); if (o.tile) tiles(c, o.e, 0.3); else { c.fillStyle = 'rgba(0,0,0,.05)'; for (let y = 14; y < H; y += 27) for (let x = 14; x < W; x += 27) { c.beginPath(); c.arc(x, y, 2.4, 0, 7); c.fill(); } }
      c.save(); c.translate(W / 2, H * 0.505); c.rotate(-0.038); const w = W * 0.78, h = H * 0.67; c.shadowColor = 'rgba(0,0,0,.22)'; c.shadowBlur = 34 * o.k; c.shadowOffsetY = 12 * o.k; c.fillStyle = '#fffef9'; c.fillRect(-w / 2, -h / 2, w, h); c.shadowColor = 'transparent';
      const al = o.mid ? 'mid' : 0, x = o.mid ? 0 : (RTL ? 1 : -1) * w * 0.4; let y = -h / 2 + U * 11; c.fillStyle = deep; c.font = `600 ${U * 5}px ${SANS}`; c.textAlign = o.mid ? 'center' : RTL ? 'right' : 'left'; c.textBaseline = 'middle'; c.fillText(EN ? T.wanted : T.wanted.split('').join(' '), x, y); y += U * 5;
      y = put(c, fit(c, o.t, { w: w * 0.82, h: h * 0.32, max: U * 14 * o.z }), x, y, '#26231d', al) + U * 1.8; put(c, fit(c, o.s, { w: w * 0.82, h: h * 0.22, max: U * 5.5, weight: 400, lead: 1.55, lines: 5 }), x, y, '#6d665a', al); emo(c, o.e[0], o.mid ? 0 : (RTL ? -1 : 1) * w * 0.3, h / 2 - U * 13, U * 19); c.restore();
      const g = c.createRadialGradient(W / 2 - 10, H * 0.163, 4, W / 2, H * 0.17, U * 4); g.addColorStop(0, '#ffb3a3'); g.addColorStop(0.6, deep); g.addColorStop(1, mix(deep, '#000000', 0.25)); c.fillStyle = g; c.beginPath(); c.arc(W / 2, H * 0.17, U * 4, 0, 7); c.fill();
    },
    news(c, o, lite, deep) {
      c.fillStyle = lite; c.fillRect(0, 0, W, H); if (o.tile) tiles(c, o.e, 0.14); const x0 = W * 0.09, x1 = W * 0.91; c.fillStyle = deep; c.fillRect(x0, H * 0.155, x1 - x0, 8); c.fillRect(x0, H * 0.225, x1 - x0, 3);
      c.font = `600 ${U * 5}px ${SERIF}`; c.textBaseline = 'middle'; c.textAlign = 'left'; c.fillText(RTL ? T.wanted : T.paper, x0, H * 0.194); c.textAlign = 'right'; c.fillText(RTL ? T.paper : T.wanted, x1, H * 0.194);
      const t = fit(c, o.t, { w: x1 - x0, h: H * 0.33, max: U * 19 * o.z, font: SERIF, weight: 900, lead: 1.18 }); put(c, t, o.mid ? W / 2 : RTL ? x1 : x0, H * 0.255 + (H * 0.33 - t.h) / 2, deep, o.mid ? 'mid' : 0);
      c.fillRect(x0, H * 0.615, x1 - x0, 3); greyEmo(c, o.e[0], RTL ? x1 - U * 15 : x0 + U * 15, H * 0.735, U * 25, o.k); const s = fit(c, o.s, { w: W * 0.45, h: H * 0.2, max: U * 5.8, font: SERIF, weight: 500, lead: 1.55, lines: 6 }); put(c, s, RTL ? x1 - U * 35 : x0 + U * 35, H * 0.735 - s.h / 2, deep);
    },
    shop(c, o, lite, deep) {
      c.fillStyle = lite; c.fillRect(0, 0, W, H); if (o.tile) tiles(c, o.e, 0.18); const n = 8, w = W / n, h = H * 0.2;
      for (let i = 0; i < n; i++) { c.fillStyle = i % 2 ? '#fff8f2' : deep; c.fillRect(i * w, 0, w + 1, h - w / 2); c.beginPath(); c.arc(i * w + w / 2, h - w / 2, w / 2, 0, Math.PI); c.fill(); }
      const es = o.e.slice(0, 3); es.forEach((e, i) => emo(c, e, W / 2 + (i - (es.length - 1) / 2) * U * 28, H * 0.42, U * 24)); c.fillStyle = deep; box(c, W * 0.08, H * 0.523, W * 0.84, U * 2.6, 8); c.fill();
      const al = o.mid ? 'mid' : 0, x = o.mid ? W / 2 : RTL ? W * 0.92 : W * 0.08, ink = mix(deep, '#000000', 0.55), t = fit(c, o.t, { w: W * 0.84, h: H * 0.19, max: U * 13 * o.z, lines: 2 }), y = put(c, t, x, H * 0.57, ink, al); put(c, fit(c, o.s, { w: W * 0.84, h: H * 0.85 - y - U, max: U * 5.4, weight: 500, lead: 1.5, lines: 3 }), x, y + U, mix(deep, '#000000', 0.25), al);
    },
    tick(c, o, lite, deep) {
      c.fillStyle = lite; c.fillRect(0, 0, W, H); if (o.tile) tiles(c, o.e, 0.4); const x = W * 0.09, y = H * 0.17, w = W * 0.82, h = H * 0.66, cut = y + h * 0.69, r = U * 4.4; c.save(); box(c, x, y, w, h, U * 4); c.clip(); c.fillStyle = '#fffdf8'; c.beginPath(); c.rect(x, y, w, h); c.moveTo(x + r, cut); c.arc(x, cut, r, 0, 7); c.moveTo(x + w + r, cut); c.arc(x + w, cut, r, 0, 7); c.fill('evenodd'); c.restore();
      const al = o.mid ? 'mid' : 0, tx = o.mid ? W / 2 : RTL ? x + w - U * 8 : x + U * 8; emo(c, o.e[0], o.mid ? W / 2 : RTL ? tx - U * 9 : tx + U * 9, y + U * 17, U * 18); const t = fit(c, o.t, { w: w - U * 16, h: cut - y - U * 31, max: U * 13.5 * o.z }); put(c, t, tx, y + U * 28 + Math.max(0, (cut - y - U * 31 - t.h) / 2), '#24332c', al);
      c.strokeStyle = deep; c.globalAlpha = 0.6; c.lineWidth = 6; c.setLineDash([18, 14]); c.beginPath(); c.moveTo(x + U * 8, cut); c.lineTo(x + w - U * 8, cut); c.stroke(); c.setLineDash([]); c.globalAlpha = 1; put(c, fit(c, o.s, { w: w - U * 16, h: y + h - cut - U * 8, max: U * 5.6, weight: 500, lead: 1.5, lines: 4 }), tx, cut + U * 4, mix(deep, '#333333', 0.4), al);
    },
    talk(c, o, lite, deep) {
      c.fillStyle = lite; c.fillRect(0, 0, W, H); if (o.tile) tiles(c, o.e, 0.3); const x = W * 0.09, w = W * 0.82, y = H * 0.155, t = fit(c, o.t, { w: w - U * 16, h: H * 0.27, max: U * 16 * o.z }), s = fit(c, o.s, { w: w - U * 16, h: H * 0.16, max: U * 5.8, weight: 500, lead: 1.5, lines: 4 }), gap = o.s ? U * 3 : 0, h = t.h + s.h + gap + U * 15, m = RTL ? -1 : 1, bx = RTL ? W * 0.27 : W * 0.73;
      c.fillStyle = '#fff'; box(c, x, y, w, h, U * 9); c.fill(); c.beginPath(); c.moveTo(bx - m * U * 9, y + h - 4); c.lineTo(bx + m * U * 4, y + h - 4); c.lineTo(bx + m * U * 2.4, y + h + U * 9); c.fill(); const al = o.mid ? 'mid' : 0, tx = o.mid ? W / 2 : RTL ? x + w - U * 8 : x + U * 8; put(c, s, tx, put(c, t, tx, y + U * 7, '#26231d', al) + gap, mix(deep, '#777777', 0.45), al);
      emo(c, o.e[0], RTL ? W * 0.23 : W * 0.77, Math.max(y + h + U * 22, H * 0.74), U * 24);
    },
    stamp(c, o, lite, deep) {
      c.fillStyle = lite; c.fillRect(0, 0, W, H); if (o.tile) tiles(c, o.e, 0.35); const x = W * 0.13, y = H * 0.155, w = W * 0.74, h = H * 0.69, r = 13, nx = 18, ny = 22; c.fillStyle = '#fffdf8'; c.fillRect(x, y, w, h); c.fillStyle = lite; const hole = (a, b) => { c.beginPath(); c.arc(a, b, r, 0, 7); c.fill(); };
      for (let i = 0; i <= nx; i++) { hole(x + w * i / nx, y); hole(x + w * i / nx, y + h); } for (let i = 0; i <= ny; i++) { hole(x, y + h * i / ny); hole(x + w, y + h * i / ny); }
      const p = U * 5, iw = w - 2 * p; c.fillStyle = deep; c.fillRect(x + p, y + p, iw, h - 2 * p); const t = fit(c, o.t, { w: iw - U * 8, h: h * 0.3, max: U * 12.5 * o.z }), s = fit(c, o.s, { w: iw - U * 8, h: h * 0.18, max: U * 5, weight: 500, lead: 1.45, lines: 4 }), ez = U * 25, all = ez + t.h + s.h + U * 7; let yy = y + (h - all) / 2; const al = o.mid ? 'mid' : 0, tx = o.mid ? W / 2 : RTL ? x + p + iw - U * 5 : x + p + U * 5;
      emo(c, o.e[0], o.mid ? W / 2 : RTL ? tx - ez / 2 : tx + ez / 2, yy + ez / 2, ez); yy = put(c, t, tx, yy + ez + U * 4, '#fff', al); put(c, s, tx, yy + U * 2.4, 'rgba(255,255,255,.86)', al);
    },
    neon(c, o, lite, deep) {
      const g = c.createRadialGradient(W / 2, H * 0.42, 40, W / 2, H * 0.42, H * 0.7); g.addColorStop(0, mix(deep, '#ffffff', 0.14)); g.addColorStop(1, mix(deep, '#000000', 0.35)); c.fillStyle = g; c.fillRect(0, 0, W, H); if (o.tile) tiles(c, o.e, 0.14);
      c.save(); c.shadowColor = lite; c.shadowBlur = 40 * o.k; c.strokeStyle = lite; c.lineWidth = 9; box(c, W * 0.09, H * 0.16, W * 0.82, H * 0.68, U * 8); c.stroke(); c.stroke(); c.restore(); const t = fit(c, o.t, { w: W * 0.68, h: H * 0.24, max: U * 15.5 * o.z, weight: 600 }), s = fit(c, o.s, { w: W * 0.66, h: H * 0.16, max: U * 5.6, weight: 400, lead: 1.5, lines: 4 }), ez = U * 22, all = ez + t.h + s.h + U * 8; let y = (H - all) / 2; const al = o.mid ? 'mid' : 0, x = o.mid ? W / 2 : RTL ? W * 0.84 : W * 0.16;
      emo(c, o.e[0], o.mid ? W / 2 : RTL ? x - ez / 2 : x + ez / 2, y + ez / 2, ez); y += ez + U * 5; c.save(); c.shadowColor = '#ffb347'; c.shadowBlur = 36 * o.k; put(c, t, x, y, '#fffbe9', al); c.shadowBlur = 14 * o.k; put(c, t, x, y, '#fffbe9', al); c.restore(); put(c, s, x, y + t.h + U * 3, mix(lite, '#ffffff', 0.6), al);
    },
    box(c, o, lite, deep) {
      c.fillStyle = lite; c.fillRect(0, 0, W, H); if (o.tile) tiles(c, o.e, 0.28); c.fillStyle = 'rgba(255,255,255,.34)'; c.fillRect(W * 0.39, 0, W * 0.22, H); const x = W * 0.11, w = W * 0.78, y = H * 0.18, t = fit(c, o.t, { w: w - U * 12, h: H * 0.23, max: U * 15 * o.z }), s = fit(c, o.s, { w: w - U * 12, h: H * 0.16, max: U * 5.6, weight: 500, lead: 1.5, lines: 4 }), h = t.h + s.h + U * 30;
      c.save(); c.shadowColor = 'rgba(0,0,0,.14)'; c.shadowBlur = 16 * o.k; c.shadowOffsetY = 5 * o.k; c.fillStyle = '#fffefb'; box(c, x, y, w, h, U * 2); c.fill(); c.restore(); const al = o.mid ? 'mid' : 0, tx = o.mid ? W / 2 : RTL ? x + w - U * 6 : x + U * 6; let yy = put(c, t, tx, y + U * 6, '#26231d', al); yy = put(c, s, tx, yy + U * 2, mix(deep, '#888888', 0.35), al) + U * 5; c.fillStyle = '#2b2722'; let bx = x + U * 6; const L = [7, 8, 13, 6, 5, 10, 16, 7, 6, 12, 9, 6]; for (let i = 0; bx < x + w - U * 7; i++) { if (i % 2 === 0) c.fillRect(bx, yy, L[i % 12], U * 10); bx += L[(i * 5) % 12]; }
      emo(c, o.e[0], RTL ? W * 0.19 : W * 0.81, Math.min(H * 0.79, y + h + U * 8), U * 21, 0.14);
    },
    tagc(c, o, lite, deep) {
      c.fillStyle = lite; c.fillRect(0, 0, W, H); if (o.tile) tiles(c, o.e, 0.35); const x = W * 0.12, w = W * 0.76, y = H * 0.185, h = H * 0.655, q = U * 13; c.strokeStyle = deep; c.lineWidth = 9; c.beginPath(); c.moveTo(W / 2, y + U * 6); c.lineTo(W * 0.56, -10); c.stroke(); c.fillStyle = '#fffdf8'; c.beginPath(); c.moveTo(x + w * 0.22, y); c.lineTo(x + w * 0.78, y); c.lineTo(x + w, y + q); c.lineTo(x + w, y + h - 50); c.arcTo(x + w, y + h, x + w - 50, y + h, 50); c.lineTo(x + 50, y + h); c.arcTo(x, y + h, x, y + h - 50, 50); c.lineTo(x, y + q); c.fill();
      c.fillStyle = lite; c.strokeStyle = deep; c.lineWidth = 13; c.beginPath(); c.arc(W / 2, y + U * 7.5, U * 4, 0, 7); c.fill(); c.stroke(); const al = o.mid ? 'mid' : 0, tx = o.mid ? W / 2 : RTL ? x + w - U * 8 : x + U * 8, t = fit(c, o.t, { w: w - U * 16, h: h * 0.36, max: U * 14 * o.z }), yy = put(c, t, tx, y + U * 17, '#24332c', al); put(c, fit(c, o.s, { w: w - U * 16, h: h * 0.2, max: U * 5.3, weight: 500, lead: 1.5, lines: 4 }), tx, yy + U * 1.6, '#6b7a72', al); emo(c, o.e[0], o.mid ? W / 2 : RTL ? x + U * 18 : x + w - U * 18, y + h - U * 14, U * 21);
    },
    list(c, o, lite, deep) {
      c.fillStyle = lite; c.fillRect(0, 0, W, H); if (o.tile) tiles(c, o.e, 0.3); const l = o.s.split('\n').filter(x => x.trim()).slice(0, 5), rows = l.length, al = o.mid ? 'mid' : 0, x = o.mid ? W / 2 : RTL ? W * 0.9 : W * 0.1, rh = Math.min(U * 16, H * 0.42 / Math.max(rows, 1)), t = fit(c, o.t, { w: W * 0.8, h: H * 0.66 - rows * rh - (rows ? U * 5 : 0), max: U * 15 * o.z, lines: rows > 3 ? 2 : 4 }), all = t.h + (rows ? U * 5 + rows * rh : 0) + (rows ? 0 : U * 30); let y = (H - all) / 2; y = put(c, t, x, y, deep, al) + U * 5; if (!rows) return emo(c, o.e[0], W / 2, y + U * 14, U * 26);
      l.forEach((s, i) => { const yy = y + i * rh, h = rh - U * 2.6; c.fillStyle = 'rgba(255,255,255,.84)'; box(c, W * 0.1, yy, W * 0.8, h, U * 4); c.fill(); emo(c, o.e[i % o.e.length], RTL ? W * 0.9 - U * 8.5 : W * 0.1 + U * 8.5, yy + h / 2, Math.min(U * 9, h * 0.66)); const f = fit(c, s, { w: W * 0.8 - U * 21, h: h * 0.9, max: U * 6.6, weight: 600, lines: 1, min: 30 }); put(c, { ...f, l: f.l.slice(0, 1), h: f.z * f.lead }, RTL ? W * 0.9 - U * 16 : W * 0.1 + U * 16, yy + (h - f.z * f.lead) / 2, mix(deep, '#ffffff', 0.12)); });
    },
  };
  const MID = { note: 1, news: 1, shop: 1, stamp: 1, neon: 1, tile: 1 };
  function draw(cv, name, o) {
    const c = cv.getContext('2d'), k = cv.width / W, [lite, deep] = o.pal || OWN[name]; c.setTransform(k, 0, 0, k, 0, 0); c.clearRect(0, 0, W, H);
    M[name](c, { t: o.t, s: (o.s || '').trim(), e: o.e.length ? o.e : [''], z: [1, 0.84, 0.7][o.size || 0], mid: o.mid == null ? !!MID[name] : o.mid, tile: o.tile == null ? (name === 'tile' ? true : false) : o.tile, k }, lite, deep);
  }

  /* ---------- 图案：从写的字里认 ---------- */
  const NEAR = ['📦', '🎁', '⭐', '🔍', '🏷️', '✨'];
  const CJK = /[\u2e80-\u9fff\u0600-\u06ff]/;
  function found(text, weight, into) {
    const low = text.toLowerCase(), words = low.split(/[^\p{L}\p{N}-]+/u).filter(Boolean);
    for (const [e, ks] of window.AMEMOJI) ks.forEach((k, i) => {
      const key = k.toLowerCase(); let n = 0;
      if (CJK.test(key)) n = low.includes(key) ? [...key].length * 2 : 0; else { const p = key.replace(/-/g, ' '); n = p.includes(' ') ? (low.includes(p) ? p.length / 3 : 0) : words.some(w => w === key || (w.length > key.length && w.startsWith(key) && w.length - key.length <= 2)) ? Math.max(1.5, key.length / 2) : 0; }
      if (n) into.set(e, Math.max(into.get(e) || 0, weight * n - i * 0.02));
    });
  }
  function suggest(t, s) {
    const m = new Map(); found(s, 1, m); const b = new Map(); found(t, 3, b); for (const [e, n] of b) m.set(e, (m.get(e) || 0) + n);
    const l = [...m.entries()].sort((a, b) => b[1] - a[1]).map(x => x[0]), out = [...new Set(l.concat(NEAR))]; out.hit = l.length; return out; /* hit：前几个是从字里认出来的，其余是常用的几个 */
  }
  const emojiIn = s => [...new Set(s.match(/\p{Extended_Pictographic}(?:\ufe0f|\u200d\p{Extended_Pictographic}|[\u{1f3fb}-\u{1f3ff}])*/gu) || [])];

  /* ---------- 做字卡的窗 ---------- */
  function open(from, done) {
    const o = { t: [...(from.title || '')].slice(0, BIG).join(''), s: [...(from.note || '')].slice(0, 60).join(''), e: [], pal: null, size: 0, mid: null, tile: null }; let own = false, seed = 0, at = null, step = 1, timer;
    const big = el('input', { class: 'inp', id: 'c-big', value: o.t, placeholder: T.bigPh, 'aria-label': T.big }), cnt = el('em', {}), small = el('textarea', { class: 'ta sm', id: 'c-small', rows: 2, placeholder: T.smallPh, 'aria-label': T.small, maxlength: 80 }); small.value = o.s;
    const row = el('div', { class: 'cems', role: 'group', 'aria-label': T.emoji }), grid = el('div', { class: 'cstyles' }), rest = el('div', { class: 'crest' }), empty = el('p', { class: 'cempty', id: 'c-empty' }, T.start), err = el('div', { class: 'err', role: 'alert' });
    const cvs = STYLES.map(n => { const cv = el('canvas', { width: 360, height: 480, 'aria-hidden': 'true' }); return { n, cv, b: el('button', { type: 'button', class: 'cstyle', 'data-style': n, onclick: () => tune(n) }, cv, el('span', {}, T.n[n])) }; });
    const palOf = i => seed ? PALS[(i + seed) % PALS.length] : null;
    const paint = () => { if (step === 1) cvs.forEach((x, i) => draw(x.cv, x.n, { ...o, pal: palOf(i) })); else if (at) draw(at.cv, at.n, at.o); };
    const soon = () => { clearTimeout(timer); timer = setTimeout(paint, 60); };
    function emojis() {
      const l = suggest(o.t, o.s); if (!own) o.e = l.slice(0, Math.min(3, Math.max(1, l.hit)));
      const show = [...o.e, ...l.filter(e => !o.e.includes(e))].slice(0, 14);
      row.replaceChildren(...show.map(e => chip(e, emojis)), el('button', { type: 'button', class: 'cem more', 'aria-label': T.more, title: T.more, html: ICON.plus, onclick: all }));
    }
    function chip(e, again) {
      const i = o.e.indexOf(e); let held, t;
      const b = el('button', { type: 'button', class: 'cem' + (i >= 0 ? ' on' : ''), 'aria-pressed': i >= 0, 'data-e': e, onclick: () => { if (held) { held = false; return; } own = true; if (i >= 0) o.e = o.e.filter(x => x !== e); else if (o.e.length < MAX) o.e = o.e.concat(e); again(); soon(); } }, e, i >= 0 && o.e.length > 1 ? el('i', {}, String(i + 1)) : null);
      const first = () => { held = true; own = true; o.e = [e, ...o.e.filter(x => x !== e)].slice(0, MAX); if (navigator.vibrate) navigator.vibrate(8); again(); soon(); };
      b.addEventListener('pointerdown', () => { t = setTimeout(first, 450); }); ['pointerup', 'pointerleave', 'pointercancel'].forEach(k => b.addEventListener(k, () => clearTimeout(t))); b.addEventListener('contextmenu', x => x.preventDefault());
      return b;
    }
    /* 全表：按字搜，也收直接输入的 emoji */
    function all() {
      const q = el('input', { class: 'inp', id: 'c-find', placeholder: T.find, 'aria-label': T.find, autocomplete: 'off' }), list = el('div', { class: 'cems all' });
      const show = () => { const s = q.value.trim(), typed = emojiIn(s); let l; if (!s) l = window.AMEMOJI.map(x => x[0]); else { const m = new Map(); found(s, 1, m); const low = s.toLowerCase(); for (const [e, ks] of window.AMEMOJI) if (ks.some(k => k.toLowerCase().startsWith(low))) m.set(e, (m.get(e) || 0) + 1); l = typed.concat([...m.entries()].sort((a, b) => b[1] - a[1]).map(x => x[0])); }
        list.replaceChildren(...(l.length ? [...new Set(l)].map(e => chip(e, show)) : [el('p', { class: 'hint' }, T.none)])); };
      q.addEventListener('input', show); show(); const m = sheetOf(T.more, el('div', { class: 'form' }, q, el('p', { class: 'hint' }, T.hint), list)); const go = () => { emojis(); }; new MutationObserver((_, ob) => { if (!m.mask.isConnected) { ob.disconnect(); go(); } }).observe(document.body, { childList: true }); q.focus();
    }
    const first = el('div', { class: 'cone' }, el('div', { class: 'f' }, el('div', { class: 'unit' }, big, cnt), err), small, empty, rest);
    rest.append(row, el('p', { class: 'hint' }, T.hint), el('div', { class: 'sechead' }, el('h3', {}, T.styles), el('button', { type: 'button', class: 'btn sm', id: 'c-colour', onclick: () => { seed = (seed + 1) % (PALS.length + 1); paint(); } }, T.recolor)), grid);
    grid.append(...cvs.map(x => x.b));
    const second = el('div', { class: 'ctwo', hidden: true }), foot = el('div', { class: 'cfoot', hidden: true });
    const sh = sheetOf(T.t, el('div', { class: 'cmaker' }, first, second)); sh.mask.classList.add('wide', 'cards');
    function tune(n) {
      if (!o.t.trim()) { err.textContent = T.eBig; err.classList.add('on'); big.focus(); return; }
      step = 2; const i = STYLES.indexOf(n), cv = el('canvas', { width: 720, height: 960, role: 'img', 'aria-label': o.t }); at = { n, cv, o: { ...o, e: o.e.slice(), pal: palOf(i) } };
      const seg = (label, id, opts, cur, on) => { const g = el('div', { class: 'seg sm', id, role: 'group', 'aria-label': label }); const lay = c => g.replaceChildren(...opts.map(([k, l]) => el('button', { type: 'button', class: k === c ? 'on' : '', 'aria-pressed': k === c, onclick: () => { on(k); lay(k); paint(); } }, l))); lay(cur); return el('div', { class: 'copt' }, el('b', {}, label), g); };
      const pals = [OWN[n], ...PALS.filter(p => p.join() !== OWN[n].join())], dots = el('div', { class: 'cdots', id: 'c-pal', role: 'group', 'aria-label': T.colour }), layP = () => dots.replaceChildren(...pals.map(p => { const on = (at.o.pal || OWN[n]).join() === p.join(); return el('button', { type: 'button', class: on ? 'on' : '', 'aria-pressed': on, 'aria-label': `${T.colour} ${pals.indexOf(p) + 1}`, style: `background:linear-gradient(135deg,${p[0]} 50%,${p[1]} 50%)`, onclick: () => { at.o.pal = p; layP(); paint(); } }); })); layP();
      const go = el('button', { type: 'button', class: 'btn primary', id: 'c-use', onclick: async () => { go.disabled = true; done(await bake(n, at.o)); sh.close(); } }, T.use);
      second.replaceChildren(el('div', { class: 'cstage' }, cv), el('div', { class: 'cset' }, el('div', { class: 'copt' }, el('b', {}, T.colour), dots), seg(T.tile, 'c-tile', [[true, T.tileOn], [false, T.tileOff]], n === 'tile', k => { at.o.tile = k; }), seg(T.size, 'c-size', T.sizes.map((l, k) => [k, l]), 0, k => { at.o.size = k; }), seg(T.align, 'c-align', [[true, T.mid], [false, T.side]], !!MID[n], k => { at.o.mid = k; }),
        el('div', { class: 'wsend' }, el('button', { type: 'button', class: 'btn', id: 'c-back', onclick: () => { step = 1; at = null; second.hidden = true; first.hidden = false; paint(); } }, T.back), go)));
      first.hidden = true; second.hidden = false; $('.sbody', sh.mask).scrollTop = 0; paint();
    }
    /* 没写大字之前只有两个空格子：图案与样式都等写了才出来 */
    const count = () => { cnt.textContent = `${[...big.value].length} / ${BIG}`; rest.hidden = !big.value.trim(); empty.hidden = !rest.hidden; };
    big.addEventListener('input', e => { if (!e.isComposing && [...big.value].length > BIG) big.value = [...big.value].slice(0, BIG).join(''); o.t = big.value; err.classList.remove('on'); count(); emojis(); soon(); });
    big.addEventListener('compositionend', () => big.dispatchEvent(new Event('input'))); small.addEventListener('input', () => { o.s = small.value; emojis(); soon(); });
    count(); emojis(); paint(); if (!o.t) big.focus();
  }
  async function bake(n, o) {
    const cv = el('canvas', { width: W, height: H }); draw(cv, n, o); const blob = await new Promise(r => cv.toBlob(r, 'image/jpeg', 0.9)), u8 = new Uint8Array(await blob.arrayBuffer());
    const sha = [...new Uint8Array(await crypto.subtle.digest('SHA-256', u8))].map(b => b.toString(16).padStart(2, '0')).join(''); return { u8, sha, url: URL.createObjectURL(blob), w: W, h: H };
  }
  A.cards = { open, draw, suggest, STYLES, T };
})();
