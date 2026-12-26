/* 圣山市场 · 世界地图：一位代购寄往哪些国家，或各国有几位代购。形状在 world.json（tools/world-map.mjs 生成），用到时才取。
   颜色只有一种由浅到深：没有、1 位、2 位、3 位及以上；深色界面由暗到亮。太小的国家画成圆点。
   同样的内容在国家选择器里逐国列着，看不见地图的人用那一份。部件在 AM.map。 */
(function () {
  'use strict';
  const A = window.AM, { $$, el, icon, ICON, S } = A, P = A.pl, NS = 'http://www.w3.org/2000/svg';
  const T = A.words({ en: { world: 'World', covers: n => n === 1 ? 'Ships to 1 country or region' : `Ships to ${n} countries and regions`, none: 'No destinations chosen', yes: 'Shipped to', no: 'Not shipped to', see: 'See agents', lv: ['No agent', '1 agent', '2 agents', '3 or more'], label: 'Where parcels go', hint: 'Choose a country on the map to add or remove it.' },
    zh: { world: '全球', covers: n => `寄往 ${n} 个国家和地区`, none: '尚未选择寄送地', yes: '可以寄到', no: '不寄', see: '看代购', lv: ['暂无', '1 位', '2 位', '3 位及以上'], label: '寄送范围', hint: '在地图上点国家，可以直接加上或去掉。' } }, 'map');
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
    function view(r, slow) {
      reg = r; const v = d.view[r].slice(), W = d.w, H = d.h, k = W / H; let [x, y, w, h] = v; /* 取景框凑成同一个宽高比，切换时版面不动 */
      if (w / h < k) { const nw = h * k; x -= (nw - w) / 2; w = nw; } else { const nh = w / k; y -= (nh - h) / 2; h = nh; }
      if (w >= W) { x = 0; y = 0; w = W; h = H; } x = Math.max(0, Math.min(W - w, x)); y = Math.max(0, Math.min(H - h, y));
      const to = [x, y, w, h].map(q => q * 10), from = (svg.getAttribute('viewBox') || '').split(' ').map(Number), t0 = performance.now();
      const set = q => svg.setAttribute('viewBox', q.map(z => z.toFixed(1)).join(' '));
      if (!slow || from.length < 4 || document.hidden || matchMedia('(prefers-reduced-motion:reduce)').matches) set(to);
      else (function step(t) { const p = Math.min(1, (t - t0) / 320), e = 1 - (1 - p) ** 3; set(to.map((q, i) => from[i] + (q - from[i]) * e)); if (p < 1 && reg === r) requestAnimationFrame(step); })(t0);
      $$('button', regs).forEach(b => { const on = b.dataset.r === r; b.classList.toggle('on', on); b.setAttribute('aria-pressed', on); });
    }
    function say() {
      const cc = at || null;
      if (!cc) { const v = value(); return cap.replaceChildren(...(count() ? [el('span', { class: 'wlegend' }, T.lv.map((t, i) => el('span', {}, el('i', { class: 'l' + i }), t)))] : [el('b', {}, v.size ? T.covers([...v].filter(c => c !== 'CN').length) : T.none)])); }
      const k = n(cc); cap.replaceChildren(P.flag(cc), el('b', {}, P.nameOf(cc)), el('span', { class: k ? 'ok' : 'faint' }, count() ? (k ? P.T.agents(k) : P.T.no) : k ? T.yes : T.no), touch && act && onpick ? el('button', { type: 'button', class: 'btn sm', onclick: () => onpick(cc) }, T.see) : null);
    }
    function paint() { if (!d) return; const h = home(); for (const [cc, l] of shapes) for (const e of l) { if (e.classList.contains('hit')) continue; e.setAttribute('class', `${e.dataset.k} l${lvl(cc)}${cc === h ? ' me' : ''}${cc === at ? ' at' : ''}`); } say(); }
    const hit = e => { const x = e.target.closest('[data-cc]'); return x ? x.dataset.cc : null; };
    const point = cc => { if (cc === at) return; at = cc; paint(); };
    svg.addEventListener('pointerover', e => { if (e.pointerType === 'mouse') { touch = false; point(hit(e)); } }); svg.addEventListener('pointerleave', e => { if (e.pointerType === 'mouse') point(null); });
    svg.addEventListener('pointerdown', e => { touch = e.pointerType !== 'mouse'; });
    svg.addEventListener('click', e => { const cc = hit(e); if (!cc) return point(null); if (touch) { at = null; point(cc); if (act) return; } if (onpick) { onpick(cc); paint(); } });
    if (onpick) svg.classList.add('can');
    regs.append(...['all', ...P.REGS].map(r => el('button', { type: 'button', class: 'chip', 'data-r': r, onclick: () => view(r, true) }, r === 'all' ? T.world : P.T.r[r])));
    data().then(j => {
      d = j; frame.style.aspectRatio = `${j.w} / ${j.h}`; const land = s('g', {}), dots = s('g', {});
      const put = (cc, e, k) => { e.dataset.cc = cc; e.dataset.k = k; if (!shapes.has(cc)) shapes.set(cc, []); shapes.get(cc).push(e); };
      for (const [cc, p] of Object.entries(j.p)) { const e = s('path', { d: p, class: 'land l0' }); if (cc !== '-') put(cc, e, 'land'); land.append(e); }
      for (const [cc, [x, y]] of Object.entries(j.d)) { const q = `M${x} ${y}h0`, big = s('path', { d: q, class: 'hit' }), e = s('path', { d: q, class: 'dot l0' }); big.dataset.cc = cc; dots.append(big, e); put(cc, e, 'dot'); }
      svg.append(land, dots); view(home() ? regionOf(home()) || 'all' : 'all'); paint();
    }, () => { frame.replaceChildren(el('div', { class: 'empty-s' }, S.netErr)); });
    say();
    return { el: box, paint, look: cc => { if (d) view(cc ? regionOf(cc) || 'all' : 'all', true); paint(); } };
  }
  A.map = { T, worldMap, coverOf: ag => new Set([...(ag.home === false ? [] : ['CN']), ...((ag.ship && ag.ship.to) || [])]) };
})();
