//! Files pasted into Quick AI's composer: what was pasted becomes an [`Attachment`], Rycast's own
//! copy of it, and goes to OpenCode inline with the question (`Prompt.files` in OpenCode's
//! `packages/schema/src/prompt.ts`: base64 `data`, `mime`, `source: inline`, `name`).
//!
//! Any file attaches. Pictures are scaled down first when they are large (a Retina screenshot
//! is 5 MB and thousands of pixels wide; models look at about 1,600 px at most), so a question
//! stays small. OpenCode decides what reaches the model: pictures, PDFs and text go in as they
//! are, and a type the model can't take comes back as a note it tells the user about
//! (`packages/core/src/session/model-request.ts` `unsupportedMedia`).
//!
//! Blocking file and image work: callers run it off the UI thread.

use std::path::{Path, PathBuf};

use crate::chat::Attachment;

/// What a paste brought.
pub enum Incoming {
    /// A file copied in Finder.
    File(PathBuf),
    /// A picture pasted from the clipboard, encoded (PNG).
    Image(Vec<u8>),
}

/// The largest file that attaches (after a picture is scaled down).
pub const MAX_BYTES: u64 = 20 * 1024 * 1024;

/// A picture's longest side after scaling down: Anthropic's guidance for images (larger ones
/// are scaled down by the API anyway, after costing the upload).
const MAX_SIDE: u32 = 1568;

/// Where attachments are kept: `<data>/ai/attachments/`.
pub fn root(data: &Path) -> PathBuf {
    data.join("ai").join("attachments")
}

/// Makes Rycast's copy of what was pasted, in a folder of its own under `root` named `key`
/// (unique for the run), and says what it is. The error is a sentence for a toast.
pub fn prepare(root: &Path, key: &str, incoming: Incoming) -> Result<Attachment, String> {
    let (name, bytes) = match incoming {
        Incoming::Image(bytes) => ("Image.png".to_owned(), bytes),
        Incoming::File(path) => {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "File".into());
            let meta = std::fs::metadata(&path).map_err(|e| format!("Couldn't read {name}: {e}"))?;
            if meta.is_dir() {
                return Err(format!("{name} is a folder: only files attach"));
            }
            // A big picture may still fit once scaled down; anything else this big won't.
            if meta.len() > MAX_BYTES && mime_of(&name, &[]).is_none_or(|m| !m.starts_with("image/")) {
                return Err(format!("{name} is too big to attach (the limit is {} MB)", MAX_BYTES / 1024 / 1024));
            }
            (name.clone(), std::fs::read(&path).map_err(|e| format!("Couldn't read {name}: {e}"))?)
        }
    };
    let (name, bytes, mime) = shrink(name, bytes);
    if bytes.len() as u64 > MAX_BYTES {
        return Err(format!("{name} is too big to attach (the limit is {} MB)", MAX_BYTES / 1024 / 1024));
    }
    let dir = root.join(key);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn't keep {name}: {e}"))?;
    let path = dir.join(&name);
    std::fs::write(&path, &bytes).map_err(|e| format!("Couldn't keep {name}: {e}"))?;
    Ok(Attachment { path, name, mime })
}

/// The bytes to send and their type. A picture Rycast can read that is too large, or that
/// isn't a type models take, is redrawn: as JPEG when it was one (a photo), else PNG
/// (a screenshot). Anything else goes as it is.
fn shrink(name: String, bytes: Vec<u8>) -> (String, Vec<u8>, String) {
    let format = image::guess_format(&bytes).ok();
    let mime = mime_of(&name, &bytes).unwrap_or_else(|| "application/octet-stream".into());
    let Some(format) = format else { return (name, bytes, mime) };
    let sendable = matches!(format, image::ImageFormat::Png | image::ImageFormat::Jpeg | image::ImageFormat::Gif | image::ImageFormat::WebP);
    let Ok(picture) = image::load_from_memory_with_format(&bytes, format) else { return (name, bytes, mime) };
    let big = picture.width().max(picture.height()) > MAX_SIDE;
    if sendable && !big {
        return (name, bytes, mime);
    }
    let picture = if big { picture.resize(MAX_SIDE, MAX_SIDE, image::imageops::FilterType::Triangle) } else { picture };
    let (out_format, ext, out_mime) = match format {
        image::ImageFormat::Jpeg => (image::ImageFormat::Jpeg, "jpg", "image/jpeg"),
        _ => (image::ImageFormat::Png, "png", "image/png"),
    };
    let mut out = std::io::Cursor::new(Vec::new());
    // JPEG has no alpha: flatten a photo to RGB first.
    let written = match out_format {
        image::ImageFormat::Jpeg => image::DynamicImage::ImageRgb8(picture.to_rgb8()).write_to(&mut out, out_format),
        _ => picture.write_to(&mut out, out_format),
    };
    match written {
        Ok(()) => {
            let stem = Path::new(&name).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "Image".into());
            (format!("{stem}.{ext}"), out.into_inner(), out_mime.into())
        }
        Err(_) => (name, bytes, mime),
    }
}

/// A file's type from its name, then its first bytes: `None` when neither says.
fn mime_of(name: &str, bytes: &[u8]) -> Option<String> {
    let ext = Path::new(name).extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    let by_name = match ext.as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        "heic" => Some("image/heic"),
        "heif" => Some("image/heif"),
        "tif" | "tiff" => Some("image/tiff"),
        "bmp" => Some("image/bmp"),
        "svg" => Some("image/svg+xml"),
        "pdf" => Some("application/pdf"),
        "json" => Some("application/json"),
        "csv" => Some("text/csv"),
        "md" | "markdown" => Some("text/markdown"),
        "html" | "htm" => Some("text/html"),
        "mp3" => Some("audio/mpeg"),
        "wav" => Some("audio/wav"),
        "m4a" => Some("audio/mp4"),
        "mp4" => Some("video/mp4"),
        "mov" => Some("video/quicktime"),
        _ => None,
    };
    if let Some(m) = by_name {
        return Some(m.into());
    }
    if let Ok(format) = image::guess_format(bytes) {
        return Some(format.to_mime_type().into());
    }
    if bytes.starts_with(b"%PDF-") {
        return Some("application/pdf".into());
    }
    // Text: valid UTF-8 (a cut at the end of the sample is fine) with no NUL bytes.
    let head = &bytes[..bytes.len().min(8192)];
    let text = match std::str::from_utf8(head) {
        Ok(_) => true,
        Err(e) => e.error_len().is_none(),
    };
    (!bytes.is_empty() && text && !head.contains(&0)).then(|| "text/plain".into())
}

/// The attachment as OpenCode's prompt takes it (`Prompt.FileAttachment`).
pub fn wire(a: &Attachment) -> Result<serde_json::Value, String> {
    let bytes = std::fs::read(&a.path).map_err(|e| format!("Couldn't read {}: {e}", a.name))?;
    Ok(serde_json::json!({ "data": base64(&bytes), "mime": a.mime, "source": { "type": "inline" }, "name": a.name }))
}

/// Deletes Rycast's copy (and its folder), when it is one of Rycast's.
pub fn remove(root: &Path, a: &Attachment) {
    if let Some(dir) = a.path.parent()
        && dir.parent() == Some(root)
    {
        std::fs::remove_dir_all(dir).ok();
    }
}

/// Standard base64 with padding (OpenCode checks for the canonical form).
fn base64(bytes: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16) | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8) | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(ABC[(n >> 18) as usize & 63] as char);
        out.push(ABC[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { ABC[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { ABC[n as usize & 63] as char } else { '=' });
    }
    out
}
