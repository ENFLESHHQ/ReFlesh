/// Où ouvrir la fenêtre de sortie, décidé au démarrage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputPlan {
    /// Fenêtre normale, sans plein écran.
    Windowed,
    /// Plein écran sur le moniteur demandé.
    Fullscreen { monitor: usize },
}

/// Décision d'ouverture de la sortie, avec un éventuel avertissement à montrer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutputDecision {
    pub plan: OutputPlan,
    pub warning: Option<String>,
}

/// Choisit le mode de sortie en vérifiant que l'index de moniteur existe.
///
/// `available` vaut `None` quand la liste des écrans n'a pas pu être lue : dans
/// ce cas on reste en fenêtre, pour ne jamais plein-écraner l'écran de l'opérateur
/// par erreur.
pub fn resolve_output(requested: Option<usize>, available: Option<usize>) -> OutputDecision {
    let Some(index) = requested else {
        return OutputDecision {
            plan: OutputPlan::Windowed,
            warning: None,
        };
    };
    match available {
        Some(count) if index < count => OutputDecision {
            plan: OutputPlan::Fullscreen { monitor: index },
            warning: None,
        },
        Some(count) => OutputDecision {
            plan: OutputPlan::Windowed,
            warning: Some(format!(
                "Moniteur {index} introuvable : {count} {} détecté{}. Sortie en fenêtre.",
                if count == 1 { "écran" } else { "écrans" },
                if count == 1 { "" } else { "s" },
            )),
        },
        None => OutputDecision {
            plan: OutputPlan::Windowed,
            warning: Some(format!(
                "Impossible de lister les écrans : sortie en fenêtre au lieu du moniteur {index}."
            )),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_request_opens_a_window() {
        let decision = resolve_output(None, Some(2));
        assert_eq!(decision.plan, OutputPlan::Windowed);
        assert!(decision.warning.is_none());
    }

    #[test]
    fn valid_monitor_goes_fullscreen() {
        let decision = resolve_output(Some(1), Some(2));
        assert_eq!(decision.plan, OutputPlan::Fullscreen { monitor: 1 });
        assert!(decision.warning.is_none());
    }

    #[test]
    fn last_valid_index_is_accepted() {
        let decision = resolve_output(Some(1), Some(2));
        assert_eq!(decision.plan, OutputPlan::Fullscreen { monitor: 1 });
    }

    #[test]
    fn out_of_range_monitor_falls_back_to_a_window() {
        let decision = resolve_output(Some(3), Some(2));
        assert_eq!(decision.plan, OutputPlan::Windowed);
        let warning = decision.warning.unwrap();
        assert!(warning.contains('3'));
        assert!(warning.contains('2'));
    }

    #[test]
    fn unknown_monitor_count_falls_back_to_a_window() {
        let decision = resolve_output(Some(1), None);
        assert_eq!(decision.plan, OutputPlan::Windowed);
        assert!(decision.warning.is_some());
    }

    #[test]
    fn no_monitor_at_all_falls_back_to_a_window() {
        let decision = resolve_output(Some(0), Some(0));
        assert_eq!(decision.plan, OutputPlan::Windowed);
        assert!(decision.warning.is_some());
    }
}
