/* 套在每一页上的第二段：在 base.js 之后、各页之前。
   去 Eravon 与钱包、复制、分享、存文件、通知，都用网站自己的做法，这里不另做。 */
(function () {
  'use strict';
  const X = window.AMX, A = window.AM, { N } = X;
  X.abs = u => new URL(u, location.href).href;
  /* 所在地换了：别的几屏照新的地方重读 */
  const setRegion = A.setRegion; A.setRegion = async v => { const r = await setRegion(v); N.changed(); return r; };
  A.ICON.refresh = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M19 12a7 7 0 1 1-2.2-5.1M19 4v4h-4"/></svg>';
})();
