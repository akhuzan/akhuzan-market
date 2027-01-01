#!/usr/bin/env node
// 国家、地区与国内省份的中英文名，交付说明里的公开条款用它写地名（src/pledge.rs）。名称取自 ICU，与页面上显示的同一来源。
//   node tools/place-names.mjs        写 src/place-names.tsv
import { readFileSync, writeFileSync } from 'node:fs'; import { fileURLToPath } from 'node:url'; import { join, dirname } from 'node:path';
const root = join(dirname(fileURLToPath(import.meta.url)), '..'), base = readFileSync(join(root, 'web/base.js'), 'utf8');
const codes = base.match(/const ALL_CC = '([A-Z ]+)'/)[1].split(' ').concat('XK'), prov = Function('return ' + base.match(/const PROV = (\{.*?\});/)[1])(), short = Function('return ' + base.match(/const CC_SHORT = (\{.*?\});/)[1])();
const zh = new Intl.DisplayNames(['zh-Hans'], { type: 'region' }), en = new Intl.DisplayNames(['en'], { type: 'region' });
const rows = codes.sort().map(c => [c, c === 'CN' ? '中国境内' : short.zh[c] || zh.of(c), c === 'CN' ? 'mainland China' : short.en[c] || en.of(c)]).concat(Object.entries(prov).map(([k, [z, e]]) => ['CN-' + k, z, e]));
writeFileSync(join(root, 'src/place-names.tsv'), rows.map(r => r.join('\t')).join('\n') + '\n'); console.log(rows.length);
// 分享图上的地名还要另外四种语言（src/share.rs）；国内省份用英文名
const more = ['es', 'ar', 'fr', 'id'].map(l => new Intl.DisplayNames([l], { type: 'region' })), INNER = { es: 'China continental', ar: 'البر الرئيسي للصين', fr: 'Chine continentale', id: 'Tiongkok daratan' };
writeFileSync(join(root, 'src/share-places.tsv'), rows.map(([c, , e]) => [c, ...['es', 'ar', 'fr', 'id'].map((l, i) => c === 'CN' ? INNER[l] : /^[A-Z]{2}$/.test(c) ? more[i].of(c) : e)]).map(r => r.join('\t')).join('\n') + '\n');
