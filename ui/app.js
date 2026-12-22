const { invoke } = window.__TAURI__.core;
const $ = q => document.querySelector(q), $$ = q => [...document.querySelectorAll(q)];
const el = k => $(`[data-k="${k}"]`);
let st, last = '', filter = '';

function go(p) {
  $$('.page').forEach(e => e.classList.toggle('on', e.id === p));
  $$('nav button').forEach(e => e.classList.toggle('on', e.dataset.p === p));
}
function addRow(name = '', host = '', port = 9100) {
  const d = document.createElement('div');
  d.className = 'lan';
  d.innerHTML = '<button data-r="up" title="Naikkan urutan">↑</button><button data-r="down" title="Turunkan urutan">↓</button><input placeholder="nama" aria-label="Nama printer"><input placeholder="192.168.1.100" aria-label="IP printer"><input type="number" aria-label="Port"><button class="out" data-r="test">Test</button><button class="del" data-r="del" title="Hapus">✕</button>';
  [name, host, port].forEach((v, i) => d.querySelectorAll('input')[i].value = v);
  $('#lan').append(d);
}
const rows = () => $$('.lan').map(d => [...d.querySelectorAll('input')].map(i => i.value.replace(/[|,:\s]/g, ''))).filter(r => r[1]);
const lanString = () => rows().map(([n, h, p]) => `${n}|${h}:${p || 9100}`).join(',');
function fillLan(s) {
  if (s === lanString()) return;
  $('#lan').replaceChildren();
  s.split(',').filter(Boolean).forEach(x => { const [n, a] = x.split('|'); addRow(n, ...a.split(':')); });
}
let queue = Promise.resolve();
function save() {
  queue = queue.then(() => invoke('save', { cfg: collect() })).then(() => refresh(true));
  return queue;
}
function setValue(e, v) {
  if (e === document.activeElement) return;
  if (e.type === 'checkbox') { e.checked = v; return; }
  if (e.tagName === 'SELECT' && ![...e.options].some(o => o.value === String(v))) e.add(new Option(v || '(printer default)', v));
  e.value = v;
}
function fill(c) {
  const v = { ...c, kind: c.receiptType === 'DOTPOS' ? 'dot' : 't' + c.paperSize, allowedOrigins: c.allowedOrigins.split(',').join('\n') };
  $$('[data-k]').forEach(e => setValue(e, v[e.dataset.k]));
  fillLan(c.lanPrinters);
  $(`[name=conn][value=${c.connType}]`).checked = true;
  enable();
}
function collect() {
  const c = {};
  $$('[data-k]').forEach(e => c[e.dataset.k] = e.type === 'checkbox' ? e.checked : e.value);
  c.receiptType = c.kind === 'dot' ? 'DOTPOS' : 'THERMAL';
  c.paperSize = c.kind === 't58' ? 58 : 80;
  c.connType = $('[name=conn]:checked').value;
  c.lanPrinters = lanString();
  c.allowedOrigins = c.allowedOrigins.split(/[\n,]+/).map(x => x.trim()).filter(x => x === '*' || /^https?:\/\//i.test(x)).join(',');
  return c;
}
function enable() {
  const lan = $('[name=conn]:checked').value === 'LAN';
  el('usbPrinter').disabled = lan;
  el('dotCols').disabled = el('kind').value !== 'dot';
}
function drawLog(list, items) {
  list.replaceChildren(...items.map(x => {
    const li = document.createElement('li');
    li.className = x.status;
    li.textContent = `${x.time}  ${x.msg}`;
    return li;
  }));
}
async function refresh(force) {
  st = await invoke('state');
  const c = st.cfg, now = JSON.stringify(c);
  if (force || now !== last) { last = now; fill(c); }
  $('#ver').textContent = 'v' + st.version;
  $('#status').classList.toggle('off', !st.running);
  $('#status b').textContent = st.running ? 'Layanan Aktif' : 'Layanan Mati';
  $('#status small').textContent = st.running ? 'Siap menerima perintah cetak' : 'Periksa port di Server & Layanan';
  $('#grid').textContent = `Perkiraan tersimpan: ${st.cols} kolom × ${st.lines || 'bebas'} baris`;
  const info = [['Printer', c.connType === 'LAN' ? `${c.lanHost}:${c.lanPort}` : c.usbPrinter], ['Koneksi', c.connType], ['Printer LAN', c.lanPrinters ? c.lanPrinters.split(',').length + ' terdaftar' : 'Belum ada'],
    ['Ukuran', (c.receiptType === 'DOTPOS' ? 'Dot Matrix ' : 'Thermal ') + c.paperSize + ' mm'],
    ['Laci Kasir', `${c.openDrawerOnPrint ? 'Aktif' : 'Manual'} (Pin ${c.drawerPin}, ${c.pulseOn}/${c.pulseOff} ms)`]];
  $('#info').replaceChildren(...info.flatMap(([k, v]) => ['dt', 'dd'].map((t, i) => Object.assign(document.createElement(t), { textContent: i ? ': ' + v : k }))));
  drawLog($('#recent'), st.log.filter(x => !filter || x.status === filter).slice(-50).reverse());
  drawLog($('#full'), [...st.log].reverse());
  $$('#filters button').forEach(b => b.classList.toggle('on', b.dataset.f === filter));
}
document.addEventListener('click', async e => {
  const b = e.target.closest('button');
  if (!b) return;
  const { p, f, a, r } = b.dataset;
  if (p) return go(p);
  if (f !== undefined) { filter = f; return refresh(); }
  if (r) {
    const d = b.closest('.lan');
    if (r === 'test') {
      if (!d.querySelectorAll('input')[1].value.trim()) return;
      const i = $$('.lan').filter(x => x.querySelectorAll('input')[1].value.trim()).indexOf(d);
      await save();
      await invoke('action', { what: 'lan:' + i });
      return refresh();
    }
    if (r === 'del') d.remove();
    if (r === 'up' && d.previousElementSibling) d.previousElementSibling.before(d);
    if (r === 'down' && d.nextElementSibling) d.nextElementSibling.after(d);
    return save();
  }
  if (a === 'add') return addRow();
  if (a === 'reject') {
    if (st.rejected) el('allowedOrigins').value = (el('allowedOrigins').value + '\n' + st.rejected).trim();
    return save();
  }
  if (['print', 'invoice', 'drawer'].includes(a)) await save();
  await invoke('action', { what: a });
  refresh();
});
document.addEventListener('change', () => { enable(); save(); });
(async () => {
  go('struk');
  const names = await invoke('printers');
  $$('.pl').forEach(s => ['', ...names].forEach(n => s.add(new Option(n || '(printer default)', n))));
  await refresh(true);
  setInterval(refresh, 1500);
})();

// Animasi logo: frame sprite diganti memakai timer, jeda dan jumlah lompatan berubah-ubah.
const FRAMES = [1, 2, 3, 4, 5, 6].map(i => Object.assign(new Image(), { src: `frog/${i}.webp` }));
const JUMP_MS = [160, 130, 130, 240, 130, 420];
let frame = 0, hops = 1;
function animate() {
  $('#logo').src = FRAMES[frame].src;
  let wait = JUMP_MS[frame];
  if (frame === 0 && hops === 0) { // istirahat jongkok sebelum lompat lagi
    wait = 1200 + Math.random() * 2500;
    hops = Math.random() < 0.3 ? 2 : 1;
  } else {
    frame = (frame + 1) % FRAMES.length;
    if (frame === 0) hops--;
  }
  setTimeout(animate, wait);
}
animate();
