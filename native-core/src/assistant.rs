use crate::supabase_config::SupabaseConfig;
use reqwest::blocking::Client;
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;

#[derive(Debug)]
pub enum AssistantError {
    Network(reqwest::Error),
    Api { status: u16, message: String },
    InvalidConfig,
    InvalidResponse,
}

impl std::fmt::Display for AssistantError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Network(error) => write!(f, "Falha de conexão com o assistente: {error}"),
            Self::Api { status, message } => {
                write!(f, "Assistente Playnory ({status}): {message}")
            }
            Self::InvalidConfig => write!(f, "A configuração do Supabase é inválida."),
            Self::InvalidResponse => {
                write!(f, "O assistente não retornou uma resposta válida.")
            }
        }
    }
}

impl std::error::Error for AssistantError {}

#[derive(Debug, Clone, Serialize)]
pub struct AssistantHistoryItem {
    pub role: String,
    pub content: String,
}

#[derive(Serialize)]
struct AssistantRequest<'a> {
    message: &'a str,
    history: &'a [AssistantHistoryItem],
}

pub struct SupabaseAssistantClient {
    http: Client,
    endpoint: String,
    publishable_key: String,
}

impl SupabaseAssistantClient {
    pub fn new(config: SupabaseConfig) -> Result<Self, AssistantError> {
        let parsed = reqwest::Url::parse(config.project_url())
            .map_err(|_| AssistantError::InvalidConfig)?;

        if parsed.scheme() != "https" || parsed.host_str().is_none() {
            return Err(AssistantError::InvalidConfig);
        }

        let base_url = config.project_url().trim_end_matches('/');
        let http = Client::builder()
            .timeout(Duration::from_secs(90))
            .https_only(true)
            .build()
            .map_err(AssistantError::Network)?;

        Ok(Self {
            http,
            endpoint: format!("{base_url}/functions/v1/playnory-assistant"),
            publishable_key: config.publishable_key().to_string(),
        })
    }

    /// Invoca a mesma Edge Function usada pelo App.jsx.
    /// A chave do Gemini permanece exclusivamente nos secrets do Supabase.
    pub fn send_message(
        &self,
        access_token: &str,
        message: &str,
        history: &[AssistantHistoryItem],
    ) -> Result<String, AssistantError> {
        let response = self.http
            .post(&self.endpoint)
            .header("apikey", &self.publishable_key)
            .bearer_auth(access_token)
            .json(&AssistantRequest { message, history })
            .send()
            .map_err(AssistantError::Network)?;

        let status = response.status();
        let payload: Value = response
            .json()
            .map_err(AssistantError::Network)?;

        if !status.is_success() {
            let message = payload
                .get("details")
                .and_then(Value::as_str)
                .or_else(|| payload.get("error").and_then(Value::as_str))
                .unwrap_or("Não foi possível obter uma resposta. Tente novamente.")
                .to_string();

            return Err(AssistantError::Api {
                status: status.as_u16(),
                message,
            });
        }

        payload
            .get("reply")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|reply| !reply.is_empty())
            .map(ToOwned::to_owned)
            .ok_or(AssistantError::InvalidResponse)
    }
}
