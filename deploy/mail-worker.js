// The support address's mail, at Cloudflare Email Routing (spec §5.3.1): each letter goes on to
// the operator's own mailbox first, then its words go to the site's support desk.
//
// Settings of the Worker: FORWARD_TO (a verified destination address), SITE (https://…), and the
// secret KEY, the same as `[support] inbound` of the site. Whatever fails here, the copy in the
// operator's mailbox stands.

const TEXT_MAX = 60000, RAW_MAX = 12 * 1024 * 1024, PARTS_MAX = 100;

const bytes = bin => Uint8Array.from(bin, c => c.charCodeAt(0));
const decode = (u8, charset) => { try { return new TextDecoder(charset || 'utf-8').decode(u8); } catch (e) { return new TextDecoder('utf-8').decode(u8); } };
const unbase64 = s => { const t = s.replace(/[^A-Za-z0-9+/]/g, ''); try { return atob(t.slice(0, t.length - (t.length % 4 === 1 ? 1 : 0))); } catch (e) { return ''; } };
const hexed = s => s.replace(/=([0-9A-Fa-f]{2})/g, (_, h) => String.fromCharCode(parseInt(h, 16)));
const unquoted = s => hexed(s.split('\n').map(l => l.trimEnd()).join('\n').replace(/=\n/g, ''));

/* Encoded words of a header (RFC 2047); a header in plain UTF-8 is read as that */
function words(s) {
  const joined = s.replace(/(=\?[^?\s]+\?[bqBQ]\?[^?]*\?=)\s+(?==\?)/g, '$1');
  let out = '', at = 0; const re = /=\?([^?\s*]+)(?:\*[^?]*)?\?([bqBQ])\?([^?]*)\?=/g;
  /* Neighbours of one charset are decoded together: some programs cut a character in two */
  let run = '', charset = null; const flush = () => { if (charset) out += decode(bytes(run), charset); run = ''; charset = null; };
  for (let m; (m = re.exec(joined));) {
    const plain = joined.slice(at, m.index); if (plain) { flush(); out += decode(bytes(plain)); }
    if (charset && charset.toLowerCase() !== m[1].toLowerCase()) flush();
    charset = m[1]; run += /b/i.test(m[2]) ? unbase64(m[3]) : hexed(m[3].replace(/_/g, ' ')); at = re.lastIndex;
  }
  flush(); const rest = joined.slice(at); return out + (rest ? decode(bytes(rest)) : '');
}

/* A part's headers (lower case, in order) and where its body starts */
function split(bin) {
  const m = /\r?\n\r?\n/.exec(bin), none = /^\r?\n/.exec(bin), end = none ? 0 : m ? m.index : bin.length, headers = [];
  for (const l of bin.slice(0, end).replace(/\r?\n[ \t]+/g, ' ').split(/\r?\n/)) { const i = l.indexOf(':'); if (i > 0 && headers.length < 400) headers.push([l.slice(0, i).trim().toLowerCase(), l.slice(i + 1, i + 10000).trim()]); }
  return { headers, body: none ? bin.slice(none[0].length) : m ? bin.slice(m.index + m[0].length) : '' };
}
const get = (h, k) => { const x = h.find(([n]) => n === k); return x ? x[1] : ''; };

/* `value; name=x; name*=utf-8''y` */
function params(s) {
  const out = { value: s.split(';')[0].trim().toLowerCase() }, long = {};
  const re = /;\s*([^\s=;]+)\s*=\s*(?:"((?:[^"\\]|\\.)*)"|([^;]*))/g;
  for (let m; (m = re.exec(s));) {
    const v = m[2] !== undefined ? m[2].replace(/\\(.)/g, '$1') : m[3].trim(), k = /^([^*]+)(?:\*(\d+))?(\*)?$/.exec(m[1].toLowerCase());
    if (!k) continue; if (k[2] === undefined && !k[3]) out[k[1]] = words(v); else (long[k[1]] = long[k[1]] || [])[+(k[2] || 0)] = [v, !!k[3]];
  }
  for (const k of Object.keys(long)) {
    let cs = 'utf-8', bin = '';
    long[k].forEach(([v, enc], i) => { if (enc && i === 0) { const p = v.split("'"); if (p.length >= 3) { cs = p[0] || cs; v = p.slice(2).join("'"); } } bin += enc ? v.replace(/%([0-9A-Fa-f]{2})/g, (_, h) => String.fromCharCode(parseInt(h, 16))) : v; });
    out[k] = decode(bytes(bin), cs);
  }
  return out;
}

const ENT = { amp: '&', lt: '<', gt: '>', quot: '"', apos: "'", nbsp: ' ', hellip: '…', mdash: '—', ndash: '–', lsquo: '‘', rsquo: '’', ldquo: '“', rdquo: '”', copy: '©', middot: '·' };
const point = n => n > 0 && n < 0x110000 && !(n >= 0xd800 && n < 0xe000) ? String.fromCodePoint(n) : '';
/* The words of a page, read once from front to back, however odd the page is */
function plain(html) {
  const low = html.toLowerCase(), out = []; let at = 0;
  const past = (what, from) => { const i = low.indexOf(what, from); return i < 0 ? html.length : i + what.length; };
  while (at < html.length) {
    const lt = html.indexOf('<', at); if (lt < 0) { out.push(html.slice(at).replace(/\s+/g, ' ')); break; }
    out.push(html.slice(at, lt).replace(/\s+/g, ' '));
    if (low.startsWith('<!--', lt)) { at = past('-->', lt + 4); continue; }
    const tag = /^\/?[a-z][a-z0-9]*/.exec(low.slice(lt + 1, lt + 14)), end = past('>', lt); if (!tag) { out.push('<'); at = lt + 1; continue; }
    const name = tag[0].replace('/', ''), closes = tag[0][0] === '/';
    if (!closes && /^(style|script|title)$/.test(name)) { at = past('>', past('</' + name, end) - 1); continue; }
    if (name === 'li' && !closes) out.push('\n· '); else if (/^(br|p|div|tr|table|ul|ol|h[1-6]|blockquote|section|article|hr)$/.test(name)) out.push('\n');
    at = end;
  }
  return out.join('').replace(/&(?:#(\d{1,7})|#x([0-9a-f]{1,6})|([a-z]{1,8}));/gi, (all, d, x, n) => d ? point(+d) : x ? point(parseInt(x, 16)) : ENT[n.toLowerCase()] ?? all)
    .split('\n').map(l => l.trim()).join('\n').replace(/\n{3,}/g, '\n\n').trim();
}

function walk(bin, out, depth) {
  if (depth > 10 || ++out.parts > PARTS_MAX) return;
  const { headers, body } = split(bin), ct = params(get(headers, 'content-type') || 'text/plain'), cd = params(get(headers, 'content-disposition'));
  if (ct.value.startsWith('multipart/') && ct.boundary) {
    const esc = ct.boundary.replace(/[.*+?^${}()|[\]\\]/g, '\\$&'), pieces = ('\n' + body).split(new RegExp(`\\r?\\n--${esc}(?:--)?[ \\t]*(?=\\r?\\n|$)`));
    for (const p of pieces.slice(1)) if (p.trim()) walk(p.replace(/^\r?\n/, ''), out, depth + 1);
    return;
  }
  const name = cd.filename || ct.name || '';
  if (cd.value === 'attachment' || name || !ct.value.startsWith('text/')) { if (name || cd.value === 'attachment') out.files.push(name || ct.value); return; }
  const cte = get(headers, 'content-transfer-encoding').toLowerCase(), raw = cte === 'base64' ? unbase64(body) : cte === 'quoted-printable' ? unquoted(body) : body;
  const text = decode(bytes(raw), ct.charset);
  (ct.value === 'text/html' ? out.html : out.text).push(text);
}

const mailbox = s => { const a = /<([^<>]*)>\s*$/.exec(s), t = words(s); const name = a ? t.slice(0, t.lastIndexOf('<')).trim().replace(/^"|"$/g, '').replace(/\\(.)/g, '$1') : ''; return { address: (a ? a[1] : s).trim(), name }; };

/** What the desk shows of a letter, from its bytes. */
export function letter(u8) {
  let bin = ''; for (let i = 0; i < u8.length; i += 32768) bin += String.fromCharCode(...u8.subarray(i, i + 32768));
  const { headers } = split(bin), out = { text: [], html: [], files: [], parts: 0 }; walk(bin, out, 0);
  const from = mailbox(get(headers, 'from')), ids = s => (s.match(/<[^<>\s]+>/g) || []), auto = get(headers, 'auto-submitted').toLowerCase();
  /* The provider's own verdict stands on top of whatever the letter brought along */
  const auth = get(headers, 'authentication-results') || get(headers, 'arc-authentication-results'), verdict = /\bdmarc=(\w+)/i.exec(auth);
  const text = (out.text.join('\n\n').trim() || plain(out.html.join('\n')));
  return {
    from: from.address, name: from.name, subject: words(get(headers, 'subject')), text: text.slice(0, TEXT_MAX), id: ids(get(headers, 'message-id'))[0] || '',
    refs: [...new Set([...ids(get(headers, 'references')), ...ids(get(headers, 'in-reply-to'))])].slice(-12), files: out.files.slice(0, 20),
    verified: verdict ? verdict[1].toLowerCase() === 'pass' : null,
    auto: (!!auto && auto !== 'no') || /^(bulk|junk|list|auto_reply)$/i.test(get(headers, 'precedence')) || !!get(headers, 'list-id') || /^(mailer-daemon|postmaster)@/i.test(from.address) || !!get(headers, 'x-autoreply'),
  };
}

export default {
  async email(message, env) {
    /* A letter can be read once only: take its bytes before it goes on */
    const raw = message.rawSize <= RAW_MAX ? new Uint8Array(await new Response(message.raw).arrayBuffer()) : null;
    await message.forward(env.FORWARD_TO);
    if (!raw) return console.log('too large for the desk');
    let body; try { body = JSON.stringify(letter(raw)); } catch (e) { return console.log('not read: ' + e.message); }
    for (let i = 0; i < 3; i++) {
      try { const r = await fetch(env.SITE + '/api/mail/in', { method: 'POST', headers: { 'content-type': 'application/json', authorization: 'Bearer ' + env.KEY }, body }); if (r.ok) return; console.log('the site answered ' + r.status); if (r.status < 500 && r.status !== 429) return; }
      catch (e) { console.log('the site was not reached'); }
      await new Promise(r => setTimeout(r, 2000 * (i + 1)));
    }
  },
};
