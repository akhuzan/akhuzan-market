/* 圣山市场的 service worker：只做一件事，把服务器经浏览器推送服务发来的通知显示出来。
   通知只有标题、一句话和要打开的页面，不带消息内容。不缓存页面，不拦截请求。 */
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
    return self.clients.openWindow(url);
  }));
});
