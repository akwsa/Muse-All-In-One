//! What a downloaded file is called: a name that means something is
//! kept, a meaningless one becomes `muse-<kind>-<time>`, and the
//! extension follows what is really in the file. Names come from a
//! page, so every one is made safe here first.

use url::Url;

/// The name for a finished download. `suggested` is what the page or
/// the server called it, `head` the first bytes of the file.
pub fn finished_name(
    url: &str,
    suggested: Option<&str>,
    mime: Option<&str>,
    head: &[u8],
) -> String {
    let current = suggested
        .and_then(meaningful)
        .or_else(|| {
            let url = Url::parse(url).ok()?;
            url_name(&url).and_then(|name| meaningful(&name))
        })
        .unwrap_or_else(|| "download.bin".to_string());
    let name = final_name(&current, sniff(head), &timestamp_now()).unwrap_or(current);
    // Nothing in the bytes to go by: the announced type is better
    // than no extension or a made-up one.
    match (split_name(&name), mime.and_then(extension_of)) {
        ((stem, None), Some(ext)) => format!("{stem}.{ext}"),
        ((stem, Some(old)), Some(ext)) if old == "bin" => format!("{stem}.{ext}"),
        _ => name,
    }
}

fn extension_of(mime: &str) -> Option<&'static str> {
    let mime = mime.split(';').next()?.trim().to_ascii_lowercase();
    Some(match mime.as_str() {
        "text/plain" => "txt",
        "text/csv" => "csv",
        "text/markdown" => "md",
        "text/html" => "html",
        "application/json" => "json",
        "application/pdf" => "pdf",
        "application/zip" => "zip",
        "image/svg+xml" => "svg",
        _ => return None,
    })
}

/// Decide the final filename, or `None` to keep the current one.
pub fn final_name(current: &str, kind: Option<Kind>, timestamp: &str) -> Option<String> {
    let (stem, ext) = split_name(current);
    let stem_meaningful = meaningful(current).is_some();
    match kind {
        Some(kind) => {
            let ext_ok = ext
                .as_deref()
                .is_some_and(|e| e == kind.ext || kind.aliases.contains(&e));
            if stem_meaningful && ext_ok {
                return None;
            }
            let stem = if stem_meaningful {
                stem
            } else {
                format!("muse-{}-{timestamp}", kind.category)
            };
            let ext = if ext_ok {
                ext.unwrap_or_else(|| kind.ext.to_string())
            } else {
                kind.ext.to_string()
            };
            Some(format!("{stem}.{ext}"))
        }
        None => {
            if stem_meaningful {
                None
            } else {
                // Unknown contents and a meaningless name: keep the
                // extension (often `.bin`, which is honest here) but
                // give the file a findable, dated stem.
                let ext = ext.unwrap_or_else(|| "bin".to_string());
                Some(format!("muse-download-{timestamp}.{ext}"))
            }
        }
    }
}

/// Return the sanitised name when it carries meaning, else `None`.
///
/// Generic engine fallbacks (`download`, `Unknown`, `image.png`),
/// bare hashes/UUIDs, and `download__1`-style de-duplication artefacts
/// carry no meaning and are rejected so a better name can replace them.
pub fn meaningful(raw: &str) -> Option<String> {
    // A suggested name is page-controlled input: keep only the final
    // path component so `../../x.png` can never escape the folder.
    let base = raw.rsplit(['/', '\\']).next().unwrap_or(raw);
    let name = sanitize(base);
    let (stem, _) = split_name(&name);
    if stem.is_empty() || is_generic_stem(&stem) || is_opaque_token(&stem) {
        None
    } else {
        Some(name)
    }
}

pub fn is_generic_stem(stem: &str) -> bool {
    let lower = stem.to_ascii_lowercase();
    // `download`, `download__1`, `download (2)`, `file-3`, …
    let trimmed = lower
        .trim_end_matches(|c: char| c.is_ascii_digit() || matches!(c, '_' | '-' | ' ' | '(' | ')'));
    matches!(
        trimmed,
        "download"
            | "downloads"
            | "file"
            | "files"
            | "unknown"
            | "untitled"
            | "blob"
            | "data"
            | "attachment"
            | "index"
            | "default"
            | "output"
            | "result"
            | "media"
            | "image"
            | "video"
            | "photo"
            | "picture"
            | "document"
    )
}

/// Hashes, UUIDs, and CDN object keys: long, separator-free tokens
/// with no word structure. A wrong rejection only costs the original
/// stem — the sniffed extension and a dated `muse-…` stem still apply.
pub fn is_opaque_token(stem: &str) -> bool {
    if stem.chars().all(|c| c.is_ascii_digit()) {
        return true;
    }
    let hexish = stem.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    if hexish && stem.len() >= 16 {
        return true;
    }
    stem.len() >= 24
        && !stem.contains(' ')
        && stem
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
        && stem.chars().any(|c| c.is_ascii_digit())
        && stem.chars().any(|c| c.is_ascii_alphabetic())
}

/// Best filename a URL itself offers: a `filename`-style query value
/// first (signed CDN URLs often carry the real name there), then the
/// last path segment.
pub fn url_name(url: &Url) -> Option<String> {
    for (key, value) in url.query_pairs() {
        if matches!(
            key.as_ref(),
            "filename" | "file_name" | "name" | "download" | "response-content-disposition"
        ) {
            let value = value
                .rsplit("filename=")
                .next()
                .unwrap_or(&value)
                .trim_matches('"')
                .to_string();
            if !value.is_empty() {
                return Some(value);
            }
        }
    }
    url.path_segments()
        .and_then(|mut segments| segments.next_back())
        .filter(|segment| !segment.is_empty())
        .map(percent_decode)
}

/// Make a page-supplied name safe on every OS: no separators or
/// control characters, no Windows reserved device names, no trailing
/// dots/spaces (Windows strips them and can collide names), and a
/// length cap that preserves the extension.
pub fn sanitize(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            // Bidi/format controls (U+202E & friends, zero-width,
            // BOM, soft hyphen) spoof the visible extension in
            // Explorer and the download toast; a page-supplied
            // name must not carry them.
            if c.is_control()
                || "/\\:*?\"<>|".contains(c)
                || matches!(c,
                    '\u{00ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}'
                    | '\u{2060}'..='\u{2064}' | '\u{feff}')
            {
                '_'
            } else {
                c
            }
        })
        .collect();
    let cleaned = cleaned.trim().trim_end_matches(['.', ' ']).to_string();
    let (mut stem, ext) = split_name(&cleaned);
    // Windows strips trailing dots/spaces from the stem too
    // ("CON .png" reaches the CON device, "name .png" collides with
    // "name.png"), so trim them before the reserved-name check.
    stem = stem.trim_end_matches(['.', ' ']).to_string();
    const RESERVED: [&str; 22] = [
        "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
        "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
    ];
    if RESERVED.contains(&stem.to_ascii_uppercase().as_str()) {
        stem = format!("{stem}_");
    }
    // Cap by bytes, not chars: filesystems limit a name component
    // to 255 bytes, and 180 multibyte chars can exceed that three
    // times over, failing the download outright. Keep room for the
    // extension and a " (n)" de-duplication suffix.
    let ext_bytes = ext.as_deref().map(|e| e.len() + 1).unwrap_or(0);
    let stem_budget = 200usize.saturating_sub(ext_bytes);
    if stem.len() > stem_budget {
        let mut cut = stem_budget;
        while cut > 0 && !stem.is_char_boundary(cut) {
            cut -= 1;
        }
        stem.truncate(cut);
        stem = stem.trim_end_matches(['.', ' ']).to_string();
    }
    match ext {
        Some(ext) if !stem.is_empty() => format!("{stem}.{ext}"),
        _ => stem,
    }
}

/// Split `name.ext` into (`name`, Some(`ext` lowercased)). A leading
/// dot (`.gitignore`) is part of the stem, not an extension.
pub fn split_name(name: &str) -> (String, Option<String>) {
    match name.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() && ext.len() <= 10 => {
            (stem.to_string(), Some(ext.to_ascii_lowercase()))
        }
        _ => (name.to_string(), None),
    }
}

pub fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let Ok(hex) = std::str::from_utf8(&bytes[i + 1..i + 3]) {
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    out.push(byte);
                    i += 3;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind {
    pub ext: &'static str,
    pub category: &'static str,
    /// Extensions that already describe this content correctly.
    pub aliases: &'static [&'static str],
}

pub const fn kind(
    ext: &'static str,
    category: &'static str,
    aliases: &'static [&'static str],
) -> Kind {
    Kind {
        ext,
        category,
        aliases,
    }
}

/// Identify content by magic bytes. Executables and scripts are
/// deliberately absent: renaming a mystery download to `.exe` would
/// make it one double-click from running, so unknown binaries stay
/// `.bin` exactly as the browser left them.
pub fn sniff(head: &[u8]) -> Option<Kind> {
    let starts = |magic: &[u8]| head.starts_with(magic);
    let at = |offset: usize, magic: &[u8]| {
        head.get(offset..offset + magic.len())
            .is_some_and(|s| s == magic)
    };

    if starts(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some(kind("png", "image", &[]));
    }
    if starts(&[0xFF, 0xD8, 0xFF]) {
        return Some(kind("jpg", "image", &["jpeg", "jfif"]));
    }
    if starts(b"GIF87a") || starts(b"GIF89a") {
        return Some(kind("gif", "image", &[]));
    }
    if starts(b"RIFF") {
        if at(8, b"WEBP") {
            return Some(kind("webp", "image", &[]));
        }
        if at(8, b"WAVE") {
            return Some(kind("wav", "audio", &["wave"]));
        }
        if at(8, b"AVI ") {
            return Some(kind("avi", "video", &[]));
        }
    }
    if at(4, b"ftyp") {
        // ISO-BMFF brand decides between image, video, and audio.
        let brand = head.get(8..12)?;
        return Some(match brand {
            b"avif" | b"avis" => kind("avif", "image", &[]),
            b"heic" | b"heix" | b"hevc" | b"mif1" | b"msf1" => kind("heic", "image", &["heif"]),
            b"qt  " => kind("mov", "video", &["qt"]),
            b"M4A " | b"M4B " | b"M4P " => kind("m4a", "audio", &["m4b"]),
            b"3gp4" | b"3gp5" | b"3gpp" => kind("3gp", "video", &[]),
            _ => kind("mp4", "video", &["m4v"]),
        });
    }
    if starts(&[0x1A, 0x45, 0xDF, 0xA3]) {
        // EBML: WebM and Matroska share the header; the DocType
        // string in the first kilobytes tells them apart.
        let is_webm = head.windows(4).any(|w| w == b"webm");
        return Some(if is_webm {
            kind("webm", "video", &[])
        } else {
            kind("mkv", "video", &["mka", "mks"])
        });
    }
    if starts(b"ID3") || starts(&[0xFF, 0xFB]) || starts(&[0xFF, 0xF3]) || starts(&[0xFF, 0xF2]) {
        return Some(kind("mp3", "audio", &[]));
    }
    if starts(b"OggS") {
        return Some(kind("ogg", "audio", &["oga", "ogv", "opus"]));
    }
    if starts(b"fLaC") {
        return Some(kind("flac", "audio", &[]));
    }
    if starts(b"%PDF-") {
        return Some(kind("pdf", "document", &[]));
    }
    if starts(&[b'P', b'K', 0x03, 0x04]) {
        // Office documents, e-books, and app packages are ZIP
        // containers; their own extensions already describe them.
        return Some(kind(
            "zip",
            "archive",
            &[
                "docx", "xlsx", "pptx", "odt", "ods", "odp", "epub", "jar", "apk",
            ],
        ));
    }
    if starts(&[0x1F, 0x8B]) {
        return Some(kind("gz", "archive", &["gzip", "tgz"]));
    }
    if starts(b"Rar!") {
        return Some(kind("rar", "archive", &[]));
    }
    if starts(&[0x37, 0x7A, 0xBC, 0xAF, 0x27, 0x1C]) {
        return Some(kind("7z", "archive", &[]));
    }
    if starts(&[0x49, 0x49, 0x2A, 0x00]) || starts(&[0x4D, 0x4D, 0x00, 0x2A]) {
        return Some(kind("tif", "image", &["tiff"]));
    }
    if starts(&[0x00, 0x00, 0x01, 0x00]) {
        return Some(kind("ico", "image", &[]));
    }
    // BMP's two-byte magic is weak; the reserved header bytes must
    // also be zero before trusting it.
    if starts(b"BM") && head.len() >= 26 && head[6..10] == [0, 0, 0, 0] {
        return Some(kind("bmp", "image", &[]));
    }
    // Text formats with an unambiguous opener: HTML artifacts and
    // JSON exports. Plain text/CSV have no magic; their suggested
    // extension is kept instead of guessing.
    let text = head
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .map(|i| &head[i..])
        .unwrap_or(&[]);
    let lower: Vec<u8> = text
        .iter()
        .take(15)
        .map(|b| b.to_ascii_lowercase())
        .collect();
    if lower.starts_with(b"<!doctype html") || lower.starts_with(b"<html") {
        return Some(kind("html", "document", &["htm"]));
    }
    // SVG is XML text: "<svg ...>" directly, or an XML declaration
    // followed by an <svg> root within the head. Muse artifacts are
    // often SVG; without this they landed as muse-download-*.bin.
    if lower.starts_with(b"<svg")
        || (lower.starts_with(b"<?xml")
            && text
                .windows(4)
                .take(4096)
                .any(|w| w.eq_ignore_ascii_case(b"<svg")))
    {
        return Some(kind("svg", "image", &[]));
    }
    if text.starts_with(b"{") || text.starts_with(b"[") {
        // Only call it JSON when the head also closes like JSON or
        // carries a quoted key; a lone brace in prose stays unknown.
        if head.windows(2).any(|w| w == b"\":" || w == b"\",")
            || head.contains(&b'}')
            || head.contains(&b']')
        {
            return Some(kind("json", "document", &[]));
        }
    }
    None
}

/// `YYYYMMDD-HHMMSS` in UTC. UTC keeps this dependency-free; the name
/// only needs to be sortable and collision-resistant, and
/// `unique_path` resolves same-second collisions.
pub fn timestamp_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_timestamp(secs)
}

pub fn format_timestamp(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let day_secs = secs % 86_400;
    // Civil-from-days (Howard Hinnant's algorithm), proleptic Gregorian.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}{m:02}{d:02}-{:02}{:02}{:02}",
        day_secs / 3600,
        (day_secs % 3600) / 60,
        day_secs % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finished_download_gets_a_name_that_fits() {
        let png = b"\x89PNG\r\n\x1a\n";
        let name =
            |url: &str, suggested, mime, head: &[u8]| finished_name(url, suggested, mime, head);
        let cdn = "https://cdn.muse.ai/x/download";
        assert_eq!(name(cdn, Some("kucing.jpg"), None, png), "kucing.png");
        assert!(name(cdn, None, None, png).starts_with("muse-image-"));
        assert_eq!(
            name("https://muse.ai/f/laporan.csv", None, None, b"a,b"),
            "laporan.csv"
        );
        assert!(name(cdn, None, Some("text/csv; charset=utf-8"), b"a,b").ends_with(".csv"));
        assert_eq!(
            name(cdn, Some("../../catatan"), Some("text/plain"), b"a"),
            "catatan.txt"
        );
    }
}
