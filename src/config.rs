use serde::{Serialize, Deserialize};
use std::{fs, path::PathBuf};
use once_cell::sync::Lazy;
use parking_lot::RwLock;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all="camelCase")]
pub struct AppConfig {
    pub http_port: u16,
    pub bind_address: String,
    pub allowed_origins: String,
    pub receipt_type: String,
    pub conn_type: String,
    pub usb_printer: String,
    pub lan_host: String,
    pub lan_port: u16,
    pub dot_cols: u16,
    pub paper_size: u16,
    pub auto_cut: bool,
    pub open_on_print: bool,
    pub drawer_pin: u8,
    pub pulse_on: u8,
    pub pulse_off: u8,
    pub inv_type: String,
    pub inv_printer: String,
    pub pitch: u8,
    pub nlq: bool,
    pub line_spacing: u8,
    pub page_lines: u8,
    pub left_margin: u8,
    pub form_feed: bool,
    pub paper: String,
    pub paper_width_mm: u16,
    pub paper_height_mm: u16,
    pub landscape: bool,
    pub font: String,
    pub font_pt: u8,
    pub margin_mm: u8,
    pub start_to_tray: bool,
}
impl Default for AppConfig {
 fn default()->Self { Self {
  http_port:8085, bind_address:"127.0.0.1".into(), allowed_origins:String::new(),
  receipt_type:"THERMAL".into(), conn_type:"USB".into(), usb_printer:"POS-58".into(),
  lan_host:"192.168.1.100".into(), lan_port:9100, dot_cols:40, paper_size:58,
  auto_cut:false, open_on_print:true, drawer_pin:2, pulse_on:25, pulse_off:250,
  inv_type:"PAGE".into(), inv_printer:String::new(), pitch:10, nlq:true,
  line_spacing:6, page_lines:0, left_margin:0, form_feed:true,
  paper:"A4".into(), paper_width_mm:210, paper_height_mm:297, landscape:false,
  font:"Courier New".into(), font_pt:10, margin_mm:10, start_to_tray:false
 }}
}
static CFG: Lazy<RwLock<AppConfig>>=Lazy::new(||RwLock::new(AppConfig::default()));
pub fn path()->PathBuf { std::env::current_exe().ok().and_then(|p|p.parent().map(|p|p.join("config.ini"))).unwrap_or_else(||PathBuf::from("config.ini")) }
pub fn load()->AppConfig {
 let p=path();
 if let Ok(s)=fs::read_to_string(&p) {
  let mut c=AppConfig::default();
  // Compatibility reader for the existing Lazarus config.ini.
  let mut section=String::new();
  for raw in s.lines() {
   let line=raw.trim(); if line.is_empty()||line.starts_with(';')||line.starts_with('#'){continue}
   if line.starts_with('[')&&line.ends_with(']'){section=line[1..line.len()-1].to_lowercase();continue}
   let Some((k,v))=line.split_once('=') else {continue}; let k=k.trim().to_lowercase();let v=v.trim();
   let b=||v=="1"||v.eq_ignore_ascii_case("true");
   match (section.as_str(),k.as_str()) {
    ("server","httpport")=>c.http_port=v.parse().unwrap_or(c.http_port),
    ("server","bindaddress")=>c.bind_address=v.into(),("server","allowedorigins")=>c.allowed_origins=v.into(),
    ("printer","receipttype")=>c.receipt_type=v.into(),("printer","conntype")=>c.conn_type=v.into(),
    ("printer","usbprinter")=>c.usb_printer=v.into(),("printer","lanhost")=>c.lan_host=v.into(),
    ("printer","lanport")=>c.lan_port=v.parse().unwrap_or(c.lan_port),("printer","dotcols")=>c.dot_cols=v.parse().unwrap_or(c.dot_cols),
    ("paper","papersize")=>c.paper_size=v.parse().unwrap_or(c.paper_size),("paper","autocut")=>c.auto_cut=b(),
    ("drawer","openonprint")=>c.open_on_print=b(),("drawer","pin")=>c.drawer_pin=v.parse().unwrap_or(c.drawer_pin),
    ("drawer","pulseon")=>c.pulse_on=v.parse().unwrap_or(c.pulse_on),("drawer","pulseoff")=>c.pulse_off=v.parse().unwrap_or(c.pulse_off),
    ("invoice","type")=>c.inv_type=v.into(),("invoice","printer")=>c.inv_printer=v.into(),
    ("invoice","pitch")=>c.pitch=v.parse().unwrap_or(c.pitch),("invoice","nlq")=>c.nlq=b(),
    ("invoice","linespacing")=>c.line_spacing=v.parse().unwrap_or(c.line_spacing),("invoice","pagelines")=>c.page_lines=v.parse().unwrap_or(c.page_lines),
    ("invoice","leftmargin")=>c.left_margin=v.parse().unwrap_or(c.left_margin),("invoice","formfeed")=>c.form_feed=b(),
    ("invoice","paper")=>c.paper=v.into(),("invoice","paperwidthmm")=>c.paper_width_mm=v.parse().unwrap_or(c.paper_width_mm),
    ("invoice","paperheightmm")=>c.paper_height_mm=v.parse().unwrap_or(c.paper_height_mm),("invoice","landscape")=>c.landscape=b(),
    ("invoice","font")=>c.font=v.into(),("invoice","fontpt")=>c.font_pt=v.parse().unwrap_or(c.font_pt),
    ("invoice","marginmm")=>c.margin_mm=v.parse().unwrap_or(c.margin_mm),("app","starttotray")=>c.start_to_tray=b(),
    _=>{}
   }
  }
  *CFG.write()=c;
 } else {
  let c=AppConfig::default(); let _=save_file(&c); *CFG.write()=c;
 }
 CFG.read().clone()
}
pub fn current()->AppConfig { CFG.read().clone() }
pub fn replace(c:AppConfig) { *CFG.write()=c.clone(); let _=save_file(&c); }
fn save_file(c:&AppConfig)->std::io::Result<()> {
 let s=format!(r#"; TelokaPrintBridge - Rust + Tauri
[Server]
HttpPort={}
BindAddress={}
AllowedOrigins={}
[Printer]
ReceiptType={}
ConnType={}
UsbPrinter={}
LanHost={}
LanPort={}
DotCols={}
[Paper]
PaperSize={}
AutoCut={}
[Drawer]
OpenOnPrint={}
Pin={}
PulseOn={}
PulseOff={}
[Invoice]
Type={}
Printer={}
Pitch={}
NLQ={}
LineSpacing={}
PageLines={}
LeftMargin={}
FormFeed={}
Paper={}
PaperWidthMm={}
PaperHeightMm={}
Landscape={}
Font={}
FontPt={}
MarginMm={}
[App]
StartToTray={}
"#,c.http_port,c.bind_address,c.allowed_origins,c.receipt_type,c.conn_type,c.usb_printer,c.lan_host,c.lan_port,c.dot_cols,c.paper_size,c.auto_cut as u8,c.open_on_print as u8,c.drawer_pin,c.pulse_on,c.pulse_off,c.inv_type,c.inv_printer,c.pitch,c.nlq as u8,c.line_spacing,c.page_lines,c.left_margin,c.form_feed as u8,c.paper,c.paper_width_mm,c.paper_height_mm,c.landscape as u8,c.font,c.font_pt,c.margin_mm,c.start_to_tray as u8);
 fs::write(path(),s)
}
#[tauri::command] pub fn get_config()->AppConfig { current() }
#[tauri::command] pub fn save_config(config:AppConfig)->Result<(),String>{ replace(config); Ok(()) }
