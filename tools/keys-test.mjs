/* 账号钥、助记词与口令两把钥的测试。运行：node tools/keys-test.mjs */
import assert from 'node:assert';
import { createRequire } from 'node:module';
import * as secp from '../web/vendor/noble-secp256k1.js';
const require = createRequire(import.meta.url);
require('../web/keys.js');
const K = globalThis.AMKeys; K._use(secp);
const enc = s => new TextEncoder().encode(s);
assert.strictEqual(K.hex(K.keccak256(enc(''))), 'c5d2460186f7233c927e7db2dcc703c0e500b653ca82273b7bfad8045d85a470');
assert.strictEqual(K.hex(K.keccak256(enc('abc'))), '4e03657aea45a94fc7d47ba826c8d667c0d1e6e33a64a036ec44f58fa12d6c45');
assert.strictEqual(K.hex(K.keccak256(new Uint8Array(200).fill(0xa3))), '3a57666b048777f2c953dc4456f45a2588e1cb6f2da760122d530ac2ce607d4a');
assert.strictEqual(K.hex(K.keccak256(enc('Posted(address,bytes32,bytes32,bytes)'))), 'ca08031897382908b25024f5c37159ed851efd7da524f9c97c2c18aded6a0c50');
const k1 = await K.fromPriv('0x' + '0'.repeat(63) + '1');
assert.strictEqual(k1.address, '0x7e5f4552091a69125d5dfcb7b8c2659029395bdf');
assert.strictEqual(K.checksum(k1.address), '0x7E5F4552091A69125d5DfCb7b8C2659029395Bdf');
await assert.rejects(K.fromPriv('0x' + '0'.repeat(64)));
await assert.rejects(K.fromPriv('0x1234'));
const g = await K.generate();
const msg = 'example.org wants you to sign in with your Ethereum account:\n' + K.checksum(g.address) + '\n\n登录\n';
const sig = await K.signPersonal(g.priv, msg);
assert.match(sig, /^0x[0-9a-f]{130}$/);
/* 用同一库从签名恢复出地址，须与签名者相同 */
const m = enc(msg), pre = enc('\x19Ethereum Signed Message:\n' + m.length), buf = new Uint8Array(pre.length + m.length); buf.set(pre); buf.set(m, pre.length);
const S = new secp.Signature(BigInt('0x' + sig.slice(2, 66)), BigInt('0x' + sig.slice(66, 130)), parseInt(sig.slice(130), 16) - 27);
const pub = S.recoverPublicKey(K.keccak256(buf)).toRawBytes(false);
assert.strictEqual('0x' + K.hex(K.keccak256(pub.slice(1)).slice(12)), g.address);
assert.strictEqual(await K.recoverPersonal(msg, sig), g.address);
await assert.rejects(K.recoverPersonal(msg, '0x1234'));
/* 会话记录：同一份夹具，服务器的测试(src/transcript.rs)也读它。原样核得过；改一个字、少一条、调次序、换签名者、多一个字段都核不过 */
{
  const V = require('../web/verify.js');
  const fx = () => JSON.parse(readFileSync(new URL('../tests/fixtures/transcript.json', import.meta.url), 'utf8'));
  const t = fx();
  assert.strictEqual(await V.transcriptDigest(t), t.digest);
  assert.deepStrictEqual(await V.transcript(t, K), { ok: true, signer: t.signer });
  const after = async f => { const x = fx(); f(x); return (await V.transcript(x, K)).why; };
  assert.strictEqual(await after(x => { x.timeline[2].text = '不包邮。'; }), 'digest');
  assert.strictEqual(await after(x => { x.timeline.splice(0, 1); }), 'digest');
  assert.strictEqual(await after(x => { x.timeline.reverse(); }), 'digest');
  assert.strictEqual(await after(x => { x.exportedAt = '2026-12-22T18:00:00Z'; }), 'digest');
  assert.strictEqual(await after(x => { x.signer = '0x' + '77'.repeat(20); }), 'signature');
  assert.strictEqual(await after(x => { x.signature = x.signature.slice(0, -2) + '1c'; }), 'signature');
  assert.strictEqual(await after(x => { x.note = 'added'; }), 'shape');
  assert.strictEqual(await after(x => { x.timeline[0].extra = 1; }), 'shape');
  assert.strictEqual(await after(x => { delete x.timeline[1].link; }), 'shape');
  assert.strictEqual(await after(x => { x.conversation = '7'; }), 'shape');
  assert.strictEqual((await V.transcript({}, K)).why, 'shape');
  assert.strictEqual((await V.transcript(null, K)).why, 'shape');
}
/* 助记词：词表的 SHA-256 是 BIP-39 英文表的公开值；全零的熵是 BIP-39 的第一条测试向量 */
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
const raw = readFileSync(new URL('../web/vendor/bip39-english.txt', import.meta.url));
assert.strictEqual(createHash('sha256').update(raw).digest('hex'), '2f5eed53a4727b4bf8880d8f3f199efc90e58503646d9ff8eff3a2ed3b24dbda');
K._words(raw.toString().trim().split('\n'));
assert.strictEqual((await K.entropyToWords(new Uint8Array(16))).join(' '), 'abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about');
assert.strictEqual((await K.entropyToWords(new Uint8Array(16).fill(0x7f))).join(' '), 'legal winner thank year wave sausage worth useful legal winner thank yellow');
assert.strictEqual(K.hex(await K.wordsToEntropy('  Legal winner  thank year wave sausage worth useful legal winner thank YELLOW ')), '7f'.repeat(16));
await assert.rejects(K.wordsToEntropy('legal winner thank year wave sausage worth useful legal winner thank year'), 'the checksum is checked');
await assert.rejects(K.wordsToEntropy('legal winner thank'));
await assert.rejects(K.wordsToEntropy('legal winner thank year wave sausage worth useful legal winner thank yelow'));
const e = await K.newEntropy();
assert.strictEqual(K.hex(await K.wordsToEntropy((await K.entropyToWords(e)).join(' '))), K.hex(e));
/* 钥的推导：anvil、Hardhat 出厂的那组测试词，第一个账户的地址与私钥是公开的 */
const t0 = await K.keyFromWords('test test test test test test test test test test test junk');
assert.strictEqual(t0.address, '0xf39fd6e51aad88f6f4ce6ab8827279cfffb92266');
assert.strictEqual(t0.priv, '0xac0974bec39a17e36ba4a6b4d238ff944bacb478cbed5efcae784d7bf4f2ff80');
/* 口令的两把钥：同名同口令推出同样的两把，用户名不分大小写；换一个字就都不同 */
const p1 = await K.passKeys('Alice_01', 'correct horse'), p2 = await K.passKeys('alice_01', 'correct horse'), p3 = await K.passKeys('alice_01', 'correct horsf'), p4 = await K.passKeys('alice_02', 'correct horse');
assert.strictEqual(p1.auth, p2.auth); assert.strictEqual(K.hex(p1.seal), K.hex(p2.seal));
assert.notStrictEqual(p1.auth, p3.auth); assert.notStrictEqual(p1.auth, p4.auth); assert.notStrictEqual(p1.auth, K.hex(p1.seal));
assert.match(p1.auth, /^[0-9a-f]{64}$/); assert.strictEqual(p1.seal.length, 32);
/* 封与开：密文 32 字节（16 字节熵加 16 字节校验），换口令、换用户名、改一位都开不了 */
const box = await K.sealEntropy(p1.seal, 'alice_01', t0.entropy);
assert.match(box.boxNonce, /^[0-9a-f]{24}$/); assert.match(box.sealed, /^[0-9a-f]{64}$/);
assert.strictEqual(K.hex(await K.openEntropy(p2.seal, 'Alice_01', box.boxNonce, box.sealed)), K.hex(t0.entropy));
await assert.rejects(K.openEntropy(p3.seal, 'alice_01', box.boxNonce, box.sealed));
await assert.rejects(K.openEntropy(p1.seal, 'alice_02', box.boxNonce, box.sealed));
await assert.rejects(K.openEntropy(p1.seal, 'alice_01', box.boxNonce, box.sealed.replace(/.$/, c => c === '0' ? '1' : '0')));
console.log('keys ok');
