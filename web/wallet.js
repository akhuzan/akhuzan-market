/* 圣山市场 · 钱包里的签名页：安卓应用请人用外部钱包登录或绑定地址时，在钱包自己的浏览器里打开这一页。
   签完把结果带回应用。结果先用应用给的一次性密钥加密：半路上谁截到这条回跳都读不出签名。
   这一页只签两种话：服务器现给的登录文字，与应用带来的、写明本站的绑定文字。 */
(function () {
  'use strict';
  const T = {
    zh: { t: '用钱包登录圣山市场', s: '只签一段话，用来认出你的地址。不转账，不花手续费。', tb: '把这个地址绑定到你的账号', go: '连接并签名', who: '连接钱包', busy: '请在钱包中确认', no: '请在钱包的浏览器里打开这一页', deny: '你在钱包里取消了，可以再点一次', other: a => `请在钱包里换到 ${a} 再试`, bad: '这条链接不完整，请回到应用重新开始', net: '连不上服务器，请重试', ok: '签好了', back: '回到圣山市场' },
    en: { t: 'Sign in to Akhuzan Market with your wallet', s: 'You sign one message so we know your address. It moves no funds and costs nothing.', tb: 'Link this address to your account', go: 'Connect and sign', who: 'Connect wallet', busy: 'Confirm in your wallet', no: 'Open this page in your wallet’s browser', deny: 'You cancelled in the wallet. You can tap again', other: a => `Switch to ${a} in your wallet and try again`, bad: 'This link is incomplete. Start again from the app', net: 'The server did not answer. Please try again', ok: 'Signed', back: 'Back to Akhuzan Market' },
    es: { t: 'Entra en Akhuzan Market con tu billetera', s: 'Firmas un mensaje para reconocer tu dirección. No mueve fondos ni cuesta nada.', tb: 'Vincular esta dirección a tu cuenta', go: 'Conectar y firmar', who: 'Conectar billetera', busy: 'Confirma en tu billetera', no: 'Abre esta página en el navegador de tu billetera', deny: 'Cancelaste en la billetera. Puedes tocar otra vez', other: a => `Cambia a ${a} en tu billetera e inténtalo otra vez`, bad: 'El enlace está incompleto. Empieza otra vez desde la aplicación', net: 'El servidor no respondió. Inténtalo otra vez', ok: 'Firmado', back: 'Volver a Akhuzan Market' },
    ar: { t: 'الدخول إلى سوق أخوزان بمحفظتك', s: 'توقّع رسالة واحدة لنعرف عنوانك. لا تنقل أموالًا ولا تكلّف شيئًا.', tb: 'ربط هذا العنوان بحسابك', go: 'اتصال وتوقيع', who: 'اتصال المحفظة', busy: 'أكّد في محفظتك', no: 'افتح هذه الصفحة في متصفح محفظتك', deny: 'ألغيت في المحفظة. يمكنك الضغط مجددًا', other: a => `بدّل إلى ${a} في محفظتك ثم حاول مجددًا`, bad: 'الرابط ناقص. ابدأ من التطبيق من جديد', net: 'لم يستجب الخادم. حاول مجددًا', ok: 'تم التوقيع', back: 'العودة إلى سوق أخوزان' },
    fr: { t: 'Connexion à Akhuzan Market avec votre portefeuille', s: 'Vous signez un message pour que nous reconnaissions votre adresse. Aucun transfert, aucun frais.', tb: 'Associer cette adresse à votre compte', go: 'Connecter et signer', who: 'Connecter le portefeuille', busy: 'Confirmez dans votre portefeuille', no: 'Ouvrez cette page dans le navigateur de votre portefeuille', deny: 'Vous avez annulé. Vous pouvez toucher à nouveau', other: a => `Passez à ${a} dans votre portefeuille et réessayez`, bad: 'Ce lien est incomplet. Recommencez depuis l’application', net: 'Le serveur n’a pas répondu. Réessayez', ok: 'Signé', back: 'Retour à Akhuzan Market' },
    id: { t: 'Masuk ke Akhuzan Market dengan dompet', s: 'Anda menandatangani satu pesan agar alamat Anda dikenali. Tidak memindahkan dana, tanpa biaya.', tb: 'Hubungkan alamat ini ke akun Anda', go: 'Hubungkan dan tanda tangan', who: 'Hubungkan dompet', busy: 'Konfirmasi di dompet Anda', no: 'Buka halaman ini di peramban dompet Anda', deny: 'Anda membatalkan di dompet. Ketuk lagi untuk mengulang', other: a => `Ganti ke ${a} di dompet lalu coba lagi`, bad: 'Tautan ini tidak lengkap. Mulai lagi dari aplikasi', net: 'Server tidak menjawab. Coba lagi', ok: 'Sudah ditandatangani', back: 'Kembali ke Akhuzan Market' },
  };
  const q = new URLSearchParams(location.search), L = T[q.get('l')] ? q.get('l') : 'zh', W = T[L], key = q.get('k') || '', op = q.get('op') || (q.get('m') ? 'sign' : 'login'), $ = s => document.querySelector(s);
  history.replaceState(null, '', location.pathname); /* 密钥不留在地址栏与历史里 */
  document.documentElement.lang = L === 'zh' ? 'zh-CN' : L; if (L === 'ar') document.documentElement.dir = 'rtl';
  const go = $('#go'), say = $('#say'), un = h => Uint8Array.from(h.match(/../g), x => parseInt(x, 16)), hex = u => [...u].map(b => b.toString(16).padStart(2, '0')).join(''), b64 = u => btoa(String.fromCharCode(...u)).replace(/\+/g, '-').replace(/\//g, '_').replace(/=+$/, '');
  $('h1').textContent = op === 'login' ? W.t : W.tb; $('#sub').textContent = W.s; go.textContent = op === 'who' ? W.who : W.go; document.title = $('h1').textContent;
  let text = null; try { if (q.get('m')) text = new TextDecoder().decode(Uint8Array.from(atob(q.get('m').replace(/-/g, '+').replace(/_/g, '/')), c => c.charCodeAt(0))); } catch (e) { }
  /* 绑定文字须是本站自己的那一种 */
  const mine = t => typeof t === 'string' && t.startsWith(`${location.host} asks `) && t.length < 1000;
  if (!/^[0-9a-f]{64}$/.test(key) || op === 'sign' && !(mine(text) && /^0x[0-9a-f]{40}$/.test(q.get('a') || ''))) { go.hidden = true; say.textContent = W.bad; return; }
  const provider = () => new Promise(r => { if (window.ethereum) return r(window.ethereum); const t = setTimeout(() => r(window.ethereum || null), 3000); addEventListener('ethereum#initialized', () => { clearTimeout(t); r(window.ethereum); }, { once: true }); });
  const deny = () => { throw { say: W.deny }; };
  async function home(result) {
    const raw = un(key), id = hex(new Uint8Array(await crypto.subtle.digest('SHA-256', raw))).slice(0, 32), iv = crypto.getRandomValues(new Uint8Array(12));
    const k = await crypto.subtle.importKey('raw', raw, 'AES-GCM', false, ['encrypt']), ct = new Uint8Array(await crypto.subtle.encrypt({ name: 'AES-GCM', iv }, k, new TextEncoder().encode(JSON.stringify(result)))), out = new Uint8Array(12 + ct.length); out.set(iv); out.set(ct, 12);
    const path = `open${L === 'zh' ? '' : '/' + L}/signin.html?wallet=1&s=${id}&e=${b64(out)}`, direct = `akhuzanmarket://${path}`;
    const a = document.createElement('a'); a.className = 'btn primary lg'; a.id = 'back'; a.textContent = W.back; a.href = direct; go.replaceWith(a); say.textContent = W.ok; location.href = direct;
  }
  go.onclick = async () => {
    say.textContent = ''; go.disabled = true;
    try {
      const eth = await provider(); if (!eth) throw { say: W.no };
      say.textContent = W.busy;
      const list = await eth.request({ method: 'eth_requestAccounts' }).catch(deny), a = String(list[0] || '').toLowerCase(); if (!/^0x[0-9a-f]{40}$/.test(a)) deny();
      if (op === 'who') return await home({ a });
      let message = text, nonce = '';
      if (op === 'sign') { const want = q.get('a'); if (a !== want) throw { say: W.other(want.slice(0, 6) + '…' + want.slice(-4)) }; }
      else { let r; try { r = await fetch('/api/auth/challenge', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ address: a }) }); if (!r.ok) throw 0; r = await r.json(); } catch (e) { throw { say: W.net }; } message = r.message; nonce = r.nonce; await new Promise(f => setTimeout(f, 500)); }
      const g = await eth.request({ method: 'personal_sign', params: ['0x' + hex(new TextEncoder().encode(message)), a] }).catch(deny);
      await home({ a, n: nonce, g });
    } catch (e) { say.textContent = e.say || W.deny; go.disabled = false; }
  };
})();
