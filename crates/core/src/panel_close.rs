//! Quand le panneau se replie : décision pure, sans fenêtre. Échap, raccourci et poignée ferment toujours
//! (ils ne passent pas par ici) ; la punaise « Garder ouvert » l'emporte sur tout le reste.

use crate::Settings;

/// Ce qui vient de se passer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseEvent {
    /// Le panneau a perdu le focus ; `other_screen` : le curseur est sur un autre écran que le sien.
    Blur { other_screen: bool },
    /// Appli, fichier ou site lancé depuis Oniris.
    Launch,
    /// Commande directe ou contrôle rapide.
    Quick,
    /// IRIS a lancé une appli ou déplacé une fenêtre.
    Iris,
}

pub fn should_close(s: &Settings, pinned: bool, ev: CloseEvent) -> bool {
    !pinned
        && match ev {
            CloseEvent::Blur { other_screen: false } => s.panel_close_blur,
            CloseEvent::Blur { other_screen: true } => s.panel_close_other_screen,
            CloseEvent::Launch => s.panel_close_launch,
            CloseEvent::Quick => s.panel_close_quick,
            CloseEvent::Iris => s.panel_close_iris,
        }
}

#[cfg(test)]
mod tests {
    use super::*;
    use CloseEvent::*;

    fn only(f: impl Fn(&mut Settings)) -> Settings {
        let mut s = Settings::default();
        (s.panel_close_blur, s.panel_close_other_screen, s.panel_close_launch, s.panel_close_quick, s.panel_close_iris) = (false, false, false, false, false);
        f(&mut s);
        s
    }

    #[test]
    fn chaque_regle_commande_son_evenement() {
        assert!(should_close(&only(|s| s.panel_close_blur = true), false, Blur { other_screen: false }));
        assert!(!should_close(&only(|s| s.panel_close_blur = true), false, Blur { other_screen: true }));
        assert!(should_close(&only(|s| s.panel_close_other_screen = true), false, Blur { other_screen: true }));
        assert!(!should_close(&only(|s| s.panel_close_other_screen = true), false, Blur { other_screen: false }));
        assert!(should_close(&only(|s| s.panel_close_launch = true), false, Launch));
        assert!(should_close(&only(|s| s.panel_close_quick = true), false, Quick));
        assert!(should_close(&only(|s| s.panel_close_iris = true), false, Iris));
        for ev in [Blur { other_screen: false }, Blur { other_screen: true }, Launch, Quick, Iris] {
            assert!(!should_close(&only(|_| {}), false, ev), "tout éteint : {ev:?}");
        }
    }

    #[test]
    fn la_punaise_l_emporte_partout() {
        let all = only(|s| (s.panel_close_blur, s.panel_close_other_screen, s.panel_close_launch, s.panel_close_quick, s.panel_close_iris) = (true, true, true, true, true));
        for ev in [Blur { other_screen: false }, Blur { other_screen: true }, Launch, Quick, Iris] {
            assert!(should_close(&all, false, ev));
            assert!(!should_close(&all, true, ev), "épinglé : {ev:?}");
        }
    }

    #[test]
    fn defauts() {
        let s = Settings::default();
        assert!(should_close(&s, false, Blur { other_screen: false }));
        assert!(should_close(&s, false, Blur { other_screen: true }));
        assert!(should_close(&s, false, Launch));
        assert!(!should_close(&s, false, Quick));
        assert!(!should_close(&s, false, Iris));
    }
}
