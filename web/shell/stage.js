/* 从手机桌面的图标打开时的外壳：底栏、几屏的叠放与滑动、返回。
   每一屏是本站自己的一页，放在 iframe 里；服务器见是 iframe 来要的，给的是套好 shell/ 那一层的版式（src/shell.rs）。
   页面经 window.STAGE.can 里的几样找外壳（shell/pre.js 的 N），外壳经页面的 AMApp.on 找它。 */
(function () {
  'use strict';
  const ua = navigator.userAgent, isIOS = /iPhone|iPad|iPod/.test(ua) || /Macintosh/.test(ua) && navigator.maxTouchPoints > 1, phone = isIOS || /Android/i.test(ua);
  const LANGS = ['zh', 'en', 'es', 'ar', 'fr', 'id'], hash = decodeHash();
  function decodeHash() { const h = location.hash.slice(1); return h.startsWith('/') && !h.startsWith('//') ? h : ''; }
  const box = { get(k, d) { try { const v = localStorage.getItem('am.' + k); return v == null ? d : JSON.parse(v); } catch (e) { return d; } }, set(k, v) { try { localStorage.setItem('am.' + k, JSON.stringify(v)); } catch (e) { } } };
  /* 电脑上从图标打开的、这台手机的浏览器认不出 iframe 的：照网站原来的样子 */
  const plain = url => { try { sessionStorage.setItem('am.plain', '1'); } catch (e) { } location.replace(url || '/'); };
  const asked = new URLSearchParams(location.search).get('l'), dir = l => l === 'zh' ? '' : l + '/';
  const first = (LANGS.find(l => l === box.get('lang', '')) || LANGS.find(l => l === asked) || LANGS.find(l => (navigator.language || '').toLowerCase().startsWith(l)) || (/^in\b/i.test(navigator.language) ? 'id' : 'en'));
  /* 手机浏览器里直接打开这个网址的，也照网站原来的样子 */
  if (!phone || !(navigator.standalone === true || matchMedia('(display-mode: standalone)').matches)) return plain(hash || '/' + dir(first));
  if (self !== top) return;

  /* ---------- 底栏：每种身份各有各的页签。图形与字照安卓应用 ---------- */
  const I = { want: 'M8.5 5.5H7a2 2 0 0 0-2 2V18a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V7.5a2 2 0 0 0-2-2h-1.5M10 5.2a2 2 0 1 0 4 0a2 2 0 1 0-4 0M8.7 11.6h6.6M8.7 15.4h4', home: 'M4 10.5 12 4l8 6.5V20H4z', link: 'M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1', chat: 'M4.5 5.5h15v11h-8.2L7 20v-3.5H4.5z', orders: 'M5.5 3.5h13v17l-2.6-1.6-2.3 1.6-2.1-1.6-2.1 1.6-2.3-1.6-2.6 1.6zM9 8.5h6M9 12.5h6', me: 'M12 4.7a3.8 3.8 0 1 0 0 7.6a3.8 3.8 0 1 0 0-7.6zM4.8 20.2a7.2 7.2 0 0 1 14.4 0', grid: 'M6 4h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM15 4h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2h-3a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2zM6 13h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2zM15 13h3a2 2 0 0 1 2 2v3a2 2 0 0 1-2 2h-3a2 2 0 0 1-2-2v-3a2 2 0 0 1 2-2z' };
  const WORDS = {
    zh: { wants: '求购', agents: '代购', messages: '消息', orders: '订单', me: '我的', items: '商品', promote: '推广', frame: '页面', close: '关闭' },
    en: { wants: 'Wanted', agents: 'Agents', messages: 'Messages', orders: 'Orders', me: 'Me', items: 'Items', promote: 'Promote', frame: 'Page', close: 'Close' },
    es: { wants: 'Se busca', agents: 'Agentes', messages: 'Mensajes', orders: 'Pedidos', me: 'Yo', items: 'Artículos', promote: 'Promocionar', frame: 'Página', close: 'Cerrar' },
    ar: { wants: 'مطلوب', agents: 'الوكلاء', messages: 'الرسائل', orders: 'الطلبات', me: 'حسابي', items: 'المنتجات', promote: 'أروّج', frame: 'الصفحة', close: 'إغلاق' },
    fr: { wants: 'Recherchés', agents: 'Agents', messages: 'Messages', orders: 'Commandes', me: 'Moi', items: 'Articles', promote: 'Promouvoir', frame: 'Page', close: 'Fermer' },
    id: { wants: 'Dicari', agents: 'Agen', messages: 'Pesan', orders: 'Pesanan', me: 'Saya', items: 'Barang', promote: 'Promosi', frame: 'Halaman', close: 'Tutup' },
  };
  const SIDES = {
    buyer: [['agents', 'home', 'agents'], ['goods', 'grid', 'items'], ['messages', 'chat', 'messages'], ['orders', 'orders', 'orders'], ['me', 'me', 'me']],
    seller: [['seller', 'want', 'wants'], ['seller-agent', 'link', 'agents'], ['seller-messages', 'chat', 'messages'], ['seller-orders', 'orders', 'orders'], ['seller-shop', 'me', 'me']],
    promote: [['promote', 'link', 'promote'], ['me', 'me', 'me']],
  };
  /* 少变的页：没有新内容就一直用着。别的每次点进去都当场读 */
  const STILL = /^(agents|agent|seller-agent|promote|me|seller-shop|help|about|legal|fees|rulings|data|start|seller-start|connect-ai)$/;
  const ROLES = Object.keys(SIDES), EASE = 'cubic-bezier(.22,.9,.24,1)', $ = q => document.querySelector(q), ph = $('.ph'), base = $('.base'), tabs = $('.tabs'), nav = $('nav');
  const frames = new Map(), at = { buyer: 0, seller: 0, promote: 0 }, stack = [], sleep = ms => new Promise(r => setTimeout(r, ms));
  /* shown 是该露面的一屏，seen 是此刻真露着的一屏：连着点几下时，两者会差一会儿 */
  let came = null, role = ROLES.includes(box.get('side', '')) ? box.get('side') : 'buyer', lang = dir(first), shown = null, seen = null, unread = [0, 0], busy = null;

  const doc = f => { try { return f.contentDocument; } catch (e) { return null; } };
  const tell = (f, k, d) => { try { f.contentWindow.AMApp.on(k, d); } catch (e) { } };
  const ready = f => { const d = doc(f); return !!d && !!d.documentElement && d.documentElement.classList.contains('drawn'); };
  const until = async (f, ms) => { for (const end = performance.now() + ms; performance.now() < end && !ready(f);) await sleep(16); };
  /* 还没画好的一屏先由这一张顶着：返回键与几块浅灰，位置与真的一样。画好了，真的那一屏在它上面淡进来 */
  const ghost = (host, sub, before) => { const g = document.createElement('div'); g.className = 'ghost' + (sub ? ' sub' : ''); g.dir = nav.dir; g.innerHTML = (sub ? '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M15 5l-7 7 7 7"/></svg>' : '<b></b>') + '<i></i><i></i><i></i><i></i>'; host.insertBefore(g, before || null); return g; };
  /* 顶着谁记在那一屏的 ghost 上；那一屏在背后被重读的，新的接过去。页签上的人已经换去别处的，不再露面 */
  const owner = g => [...stack, ...frames.values()].find(f => f.ghost === g);
  async function reveal(g, keys, run) {
    let f; for (const end = performance.now() + 1500; (f = owner(g)) && !ready(f) && performance.now() < end;) await sleep(16);
    if (!f || f.dataset.tab && f !== seen) { if (f) f.ghost = null; return g.remove(); }
    late(f); f.classList.add('on'); look(); /* 还在滑着的，接着它滑到的地方一起滑 */ if (run && run.playState === 'running') f.animate(keys, run.effect.getTiming()).currentTime = run.currentTime;
    await f.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 90 }).finished.catch(() => { }); f.ghost = null; g.remove();
  }
  /* 等不及了就先上，页面自己垫着灰底，齐了再淡入 */
  const late = f => { if (!ready(f)) tell(f, 'late'); };
  const drawn = () => new Promise(r => { const t = setTimeout(r, 120); requestAnimationFrame(() => requestAnimationFrame(() => { clearTimeout(t); r(); })); });
  const urlOf = f => { try { const u = f.contentWindow.location.href; return u === 'about:blank' ? f.src : u; } catch (e) { return f.src; } };
  const yOf = f => { try { return Math.round(f.contentWindow.scrollY); } catch (e) { return 0; } };
  /* 同一页的两半：就地换，不另开一屏 */
  const HALVES = [['orders', 'parcels'], ['seller-orders', 'seller-parcels']], halves = (a, b) => HALVES.some(h => h.includes(a) && h.includes(b));
  const tabUrl = p => `/${lang}${p}.html`;
  const split = u => { const x = new URL(u, location.href), m = /^\/((?:en|es|ar|fr|id)\/)?([a-z0-9-]*?)(?:\.html)?$/.exec(x.pathname); return { x, lang: m ? m[1] || '' : lang, page: !m ? '' : !m[2] || m[2] === 'index' ? 'agents' : m[2], bare: !x.search && !x.hash }; };
  const sideOf = p => [role, ...ROLES.filter(r => r !== role)].find(r => SIDES[r].some(t => t[0] === p));
  const make = (host, url, set) => {
    const f = document.createElement('iframe'); Object.assign(f.dataset, set); f.title = WORDS[lang.slice(0, 2) || 'zh'].frame; f.page = split(url).page;
    f.addEventListener('load', () => {
      const d = doc(f); if (!d || !d.documentElement || urlOf(f) === 'about:blank') return;
      /* 给来的不是应用的版式：这个浏览器不说自己是 iframe，照网站原来的样子打开 */
      if (!d.documentElement.classList.contains('app')) { if (d.querySelector('header.top')) plain(urlOf(f)); return; }
      /* 有的浏览器拦不住脚本换地址：页签那一屏自己跳走了，就把它还原，去的那一页另开一屏 */
      const now = split(urlOf(f)).page; if (f.dataset.tab && now !== f.page && !halves(now, f.page)) { const u = urlOf(f); f.contentWindow.location.replace(tabUrl(f.page)); open(u, f); }
    });
    f.src = url; host.append(f); return f;
  };
  const tab = (r, i) => { const k = r + i; if (!frames.has(k)) frames.set(k, make(tabs, tabUrl(SIDES[r][i][0]), { role: r, tab: '1' })); return frames.get(k); };

  /* ---------- 哪一屏在人眼前：页面里的 document.hidden 以此为准（shell/pre.js），看不见的几屏不再定时去读 ---------- */
  const front = () => stack.at(-1) || seen;
  const rested = f => { f.live = false; try { f.contentDocument.dispatchEvent(new Event('visibilitychange')); } catch (e) { } };
  const every = () => [...frames.values(), ...stack].flatMap(f => f.half ? [f, f.half] : [f]);
  function look() {
    const top = front(); for (const f of every()) { const on = f === top; if (!!f.live === on) continue; f.live = on; try { f.contentDocument.dispatchEvent(new Event('visibilitychange')); } catch (e) { } }
    cover(!stack.length && !!top && !!top.holds && top); sync(); if (top && !document.hidden) old(top);
  }
  /* 露面的这一屏：先照样看着，请它自己去问有没有新内容（shell/pre.js 的 check）。有才读一份新的换上，没有就一直用着 */
  let due = 0; const old = f => { clearTimeout(due); due = setTimeout(() => { if (!document.hidden && f === front() && f.isConnected && !f.ghost) tell(f, 'check'); }, 350); };
  /* 弹层开着：页签那一屏伸到屏幕最下边，盖住底栏；弹层滑下去了，底栏再淡出来 */
  let full = null, lower = 0;
  function cover(f) {
    clearTimeout(lower); if (f) { if (full === f) return; full = f; tabs.classList.add('full'); return tell(f, 'insets', insets(f)); }
    if (!full) return; const end = show => { const f = full; full = null; tabs.classList.remove('full'); if (f.isConnected) tell(f, 'insets', insets(f)); if (show) nav.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 140 }); };
    if (stack.length || full !== seen) return end(); lower = setTimeout(end, 240, true);
  }
  document.addEventListener('visibilitychange', () => { const f = front(); if (f && !document.hidden) old(f); try { f.contentDocument.dispatchEvent(new Event('visibilitychange')); } catch (e) { } });

  /* 重读与就地换页都不当着人的面：新的一份在背后读好、画好，再换上来，旧的随即收掉 */
  function put(f, g) { for (const [k, v] of frames) if (v === f) frames.set(k, g); const i = stack.indexOf(f); if (i >= 0) stack[i] = g; if (shown === f) shown = g; if (seen === f) seen = g; if (f.ghost) { g.ghost = f.ghost; f.ghost = null; } look(); }
  async function renew(f, url, y, pulled) {
    if (f.next) f.next.remove(); const g = make(f.parentElement, url, { ...f.dataset }); f.next = g; g.pulled = !!pulled; g.y = y; g.url = f.url; g.half = f.half; g.className = f.classList.contains('sub') ? 'sub' : '';
    await until(g, 6000); if (f.next !== g || !f.isConnected) return g.remove();
    /* 人已经在看的那一屏：停在哪里就换在哪里；正开着弹层、填着东西的，这一份不换 */
    const hands = () => y === null && (f.holds || f.menus || f.keeps), leave = () => { f.next = null; g.remove(); };
    if (y === null) { if (hands()) return leave(); try { g.contentWindow.scrollTo({ top: yOf(f), behavior: 'instant' }); } catch (e) { } } if (busy) await Promise.all(busy.map(a => a.finished)).catch(() => { });
    if (f.classList.contains('on')) { const z = +getComputedStyle(f).zIndex || 0; f.style.zIndex = z + 1; g.style.zIndex = z; g.classList.add('on'); await drawn(); } if (f.next !== g || !f.isConnected) return g.remove(); if (hands()) return leave(); put(f, g); f.remove();
  }
  /* 换到另一半：头一次要读，读好才换，就在原处淡过去；换下来的一半留着，再点就是现成的。没换成又点回来，就留在这一半 */
  const own = f => tell(f, 'own');
  async function flip(f, url) {
    const want = split(url).page, old = f; if (split(urlOf(f)).page === want) { if (f.coming) { f.half = f.coming; f.coming = null; } return own(f); }
    if (f.coming) return; let g = f.half && split(urlOf(f.half)).page === want ? f.half : null; if (!g) { if (f.half) f.half.remove(); g = make(f.parentElement, url, { ...f.dataset }); g.page = f.page; g.className = f.classList.contains('sub') ? 'sub' : ''; } f.half = null; f.coming = g;
    await until(g, 1500); if (old.coming !== g) return; if (!old.isConnected || seen !== old && !stack.includes(old)) { old.coming = null; old.half = g; return own(old); }
    own(g); try { g.contentWindow.scrollTo({ top: old.contentWindow.scrollY, behavior: 'instant' }); } catch (e) { } old.coming = null; g.half = old; put(old, g); const sub = g.className === 'sub', z = sub ? +old.style.zIndex || 5 : 1; g.style.zIndex = z + 1; old.style.zIndex = z; g.classList.add('on');
    busy = [g.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 120 })]; await busy[0].finished.catch(() => { }); busy = null; if (g.isConnected && g.half === old) old.classList.remove('on'); g.style.zIndex = old.style.zIndex = sub ? z : '';
  }

  function count() { [...nav.children].forEach((x, i) => { const t = SIDES[role][i], n = t && t[1] === 'chat' ? unread[role === 'seller' ? 1 : 0] : 0, d = x.querySelector('i'); d.hidden = !n; d.textContent = n > 99 ? '99+' : n; }); }
  function paintNav(way) {
    const W = WORDS[lang.slice(0, 2) || 'zh']; document.documentElement.lang = lang.slice(0, 2) || 'zh-CN'; nav.dir = lang === 'ar/' ? 'rtl' : 'ltr';
    nav.replaceChildren(...SIDES[role].map(([page, icon, key], i) => {
      const b = document.createElement('button'), dot = document.createElement('i'); b.type = 'button'; b.dataset.tab = page; if (i === at[role]) { b.className = 'on'; b.setAttribute('aria-current', 'page'); }
      b.innerHTML = `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="${I[icon]}"/></svg>`; b.append(W[key], dot);
      /* 点的就是当前这一格：回到顶上，已在顶上就刷新 */
      const pick = () => { came = null; go(role, i); }; b.onpointerdown = e => { if (e.button || i === at[role]) return; nav.took = performance.now(); pick(); };
      b.onclick = () => { if (performance.now() - (nav.took || -1e4) < 700) return; if (i === at[role]) return tell(shown, 'top'); pick(); };
      if (way != null) b.animate([{ opacity: 0, transform: `translateX(${way * 22}px)` }, { opacity: 1, transform: 'none' }], way ? { duration: 240, easing: EASE } : { duration: 190 });
      return b;
    })); count();
  }
  const side = r => { role = r; box.set('side', r); };
  /* 底下那一边悄悄换好，上面还盖着一屏，看不见 */
  function quiet(r, i) { side(r); at[r] = i; shown = seen = tab(r, i); paintNav(); for (const f of frames.values()) f.classList.toggle('on', f === shown); look(); }
  /* 点到的页签不是少变的那种：旧的收掉，当场读。从点进去的一屏退回来不算，列表停在原处 */
  function again_(r, i) { const k = r + i, f = frames.get(k); if (!f || f === seen || f.keeps || STILL.test(f.page)) return; if (f.half) f.half.remove(); if (f.ghost) f.ghost.remove(); f.remove(); frames.delete(k); }
  /* 换页签：新的一屏顺着方向轻轻推上来。换一边看是怎么换的：way 0 是用小键换身份，原地淡入；1 是点链接过去，-1 是从那里返回，两屏并排整页滑。没读好就先留在原处，底栏当场换 */
  async function go(r, i, way = 0) {
    if (busy) busy.forEach(a => a.finish());
    if (way !== -1) again_(r, i); const turned = r !== role, turn = lang === 'ar/' ? -1 : 1, slide = turned && way, to = (turned ? way : Math.sign(i - at[role])) * turn; tab(r, i);
    side(r); at[r] = i; shown = tab(r, i); paintNav(turned ? to : null); rest();
    if (!seen) { await until(shown, 2500); late(shown); seen = shown; shown.classList.add('on'); return look(); }
    if (seen === shown) return look();
    const key = r + i; await until(frames.get(key), 60); const f = frames.get(key), old = seen; if (shown !== f || old === f) return; seen = f;
    const held = f.ghost, p = ready(f) ? f : f.ghost = held || ghost(tabs, false);
    for (const x of frames.values()) { x.classList.toggle('on', x === p || x === old && !x.ghost); x.style.zIndex = x === f ? 3 : x === old ? 1 : 0; }
    if (p !== f && !held) reveal(p);
    const opt = { duration: slide ? 270 : 190, easing: turned && !slide ? 'linear' : EASE }, w = slide ? '100%' : '34px';
    busy = [p.animate([{ transform: `translateX(calc(${to} * ${w}))`, opacity: slide ? 1 : 0 }, { opacity: 1, offset: turned ? 1 : .6 }, { transform: 'none', opacity: 1 }], opt)];
    if (slide) busy.push(old.animate([{ transform: 'none' }, { transform: `translateX(calc(${-to} * 100%))` }], opt));
    look(); await Promise.all(busy.map(a => a.finished)).catch(() => { }); busy = null; if (seen !== old) old.classList.remove('on');
  }
  /* 这一种身份的别的几格，等眼前这一屏画好了再一格一格备着 */
  let resting = 0; async function rest() { const n = ++resting, r = role; await sleep(700); for (let i = 0; i < SIDES[r].length; i++) { if (n !== resting || r !== role) return; if (frames.has(r + i) || !STILL.test(SIDES[r][i][0])) continue; if (document.hidden || performance.now() - (nav.took || 0) < 900) { i--; await sleep(300); continue; } await until(tab(r, i), 1500); await sleep(160); } warm(); }

  /* ---------- 「我的」与里面那些少变的页，刚退出的留着：再点进同一页，直接就是它，不重新画；有没有新内容，露面之后照问。
     商品、消息、订单这些每次点进去都当场读，不留。
     正填着的、走完就不回去的那几页不留；做了改动、换了语言，全部收掉 ---------- */
  const spare = [], ONCE = /^(request|want-new|sell|signin|proven|paid|hello|join|desk|judge)$/;
  function shelve(f) {
    f.classList.remove('on'); const s = split(f.url || f.src); if (!STILL.test(s.page) || !ready(f) || f.keeps || f.holds || f.coming || ONCE.test(s.page) || s.x.searchParams.has('find') || split(urlOf(f)).page !== s.page) return f.remove();
    if (f.half) { f.half.remove(); f.half = null; } try { f.contentWindow.scrollTo(0, 0); } catch (e) { } f.off = Date.now(); spare.push(f); while (spare.length > 5) spare.shift().remove();
  }
  const clear = () => spare.splice(0).forEach(f => f.remove());
  function again(url, r) { const i = spare.findIndex(f => f.url === url && f.dataset.role === r && f.isConnected); if (i < 0) return null; const [f] = spare.splice(i, 1); f.y = 0; return f; }
  /* 谁在上面由层数定：留着的那几屏在文档里的先后与叠放无关 */
  const level = n => String(8 + n * 3);
  const under = () => stack.length > 1 ? stack[stack.length - 2] : base;
  const veil = () => { const s = document.createElement('div'); s.className = 'shade sub'; return s; };
  /* 新开一屏。gone 是走完就不再回去的那一屏，滑完收掉 */
  async function push(url, r = role, gone) {
    const below = stack.length ? stack[stack.length - 1] : base, turn = lang === 'ar/' ? -1 : 1, had = again(url, r), f = had || make(ph, url, { role: r }), z = level(stack.length); f.url = url; f.className = 'sub'; f.style.zIndex = z; const shade = veil(); shade.style.zIndex = z; stack.push(f); look();
    if (!had) await until(f, 40); if (!stack.includes(f)) return; const g = ready(f) ? null : f.ghost = ghost(ph, true, f), x = g || f, keys = [{ transform: `translateX(${100 * turn}%)` }, { transform: 'none' }]; if (g) g.style.zIndex = z;
    x.style.transform = keys[0].transform; ph.insertBefore(shade, ph.firstElementChild.nextSibling); if (!g) f.classList.add('on'); await drawn(); const opt = { duration: 260, easing: EASE }; x.style.transform = '';
    below.animate([{ transform: 'none' }, { transform: `translateX(${-22 * turn}%)` }], opt); shade.animate([{ opacity: 0 }, { opacity: .16 }], opt); const run = x.animate(keys, opt), shown_ = g && reveal(g, keys, run); await run.finished.catch(() => { }); shade.remove(); if (g) { await shown_; if (!stack.includes(f)) return; }
    if (gone) { const i = stack.indexOf(gone); if (i >= 0) stack.splice(i, 1); gone.remove(); }
    /* 发布求购是从别处点进来的：底下垫一屏「我的求购」，退出去就到那里 */
    if (/\/want-new\.html$/.test(url) && stack.at(-1) === f && !(stack.length > 1 && ['my-wants', 'wants'].includes(split(urlOf(stack.at(-2))).page))) { const q = make(ph, url.replace('want-new', 'my-wants'), { role: r }); q.className = 'sub'; q.style.zIndex = String(+f.style.zIndex - 1); f.before(q); stack.splice(-1, 0, q); q.classList.add('on'); }
    if (r !== role && stack.includes(f)) { came = role; quiet(r, at[r]); } look();
  }
  /* quick：手指从屏边滑回来的，浏览器自己已经演过一遍，不再滑一次 */
  async function away(f, below, quick) {
    const g = f.ghost; f.ghost = null; if (g) { f.classList.remove('on'); const x = f; f = g; x.remove(); }
    if (!quick) { const turn = lang === 'ar/' ? -1 : 1, opt = { duration: 220, easing: EASE }; below.animate([{ transform: `translateX(${-22 * turn}%)` }, { transform: 'none' }], opt); await f.animate([{ transform: 'none' }, { transform: `translateX(${100 * turn}%)` }], opt).finished.catch(() => { }); }
    f.tagName === 'IFRAME' ? shelve(f) : f.remove();
  }
  async function pop(quick) { const f = stack[stack.length - 1]; if (!f) return; const below = under(); stack.pop(); rested(f); look(); await away(f, below, quick); }
  /* 从点进去的一屏回到某个页签：底下先换好，再把上面这一屏滑开 */
  async function land(r, i) { const f = stack[stack.length - 1]; if (r !== role) came = role; again_(r, i); await until(tab(r, i), 900); if (stack[stack.length - 1] !== f) return; stack.splice(0).forEach(x => x === f || x.remove()); rested(f); quiet(r, i); await drawn(); await away(f, base); rest(); }
  /* 换语言、欢迎页选完：各屏重开，眼前这一屏连同底栏先盖着，新的在底下画好，它再原地淡开。y 是页签停在的高处，top 是要直接叠在上面的一页 */
  async function anew(r, i, l, y, top) {
    const f = stack.at(-1) || seen, olds = [...every()], cover = [f]; if (f && !stack.length) { const n = nav.cloneNode(true); n.style.zIndex = 9; nav.after(n); cover.push(n); }
    clear(); stack.length = 0; frames.clear(); lang = l; side(r); at[r] = i; shown = seen = null; if (f) { f.style.zIndex = 90; f.style.pointerEvents = 'none'; }
    if (y) tab(r, i).y = y; let g = null; if (top) { g = make(ph, top, { role: r }); g.url = top; g.className = 'sub'; g.style.zIndex = level(0); stack.push(g); }
    await go(r, i); if (g) { await until(g, 1500); late(g); g.classList.add('on'); } await drawn(); tell(g || shown, 'seen');
    await Promise.all(cover.filter(Boolean).map(x => x.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 220, fill: 'forwards' }).finished)).catch(() => { }); olds.forEach(x => x.remove()); if (cover[1]) cover[1].remove(); look();
  }

  /* 本站的图与文件不是一页，没有返回键：图在外壳里看，别的交给浏览器 */
  function picture(url) { const v = document.createElement('div'), i = new Image(), x = document.createElement('button'); v.className = 'pic'; i.src = url; i.alt = ''; x.type = 'button'; x.setAttribute('aria-label', WORDS[lang.slice(0, 2) || 'zh'].close); x.innerHTML = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18"/></svg>'; v.append(i, x); v.onclick = () => shutPic(); ph.append(v); pic = v; sync(); }
  let pic = null; const shutPic = () => { if (pic) pic.remove(); pic = null; sync(); };

  /* 链接落在哪里：首页归代购页签，推广链接归开店页 */
  const mapped = url => { const u = new URL(url, location.href), s = split(u.href), by = u.searchParams.get('by') || u.searchParams.get('ref'); if (/^\/((en|es|ar|fr|id)\/)?(index\.html)?$/.test(u.pathname)) { u.pathname = `/${s.lang}agents.html`; if (!u.hash) u.search = ''; } else if (s.page === 'seller-start' && by) return new URL(`/${lang}join.html?by=${encodeURIComponent(by)}`, location.href).href; else if (s.page === 'join') u.pathname = `/${lang}join.html`; return u.href; };
  let lastUrl = '', lastAt = 0;
  function open(link, from) {
    const o = new URL(link, location.href); if (o.origin !== location.origin) return void window.open(o.href, '_blank', 'noopener');
    if (/^\/img\//.test(o.pathname)) return picture(o.href); if (!/^\/(?:(?:en|es|ar|fr|id)\/)?(?:[a-z0-9-]+\.html)?$/.test(o.pathname)) return void window.open(o.href, '_blank', 'noopener');
    const url = mapped(o.href), now = performance.now(); if (url === lastUrl && now - lastAt < 700) return; lastUrl = url; lastAt = now; /* 连点两下只开一次 */
    const u = split(url), r = u.bare && sideOf(u.page), i = r ? SIDES[r].findIndex(t => t[0] === u.page) : -1;
    if (u.lang !== lang) { box.set('lang', u.lang.slice(0, 2) || 'zh'); return r ? anew(r, i, u.lang) : anew(role, at[role], u.lang, 0, url); }
    if (from && halves(u.page, split(urlOf(from)).page)) return flip(from, url);
    if (r) { if (stack.length) return land(r, i); const way = r !== role ? 1 : 0; if (way) came = role; return go(r, i, way); }
    const top = stack[stack.length - 1], on = from && !from.dataset.tab && from === top ? split(urlOf(from)).page : '', done = { request: 'messages', 'want-new': 'my-wants' }[on] === u.page;
    if (done && stack.length > 1 && urlOf(stack[stack.length - 2]) === u.x.href) return pop();
    push(url, u.page.startsWith('seller') || u.page === 'sell' || u.page === 'want' ? 'seller' : role, /^(request|want-new|signin|proven|paid)$/.test(on) ? from : null);
  }

  /* ---------- 返回。页面里的返回键、安卓的返回键、iPhone 从屏边滑回来，都走这一处：
     先收图，再收弹层与分步，再退一屏，再回到点过来的那一边，再回第一格，都没有了才离开。
     浏览器的历史里只多垫一格：返回键按下时它先被吃掉，还有得退就再垫一格 ---------- */
  let laid = false, skip = false;
  const inner = () => { const f = front(); return !!f && (f.holds || f.menus); }, more = () => !!pic || inner() || !!stack.length || !!came || !isIOS && at[role] > 0;
  function back(quick) { if (pic) return shutPic(); if (inner()) return tell(front(), 'back'); if (stack.length) return pop(quick); const c = came; came = null; return c ? go(c, at[c], -1) : go(role, 0); }
  function sync() { const m = more(); if (m && !laid) { laid = true; history.pushState({ stage: 1 }, ''); } else if (!m && laid && !skip && history.state && history.state.stage) { laid = false; skip = true; history.back(); } }
  addEventListener('popstate', () => { if (skip) { skip = false; return sync(); } if (!laid) return; laid = false; if (more()) back(isIOS); sync(); });

  /* ---------- 键盘：弹出来时底栏让开，几屏缩到键盘上边 ---------- */
  const view = window.visualViewport; let tall = innerHeight, wide = innerWidth;
  const fit = () => { if (innerWidth !== wide) { wide = innerWidth; tall = innerHeight; } tall = Math.max(tall, innerHeight); const h = view ? Math.round(view.height * view.scale) : innerHeight, kb = tall - h > 130 && !!document.activeElement && document.activeElement.tagName === 'IFRAME'; ph.classList.toggle('kb', kb); ph.style.height = kb ? h + 'px' : ''; if (kb || scrollY) scrollTo(0, 0); for (const f of every()) tell(f, 'insets', insets(f)); };
  const probe = $('.probe'), edge = k => parseFloat(getComputedStyle(probe)['padding' + k]) || 0;
  /* 页签那一屏底下就是底栏，不用让；伸到底时让出底栏的高，页面上的东西才不跟着挪 */
  function insets(f) { const b = ph.classList.contains('kb') ? 0 : edge('Bottom'), t = !!f && !!f.dataset.tab; return { top: edge('Top'), bottom: !t ? b : f === full ? nav.offsetHeight : 0, sheet: !t || f === full ? b : 0 }; }
  if (view) view.addEventListener('resize', fit); addEventListener('resize', fit);

  /* ---------- 页面找外壳的几样 ---------- */
  window.STAGE = {
    live: f => !document.hidden && f === front(),
    can: {
      open: (f, u) => open(u, f), replace: (f, u) => { const s = split(u); if (s.bare && sideOf(s.page)) return open(u); f.url = new URL(u, location.href).href; renew(f, u); }, half: (f, u) => flip(f, u), again: (f, y, pulled) => { stale(); return renew(f, urlOf(f), y, pulled); }, pulled: f => !!f.pulled,
      launch: (f, u) => { location.href = u; },
      /* 有新内容：背后读一份，停在同一处换上。正开着弹层、填着东西的先不换，下回露面再问 */
      fresh: f => { if (f !== front() || f.ghost || f.holds || f.menus || f.keeps || f.coming || ONCE.test(f.page)) return; if (f.half) { f.half.remove(); f.half = null; } renew(f, urlOf(f), null); },
      isTab: f => !!f.dataset.tab, spot: f => f.y || 0, insets, back: () => { const f = front(); if (f) f.holds = f.menus = false; back(); },
      side: f => f.dataset.role, role: (f, r) => { came = null; stack.length ? land(r, at[r]) : go(r, at[r]); }, met: (f, r) => { box.set('met', 1); anew(r, 0, lang); },
      /* 开了店的：底下那一边换成卖家 */
      joined: () => { box.set('met', 1); if (role !== 'seller') quiet('seller', at.seller); },
      language: (f, l) => { l = dir(l); if (l === lang) return; const s = stack.at(-1), u = s && split(urlOf(s)); return anew(role, at[role], l, seen ? yOf(seen) : 0, u && `/${l}${u.page}.html${u.x.search}${u.x.hash}`); },
      badge: (f, b, s) => { if (b !== unread[0] || s !== unread[1]) { unread = [b, s]; count(); } },
      /* hold：整屏被盖住，底栏也盖住；menu：只浮着一样东西；keep：正填着，别替它重读 */
      hold: (f, on) => { f.holds = on; look(); }, menu: (f, on) => { f.menus = on; look(); }, keep: (f, on) => { f.keeps = on; },
      /* 一屏改了东西：看得见的别的几屏在背后重读；另外两种身份的先收掉，点过去时再读 */
      changed: f => { stale(); clear(); clearTimeout(spread); spread = setTimeout(async () => {
        for (const [k, x] of [...frames]) if (x !== f && x !== seen && x !== shown && (!k.startsWith(role) || !STILL.test(x.page)) && !x.keeps) { if (x.half) x.half.remove(); x.remove(); frames.delete(k); }
        for (const x of [...stack].reverse().concat([...frames.values()])) if (x !== f && x.isConnected && !x.keeps) { if (x.half) { x.half.remove(); x.half = null; } await renew(x, urlOf(x), yOf(x)); }
      }, 300); },
    },
  };
  let spread = 0;
  /* ---------- 手头备一份（sw.js）：常点的几种页面，与隔一会儿更新一次的公开数据 ---------- */
  const say = m => { try { const w = navigator.serviceWorker && navigator.serviceWorker.controller; if (w) w.postMessage(m); } catch (e) { } };
  const stale = () => say({ stale: 1 }), DATA = ['catalog', 'profiles', 'state', 'stock', 'agents'].map(n => `/data/${n}.json`);
  function warm() { const own = { buyer: ['agents', 'goods', 'messages', 'orders', 'me', 'item', 'shop', 'agent', 'list', 'category', 'my-wants', 'request', 'parcels'], seller: ['want', 'sell', 'seller-items', 'seller-parcels', 'my-wants'], promote: [] }[role]; say({ warm: [...own, 'help', 'about'].map(tabUrl).concat(DATA) }); }
  setInterval(() => { if (!document.hidden) say({ warm: DATA }); }, 3e4); document.addEventListener('visibilitychange', () => { if (!document.hidden) say({ warm: DATA }); });
  /* 开场过后才装：装的时候不与眼前这一屏抢 */
  function aid() { if (navigator.serviceWorker) navigator.serviceWorker.register('/sw.js').then(() => navigator.serviceWorker.ready).then(() => setTimeout(warm, 800)).catch(() => { }); }
  /* 点了通知：不另开窗口，就在这里开那一页（sw.js） */
  if (navigator.serviceWorker) navigator.serviceWorker.addEventListener('message', e => { const u = e.data && e.data.open; if (typeof u === 'string' && u.startsWith('/') && !u.startsWith('//')) { lastUrl = ''; open(u); } });

  (async () => {
    history.replaceState(null, '', location.pathname + location.search); const to = hash && mapped(hash), s = to && split(to), met = box.get('met', 0);
    if (s && /^\/((en|es|ar|fr|id)\/)?[a-z0-9-]+\.html$/.test(s.x.pathname)) lang = s.lang;
    const r = s && s.bare && sideOf(s.page), i = r ? SIDES[r].findIndex(t => t[0] === s.page) : 0; if (r) role = r;
    const over = async u => { const f = make(ph, u, { role }); f.url = u; f.className = 'sub'; f.style.zIndex = level(stack.length); stack.push(f); await until(f, 8000); late(f); f.classList.add('on'); look(); await drawn(); return f; };
    /* 第一次打开：只读欢迎页这一屏。图形转好，滑到它在欢迎页上的位置，下面的内容随即铺开；页签等人选了身份再读 */
    if (!met) { const t0 = performance.now(), f = await over(`/${lang}hello.html`); await sleep(Math.max(0, 760 - performance.now() + t0)); await settle(f); const g = to && !r && await over(to); if (g) tell(g, 'seen'); return setTimeout(aid, 3200); }
    if (to && !r) { await over(to); raise(); } await go(role, i); raise(); look(); setTimeout(aid, 1200);
  })();
  /* 开场收起来 */
  function raise() { const s = $('.splash'); if (!s || s.gone) return; s.gone = true; s.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 180, fill: 'forwards' }).finished.catch(() => { }).then(() => s.remove()); }
  async function settle(f) {
    const s = $('.splash'), a = s && s.querySelector('.seal'), e = doc(f) && doc(f).querySelector('.helloseal'); if (!a || !e) { raise(); return tell(f, 'seen'); }
    const x = a.getBoundingClientRect(), y = e.getBoundingClientRect(), still = matchMedia('(prefers-reduced-motion:reduce)').matches; s.gone = true; tell(f, 'seen');
    s.style.background = 'none'; s.style.pointerEvents = 'none'; await a.animate([{ transform: 'none' }, { transform: `translate(${y.left - x.left}px,${y.top - x.top}px)` }], { duration: still ? 1 : 420, easing: EASE, fill: 'forwards' }).finished.catch(() => { });
    await sleep(still ? 0 : 900); await s.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 160, fill: 'forwards' }).finished.catch(() => { }); s.remove();
  }
})();
