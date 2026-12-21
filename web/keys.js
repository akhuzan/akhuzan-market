/* 本站账号的钥：secp256k1，只用于登录本站，不管钱。椭圆曲线用 vendor/noble-secp256k1.js(MIT)，
   Keccak-256、助记词(BIP-39，英文词表 vendor/bip39-english.txt)、钥的推导(BIP-32，路径 m/44'/60'/0'/0/0)
   与口令的两把钥都在本文件里，哈希与对称加密用浏览器自带的 WebCrypto。测试见 tools/keys-test.mjs。
   助记词与私钥只在浏览器里出现；交给服务器保管的是用口令加密过的助记词熵，服务器解不开。 */
(function (root) {
  'use strict';
  const M = (1n << 64n) - 1n;
  const RC = [0x1n, 0x8082n, 0x800000000000808an, 0x8000000080008000n, 0x808bn, 0x80000001n, 0x8000000080008081n, 0x8000000000008009n, 0x8an, 0x88n, 0x80008009n, 0x8000000an,
    0x8000808bn, 0x800000000000008bn, 0x8000000000008089n, 0x8000000000008003n, 0x8000000000008002n, 0x8000000000000080n, 0x800an, 0x800000008000000an, 0x8000000080008081n, 0x8000000000008080n, 0x80000001n, 0x8000000080008008n];
  const ROT = [1, 3, 6, 10, 15, 21, 28, 36, 45, 55, 2, 14, 27, 41, 56, 8, 25, 43, 62, 18, 39, 61, 20, 44];
  const PIL = [10, 7, 11, 17, 18, 3, 5, 16, 8, 21, 24, 4, 15, 23, 19, 13, 12, 2, 20, 14, 22, 9, 6, 1];
  const rotl = (x, n) => ((x << BigInt(n)) | (x >> BigInt(64 - n))) & M;
  function f1600(s) {
    const c = new Array(5);
    for (let r = 0; r < 24; r++) {
      for (let x = 0; x < 5; x++) c[x] = s[x] ^ s[x + 5] ^ s[x + 10] ^ s[x + 15] ^ s[x + 20];
      for (let x = 0; x < 5; x++) { const d = c[(x + 4) % 5] ^ rotl(c[(x + 1) % 5], 1); for (let y = 0; y < 25; y += 5) s[y + x] ^= d; }
      let t = s[1];
      for (let i = 0; i < 24; i++) { const j = PIL[i], b = s[j]; s[j] = rotl(t, ROT[i]); t = b; }
      for (let y = 0; y < 25; y += 5) { const a = s.slice(y, y + 5); for (let x = 0; x < 5; x++) s[y + x] = a[x] ^ (~a[(x + 1) % 5] & M & a[(x + 2) % 5]); }
      s[0] ^= RC[r];
    }
  }
  function keccak256(bytes) {
    const rate = 136, s = new Array(25).fill(0n);
    const padded = new Uint8Array(Math.ceil((bytes.length + 1) / rate) * rate);
    padded.set(bytes); padded[bytes.length] ^= 0x01; padded[padded.length - 1] ^= 0x80;
    for (let off = 0; off < padded.length; off += rate) {
      for (let i = 0; i < rate / 8; i++) { let v = 0n; for (let b = 7; b >= 0; b--) v = (v << 8n) | BigInt(padded[off + i * 8 + b]); s[i] ^= v; }
      f1600(s);
    }
    const out = new Uint8Array(32);
    for (let i = 0; i < 4; i++) for (let b = 0; b < 8; b++) out[i * 8 + b] = Number((s[i] >> BigInt(8 * b)) & 0xffn);
    return out;
  }
  const hex = u8 => [...u8].map(b => b.toString(16).padStart(2, '0')).join('');
  const unhex = h => { h = h.replace(/^0x/, ''); const o = new Uint8Array(h.length / 2); for (let i = 0; i < o.length; i++) o[i] = parseInt(h.substr(i * 2, 2), 16); return o; };
  let lib;
  const base = (typeof document !== 'undefined' && document.currentScript) ? document.currentScript.src : null;
  const load = () => lib || (lib = import(base ? new URL('vendor/noble-secp256k1.js', base).href : './vendor/noble-secp256k1.js'));
  /* EIP-55：地址的大小写校验形 */
  function checksum(addr) {
    const a = addr.toLowerCase().replace(/^0x/, ''), h = hex(keccak256(new TextEncoder().encode(a)));
    return '0x' + [...a].map((ch, i) => parseInt(h[i], 16) >= 8 ? ch.toUpperCase() : ch).join('');
  }
  async function fromPriv(priv) {
    if (!/^0x[0-9a-fA-F]{64}$/.test(priv)) throw new Error('bad key');
    const s = await load();
    const pub = s.getPublicKey(unhex(priv), false); /* 65 字节：04 ‖ X ‖ Y；全零或不小于曲线阶的私钥在这里抛错 */
    return { priv: priv.toLowerCase(), address: '0x' + hex(keccak256(pub.slice(1)).slice(12)) };
  }
  async function generate() {
    for (;;) { const b = new Uint8Array(32); crypto.getRandomValues(b); try { return await fromPriv('0x' + hex(b)); } catch (e) { } }
  }
  /* EIP-191 personal_sign：keccak256("\x19Ethereum Signed Message:\n" + 字节数 + 消息)，交回 r ‖ s ‖ v(27/28) */
  async function signPersonal(priv, message) {
    const s = await load(), m = new TextEncoder().encode(message);
    const pre = new TextEncoder().encode('\x19Ethereum Signed Message:\n' + m.length);
    const buf = new Uint8Array(pre.length + m.length); buf.set(pre); buf.set(m, pre.length);
    const sig = await s.signAsync(keccak256(buf), unhex(priv), { lowS: true });
    return '0x' + sig.r.toString(16).padStart(64, '0') + sig.s.toString(16).padStart(64, '0') + (27 + sig.recovery).toString(16);
  }
  /* 从 personal_sign 的签名恢复出签名地址(小写)。签名不成形、s 偏高或恢复不出公钥时抛错 */
  async function recoverPersonal(message, sig) {
    if (!/^0x[0-9a-fA-F]{130}$/.test(sig)) throw new Error('bad signature');
    const v = parseInt(sig.slice(130), 16), rec = v >= 27 ? v - 27 : v;
    if (rec !== 0 && rec !== 1) throw new Error('bad signature');
    const s = await load(), m = new TextEncoder().encode(message);
    const pre = new TextEncoder().encode('\x19Ethereum Signed Message:\n' + m.length);
    const buf = new Uint8Array(pre.length + m.length); buf.set(pre); buf.set(m, pre.length);
    const S = new s.Signature(BigInt('0x' + sig.slice(2, 66)), BigInt('0x' + sig.slice(66, 130)), rec);
    if (S.hasHighS()) throw new Error('bad signature');
    const pub = S.recoverPublicKey(keccak256(buf)).toBytes(false);
    return '0x' + hex(keccak256(pub.slice(1)).slice(12));
  }
  /* ---------- 助记词：BIP-39，12 个英文词 = 128 位熵 + 4 位校验 ---------- */
  const subtle = () => (root.crypto || globalThis.crypto).subtle;
  const utf8 = t => new TextEncoder().encode(t);
  let words;
  const loadWords = () => words || (words = fetch(new URL('vendor/bip39-english.txt', base).href).then(r => { if (!r.ok) throw new Error('word list'); return r.text(); }).then(t => t.trim().split('\n')));
  async function entropyToWords(entropy) {
    if (entropy.length !== 16) throw new Error('bad entropy');
    const list = await loadWords(), sum = new Uint8Array(await subtle().digest('SHA-256', entropy));
    let bits = 0n; for (const b of entropy) bits = (bits << 8n) | BigInt(b);
    bits = (bits << 4n) | BigInt(sum[0] >> 4);
    const out = []; for (let i = 11; i >= 0; i--) out.push(list[Number((bits >> BigInt(i * 11)) & 0x7ffn)]);
    return out;
  }
  /* 词之间的空白不拘，大小写不拘；词不在表里、不是 12 个或校验不对，抛错 */
  async function wordsToEntropy(text) {
    const list = await loadWords(), ws = String(text).trim().toLowerCase().split(/\s+/);
    if (ws.length !== 12) throw new Error('bad words');
    let bits = 0n; for (const w of ws) { const i = list.indexOf(w); if (i < 0) throw new Error('bad words'); bits = (bits << 11n) | BigInt(i); }
    const entropy = new Uint8Array(16); let e = bits >> 4n; for (let i = 15; i >= 0; i--) { entropy[i] = Number(e & 0xffn); e >>= 8n; }
    const sum = new Uint8Array(await subtle().digest('SHA-256', entropy));
    if (BigInt(sum[0] >> 4) !== (bits & 0xfn)) throw new Error('bad words');
    return entropy;
  }
  async function newEntropy() { const e = new Uint8Array(16); (root.crypto || globalThis.crypto).getRandomValues(e); return e; }
  /* ---------- 由助记词推出钥：BIP-39 的种子，再走 BIP-32 到 m/44'/60'/0'/0/0，别的钱包导入同一组词得到同一个地址 ---------- */
  const N = 0xfffffffffffffffffffffffffffffffebaaedce6af48a03bbfd25e8cd0364141n;
  const big = u8 => BigInt('0x' + hex(u8)), u256 = n => unhex(n.toString(16).padStart(64, '0'));
  async function hmac512(key, data) { const k = await subtle().importKey('raw', key, { name: 'HMAC', hash: 'SHA-512' }, false, ['sign']); return new Uint8Array(await subtle().sign('HMAC', k, data)); }
  async function keyFromWords(text) {
    const entropy = await wordsToEntropy(text), phrase = (await entropyToWords(entropy)).join(' ');
    const pk = await subtle().importKey('raw', utf8(phrase.normalize('NFKD')), 'PBKDF2', false, ['deriveBits']);
    const seed = new Uint8Array(await subtle().deriveBits({ name: 'PBKDF2', hash: 'SHA-512', salt: utf8('mnemonic'), iterations: 2048 }, pk, 512));
    const s = await load();
    let I = await hmac512(utf8('Bitcoin seed'), seed), k = big(I.slice(0, 32)), c = I.slice(32);
    for (const [i, hard] of [[44, true], [60, true], [0, true], [0, false], [0, false]]) {
      const data = new Uint8Array(37), idx = (hard ? 0x80000000 : 0) + i;
      if (hard) data.set(u256(k), 1); else data.set(s.getPublicKey(u256(k), true), 0);
      data[33] = idx >>> 24; data[34] = (idx >>> 16) & 255; data[35] = (idx >>> 8) & 255; data[36] = idx & 255;
      I = await hmac512(c, data);
      k = (big(I.slice(0, 32)) + k) % N; c = I.slice(32);
    }
    return Object.assign(await fromPriv('0x' + hex(u256(k))), { entropy });
  }
  /* ---------- 口令：由用户名与口令推出两把钥。「问钥」交给服务器（它只存哈希），凭它取回密文；「封钥」不出浏览器，用来加密助记词熵 ---------- */
  const PASS_ROUNDS = 600000;
  async function passKeys(username, password) {
    const pk = await subtle().importKey('raw', utf8(String(password).normalize('NFKC')), 'PBKDF2', false, ['deriveBits']);
    const out = new Uint8Array(await subtle().deriveBits({ name: 'PBKDF2', hash: 'SHA-256', salt: utf8('akhuzan.market.vault/1\n' + String(username).trim().toLowerCase()), iterations: PASS_ROUNDS }, pk, 512));
    return { auth: hex(out.slice(0, 32)), seal: out.slice(32) };
  }
  /* AES-256-GCM，随机 12 字节 nonce，用户名作附加数据：这份密文换到别的用户名下解不开 */
  async function sealEntropy(sealKey, username, entropy) {
    const nonce = new Uint8Array(12); (root.crypto || globalThis.crypto).getRandomValues(nonce);
    const k = await subtle().importKey('raw', sealKey, 'AES-GCM', false, ['encrypt']);
    const ct = new Uint8Array(await subtle().encrypt({ name: 'AES-GCM', iv: nonce, additionalData: utf8(String(username).trim().toLowerCase()) }, k, entropy));
    return { boxNonce: hex(nonce), sealed: hex(ct) };
  }
  async function openEntropy(sealKey, username, boxNonce, sealed) {
    const k = await subtle().importKey('raw', sealKey, 'AES-GCM', false, ['decrypt']);
    return new Uint8Array(await subtle().decrypt({ name: 'AES-GCM', iv: unhex(boxNonce), additionalData: utf8(String(username).trim().toLowerCase()) }, k, unhex(sealed)));
  }
  root.AMKeys = { generate, fromPriv, signPersonal, recoverPersonal, checksum, keccak256, hex, unhex, newEntropy, entropyToWords, wordsToEntropy, keyFromWords, wordList: loadWords, passKeys, sealEntropy, openEntropy, PASS_ROUNDS,
    _use: m => { lib = Promise.resolve(m); }, _words: l => { words = Promise.resolve(l); } };
})(typeof window !== 'undefined' ? window : globalThis);
