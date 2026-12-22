//! Spooler RAW, LAN 9100, dan cetak halaman GDI (port dari uPagePrint.pas).
use crate::config::{b, n, s, Cfg};
use std::{io::{Error, Write}, mem::zeroed, net::{TcpStream, ToSocketAddrs}, ptr::{null, null_mut}, time::Duration};
use windows_sys::Win32::{Graphics::{Gdi::*, Printing::*}, Storage::Xps::*};

fn w(t: &str) -> Vec<u16> { t.encode_utf16().chain([0]).collect() }
unsafe fn from_w(p: *const u16) -> String {
    let len = (0..).take_while(|&i| *p.add(i) != 0).count();
    String::from_utf16_lossy(std::slice::from_raw_parts(p, len))
}
fn os(what: &str) -> String { format!("{what}: {}", Error::last_os_error()) }

pub fn list() -> Vec<String> {
    unsafe {
        let (mut need, mut count) = (0u32, 0u32);
        EnumPrintersW(2 | 4, null(), 4, null_mut(), 0, &mut need, &mut count);
        if need == 0 { return vec![]; }
        let mut buf = vec![0u64; need as usize / 8 + 1];
        if EnumPrintersW(2 | 4, null(), 4, buf.as_mut_ptr().cast(), need, &mut need, &mut count) == 0 { return vec![]; }
        std::slice::from_raw_parts(buf.as_ptr() as *const PRINTER_INFO_4W, count as usize).iter().map(|p| from_w(p.pPrinterName)).collect()
    }
}
pub fn usb(name: &str, data: &[u8]) -> Result<(), String> {
    if name.trim().is_empty() { return Err("Nama printer USB kosong".into()); }
    unsafe {
        let (wn, mut doc_name, mut raw) = (w(name), w("TelokaPrintBridge RAW"), w("RAW"));
        let mut h = zeroed();
        if OpenPrinterW(wn.as_ptr(), &mut h, null()) == 0 { return Err(os(&format!("Gagal membuka printer \"{name}\""))); }
        let doc = DOC_INFO_1W { pDocName: doc_name.as_mut_ptr(), pOutputFile: null_mut(), pDatatype: raw.as_mut_ptr() };
        let mut result = Err(os("StartDocPrinter gagal"));
        if StartDocPrinterW(h, 1, &doc) != 0 {
            let mut done = 0u32;
            result = if StartPagePrinter(h) != 0 && WritePrinter(h, data.as_ptr().cast(), data.len() as u32, &mut done) != 0 && done as usize == data.len() {
                Ok(())
            } else { Err(os("Gagal menulis data ke printer USB")) };
            EndPagePrinter(h);
            EndDocPrinter(h);
        } else { result = result.map_err(|_: String| os("StartDocPrinter gagal")); }
        ClosePrinter(h);
        result
    }
}
/// Err(true, ..) berarti sudah tersambung: jangan pindah printer agar tidak cetak dobel.
pub fn lan(host: &str, port: u16, data: &[u8]) -> Result<(), (bool, String)> {
    let addr = (host, port).to_socket_addrs().ok().and_then(|mut a| a.find(|x| x.is_ipv4())).ok_or((false, format!("Alamat printer LAN tidak valid: {host}")))?;
    let mut t = TcpStream::connect_timeout(&addr, Duration::from_secs(4)).map_err(|_| (false, format!("Printer LAN {host}:{port} tidak merespons")))?;
    t.set_write_timeout(Some(Duration::from_secs(5))).ok();
    t.write_all(data).map_err(|e| (true, format!("Koneksi ke {host}:{port} terputus: {e}")))?;
    t.shutdown(std::net::Shutdown::Write).ok();
    std::thread::sleep(Duration::from_millis(150));
    Ok(())
}
pub fn page(c: &Cfg, title: &str, text: &str, copies: i64) -> Result<(), String> {
    unsafe {
        let mut name = s(c, "invPrinter").to_string();
        if name.is_empty() {
            let mut buf = [0u16; 512];
            let mut len = 512u32;
            if GetDefaultPrinterW(buf.as_mut_ptr(), &mut len) != 0 { name = from_w(buf.as_ptr()); }
        }
        if name.is_empty() { return Err("Printer faktur belum dipilih dan tidak ada printer default Windows".into()); }
        let wn = w(&name);
        let mut h = zeroed();
        if OpenPrinterW(wn.as_ptr(), &mut h, null()) == 0 { return Err(os("Gagal membuka printer")); }
        let size = DocumentPropertiesW(null_mut(), h, wn.as_ptr(), null_mut(), null(), 0);
        let mut buf = vec![0u64; size.max(0) as usize / 8 + 1];
        let dm = buf.as_mut_ptr() as *mut DEVMODEW;
        if size <= 0 || DocumentPropertiesW(null_mut(), h, wn.as_ptr(), dm, null(), 2) != 1 {
            ClosePrinter(h);
            return Err("Gagal membaca pengaturan driver printer".into());
        }
        let paper: i16 = match s(c, "paper") { "A4" => 9, "A5" => 11, "LETTER" => 1, "LEGAL" => 5, "F4" => 14, _ => 256 };
        (*dm).dmFields |= 1 | 2;
        (*dm).Anonymous1.Anonymous1.dmOrientation = if b(c, "landscape") { 2 } else { 1 };
        (*dm).Anonymous1.Anonymous1.dmPaperSize = paper;
        if paper == 256 {
            (*dm).dmFields |= 4 | 8;
            (*dm).Anonymous1.Anonymous1.dmPaperWidth = (n(c, "paperWidthMm") * 10) as i16;
            (*dm).Anonymous1.Anonymous1.dmPaperLength = (n(c, "paperHeightMm") * 10) as i16;
        }
        DocumentPropertiesW(null_mut(), h, wn.as_ptr(), dm, dm, 8 | 2);
        ClosePrinter(h);
        let driver = w("WINSPOOL");
        let dc = CreateDCW(driver.as_ptr(), wn.as_ptr(), null(), dm);
        if dc.is_null() { return Err(os("Gagal membuat konteks cetak")); }
        let cap = |i: i32| GetDeviceCaps(dc, i as _) as i64;
        let (dx, dy) = (cap(88), cap(90));
        let face = w(s(c, "font"));
        let font = CreateFontW(-((n(c, "fontSize") * dy / 72) as i32), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 0, 49, face.as_ptr());
        let old = SelectObject(dc, font);
        let mut tm: TEXTMETRICW = zeroed();
        GetTextMetricsW(dc, &mut tm);
        let (cw, lh) = ((tm.tmAveCharWidth as i64).max(1), ((tm.tmHeight + tm.tmExternalLeading) as i64).max(1));
        let (mx, my) = (n(c, "margin") * 10 * dx / 254, n(c, "margin") * 10 * dy / 254);
        let (x0, y0) = ((mx - cap(112)).max(0), (my - cap(113)).max(0));
        let cols = ((cap(110) - 2 * mx).min(cap(8) - x0) / cw).max(10);
        let per = (((cap(111) - 2 * my).min(cap(10) - y0) / lh) - 1).max(5) as usize;
        let mut lines = crate::escpos::wrap(&text.replace('\t', "    "), cols as usize);
        if lines.is_empty() { lines.push(String::new()); }
        let pages: Vec<_> = lines.chunks(per).collect();
        let out = |x: i64, y: i64, t: &str| { let u = w(t); TextOutW(dc, x as i32, y as i32, u.as_ptr(), u.len() as i32 - 1); };
        let title = w(title);
        let mut result = Ok(());
        'all: for _ in 0..copies {
            let mut info: DOCINFOW = zeroed();
            info.cbSize = std::mem::size_of::<DOCINFOW>() as i32;
            info.lpszDocName = title.as_ptr();
            if StartDocW(dc, &info) <= 0 { result = Err(os("StartDoc gagal")); break; }
            for (p, page) in pages.iter().enumerate() {
                if StartPage(dc) <= 0 { result = Err(os("StartPage gagal")); AbortDoc(dc); break 'all; }
                SelectObject(dc, font);
                for (i, line) in page.iter().enumerate() { out(x0, y0 + i as i64 * lh, line); }
                if pages.len() > 1 {
                    let foot = format!("Hal. {}/{}", p + 1, pages.len());
                    out(x0 + (cols - foot.len() as i64) * cw, y0 + per as i64 * lh, &foot);
                }
                EndPage(dc);
            }
            EndDoc(dc);
        }
        SelectObject(dc, old);
        DeleteObject(font);
        DeleteDC(dc);
        result
    }
}
