use keyring::{Entry, Error as KeyringError};
use std::fmt;

const SERVICE: &str = "com.playnory.desktop.gpui";
const ACCOUNT: &str = "supabase.refresh_token";

#[derive(Debug)]
pub enum SessionStoreError {
    Keyring(KeyringError),
    EmptyToken,
}

impl fmt::Display for SessionStoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Keyring(error) => write!(f, "Armazenamento seguro indisponível: {error}"),
            Self::EmptyToken => write!(f, "Não é possível salvar um token vazio."),
        }
    }
}

impl std::error::Error for SessionStoreError {}

pub struct SecureSessionStore;

impl SecureSessionStore {
    fn entry() -> Result<Entry, SessionStoreError> {
        Entry::new(SERVICE, ACCOUNT).map_err(SessionStoreError::Keyring)
    }

    /// Persiste somente o refresh token no cofre seguro do sistema.
    pub fn save_refresh_token(refresh_token: &str) -> Result<(), SessionStoreError> {
        let token = refresh_token.trim();
        if token.is_empty() {
            return Err(SessionStoreError::EmptyToken);
        }

        Self::entry()?
            .set_password(token)
            .map_err(SessionStoreError::Keyring)
    }

    /// Recupera o refresh token; None significa que ainda não há sessão salva.
    pub fn load_refresh_token() -> Result<Option<String>, SessionStoreError> {
        match Self::entry()?.get_password() {
            Ok(token) => Ok(Some(token)),
            Err(KeyringError::NoEntry) => Ok(None),
            Err(error) => Err(SessionStoreError::Keyring(error)),
        }
    }

    /// Remove a sessão salva. Ausência de credencial já equivale a estar desconectado.
    pub fn clear_refresh_token() -> Result<(), SessionStoreError> {
        match Self::entry()?.delete_credential() {
            Ok(()) | Err(KeyringError::NoEntry) => Ok(()),
            Err(error) => Err(SessionStoreError::Keyring(error)),
        }
    }
}
