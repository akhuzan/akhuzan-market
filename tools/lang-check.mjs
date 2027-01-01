// 语言包的核对：每一条都要在英文里有同名同类的一条（函数对函数、数组同长），各种语言写了同样的条目。
// 还没翻译的条目另列出来。用法：node tools/lang-check.mjs [--missing]
import { readFileSync } from 'node:fs'; import vm from 'node:vm'; import { fileURLToPath } from 'node:url'; import { join, dirname } from 'node:path';
const web = join(dirname(fileURLToPath(import.meta.url)), '../web'), read = f => readFileSync(join(web, f), 'utf8');
/* 从源码里取出 words({...}, '名') 的那一份对象 */
const cut = (f, part) => { const s = read(f), b = s.indexOf(`}, '${part}')`), a = Math.max(s.lastIndexOf('words({', b), s.lastIndexOf('A.words({', b)); return vm.runInNewContext('const kg=String,num=String;(' + s.slice(s.indexOf('{', a), b + 1) + ')'); };
const EN = { base: cut('base.js', 'base').en, buying: cut('buying.js', 'buying').en, goods: cut('goods.js', 'goods').en, connect: cut('connect.js', 'connect').en, wants: cut('wants.js', 'wants').en, cards: cut('cards.js', 'cards').en, returns: cut('returns.js', 'returns').en, share: cut('share.js', 'share').en, agent: cut('agent.js', 'agent').en, places: cut('places.js', 'places').en, translate: cut('translate.js', 'translate').en, map: cut('worldmap.js', 'map').en };
/* 两份包叠在一起；同一条写在两份里算错 */
const bad = [], isObj = v => v && typeof v === 'object' && !Array.isArray(v);
const join2 = (a, b, at) => { const o = { ...a }; for (const k of Object.keys(b)) { if (isObj(o[k]) && isObj(b[k])) o[k] = join2(o[k], b[k], at + '.' + k); else { if (k in o) bad.push(`${at}.${k}：两份包里都有`); o[k] = b[k]; } } return o; };
const packs = {}; for (const l of ['es', 'ar', 'fr', 'id']) { const w = {}; for (const f of [l, l + '-more']) vm.runInNewContext(read(`lang/${f}.js`), { window: w }); packs[l] = join2(w.AMLANG, w.AMLANG2, l); }
const keys = {}, kind = v => Array.isArray(v) ? 'array' : typeof v;
const walk = (l, a, b, at, out) => { for (const k of Object.keys(b)) { const p = at + '.' + k; if (!(k in a)) { bad.push(`${l} ${p}：英文里没有`); continue; } if (kind(a[k]) !== kind(b[k])) { bad.push(`${l} ${p}：${kind(a[k])} 写成了 ${kind(b[k])}`); continue; }
  if (kind(b[k]) === 'object') walk(l, a[k], b[k], p, out); else { out.push(p); if (kind(b[k]) === 'array' && a[k].length !== b[k].length) bad.push(`${l} ${p}：${a[k].length} 条写成 ${b[k].length} 条`); if (typeof b[k] === 'function' && b[k].length !== a[k].length) bad.push(`${l} ${p}：参数个数不同`); if (typeof b[k] === 'string' && !b[k].trim() && a[k].trim()) bad.push(`${l} ${p}：空`); } } };
for (const l of Object.keys(packs)) { keys[l] = []; for (const part of Object.keys(EN)) walk(l, EN[part], packs[l][part], part, keys[l]); keys[l].push(...Object.keys(packs[l].cats).map(k => 'cats.' + k)); }
const all = new Set(Object.values(keys).flat()); for (const k of all) for (const l of Object.keys(packs)) if (!keys[l].includes(k) && !['base.comma', 'base.nt.tg', 'base.ag.kg'].includes(k)) bad.push(`${l} 缺 ${k}`);
if (process.argv.includes('--missing')) { const miss = []; const list = (a, at) => { for (const k of Object.keys(a)) { const p = at + '.' + k; if (kind(a[k]) === 'object') list(a[k], p); else if (!all.has(p)) miss.push(p); } }; for (const part of Object.keys(EN)) list(EN[part], part); console.log(miss.join(' ')); }
/* 站上给的 Eravon 安装包写在两处：网页读 places.js，手机应用读 eravon.json。两处须是同一份 */
const apk = read('places.js').match(/const APK = \{ v: '([^']+)', mb: (\d+), url: '([^']+)', sha: '([0-9a-f]{64})' \}/), ej = JSON.parse(read('eravon.json'));
if (!apk || apk[1] !== ej.v || apk[3] !== ej.url || apk[4] !== ej.sha256 || +apk[2] !== Math.round(ej.size / 1048576)) bad.push('places.js 与 eravon.json 里的 Eravon 安装包不一致');
console.log(bad.length ? bad.join('\n') : `语言包齐：每种 ${keys.es.length} 条`); process.exit(bad.length ? 1 : 0);
