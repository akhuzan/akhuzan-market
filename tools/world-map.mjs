#!/usr/bin/env node
// 把公开的国界数据（world-atlas 2.0.2 的 countries-50m.json，ISC 许可；原始数据 Natural Earth，公有领域）
// 压成网站用的一份：Miller 投影，去掉南极洲，相邻国家共用的边一起化简，每个国家或地区一条 SVG 路径；小到画不出形状的不画，在选择器里选。
//   node tools/world-map.mjs <countries-50m.json>        写 web/world.json
import { readFileSync, writeFileSync } from 'node:fs'; import { fileURLToPath } from 'node:url'; import { join, dirname } from 'node:path';
const web = join(dirname(fileURLToPath(import.meta.url)), '../web'), topo = JSON.parse(readFileSync(process.argv[2], 'utf8'));
const src = readFileSync(join(web, 'places.js'), 'utf8'), reg = src.slice(src.indexOf('const REG = '), src.indexOf('};', src.indexOf('const REG = ')));
const known = new Set([...reg.matchAll(/'([A-Z ]+)'/g)].flatMap(m => m[1].split(' ')));

/* Miller 投影：各地的样子是平常地图上看惯的，高纬度也不压扁。左右两边从白令海峡（西经 168.4 度）分开，每一块陆地整块归到一边，不切成两半；
   顶上留到最北的岸线以上，不切平。宽 1000 */
const K = 1000 / (2 * Math.PI), my = lat => 1.25 * Math.log(Math.tan(Math.PI / 4 + 0.4 * lat * Math.PI / 180)), TOP = my(84.6), CUT = 11.6, xy = (lon, lat) => [500 + (lon - CUT) * Math.PI / 180 * K, (TOP - my(Math.max(-88, Math.min(88, lat)))) * K], H = Math.ceil(xy(0, -57)[1]);

const { scale: [sx, sy], translate: [tx, ty] } = topo.transform;
/* 一条边化简：Visvalingam 的做法，反复去掉与左右两点围成的三角形最小的那一点。角越尖的点，面积打的折越多，所以细长的峡湾、
   海岬上的尖角先走，留下的是大的轮廓；按距离取舍的做法正好相反，专留尖点，岸线会成一排毛刺。
   北纬 58 度以北这个投影把岸线放大，门槛随放大的倍数提高，看起来与低纬度一样疏密。两国共用一条边，化简之后还是同一条 */
const grow = y => { const lat = 2.5 * (Math.atan(Math.exp((TOP - y / K) / 1.25)) - Math.PI / 4) * 180 / Math.PI; return lat <= 58 ? 1 : (Math.cos(58 * Math.PI / 180) / Math.cos(Math.min(84, lat) * Math.PI / 180)) ** 2 * (1 + (lat - 58) / 9); };
const slim = (p, e) => {
  const n = p.length; if (n < 3) return p; const L = p.map((_, i) => i - 1), N = p.map((_, i) => i + 1), gone = new Uint8Array(n);
  const w = i => { const a = p[L[i]], b = p[i], c = p[N[i]], ux = a[0] - b[0], uy = a[1] - b[1], vx = c[0] - b[0], vy = c[1] - b[1], ar = Math.abs(ux * vy - uy * vx) / 2, cs = (ux * vx + uy * vy) / (Math.hypot(ux, uy) * Math.hypot(vx, vy) || 1); return ar * (cs > 0 ? 1 - 0.85 * cs : 1) / grow(b[1]); };
  const heap = [], up = i => { while (i) { const q = (i - 1) >> 1; if (heap[q][0] <= heap[i][0]) break; [heap[q], heap[i]] = [heap[i], heap[q]]; i = q; } }, push = x => { heap.push(x); up(heap.length - 1); };
  const pop = () => { const t = heap[0], x = heap.pop(); if (heap.length) { heap[0] = x; for (let i = 0; ;) { let k = i; for (const q of [2 * i + 1, 2 * i + 2]) if (q < heap.length && heap[q][0] < heap[k][0]) k = q; if (k === i) break; [heap[k], heap[i]] = [heap[i], heap[k]]; i = k; } } return t; };
  const cur = p.map((_, i) => i && i < n - 1 ? w(i) : Infinity); for (let i = 1; i < n - 1; i++) push([cur[i], i]);
  while (heap.length) { const [v, i] = pop(); if (gone[i] || v !== cur[i]) continue; if (v > e) break; gone[i] = 1; const a = L[i], b = N[i]; N[a] = b; L[b] = a; for (const q of [a, b]) if (q > 0 && q < n - 1) { cur[q] = Math.max(v, w(q)); push([cur[q], q]); } }
  return p.filter((_, i) => !gone[i]);
};
/* 跨过日界线的边，经度接成连续的 */
const arcs = topo.arcs.map(a => { let x = 0, y = 0, off = 0, was = null; return a.map(([dx, dy]) => { const lon = (x += dx) * sx + tx; if (was != null && Math.abs(lon - was) > 180) off -= Math.sign(lon - was) * 360; was = lon; return [lon + off, (y += dy) * sy + ty]; }); });
const flat = arcs.map(a => a.map(p => xy(...p))), thin = flat.map(a => slim(a, 0.09));
const ring = (ids, set, round) => { const o = []; for (const i of ids) { const a = i < 0 ? set[~i].slice().reverse() : set[i], k = o.length && round ? Math.round((o.at(-1)[0] - a[0][0]) / round) * round : 0, b = k ? a.map(p => [p[0] + k, p[1]]) : a; o.push(...(o.length ? b.slice(1) : b)); } if (!round) return o; const k = -Math.floor(mid(o)[0] / round) * round; return k ? o.map(p => [p[0] + k, p[1]]) : o; };
const area = r => { let s = 0; for (let i = 0; i < r.length; i++) { const [a, b] = r[i], [c, d] = r[(i + 1) % r.length]; s += a * d - c * b; } return Math.abs(s / 2); };
const mid = r => [r.reduce((a, p) => a + p[0], 0) / r.length, r.reduce((a, p) => a + p[1], 0) / r.length];

/* 代码：数字码由 ICU 折成两位码；没有码的几处归到所在的地方。法国、荷兰、挪威的远处属地按位置拆出来 */
const byName = { Kosovo: 'XK', Somaliland: 'SO', 'N. Cyprus': 'CY' }, skip = new Set(['AQ']);
const code = g => byName[g.properties.name] || (g.id && new Intl.Locale('und-' + g.id).region) || '';
const AWAY = { FR: [['GF', -53, 4, 5], ['GP', -61.5, 16.2, 0.9], ['MQ', -61, 14.6, 0.9], ['RE', 55.5, -21.1, 2], ['YT', 45.1, -12.8, 2]], NL: [['BQ', -68.2, 12.2, 1], ['BQ', -63.1, 17.6, 1]], NO: [['SJ', 18, 78.5, 6.9], ['SJ', -8.5, 71, 3]] };
/* 小到在这个尺寸上画不出形状的，地图上不画，选择器里照样能选。名单之外少了哪一个，多半是归错了地方，停下来 */
const TINY = 'AD AG AI AS AW AX BB BH BL BM BQ CC CK CV CW CX DM FM FO GD GG GI GP GU HK IM JE KI KM KN KY LC LI MC MF MH MO MP MQ MS MT MU MV NF NR NU PF PM PN PW SC SG SH SM ST SX TC TK TO TV VA VC VG VI WF WS YT'.split(' ');
const parts = new Map(), add = (c, poly) => { if (!parts.has(c)) parts.set(c, []); parts.get(c).push(poly); };
for (const g of topo.objects.countries.geometries) {
  const c = code(g); if (skip.has(c)) continue;
  for (const poly of g.type === 'Polygon' ? [g.arcs] : g.arcs) {
    const [lon, lat] = mid(ring(poly[0], arcs)), away = (AWAY[c] || []).find(([, x, y, r]) => Math.abs(lon - x) < r && Math.abs(lat - y) < r); add(away ? away[0] : known.has(c) || c === 'CN' ? c : '', poly);
  }
}
const n1 = v => Math.round(v * 10), P = {};
/* 每条边被哪几个国家用着：两个不同的国家共用的才是国界，只画一次；海岸线与同一国家内部的不画 */
const owner = new Map(), own = (i, c) => { const k = i < 0 ? ~i : i; if (!owner.has(k)) owner.set(k, new Set()); owner.get(k).add(c); };
const path = (polys, c) => { let out = ''; for (const poly of polys) for (const ids of poly) { const f = ring(ids, flat, 1000), r = ring(ids, thin, 1000); if (r.length < 4 || area(f) / grow(mid(f)[1]) < 1.6) continue; if (r.some((p, i) => i && Math.abs(p[0] - r[i - 1][0]) > 500)) throw new Error('有一块陆地跨过了切线'); ids.forEach(i => own(i, c)); let [px, py] = r[0].map(n1); out += `M${px} ${py}l`; const seg = []; for (const p of r.slice(1, -1)) { const [x, y] = p.map(n1); if (x === px && y === py) continue; seg.push(`${x - px} ${y - py}`); px = x; py = y; } out += seg.join(' ').replace(/ -/g, '-') + 'z'; } return out; };
for (const [c, polys] of parts) {
  const d = path(polys, c || '-'); if (d) P[c || '-'] = d;
}
/* 国界：各条共用的边单独成一条路径，叠在各国的颜色之上，处处一样粗、一样深 */
const line = []; for (const [k, s] of owner) { if (s.size < 2) continue; const a = thin[k], off = a.every(p => p[0] < 0) ? 1000 : a.every(p => p[0] > 1000) ? -1000 : 0; let [px, py] = [a[0][0] + off, a[0][1]].map(n1); const seg = []; let head = `M${px} ${py}l`; for (const p of a.slice(1)) { const [x, y] = [p[0] + off, p[1]].map(n1); if (x === px && y === py) continue; seg.push(`${x - px} ${y - py}`); px = x; py = y; } if (seg.length) line.push(head + seg.join(' ').replace(/ -/g, '-')); }
const B = line.join('');
/* 各洲的取景框 */
const BOX = { la: [-118, 33, -34, -56], me: [24, 43, 64, 11], af: [-27, 38.5, 60, -36], as: [44, 56, 150, -12], eu: [-25, 71.5, 46, 34], na: [-168.3, 78, -52, 23], oc: [110, 16, 188, -48] }, view = { all: [0, 0, 1000, H] };
for (const [k, [a, b, c, d]] of Object.entries(BOX)) { const pts = []; for (let i = 0; i <= 12; i++) pts.push(xy(a + (c - a) * i / 12, b), xy(a + (c - a) * i / 12, d), xy(a, b + (d - b) * i / 12), xy(c, b + (d - b) * i / 12)); const x = pts.map(p => p[0]), y = pts.map(p => p[1]), x0 = Math.max(0, Math.min(...x)), y0 = Math.max(0, Math.min(...y)); view[k] = [x0, y0, Math.min(1000, Math.max(...x)) - x0, Math.min(H, Math.max(...y)) - y0].map(v => Math.round(v)); }
const miss = [...known].filter(c => !P[c] && !TINY.includes(c)); if (miss.length) { console.error('缺', miss.join(' ')); process.exit(1); }
const out = JSON.stringify({ source: 'world-atlas 2.0.2 (ISC); Natural Earth (public domain)', w: 1000, h: H, view, p: P, b: B }); writeFileSync(join(web, 'world.json'), out + '\n');
console.log(`${Object.keys(P).length} 条路径，${line.length} 段国界，${(out.length / 1024).toFixed(0)} KB，高 ${H}`, view);
