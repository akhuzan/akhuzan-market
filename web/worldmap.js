/* 圣山市场 · 世界地图：一位代购寄往哪些国家，或各国有几位代购。形状在 world.json（tools/world-map.mjs 生成），用到时才取。
   颜色只有一种由浅到深：没有、1 位、2 位、3 位及以上；深色界面由暗到亮。太小的国家画成圆点。
   同样的内容在国家选择器里逐国列着，看不见地图的人用那一份。部件在 AM.map。 */
(function () {
  'use strict';
  const A = window.AM, { $$, el, icon, ICON, S } = A, P = A.pl, NS = 'http://www.w3.org/2000/svg';
  const T = A.words({ en: { world: 'World', covers: n => n === 1 ? 'Ships to 1 country or region' : `Ships to ${n} countries and regions`, none: 'No destinations chosen', yes: 'Shipped to', no: 'Not shipped to', see: 'See agents', lv: ['No agent', '1 agent', '2 agents', '3 or more'], label: 'Where parcels go', zin: 'Zoom in', zout: 'Zoom out', hint: 'Choose a country on the map to add or remove it.' },
    zh: { world: '全球', covers: n => `寄往 ${n} 个国家和地区`, none: '尚未选择寄送地', yes: '可以寄到', no: '不寄', see: '看代购', lv: ['暂无', '1 位', '2 位', '3 位及以上'], label: '寄送范围', zin: '放大', zout: '缩小', hint: '在地图上点国家，可以直接加上或去掉。' } }, 'map');
  let dataP = null;
  const data = () => (dataP = dataP || fetch(A.ROOT + 'world.json').then(r => { if (!r.ok) throw new Error(r.status); return r.json(); }).catch(e => { dataP = null; throw e; }));
  const s = (t, a) => { const n = document.createElementNS(NS, t); for (const k in a) n.setAttribute(k, a[k]); return n; };
  const regionOf = cc => P.REGS.find(r => P.REG[r].includes(cc)) || (cc === 'CN' ? 'as' : null);

  /* value() 交回一个 Map（各国几位）或一个 Set（寄往哪些）；onpick 有时可以点；focus() 是买家所在的国家，描一圈并把镜头移过去 */
  function worldMap({ value, onpick, focus, act }) {
    const svg = s('svg', { role: 'img', 'aria-label': T.label, preserveAspectRatio: 'xMidYMid meet' }), frame = el('div', { class: 'wmap' }), regs = el('div', { class: 'wregs' }), cap = el('div', { class: 'wcap', 'aria-live': 'polite' });
    const box = el('div', { class: 'wmapbox' }, frame, cap, regs); frame.append(svg);
    let d = null, reg = 'all', at = null, touch = false; const shapes = new Map();
    const count = () => value() instanceof Map, n = cc => { const v = value(); return v instanceof Map ? v.get(cc) || 0 : v.has(cc) ? 1 : 0; };
    const lvl = cc => count() ? Math.min(3, n(cc)) : n(cc) ? 2 : 0;
    const home = () => (focus && focus()) || null;
    /* 镜头：正在看的那一块 [左, 上, 宽, 高]，宽高比始终与画框一致，不出地图的边 */
    let cam = null, anim = 0; const MAX = 12;
    const fit = ([x, y, w, h]) => { const W = d.w, H = d.h; w = Math.min(W, Math.max(W / MAX, w)); h = w * H / W; return [Math.max(0, Math.min(W - w, x)), Math.max(0, Math.min(H - h, y)), w, h]; };
    const set = c => { cam = fit(c); svg.setAttribute('viewBox', cam.map(z => (z * 10).toFixed(1)).join(' ')); const wide = cam[2] > d.w - 0.5; frame.classList.toggle('zoomed', !wide); zout.disabled = wide; zin.disabled = cam[2] < d.w / MAX + 0.01; };
    const mark = r => { reg = r; $$('button', regs).forEach(b => { const on = b.dataset.r === r; b.classList.toggle('on', on); b.setAttribute('aria-pressed', on); }); };
    function glide(to, slow) { const me = ++anim, from = cam, t0 = performance.now(); to = fit(to);
      if (!slow || !from || document.hidden || matchMedia('(prefers-reduced-motion:reduce)').matches) return set(to);
      (function step(t) { if (me !== anim) return; const p = Math.max(0, Math.min(1, (t - t0) / 300)), e = 1 - (1 - p) ** 3; set(to.map((q, k) => from[k] + (q - from[k]) * e)); if (p < 1) requestAnimationFrame(step); })(t0); }
    function view(r, slow) {
      const k = d.w / d.h; let [x, y, w, h] = d.view[r];
      if (w / h < k) { const nw = h * k; x -= (nw - w) / 2; w = nw; } else { const nh = w / k; y -= (nh - h) / 2; h = nh; }
      mark(r); glide([x, y, w, h], slow);
    }
    /* 以画面上的一点为中心放大 f 倍；那一点下面的地方不动 */
    function zoom(f, px, py, slow) { const b = svg.getBoundingClientRect(), u = px == null ? 0.5 : (px - b.left) / b.width, v = py == null ? 0.5 : (py - b.top) / b.height, w = Math.min(d.w, Math.max(d.w / MAX, cam[2] / f)), h = w * d.h / d.w; mark(w > d.w - 0.5 ? 'all' : null); glide([cam[0] + (cam[2] - w) * u, cam[1] + (cam[3] - h) * v, w, h], slow); }
    const zin = el('button', { type: 'button', 'aria-label': T.zin, title: T.zin, html: ICON.plus, onclick: () => zoom(1.8, null, null, true) }), zout = el('button', { type: 'button', 'aria-label': T.zout, title: T.zout, html: ICON.minus, disabled: true, onclick: () => zoom(1 / 1.8, null, null, true) });
    frame.append(el('div', { class: 'wzoom' }, zin, zout));
    /* 拖动与双指缩放。没放大时，手机上一根手指照旧滚动页面；放大之后才归地图。鼠标滚轮要先在地图上点过、拖过，或按住 Ctrl、⌘，
       免得滚动页面经过时被它截住；移开就放手 */
    const on = new Map(); let moved = false, last = null, held = false;
    const span = () => { const [a, b] = [...on.values()]; return { x: (a[0] + b[0]) / 2, y: (a[1] + b[1]) / 2, d: Math.hypot(a[0] - b[0], a[1] - b[1]) || 1 }; };
    svg.addEventListener('pointerdown', e => { if (!d || (e.pointerType === 'mouse' && e.button)) return; touch = e.pointerType !== 'mouse'; if (!on.size) moved = false; on.set(e.pointerId, [e.clientX, e.clientY]); last = on.size === 2 ? span() : [e.clientX, e.clientY]; });
    svg.addEventListener('pointermove', e => {
      if (!on.has(e.pointerId)) return; const b = svg.getBoundingClientRect(), k = cam[2] / b.width; on.set(e.pointerId, [e.clientX, e.clientY]);
      if (on.size === 2) { const n = span(); anim++; moved = true; const w = Math.min(d.w, Math.max(d.w / MAX, cam[2] * last.d / n.d)), h = w * d.h / d.w, u = (n.x - b.left) / b.width, v = (n.y - b.top) / b.height; set([cam[0] - (n.x - last.x) * k + (cam[2] - w) * u, cam[1] - (n.y - last.y) * k + (cam[3] - h) * v, w, h]); mark(w > d.w - 0.5 ? 'all' : null); last = n; return; }
      const dx = e.clientX - last[0], dy = e.clientY - last[1]; if (!moved && Math.hypot(dx, dy) < 5) return;
      if (cam[2] > d.w - 0.5) { if (!touch) moved = true; return; }
      if (!moved) { moved = held = true; at = null; try { svg.setPointerCapture(e.pointerId); } catch (x) { } frame.classList.add('drag'); mark(null); }
      anim++; set([cam[0] - dx * k, cam[1] - dy * k, cam[2], cam[3]]); last = [e.clientX, e.clientY];
    });
    const up = e => { if (!on.delete(e.pointerId)) return; if (on.size === 1) last = [...on.values()][0]; if (!on.size) { frame.classList.remove('drag'); setTimeout(() => { moved = false; }, 0); } };
    svg.addEventListener('pointerup', up); svg.addEventListener('pointercancel', up);
    frame.addEventListener('pointerleave', () => { held = false; });
    frame.addEventListener('wheel', e => { if (!d || !(e.ctrlKey || e.metaKey || held)) return; e.preventDefault(); zoom(Math.exp(-Math.max(-60, Math.min(60, e.deltaY * (e.deltaMode ? 16 : 1))) * (e.ctrlKey ? 0.012 : 0.005)), e.clientX, e.clientY); }, { passive: false });
    /* 双击放大；手机上双击同样。已经是最大时双击回到全球 */
    let tapAt = 0, tapXY = [0, 0];
    svg.addEventListener('click', e => { if (moved) { e.stopImmediatePropagation(); return; } held = true; const t = performance.now(), twice = t - tapAt < 320 && Math.hypot(e.clientX - tapXY[0], e.clientY - tapXY[1]) < 24; tapAt = twice ? 0 : t; tapXY = [e.clientX, e.clientY]; if (twice && !hit(e)) zoom(2, e.clientX, e.clientY, true); }, true);
    function say() {
      const cc = at || null;
      if (!cc) { const v = value(); return cap.replaceChildren(...(count() ? [el('span', { class: 'wlegend' }, T.lv.map((t, i) => el('span', {}, el('i', { class: 'l' + i }), t)))] : [el('b', {}, v.size ? T.covers([...v].filter(c => c !== 'CN').length) : T.none)])); }
      const k = n(cc); cap.replaceChildren(P.flag(cc), el('b', {}, P.nameOf(cc)), el('span', { class: k ? 'ok' : 'faint' }, count() ? (k ? P.T.agents(k) : P.T.no) : k ? T.yes : T.no), touch && act && onpick ? el('button', { type: 'button', class: 'btn sm', onclick: () => onpick(cc) }, T.see) : null);
    }
    function paint() { if (!d) return; const h = home(); for (const [cc, l] of shapes) for (const e of l) { if (e.classList.contains('hit')) continue; e.setAttribute('class', `${e.dataset.k} l${lvl(cc)}${cc === h ? ' me' : ''}${cc === at ? ' at' : ''}`); } say(); }
    const hit = e => { const x = e.target.closest('[data-cc]'); return x ? x.dataset.cc : null; };
    const point = cc => { if (cc === at) return; at = cc; paint(); };
    svg.addEventListener('pointerover', e => { if (e.pointerType === 'mouse' && !on.size) { touch = false; point(hit(e)); } }); svg.addEventListener('pointerleave', e => { if (e.pointerType === 'mouse') point(null); });
    svg.addEventListener('click', e => { const cc = hit(e); if (!cc) return point(null); if (touch) { at = null; point(cc); if (act) return; } if (onpick) { onpick(cc); paint(); } });
    if (onpick) svg.classList.add('can');
    regs.append(...['all', ...P.REGS].map(r => el('button', { type: 'button', class: 'chip', 'data-r': r, onclick: () => view(r, true) }, r === 'all' ? T.world : P.T.r[r])));
    data().then(j => {
      d = j; frame.style.aspectRatio = `${j.w} / ${j.h}`; const land = s('g', {}), dots = s('g', {});
      const put = (cc, e, k) => { e.dataset.cc = cc; e.dataset.k = k; if (!shapes.has(cc)) shapes.set(cc, []); shapes.get(cc).push(e); };
      for (const [cc, p] of Object.entries(j.p)) { const e = s('path', { d: p, class: 'land l0' }); if (cc !== '-') put(cc, e, 'land'); land.append(e); }
      for (const [cc, [x, y]] of Object.entries(j.d)) { const q = `M${x} ${y}h0`, big = s('path', { d: q, class: 'hit' }), e = s('path', { d: q, class: 'dot l0' }); big.dataset.cc = cc; dots.append(big, e); put(cc, e, 'dot'); }
      svg.append(land, dots); set([0, 0, j.w, j.h]); view(home() ? regionOf(home()) || 'all' : 'all'); paint();
    }, () => { frame.replaceChildren(el('div', { class: 'empty-s' }, S.netErr)); });
    say();
    return { el: box, paint, look: cc => { if (d) view(cc ? regionOf(cc) || 'all' : 'all', true); paint(); } };
  }
  A.map = { T, worldMap, coverOf: ag => new Set([...(ag.home === false ? [] : ['CN']), ...((ag.ship && ag.ship.to) || [])]) };
})();
