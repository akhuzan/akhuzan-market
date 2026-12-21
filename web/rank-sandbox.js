/* 自定义排序代码的隔离间。本文件由服务器带着自己的内容安全策略发出
   (default-src 'none'; script-src 'unsafe-eval'; connect-src 'none')：
   在这里运行的代码连不了网，读不到页面，也读不到本机存储。只收目录条目的精简形与本机记录，交回排好的商品号。 */
'use strict';
self.onmessage = function (e) {
  try {
    var d = e.data;
    var f = new Function('items', 'ctx', '"use strict";' + d.code + '\n;if (typeof rank !== "function") throw new Error("rank is not a function"); return rank(items, ctx);');
    var out = f(d.items, d.ctx);
    if (!Array.isArray(out)) throw new Error('rank must return an array');
    var ids = [];
    for (var i = 0; i < out.length; i++) { var x = out[i]; ids.push(String(x && typeof x === 'object' ? x.id : x)); }
    self.postMessage({ ok: true, ids: ids });
  } catch (err) {
    self.postMessage({ ok: false, error: String(err && err.message || err) });
  }
};
