#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod config;
mod escpos;
mod printer;
use config::{b, n, s, Cfg};
use serde_json::{json, Value};
use std::{io::Read, path::PathBuf, sync::{Arc, Mutex}, thread::JoinHandle};
use tauri::{menu::{Menu, MenuItem}, tray::TrayIconBuilder, AppHandle, Manager, WindowEvent};
use tiny_http::{Header, Response, Server};

struct App {
    cfg: Mutex<Cfg>,
    path: PathBuf,
    log: Mutex<Vec<Value>>,
    print: Mutex<()>,
    server: Mutex<Option<(Arc<Server>, JoinHandle<()>)>>,
    rejected: Mutex<String>,
}
type Shared = Arc<App>;

impl App {
    fn log(&self, status: &str, msg: impl Into<String>) {
        let t = unsafe { let mut t = std::mem::zeroed(); windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut t); t };
        let mut l = self.log.lock().unwrap();
        l.push(json!({"time": format!("{:02}:{:02}:{:02}", t.wHour, t.wMinute, t.wSecond), "status": status, "msg": msg.into()}));
        if l.len() > 500 { l.remove(0); }
    }
    fn cfg(&self) -> Cfg { self.cfg.lock().unwrap().clone() }
    fn store(&self, c: Cfg) {
        if let Err(e) = config::save(&self.path, &c) { self.log("gagal", format!("Gagal menulis config.ini: {e}")); }
        *self.cfg.lock().unwrap() = c;
    }
    /// Mengirim data; mengembalikan tujuan yang berhasil.
    fn send(&self, c: &Cfg, data: &[u8], target: &str) -> Result<String, String> {
        let lan = s(c, "connType") == "LAN" || !config::is_cashier(target);
        if !lan { return printer::usb(s(c, "usbPrinter"), data).map(|_| s(c, "usbPrinter").to_string()); }
        let mut last = String::new();
        for (_, host, port) in config::pick(c, target)? {
            match printer::lan(&host, port, data) {
                Ok(()) => return Ok(format!("{host}:{port}")),
                Err((sent, e)) => {
                    if sent { return Err(e); }
                    self.log("gagal", e.clone());
                    last = e;
                }
            }
        }
        Err(last)
    }
    fn done(&self, r: Result<String, String>, ok: String, fail: &str) -> Result<(), String> {
        match &r { Ok(to) => self.log("success", format!("{ok} ke {to}")), Err(e) => self.log("gagal", format!("{fail}: {e}")) }
        r.map(|_| ())
    }
    fn drawer(&self, c: &Cfg) -> Result<(), String> {
        let _g = self.print.lock().unwrap();
        let r = self.send(c, &escpos::drawer(n(c, "drawerPin"), n(c, "pulseOn"), n(c, "pulseOff")), "");
        self.done(r, format!("Laci terbuka (Pin {})", n(c, "drawerPin")), "Gagal buka laci")
    }
    fn receipt(&self, c: &Cfg, store: &str, text: &str, force: bool, target: &str) -> Result<(), String> {
        let dot = s(c, "receiptType") == "DOTPOS";
        let cols = if dot { n(c, "dotCols") } else if n(c, "paperSize") == 80 { 48 } else { 32 };
        let mut data = escpos::receipt(store, text, dot, cols as usize, b(c, "autoCut"), n(c, "paperSize"));
        if force || (config::is_cashier(target) && b(c, "openDrawerOnPrint")) { data.extend(escpos::drawer(n(c, "drawerPin"), n(c, "pulseOn"), n(c, "pulseOff"))); }
        let _g = self.print.lock().unwrap();
        self.log("printing", "Mengirim struk");
        let r = self.send(c, &data, target);
        self.done(r, format!("Struk tercetak ({}mm)", n(c, "paperSize")), "Cetak struk gagal")
    }
    fn invoice(&self, c: &Cfg, title: &str, text: &str, copies: i64) -> Result<(), String> {
        let copies = copies.clamp(1, 20);
        let _g = self.print.lock().unwrap();
        self.log("printing", "Mengirim faktur");
        let r = if s(c, "invType") == "PAGE" { printer::page(c, title, text, copies) }
            else if s(c, "invPrinter").is_empty() { Err("Nama printer faktur belum diisi".into()) }
            else { printer::usb(s(c, "invPrinter"), &escpos::escp(text, n(c, "pitch"), b(c, "nlq"), n(c, "lineSpacing"), n(c, "pageLines"), n(c, "leftMargin"), b(c, "formFeed"), copies)) };
        self.done(r.map(|_| s(c, "invPrinter").to_string()), format!("Faktur tercetak ({}, {copies} salinan)", s(c, "invType")), "Cetak faktur gagal")
    }
    fn test(&self, what: &str) {
        let mut c = self.cfg();
        if let Some(t) = what.strip_prefix("lan:").and_then(|i| config::targets(&c).into_iter().nth(i.parse().ok()?)) {
            c.insert("connType".into(), json!("LAN"));
            c.insert("openDrawerOnPrint".into(), json!(false));
            c.insert("lanPrinters".into(), json!(config::join(std::slice::from_ref(&t))));
            let label = if t.0.is_empty() { "PRINTER LAN".to_string() } else { t.0.to_uppercase() };
            let _ = self.receipt(&c, &format!("TEST {label}"), &format!("{}:{}\nPrinter siap.", t.1, t.2), false, &t.0);
            return;
        }
        if what.starts_with("lan:") { return; }
        let _ = match what {
            "print" => self.receipt(&c, "TEST PRINT POS", "Item A          1x  15.000\n--------------------------------\nTOTAL               15.000", false, ""),
            "invoice" => self.invoice(&c, "Test Faktur", "FAKTUR PENJUALAN\nNo: INV-0001\nPelanggan: Contoh Pelanggan\n----------------------------------------\nKopi Susu Gula Aren      2       36.000\nRoti Bakar Coklat Keju   1       22.000\n----------------------------------------\nTOTAL                            58.000", 1),
            _ => self.drawer(&c),
        };
    }
}

fn start_server(app: &Shared) {
    let c = app.cfg();
    let at = format!("{}:{}", s(&c, "bindAddress"), n(&c, "httpPort"));
    match Server::http(&at) {
        Ok(server) => {
            let server = Arc::new(server);
            let (srv, a) = (server.clone(), app.clone());
            let thread = std::thread::spawn(move || for req in srv.incoming_requests() { handle(&a, req) });
            *app.server.lock().unwrap() = Some((server, thread));
            app.log("success", format!("HTTP Print Bridge berjalan di {at}"));
        }
        Err(e) => app.log("gagal", format!("Port dipakai aplikasi lain? {at}: {e}")),
    }
}
fn stop_server(app: &Shared) {
    let old = app.server.lock().unwrap().take();
    if let Some((server, thread)) = old { server.unblock(); let _ = thread.join(); }
}

fn handle(app: &Shared, mut req: tiny_http::Request) {
    let c = app.cfg();
    let origin = req.headers().iter().find(|h| h.field.equiv("Origin")).map(|h| h.value.as_str().to_string()).unwrap_or_default();
    let allowed = s(&c, "allowedOrigins");
    let ok_origin = allowed.is_empty() || origin.is_empty() || allowed.split(',').any(|x| x == "*" || x.eq_ignore_ascii_case(&origin));
    let method = req.method().to_string();
    let path = req.url().split('?').next().unwrap_or("").trim_end_matches('/').to_lowercase();
    let (code, body) = if !ok_origin {
        *app.rejected.lock().unwrap() = origin.clone();
        app.log("gagal", format!("Origin ditolak: {origin}"));
        (403, json!({"ok": false, "error": format!("Origin tidak diizinkan: {origin}")}).to_string())
    } else if method == "OPTIONS" {
        (204, String::new())
    } else {
        let mut text = String::new();
        let _ = req.as_reader().take(2_000_000).read_to_string(&mut text);
        match route(app, c.clone(), &method, &path, &text) {
            Ok(Some(v)) => (200, v.to_string()),
            Ok(None) => (404, json!({"ok": false, "error": "Gunakan GET /ping, GET|POST /config, GET /printers, POST /print, POST /invoice, atau POST /drawer"}).to_string()),
            Err((code, e)) => (code, json!({"ok": false, "error": e}).to_string()),
        }
    };
    let mut res = Response::from_string(body).with_status_code(code);
    let mut add = |k: &str, v: &str| if let Ok(h) = Header::from_bytes(k, v) { res.add_header(h) };
    add("Content-Type", "application/json; charset=utf-8");
    if ok_origin && !origin.is_empty() {
        add("Access-Control-Allow-Origin", if allowed.is_empty() { "*" } else { &origin });
        add("Vary", "Origin");
        add("Access-Control-Allow-Methods", "GET, POST, OPTIONS");
        add("Access-Control-Allow-Headers", "Content-Type");
        add("Access-Control-Max-Age", "600");
        add("Access-Control-Allow-Private-Network", "true");
    }
    let _ = req.respond(res);
}

fn route(app: &Shared, mut c: Cfg, method: &str, path: &str, body: &str) -> Result<Option<Value>, (u16, String)> {
    let parse = || match serde_json::from_str::<Value>(body) { Ok(Value::Object(o)) => Ok(o), _ => Err((400, "JSON tidak valid".to_string())) };
    let fail = |e| (500, e);
    Ok(Some(match (method, path) {
        ("GET", "" | "/ping") => json!({"ok": true, "name": "TelokaPrintBridge", "version": env!("CARGO_PKG_VERSION"), "copyright": "Copyright © Tatoki, Des 2026, Gorontalo, Indonesia"}),
        ("GET", "/config") => config::view(&c),
        ("GET", "/printers") => json!({"ok": true, "printers": printer::list(), "lan": config::targets(&c).into_iter().map(|x| x.0).filter(|x| !x.is_empty()).collect::<Vec<_>>()}),
        ("POST", "/config") => {
            let o = parse()?;
            let old = config::targets(&c);
            config::apply(&mut c, &o, false);
            // klien lama mengirim lanHost/lanPort: ubah printer pertama saja
            if !o.contains_key("lanPrinters") && (o.contains_key("lanHost") || o.contains_key("lanPort")) {
                let mut list = old;
                let name = list.first().map(|x| x.0.clone()).unwrap_or_default();
                let first = (name, s(&c, "lanHost").to_string(), n(&c, "lanPort") as u16);
                if list.is_empty() { list.push(first) } else { list[0] = first }
                c.insert("lanPrinters".into(), json!(config::join(&list)));
            }
            config::check(&c).map_err(|e| (400, e))?;
            config::sanitize(&mut c);
            app.store(c.clone());
            app.log("success", "Konfigurasi diperbarui via /config");
            config::view(&c)
        }
        ("POST", "/print" | "/invoice" | "/drawer") => {
            let o = if path == "/drawer" && body.trim().is_empty() { Cfg::new() } else { parse()? };
            config::apply(&mut c, &o, false);
            if !o.contains_key("lanPrinters") && (o.contains_key("lanHost") || o.contains_key("lanPort")) {
                let one = (String::new(), s(&c, "lanHost").to_string(), n(&c, "lanPort") as u16);
                c.insert("lanPrinters".into(), json!(config::join(&[one])));
            }
            config::sanitize(&mut c);
            let get = |k: &str, d: &str| o.get(k).and_then(Value::as_str).unwrap_or(d).to_string();
            match path {
                "/drawer" => { app.drawer(&c).map_err(fail)?; json!({"ok": true}) }
                "/print" => {
                    let force = matches!(o.get("openDrawer"), Some(Value::Bool(true))) || matches!(get("openDrawer", "").as_str(), "1" | "true");
                    let target = get("printer", "").trim().to_string();
                    if !config::is_cashier(&target) { config::pick(&c, &target).map_err(|e| (400, e))?; }
                    app.receipt(&c, &get("store", "STRUK KASIR"), &get("text", ""), force, &target).map_err(fail)?;
                    json!({"ok": true, "receiptType": s(&c, "receiptType").to_lowercase(), "connType": s(&c, "connType"), "paperSize": n(&c, "paperSize")})
                }
                _ => {
                    let text = get("text", "");
                    if text.trim().is_empty() { return Err((400, "Field \"text\" (isi faktur) kosong".into())); }
                    let copies = o.get("copies").and_then(|v| v.as_i64().or_else(|| v.as_str()?.parse().ok())).unwrap_or(1);
                    app.invoice(&c, &get("title", "Faktur"), &text, copies).map_err(fail)?;
                    json!({"ok": true, "invType": s(&c, "invType").to_lowercase()})
                }
            }
        }
        _ => return Ok(None),
    }))
}

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
fn run_key() -> std::io::Result<winreg::RegKey> {
    Ok(winreg::RegKey::predef(winreg::enums::HKEY_CURRENT_USER).create_subkey(RUN)?.0)
}
fn autostart() -> bool { run_key().and_then(|k| k.get_value::<String, _>("TelokaPrintBridge")).is_ok() }
fn set_autostart(on: bool) -> std::io::Result<()> {
    let k = run_key()?;
    if on { k.set_value("TelokaPrintBridge", &format!("\"{}\" --tray", std::env::current_exe()?.display())) }
    else if autostart() { k.delete_value("TelokaPrintBridge") } else { Ok(()) }
}

#[tauri::command]
fn state(app: tauri::State<Shared>) -> Value {
    let mut c = app.cfg();
    c.insert("autoStart".into(), json!(autostart()));
    let (cols, lines) = config::grid(&c);
    json!({"cfg": c, "cols": cols, "lines": lines, "log": *app.log.lock().unwrap(), "running": app.server.lock().unwrap().is_some(), "rejected": *app.rejected.lock().unwrap(), "version": env!("CARGO_PKG_VERSION")})
}
#[tauri::command]
async fn printers() -> Vec<String> { printer::list() }
#[tauri::command]
async fn save(handle: AppHandle, cfg: Cfg) {
    let app = handle.state::<Shared>().inner().clone();
    let mut c = app.cfg();
    let old = (s(&c, "bindAddress").to_string(), n(&c, "httpPort"));
    config::apply(&mut c, &cfg, true);
    config::sanitize(&mut c);
    if let Err(e) = set_autostart(b(&cfg, "autoStart")) { app.log("gagal", format!("Gagal mengatur jalan otomatis: {e}")); }
    app.store(c.clone());
    app.log("success", "Pengaturan tersimpan");
    if old != (s(&c, "bindAddress").to_string(), n(&c, "httpPort")) || app.server.lock().unwrap().is_none() {
        stop_server(&app);
        start_server(&app);
    }
}
#[tauri::command]
async fn action(handle: AppHandle, what: String) {
    match what.as_str() {
        "min" | "max" | "close" => if let Some(w) = handle.get_webview_window("main") {
            let _ = match what.as_str() {
                "min" => w.minimize(),
                "close" => w.hide(),
                _ if w.is_maximized().unwrap_or(false) => w.unmaximize(),
                _ => w.maximize(),
            };
        },
        _ => handle.state::<Shared>().test(&what),
    }
}

fn is_tray(args: impl IntoIterator<Item = String>) -> bool {
    args.into_iter().any(|a| ["--tray", "-tray", "/tray"].contains(&a.to_lowercase().as_str()))
}
fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") { let _ = w.show(); let _ = w.unminimize(); let _ = w.set_focus(); }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| if !is_tray(args) { show(app) }))
        .invoke_handler(tauri::generate_handler![state, printers, save, action])
        .setup(|t| {
            let (path, cfg) = config::load();
            let tray_start = b(&cfg, "startToTray") || is_tray(std::env::args());
            let app: Shared = Arc::new(App { cfg: Mutex::new(cfg), path, log: Default::default(), print: Default::default(), server: Default::default(), rejected: Default::default() });
            start_server(&app);
            t.manage(app);
            if autostart() { let _ = set_autostart(true); }
            let menu = Menu::new(t)?;
            for (id, label) in [("open", "Buka Pengaturan"), ("print", "Test Print Struk"), ("invoice", "Test Faktur"), ("drawer", "Buka Laci Kasir"), ("exit", "Keluar")] {
                menu.append(&MenuItem::with_id(t, id, label, true, None::<&str>)?)?;
            }
            TrayIconBuilder::new()
                .icon(t.default_window_icon().unwrap().clone())
                .tooltip("TelokaPrintBridge")
                .menu(&menu)
                .on_menu_event(|h, e| match e.id().as_ref() {
                    "open" => show(h),
                    "exit" => h.exit(0),
                    id => {
                        let (h, id) = (h.clone(), id.to_string());
                        std::thread::spawn(move || h.state::<Shared>().test(&id));
                    }
                })
                .build(t)?;
            if !tray_start { show(t.handle()); }
            Ok(())
        })
        .on_window_event(|w, e| if let WindowEvent::CloseRequested { api, .. } = e { api.prevent_close(); let _ = w.hide(); })
        .run(tauri::generate_context!())
        .expect("gagal menjalankan TelokaPrintBridge");
}
