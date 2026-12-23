use crate::auth::{AuthError, AuthResponse, AuthUser, SupabaseAuthClient};
use crate::playnory_session_store::{SecureSessionStore, SessionStoreError};
use std::fmt;

#[derive(Debug)]
pub enum AuthSessionError {
    Authentication(AuthError),
    Storage(SessionStoreError),
    MissingAccessToken,
    MissingRefreshToken,
}

impl fmt::Display for AuthSessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Authentication(error) => write!(f, "{error}"),
            Self::Storage(error) => write!(f, "{error}"),
            Self::MissingAccessToken => write!(f, "O Supabase não retornou um token de acesso."),
            Self::MissingRefreshToken => write!(f, "O Supabase não retornou um token de renovação."),
        }
    }
}

impl std::error::Error for AuthSessionError {}

impl From<AuthError> for AuthSessionError {
    fn from(error: AuthError) -> Self {
        Self::Authentication(error)
    }
}

impl From<SessionStoreError> for AuthSessionError {
    fn from(error: SessionStoreError) -> Self {
        Self::Storage(error)
    }
}

#[derive(Clone)]
pub struct ActiveSession {
    access_token: String,
    user: Option<AuthUser>,
}

impl ActiveSession {
    pub fn access_token(&self) -> &str {
        &self.access_token
    }

    pub fn user(&self) -> Option<&AuthUser> {
        self.user.as_ref()
    }
}

pub enum SignUpOutcome {
    SignedIn(ActiveSession),
    EmailConfirmationRequired,
}

pub struct AuthSessionManager {
    client: SupabaseAuthClient,
}

impl AuthSessionManager {
    pub fn new(client: SupabaseAuthClient) -> Self {
        Self { client }
    }

    fn persist_response(
        response: AuthResponse,
    ) -> Result<ActiveSession, AuthSessionError> {
        let access_token = response
            .access_token()
            .ok_or(AuthSessionError::MissingAccessToken)?
            .to_string();

        let refresh_token = response
            .refresh_token()
            .ok_or(AuthSessionError::MissingRefreshToken)?;

        // O refresh token é rotativo: salvar sempre o valor mais recente.
        SecureSessionStore::save_refresh_token(refresh_token)?;

        Ok(ActiveSession {
            access_token,
            user: response.user().cloned(),
        })
    }

    pub fn sign_up(
        &self,
        email: &str,
        password: &str,
        username: &str,
    ) -> Result<SignUpOutcome, AuthSessionError> {
        let response = self.client.sign_up(email, password, username)?;

        if response.has_session() {
            Ok(SignUpOutcome::SignedIn(Self::persist_response(response)?))
        } else {
            // Com confirmação de e-mail habilitada, o Supabase pode não criar
            // uma sessão até o usuário confirmar o endereço.
            Ok(SignUpOutcome::EmailConfirmationRequired)
        }
    }

    pub fn sign_in(
        &self,
        email: &str,
        password: &str,
    ) -> Result<ActiveSession, AuthSessionError> {
        let response = self.client.sign_in_with_password(email, password)?;
        Self::persist_response(response)
    }

    pub fn restore_session(&self) -> Result<Option<ActiveSession>, AuthSessionError> {
        let Some(refresh_token) = SecureSessionStore::load_refresh_token()? else {
            return Ok(None);
        };

        match self.client.refresh_session(&refresh_token) {
            Ok(response) => Self::persist_response(response).map(Some),
            Err(AuthError::Api { status: 400 | 401, .. }) => {
                // Token inválido/revogado: remover a credencial local.
                SecureSessionStore::clear_refresh_token()?;
                Ok(None)
            }
            Err(error) => Err(AuthSessionError::Authentication(error)),
        }
    }

    pub fn sign_out(
        &self,
        session: Option<&ActiveSession>,
    ) -> Result<(), AuthSessionError> {
        // Limpar a credencial local mesmo se não houver internet ou se a
        // revogação remota falhar, evitando restaurar uma sessão localmente.
        let remote_result = match session {
            Some(session) => self.client.sign_out(session.access_token()),
            None => Ok(()),
        };

        SecureSessionStore::clear_refresh_token()?;
        remote_result.map_err(AuthSessionError::Authentication)
    }
}
