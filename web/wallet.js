/* 圣山市场 · 钱包里的签名页：手机上请人用外部钱包登录或绑定地址时，在钱包自己的浏览器里打开这一页。
   从安卓应用来的（带 k）：签完把结果带回应用，先用应用给的一次性密钥加密，半路上谁截到这条回跳都读不出签名。
   从手机浏览器来的（带 h，由 /w/<编号> 转来）：签名交给服务器，由发起的那一页凭自己手里的秘密领走。
   两边不在同一个网络的，服务器不收；登录就改在这个钱包里登。
   这一页只签两种话：服务器现给的登录文字，与应用带来的、写明本站的绑定文字。 */
(function () {
  'use strict';
  const T = {
    zh: { t: '用钱包登录圣山市场', s: '只签一段话，用来认出你的地址。不转账，不花手续费。', tb: '把这个地址绑定到你的账号', go: '连接并签名', who: '连接钱包', busy: '请在钱包中确认', no: '请在钱包的浏览器里打开这一页', deny: '你在钱包里取消了，可以再点一次', other: a => `请在钱包里换到 ${a} 再试`, bad: '这条链接不完整，请回到刚才的页面重新开始', net: '连不上服务器，请重试', ok: '签好了', back: '回到圣山市场', w: { web: '从自己的浏览器点过来的才签。别人发来的链接，请关掉。', ok: '签好了', okS: '回到刚才的浏览器，那一页会自动继续。', old: '这次登录已过期，请回到浏览器重新开始', apart: '钱包和浏览器走的不是同一个网络。请关掉其中一边的代理，回到浏览器重新开始', here: '已在这个钱包里登录', enter: '进入圣山市场', odd: '这个钱包的签名用不了，请换一个钱包', taken: '这个地址已经是另一个账号，请换一个地址' } },
    en: { t: 'Sign in to Akhuzan Market with your wallet', s: 'You sign one message so we know your address. It moves no funds and costs nothing.', tb: 'Link this address to your account', go: 'Connect and sign', who: 'Connect wallet', busy: 'Confirm in your wallet', no: 'Open this page in your wallet’s browser', deny: 'You cancelled in the wallet. You can tap again', other: a => `Switch to ${a} in your wallet and try again`, bad: 'This link is incomplete. Go back to the page you came from and start again', net: 'The server did not answer. Please try again', ok: 'Signed', back: 'Back to Akhuzan Market', w: { web: 'Sign only if you came here from your own browser. If somebody sent you this link, close it.', ok: 'Signed', okS: 'Go back to your browser. That page carries on automatically.', old: 'This sign-in has expired. Start again in your browser', apart: 'The wallet and the browser are on different networks. Turn off the proxy in one of them and start again in your browser', here: 'You are signed in here, in this wallet', enter: 'Enter Akhuzan Market', odd: 'This wallet’s signature cannot be used here. Please try another wallet', taken: 'This address is another account already. Please use a different one' } },
    es: { t: 'Entra en Akhuzan Market con tu billetera', s: 'Firmas un mensaje para reconocer tu dirección. No mueve fondos ni cuesta nada.', tb: 'Vincular esta dirección a tu cuenta', go: 'Conectar y firmar', who: 'Conectar billetera', busy: 'Confirma en tu billetera', no: 'Abre esta página en el navegador de tu billetera', deny: 'Cancelaste en la billetera. Puedes tocar otra vez', other: a => `Cambia a ${a} en tu billetera e inténtalo otra vez`, bad: 'El enlace está incompleto. Vuelve a la página anterior y empieza otra vez', net: 'El servidor no respondió. Inténtalo otra vez', ok: 'Firmado', back: 'Volver a Akhuzan Market', w: { web: 'Firma solo si llegaste desde tu propio navegador. Si alguien te envió este enlace, ciérralo.', ok: 'Firmado', okS: 'Vuelve a tu navegador. Esa página continúa automáticamente.', old: 'Este inicio de sesión ha caducado. Empieza otra vez en tu navegador', apart: 'La billetera y el navegador usan redes distintas. Desactiva el proxy en uno de ellos y empieza otra vez en tu navegador', here: 'Has entrado aquí, en esta billetera', enter: 'Entrar en Akhuzan Market', odd: 'La firma de esta billetera no sirve aquí. Prueba con otra', taken: 'Esta dirección ya es otra cuenta. Usa una distinta' } },
    ar: { t: 'الدخول إلى سوق أخوزان بمحفظتك', s: 'توقّع رسالة واحدة لنعرف عنوانك. لا تنقل أموالًا ولا تكلّف شيئًا.', tb: 'ربط هذا العنوان بحسابك', go: 'اتصال وتوقيع', who: 'اتصال المحفظة', busy: 'أكّد في محفظتك', no: 'افتح هذه الصفحة في متصفح محفظتك', deny: 'ألغيت في المحفظة. يمكنك الضغط مجددًا', other: a => `بدّل إلى ${a} في محفظتك ثم حاول مجددًا`, bad: 'الرابط ناقص. عد إلى الصفحة السابقة وابدأ من جديد', net: 'لم يستجب الخادم. حاول مجددًا', ok: 'تم التوقيع', back: 'العودة إلى سوق أخوزان', w: { web: 'وقّع فقط إن وصلت من متصفحك أنت. إن أرسل إليك أحد هذا الرابط فأغلقه.', ok: 'تم التوقيع', okS: 'عد إلى متصفحك، وستتابع تلك الصفحة تلقائيًا.', old: 'انتهت صلاحية هذا الدخول. ابدأ من متصفحك من جديد', apart: 'المحفظة والمتصفح على شبكتين مختلفتين. أوقف الوكيل في أحدهما وابدأ من متصفحك من جديد', here: 'تم الدخول هنا في هذه المحفظة', enter: 'إلى سوق أخوزان', odd: 'لا يمكن استخدام توقيع هذه المحفظة هنا. جرّب محفظة أخرى', taken: 'هذا العنوان حساب آخر بالفعل. استخدم عنوانًا غيره' } },
    fr: { t: 'Connexion à Akhuzan Market avec votre portefeuille', s: 'Vous signez un message pour que nous reconnaissions votre adresse. Aucun transfert, aucun frais.', tb: 'Associer cette adresse à votre compte', go: 'Connecter et signer', who: 'Connecter le portefeuille', busy: 'Confirmez dans votre portefeuille', no: 'Ouvrez cette page dans le navigateur de votre portefeuille', deny: 'Vous avez annulé. Vous pouvez toucher à nouveau', other: a => `Passez à ${a} dans votre portefeuille et réessayez`, bad: 'Ce lien est incomplet. Revenez à la page précédente et recommencez', net: 'Le serveur n’a pas répondu. Réessayez', ok: 'Signé', back: 'Retour à Akhuzan Market', w: { web: 'Signez seulement si vous venez de votre propre navigateur. Si quelqu’un vous a envoyé ce lien, fermez-le.', ok: 'Signé', okS: 'Revenez à votre navigateur. Cette page-là continue automatiquement.', old: 'Cette connexion a expiré. Recommencez dans votre navigateur', apart: 'Le portefeuille et le navigateur sont sur deux réseaux différents. Désactivez le proxy de l’un d’eux et recommencez dans votre navigateur', here: 'Vous êtes connecté ici, dans ce portefeuille', enter: 'Entrer sur Akhuzan Market', odd: 'La signature de ce portefeuille ne peut pas servir ici. Essayez-en un autre', taken: 'Cette adresse est déjà un autre compte. Prenez-en une autre' } },
    id: { t: 'Masuk ke Akhuzan Market dengan dompet', s: 'Anda menandatangani satu pesan agar alamat Anda dikenali. Tidak memindahkan dana, tanpa biaya.', tb: 'Hubungkan alamat ini ke akun Anda', go: 'Hubungkan dan tanda tangan', who: 'Hubungkan dompet', busy: 'Konfirmasi di dompet Anda', no: 'Buka halaman ini di peramban dompet Anda', deny: 'Anda membatalkan di dompet. Ketuk lagi untuk mengulang', other: a => `Ganti ke ${a} di dompet lalu coba lagi`, bad: 'Tautan ini tidak lengkap. Kembali ke halaman sebelumnya dan mulai lagi', net: 'Server tidak menjawab. Coba lagi', ok: 'Sudah ditandatangani', back: 'Kembali ke Akhuzan Market', w: { web: 'Tanda tangani hanya jika Anda datang dari peramban sendiri. Jika tautan ini dikirim orang lain, tutuplah.', ok: 'Sudah ditandatangani', okS: 'Kembali ke peramban Anda. Halaman itu berlanjut otomatis.', old: 'Sesi masuk ini kedaluwarsa. Mulai lagi di peramban Anda', apart: 'Dompet dan peramban memakai jaringan berbeda. Matikan proksi di salah satunya lalu mulai lagi di peramban', here: 'Anda sudah masuk di sini, di dompet ini', enter: 'Masuk ke Akhuzan Market', odd: 'Tanda tangan dompet ini tidak dapat dipakai di sini. Coba dompet lain', taken: 'Alamat ini sudah menjadi akun lain. Gunakan alamat lain' } },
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
    const code = (v.error || {}).code; throw { code, say: code === 'E_NOT_FOUND' ? W.w.old : code === 'E_ELSEWHERE' ? W.w.apart : code === 'E_TAKEN' || code === 'E_REPLACED' ? W.w.taken : code === 'E_FORBIDDEN' || code === 'E_FORM' ? W.w.odd : W.net };
  };
  /* 手机浏览器来的：签名交给服务器。两边网络不同的，登录改在这里登完 */
  const end = (t, s) => { $('h1').textContent = document.title = t; $('#sub').textContent = s; say.textContent = ''; };
  async function toWeb(a, sign) {
    let m; try { m = (await post(`/auth/wallet/${web}/ask`, { address: a })).message; } catch (e) { if (e.code !== 'E_ELSEWHERE' || bind) throw e; }
    await new Promise(f => setTimeout(f, 500));
    if (m) { await post(`/auth/wallet/${web}/sign`, { signature: await sign(m) }); go.hidden = true; end(W.w.ok, W.w.okS); return; }
    const c = await post('/auth/challenge', { address: a }), r = await post('/auth/login', { address: a, nonce: c.nonce, signature: await sign(c.message) });
    localStorage.setItem('am.session', JSON.stringify(r.token));
    const on = document.createElement('a'); on.className = 'btn primary lg'; on.id = 'enter'; on.textContent = W.w.enter; on.href = L === 'zh' ? '/' : `/${L}/`; go.replaceWith(on); end(W.w.here, '');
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
