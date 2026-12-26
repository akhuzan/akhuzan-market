#!/usr/bin/env node
// 各国家与地区的中心点（经纬度），上架页据此估算跨国路程。取面积最大的那一块陆地的形心。
//   node tools/centers.mjs <countries-50m.json>        写 web/centers.json
import { readFileSync, writeFileSync } from 'node:fs'; import { fileURLToPath } from 'node:url'; import { join, dirname } from 'node:path';
const web = join(dirname(fileURLToPath(import.meta.url)), '../web'), topo = JSON.parse(readFileSync(process.argv[2], 'utf8'));
const base = readFileSync(join(web, 'base.js'), 'utf8'), known = base.match(/const ALL_CC = '([A-Z ]+)'/)[1].split(' ');
const { scale: [sx, sy], translate: [tx, ty] } = topo.transform;
const arcs = topo.arcs.map(a => { let x = 0, y = 0; return a.map(([dx, dy]) => [(x += dx) * sx + tx, (y += dy) * sy + ty]); });
const ring = ids => { let o = [], off = 0; for (const i of ids) { const a = i < 0 ? arcs[~i].slice().reverse() : arcs[i]; o = o.concat(a.slice(o.length ? 1 : 0)); } let was = null; return o.map(([x, y]) => { if (was != null && Math.abs(x + off - was) > 180) off -= Math.sign(x + off - was) * 360; was = x + off; return [was, y]; }); };
const shape = r => { let s = 0, cx = 0, cy = 0; for (let i = 0; i < r.length - 1; i++) { const [a, b] = r[i], [c, d] = r[i + 1], k = a * d - c * b; s += k; cx += (a + c) * k; cy += (b + d) * k; } const lat = cy / (3 * s); return { a: Math.abs(s / 2) * Math.cos(lat * Math.PI / 180), at: [lat, ((cx / (3 * s) + 540) % 360) - 180] }; };
const byName = { Kosovo: 'XK' }, out = {};
for (const g of topo.objects.countries.geometries) {
  const c = byName[g.properties.name] || (g.id && new Intl.Locale('und-' + g.id).region); if (!c || out[c]) continue;
  const l = (g.type === 'Polygon' ? [g.arcs] : g.arcs).map(p => shape(ring(p[0]))).sort((a, b) => b.a - a.a); out[c] = l[0].at.map(v => Math.round(v * 10) / 10);
}
/* 数据里画在本国名下、或没有画出来的远处属地 */
Object.assign(out, { GF: [4, -53], GP: [16.2, -61.5], MQ: [14.6, -61], RE: [-21.1, 55.5], YT: [-12.8, 45.1], BQ: [12.2, -68.2], SJ: [78.5, 18], GI: [36.1, -5.4], CC: [-12.2, 96.8], CX: [-10.5, 105.7], TK: [-9.2, -171.8], TV: [-8.5, 179.2], UM: [19.3, 166.6], BV: [-54.4, 3.4], AQ: [-80, 0] });
const put = Object.fromEntries(known.concat('XK').filter(c => out[c]).sort().map(c => [c, out[c]])), miss = known.filter(c => !out[c]); if (miss.length) { console.error('缺', miss.join(' ')); process.exit(1); }
writeFileSync(join(web, 'centers.json'), JSON.stringify(put) + '\n'); console.log(Object.keys(put).length);
