/// Rectangle en pixels physiques.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// Pilule en veille : une bande de 2 px en haut de l'écran, que le curseur touche pour la réveiller.
pub fn pill_rect(monitor: Rect, scale: f64, content_width_logical: f64, asleep: bool) -> Rect {
    let w = (content_width_logical.clamp(160.0, 640.0) * scale).round() as u32;
    let h = ((if asleep { 2.0 } else { 48.0 }) * scale).round().max(1.0) as u32;
    Rect { x: monitor.x + (monitor.w as i32 - w as i32) / 2, y: monitor.y, w, h }
}

/// Le point (pixels physiques) est-il sur cet écran ? Bords droit et bas exclus, comme Windows.
pub fn contains(r: Rect, (x, y): (i32, i32)) -> bool {
    x >= r.x && y >= r.y && (x as i64) < r.x as i64 + r.w as i64 && (y as i64) < r.y as i64 + r.h as i64
}

/// Écran de la pilule : le principal, sauf si `dodge` et qu'une appli plein écran l'occupe ; alors le premier
/// autre écran (le principal si aucun autre). `monitors` contient le principal.
pub fn pill_monitor(primary: Rect, monitors: &[Rect], fullscreen: Option<Rect>, dodge: bool) -> Rect {
    match fullscreen {
        Some(fs) if dodge && fs == primary => monitors.iter().copied().find(|m| *m != primary).unwrap_or(primary),
        _ => primary,
    }
}

pub fn panel_rect(monitor: Rect) -> Rect {
    monitor
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pill_centree_en_haut_a_100_pourcent() {
        let m = Rect { x: 0, y: 0, w: 2560, h: 1440 };
        assert_eq!(pill_rect(m, 1.0, 400.0, false), Rect { x: 1080, y: 0, w: 400, h: 48 });
    }
    #[test]
    fn pill_a_150_pourcent_sur_ecran_decale() {
        let m = Rect { x: -1920, y: 0, w: 1920, h: 1080 };
        assert_eq!(pill_rect(m, 1.5, 400.0, false), Rect { x: -1920 + 660, y: 0, w: 600, h: 72 });
    }
    #[test]
    fn pill_largeur_bornee() {
        let m = Rect { x: 0, y: 0, w: 2560, h: 1440 };
        assert_eq!(pill_rect(m, 1.0, 5000.0, false).w, 640);
        assert_eq!(pill_rect(m, 1.0, 10.0, false).w, 160);
    }
    #[test]
    fn pill_en_veille_bande_fine_en_haut() {
        let m = Rect { x: 0, y: 0, w: 2560, h: 1440 };
        assert_eq!(pill_rect(m, 1.5, 400.0, true), Rect { x: 980, y: 0, w: 600, h: 3 });
    }
    #[test]
    fn point_sur_l_ecran_ou_a_cote() {
        let m = Rect { x: 0, y: 0, w: 2560, h: 1440 };
        assert!(contains(m, (0, 0)) && contains(m, (2559, 1439)));
        assert!(!contains(m, (2560, 10)) && !contains(m, (-1920, 300)) && !contains(m, (100, 1440)));
    }
    #[test]
    fn pilule_esquive_le_plein_ecran() {
        let (a, b) = (Rect { x: 0, y: 0, w: 2560, h: 1440 }, Rect { x: 2560, y: 0, w: 1920, h: 1080 });
        assert_eq!(pill_monitor(a, &[a, b], Some(a), true), b);
        assert_eq!(pill_monitor(a, &[a, b], Some(a), false), a, "option désactivée");
        assert_eq!(pill_monitor(a, &[a, b], Some(b), true), a, "plein écran ailleurs");
        assert_eq!(pill_monitor(a, &[a, b], None, true), a);
        assert_eq!(pill_monitor(a, &[a], Some(a), true), a, "un seul écran");
    }
    #[test]
    fn panel_couvre_l_ecran() {
        let m = Rect { x: -1920, y: 0, w: 1920, h: 1080 };
        assert_eq!(panel_rect(m), m);
    }
}
