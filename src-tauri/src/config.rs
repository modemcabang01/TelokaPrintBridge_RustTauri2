//! config.ini (format sama dengan versi Lazarus) dan override JSON.
use serde_json::{json, Map, Value};
use std::{fs, path::PathBuf};
pub type Cfg = Map<String, Value>;
// (seksi, kunci ini, kunci json, bawaan)
const F: &str = "Server,HttpPort,httpPort,8085;Server,BindAddress,bindAddress,127.0.0.1;Server,AllowedOrigins,allowedOrigins,;Printer,ReceiptType,receiptType,THERMAL;Printer,ConnType,connType,USB;Printer,UsbPrinter,usbPrinter,POS-58;Printer,LanHost,lanHost,192.168.1.100;Printer,LanPort,lanPort,9100;Printer,LanPrinters,lanPrinters,;Printer,DotCols,dotCols,40;Paper,PaperSize,paperSize,58;Paper,AutoCut,autoCut,false;Drawer,OpenOnPrint,openDrawerOnPrint,true;Drawer,Pin,drawerPin,2;Drawer,PulseOn,pulseOn,25;Drawer,PulseOff,pulseOff,250;Invoice,Type,invType,PAGE;Invoice,Printer,invPrinter,;Invoice,Pitch,pitch,10;Invoice,NLQ,nlq,true;Invoice,LineSpacing,lineSpacing,6;Invoice,PageLines,pageLines,0;Invoice,LeftMargin,leftMargin,0;Invoice,FormFeed,formFeed,true;Invoice,Paper,paper,A4;Invoice,PaperWidthMm,paperWidthMm,210;Invoice,PaperHeightMm,paperHeightMm,297;Invoice,Landscape,landscape,false;Invoice,Font,font,Courier New;Invoice,FontPt,fontSize,10;Invoice,MarginMm,margin,10;App,StartToTray,startToTray,false";
fn fields() -> impl Iterator<Item = [&'static str; 4]> {
    F.split(';').map(|f| { let mut p = f.splitn(4, ','); [(); 4].map(|_| p.next().unwrap()) })
}
pub fn s<'a>(c: &'a Cfg, k: &str) -> &'a str { c.get(k).and_then(Value::as_str).unwrap_or("") }
pub fn n(c: &Cfg, k: &str) -> i64 { c.get(k).and_then(Value::as_i64).unwrap_or(0) }
pub fn b(c: &Cfg, k: &str) -> bool { c.get(k).and_then(Value::as_bool).unwrap_or(false) }
/// Ubah nilai masuk ke tipe yang sama dengan nilai bawaan.
fn coerce(def: &str, v: &Value) -> Option<Value> {
    let t = match v { Value::Null => return None, Value::String(x) => x.trim().to_string(), x => x.to_string() };
    if def == "true" || def == "false" {
        Some(json!(["1", "true", "yes", "on"].contains(&t.to_lowercase().as_str())))
    } else if def.parse::<i64>().is_ok() {
        t.parse::<i64>().ok().map(|x| json!(x))
    } else { Some(json!(t)) }
}
pub fn apply(c: &mut Cfg, o: &Cfg, allow_server: bool) {
    for [sec, _, k, def] in fields() {
        if !allow_server && (sec == "Server" || sec == "App") { continue; }
        if let Some(v) = o.get(k).and_then(|v| coerce(def, v)) { c.insert(k.into(), v); }
    }
    if let Some(x) = o.get("orientation").and_then(Value::as_str) {
        c.insert("landscape".into(), json!(x.eq_ignore_ascii_case("landscape")));
    }
}
pub fn check(c: &Cfg) -> Result<(), String> {
    let up = |k: &str| s(c, k).to_uppercase();
    if !["USB", "LAN"].contains(&up("connType").as_str()) { return Err("connType harus USB atau LAN".into()); }
    if !["THERMAL", "DOTPOS"].contains(&up("receiptType").as_str()) { return Err("receiptType harus thermal atau dotpos".into()); }
    if ![58, 80].contains(&n(c, "paperSize")) { return Err("paperSize harus 58 atau 80".into()); }
    if !["LX310", "LQ310", "PAGE"].contains(&up("invType").replace(['-', ' '], "").as_str()) { return Err("invType harus lx310, lq310 atau page".into()); }
    if !["A4", "F4", "LEGAL", "LETTER", "A5", "CUSTOM"].contains(&up("paper").as_str()) { return Err("paper harus A4, F4, LEGAL, LETTER, A5 atau CUSTOM".into()); }
    Ok(())
}
pub fn sanitize(c: &mut Cfg) {
    let mut one = |k: &str, ok: &str| {
        let v = s(c, k).to_uppercase().replace(['-', ' '], "");
        let v = if ok.split('|').any(|x| x == v) { v } else { ok.split('|').next().unwrap().into() };
        c.insert(k.into(), json!(v));
    };
    one("receiptType", "THERMAL|DOTPOS"); one("connType", "USB|LAN");
    one("invType", "PAGE|LX310|LQ310"); one("paper", "A4|F4|LEGAL|LETTER|A5|CUSTOM");
    for (k, lo, hi, d) in [("httpPort",1,65535,8085),("lanPort",1,65535,9100),("dotCols",20,64,40),("pulseOn",0,255,25),("pulseOff",0,255,250),("pageLines",0,127,0),("leftMargin",0,40,0),("paperWidthMm",50,2000,210),("paperHeightMm",50,2000,297),("fontSize",6,36,10),("margin",0,50,10)] {
        if !(lo..=hi).contains(&n(c, k)) { c.insert(k.into(), json!(d)); }
    }
    for (k, ok, d) in [("paperSize",[58,80],58),("drawerPin",[2,5],2),("lineSpacing",[6,8],6)] {
        if !ok.contains(&n(c, k)) { c.insert(k.into(), json!(d)); }
    }
    if ![10, 12, 17].contains(&n(c, "pitch")) { c.insert("pitch".into(), json!(10)); }
    if s(c, "receiptType") == "DOTPOS" { c.insert("paperSize".into(), json!(80)); }
    if s(c, "bindAddress").parse::<std::net::Ipv4Addr>().is_err() { c.insert("bindAddress".into(), json!("127.0.0.1")); }
    if s(c, "font").is_empty() { c.insert("font".into(), json!("Courier New")); }
    let o = s(c, "allowedOrigins").replace('"', "").split(',').map(|x| x.trim().trim_end_matches('/')).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(",");
    c.insert("allowedOrigins".into(), json!(o));
    let mut list = targets(c);
    if list.is_empty() && !s(c, "lanHost").is_empty() { list.push((String::new(), s(c, "lanHost").to_string(), n(c, "lanPort") as u16)); }
    if let Some((_, h, p)) = list.iter().find(|x| is_cashier(&x.0)).or(list.first()) {
        c.insert("lanHost".into(), json!(h));
        c.insert("lanPort".into(), json!(p));
    }
    c.insert("lanPrinters".into(), json!(join(&list)));
}
pub fn save(path: &PathBuf, c: &Cfg) -> std::io::Result<()> {
    let (mut out, mut last) = (String::from("; TelokaPrintBridge - Copyright (c) Tatoki, Des 2026, Gorontalo, Indonesia\r\n"), "");
    for [sec, ik, k, _] in fields() {
        if sec != last { out += &format!("\r\n[{sec}]\r\n"); last = sec; }
        let v = match &c[k] { Value::String(x) => x.clone(), Value::Bool(x) => (*x as u8).to_string(), x => x.to_string() };
        out += &format!("{ik}={v}\r\n");
    }
    fs::write(path, out)
}
pub fn load() -> (PathBuf, Cfg) {
    let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)).unwrap_or_default();
    let probe = dir.join(".tpb_write_test.tmp");
    let mut path = dir.join("config.ini");
    if fs::write(&probe, "").is_ok() { let _ = fs::remove_file(probe); } else {
        let data = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_default()).join("TelokaPrintBridge");
        let _ = fs::create_dir_all(&data);
        let target = data.join("config.ini");
        if !target.exists() { let _ = fs::copy(&path, &target); }
        path = target;
    }
    let text = fs::read(&path).map(|x| String::from_utf8_lossy(&x).into_owned()).unwrap_or_default();
    let mut c: Cfg = fields().map(|[_, _, k, d]| (k.to_string(), coerce(d, &json!(d)).unwrap())).collect();
    let mut sec = "";
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim) {
        if let Some(x) = line.strip_prefix('[') { sec = x.trim_end_matches(']'); }
        else if let Some((key, val)) = line.split_once('=') {
            if let Some([_, _, k, d]) = fields().find(|f| f[0].eq_ignore_ascii_case(sec) && f[1].eq_ignore_ascii_case(key.trim())) {
                if let Some(v) = coerce(d, &json!(val)) { c.insert(k.into(), v); }
            }
        }
    }
    sanitize(&mut c);
    if !path.exists() { let _ = save(&path, &c); }
    (path, c)
}
/// Perkiraan (kolom, baris) halaman faktur.
pub fn grid(c: &Cfg) -> (i64, i64) {
    if s(c, "invType") != "PAGE" { return (crate::escpos::columns(n(c, "pitch")) - n(c, "leftMargin"), n(c, "pageLines")); }
    let (mut w, mut h) = match s(c, "paper") { "A5" => (148,210), "F4" => (215,330), "LEGAL" => (216,356), "LETTER" => (216,279), "CUSTOM" => (n(c,"paperWidthMm"), n(c,"paperHeightMm")), _ => (210,297) };
    if b(c, "landscape") { std::mem::swap(&mut w, &mut h); }
    let (pt, m) = (n(c, "fontSize") as f64, 2 * n(c, "margin"));
    ((((w - m) as f64 / (pt * 0.2117)) as i64).max(1), (((h - m) as f64 / (pt * 0.4)) as i64 - 1).max(1))
}
pub fn view(c: &Cfg) -> Value {
    let mut v = c.clone();
    for k in ["httpPort", "bindAddress", "allowedOrigins", "startToTray"] { v.remove(k); }
    let cols = if s(c, "receiptType") == "DOTPOS" { n(c, "dotCols") } else if n(c, "paperSize") == 80 { 48 } else { 32 };
    let (ic, il) = grid(c);
    for k in ["receiptType", "invType"] { v.insert(k.into(), json!(s(c, k).to_lowercase())); }
    v.insert("orientation".into(), json!(if b(c, "landscape") { "landscape" } else { "portrait" }));
    v.remove("landscape");
    v.extend([("ok".into(), json!(true)), ("version".into(), json!(env!("CARGO_PKG_VERSION"))), ("receiptColumns".into(), json!(cols)), ("invoiceColumns".into(), json!(ic)), ("invoiceLines".into(), json!(il))]);
    Value::Object(v)
}
/// Daftar printer LAN, format "nama|host:port,nama|host:port" (nama boleh kosong).
pub type Target = (String, String, u16);
pub fn targets(c: &Cfg) -> Vec<Target> {
    s(c, "lanPrinters").split(',').filter_map(|item| {
        let (name, addr) = item.split_once('|').unwrap_or(("", item));
        let (host, port) = addr.rsplit_once(':').unwrap_or((addr, "9100"));
        let host = host.trim();
        (!host.is_empty()).then(|| (name.trim().to_string(), host.to_string(), port.trim().parse().ok().filter(|p| *p > 0).unwrap_or(9100)))
    }).collect()
}
pub fn join(list: &[Target]) -> String {
    list.iter().map(|(n, h, p)| format!("{n}|{h}:{p}")).collect::<Vec<_>>().join(",")
}
pub fn is_cashier(name: &str) -> bool { name.is_empty() || name.eq_ignore_ascii_case("kasir") }
/// Printer yang dituju. Nama yang tidak dikenal ditolak agar tiket tidak salah cetak.
pub fn pick(c: &Cfg, target: &str) -> Result<Vec<Target>, String> {
    let all = targets(c);
    let found: Vec<Target> = all.iter().filter(|x| if is_cashier(target) { is_cashier(&x.0) } else { x.0.eq_ignore_ascii_case(target) }).cloned().collect();
    if !found.is_empty() { Ok(found) }
    else if target.is_empty() && !all.is_empty() { Ok(all) }
    else { Err(format!("Printer LAN \"{target}\" belum diatur")) }
}
