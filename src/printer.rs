use crate::config::{self,AppConfig};
use std::{io::Write, net::TcpStream, time::Duration};
use serde_json::json;

pub fn fold_ascii(s:&str)->String {
 s.chars().map(|c| match c {
  'À'..='Å'=>'A','à'..='å'=>'a','Ç'=>'C','ç'=>'c','È'..='Ë'=>'E','è'..='ë'=>'e',
  'Ì'..='Ï'=>'I','ì'..='ï'=>'i','Ñ'=>'N','ñ'=>'n','Ò'..='Ö'|'Ø'=>'O','ò'..='ö'|'ø'=>'o',
  'Ù'..='Ü'=>'U','ù'..='ü'=>'u','Ý'|'Ÿ'=>'Y','ý'|'ÿ'=>'y','ß'=>'s','–'|'—'=>'-',
  '“'|'”'=>'"','‘'|'’'=>'\'','…'=>'.','€'=>'E', c if c.is_ascii()=>c,_=>'?' }).collect()
}
fn wrap(s:&str,n:usize)->String {
 s.replace("\r\n","\n").replace('\r',"\n").split('\n').map(|l| {
  if n==0 { return l.to_string() }
  let chars:Vec<char>=l.chars().collect();
  chars.chunks(n).map(|x|x.iter().collect::<String>()).collect::<Vec<_>>().join("\n")
 }).collect::<Vec<_>>().join("\n")
}
pub fn drawer_bytes(c:&AppConfig)->Vec<u8>{vec![27,112,if c.drawer_pin==5{1}else{0},c.pulse_on,c.pulse_off]}
fn escpos(c:&AppConfig,store:&str,body:&str)->Vec<u8>{
 let mut v=vec![27,64,27,97,1];v.extend(fold_ascii(store).as_bytes());v.extend(b"\n\n");
 v.extend([27,97,0]);let cols=if c.paper_size==80{48}else{32};
 v.extend(wrap(&fold_ascii(body),cols).as_bytes());v.extend(b"\n\n\n");
 if c.auto_cut&&c.paper_size==80{v.extend([29,86,66,0]);}v
}
fn dotpos(c:&AppConfig,store:&str,body:&str)->Vec<u8>{
 let mut v=vec![27,64,27,77,0,27,97,1];v.extend(fold_ascii(store).as_bytes());v.extend(b"\n\n");
 v.extend([27,97,0]);v.extend(wrap(&fold_ascii(body),c.dot_cols.clamp(20,64) as usize).as_bytes());v.extend([10,27,100,4]);
 if c.auto_cut{v.extend([27,109]);}v
}
#[cfg(windows)]
pub fn raw_print(printer:&str,data:&[u8])->Result<(),String>{
 use windows_sys::Win32::Graphics::Printing::*;
 use windows_sys::Win32::Foundation::*;
 use std::os::windows::ffi::OsStrExt;
 let name:Vec<u16>=std::ffi::OsStr::new(printer).encode_wide().chain(Some(0)).collect();
 unsafe {
  let mut h=0; if OpenPrinterW(name.as_ptr(),&mut h,std::ptr::null())==0{return Err(format!("Gagal membuka printer Windows: {}",std::io::Error::last_os_error()))}
  let doc:Vec<u16>="TelokaPrintBridge\0".encode_utf16().collect();
  let datatype:Vec<u16>="RAW\0".encode_utf16().collect();
  let mut di=DOC_INFO_1W{pDocName:doc.as_ptr() as _,pOutputFile:std::ptr::null(),pDatatype:datatype.as_ptr() as _};
  let job=StartDocPrinterW(h,1,&mut di as *mut _ as _);
  if job==0{ClosePrinter(h);return Err("StartDocPrinter gagal".into())}
  if StartPagePrinter(h)==0{AbortPrinter(h);ClosePrinter(h);return Err("StartPagePrinter gagal".into())}
  let mut written=0u32;
  let ok=WritePrinter(h,data.as_ptr() as _,data.len() as u32,&mut written);
  EndPagePrinter(h);EndDocPrinter(h);ClosePrinter(h);
  if ok==0||written as usize!=data.len(){return Err("Data tidak terkirim seluruhnya ke spooler".into())}
 }
 Ok(())
}
#[cfg(not(windows))]
pub fn raw_print(_: &str,_:&[u8])->Result<(),String>{Err("Pencetakan USB/Windows hanya tersedia pada Windows.".into())}

pub fn print_receipt(body:&str,store:&str,c:&AppConfig,force_drawer:bool)->Result<(),String>{
 let mut bytes=if c.receipt_type.eq_ignore_ascii_case("DOTPOS"){dotpos(c,store,body)}else{escpos(c,store,body)};
 if force_drawer||(c.open_on_print){bytes.extend(drawer_bytes(c));}
 if c.conn_type.eq_ignore_ascii_case("LAN"){
  let mut stream=TcpStream::connect_timeout(&format!("{}:{}",c.lan_host,c.lan_port).parse().map_err(|e|format!("Alamat LAN tidak valid: {e}"))?,Duration::from_secs(4)).map_err(|e|e.to_string())?;
  stream.write_all(&bytes).map_err(|e|e.to_string())?;
 }else{raw_print(&c.usb_printer,&bytes)?;}
 Ok(())
}
pub fn send_drawer(c:&AppConfig)->Result<(),String>{
 let data=drawer_bytes(c);
 if c.conn_type.eq_ignore_ascii_case("LAN"){
  let mut s=TcpStream::connect_timeout(&format!("{}:{}",c.lan_host,c.lan_port).parse().map_err(|e|e.to_string())?,Duration::from_secs(4)).map_err(|e|e.to_string())?;
  s.write_all(&data).map_err(|e|e.to_string())
 }else{raw_print(&c.usb_printer,&data)}
}
pub fn test_print()->Result<(),String>{let c=config::current();print_receipt("Item A          1x  15.000\n--------------------------------\nTOTAL               15.000","TEST PRINT POS",&c,false)}
#[tauri::command] pub fn open_drawer()->Result<(),String>{send_drawer(&config::current())}
#[tauri::command] pub fn test_print_command()->Result<(),String>{test_print()}
#[tauri::command] pub fn list_printers()->Vec<String>{
 #[cfg(windows)] { if let Ok(o)=std::process::Command::new("powershell").args(["-NoProfile","-Command","Get-Printer | Select-Object -ExpandProperty Name"]).output(){return String::from_utf8_lossy(&o.stdout).lines().map(|s|s.trim().to_string()).filter(|s|!s.is_empty()).collect()} }
 vec![]
}
