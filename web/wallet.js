/* 圣山市场 · 钱包里的签名页：手机上请人用外部钱包登录或绑定地址时，在钱包自己的浏览器里打开这一页。
   从安卓应用来的（带 k）：签完把结果带回应用，先用应用给的一次性密钥加密，半路上谁截到这条回跳都读不出签名。
   从手机浏览器来的（带 h，由 /w/<编号> 转来）：签名交给服务器，由发起的那一页凭自己手里的秘密领走。
   两边不在同一个网络的，服务器交回六位数字：这里显示，到发起的那一页去填。
   这一页只签两种话：服务器现给的登录文字，与应用带来的、写明本站的绑定文字。 */
(function () {
  'use strict';
  const T = {
    zh: { t: '用钱包登录圣山市场', s: '只签一段话，用来认出你的地址。不转账，不花手续费。', tb: '把这个地址绑定到你的账号', go: '连接并签名', who: '连接钱包', busy: '请在钱包中确认', no: '请在钱包的浏览器里打开这一页', deny: '你在钱包里取消了，可以再点一次', other: a => `请在钱包里换到 ${a} 再试`, bad: '这条链接不完整，请回到刚才的页面重新开始', net: '连不上服务器，请重试', ok: '签好了', back: '回到圣山市场', w: { kb: '回到浏览器', kg: '回到 Grok Bot', sb: '没有跳转的，从最近使用的应用里切回浏览器，那一页会自动继续。', sg: '没有跳转的，iPhone 点左上角的「Grok Bot」，其他手机从最近使用的应用里切回 Grok Bot。窗口已经关掉的，在 Grok Bot 里再连接一次。', ct: '签好了。回去填这六位数字', cs: '只填在你自己打开的那个窗口里，不要发给任何人。', sa: '从最近使用的应用里切回刚才的应用，那一页会自动继续。', web: '从自己的浏览器点过来的才签。别人发来的链接，请关掉。', ok: '签好了', okS: '回到刚才的浏览器，那一页会自动继续。', old: '这次登录已过期，请回到浏览器重新开始', odd: '这个钱包的签名用不了，请换一个钱包', taken: '这个地址已经是另一个账号，请换一个地址' } },
    en: { t: 'Sign in to Akhuzan Market with your wallet', s: 'You sign one message so we know your address. It moves no funds and costs nothing.', tb: 'Link this address to your account', go: 'Connect and sign', who: 'Connect wallet', busy: 'Confirm in your wallet', no: 'Open this page in your wallet’s browser', deny: 'You cancelled in the wallet. You can tap again', other: a => `Switch to ${a} in your wallet and try again`, bad: 'This link is incomplete. Go back to the page you came from and start again', net: 'The server did not answer. Please try again', ok: 'Signed', back: 'Back to Akhuzan Market', w: { kb: 'Back to the browser', kg: 'Back to Grok Bot', sb: 'If nothing opens, switch back to your browser from your recent apps. That page carries on by itself.', sg: 'On iPhone, tap “Grok Bot” at the top left. On other phones, switch back to Grok Bot from your recent apps. If its window has closed, connect again in Grok Bot.', ct: 'Signed. Now enter these six digits', cs: 'Type them only in the window you opened yourself. Never send them to anyone.', sa: 'Switch back to the app you came from, in your recent apps. That page carries on by itself.', web: 'Sign only if you came here from your own browser. If somebody sent you this link, close it.', ok: 'Signed', okS: 'Go back to your browser. That page carries on automatically.', old: 'This sign-in has expired. Start again in your browser', odd: 'This wallet’s signature cannot be used here. Please try another wallet', taken: 'This address is another account already. Please use a different one' } },
    es: { t: 'Entra en Akhuzan Market con tu billetera', s: 'Firmas un mensaje para reconocer tu dirección. No mueve fondos ni cuesta nada.', tb: 'Vincular esta dirección a tu cuenta', go: 'Conectar y firmar', who: 'Conectar billetera', busy: 'Confirma en tu billetera', no: 'Abre esta página en el navegador de tu billetera', deny: 'Cancelaste en la billetera. Puedes tocar otra vez', other: a => `Cambia a ${a} en tu billetera e inténtalo otra vez`, bad: 'El enlace está incompleto. Vuelve a la página anterior y empieza otra vez', net: 'El servidor no respondió. Inténtalo otra vez', ok: 'Firmado', back: 'Volver a Akhuzan Market', w: { kb: 'Volver al navegador', kg: 'Volver a Grok Bot', sb: 'Si no se abre nada, vuelve al navegador desde tus apps recientes. Esa página sigue sola.', sg: 'En iPhone, toca «Grok Bot» arriba a la izquierda. En otros teléfonos, vuelve a Grok Bot desde tus apps recientes. Si su ventana se cerró, conéctalo otra vez en Grok Bot.', ct: 'Firmado. Ahora escribe estos seis dígitos', cs: 'Escríbelos solo en la ventana que abriste tú. No se los envíes a nadie.', sa: 'Vuelve a la app anterior desde tus apps recientes. Esa página sigue sola.', web: 'Firma solo si llegaste desde tu propio navegador. Si alguien te envió este enlace, ciérralo.', ok: 'Firmado', okS: 'Vuelve a tu navegador. Esa página continúa automáticamente.', old: 'Este inicio de sesión ha caducado. Empieza otra vez en tu navegador', odd: 'La firma de esta billetera no sirve aquí. Prueba con otra', taken: 'Esta dirección ya es otra cuenta. Usa una distinta' } },
    ar: { t: 'الدخول إلى سوق أخوزان بمحفظتك', s: 'توقّع رسالة واحدة لنعرف عنوانك. لا تنقل أموالًا ولا تكلّف شيئًا.', tb: 'ربط هذا العنوان بحسابك', go: 'اتصال وتوقيع', who: 'اتصال المحفظة', busy: 'أكّد في محفظتك', no: 'افتح هذه الصفحة في متصفح محفظتك', deny: 'ألغيت في المحفظة. يمكنك الضغط مجددًا', other: a => `بدّل إلى ${a} في محفظتك ثم حاول مجددًا`, bad: 'الرابط ناقص. عد إلى الصفحة السابقة وابدأ من جديد', net: 'لم يستجب الخادم. حاول مجددًا', ok: 'تم التوقيع', back: 'العودة إلى سوق أخوزان', w: { kb: 'العودة إلى المتصفح', kg: 'العودة إلى Grok Bot', sb: 'إن لم يُفتح شيء، عُد إلى المتصفح من التطبيقات الأخيرة، وستتابع الصفحة تلقائيًا.', sg: 'على iPhone اضغط «Grok Bot» أعلى اليسار. على الهواتف الأخرى عُد إلى Grok Bot من التطبيقات الأخيرة. إن كانت نافذته قد أُغلقت فأعد الاتصال من Grok Bot.', ct: 'تم التوقيع. أدخل الآن هذه الأرقام الستة', cs: 'اكتبها فقط في النافذة التي فتحتها بنفسك، ولا ترسلها إلى أحد.', sa: 'عُد إلى التطبيق السابق من التطبيقات الأخيرة، وستتابع الصفحة تلقائيًا.', web: 'وقّع فقط إن وصلت من متصفحك أنت. إن أرسل إليك أحد هذا الرابط فأغلقه.', ok: 'تم التوقيع', okS: 'عد إلى متصفحك، وستتابع تلك الصفحة تلقائيًا.', old: 'انتهت صلاحية هذا الدخول. ابدأ من متصفحك من جديد', odd: 'لا يمكن استخدام توقيع هذه المحفظة هنا. جرّب محفظة أخرى', taken: 'هذا العنوان حساب آخر بالفعل. استخدم عنوانًا غيره' } },
    fr: { t: 'Connexion à Akhuzan Market avec votre portefeuille', s: 'Vous signez un message pour que nous reconnaissions votre adresse. Aucun transfert, aucun frais.', tb: 'Associer cette adresse à votre compte', go: 'Connecter et signer', who: 'Connecter le portefeuille', busy: 'Confirmez dans votre portefeuille', no: 'Ouvrez cette page dans le navigateur de votre portefeuille', deny: 'Vous avez annulé. Vous pouvez toucher à nouveau', other: a => `Passez à ${a} dans votre portefeuille et réessayez`, bad: 'Ce lien est incomplet. Revenez à la page précédente et recommencez', net: 'Le serveur n’a pas répondu. Réessayez', ok: 'Signé', back: 'Retour à Akhuzan Market', w: { kb: 'Revenir au navigateur', kg: 'Revenir à Grok Bot', sb: 'Si rien ne s’ouvre, revenez au navigateur depuis vos applis récentes. La page continue toute seule.', sg: 'Sur iPhone, touchez « Grok Bot » en haut à gauche. Sur les autres téléphones, revenez à Grok Bot depuis vos applis récentes. Si sa fenêtre s’est fermée, reconnectez depuis Grok Bot.', ct: 'Signé. Saisissez maintenant ces six chiffres', cs: 'Uniquement dans la fenêtre que vous avez ouverte vous-même. Ne les envoyez à personne.', sa: 'Revenez à l’appli précédente depuis vos applis récentes. La page continue toute seule.', web: 'Signez seulement si vous venez de votre propre navigateur. Si quelqu’un vous a envoyé ce lien, fermez-le.', ok: 'Signé', okS: 'Revenez à votre navigateur. Cette page-là continue automatiquement.', old: 'Cette connexion a expiré. Recommencez dans votre navigateur', odd: 'La signature de ce portefeuille ne peut pas servir ici. Essayez-en un autre', taken: 'Cette adresse est déjà un autre compte. Prenez-en une autre' } },
    id: { t: 'Masuk ke Akhuzan Market dengan dompet', s: 'Anda menandatangani satu pesan agar alamat Anda dikenali. Tidak memindahkan dana, tanpa biaya.', tb: 'Hubungkan alamat ini ke akun Anda', go: 'Hubungkan dan tanda tangan', who: 'Hubungkan dompet', busy: 'Konfirmasi di dompet Anda', no: 'Buka halaman ini di peramban dompet Anda', deny: 'Anda membatalkan di dompet. Ketuk lagi untuk mengulang', other: a => `Ganti ke ${a} di dompet lalu coba lagi`, bad: 'Tautan ini tidak lengkap. Kembali ke halaman sebelumnya dan mulai lagi', net: 'Server tidak menjawab. Coba lagi', ok: 'Sudah ditandatangani', back: 'Kembali ke Akhuzan Market', w: { kb: 'Kembali ke peramban', kg: 'Kembali ke Grok Bot', sb: 'Jika tidak ada yang terbuka, kembali ke peramban dari aplikasi terbaru. Halaman itu berlanjut sendiri.', sg: 'Di iPhone, ketuk “Grok Bot” di kiri atas. Di ponsel lain, kembali ke Grok Bot dari aplikasi terbaru. Jika jendelanya sudah tertutup, hubungkan lagi di Grok Bot.', ct: 'Sudah ditandatangani. Masukkan enam angka ini', cs: 'Ketik hanya di jendela yang Anda buka sendiri. Jangan kirim ke siapa pun.', sa: 'Kembali ke aplikasi sebelumnya dari aplikasi terbaru. Halaman itu berlanjut sendiri.', web: 'Tanda tangani hanya jika Anda datang dari peramban sendiri. Jika tautan ini dikirim orang lain, tutuplah.', ok: 'Sudah ditandatangani', okS: 'Kembali ke peramban Anda. Halaman itu berlanjut otomatis.', old: 'Sesi masuk ini kedaluwarsa. Mulai lagi di peramban Anda', odd: 'Tanda tangan dompet ini tidak dapat dipakai di sini. Coba dompet lain', taken: 'Alamat ini sudah menjadi akun lain. Gunakan alamat lain' } },
  };
  const q = new URLSearchParams(location.search), L = T[q.get('l')] ? q.get('l') : 'zh', W = T[L], key = q.get('k') || '', op = q.get('op') || (q.get('m') ? 'sign' : 'login'), web = /^[0-9a-f]{32}$/.test(q.get('h') || '') ? q.get('h') : '', $ = s => document.querySelector(s);
  history.replaceState(null, '', location.pathname); /* 密钥不留在地址栏与历史里 */
  document.documentElement.lang = L === 'zh' ? 'zh-CN' : L; if (L === 'ar') document.documentElement.dir = 'rtl';
  const go = $('#go'), say = $('#say'), un = h => Uint8Array.from(h.match(/../g), x => parseInt(x, 16)), hex = u => [...u].map(b => b.toString(16).padStart(2, '0')).join(''), b64 = u => btoa(String.fromCharCode(...u)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
  const bind = web ? q.get('b') === '1' : op !== 'login';
  $('h1').textContent = bind ? W.tb : W.t; $('#sub').textContent = W.s; if (web) $('#sub').append(document.createElement('br'), W.w.web); go.textContent = op === 'who' ? W.who : W.go; document.title = $('h1').textContent;
  let text = null; try { if (q.get('m')) text = new TextDecoder().decode(Uint8Array.from(atob(q.get('m').replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0))); } catch (e) { }
  /* 绑定文字须是本站自己的那一种 */
  const mine = t => typeof t === 'string' && t.startsWith(`${location.host} asks `) && t.length < 1000;
  if (!web && !/^[0-9a-f]{64}$/.test(key) || op === 'sign' && !(mine(text) && /^0x[0-9a-f]{40}$/.test(q.get('a') || ''))) { go.hidden = true; say.textContent = W.bad; return; }
  const provider = () => new Promise(r => { if (window.ethereum) return r(window.ethereum); const t = setTimeout(() => r(window.ethereum || null), 3000); addEventListener('ethereum#initialized', () => { clearTimeout(t); r(window.ethereum); }, { once: true }); });
  const deny = () => { throw { say: W.deny }; };
  async function home(result) {
    const raw = un(key), id = hex(new Uint8Array(await crypto.subtle.digest('SHA-256', raw))).slice(0, 32), iv = crypto.getRandomValues(new Uint8Array(12));
    const k = await crypto.subtle.importKey('raw', raw, 'AES-GCM', false, ['encrypt']), ct = new Uint8Array(await crypto.subtle.encrypt({ name: 'AES-GCM', iv }, k, new TextEncoder().encode(JSON.stringify(result)))), out = new Uint8Array(12 + ct.length); out.set(iv); out.set(ct, 12);
    const path = `open${L === 'zh' ? '' : '/' + L}/signin.html?wallet=1&s=${id}&e=${b64(out)}`, direct = `akhuzanmarket://${path}`;
    const a = document.createElement('a'); a.className = 'btn primary lg'; a.id = 'back'; a.textContent = W.back; a.href = direct; go.replaceWith(a); say.textContent = W.ok; location.href = direct;
  }
  const post = async (path, body) => {
    let r; try { r = await fetch('/api' + path, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) }); } catch (e) { throw { say: W.net }; }
    const v = await r.json().catch(() => ({})); if (r.ok) return v;
    const code = (v.error || {}).code; throw { code, say: code === 'E_NOT_FOUND' ? W.w.old : code === 'E_TAKEN' || code === 'E_REPLACED' ? W.w.taken : code === 'E_FORBIDDEN' || code === 'E_FORM' ? W.w.odd : W.net };
  };
  /* 签完回到来的地方：手机浏览器开一页领走登录，Grok Bot 回到它的应用。各家钱包放不放行由它们定，所以自动试一次，再留一枚键，并写明怎么自己切回去。
     自动那一次放在小框里，打不开时这一页还在；MetaMask 自己拦下再问，可以直接跳 */
  const from = q.get('f') || '', MM = /MetaMask/i.test(navigator.userAgent);
  function backLink(code) {
    const at = `${location.host}${L === 'zh' ? '' : '/' + L}/signin.html?phone=1${code ? '&c=' + code : ''}`, u = 'https://' + at, e = encodeURIComponent, pkg = { chrome: 'com.android.chrome', samsung: 'com.sec.android.app.sbrowser', firefox: 'org.mozilla.firefox', edge: 'com.microsoft.emmx', opera: 'com.opera.browser', brave: 'com.brave.browser' }[from];
    if (from === 'grok') return 'grokbot://'; /* 只把它叫到前面：带上别的，开着的授权窗口可能被收掉 */
    if (from === 'chrome' && MM) return `googlechrome://navigate?url=${e(u)}`;
    if (pkg) return `intent://${at}#Intent;scheme=https;package=${pkg};end`;
    return { 'ios-safari': 'x-safari-' + u, 'ios-chrome': 'googlechromes://' + at, 'ios-firefox': `firefox://open-url?url=${e(u)}`, 'ios-edge': 'microsoft-edge-' + u }[from] || '';
  }
  function goBack(code) {
    const to = backLink(code); end(code ? W.w.ct : W.w.ok, '');
    if (code) { const b = document.createElement('p'); b.id = 'code'; b.dir = 'ltr'; b.textContent = code.slice(0, 3) + ' ' + code.slice(3); $('#sub').textContent = W.w.cs; $('#sub').after(b); } say.textContent = from === 'grok' ? W.w.sg : from === 'app' ? W.w.sa : to ? W.w.sb : W.w.okS; if (!to) return void (go.hidden = true);
    const a = document.createElement('a'); a.className = 'btn primary lg'; a.id = 'back'; a.textContent = from === 'grok' ? W.w.kg : W.w.kb; a.href = to; go.replaceWith(a);
    if (code && from === 'grok') return; /* 先看清数字再走 */
    if (MM) return void (location.href = to);
    const f = document.createElement('iframe'); f.hidden = true; f.src = to; document.body.append(f);
  }
  /* 手机浏览器来的：签名交给服务器 */
  const end = (t, s) => { $('h1').textContent = document.title = t; $('#sub').textContent = s; say.textContent = ''; };
  async function toWeb(a, sign) {
    const m = (await post(`/auth/wallet/${web}/ask`, { address: a })).message;
    await new Promise(f => setTimeout(f, 500));
    goBack((await post(`/auth/wallet/${web}/sign`, { signature: await sign(m) })).code);
  }
  go.onclick = async () => {
    say.textContent = ''; go.disabled = true;
    try {
      const eth = await provider(); if (!eth) throw { say: W.no };
      say.textContent = W.busy;
      const list = await eth.request({ method: 'eth_requestAccounts' }).catch(deny), a = String(list[0] || '').toLowerCase(); if (!/^0x[0-9a-f]{40}$/.test(a)) deny();
      const sign = m => eth.request({ method: 'personal_sign', params: ['0x' + hex(new TextEncoder().encode(m)), a] }).catch(deny);
      if (web) return await toWeb(a, sign);
      if (op === 'who') return await home({ a });
      let message = text, nonce = '';
      if (op === 'sign') { const want = q.get('a'); if (a !== want) throw { say: W.other(want.slice(0, 6) + '…' + want.slice(-4)) }; }
      else { let r; try { r = await fetch('/api/auth/challenge', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ address: a }) }); if (!r.ok) throw 0; r = await r.json(); } catch (e) { throw { say: W.net }; } message = r.message; nonce = r.nonce; await new Promise(f => setTimeout(f, 500)); }
      await home({ a, n: nonce, g: await sign(message) });
    } catch (e) { say.textContent = e.say || W.deny; go.disabled = false; }
  };
})();
