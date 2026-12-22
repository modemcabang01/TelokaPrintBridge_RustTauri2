//! Pembentuk data ESC/POS dan ESC/P (port dari uEscPos.pas).
pub fn fold(s: &str) -> String {
    s.replace("\r\n", "\n").replace('\r', "\n").chars().map(|c| match c {
        c if c.is_ascii() => c.to_string(),
        '\u{a0}' => " ".into(), '©' => "(c)".into(), '°' => "o".into(), '·' => ".".into(),
        'À'..='Å' => "A".into(), 'Æ' => "AE".into(), 'Ç' => "C".into(), 'È'..='Ë' => "E".into(),
        'Ì'..='Ï' => "I".into(), 'Ð' => "D".into(), 'Ñ' => "N".into(), 'Ò'..='Ö' | 'Ø' => "O".into(),
        '×' => "x".into(), 'Ù'..='Ü' => "U".into(), 'Ý' => "Y".into(), 'ß' => "ss".into(),
        'à'..='å' => "a".into(), 'æ' => "ae".into(), 'ç' => "c".into(), 'è'..='ë' => "e".into(),
        'ì'..='ï' => "i".into(), 'ñ' => "n".into(), 'ò'..='ö' | 'ø' => "o".into(), '÷' => "/".into(),
        'ù'..='ü' => "u".into(), 'ý' | 'ÿ' => "y".into(), '‘' | '’' => "'".into(),
        '“' | '”' => "\"".into(), '–' | '—' => "-".into(), '•' => "*".into(), '…' => "...".into(),
        '€' => "EUR".into(), _ => "?".into(),
    }).collect()
}
pub fn wrap(text: &str, cols: usize) -> Vec<String> {
    let mut out = vec![];
    for line in text.lines() {
        let c: Vec<char> = line.chars().collect();
        if c.is_empty() { out.push(String::new()); }
        out.extend(c.chunks(cols.max(1)).map(|x| x.iter().collect::<String>()));
    }
    out
}
pub fn drawer(pin: i64, on: i64, off: i64) -> Vec<u8> { vec![27, 112, (pin == 5) as u8, on as u8, off as u8] }
pub fn receipt(store: &str, body: &str, dot: bool, cols: usize, cut: bool, paper: i64) -> Vec<u8> {
    let mut d = vec![27, 64];
    if dot { d.extend([27, 77, 0]); }
    d.extend([27, 97, 1]);
    d.extend(fold(store).bytes());
    d.extend([10, 10, 27, 97, 0]);
    d.extend(wrap(&fold(body), cols).join("\n").bytes());
    if dot {
        d.extend([10, 27, 100, 4]);
        if cut { d.extend([27, 109]); }
    } else {
        d.extend([10, 10, 10]);
        if cut && paper == 80 { d.extend([29, 86, 66, 0]); }
    }
    d
}
pub fn columns(pitch: i64) -> i64 { match pitch { 12 => 96, 17 => 136, _ => 80 } }
#[allow(clippy::too_many_arguments)]
pub fn escp(body: &str, pitch: i64, nlq: bool, spacing: i64, page: i64, margin: i64, ff: bool, copies: i64) -> Vec<u8> {
    let mut d = vec![27, 64, 27, 120, nlq as u8];
    match pitch { 12 => d.extend([27, 77]), 17 => d.extend([27, 80, 15]), _ => d.extend([27, 80]) }
    d.extend([27, if spacing == 8 { 48 } else { 50 }]);
    if page > 0 { d.extend([27, 67, page as u8]); }
    if margin > 0 { d.extend([27, 108, margin as u8]); }
    let mut lines = wrap(&fold(body), (columns(pitch) - margin).max(10) as usize);
    if lines.is_empty() { lines.push(String::new()); }
    let pages: Vec<_> = lines.chunks(if page > 0 { page as usize } else { lines.len() }).collect();
    for c in 0..copies {
        for (i, p) in pages.iter().enumerate() {
            d.extend(p.join("\r\n").bytes());
            let last = c == copies - 1 && i == pages.len() - 1;
            if !last || ff { d.push(12) } else { d.extend([13, 10]) }
        }
    }
    d
}
