#!/usr/bin/env node
// 从仓库的 web/ 做出应用包里的页面：
//   去掉网页的顶栏、页脚、手机页签与只给浏览器看的几段；换上应用的标题栏、样式与脚本；几份脚本合成一份。
//   web/ 一字不动，网站改了，重新跑一遍就跟上。
//   node tools/build-site.mjs <输出目录>
import { readFileSync, writeFileSync, mkdirSync, readdirSync, copyFileSync, existsSync } from 'node:fs';
import { join, dirname } from 'node:path'; import { fileURLToPath } from 'node:url'; import vm from 'node:vm';
const here = dirname(fileURLToPath(import.meta.url)), app = join(here, '../site'), web = join(here, '../../web'), out = process.argv[2];
if (!out) throw new Error('用法：node tools/build-site.mjs <输出目录>');
/* 只覆盖，不清空：输出目录是调用者给的，不在这里删东西 */
const site = join(out, 'site'); mkdirSync(site, { recursive: true });
const read = p => readFileSync(p, 'utf8'), put = (p, s) => { mkdirSync(dirname(join(site, p)), { recursive: true }); writeFileSync(join(site, p), s); };
const LANGS = ['zh', 'en', 'es', 'ar', 'fr', 'id'], must = (s, re, to, what) => { if (!re.test(s)) throw new Error('页面里没找到：' + what); return s.replace(re, to); };

/* 应用自己的文字：六种语言一份，条目须齐 */
const words = JSON.parse(read(join(app, 'words.json'))), appWords = {}; vm.runInNewContext(read(join(app, 'text.js')), { window: appWords });
for (const src of [words, appWords.APPTEXT]) { const flat = (o, at = '') => Object.entries(o).flatMap(([k, v]) => v && typeof v === 'object' && !Array.isArray(v) ? flat(v, at + k + '.') : [at + k]); const all = new Set(LANGS.flatMap(l => flat(src[l]))); for (const l of LANGS) for (const k of all) if (!flat(src[l]).includes(k)) throw new Error(`应用文字缺 ${l} ${k}`); }
writeFileSync(join(out, 'words.json'), JSON.stringify(words));

/* 脚本：网站各份照原来的次序，前后与中间插上应用的三份 */
/* 应用里几屏同时留着，网站是一次一页：客服小窗每次打开时，对话从存着的那一份读起 */
const HELP = s => must(must(must(must(s, /(const keep = \(\) => \{[^\n]*\n)/, "$1  const reread = () => { try { const k = JSON.parse(box_().getItem(KEY)); if (k) { st.turns = Array.isArray(k.turns) ? k.turns : []; st.chat = k.chat || null; } } catch (e) { } };\n", '客服对话的存法'), /function show\(v\) \{\n    leave\(\);/, 'function show(v) {\n    leave(); reread();', '客服小窗的打开'), /(function toggle\([^)]*\) \{\n    )st\.open = on;/, '$1reread(); st.open = on;', '客服小窗的开合'), /last: \(\) => \(/, 'last: () => (reread(), ', '客服对话的末一句');
const js = f => `/* ${f} */\n` + (f === 'help.js' ? HELP : s => s)(read(join(web, f)).replace(/\r/g, '')) + '\n;\n', own = f => `/* app/${f} */\n` + read(join(app, f)) + '\n;\n';
const order = ['keys.js', 'verify.js', 'vendor/qrcode.js', 'qr.js', '|lang', '|pre', 'base.js', 'places.js', 'translate.js', 'worldmap.js', '|mid', 'private.js', 'pages.js', 'buying.js', 'goods.js', 'pages2.js', 'help.js', '|post'];
/* 网站添了脚本或换了次序，这里没跟上就停下来 */
const listed = [...read(join(web, 'index.html')).matchAll(/<script src="([^"]*)"><\/script>/g)].map(m => m[1]).filter(f => f !== 'prompts.js').join(' '), packed = order.filter(f => f[0] !== '|').join(' '); if (listed !== packed) throw new Error(`脚本与网站不一致\n网站：${listed}\n应用：${packed}`);
for (const l of LANGS) put(`app-${l}.js`, order.map(f => f === '|lang' ? (['zh', 'en'].includes(l) ? '' : js(`lang/${l}.js`) + js(`lang/${l}-more.js`)) : f === '|pre' ? own('text.js') + own('pre.js') : f === '|mid' ? own('mid.js') : f === '|post' ? own('post.js') + own('screens.js') : js(f)).join(''));
/* 旧一些的网页内核不认 color-mix：另出一份样式，把它换成其中较重的那个颜色；给哪一份由外壳按内核版本定 */
const plain = v => { for (;;) { const i = v.indexOf('color-mix('); if (i < 0) return v; let d = 0, j = i + 9, parts = [], from = i + 10; for (; j < v.length; j++) { if (v[j] === '(') d++; else if (v[j] === ')') { if (--d === 0) break; } else if (v[j] === ',' && d === 1) { parts.push(v.slice(from, j)); from = j + 1; } } parts.push(v.slice(from, j)); const pc = x => (/\s([\d.]+)%\s*$/.exec(x) || [])[1], bare = x => x.replace(/\s[\d.]+%\s*$/, '').trim(), a = parts[1], b = parts[2], w = pc(a) != null ? +pc(a) : pc(b) != null ? 100 - pc(b) : 50; v = v.slice(0, i) + bare(bare(b) === 'transparent' && w >= 12 ? a : bare(a) === 'transparent' || w < 50 ? b : a) + v.slice(j + 1); } };
const css = read(join(web, 'style.css')) + '\n' + read(join(app, 'app.css')); put('app.css', css); put('app-old.css', plain(css));

/* 页面 */
const pages = readdirSync(web).filter(f => f.endsWith('.html') && f !== 'wallet.html');
for (const l of LANGS) for (const f of pages) {
  const src = join(web, l === 'zh' ? '' : l, f); if (!existsSync(src)) throw new Error('缺页：' + src);
  let s = read(src); const root = l === 'zh' ? '' : '../';
  s = must(s, /<script type="speculationrules">[\s\S]*?<\/script>\n?/, '', '预渲染规则'); s = s.replace(/<link rel="alternate"[^>]*>/g, '').replace(/<link rel="(icon|apple-touch-icon|manifest)"[^>]*>/g, '');
  s = must(s, /<link rel="stylesheet" href="[^"]*style\.css">/, `<link rel="stylesheet" href="${root}app.css">`, '样式');
  s = must(s, /<header class="top[\s\S]*?<\/header>/, '<header class="abar" id="abar"></header>', '顶栏');
  s = must(s, /<footer class="foot">[\s\S]*?<\/footer>\n?/, '', '页脚'); s = must(s, /<nav class="tabbar"[^>]*><\/nav>\n?/, '', '页签');
  s = must(s, /(<script src="[^"]*"><\/script>)+/, `<script src="${root}app-${l}.js"></script>`, '脚本');
  s = must(s, /<html lang="([^"]*)"/, '<html class="app" lang="$1"', 'html');
  put((l === 'zh' ? '' : l + '/') + f, s);
}
/* 应用自己的两页：帮助与关于、第一次打开时的欢迎。骨架借「我的」那一页 */
for (const l of LANGS) for (const [f, id] of [['about', 'about'], ['hello', 'hello']]) put((l === 'zh' ? '' : l + '/') + f + '.html', must(read(join(site, l === 'zh' ? '' : l, 'me.html')), /data-page="me"/, `data-page="${id}"`, '页名').replace(/<div id="me"><\/div>/, `<div id="${id}"></div>`).replace(/<title>[^<]*<\/title>/, `<title>${appWords.APPTEXT[l].about.t}</title>`));
/* 商品页签：网站首页里商品的那一半，代购的那一半归第一个页签 */
for (const l of LANGS) { const d = l === 'zh' ? '' : l + '/', t = /<a href="category\.html"><span>([^<]*)</.exec(read(join(web, d, 'index.html'))); if (!t) throw new Error('没找到「商品」的字：' + l); put(d + 'goods.html', must(read(join(site, d, 'index.html')), /<title>[^<]*<\/title>/, `<title>${t[1]}</title>`, '标题')); }
/* 其余照搬：图标、字体、地图、隔离排序的那一份、助记词表 */
const copy = d => { for (const e of readdirSync(join(web, d), { withFileTypes: true })) { const p = join(d, e.name); if (e.isDirectory()) { if (!LANGS.includes(e.name) && e.name !== 'lang') copy(p); } else if (!/\.html$|llms\.txt$|^(base|private|help|pages|pages2|buying|goods|places|translate|worldmap|prompts|keys|verify|qr|sw|wallet)\.js$|style\.css$|webmanifest$|og\.png$/.test(p)) { mkdirSync(dirname(join(site, p)), { recursive: true }); copyFileSync(join(web, p), join(site, p)); } } };
copy('');
console.log(`页面做好：${pages.length} 页 × ${LANGS.length} 种语言`);
