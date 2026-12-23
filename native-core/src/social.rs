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
    File(String),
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
            Self::File(message) => write!(f, "{message}"),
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

#[derive(Debug, Clone, Deserialize)]
struct ChannelMessageRow {
    pub id: String,
    pub content: String,
    pub created_at: Option<String>,
    pub user_id: String,
    pub channel_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct ChatMediaAttachment {
    pub path: String,
    pub name: Option<String>,
    #[serde(rename = "mimeType")]
    pub mime_type: Option<String>,
    pub size: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct ChatMediaEnvelope {
    #[serde(default)]
    text: String,
    attachment: Option<ChatMediaAttachment>,
}

#[derive(Debug, Deserialize)]
struct SignedStorageUrl {
    #[serde(rename = "signedURL")]
    signed_url: String,
}

#[derive(Debug, Clone)]
pub struct ChannelMessage {
    pub id: String,
    pub content: String,
    pub display_text: String,
    pub created_at: Option<String>,
    pub user_id: String,
    pub channel_id: String,
    pub profile: Option<SocialProfile>,
    pub attachment: Option<ChatMediaAttachment>,
    pub media_url: Option<String>,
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

    fn storage_object_url(
        &self,
        endpoint: &str,
        bucket: &str,
        object_path: &str,
    ) -> Result<reqwest::Url, SocialError> {
        let endpoint_path = if endpoint.is_empty() {
            format!("{}/storage/v1/object", self.base_url)
        } else {
            format!("{}/storage/v1/object/{}", self.base_url, endpoint)
        };
        let mut url = reqwest::Url::parse(&endpoint_path)
            .map_err(|_| SocialError::InvalidConfig)?;
        {
            let mut segments = url.path_segments_mut().map_err(|_| SocialError::InvalidConfig)?;
            segments.push(bucket);
            segments.extend(object_path.split('/'));
        }
        Ok(url)
    }

    fn create_chat_media_signed_url(
        &self,
        token: &str,
        object_path: &str,
    ) -> Result<String, SocialError> {
        let url = self.storage_object_url("sign", "chat-media", object_path)?;
        let response = self.http
            .post(url)
            .header("apikey", &self.publishable_key)
            .bearer_auth(token)
            .json(&serde_json::json!({ "expiresIn": 60 * 60 * 24 * 7 }))
            .send()
            .map_err(SocialError::Network)?;
        let signed: SignedStorageUrl = Self::parse(response)?;
        if signed.signed_url.starts_with("https://") || signed.signed_url.starts_with("http://") {
            return Ok(signed.signed_url);
        }
        if signed.signed_url.starts_with("/storage/v1/") {
            return Ok(format!("{}{}", self.base_url, signed.signed_url));
        }
        Ok(format!(
            "{}/storage/v1{}",
            self.base_url,
            if signed.signed_url.starts_with('/') { signed.signed_url } else { format!("/{}", signed.signed_url) }
        ))
    }

    pub fn load_channel_messages(
        &self,
        token: &str,
        channel_id: &str,
    ) -> Result<Vec<ChannelMessage>, SocialError> {
        let channel_filter = format!("eq.{channel_id}");
        let response = self.request(token, "messages")
            .query(&[
                ("select", "id,content,created_at,user_id,channel_id"),
                ("channel_id", channel_filter.as_str()),
                ("order", "created_at.asc"),
                ("limit", "100"),
            ])
            .send()
            .map_err(SocialError::Network)?;
        let rows: Vec<ChannelMessageRow> = Self::parse(response)?;

        let mut user_ids = rows.iter().map(|row| row.user_id.clone()).collect::<Vec<_>>();
        user_ids.sort();
        user_ids.dedup();
        let profiles = self.load_profiles(token, &user_ids)?;
        let profiles = profiles.into_iter().map(|profile| (profile.id.clone(), profile)).collect::<std::collections::HashMap<_, _>>();

        rows.into_iter().map(|row| {
            let (display_text, attachment) = if let Some(json) = row.content.strip_prefix("PG_MEDIA_V1:") {
                match serde_json::from_str::<ChatMediaEnvelope>(json) {
                    Ok(envelope) => (envelope.text, envelope.attachment),
                    Err(_) => (row.content.clone(), None),
                }
            } else {
                (row.content.clone(), None)
            };
            let media_url = match attachment.as_ref() {
                Some(attachment) => self.create_chat_media_signed_url(token, &attachment.path).ok(),
                None => None,
            };

            Ok(ChannelMessage {
                id: row.id,
                content: row.content,
                display_text,
                created_at: row.created_at,
                profile: profiles.get(&row.user_id).cloned(),
                user_id: row.user_id,
                channel_id: row.channel_id,
                attachment,
                media_url,
            })
        }).collect()
    }

    fn insert_channel_message(
        &self,
        token: &str,
        channel_id: &str,
        user_id: &str,
        content: &str,
    ) -> Result<(), SocialError> {
        let response = self.http
            .post(self.endpoint("messages"))
            .header("apikey", &self.publishable_key)
            .bearer_auth(token)
            .header("Prefer", "return=minimal")
            .json(&serde_json::json!({
                "channel_id": channel_id,
                "user_id": user_id,
                "content": content,
            }))
            .send()
            .map_err(SocialError::Network)?;
        Self::check(response)
    }

    pub fn send_channel_message(
        &self,
        token: &str,
        channel_id: &str,
        user_id: &str,
        content: &str,
    ) -> Result<Vec<ChannelMessage>, SocialError> {
        let clean = content.trim();
        if clean.is_empty() {
            return Ok(self.load_channel_messages(token, channel_id)?);
        }
        self.insert_channel_message(token, channel_id, user_id, clean)?;
        self.load_channel_messages(token, channel_id)
    }

    pub fn upload_channel_attachment(
        &self,
        token: &str,
        channel_id: &str,
        user_id: &str,
        file_path: &std::path::Path,
        caption: &str,
    ) -> Result<Vec<ChannelMessage>, SocialError> {
        const MAX_BYTES: u64 = 50 * 1024 * 1024;
        const PREFIX: &str = "PG_MEDIA_V1:";

        let metadata = std::fs::metadata(file_path)
            .map_err(|error| SocialError::File(error.to_string()))?;
        if metadata.len() == 0 {
            return Err(SocialError::File("O arquivo está vazio.".to_string()));
        }
        if metadata.len() > MAX_BYTES {
            return Err(SocialError::File("O arquivo ultrapassa o limite de 50 MB.".to_string()));
        }

        let extension = file_path.extension()
            .and_then(|value| value.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let mime_type = match extension.as_str() {
            "jpg" | "jpeg" => "image/jpeg",
            "png" => "image/png",
            "webp" => "image/webp",
            "gif" => "image/gif",
            "mp4" => "video/mp4",
            "webm" => "video/webm",
            "mov" => "video/quicktime",
            "mkv" => "video/x-matroska",
            _ => return Err(SocialError::File("Formato não suportado. Use JPG, PNG, WEBP, GIF, MP4, WEBM, MOV ou MKV.".to_string())),
        };

        let original_name = file_path.file_name()
            .and_then(|value| value.to_str())
            .unwrap_or("media-file");
        let safe_name = original_name.chars()
            .map(|character| if character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-') { character } else { '-' })
            .collect::<String>();
        let timestamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        let object_path = format!(
            "channels/{channel_id}/{user_id}-{timestamp}-{}",
            if safe_name.is_empty() { "media-file" } else { &safe_name }
        );

        let bytes = std::fs::read(file_path)
            .map_err(|error| SocialError::File(error.to_string()))?;
        let upload_url = self.storage_object_url("", "chat-media", &object_path)?;
        let upload_response = self.http
            .post(upload_url)
            .header("apikey", &self.publishable_key)
            .bearer_auth(token)
            .header("Content-Type", mime_type)
            .header("x-upsert", "false")
            .body(bytes)
            .send()
            .map_err(SocialError::Network)?;
        Self::check(upload_response)?;

        let content = format!("{}{}", PREFIX, serde_json::json!({
            "text": caption.trim(),
            "attachment": {
                "path": object_path,
                "name": original_name,
                "mimeType": mime_type,
                "size": metadata.len(),
            }
        }));
        self.insert_channel_message(token, channel_id, user_id, &content)?;
        self.load_channel_messages(token, channel_id)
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