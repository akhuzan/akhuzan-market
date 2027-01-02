/* 从手机桌面的图标打开时：本站的每一页都进 shell.html 那个外壳，底下有页签，点进点出会滑动。
   浏览器里打开的、电脑上的，不动。外壳里的一屏是它的子页面，也不动。
   从 Eravon 与钱包签完、付完回来的三页也不动：它们把结果交给外壳里正等着的那一屏，随即关掉。放在页头，别的脚本跑起来之前就转走 */
(function () {
  'use strict';
  const ua = navigator.userAgent, phone = /Android|iPhone|iPad|iPod/i.test(ua) || /Macintosh/.test(ua) && navigator.maxTouchPoints > 1;
  if (self !== top || !phone || !(navigator.standalone === true || matchMedia('(display-mode: standalone)').matches)) return;
  if (/\/(signin|proven|paid)\.html$/.test(location.pathname)) return;
  try { if (sessionStorage.getItem('am.plain')) return; } catch (e) { }
  window.stop(); location.replace('/shell.html#' + location.pathname + location.search + location.hash);
})();
