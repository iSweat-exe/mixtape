use crate::Result;

/// Coffre de secrets, par nom : le trousseau de l'OS sur le bureau.
///
/// Les noms sont ceux que l'application a toujours utilisés : un secret enregistré
/// par une version précédente reste lisible.
pub trait SecretStore: Send + Sync {
    fn get(
        &self,
        name: &str,
    ) -> Result<Option<String>>;

    fn set(
        &self,
        name: &str,
        secret: &str,
    ) -> Result<()>;

    /// Efface le secret ; s'il n'existe pas, ce n'est pas une erreur.
    fn delete(
        &self,
        name: &str,
    ) -> Result<()>;
}
