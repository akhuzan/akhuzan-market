/* 圣山市场的 service worker，做两件事：
   一、显示服务器经浏览器推送服务发来的通知。通知只有标题、一句话和要打开的页面，不带消息内容。
   二、从手机桌面打开时，把各屏的页面与公开数据（/data/）留一份在手头，点开就有，背后再核新的；没有网络时用留着的。
   只管外壳里的各屏。账号、消息、订单这些接口一概不存，浏览器里打开的网站也不经过这里。 */
const PAGES = 'am.pages.1', DATA = 'am.data.1', HERE = self.location.origin;
const clock = async r => new Response(await r.blob(), { status: r.status, headers: (h => { h.set('x-kept', String(Date.now())); h.delete('content-encoding'); h.delete('content-length'); return h; })(new Headers(r.headers)) });
const age = r => Date.now() - (+r.headers.get('x-kept') || 0);
const keep = async (name, key, ask) => { const r = await ask(); if (r.ok && !r.redirected) { const k = await clock(r.clone()); (await caches.open(name)).put(key, k).catch(() => { }); } return r; };
const soon = (p, ms) => Promise.race([p, new Promise(r => setTimeout(r, ms))]);
/* 一屏的页面：十分钟内用留着的；再旧一些的先问服务器，慢了还是用留着的 */
const screen = path => keep(PAGES, HERE + path, () => fetch(HERE + path, { headers: { 'X-Screen': '1' }, cache: 'no-cache' }));
async function page(e, path) {
  const had = await (await caches.open(PAGES)).match(HERE + path, { ignoreVary: true }), ask = screen(path).catch(() => null); e.waitUntil(ask);
  if (had && age(had) < 6e5) return had; return await (had ? soon(ask, 700) : ask) || had || Response.error();
}
/* 公开数据：少变的几页 45 秒内用留着的；商品、消息、订单这些页带着 X-Fresh 来，当场读 */
const open45 = (path, req) => keep(DATA, HERE + path, () => fetch(req || HERE + path, { cache: 'no-cache' }));
async function data(e, path) {
  const c = e.clientId && await self.clients.get(e.clientId); if (!c || c.frameType !== 'nested') return fetch(e.request);
  const had = await (await caches.open(DATA)).match(HERE + path, { ignoreVary: true }); if (e.request.headers.has('x-fresh')) return open45(path).catch(() => had || Response.error());
  const ask = open45(path).catch(() => null); e.waitUntil(ask);
  return had && age(had) < 45e3 ? had : await ask || had || Response.error();
}
self.addEventListener('fetch', e => {
  const q = e.request, u = new URL(q.url); if (q.method !== 'GET' || u.origin !== HERE) return;
  if (q.destination === 'iframe' && /^\/(?:(?:en|es|ar|fr|id)\/)?[a-z0-9-]+\.html$/.test(u.pathname)) return e.respondWith(page(e, u.pathname));
  if (/^\/data\/[a-z0-9-]+\.json$/.test(u.pathname) && !u.search && q.cache !== 'no-store') e.respondWith(data(e, u.pathname));
});
/* 外壳交代的：warm 先备好这几样；stale 人做了改动或下拉刷新，公开数据重新读 */
self.addEventListener('message', e => {
  const d = e.data || {};
  if (d.stale) e.waitUntil(caches.delete(DATA));
  if (Array.isArray(d.warm)) e.waitUntil((async () => { for (const p of d.warm) { if (typeof p !== 'string' || !p.startsWith('/') || p.startsWith('//')) continue; const k = p.startsWith('/data/'), had = await (await caches.open(k ? DATA : PAGES)).match(HERE + p, { ignoreVary: true }); if (!had || age(had) > (k ? 25e3 : 3e5)) await (k ? open45(p) : screen(p)).catch(() => { }); } })());
});
self.addEventListener('install', () => self.skipWaiting());
self.addEventListener('activate', e => e.waitUntil(self.clients.claim()));
self.addEventListener('push', e => {
  let d = {};
  try { d = e.data.json(); } catch (x) { }
  const url = typeof d.url === 'string' && d.url.startsWith('/') && !d.url.startsWith('//') ? d.url : '/';
  e.waitUntil(self.registration.showNotification(String(d.title || '圣山市场'), { body: String(d.body || ''), tag: String(d.tag || 'note'), data: { url } }));
});
self.addEventListener('notificationclick', e => {
  e.notification.close();
  const url = new URL((e.notification.data && e.notification.data.url) || '/', self.location.origin).href;
  e.waitUntil(self.clients.matchAll({ type: 'window', includeUncontrolled: true }).then(list => {
    /* 从桌面打开的那一份开着：就在它里面开那一页 */
    const home = list.find(c => c.frameType !== 'nested' && new URL(c.url).pathname === '/shell.html'); if (home) { home.postMessage({ open: url.slice(self.location.origin.length) }); return home.focus(); }
    for (const c of list) if (c.url.split('#')[0] === url.split('#')[0] && 'focus' in c) { c.navigate(url); return c.focus(); }
    /* 装在桌面上的由外壳开那一页；没装的，外壳那一页转到网站 */
    return self.clients.openWindow(HERE + '/shell.html#' + url.slice(HERE.length));
  }));
});
