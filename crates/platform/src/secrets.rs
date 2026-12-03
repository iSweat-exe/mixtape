use crate::Result;

/// Secret store, by name: the OS keychain on desktop.
///
/// The names are the ones the application has always used: a secret saved by a
/// previous version stays readable.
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

    /// Erases the secret; if it does not exist, that is not an error.
    fn delete(
        &self,
        name: &str,
    ) -> Result<()>;
}
