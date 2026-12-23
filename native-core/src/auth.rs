use reqwest::blocking::{Client, Response};
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;

use crate::supabase_config::SupabaseConfig;

#[derive(Debug)]
pub enum AuthError {
    InvalidConfig(&'static str),
    InvalidInput(&'static str),
    Network(reqwest::Error),
    Api { status: u16, message: String },
    InvalidResponse,
}

impl std::fmt::Display for AuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidConfig(message) => write!(f, "{message}"),
            Self::InvalidInput(message) => write!(f, "{message}"),
            Self::Network(error) => write!(f, "Erro de conexão: {error}"),
            Self::Api { status, message } => {
                write!(f, "Erro do Supabase ({status}): {message}")
            }
            Self::InvalidResponse => {
                write!(f, "Resposta inválida recebida do Supabase.")
            }
        }
    }
}

impl std::error::Error for AuthError {}

#[derive(Clone)]
pub struct SupabaseAuthClient {
    http: Client,
    base_url: String,
    publishable_key: String,
}

#[derive(Clone, Deserialize)]
pub struct AuthUser {
    id: String,
    email: Option<String>,
    user_metadata: Option<Value>,
}

impl AuthUser {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn email(&self) -> Option<&str> {
        self.email.as_deref()
    }

    pub fn user_metadata(&self) -> Option<&Value> {
        self.user_metadata.as_ref()
    }
}

#[derive(Clone, Deserialize)]
pub struct AuthResponse {
    access_token: Option<String>,
    refresh_token: Option<String>,
    expires_in: Option<u64>,
    token_type: Option<String>,
    user: Option<AuthUser>,
}

impl AuthResponse {
    pub fn has_session(&self) -> bool {
        self.access_token.is_some() && self.refresh_token.is_some()
    }

    pub fn access_token(&self) -> Option<&str> {
        self.access_token.as_deref()
    }

    pub fn refresh_token(&self) -> Option<&str> {
        self.refresh_token.as_deref()
    }

    pub fn expires_in(&self) -> Option<u64> {
        self.expires_in
    }

    pub fn token_type(&self) -> Option<&str> {
        self.token_type.as_deref()
    }

    pub fn user(&self) -> Option<&AuthUser> {
        self.user.as_ref()
    }
}

impl SupabaseAuthClient {
    pub fn new(config: SupabaseConfig) -> Result<Self, AuthError> {
        let parsed = reqwest::Url::parse(config.project_url())
            .map_err(|_| AuthError::InvalidConfig("URL do Supabase inválida."))?;

        if parsed.scheme() != "https" || parsed.host_str().is_none() {
            return Err(AuthError::InvalidConfig(
                "A URL do Supabase precisa usar HTTPS.",
            ));
        }

        let http = Client::builder()
            .timeout(Duration::from_secs(20))
            .https_only(true)
            .build()
            .map_err(AuthError::Network)?;

        Ok(Self {
            http,
            base_url: config.project_url().trim_end_matches('/').to_string(),
            publishable_key: config.publishable_key().to_string(),
        })
    }

    fn endpoint(&self, path: &str) -> String {
        format!("{}{}", self.base_url, path)
    }

    fn post_auth(
        &self,
        path: &str,
        body: &Value,
    ) -> Result<AuthResponse, AuthError> {
        let response = self
            .http
            .post(self.endpoint(path))
            .header("apikey", &self.publishable_key)
            .json(body)
            .send()
            .map_err(AuthError::Network)?;

        Self::parse_auth_response(response)
    }

    fn parse_auth_response(
        response: Response,
    ) -> Result<AuthResponse, AuthError> {
        let status = response.status();
        let body = response.text().map_err(AuthError::Network)?;

        if !status.is_success() {
            return Err(AuthError::Api {
                status: status.as_u16(),
                message: Self::server_error_message(&body),
            });
        }

        serde_json::from_str(&body).map_err(|_| AuthError::InvalidResponse)
    }

    fn server_error_message(body: &str) -> String {
        let Ok(value) = serde_json::from_str::<Value>(body) else {
            return "Não foi possível concluir a operação.".to_string();
        };

        for field in ["msg", "message", "error_description", "error"] {
            if let Some(message) = value.get(field).and_then(Value::as_str) {
                return message.to_string();
            }
        }

        "Não foi possível concluir a operação.".to_string()
    }

    pub fn sign_up(
        &self,
        email: &str,
        password: &str,
        username: &str,
    ) -> Result<AuthResponse, AuthError> {
        let email = email.trim();
        let username = username.trim();
        let username_length = username.chars().count();

        if email.is_empty() || !email.contains('@') {
            return Err(AuthError::InvalidInput("Informe um e-mail válido."));
        }

        if password.chars().count() < 6 {
            return Err(AuthError::InvalidInput(
                "A senha precisa ter pelo menos 6 caracteres.",
            ));
        }

        if !(2..=24).contains(&username_length) {
            return Err(AuthError::InvalidInput(
                "O nome de jogador precisa ter entre 2 e 24 caracteres.",
            ));
        }

        let body = json!({
            "email": email,
            "password": password,
            "data": {
                "username": username
            }
        });

        self.post_auth("/auth/v1/signup", &body)
    }

    pub fn sign_in_with_password(
        &self,
        email: &str,
        password: &str,
    ) -> Result<AuthResponse, AuthError> {
        let email = email.trim();

        if email.is_empty() || !email.contains('@') {
            return Err(AuthError::InvalidInput("Informe um e-mail válido."));
        }

        if password.is_empty() {
            return Err(AuthError::InvalidInput("Informe sua senha."));
        }

        let body = json!({
            "email": email,
            "password": password
        });

        let response = self.post_auth(
            "/auth/v1/token?grant_type=password",
            &body,
        )?;

        if !response.has_session() {
            return Err(AuthError::InvalidResponse);
        }

        Ok(response)
    }

    pub fn refresh_session(
        &self,
        refresh_token: &str,
    ) -> Result<AuthResponse, AuthError> {
        if refresh_token.trim().is_empty() {
            return Err(AuthError::InvalidInput(
                "Token de renovação ausente.",
            ));
        }

        let body = json!({
            "refresh_token": refresh_token
        });

        let response = self.post_auth(
            "/auth/v1/token?grant_type=refresh_token",
            &body,
        )?;

        if !response.has_session() {
            return Err(AuthError::InvalidResponse);
        }

        Ok(response)
    }

    pub fn sign_out(
        &self,
        access_token: &str,
    ) -> Result<(), AuthError> {
        if access_token.trim().is_empty() {
            return Err(AuthError::InvalidInput(
                "Token de acesso ausente.",
            ));
        }

        let response = self
            .http
            .post(self.endpoint("/auth/v1/logout"))
            .header("apikey", &self.publishable_key)
            .bearer_auth(access_token)
            .send()
            .map_err(AuthError::Network)?;

        let status = response.status();

        if status.is_success() {
            return Ok(());
        }

        let body = response.text().map_err(AuthError::Network)?;

        Err(AuthError::Api {
            status: status.as_u16(),
            message: Self::server_error_message(&body),
        })
    }
}
