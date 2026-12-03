//! La seule couture entre l'interface et les services du bureau.
//!
//! Discord, les notifications système et les mises à jour n'ont pas d'équivalent
//! dans un navigateur. Le reste de ce crate les atteint par `crate::discord`,
//! `crate::notify` et `crate::update`, jamais par `mixtape_desktop` directement :
//! quand la cible web viendra, c'est ici, et nulle part ailleurs, qu'on branchera
//! des réalisations vides sous `cfg(target_family = "wasm")`.

pub(crate) use mixtape_desktop::{discord, notify, update};
