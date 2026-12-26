/* 圣山市场 · 会话里的翻译。用浏览器自带的翻译（Translator 与 LanguageDetector，电脑版 Chrome 与 Edge 有）：
   在这台设备上译，文字不发出去。手机上没有，所以能译的一方回复时可以附上对方语言的译文，对方打开就看得懂。
   原文永远在，译文写明是机器翻译。在 base.js 之后、pages2.js 之前载入，部件在 AM.tr。 */
(function () {
  'use strict';
  const A = window.AM;
  const { $$, el, S, LANG, LOC, store, sheetOf, toast, copyText } = A;
  const T = A.words({ en: {
    go: 'Translate', undo: 'Show original only', by: 'Machine translation', orig: 'Original', busy: 'Translating', load: p => `Preparing the translation ${p}%`, fail: 'Could not translate. Please try again.', none: l => `This browser cannot translate from ${l}.`,
    noT: 'Translate this message', noS: 'This browser has no translation of its own. Copy the message and paste it into a translation app, or open this page in Chrome or Edge on a computer.', copy: 'Copy the message',
    attach: l => `Add a ${l} translation`, attachHint: 'The other side sees the translation first, with your words below it.', preview: 'What they will read', long: 'With the translation the message is over 2000 characters. Please shorten it or turn the translation off.',
  }, zh: {
    go: '翻译', undo: '只看原文', by: '机器翻译', orig: '原文', busy: '正在翻译', load: p => `正在准备翻译 ${p}%`, fail: '翻译失败。请重试。', none: l => `此浏览器不能翻译${l}。`,
    noT: '翻译这条消息', noS: '此浏览器没有自带的翻译。请复制这条消息，粘贴到翻译应用中；或在电脑版 Chrome、Edge 中打开本页。', copy: '复制消息',
    attach: l => `附上${l}译文`, attachHint: '对方先看到译文，下面是你的原文。', preview: '对方看到的译文', long: '加上译文后超过 2000 字。请缩短消息，或关掉译文。',
  } }, 'translate');

  const can = 'Translator' in self;
  let names = null;
  const langName = l => { try { names = names || new Intl.DisplayNames([LOC], { type: 'language' }); return names.of(l) || l; } catch (e) { return l; } };
  /* 看字形就认得出的几种；拉丁字母的看不出是哪一种，交回 null */
  const byScript = t => /[\u3040-\u30ff]/.test(t) ? 'ja' : /[\uac00-\ud7af]/.test(t) ? 'ko' : /[\u3400-\u9fff]/.test(t) ? 'zh' : /[\u0600-\u06ff]/.test(t) ? 'ar' : /[\u0400-\u04ff]/.test(t) ? 'ru' : /[\u0590-\u05ff]/.test(t) ? 'he' : /[\u0900-\u097f]/.test(t) ? 'hi' : /[\u0e00-\u0e7f]/.test(t) ? 'th' : null;
  const words = t => t.replace(/https?:\/\/\S+/g, ' ').replace(/[\d\s\p{P}\p{S}]+/gu, ' ').trim();
  let detP = null;
  async function langOf(text, hint) {
    const s = byScript(words(text)); if (s) return s;
    if ('LanguageDetector' in self) { try { const d = await (detP = detP || self.LanguageDetector.create()), r = (await d.detect(text))[0]; if (r && r.detectedLanguage !== 'und' && r.confidence > 0.6) return r.detectedLanguage.split('-')[0]; } catch (e) { detP = null; } }
    return hint && !['zh', 'ar', 'ja', 'ko', 'ru'].includes(hint) ? hint : 'en';
  }
  /* 一对语言一个译者，留着反复用。头一次要由浏览器下载语言包，进度交给 onload */
  const made = new Map();
  function translator(from, to, onload) {
    const k = from + '>' + to;
    if (!made.has(k)) made.set(k, self.Translator.create({ sourceLanguage: from, targetLanguage: to, monitor: m => m.addEventListener('downloadprogress', e => { if (onload && e.loaded < 1) onload(Math.round(e.loaded * 100)); }) }).catch(e => { made.delete(k); throw e; }));
    return made.get(k);
  }
  const supported = async (from, to) => { if (!can) return false; try { return (await self.Translator.availability({ sourceLanguage: from, targetLanguage: to })) !== 'unavailable'; } catch (e) { return false; } };
  /* 一段一段译，换行照旧 */
  async function translate(text, from, to, onload) { const t = await translator(from, to, onload), out = []; for (const l of text.split('\n')) out.push(words(l) ? await t.translate(l) : l); return out.join('\n'); }

  /* 附了译文的消息：原文、一行标记、译文。标记写死成一种，导出的证据里也看得明白 */
  const MARK = /\n\n\[machine translation: ([a-z]{2})\]\n/;
  const join = (text, lang, tr) => `${text}\n\n[machine translation: ${lang}]\n${tr}`;
  const parse = t => { const m = MARK.exec(t || ''); return m ? { text: t.slice(0, m.index), lang: m[1], tr: t.slice(m.index + m[0].length) } : { text: t || '', lang: null, tr: null }; };
  const plain = t => { const p = parse(t); return p.lang === LANG ? p.tr : p.text; };

  /* 一个会话的翻译：点一条就把对方写的都译出来，之后来的也自动译；「只看原文」收回。这个选择记在本机 */
  function session(id, hintOf) {
    const saved = () => store.get('tr', []), on = () => can && saved().includes(id), set = v => store.set('tr', (v ? [id, ...saved().filter(x => x !== id)] : saved().filter(x => x !== id)).slice(0, 100));
    const all = new Set();
    const live = () => { for (const x of all) if (x.shown && !x.host.isConnected) all.delete(x); return [...all]; };
    /* host 是写译文的地方，texts 是要译的几段 */
    function unit(text) {
      const slot = el('div', { class: 'trout', hidden: true }), key = el('button', { type: 'button', class: 'linkbtn trkey' }, T.go), host = el('div', { class: 'trbox' }, slot, key);
      const u = { host, shown: false, busy: false, async run(gesture) {
        if (u.busy || u.done) return paint(); u.busy = true; key.textContent = T.busy; key.disabled = true;
        try {
          const from = await langOf(text, hintOf()); if (from === LANG) { u.same = true; u.busy = false; return paint(); }
          if (!await supported(from, LANG)) { if (gesture) toast(T.none(langName(from))); u.busy = false; return paint(); }
          u.done = await translate(text, from, LANG, p => { key.textContent = T.load(p); });
        } catch (e) { if (gesture) toast(T.fail); }
        u.busy = false; paint();
      } };
      const paint = () => { u.shown = true; key.disabled = false; const show = on() && !!u.done; slot.hidden = !show; if (show) slot.replaceChildren(el('p', { dir: 'auto', lang: LANG }, u.done), el('small', {}, T.by)); key.textContent = show ? T.undo : T.go; key.hidden = !!u.same; };
      key.onclick = () => {
        if (!can) return ask(text);
        if (on() && u.done) { set(false); return live().forEach(x => x.paint()); }
        set(true); u.run(true).then(() => live().forEach(x => { if (x !== u) x.run(false); }));
      };
      u.paint = paint; all.add(u); if (on()) u.run(false);
      return host;
    }
    /* 要不要给「翻译」键：没有字的、看得出就是自己语言的不给 */
    const wants = text => { const w = words(text || ''); if (!w) return false; const s = byScript(w); return s ? s !== LANG : LANG === 'zh' || LANG === 'ar' || hintOf() !== LANG; };
    return { below: text => wants(text) ? unit(text) : null };
  }
  const ask = text => { const sh = sheetOf(T.noT, el('div', { class: 'form' }, el('p', { class: 'trorig', dir: 'auto' }, text), el('p', { class: 'hint' }, T.noS)), el('button', { type: 'button', class: 'btn primary copy', onclick: e => copyText(text, e.currentTarget) }, T.copy)); return sh; };

  /* 一条文字消息：附了译文而译文是自己语言的，先给译文，原文小字在下；自己发出的反过来 */
  function body(text, mine, tr) {
    const p = parse(text);
    if (!p.lang) return [el('div', { class: 'b', dir: 'auto' }, text), mine || !tr ? null : tr.below(text)];
    const first = !mine && p.lang === LANG;
    return [el('div', { class: 'b two', dir: 'auto' }, first ? el('small', { class: 'trby' }, T.by) : null, el('p', { dir: 'auto' }, first ? p.tr : p.text), el('div', { class: 'trpart' }, el('small', {}, first ? T.orig : `${T.by} · ${langName(p.lang)}`), el('p', { dir: 'auto' }, first ? p.text : p.tr))), !mine && !first && tr ? tr.below(p.text) : null];
  }

  /* 写回复时附上译文：能译的浏览器才有。对方的语言先看他请求里写的，再看他写过的字 */
  function composer(peerLang, taEl) {
    if (!can) return null;
    const box = el('div', { class: 'trsend', hidden: true }), ck = el('input', { type: 'checkbox', role: 'switch', id: 'tr-attach' }), lab = el('span', {}), out = el('div', { class: 'trpre', hidden: true });
    box.append(el('label', { class: 'switch sm' }, ck, el('span', { class: 'knob', 'aria-hidden': 'true' }), lab), out);
    let to = null, seq = 0, timer = null, last = { text: '', tr: '' };
    ck.checked = store.get('trAttach', true) !== false;
    async function aim() { const l = await peerLang(); to = l && l !== LANG && await supported(LANG, l) ? l : null; box.hidden = !to; if (to) lab.textContent = T.attach(langName(to)); }
    async function make(text) { const from = await langOf(text, LANG); if (from === to) return null; if (last.text === text && last.to === to) return last.tr; const tr = await translate(text, from, to, p => { out.hidden = false; out.textContent = T.load(p); }); last = { text, to, tr }; return tr; }
    const show = () => { clearTimeout(timer); const text = taEl.value.trim(), my = ++seq; if (!to || !ck.checked || !words(text)) { out.hidden = true; return; }
      timer = setTimeout(async () => { try { const tr = await make(text); if (my !== seq) return; out.hidden = !tr; if (tr) out.replaceChildren(el('small', {}, `${T.preview} · ${T.by}`), el('p', { dir: 'auto', lang: to }, tr)); } catch (e) { if (my === seq) { out.hidden = false; out.textContent = T.fail; } } }, 450); };
    ck.addEventListener('change', () => { store.set('trAttach', ck.checked); show(); });
    taEl.addEventListener('input', show);
    aim();
    return { el: box, aim, clear: () => { out.hidden = true; }, async finish(text) { if (!to || !ck.checked || !words(text)) return text; const tr = await make(text); if (!tr) return text; const t = join(text, to, tr); if ([...t].length > 2000) throw Object.assign(new Error('long'), { long: true }); return t; } };
  }

  A.tr = { T, can, session, body, composer, langOf, byScript, plain, parse };
})();
