const { invoke } = window.__TAURI__.core;
const $ = q => document.querySelector(q), $$ = q => [...document.querySelectorAll(q)];
const el = k => $(`[data-k="${k}"]`);
let st, last = '', filter = '';

function go(p) {
  $$('.page').forEach(e => e.classList.toggle('on', e.id === p));
  $$('nav button').forEach(e => e.classList.toggle('on', e.dataset.p === p));
}
function setValue(e, v) {
  if (e.type === 'checkbox') { e.checked = v; return; }
  if (e.tagName === 'SELECT' && ![...e.options].some(o => o.value === String(v))) e.add(new Option(v || '(printer default)', v));
  e.value = v;
}
function fill(c) {
  const v = { ...c, kind: c.receiptType === 'DOTPOS' ? 'dot' : 't' + c.paperSize, allowedOrigins: c.allowedOrigins.split(',').join('\n') };
  $$('[data-k]').forEach(e => setValue(e, v[e.dataset.k]));
  $(`[name=conn][value=${c.connType}]`).checked = true;
  enable();
}
function collect() {
  const c = {};
  $$('[data-k]').forEach(e => c[e.dataset.k] = e.type === 'checkbox' ? e.checked : e.value);
  c.receiptType = c.kind === 'dot' ? 'DOTPOS' : 'THERMAL';
  c.paperSize = c.kind === 't58' ? 58 : 80;
  c.connType = $('[name=conn]:checked').value;
  c.allowedOrigins = c.allowedOrigins.split(/[\n,]+/).map(x => x.trim()).filter(x => x === '*' || /^https?:\/\//i.test(x)).join(',');
  return c;
}
function enable() {
  const lan = $('[name=conn]:checked').value === 'LAN';
  el('usbPrinter').disabled = lan;
  el('lanHost').disabled = el('lanPort').disabled = !lan;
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
  const info = [['Printer', c.connType === 'LAN' ? `${c.lanHost}:${c.lanPort}` : c.usbPrinter], ['Koneksi', c.connType],
    ['Ukuran Struk', (c.receiptType === 'DOTPOS' ? 'Dot Matrix ' : 'Thermal ') + c.paperSize + ' mm'],
    ['Laci Kasir', `${c.openDrawerOnPrint ? 'Aktif' : 'Manual'} (Pin ${c.drawerPin}, ${c.pulseOn}/${c.pulseOff} ms)`]];
  $('#info').replaceChildren(...info.flatMap(([k, v]) => ['dt', 'dd'].map((t, i) => Object.assign(document.createElement(t), { textContent: i ? ': ' + v : k }))));
  drawLog($('#recent'), st.log.filter(x => !filter || x.status === filter).slice(-50).reverse());
  drawLog($('#full'), [...st.log].reverse());
  $$('#filters button').forEach(b => b.classList.toggle('on', b.dataset.f === filter));
}
document.addEventListener('click', async e => {
  const b = e.target.closest('button');
  if (!b) return;
  const { p, f, a } = b.dataset;
  if (p) return go(p);
  if (f !== undefined) { filter = f; return refresh(); }
  if (a === 'reject') {
    if (st.rejected) el('allowedOrigins').value = (el('allowedOrigins').value + '\n' + st.rejected).trim();
    return;
  }
  if (['save', 'print', 'invoice', 'drawer'].includes(a)) await invoke('save', { cfg: collect() });
  if (a !== 'save') await invoke('action', { what: a });
  refresh(true);
});
document.addEventListener('change', enable);
(async () => {
  go('struk');
  const names = await invoke('printers');
  $$('.pl').forEach(s => ['', ...names].forEach(n => s.add(new Option(n || '(printer default)', n))));
  await refresh(true);
  setInterval(refresh, 1500);
})();
