use crate::{config::{self,AppConfig},printer};
use axum::{Router,routing::{get,post},http::{HeaderMap,StatusCode},Json};
use serde_json::{Value,json};
use std::sync::atomic::{AtomicBool,Ordering};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use chrono::Local;

static STARTED:AtomicBool=AtomicBool::new(false);
static LOGS:Lazy<Mutex<Vec<String>>>=Lazy::new(||Mutex::new(Vec::new()));
fn log(s:impl Into<String>){let row=format!("{}  {}",Local::now().format("%H:%M:%S"),s.into());let mut l=LOGS.lock();l.insert(0,row);l.truncate(100);log::info!("{}",l[0]);}
#[derive(Clone)] struct Ctx;
pub fn start_server(){if STARTED.swap(true,Ordering::SeqCst){return}
 tokio::spawn(async move{
  loop {
   let c=config::current();let addr=format!("{}:{}",c.bind_address,c.http_port);
   let app=Router::new()
    .route("/ping",get(ping)).route("/",get(ping))
    .route("/config",get(get_cfg).post(post_cfg))
    .route("/printers",get(printers)).route("/print",post(print))
    .route("/drawer",post(drawer)).route("/invoice",post(invoice))
    .layer(tower_http::cors::CorsLayer::permissive())
    .with_state(Ctx);
   match tokio::net::TcpListener::bind(&addr).await {
    Ok(listener)=>{log(format!("HTTP Print Bridge berjalan di {}",addr));if let Err(e)=axum::serve(listener,app).await{log(format!("HTTP server berhenti: {e}"));}}
    Err(e)=>{log(format!("Gagal membuka {}: {}",addr,e));}
   }
   tokio::time::sleep(std::time::Duration::from_secs(2)).await;
  }
 });
}
fn cors(h:&HeaderMap,c:&AppConfig)->Result<(),(StatusCode,Json<Value>)>{
 let origin=h.get("origin").and_then(|v|v.to_str().ok()).unwrap_or("");
 if !origin.is_empty()&&!c.allowed_origins.trim().is_empty(){
  let allowed=c.allowed_origins.split(',').map(str::trim).any(|x|x.eq_ignore_ascii_case(origin));
  if !allowed{return Err((StatusCode::FORBIDDEN,Json(json!({"ok":false,"error":format!("Origin tidak diizinkan: {origin}")}))))}
 } Ok(())
}
async fn ping()->Json<Value>{Json(json!({"ok":true,"name":"TelokaPrintBridge","version":"0.9.3","copyright":"Copyright © Tatoki, Des 2026, Gorontalo, Indonesia"}))}
async fn get_cfg(h:HeaderMap)->Result<Json<Value>,(StatusCode,Json<Value>)>{cors(&h,&config::current())?;let c=config::current();Ok(Json(serde_json::to_value(c).unwrap()))}
async fn post_cfg(h:HeaderMap,Json(v):Json<Value>)->Result<Json<Value>,(StatusCode,Json<Value>)>{
 cors(&h,&config::current())?;let mut c=config::current();merge(&mut c,&v);config::replace(c.clone());log("Konfigurasi diperbarui via /config");Ok(Json(serde_json::to_value(c).unwrap()))
}
fn merge(c:&mut AppConfig,v:&Value){
 macro_rules! st {($key:literal,$field:ident)=>{if let Some(x)=v.get($key).and_then(Value::as_str){c.$field=x.into();}}}
 macro_rules! num {($key:literal,$field:ident,$t:ty)=>{if let Some(x)=v.get($key).and_then(Value::as_u64){c.$field=x as $t;}}}
 macro_rules! boo {($key:literal,$field:ident)=>{if let Some(x)=v.get($key).and_then(Value::as_bool){c.$field=x;}}}
 st!("bindAddress",bind_address);st!("allowedOrigins",allowed_origins);st!("receiptType",receipt_type);st!("connType",conn_type);st!("usbPrinter",usb_printer);st!("lanHost",lan_host);st!("invType",inv_type);st!("invPrinter",inv_printer);st!("paper",paper);st!("font",font);
 num!("httpPort",http_port,u16);num!("lanPort",lan_port,u16);num!("dotCols",dot_cols,u16);num!("paperSize",paper_size,u16);num!("drawerPin",drawer_pin,u8);num!("pulseOn",pulse_on,u8);num!("pulseOff",pulse_off,u8);num!("pitch",pitch,u8);num!("lineSpacing",line_spacing,u8);num!("pageLines",page_lines,u8);num!("leftMargin",left_margin,u8);num!("paperWidthMm",paper_width_mm,u16);num!("paperHeightMm",paper_height_mm,u16);num!("fontPt",font_pt,u8);num!("marginMm",margin_mm,u8);
 boo!("autoCut",auto_cut);boo!("openOnPrint",open_on_print);boo!("nlq",nlq);boo!("formFeed",form_feed);boo!("landscape",landscape);
}
async fn printers(h:HeaderMap)->Result<Json<Value>,(StatusCode,Json<Value>)>{cors(&h,&config::current())?;Ok(Json(json!({"ok":true,"printers":printer::list_printers()})))}
async fn print(h:HeaderMap,Json(v):Json<Value>)->Result<Json<Value>,(StatusCode,Json<Value>)>{
 cors(&h,&config::current())?;let mut c=config::current();merge(&mut c,&v);
 let body=v.get("text").and_then(Value::as_str).unwrap_or("");let store=v.get("store").and_then(Value::as_str).unwrap_or("STRUK KASIR");
 let force=v.get("openDrawer").and_then(Value::as_bool).unwrap_or(false);
 match printer::print_receipt(body,store,&c,force){Ok(())=>{log("Struk terkirim ke printer");Ok(Json(json!({"ok":true,"receiptType":c.receipt_type.to_lowercase(),"connType":c.conn_type,"paperSize":c.paper_size})))},Err(e)=>{log(format!("Cetak struk gagal: {e}"));Err((StatusCode::INTERNAL_SERVER_ERROR,Json(json!({"ok":false,"error":e}))))}}
}
async fn drawer(h:HeaderMap)->Result<Json<Value>,(StatusCode,Json<Value>)>{cors(&h,&config::current())?;match printer::send_drawer(&config::current()){Ok(())=>Ok(Json(json!({"ok":true}))),Err(e)=>Err((StatusCode::INTERNAL_SERVER_ERROR,Json(json!({"ok":false,"error":e}))))}}
async fn invoice(h:HeaderMap,Json(v):Json<Value>)->Result<Json<Value>,(StatusCode,Json<Value>)>{
 cors(&h,&config::current())?;let c=config::current();let text=v.get("text").and_then(Value::as_str).unwrap_or("");
 if text.trim().is_empty(){return Err((StatusCode::BAD_REQUEST,Json(json!({"ok":false,"error":"Field text (isi faktur) kosong"}))))}
 // ESC/P printer support. GDI page mode is explicitly reported until native GDI module is enabled.
 if c.inv_type.eq_ignore_ascii_case("PAGE"){return Err((StatusCode::NOT_IMPLEMENTED,Json(json!({"ok":false,"error":"Mode PAGE (GDI printer Windows) belum diaktifkan pada build porting ini. Gunakan LX310/LQ310 atau tunggu modul GDI."}))))}
 let pitch=c.pitch;let cols=match pitch{12=>96,17=>136,_=>80}.saturating_sub(c.left_margin as usize).max(10);
 let mut data=vec![27,64,27,120,if c.nlq{1}else{0}];match pitch{12=>data.extend([27,77]),17=>data.extend([27,80,15]),_=>data.extend([27,80])};
 if c.line_spacing==8{data.push(27);data.push(48)}else{data.extend([27,50])}
 if c.page_lines>0{data.extend([27,67,c.page_lines])}if c.left_margin>0{data.extend([27,108,c.left_margin])}
 let wrapped=text.replace("\r\n","\n").split('\n').flat_map(|l|if l.is_empty(){vec![String::new()]}else{l.as_bytes().chunks(cols).map(|b|String::from_utf8_lossy(b).to_string()).collect()}).collect::<Vec<_>>().join("\r\n");
 data.extend(printer::fold_ascii(&wrapped).as_bytes());if c.form_feed{data.push(12)}
 let name=if c.inv_printer.is_empty(){c.usb_printer.clone()}else{c.inv_printer.clone()};
 match printer::raw_print(&name,&data){Ok(())=>{log("Faktur terkirim ke printer");Ok(Json(json!({"ok":true,"invType":c.inv_type.to_lowercase()})))},Err(e)=>Err((StatusCode::INTERNAL_SERVER_ERROR,Json(json!({"ok":false,"error":e}))))}
}
#[tauri::command] pub fn get_service_status()->Value{json!({"active":STARTED.load(Ordering::SeqCst),"port":config::current().http_port,"bindAddress":config::current().bind_address})}
#[tauri::command] pub fn get_logs()->Vec<String>{LOGS.lock().clone()}
