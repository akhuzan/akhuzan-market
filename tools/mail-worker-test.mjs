#!/usr/bin/env node
// 收信小程序（deploy/mail-worker.js）的检查：各家邮箱写法不同的信，都读得出发件人、标题、正文与附件名；
// 先转给运营方的邮箱，再交给本站，本站不通时也不丢信。不联网。
import { letter } from '../deploy/mail-worker.js'; import worker from '../deploy/mail-worker.js'; import assert from 'node:assert/strict';
const enc = s => new TextEncoder().encode(s), b64 = s => Buffer.from(s).toString('base64'), of = (h, b) => letter(enc([...h, '', b].join('\r\n')));
const bin = (a, b, c) => { const x = Buffer.concat([Buffer.from(a), b, Buffer.from(c)]); return new Uint8Array(x); };

let l = of(['From: Ana <ana@mail.example>', 'Subject: Hello', 'Message-ID: <1@x>'], 'Hi\r\nthere\r\n');
assert.deepEqual(l, { from: 'ana@mail.example', name: 'Ana', subject: 'Hello', text: 'Hi\r\nthere', id: '<1@x>', refs: [], files: [], verified: null, auto: false });

/* 中文标题与名字，长标题折成几段；一个字被切在两段里 */
const zh = Buffer.from('我的订单一直没有开案');
l = of([`From: =?UTF-8?B?${b64('张三')}?= <Z@qq.example>`, `Subject: =?utf-8?B?${zh.subarray(0, 10).toString('base64')}?=`, ` =?utf-8?B?${zh.subarray(10).toString('base64')}?=`, 'Content-Type: text/plain; charset="utf-8"', 'Content-Transfer-Encoding: base64'], b64('你好，请问怎么办？'));
assert.equal(l.name, '张三'); assert.equal(l.subject, '我的订单一直没有开案'); assert.equal(l.text, '你好，请问怎么办？');

/* 国内邮箱常见的 GBK */
l = letter(bin('From: =?gb2312?B?xOO6ww==?= <a@163.example>\r\nSubject: =?GBK?Q?=C4=E3=BA=C3?=\r\nContent-Type: text/plain; charset=GBK\r\n\r\n', Buffer.from([0xc4, 0xe3, 0xba, 0xc3]), '\r\n'));
assert.equal(l.name, '你好'); assert.equal(l.subject, '你好'); assert.equal(l.text, '你好');

/* 多段：纯文字与网页两份取文字；附件只记名字，中文名两种写法 */
l = of(['From: "O\'Neil, Pat" <p@x.example>', 'Subject: =?iso-8859-1?Q?R=E9ponse_?= test', 'MIME-Version: 1.0', 'Content-Type: multipart/mixed; boundary="a+b"', 'In-Reply-To: <r2@akhuzan>', 'References: <r1@x>', ' <r2@akhuzan>'],
  ['--a+b', 'Content-Type: multipart/alternative; boundary=in', '', '--in', 'Content-Type: text/plain; charset=utf-8', 'Content-Transfer-Encoding: quoted-printable', '', 'Caf=C3=A9 =', 'ok', '--in', 'Content-Type: text/html', '', '<p>no</p>', '--in--', '',
    '--a+b', 'Content-Type: image/jpeg; name="x.jpg"', 'Content-Disposition: attachment; filename="photo 1.jpg"', 'Content-Transfer-Encoding: base64', '', 'AAAA', '--a+b', "Content-Disposition: attachment; filename*=utf-8''%E5%8F%91%E7%A5%A8.pdf", 'Content-Type: application/pdf', '', 'x', '--a+b--', ''].join('\r\n'));
assert.equal(l.name, "O'Neil, Pat"); assert.equal(l.subject, 'Réponse  test'); assert.equal(l.text, 'Café ok'); assert.deepEqual(l.files, ['photo 1.jpg', '发票.pdf']); assert.deepEqual(l.refs, ['<r1@x>', '<r2@akhuzan>']);

/* 只有网页的：脚本与样式去掉，换行留着 */
l = of(['From: a@b.example', 'Content-Type: text/html; charset=utf-8'], '<html><head><style>p{}</style></head><body><p>Hi&nbsp;&#x4f60;&amp;</p><script>alert(1)</script><div>line<br>two</div><ul><li>x</li></ul></body></html>');
assert.equal(l.from, 'a@b.example'); assert.equal(l.text, 'Hi 你&\n\nline\ntwo\n\n· x');

/* 收信方自己的核对写在最上面；信里自带的不算数 */
l = of(['Authentication-Results: mx.cloudflare.net; dkim=none; dmarc=fail', 'Authentication-Results: mx.cloudflare.net; dmarc=pass', 'From: x@bank.example'], 'x'); assert.equal(l.verified, false);
l = of(['Authentication-Results: mx.cloudflare.net; dmarc=pass header.from=b.example', 'From: x@b.example'], 'x'); assert.equal(l.verified, true);
for (const h of ['Auto-Submitted: auto-replied', 'Precedence: bulk', 'List-Id: <l.x>']) assert.equal(of(['From: a@b.example', h], 'x').auto, true, h);
assert.equal(of(['From: MAILER-DAEMON@x.example'], 'x').auto, true); assert.equal(of(['From: a@b.example', 'Auto-Submitted: no'], 'x').auto, false);

/* 残缺与恶意的信：不抛错、不卡住 */
for (const s of ['', '\r\n', 'From', 'From: \r\n\r\n', 'Content-Type: multipart/mixed; boundary=a\r\n\r\n--a\r\n--a\r\n--a', 'Content-Type: multipart/mixed; boundary="("\r\n\r\n--(\r\n\r\nx', 'Subject: =?utf-8?B?!!!?=\r\n\r\n', 'Content-Type: text/plain; charset=nope\r\n\r\nx', 'From: ' + '<'.repeat(5000) + '\r\n\r\n']) letter(enc(s));
{ let s = 'x'; for (let i = 0; i < 40; i++) s = `Content-Type: multipart/mixed; boundary=b${i}\r\n\r\n--b${i}\r\n${s}\r\n--b${i}--`; letter(enc(s)); }
{ const t = Date.now(); letter(enc('Content-Type: text/html\r\n\r\n' + '<!--'.repeat(50000))); letter(enc('Content-Type: text/html\r\n\r\n' + '<style'.repeat(30000))); letter(enc('Content-Transfer-Encoding: quoted-printable\r\n\r\n' + ' \t'.repeat(60000) + 'x')); letter(enc('Content-Type: text/html\r\n\r\n' + '<'.repeat(200000))); letter(enc('Content-Type: x' + ';  a'.repeat(60000) + '\r\n\r\nx')); letter(enc('Subject: ' + '=?a?b?'.repeat(60000) + '\r\n\r\nx')); assert.ok(Date.now() - t < 4000, '怪信不拖住：' + (Date.now() - t) + ' ms'); }
assert.equal(of(['From: a@b.example'], '好'.repeat(90000)).text.length, 60000);

/* 先转走，再交给本站；本站不通时重试，转走的那份不受影响 */
const did = []; globalThis.setTimeout = f => { f(); };
globalThis.fetch = async (u, o) => { did.push(['site', u, o.headers.authorization, JSON.parse(o.body).subject]); return { ok: did.length > 3, status: 503 }; };
const raw = enc('From: a@b.example\r\nSubject: S\r\n\r\nx'), env = { FORWARD_TO: 'me@x.example', SITE: 'https://m.example', KEY: 'k' };
await worker.email({ rawSize: raw.length, raw: new Blob([raw]).stream(), forward: async a => did.push(['forward', a]) }, env);
assert.deepEqual(did.map(x => x[0]), ['forward', 'site', 'site', 'site']); assert.deepEqual(did[1], ['site', 'https://m.example/api/mail/in', 'Bearer k', 'S']);
console.log('收信小程序全检通过');
