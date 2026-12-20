//! Lo que la sección «Importar de MiniKick» de Ajustes decide sin dibujar nada: qué categoría es cada casilla y si hay algo
//! que aplicar. Es lógica pura, sin GPUI, para poder probarla; las reglas de la importación están en `syon_app`.

use syon_app::{ImportCategory, ImportOptions, ImportOutcome, Tally};

/// Las categorías, en el orden en que salen las casillas.
pub(crate) const CATEGORIES: [ImportCategory; 4] = [
    ImportCategory::Rewards,
    ImportCategory::Commands,
    ImportCategory::Builtins,
    ImportCategory::Timers,
];

/// Marca o desmarca `category` en `options`.
pub(crate) fn set_included(options: &mut ImportOptions, category: ImportCategory, value: bool) {
    match category {
        ImportCategory::Rewards => options.rewards = value,
        ImportCategory::Commands => options.commands = value,
        ImportCategory::Builtins => options.builtins = value,
        ImportCategory::Timers => options.timers = value,
    }
}

/// Lo que la vista previa cuenta de `category`.
pub(crate) fn tally_of(outcome: &ImportOutcome, category: ImportCategory) -> Tally {
    match category {
        ImportCategory::Rewards => outcome.rewards,
        ImportCategory::Commands => outcome.commands,
        ImportCategory::Builtins => outcome.builtins,
        ImportCategory::Timers => outcome.timers,
    }
}

/// Si aplicar `outcome` cambiaría algo: sin cambios no tiene sentido pedir la confirmación ni hacer la copia.
pub(crate) fn can_apply(outcome: &ImportOutcome) -> bool {
    outcome.changes_settings() || outcome.changes_rewards()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_categoria_marca_su_propia_casilla() {
        for category in CATEGORIES {
            let mut options = ImportOptions::default();
            assert!(options.includes(category), "{category:?}");
            set_included(&mut options, category, false);
            assert!(!options.includes(category), "{category:?}");
            for other in CATEGORIES.into_iter().filter(|other| *other != category) {
                assert!(options.includes(other), "{other:?}");
            }
            set_included(&mut options, category, true);
            assert!(options.includes(category), "{category:?}");
        }
    }

    #[test]
    fn por_defecto_se_importa_todo_sin_reemplazar() {
        let options = ImportOptions::default();
        assert!(CATEGORIES.into_iter().all(|c| options.includes(c)));
        assert!(!options.replace);
    }

    #[test]
    fn cada_categoria_lee_su_cuenta() {
        let mut outcome = ImportOutcome::default();
        outcome.timers.added = 3;
        outcome.rewards.skipped = 2;
        assert_eq!(tally_of(&outcome, ImportCategory::Timers).added, 3);
        assert_eq!(tally_of(&outcome, ImportCategory::Rewards).skipped, 2);
        assert_eq!(
            tally_of(&outcome, ImportCategory::Commands),
            Tally::default()
        );
    }

    #[test]
    fn solo_se_aplica_si_cambia_algo() {
        let mut outcome = ImportOutcome::default();
        assert!(!can_apply(&outcome));
        outcome.rewards.skipped = 4;
        assert!(!can_apply(&outcome));
        outcome.timers.added = 1;
        assert!(can_apply(&outcome));
    }
}
