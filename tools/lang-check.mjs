// 语言包的核对：每一条都要在英文里有同名同类的一条（函数对函数、数组同长），各种语言写了同样的条目。
// 买家页上还没翻译的条目另列出来。用法：node tools/lang-check.mjs [--missing]
import { readFileSync } from 'node:fs'; import vm from 'node:vm'; import { fileURLToPath } from 'node:url'; import { join, dirname } from 'node:path';
const web = join(dirname(fileURLToPath(import.meta.url)), '../web'), read = f => readFileSync(join(web, f), 'utf8');
/* 从源码里取出 words({...}, '名') 的那一份对象 */
const cut = (f, part) => { const s = read(f), b = s.indexOf(`}, '${part}')`), a = Math.max(s.lastIndexOf('words({', b), s.lastIndexOf('A.words({', b)); return vm.runInNewContext('const kg=String,num=String;(' + s.slice(s.indexOf('{', a), b + 1) + ')'); };
const EN = { base: cut('base.js', 'base').en, buying: cut('buying.js', 'buying').en, goods: cut('goods.js', 'goods').en, places: cut('places.js', 'places').en, translate: cut('translate.js', 'translate').en, map: cut('worldmap.js', 'map').en };
const packs = {}; for (const l of ['es', 'ar', 'fr', 'id']) { const w = {}; vm.runInNewContext(read(`lang/${l}.js`), { window: w }); packs[l] = w.AMLANG; }
const bad = [], keys = {}, kind = v => Array.isArray(v) ? 'array' : typeof v;
const walk = (l, a, b, at, out) => { for (const k of Object.keys(b)) { const p = at + '.' + k; if (!(k in a)) { bad.push(`${l} ${p}：英文里没有`); continue; } if (kind(a[k]) !== kind(b[k])) { bad.push(`${l} ${p}：${kind(a[k])} 写成了 ${kind(b[k])}`); continue; }
  if (kind(b[k]) === 'object') walk(l, a[k], b[k], p, out); else { out.push(p); if (kind(b[k]) === 'array' && a[k].length !== b[k].length) bad.push(`${l} ${p}：${a[k].length} 条写成 ${b[k].length} 条`); if (typeof b[k] === 'function' && b[k].length !== a[k].length) bad.push(`${l} ${p}：参数个数不同`); if (typeof b[k] === 'string' && !b[k].trim() && a[k].trim()) bad.push(`${l} ${p}：空`); } } };
for (const l of Object.keys(packs)) { keys[l] = []; for (const part of Object.keys(EN)) walk(l, EN[part], packs[l][part], part, keys[l]); keys[l].push(...Object.keys(packs[l].cats).map(k => 'cats.' + k)); }
const all = new Set(Object.values(keys).flat()); for (const k of all) for (const l of Object.keys(packs)) if (!keys[l].includes(k) && !['base.comma', 'base.nt.tg', 'base.ag.kg'].includes(k)) bad.push(`${l} 缺 ${k}`);
if (process.argv.includes('--missing')) { const miss = []; const list = (a, at) => { for (const k of Object.keys(a)) { const p = at + '.' + k; if (kind(a[k]) === 'object') list(a[k], p); else if (!all.has(p)) miss.push(p); } }; for (const part of Object.keys(EN)) list(EN[part], part); console.log(miss.join(' ')); }
console.log(bad.length ? bad.join('\n') : `语言包齐：每种 ${keys.es.length} 条`); process.exit(bad.length ? 1 : 0);
