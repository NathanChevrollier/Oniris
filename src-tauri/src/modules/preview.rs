//! Aperçu d'un fichier dans la barre (Maj+Espace) : lecture bornée, jamais plus de quelques Mo en mémoire.
use base64::Engine;
use serde::Serialize;
use std::io::Read;
use std::path::Path;

/// Image affichée telle quelle au-delà de laquelle on ne montre que les métadonnées.
const MAX_IMAGE: u64 = 5 * 1024 * 1024;
/// Octets lus pour un texte (200 lignes tiennent largement dedans).
const MAX_TEXT: u64 = 64 * 1024;
const MAX_LINES: usize = 200;

#[derive(Debug, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Body {
    Image { src: String },
    Text { text: String, truncated: bool },
    Meta,
}

#[derive(Debug, Serialize)]
pub struct Preview {
    size: u64,
    /// Dernière modification, ms depuis 1970.
    modified: Option<u64>,
    #[serde(flatten)]
    body: Body,
}

fn mime(ext: &str) -> Option<&'static str> {
    Some(match ext {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "ico" => "image/x-icon",
        "svg" => "image/svg+xml", // en <img> : aucun script ne s'exécute
        _ => return None,
    })
}

/// Refuse tout ce qui n'est pas un fichier ordinaire (dossier, périphérique, chemin relatif).
pub(crate) fn preview(path: &str) -> Result<Preview, String> {
    let p = Path::new(path);
    if !p.is_absolute() {
        return Err("chemin invalide".into());
    }
    let md = std::fs::metadata(p).map_err(|_| "fichier introuvable".to_string())?;
    if !md.is_file() {
        return Err("ce n'est pas un fichier".into());
    }
    let size = md.len();
    let modified = md.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64);
    let ext = p.extension().and_then(|e| e.to_str()).unwrap_or_default().to_lowercase();
    let f = std::fs::File::open(p).map_err(|_| "lecture impossible".to_string())?;
    let body = if let Some(m) = mime(&ext).filter(|_| size <= MAX_IMAGE) {
        let mut buf = Vec::new();
        f.take(MAX_IMAGE).read_to_end(&mut buf).map_err(|_| "lecture impossible".to_string())?;
        Body::Image { src: format!("data:{m};base64,{}", base64::engine::general_purpose::STANDARD.encode(buf)) }
    } else {
        let mut buf = Vec::new();
        f.take(MAX_TEXT).read_to_end(&mut buf).map_err(|_| "lecture impossible".to_string())?;
        // Un octet nul : binaire (PDF, exécutable, archive…), métadonnées seulement.
        if buf.is_empty() || buf.contains(&0) {
            Body::Meta
        } else {
            let all = String::from_utf8_lossy(&buf);
            let lines: Vec<&str> = all.lines().collect();
            let truncated = size > MAX_TEXT || lines.len() > MAX_LINES;
            Body::Text { text: lines[..lines.len().min(MAX_LINES)].join("\n"), truncated }
        }
    };
    Ok(Preview { size, modified, body })
}

#[tauri::command(async)]
pub fn search_preview(path: String) -> Result<Preview, String> {
    preview(&path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn file(dir: &Path, name: &str, bytes: &[u8]) -> String {
        let p = dir.join(name);
        std::fs::File::create(&p).unwrap().write_all(bytes).unwrap();
        p.to_string_lossy().into_owned()
    }

    #[test]
    fn texte_borne_image_binaire_et_chemins_refuses() {
        let d = tempfile::tempdir().unwrap();
        let long = "ligne\n".repeat(500);
        let Body::Text { text, truncated } = preview(&file(d.path(), "a.rs", long.as_bytes())).unwrap().body else { panic!() };
        assert_eq!(text.lines().count(), 200);
        assert!(truncated);
        let Body::Text { truncated, .. } = preview(&file(d.path(), "b.txt", b"salut\n")).unwrap().body else { panic!() };
        assert!(!truncated);
        let Body::Image { src } = preview(&file(d.path(), "c.png", b"\x89PNG")).unwrap().body else { panic!() };
        assert!(src.starts_with("data:image/png;base64,"));
        assert_eq!(preview(&file(d.path(), "d.pdf", b"%PDF\0\x01")).unwrap().body, Body::Meta);
        // Énorme texte : seuls 64 Ko sont lus.
        let big = file(d.path(), "e.log", &vec![b'x'; 300_000]);
        let Body::Text { text, truncated } = preview(&big).unwrap().body else { panic!() };
        assert!(truncated && text.len() <= 64 * 1024);
        assert!(preview(d.path().to_str().unwrap()).is_err(), "dossier");
        assert!(preview("relatif.txt").is_err());
        assert!(preview(&d.path().join("absent").to_string_lossy()).is_err());
    }
}
