/* 界面毛边检查：在页面里跑，交回一张单子。文字被框切掉、同一行里高低不齐、元素彼此压住、文字跑出所在的那块、伸出屏幕。 */
(() => {
  const out = [], vis = e => { const r = e.getBoundingClientRect(), c = getComputedStyle(e); return r.width > 1 && r.height > 1 && c.visibility !== 'hidden' && c.opacity !== '0' && e.checkVisibility() && !e.closest('[hidden],.sk,.skl,.sheet .x'); };
  const name = e => (e.id ? '#' + e.id : e.tagName.toLowerCase() + (typeof e.className === 'string' && e.className ? '.' + e.className.trim().split(/\s+/).join('.') : '')) + ' 「' + (e.value || e.textContent || '').trim().replace(/\s+/g, ' ').slice(0, 24) + '」';
  const root = [...document.querySelectorAll('.sheet')].at(-1) || document.body, all = [...root.querySelectorAll('*')].filter(vis);
  /* 0 系统自己的选项框：全站一律换成 base.js 里那份单子 */
  for (const e of all) if (e.matches('select,input[list],input[type=date],input[type=time],input[type=month]')) out.push('系统选项框 ' + name(e));
  /* 1 文字比框高或比框宽，又不是有意省略、可滚动的 */
  for (const e of all) {
    const c = getComputedStyle(e);
    if (e.matches('select,input:not([type=checkbox]):not([type=radio]):not([type=file])')) { const lh = parseFloat(c.fontSize) * 1.25, room = e.clientHeight - parseFloat(c.paddingTop) - parseFloat(c.paddingBottom); if (room + 0.5 < lh) out.push(`切字 ${name(e)} 内高 ${room.toFixed(0)} 字高 ${lh.toFixed(0)}`); if (e.tagName === 'SELECT' && e.selectedOptions[0]) { const m = document.createElement('canvas').getContext('2d'); m.font = `${c.fontWeight} ${c.fontSize} ${c.fontFamily}`; const w = m.measureText(e.selectedOptions[0].textContent).width; if (w > e.clientWidth - parseFloat(c.paddingLeft) - parseFloat(c.paddingRight) + 2) out.push(`切字 ${name(e)} 宽不够`); } }
    else if (e.children.length === 0 && e.textContent.trim() && /hidden|clip/.test(c.overflow + c.overflowX + c.overflowY) && c.textOverflow !== 'ellipsis' && (!c.webkitLineClamp || c.webkitLineClamp === 'none') && (e.scrollHeight > e.clientHeight + 2 || e.scrollWidth > e.clientWidth + 2)) out.push(`切字 ${name(e)}`);
  }
  /* 2 同一行的输入框、选择框、按钮：高不一样，或顶边差几个像素 */
  const ctl = all.filter(e => e.matches('.inp,.sel,.btn,.gvals,.gplaces,.pk,.gsel,.gchip,button.addr,.chip,.netck') && !e.matches('textarea') && !e.parentElement.closest('.gvals,.gplaces'));
  const rows = new Map(); ctl.forEach(e => { let p = e.parentElement; while (p && !/flex|grid/.test(getComputedStyle(p).display)) p = p.parentElement; if (p) { if (!rows.has(p)) rows.set(p, []); rows.get(p).push(e); } });
  const outer = new Map(); ctl.forEach(e => { let p = e.parentElement, k = 0; while (p && k < 6) { if (/grid|flex/.test(getComputedStyle(p).display) && p.matches('.grid2,.grid3,.gopt,.gtier,.grow,.tierrow,.phaserow,.lrow,.actions,.gacts,.acts,.gline,.gfoot')) { if (!outer.has(p)) outer.set(p, []); outer.get(p).push(e); break; } p = p.parentElement; k++; } });
  for (const [p, l] of [...rows, ...outer]) for (let i = 0; i < l.length; i++) for (let j = i + 1; j < l.length; j++) {
    const a = l[i].getBoundingClientRect(), b = l[j].getBoundingClientRect(); if (a.bottom <= b.top + 2 || b.bottom <= a.top + 2) continue;
    if ((a.left <= b.left && a.right >= b.right) || (b.left <= a.left && b.right >= a.right)) continue; /* 放在输入框里面的键 */
    if (Math.abs(a.top - b.top) > 1.5 && Math.abs((a.top + a.bottom) - (b.top + b.bottom)) > 3) out.push(`不齐 ${name(l[i])} 与 ${name(l[j])} 顶边差 ${(b.top - a.top).toFixed(1)}`);
    else if (Math.abs(a.height - b.height) > 1.5 && !l[i].matches('.gvals,.gplaces') && !l[j].matches('.gvals,.gplaces')) out.push(`不齐 ${name(l[i])} 高 ${a.height.toFixed(0)} 与 ${name(l[j])} 高 ${b.height.toFixed(0)}`);
  }
  /* 5 有边框或底色的小块：文字贴着边，左右留白差得多 */
  for (const e of all) {
    if (!e.matches('button,.tag,.addr,.gchip,.chip,.btn,.pk,.lim,.plattag') || e.matches('.ptile,.ag,.sel') || e.querySelector('input,svg,img')) continue; const c = getComputedStyle(e);
    if (c.backgroundColor === 'rgba(0, 0, 0, 0)' && c.borderTopWidth === '0px') continue; const t = document.createRange(); t.selectNodeContents(e); const a = t.getBoundingClientRect(), b = e.getBoundingClientRect(), l = a.left - b.left, r = b.right - a.right;
    if (a.width > 4 && (Math.min(l, r) < 4 || Math.abs(l - r) > 7) && b.width - a.width < 60) out.push(`贴边 ${name(e)} 左 ${l.toFixed(0)} 右 ${r.toFixed(0)}`);
  }
  /* 3 带文字的叶子元素彼此压住（同一层的） */
  const leaf = all.filter(e => (e.matches('input,select,textarea,button,a,img') || (e.children.length === 0 && e.textContent.trim())) && !e.closest('.top,.tabbar,.buybar,.oside,.aside,.toast,.pickpop,.apmenu,.gallery,.thumb,.optpop,.gpic,.card,.agcard') && !e.matches('input[type=checkbox],input[type=radio],input[type=file],em,option') && getComputedStyle(e).position !== 'absolute');
  /* 被滚动容器裁掉的部分看不见，不算压住 */
  const seen = e => { let r = e.getBoundingClientRect(), b = { left: r.left, right: r.right, top: r.top, bottom: r.bottom }; for (let p = e.parentElement; p && p !== document.body; p = p.parentElement) { if (/auto|scroll|hidden|clip/.test(getComputedStyle(p).overflowY)) { const q = p.getBoundingClientRect(); b = { left: Math.max(b.left, q.left), right: Math.min(b.right, q.right), top: Math.max(b.top, q.top), bottom: Math.min(b.bottom, q.bottom) }; } } return b; };
  /* 一方所在的整块面板不透明地盖在另一方上面：另一方看不见，也不算 */
  const hid = (x, y) => { for (let p = x; p && !p.contains(y); p = p.parentElement) { const c = getComputedStyle(p); if (/fixed|absolute|sticky/.test(c.position) && !/^rgba\(.*, 0\)$/.test(c.backgroundColor)) return true; } return false; };
  const box = leaf.map(seen);
  for (let i = 0; i < leaf.length; i++) { const a = box[i]; for (let j = i + 1; j < leaf.length && j < i + 60; j++) { if (leaf[i].contains(leaf[j]) || leaf[j].contains(leaf[i])) continue; /* 同一句里先后两段字，后一段折行时外框会包住前一段，不算压住 */ if (leaf[i].parentElement === leaf[j].parentElement && getComputedStyle(leaf[j]).display === 'inline') continue; const s1 = leaf[i].closest('.sbody'), s2 = leaf[j].closest('.sbody'); if (s1 !== s2) continue; const b = box[j], w = Math.min(a.right, b.right) - Math.max(a.left, b.left), h = Math.min(a.bottom, b.bottom) - Math.max(a.top, b.top); if (w > 3 && h > 4 && !hid(leaf[i], leaf[j]) && !hid(leaf[j], leaf[i])) out.push(`重叠 ${name(leaf[i])} 与 ${name(leaf[j])} ${w.toFixed(0)}×${h.toFixed(0)}`); } }
  /* 6 一个词比自己那一格宽，压到旁边一格上 */
  for (const e of all) { if (e.children.length || !e.textContent.trim() || !e.nextElementSibling || e.closest('svg')) continue; const g = document.createRange(); g.selectNodeContents(e); const a = g.getBoundingClientRect(), b = e.getBoundingClientRect(), n = e.nextElementSibling.getBoundingClientRect(); if (a.width > b.width + 2 && getComputedStyle(e).overflowX === 'visible' && a.top < n.bottom && a.bottom > n.top && a.right > n.left + 1 && a.left < n.right - 1) out.push(`溢字 ${name(e)} 宽 ${a.width.toFixed(0)} 格宽 ${b.width.toFixed(0)}`); }
  /* 被旁边一格挤到没有宽度的字：上面的可见判断会跳过它 */
  for (const e of root.querySelectorAll('*')) { if (e.children.length || !e.textContent.trim() || e.closest('svg,[hidden],.sk,.skl') || !e.checkVisibility({ visibilityProperty: true })) continue; const b = e.getBoundingClientRect(), c = getComputedStyle(e); if (b.width > 1 || b.height < 8 || c.position === 'absolute' || c.position === 'fixed' || c.overflow !== 'visible' || !/grid|flex/.test(getComputedStyle(e.parentElement).display)) continue; const g = document.createRange(); g.selectNodeContents(e); const w = g.getBoundingClientRect().width; if (w > 4) out.push(`压没 ${name(e)} 宽 ${w.toFixed(0)} 格宽 ${b.width.toFixed(0)}`); }
  /* 7 文字跑出自己所在的那块底或边框，或贴到屏边。逐行量字本身，不看元素的框：不折行的一句会从两头伸出去，元素的框却还在里面 */
  const frame = p => { const c = getComputedStyle(p); return !/^rgba\(.*, 0\)$|^transparent$/.test(c.backgroundColor) || (parseFloat(c.borderLeftWidth) > 0 && parseFloat(c.borderRightWidth) > 0 && c.borderLeftStyle !== 'none') || c.boxShadow !== 'none'; };
  for (const e of all) {
    if (e.closest('svg,option,select,.toast,.apmenu') || ![...e.childNodes].some(n => n.nodeType === 3 && n.data.trim())) continue;
    for (const n of e.childNodes) { if (n.nodeType !== 3 || !n.data.trim()) continue; const g = document.createRange(); g.selectNodeContents(n); const l = [...g.getClientRects()].filter(r => r.width > 1 && r.height > 1); if (!l.length) continue;
      const a = { left: Math.min(...l.map(r => r.left)), right: Math.max(...l.map(r => r.right)), top: Math.min(...l.map(r => r.top)), bottom: Math.max(...l.map(r => r.bottom)) }; let cut = false;
      for (let p = e; p && p !== document.documentElement; p = p.parentElement) {
        const c = getComputedStyle(p), b = p.getBoundingClientRect(); if (c.display === 'inline' || c.display === 'contents') continue;
        if (/hidden|clip|auto|scroll/.test(c.overflowX)) { cut = true; break; }
        if (p === document.body || !frame(p)) continue; const over = [b.left - a.left, a.right - b.right, b.top + 2 - a.top - 3, a.bottom - b.bottom - 3];
        if (over[0] > .5 || over[1] > .5 || over[2] > 1 || over[3] > 1) { out.push(`穿框 ${name(e)} 伸出 ${name(p).split(' 「')[0]} 左 ${over[0].toFixed(0)} 右 ${over[1].toFixed(0)} 上 ${over[2].toFixed(0)} 下 ${over[3].toFixed(0)}`); break; }
      }
      if (!cut && (a.left < 6 || a.right > innerWidth - 6) && a.right > 0 && a.left < innerWidth) out.push(`贴屏边 ${name(e)} 左 ${a.left.toFixed(0)} 右 ${(innerWidth - a.right).toFixed(0)}`);
    }
  }
  /* 4 伸出屏幕 */
  for (const e of all) { const r = e.getBoundingClientRect(); if (r.right > innerWidth + 1.5 && r.width > 4 && !e.closest('svg,.track,.thumbs,.strip,.subnav,pre,table,.cats,.rail,.chips,.ags') && getComputedStyle(e).position !== 'fixed') { out.push(`出界 ${name(e)} 右边 ${r.right.toFixed(0)}`); break; } }
  return [...new Set(out)].slice(0, 40);
})()
