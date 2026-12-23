use crate::supabase_config::SupabaseConfig;
use reqwest::blocking::{Client, Response};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::time::Duration;

#[derive(Debug)]
pub enum SocialError {
    Network(reqwest::Error),
    Api { status: u16, message: String },
    InvalidResponse,
    InvalidConfig,
}

impl std::fmt::Display for SocialError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Network(error) => write!(f, "Falha de conexão: {error}"),
            Self::Api { status, message } => {
                write!(f, "Supabase ({status}): {message}")
            }
            Self::InvalidResponse => {
                write!(f, "O Supabase retornou uma resposta inválida.")
            }
            Self::InvalidConfig => {
                write!(f, "A configuração do Supabase é inválida.")
            }
        }
    }
}

impl std::error::Error for SocialError {}

#[derive(Debug, Clone, Deserialize)]
pub struct SocialProfile {
    pub id: String,
    pub username: String,
    pub avatar_url: Option<String>,
    pub status_text: Option<String>,
    pub favorite_game: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Friendship {
    pub id: String,
    pub requester_id: String,
    pub addressee_id: String,
    pub status: String,
    pub created_at: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Community {
    pub id: String,
    pub name: String,
    pub icon: Option<String>,
    pub owner_id: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CommunityChannel {
    pub id: String,
    pub server_id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub channel_type: Option<String>,
    pub created_at: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ServerMemberRow {
    servers: Option<Community>,
}

#[derive(Clone)]
pub struct SupabaseSocialClient {
    http: Client,
    base_url: String,
    publishable_key: String,
}

impl SupabaseSocialClient {
    pub fn new(config: SupabaseConfig) -> Result<Self, SocialError> {
        let parsed = reqwest::Url::parse(config.project_url())
            .map_err(|_| SocialError::InvalidConfig)?;

        if parsed.scheme() != "https" || parsed.host_str().is_none() {
            return Err(SocialError::InvalidConfig);
        }

        let http = Client::builder()
            .timeout(Duration::from_secs(20))
            .https_only(true)
            .build()
            .map_err(SocialError::Network)?;

        Ok(Self {
            http,
            base_url: config.project_url().trim_end_matches('/').to_string(),
            publishable_key: config.publishable_key().to_string(),
        })
    }

    fn endpoint(&self, table: &str) -> String {
        format!("{}/rest/v1/{}", self.base_url, table)
    }

    fn request(&self, token: &str, table: &str) -> reqwest::blocking::RequestBuilder {
        self.http
            .get(self.endpoint(table))
            .header("apikey", &self.publishable_key)
            .bearer_auth(token)
    }

    fn parse<T: DeserializeOwned>(response: Response) -> Result<T, SocialError> {
        let status = response.status();
        let body = response.text().map_err(SocialError::Network)?;

        if !status.is_success() {
            return Err(SocialError::Api {
                status: status.as_u16(),
                message: body.chars().take(300).collect(),
            });
        }

        serde_json::from_str(&body).map_err(|_| SocialError::InvalidResponse)
    }

    fn check(response: Response) -> Result<(), SocialError> {
        let status = response.status();
        let body = response.text().map_err(SocialError::Network)?;

        if !status.is_success() {
            return Err(SocialError::Api {
                status: status.as_u16(),
                message: body.chars().take(300).collect(),
            });
        }

        Ok(())
    }

    pub fn load_communities(
        &self,
        token: &str,
        user_id: &str,
    ) -> Result<Vec<Community>, SocialError> {
        let user_filter = format!("eq.{user_id}");
        let response = self
            .request(token, "server_members")
            .query(&[
                ("select", "server_id,servers(id,name,icon,owner_id)"),
                ("user_id", user_filter.as_str()),
            ])
            .send()
            .map_err(SocialError::Network)?;

        let rows: Vec<ServerMemberRow> = Self::parse(response)?;
        Ok(rows.into_iter().filter_map(|row| row.servers).collect())
    }

    pub fn load_channels(
        &self,
        token: &str,
        server_id: &str,
    ) -> Result<Vec<CommunityChannel>, SocialError> {
        let server_filter = format!("eq.{server_id}");
        let response = self
            .request(token, "channels")
            .query(&[
                ("select", "id,server_id,name,type,created_at"),
                ("server_id", server_filter.as_str()),
                ("order", "created_at.asc"),
            ])
            .send()
            .map_err(SocialError::Network)?;

        Self::parse(response)
    }

    pub fn load_friendships(
        &self,
        token: &str,
        user_id: &str,
    ) -> Result<Vec<Friendship>, SocialError> {
        let filter = format!(
            "(requester_id.eq.{user_id},addressee_id.eq.{user_id})"
        );

        let response = self
            .request(token, "friendships")
            .query(&[
                ("select", "id,requester_id,addressee_id,status,created_at"),
                ("or", filter.as_str()),
                ("order", "created_at.desc"),
            ])
            .send()
            .map_err(SocialError::Network)?;

        Self::parse(response)
    }

    pub fn load_profiles(
        &self,
        token: &str,
        user_ids: &[String],
    ) -> Result<Vec<SocialProfile>, SocialError> {
        if user_ids.is_empty() {
            return Ok(Vec::new());
        }

        let filter = format!("in.({})", user_ids.join(","));

        let response = self
            .request(token, "profiles")
            .query(&[
                (
                    "select",
                    "id,username,avatar_url,status_text,favorite_game",
                ),
                ("id", filter.as_str()),
            ])
            .send()
            .map_err(SocialError::Network)?;

        Self::parse(response)
    }

    pub fn search_players(
        &self,
        token: &str,
        current_user_id: &str,
        search_term: &str,
    ) -> Result<Vec<SocialProfile>, SocialError> {
        let safe_term: String = search_term
            .trim()
            .chars()
            .filter(|character| {
                character.is_alphanumeric()
                    || character.is_whitespace()
                    || matches!(character, '_' | '-' | '.')
            })
            .take(32)
            .collect();

        if safe_term.trim().is_empty() {
            return Ok(Vec::new());
        }

        let username_filter = format!("ilike.*{}*", safe_term);

        let response = self
            .request(token, "profiles")
            .query(&[
                (
                    "select",
                    "id,username,avatar_url,status_text,favorite_game",
                ),
                ("username", username_filter.as_str()),
                ("id", &format!("neq.{current_user_id}")),
                ("limit", "20"),
            ])
            .send()
            .map_err(SocialError::Network)?;

        Self::parse(response)
    }

    pub fn send_friend_request(
        &self,
        token: &str,
        requester_id: &str,
        addressee_id: &str,
    ) -> Result<Friendship, SocialError> {
        let body = serde_json::json!({
            "requester_id": requester_id,
            "addressee_id": addressee_id,
            "status": "pending"
        });

        let response = self
            .http
            .post(self.endpoint("friendships"))
            .header("apikey", &self.publishable_key)
            .bearer_auth(token)
            .header("Prefer", "return=representation")
            .json(&body)
            .send()
            .map_err(SocialError::Network)?;

        let mut rows: Vec<Friendship> = Self::parse(response)?;
        rows.pop().ok_or(SocialError::InvalidResponse)
    }

    pub fn accept_friend_request(
        &self,
        token: &str,
        friendship_id: &str,
        current_user_id: &str,
    ) -> Result<Friendship, SocialError> {
        let body = serde_json::json!({ "status": "accepted" });

        let response = self
            .http
            .patch(self.endpoint("friendships"))
            .header("apikey", &self.publishable_key)
            .bearer_auth(token)
            .header("Prefer", "return=representation")
            .query(&[
                ("id", format!("eq.{friendship_id}")),
                ("addressee_id", format!("eq.{current_user_id}")),
            ])
            .json(&body)
            .send()
            .map_err(SocialError::Network)?;

        let mut rows: Vec<Friendship> = Self::parse(response)?;
        rows.pop().ok_or(SocialError::InvalidResponse)
    }

    pub fn reject_friend_request(
        &self,
        token: &str,
        friendship_id: &str,
        current_user_id: &str,
    ) -> Result<(), SocialError> {
        let response = self
            .http
            .delete(self.endpoint("friendships"))
            .header("apikey", &self.publishable_key)
            .bearer_auth(token)
            .query(&[
                ("id", format!("eq.{friendship_id}")),
                ("addressee_id", format!("eq.{current_user_id}")),
            ])
            .send()
            .map_err(SocialError::Network)?;

        Self::check(response)
    }
}