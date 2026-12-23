mod call;
use call::{CallCaptureSource, CallController, CallEvent, CallParticipant, CallVideoSource};

use gpui::{
    App, AssetSource, Bounds, Context, Image, ImageFormat, Render, ScrollHandle, SharedString, Window, WindowBounds, WindowOptions,
    div, img, prelude::*, px, rgb, size, PathPromptOptions,
};
use gpui_platform::application;
mod theme;
use theme::{AppearanceMode, AppearanceSettings, Colors, ThemePreset};
use futures::{FutureExt as _, TryStreamExt as _, future::BoxFuture};
use futures_lite::io::AsyncReadExt as _;
use gpui_kit::http_client::{AsyncBody, HttpClient, RedirectPolicy, Request, Response, Url, http::HeaderValue};
use gpui_kit::base::input::{Input, InputEditorStyle, InputEvent, InputState};
use gpui_kit::assets::Assets as ComponentAssets;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::{Icon, IconName as ComponentIconName, Sizable as _};
use playnory_native_core::{
    assistant::{AssistantHistoryItem, SupabaseAssistantClient},
    auth::SupabaseAuthClient,
    playnory_auth_session::{ActiveSession, AuthSessionManager, SignUpOutcome},
    social::{ChannelMessage, Community, CommunityChannel, Friendship, SocialProfile, SupabaseSocialClient},
    supabase_config::SupabaseConfig,
};
use std::{borrow::Cow, collections::HashMap, sync::{Arc, LazyLock}};

const CHAT_EMOJIS: [&str; 32] = [
    "😀", "😃", "😄", "😁", "😆", "😅", "😂", "🤣",
    "😊", "😍", "🥰", "😘", "😎", "🤔", "😴", "😭",
    "😡", "🤯", "🥳", "😱", "👍", "👎", "👏", "🙏",
    "🔥", "💀", "❤️", "💙", "💜", "🎮", "🏆", "🚀",
];

struct PlaynoryAssets;

impl AssetSource for PlaynoryAssets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        ComponentAssets.load(path)
    }

    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        ComponentAssets.list(path)
    }
}


// GPUI no Windows/Linux usa um HttpClient nulo por padrão. Este adaptador
// fornece HTTP(S) para img(url), sem autenticação, para carregar fotos e banners.
static PLAYNORY_HTTP_RUNTIME: LazyLock<tokio::runtime::Runtime> = LazyLock::new(|| {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .expect("Não foi possível iniciar o runtime HTTP da Playnory")
});

struct PlaynoryHttpClient {
    follow_redirects: reqwest::Client,
    no_redirects: reqwest::Client,
}

impl PlaynoryHttpClient {
    fn new() -> anyhow::Result<Self> {
        Ok(Self {
            follow_redirects: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::default())
                .build()?,
            no_redirects: reqwest::Client::builder()
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
        })
    }
}

impl HttpClient for PlaynoryHttpClient {
    fn user_agent(&self) -> Option<&HeaderValue> { None }

    fn proxy(&self) -> Option<&Url> { None }

    fn send(&self, request: Request<AsyncBody>) -> BoxFuture<'static, anyhow::Result<Response<AsyncBody>>> {
        let (head, mut body) = request.into_parts();
        let client = match head.extensions.get::<RedirectPolicy>() {
            Some(RedirectPolicy::NoFollow) => self.no_redirects.clone(),
            _ => self.follow_redirects.clone(),
        };

        async move {
            let mut bytes = Vec::new();
            body.read_to_end(&mut bytes).await?;
            let request = client
                .request(head.method, head.uri.to_string())
                .headers(head.headers)
                .body(bytes);
            let response = PLAYNORY_HTTP_RUNTIME.spawn(request.send()).await??;

            let mut builder = Response::builder()
                .status(response.status())
                .version(response.version());
            *builder.headers_mut().expect("cabeçalhos da resposta disponíveis") = response.headers().clone();
            let response_body = response
                .bytes_stream()
                .map_err(std::io::Error::other)
                .into_async_read();
            Ok(builder.body(AsyncBody::from_reader(response_body))?)
        }.boxed()
    }
}

// -----------------------------------------------------------------------------
// PLAYNORY GPUI — MIGRAÇÃO VISUAL V4
// Baseado no main.rs GPUI fornecido e nos padrões visuais do App.jsx/CSS original.
// Mantém autenticação e carregamento social existentes; não simula integração
// de mensagens, chamadas ou armazenamento que ainda não esteja no native-core.
// -----------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum AuthMode {
    SignIn,
    SignUp,
}

enum AuthCompletion {
    SignedIn(ActiveSession),
    EmailConfirmationRequired,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AssistantMessageRole {
    User,
    Assistant,
}

#[derive(Clone)]
struct AssistantChatMessage {
    role: AssistantMessageRole,
    content: String,
}


#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Friends,
    SquadIq,
    SquadBoard,
    ReplayRoom,
    Communities,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FriendsTab {
    Friends,
    Pending,
    Add,
}

#[derive(Clone, Copy)]
enum DockIcon {
    Friends,
    SquadIq,
    SquadBoard,
    ReplayRoom,
}

#[derive(Clone, Copy)]
enum HeaderAction {
    Notifications,
    Profile,
    CloseNotifications,
    CloseProfile,
    CloseAssistant,
    RefreshSocial,
}

fn make_auth_input(
    window: &mut Window,
    cx: &mut Context<PlaynoryDesktop>,
    placeholder: &'static str,
    masked: bool,
) -> gpui::Entity<InputState> {
    cx.new(|cx| {
        let mut state = InputState::new(window, cx)
            .placeholder(placeholder)
            .masked(masked);
        state.set_editor_style(InputEditorStyle {
            foreground: rgb(0xECEEF2).into(),
            muted_foreground: rgb(0x8B92A0).into(),
            selection: rgb(0x3A404D).into(),
            caret: rgb(0xECEEF2).into(),
            ..Default::default()
        });
        state
    })
}

struct PlaynoryDesktop {
    section: Section,
    friends_tab: FriendsTab,
    selected_friend: Option<String>,
    selected_channel: Option<String>,
    community_channels: Vec<CommunityChannel>,
    community_channels_loading: bool,
    community_channels_feedback: Option<String>,
    channel_messages: Vec<ChannelMessage>,
    channel_messages_loading: bool,
    channel_messages_feedback: Option<String>,
    message_input: gpui::Entity<InputState>,
    _message_input_subscription: Option<gpui::Subscription>,
    message_sending: bool,
    media_uploading: bool,
    emoji_picker_open: bool,
    notifications_open: bool,
    profile_open: bool,
    assistant_open: bool,
    assistant_client: Option<Arc<SupabaseAssistantClient>>,
    assistant_input: gpui::Entity<InputState>,
    _assistant_input_subscription: Option<gpui::Subscription>,
    assistant_messages: Vec<AssistantChatMessage>,
    assistant_loading: bool,
    assistant_scroll_handle: ScrollHandle,
    appearance_open: bool,
    appearance: AppearanceSettings,
    appearance_feedback: Option<String>,

    email_input: gpui::Entity<InputState>,
    password_input: gpui::Entity<InputState>,
    username_input: gpui::Entity<InputState>,
    custom_accent_input: gpui::Entity<InputState>,

    auth_manager: Option<Arc<AuthSessionManager>>,
    auth_config_error: Option<String>,
    auth_session: Option<ActiveSession>,
    auth_mode: AuthMode,
    auth_loading: bool,
    auth_restoring: bool,
    auth_feedback: Option<String>,

    social_client: Option<Arc<SupabaseSocialClient>>,
    friends: Vec<SocialProfile>,
    current_profile: Option<SocialProfile>,
    pending_requests: Vec<(Friendship, SocialProfile)>,
    social_loading: bool,
    social_feedback: Option<String>,
    communities: Vec<Community>,
    active_community: Option<String>,
    communities_loading: bool,
    communities_feedback: Option<String>,
    call_controller: Option<CallController>,
    call_connecting: bool,
    call_connected: bool,
    call_microphone_enabled: bool,
    call_deafened: bool,
    call_participants: Vec<CallParticipant>,
    call_seconds: u64,
    call_notice: Option<String>,
    call_participants_open: bool,
    call_hand_raised: bool,
    call_grid_mode: bool,
    call_chat_open: bool,
    call_camera_enabled: bool,
    call_screen_share_enabled: bool,
    call_share_options_open: bool,
    call_share_quality: String,
    call_capture_window: bool,
    call_capture_sources: Vec<CallCaptureSource>,
    call_capture_sources_loading: bool,
    call_selected_source_id: Option<u64>,
    call_share_audio_enabled: bool,
    call_video_frames: HashMap<String, Arc<Image>>,
}

impl PlaynoryDesktop {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let email_input = make_auth_input(window, cx, "Seu e-mail", false);
        let password_input = make_auth_input(window, cx, "Sua senha", true);
        let username_input = make_auth_input(window, cx, "Nome de jogador", false);
        let custom_accent_input = make_auth_input(window, cx, "Ex.: #E6E8EC", false);
        let message_input = make_auth_input(window, cx, "Escreva uma mensagem...", false);
        let assistant_input = make_auth_input(window, cx, "Escreva sua dúvida...", false);
        let appearance = AppearanceSettings::load();

        let (auth_manager, auth_config_error) =
            match SupabaseConfig::from_build_environment() {
                Some(config) => match SupabaseAuthClient::new(config) {
                    Ok(client) => (Some(Arc::new(AuthSessionManager::new(client))), None),
                    Err(error) => (None, Some(error.to_string())),
                },
                None => (
                    None,
                    Some("Configuração pública do Supabase não encontrada. Confira o .env e compile novamente.".to_string()),
                ),
            };

        let social_client = SupabaseConfig::from_build_environment()
            .and_then(|config| SupabaseSocialClient::new(config).ok())
            .map(Arc::new);

        let assistant_client = SupabaseConfig::from_build_environment()
            .and_then(|config| SupabaseAssistantClient::new(config).ok())
            .map(Arc::new);

        let mut app = Self {
            section: Section::Friends,
            friends_tab: FriendsTab::Friends,
            selected_friend: None,
            selected_channel: None,
            community_channels: Vec::new(),
            community_channels_loading: false,
            community_channels_feedback: None,
            channel_messages: Vec::new(),
            channel_messages_loading: false,
            channel_messages_feedback: None,
            message_input,
            _message_input_subscription: None,
            message_sending: false,
            media_uploading: false,
            emoji_picker_open: false,
            notifications_open: false,
            profile_open: false,
            assistant_open: false,
            assistant_client,
            assistant_input,
            _assistant_input_subscription: None,
            assistant_messages: vec![AssistantChatMessage {
                role: AssistantMessageRole::Assistant,
                content: "Olá! Eu sou o Assistente Pessoal Gamer. Posso ajudar você a conhecer a Playnory, encontrar amigos, criar comunidades, usar as chamadas e conversar sobre jogos, tecnologia e muito mais. O que você precisa?".to_string(),
            }],
            assistant_loading: false,
            assistant_scroll_handle: ScrollHandle::new(),
            appearance_open: false,
            appearance,
            appearance_feedback: None,

            email_input,
            password_input,
            username_input,
            custom_accent_input,

            auth_manager,
            auth_config_error,
            auth_session: None,
            auth_mode: AuthMode::SignIn,
            auth_loading: false,
            auth_restoring: false,
            auth_feedback: None,

            social_client,
            friends: Vec::new(),
            current_profile: None,
            pending_requests: Vec::new(),
            social_loading: false,
            social_feedback: None,
            communities: Vec::new(),
            active_community: None,
            communities_loading: false,
            communities_feedback: None,
            call_controller: None,
            call_connecting: false,
            call_connected: false,
            call_microphone_enabled: false,
            call_deafened: false,
            call_participants: Vec::new(),
            call_seconds: 0,
            call_notice: None,
            call_participants_open: true,
            call_hand_raised: false,
            call_grid_mode: false,
            call_chat_open: false,
            call_camera_enabled: false,
            call_screen_share_enabled: false,
            call_share_options_open: false,
            call_share_quality: "720p30".to_string(),
            call_capture_window: false,
            call_capture_sources: Vec::new(),
            call_capture_sources_loading: false,
            call_selected_source_id: None,
            call_share_audio_enabled: true,
            call_video_frames: HashMap::new(),
        };

        let message_input_for_events = app.message_input.clone();
        app._message_input_subscription = Some(cx.subscribe_in(
            &message_input_for_events,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { secondary: false, shift: false }) {
                    this.send_channel_message(window, cx);
                }
            },
        ));

        let assistant_input_for_events = app.assistant_input.clone();
        app._assistant_input_subscription = Some(cx.subscribe_in(
            &assistant_input_for_events,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { secondary: false, shift: false }) {
                    this.send_assistant_message(window, cx);
                }
            },
        ));

        // Restaura automaticamente uma sessão salva no cofre seguro do Windows.
        if let Some(manager) = app.auth_manager.clone() {
            app.auth_restoring = true;
            cx.spawn(async move |view, cx| {
                let result = cx.background_spawn(async move { manager.restore_session() }).await;
                let _ = view.update(cx, |app, cx| {
                    app.auth_restoring = false;
                    match result {
                        Ok(Some(session)) => {
                            app.auth_session = Some(session);
                            app.auth_feedback = None;
                            app.load_social_data(cx);
                        }
                        Ok(None) => {}
                        Err(error) => {
                            app.auth_feedback = Some(format!("Não foi possível restaurar a sessão: {error}"));
                        }
                    }
                    cx.notify();
                });
            }).detach();
        }

        app
    }

    fn load_social_data(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.auth_session.as_ref() else { return; };
        let Some(user_id) = session.user().map(|user| user.id().to_string()) else {
            self.social_feedback = Some("Não foi possível identificar sua conta.".to_string());
            cx.notify();
            return;
        };
        let Some(client) = self.social_client.clone() else {
            self.social_feedback = Some("O serviço social não está configurado.".to_string());
            cx.notify();
            return;
        };

        let token = session.access_token().to_string();
        self.load_communities(cx);
        self.social_loading = true;
        self.social_feedback = None;
        cx.notify();

        cx.spawn(async move |view, cx| {
            let result = cx.background_spawn(async move {
                let friendships = client.load_friendships(&token, &user_id)?;
                let mut user_ids: Vec<String> = friendships.iter()
                    .filter(|item| item.status == "accepted" ||
                        (item.status == "pending" && item.addressee_id == user_id))
                    .map(|item| if item.requester_id == user_id {
                        item.addressee_id.clone()
                    } else {
                        item.requester_id.clone()
                    })
                    .collect();
                user_ids.push(user_id.clone());
                user_ids.sort();
                user_ids.dedup();

                let profiles = client.load_profiles(&token, &user_ids)?;
                let current_profile = profiles.iter()
                    .find(|profile| profile.id.as_str() == user_id.as_str())
                    .cloned();

                let friends = friendships.iter()
                    .filter(|item| item.status == "accepted")
                    .filter_map(|item| {
                        let friend_id = if item.requester_id == user_id {
                            &item.addressee_id
                        } else {
                            &item.requester_id
                        };
                        profiles.iter().find(|profile| &profile.id == friend_id).cloned()
                    })
                    .collect::<Vec<_>>();

                let pending = friendships.iter()
                    .filter(|item| item.status == "pending" && item.addressee_id == user_id)
                    .filter_map(|item| {
                        profiles.iter().find(|profile| profile.id == item.requester_id)
                            .cloned().map(|profile| ((*item).clone(), profile))
                    })
                    .collect::<Vec<_>>();

                Ok::<_, playnory_native_core::social::SocialError>((friends, pending, current_profile))
            }).await;

            let _ = view.update(cx, |app, cx| {
                app.social_loading = false;
                match result {
                    Ok((friends, pending, current_profile)) => {
                        app.current_profile = current_profile;
                        if let Some(selected_id) = app.selected_friend.as_deref() {
                            if !friends.iter().any(|friend| friend.id == selected_id) {
                                app.selected_friend = None;
                            }
                        }
                        app.friends = friends;
                        app.pending_requests = pending;
                        app.social_feedback = None;
                    }
                    Err(error) => {
                        app.current_profile = None;
                        app.social_feedback = Some(error.to_string());
                    }
                }
                cx.notify();
            });
        }).detach();
    }

    fn load_communities(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.auth_session.as_ref() else { return; };
        let Some(user_id) = session.user().map(|user| user.id().to_string()) else { return; };
        let Some(client) = self.social_client.clone() else { return; };

        let token = session.access_token().to_string();
        self.communities_loading = true;
        self.communities_feedback = None;
        cx.notify();

        cx.spawn(async move |view, cx| {
            let result = cx.background_spawn(async move {
                client.load_communities(&token, &user_id)
            }).await;

            let _ = view.update(cx, |app, cx| {
                app.communities_loading = false;
                match result {
                    Ok(communities) => {
                        let previous = app.active_community.clone();
                        app.active_community = previous
                            .filter(|id| communities.iter().any(|community| &community.id == id))
                            .or_else(|| communities.first().map(|community| community.id.clone()));
                        app.communities = communities;
                        app.communities_feedback = None;
                        if let Some(community_id) = app.active_community.clone() {
                            app.load_community_channels(&community_id, cx);
                        } else {
                            app.community_channels.clear();
                            app.selected_channel = None;
                        }
                    }
                    Err(error) => {
                        app.communities_feedback = Some(error.to_string());
                    }
                }
                cx.notify();
            });
        }).detach();
    }

    fn select_community(&mut self, community_id: String, cx: &mut Context<Self>) {
        let changed = self.active_community.as_deref() != Some(community_id.as_str());
        self.section = Section::Communities;
        self.active_community = Some(community_id.clone());
        self.notifications_open = false;
        self.profile_open = false;

        if changed {
            self.selected_channel = None;
            self.community_channels.clear();
            self.channel_messages.clear();
            self.channel_messages_loading = false;
            self.channel_messages_feedback = None;
            self.load_community_channels(&community_id, cx);
        }
        cx.notify();
    }

    fn load_community_channels(&mut self, community_id: &str, cx: &mut Context<Self>) {
        let Some(session) = self.auth_session.as_ref() else { return; };
        let Some(client) = self.social_client.clone() else {
            self.community_channels_feedback = Some("O serviço de comunidades não está configurado.".to_string());
            cx.notify();
            return;
        };

        let token = session.access_token().to_string();
        let community_id = community_id.to_string();
        self.community_channels_loading = true;
        self.community_channels_feedback = None;
        cx.notify();

        cx.spawn(async move |view, cx| {
            let requested_id = community_id.clone();
            let result = cx.background_spawn(async move {
                client.load_channels(&token, &community_id)
            }).await;

            let _ = view.update(cx, |app, cx| {
                if app.active_community.as_deref() != Some(requested_id.as_str()) {
                    return;
                }

                app.community_channels_loading = false;
                match result {
                    Ok(channels) => {
                        let previous = app.selected_channel.clone();
                        app.selected_channel = previous
                            .filter(|id| channels.iter().any(|channel| &channel.id == id))
                            .or_else(|| channels.iter()
                                .find(|channel| channel.channel_type.as_deref() != Some("voice"))
                                .or_else(|| channels.first())
                                .map(|channel| channel.id.clone()));
                        app.community_channels = channels;
                        app.community_channels_feedback = None;
                        if let Some(channel_id) = app.selected_channel.clone() {
                            let is_voice = app.community_channels.iter()
                                .find(|channel| channel.id == channel_id)
                                .and_then(|channel| channel.channel_type.as_deref())
                                == Some("voice");
                            if is_voice {
                                app.channel_messages.clear();
                                app.channel_messages_loading = false;
                            } else {
                                app.load_channel_messages(&channel_id, cx);
                            }
                        } else {
                            app.channel_messages.clear();
                        }
                    }
                    Err(error) => {
                        app.community_channels.clear();
                        app.selected_channel = None;
                        app.channel_messages.clear();
                        app.channel_messages_loading = false;
                        app.channel_messages_feedback = None;
                        app.community_channels_feedback = Some(error.to_string());
                    }
                }
                cx.notify();
            });
        }).detach();
    }

    fn select_channel(&mut self, channel_id: String, cx: &mut Context<Self>) {
        let is_voice = self.community_channels.iter()
            .find(|channel| channel.id == channel_id)
            .and_then(|channel| channel.channel_type.as_deref())
            == Some("voice");
        let changed = self.selected_channel.as_deref() != Some(channel_id.as_str());
        self.selected_channel = Some(channel_id.clone());
        self.emoji_picker_open = false;

        if changed {
            self.channel_messages.clear();
            self.channel_messages_feedback = None;
            if is_voice {
                self.channel_messages_loading = false;
                self.channel_messages.clear();
                self.channel_messages_feedback = None;
            } else {
                self.load_channel_messages(&channel_id, cx);
            }
        }
        cx.notify();
    }

    fn load_channel_messages(&mut self, channel_id: &str, cx: &mut Context<Self>) {
        let Some(session) = self.auth_session.as_ref() else { return; };
        let Some(client) = self.social_client.clone() else {
            self.channel_messages_feedback = Some("O serviço de mensagens não está configurado.".to_string());
            cx.notify();
            return;
        };

        let token = session.access_token().to_string();
        let channel_id = channel_id.to_string();
        self.channel_messages_loading = true;
        self.channel_messages_feedback = None;
        cx.notify();

        cx.spawn(async move |view, cx| {
            let requested_channel = channel_id.clone();
            let result = cx.background_spawn(async move {
                client.load_channel_messages(&token, &channel_id)
            }).await;

            let _ = view.update(cx, |app, cx| {
                if app.selected_channel.as_deref() != Some(requested_channel.as_str()) {
                    return;
                }
                app.channel_messages_loading = false;
                match result {
                    Ok(messages) => {
                        app.channel_messages = messages;
                        app.channel_messages_feedback = None;
                    }
                    Err(error) => {
                        app.channel_messages.clear();
                        app.channel_messages_feedback = Some(error.to_string());
                    }
                }
                cx.notify();
            });
        }).detach();
    }


    fn join_call(&mut self, cx: &mut Context<Self>) {
        if self.call_connecting || self.call_connected {
            return;
        }

        let Some(community_id) = self.active_community.clone() else {
            self.call_notice = Some("Selecione uma comunidade antes de entrar na call.".to_string());
            cx.notify();
            return;
        };
        let is_voice_channel = self.selected_channel.as_deref()
            .and_then(|channel_id| self.community_channels.iter().find(|channel| channel.id == channel_id))
            .and_then(|channel| channel.channel_type.as_deref()) == Some("voice");
        if !is_voice_channel {
            self.call_notice = Some("Selecione um canal de voz para iniciar a chamada.".to_string());
            cx.notify();
            return;
        }

        let Some(session) = self.auth_session.as_ref() else {
            self.call_notice = Some("Sua sessão expirou. Entre novamente na Playnory.".to_string());
            cx.notify();
            return;
        };
        let Some(config) = SupabaseConfig::from_build_environment() else {
            self.call_notice = Some("A configuração do Supabase não está disponível.".to_string());
            cx.notify();
            return;
        };
        let _ = dotenvy::dotenv();
        let livekit_url = std::env::var("PLAYNORY_LIVEKIT_URL")
            .or_else(|_| std::env::var("VITE_LIVEKIT_URL"))
            .ok()
            .or_else(|| option_env!("PLAYNORY_LIVEKIT_URL").map(str::to_string))
            .or_else(|| option_env!("VITE_LIVEKIT_URL").map(str::to_string));
        let Some(livekit_url) = livekit_url.filter(|value| !value.trim().is_empty()) else {
            self.call_notice = Some("Endereço do LiveKit não configurado. Confira VITE_LIVEKIT_URL no .env ou defina PLAYNORY_LIVEKIT_URL no ambiente.".to_string());
            cx.notify();
            return;
        };

        let access_token = session.access_token().to_string();
        let display_name = self.current_profile.as_ref()
            .map(|profile| profile.username.clone())
            .unwrap_or_else(|| "Jogador".to_string());
        let room_name = format!("community-{community_id}");

        let (controller, mut event_rx) = CallController::start(
            config.project_url().to_string(),
            config.publishable_key().to_string(),
            access_token,
            livekit_url,
            room_name,
            display_name,
        );
        self.call_controller = Some(controller);
        self.call_connecting = true;
        self.call_notice = Some("Conectando à sala segura...".to_string());
        self.call_seconds = 0;
        self.call_participants.clear();
        cx.notify();

        cx.spawn(async move |view, cx| {
            while let Some(event) = event_rx.recv().await {
                let _ = view.update(cx, |app, cx| {
                    match event {
                        CallEvent::Connected => {
                            app.call_connecting = false;
                            app.call_connected = true;
                            app.call_microphone_enabled = false;
                            app.call_deafened = false;
                            app.call_seconds = 0;
                            app.call_notice = Some("Você entrou na chamada.".to_string());
                        }
                        CallEvent::Participants(participants) => {
                            app.call_participants = participants;
                        }
                        CallEvent::CaptureSources { capture_window, sources } => {
                            app.call_capture_sources_loading = false;
                            app.call_capture_window = capture_window;
                            app.call_capture_sources = sources;
                            if !app.call_capture_sources.iter().any(|source| {
                                Some(source.id) == app.call_selected_source_id
                            }) {
                                app.call_selected_source_id =
                                    app.call_capture_sources.first().map(|source| source.id);
                            }
                            if app.call_capture_sources.is_empty() {
                                app.call_notice = Some(if capture_window {
                                    "Não encontrei janelas disponíveis para compartilhar.".to_string()
                                } else {
                                    "Não encontrei telas disponíveis para compartilhar.".to_string()
                                });
                            } else {
                                app.call_notice = None;
                            }
                        }
                        CallEvent::MicrophoneChanged(enabled) => {
                            app.call_microphone_enabled = enabled;
                        }
                        CallEvent::DeafenedChanged(deafened) => {
                            app.call_deafened = deafened;
                        }
                        CallEvent::CameraChanged(enabled) => {
                            app.call_camera_enabled = enabled;
                        }
                        CallEvent::ScreenShareChanged(enabled) => {
                            app.call_screen_share_enabled = enabled;
                            if !enabled {
                                app.call_share_options_open = false;
                            }
                        }
                        CallEvent::VideoFrame { identity, source, jpeg } => {
                            let kind = match source {
                                CallVideoSource::Camera => "camera",
                                CallVideoSource::Screen => "screen",
                            };
                            app.call_video_frames.insert(
                                format!("{identity}:{kind}"),
                                Arc::new(Image::from_bytes(ImageFormat::Jpeg, jpeg)),
                            );
                        }
                        CallEvent::VideoTrackRemoved { identity, source } => {
                            let kind = match source {
                                CallVideoSource::Camera => "camera",
                                CallVideoSource::Screen => "screen",
                            };
                            app.call_video_frames.remove(&format!("{identity}:{kind}"));
                        }
                        CallEvent::Tick(seconds) => {
                            app.call_seconds = seconds;
                        }
                        CallEvent::Notice(message) => {
                            app.call_notice = Some(message);
                        }
                        CallEvent::Failed(message) => {
                            app.call_connecting = false;
                            app.call_connected = false;
                            app.call_controller = None;
                            app.call_microphone_enabled = false;
                            app.call_deafened = false;
                            app.call_hand_raised = false;
                            app.call_camera_enabled = false;
                            app.call_screen_share_enabled = false;
                            app.call_share_options_open = false;
                            app.call_capture_sources.clear();
                            app.call_capture_sources_loading = false;
                            app.call_selected_source_id = None;
                            app.call_participants.clear();
                            app.call_video_frames.clear();
                            app.call_seconds = 0;
                            app.call_notice = Some(message);
                        }
                        CallEvent::Disconnected => {
                            app.call_connecting = false;
                            app.call_connected = false;
                            app.call_controller = None;
                            app.call_microphone_enabled = false;
                            app.call_deafened = false;
                            app.call_hand_raised = false;
                            app.call_camera_enabled = false;
                            app.call_screen_share_enabled = false;
                            app.call_share_options_open = false;
                            app.call_capture_sources.clear();
                            app.call_capture_sources_loading = false;
                            app.call_selected_source_id = None;
                            app.call_participants.clear();
                            app.call_video_frames.clear();
                            app.call_seconds = 0;
                        }
                    }
                    cx.notify();
                });
            }
        }).detach();
    }

    fn set_call_camera(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if let Some(controller) = self.call_controller.as_ref() {
            controller.set_camera(enabled);
            self.call_notice = Some(if enabled {
                "Ativando câmera...".to_string()
            } else {
                "Desativando câmera...".to_string()
            });
            cx.notify();
        }
    }

    fn load_call_capture_sources(&mut self, capture_window: bool, cx: &mut Context<Self>) {
        if let Some(controller) = self.call_controller.as_ref() {
            self.call_capture_window = capture_window;
            self.call_capture_sources.clear();
            self.call_selected_source_id = None;
            self.call_capture_sources_loading = true;
            controller.list_capture_sources(capture_window);
            cx.notify();
        }
    }

    fn set_call_screen_share(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if let Some(controller) = self.call_controller.as_ref() {
            controller.set_screen_share(
                enabled,
                self.call_share_quality.clone(),
                self.call_capture_window,
                self.call_selected_source_id,
                self.call_share_audio_enabled,
            );
            self.call_notice = Some(if enabled {
                "Preparando transmissão...".to_string()
            } else {
                "Encerrando transmissão...".to_string()
            });
            cx.notify();
        }
    }

    fn leave_call(&mut self, cx: &mut Context<Self>) {
        if let Some(controller) = self.call_controller.as_ref() {
            controller.leave();
            self.call_notice = Some("Encerrando a chamada...".to_string());
            cx.notify();
        }
    }

    fn set_call_microphone(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if let Some(controller) = self.call_controller.as_ref() {
            controller.set_microphone(enabled);
            self.call_microphone_enabled = enabled;
            self.call_notice = None;
            cx.notify();
        }
    }

    fn set_call_deafened(&mut self, deafened: bool, cx: &mut Context<Self>) {
        if let Some(controller) = self.call_controller.as_ref() {
            controller.set_deafened(deafened);
            self.call_deafened = deafened;
            self.call_notice = None;
            cx.notify();
        }
    }

    fn send_assistant_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let raw_message = self.assistant_input.read(cx).value().to_string();
        self.submit_assistant_text(raw_message, window, cx);
    }

    fn submit_assistant_text(
        &mut self,
        raw_message: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let message = raw_message.trim().to_string();
        if message.is_empty() || self.assistant_loading {
            return;
        }

        if message.chars().count() > 1000 {
            self.assistant_messages.push(AssistantChatMessage {
                role: AssistantMessageRole::Assistant,
                content: "Sua mensagem é muito longa. Tente resumir.".to_string(),
            });
            cx.notify();
            return;
        }

        let Some(session) = self.auth_session.as_ref() else {
            self.assistant_messages.push(AssistantChatMessage {
                role: AssistantMessageRole::Assistant,
                content: "Sua sessão expirou. Entre novamente na Playnory para conversar com o assistente.".to_string(),
            });
            cx.notify();
            return;
        };
        let token = session.access_token().to_string();

        let Some(client) = self.assistant_client.clone() else {
            self.assistant_messages.push(AssistantChatMessage {
                role: AssistantMessageRole::Assistant,
                content: "A integração com o Supabase não está configurada. Confira as variáveis de ambiente e compile novamente.".to_string(),
            });
            cx.notify();
            return;
        };

        // O App.jsx envia as últimas 10 mensagens; a Edge Function limita
        // o contexto final às últimas 8, mantendo o mesmo contrato.
        let history = self.assistant_messages
            .iter()
            .rev()
            .take(10)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .map(|item| AssistantHistoryItem {
                role: match item.role {
                    AssistantMessageRole::User => "user".to_string(),
                    AssistantMessageRole::Assistant => "assistant".to_string(),
                },
                content: item.content.clone(),
            })
            .collect::<Vec<_>>();

        self.assistant_messages.push(AssistantChatMessage {
            role: AssistantMessageRole::User,
            content: message.clone(),
        });
        self.assistant_loading = true;
        self.assistant_scroll_handle.scroll_to_bottom();
        let input = self.assistant_input.clone();
        input.update(cx, |state, cx| state.set_value("", window, cx));
        cx.notify();

        cx.spawn(async move |view, cx| {
            let result = cx.background_spawn(async move {
                client.send_message(&token, &message, &history)
            }).await;

            let _ = view.update(cx, |app, cx| {
                app.assistant_loading = false;
                let content = match result {
                    Ok(reply) => reply,
                    Err(error) => format!(
                        "Não consegui responder agora. {}",
                        error
                    ),
                };
                app.assistant_messages.push(AssistantChatMessage {
                    role: AssistantMessageRole::Assistant,
                    content,
                });
                app.assistant_scroll_handle.scroll_to_bottom();
                cx.notify();
            });
        }).detach();
    }

    fn send_channel_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.message_sending || self.media_uploading { return; }
        let submitted_content = self.message_input.read(cx).value().to_string();
        let content = submitted_content.trim().to_string();
        if content.is_empty() { return; }

        let Some(channel_id) = self.selected_channel.clone() else {
            self.channel_messages_feedback = Some("Escolha um canal de texto antes de enviar.".to_string());
            cx.notify();
            return;
        };
        if self.community_channels.iter()
            .find(|channel| channel.id == channel_id)
            .and_then(|channel| channel.channel_type.as_deref()) == Some("voice")
            && !self.call_chat_open
        {
            return;
        }
        let Some(session) = self.auth_session.as_ref() else { return; };
        let Some(user_id) = session.user().map(|user| user.id().to_string()) else { return; };
        let Some(client) = self.social_client.clone() else {
            self.channel_messages_feedback = Some("O serviço de mensagens não está configurado.".to_string());
            cx.notify();
            return;
        };

        let token = session.access_token().to_string();
        let submitted_content = submitted_content.clone();
        let request_channel_id = channel_id.clone();
        self.message_sending = true;
        self.channel_messages_feedback = None;
        self.emoji_picker_open = false;
        cx.notify();

        cx.spawn_in(window, async move |view, cx| {
            let result = cx.background_spawn(async move {
                client.send_channel_message(&token, &request_channel_id, &user_id, &content)
            }).await;

            let _ = view.update_in(cx, |app, window, cx| {
                app.message_sending = false;
                if app.selected_channel.as_deref() == Some(channel_id.as_str()) {
                    match result {
                        Ok(messages) => {
                            app.channel_messages = messages;
                            app.channel_messages_feedback = None;
                            let input = app.message_input.clone();
                            if input.read(cx).value() == submitted_content {
                                input.update(cx, |state, cx| state.set_value("", window, cx));
                            }
                        }
                        Err(error) => {
                            app.channel_messages_feedback = Some(error.to_string());
                        }
                    }
                }
                cx.notify();
            });
        }).detach();
    }

    fn pick_channel_attachment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.message_sending || self.media_uploading { return; }
        let Some(channel_id) = self.selected_channel.clone() else {
            self.channel_messages_feedback = Some("Escolha um canal antes de anexar mídia.".to_string());
            cx.notify();
            return;
        };
        if self.community_channels.iter()
            .find(|channel| channel.id == channel_id)
            .and_then(|channel| channel.channel_type.as_deref()) == Some("voice") {
            return;
        }
        let Some(session) = self.auth_session.as_ref() else { return; };
        let Some(user_id) = session.user().map(|user| user.id().to_string()) else { return; };
        let Some(client) = self.social_client.clone() else {
            self.channel_messages_feedback = Some("O serviço de anexos não está configurado.".to_string());
            cx.notify();
            return;
        };

        let token = session.access_token().to_string();
        let caption = self.message_input.read(cx).value().to_string();
        let upload_channel_id = channel_id.clone();
        let paths_receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Selecionar foto, GIF ou vídeo".into()),
        });

        self.media_uploading = true;
        self.channel_messages_feedback = None;
        self.emoji_picker_open = false;
        cx.notify();

        cx.spawn_in(window, async move |view, cx| {
            let file_path = match paths_receiver.await {
                Ok(Ok(Some(mut paths))) => paths.pop(),
                _ => None,
            };

            let Some(file_path) = file_path else {
                let _ = view.update_in(cx, |app, _, cx| {
                    app.media_uploading = false;
                    cx.notify();
                });
                return;
            };

            let upload_caption = caption.clone();
            let result = cx.background_spawn(async move {
                client.upload_channel_attachment(
                    &token,
                    &upload_channel_id,
                    &user_id,
                    &file_path,
                    &upload_caption,
                )
            }).await;

            let _ = view.update_in(cx, |app, window, cx| {
                app.media_uploading = false;
                if app.selected_channel.as_deref() == Some(channel_id.as_str()) {
                    match result {
                        Ok(messages) => {
                            app.channel_messages = messages;
                            app.channel_messages_feedback = None;
                            let input = app.message_input.clone();
                            if input.read(cx).value() == caption {
                                input.update(cx, |state, cx| state.set_value("", window, cx));
                            }
                        }
                        Err(error) => app.channel_messages_feedback = Some(error.to_string()),
                    }
                }
                cx.notify();
            });
        }).detach();
    }

    fn append_chat_emoji(&mut self, emoji: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.message_input.read(cx).value().to_string();
        self.message_input.update(cx, |state, cx| {
            state.replace_all(format!("{current}{emoji}"), window, cx);
        });
        self.emoji_picker_open = false;
        cx.notify();
    }

    fn submit_auth(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.auth_loading || self.auth_restoring { return; }
        let Some(manager) = self.auth_manager.clone() else {
            self.auth_feedback = self.auth_config_error.clone();
            cx.notify();
            return;
        };
        let email = self.email_input.read(cx).value().to_string();
        let password = self.password_input.read(cx).value().to_string();
        let username = self.username_input.read(cx).value().to_string();
        let mode = self.auth_mode;
        self.auth_loading = true;
        self.auth_feedback = None;
        cx.notify();

        cx.spawn(async move |view, cx| {
            let result = cx.background_spawn(async move {
                match mode {
                    AuthMode::SignIn => manager.sign_in(&email, &password).map(AuthCompletion::SignedIn),
                    AuthMode::SignUp => manager.sign_up(&email, &password, &username).map(|outcome| match outcome {
                        SignUpOutcome::SignedIn(session) => AuthCompletion::SignedIn(session),
                        SignUpOutcome::EmailConfirmationRequired => AuthCompletion::EmailConfirmationRequired,
                    }),
                }
            }).await;

            let _ = view.update(cx, |app, cx| {
                app.auth_loading = false;
                match result {
                    Ok(AuthCompletion::SignedIn(session)) => {
                        app.auth_session = Some(session);
                        app.auth_feedback = None;
                        app.load_social_data(cx);
                    }
                    Ok(AuthCompletion::EmailConfirmationRequired) => {
                        app.auth_feedback = Some("Conta criada! Confira seu e-mail para confirmar o cadastro antes de entrar.".to_string());
                    }
                    Err(error) => app.auth_feedback = Some(error.to_string()),
                }
                cx.notify();
            });
        }).detach();
    }

    fn render_auth_screen(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let colors = self.appearance.colors();
        let title = match self.auth_mode {
            AuthMode::SignIn => "Bem-vindo de volta",
            AuthMode::SignUp => "Crie sua conta",
        };
        let action_label = match self.auth_mode {
            AuthMode::SignIn => "Entrar na Playnory",
            AuthMode::SignUp => "Criar minha conta",
        };

        let mut panel = div().w(px(440.0)).p_5().rounded_lg()
            .border_1().border_color(rgb(colors.border)).bg(rgb(colors.panel))
            .flex().flex_col().gap_3()
            .child(brand_mark(colors))
            .child(div().text_xl().text_color(rgb(colors.text)).child(title))
            .child(div().text_sm().text_color(rgb(colors.muted))
                .child("Entre para encontrar sua equipe, conversar e jogar junto."));

        if self.auth_mode == AuthMode::SignUp {
            panel = panel.child(field_label("Nome de jogador", colors)).child(input_shell(Input::new(&self.username_input), colors));
        }
        panel = panel
            .child(field_label("E-mail", colors)).child(input_shell(Input::new(&self.email_input), colors))
            .child(field_label("Senha", colors)).child(input_shell(Input::new(&self.password_input), colors));

        if self.auth_restoring {
            panel = panel.child(div().text_xs().text_color(rgb(colors.muted)).child("Verificando sua sessão salva..."));
        }
        if let Some(message) = self.auth_feedback.as_ref().or(self.auth_config_error.as_ref()) {
            panel = panel.child(feedback_text(message.clone(), colors));
        }

        panel = panel.child(primary_action(if self.auth_loading { "Conectando..." } else { action_label }, "auth-submit", colors)
            .on_click(cx.listener(|app, _, window, cx| app.submit_auth(window, cx))));
        panel = panel.child(text_action(match self.auth_mode {
            AuthMode::SignIn => "Ainda não tem conta? Criar conta",
            AuthMode::SignUp => "Já tem uma conta? Entrar",
        }, "auth-mode-toggle", colors).on_click(cx.listener(|app, _, _, cx| {
            app.auth_mode = match app.auth_mode { AuthMode::SignIn => AuthMode::SignUp, AuthMode::SignUp => AuthMode::SignIn };
            app.auth_feedback = None;
            cx.notify();
        })));

        div().size_full().flex().items_center().justify_center().bg(rgb(colors.background)).child(panel).into_any_element()
    }

    fn render_context_panel(&self, colors: Colors, cx: &mut Context<Self>) -> gpui::AnyElement {
        match self.section {
            Section::Friends => self.render_friends_panel(colors, cx).into_any_element(),
            Section::SquadIq => self.render_squad_iq_panel(colors).into_any_element(),
            Section::SquadBoard => self.render_squad_board_panel(colors).into_any_element(),
            Section::ReplayRoom => self.render_replay_panel(colors).into_any_element(),
            Section::Communities => self.render_communities_panel(colors, cx).into_any_element(),
        }
    }

    fn render_friends_panel(&self, colors: Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let mut list = div().flex().flex_col().gap_2();
        match self.friends_tab {
            FriendsTab::Friends => {
                if self.social_loading {
                    list = list.child(info_card("Carregando amigos", "Sincronizando suas conexões.", colors));
                } else if let Some(error) = self.social_feedback.as_ref() {
                    list = list.child(feedback_card(error.clone(), colors));
                } else if self.friends.is_empty() {
                    list = list.child(info_card("Você ainda não tem amigos", "Quando aceitar ou receber uma solicitação, os perfis aparecerão aqui.", colors));
                } else {
                    for friend in &self.friends {
                        list = list.child(friend_row(
                            friend.id.clone(), friend.username.clone(), friend.avatar_url.clone(),
                            self.selected_friend.as_deref() == Some(friend.id.as_str()), colors, cx,
                        ));
                    }
                }
            }
            FriendsTab::Pending => {
                if self.social_loading {
                    list = list.child(info_card("Carregando solicitações", "Verificando pedidos recebidos.", colors));
                } else if self.pending_requests.is_empty() {
                    list = list.child(info_card("Nenhum pedido pendente", "Quando alguém enviar uma solicitação, ela aparecerá aqui.", colors));
                } else {
                    for (request, profile) in &self.pending_requests {
                        list = list.child(pending_friend_card(request, profile, colors));
                    }
                }
            }
            FriendsTab::Add => {
                list = list.child(info_card("Encontrar jogadores", "A busca por nome de jogador está prevista no serviço social. A tela não envia pedidos fictícios.", colors));
            }
        }

        div().w(px(292.0)).flex_none().flex().flex_col().gap_3().p_3().bg(rgb(colors.panel))
            .child(section_heading("Amigos & PV", "Suas conexões e conversas", colors))
            .child(div().flex().gap_1()
                .child(friends_tab_button("Amigos", FriendsTab::Friends, self.friends_tab, colors, cx))
                .child(friends_tab_button("Pendentes", FriendsTab::Pending, self.friends_tab, colors, cx))
                .child(friends_tab_button("Adicionar", FriendsTab::Add, self.friends_tab, colors, cx)))
            .child(small_label(match self.friends_tab {
                FriendsTab::Friends => "CONVERSAS E AMIGOS",
                FriendsTab::Pending => "PEDIDOS DE AMIZADE",
                FriendsTab::Add => "ENCONTRAR JOGADORES",
            }, colors))
            .child(list)
            .child(div().flex_1())
            .child(div().flex().items_center().justify_between()
                .child(div().text_xs().text_color(rgb(colors.muted)).child(format!("{} amigos", self.friends.len())))
                .child(text_action("Atualizar", "refresh-social", colors).on_click(cx.listener(|this, _, _, cx| this.load_social_data(cx)))))
    }

    fn render_squad_iq_panel(&self, colors: Colors) -> impl IntoElement {
        div().w(px(292.0)).flex_none().flex().flex_col().gap_3().p_3().bg(rgb(colors.panel))
            .child(section_heading("Squad IQ", "Descoberta de equipe", colors))
            .child(small_label("PREFERÊNCIAS DE JOGO", colors))
            .child(info_card("Jogo", "Preferências de jogo serão conectadas ao perfil Squad IQ.", colors))
            .child(info_card("Estilo", "Casual, competitivo ou ambos.", colors))
            .child(info_card("Experiência", "Nível de habilidade e função preferida.", colors))
            .child(info_card("Comunicação", "Disponibilidade para conversar por voz.", colors))
            .child(div().flex_1())
            .child(info_card("Compatibilidade", "A descoberta de jogadores depende da tabela squad_preferences e do serviço de compatibilidade.", colors))
    }

    fn render_squad_board_panel(&self, colors: Colors) -> impl IntoElement {
        div().w(px(292.0)).flex_none().flex().flex_col().gap_3().p_3().bg(rgb(colors.panel))
            .child(section_heading("Squad Board", "Preparação da equipe", colors))
            .child(small_label("PLANO DA PARTIDA", colors))
            .child(info_card("Operação", "Organize o objetivo e a estratégia da equipe.", colors))
            .child(info_card("Jogo e mapa", "O mapa correto depende do jogo selecionado.", colors))
            .child(info_card("Participantes", "Funções e prontidão dos integrantes.", colors))
            .child(div().flex_1())
            .child(info_card("Quadro tático", "A versão web salva esse quadro localmente. A persistência GPUI será portada para o núcleo nativo.", colors))
    }

    fn render_replay_panel(&self, colors: Colors) -> impl IntoElement {
        div().w(px(292.0)).flex_none().flex().flex_col().gap_3().p_3().bg(rgb(colors.panel))
            .child(section_heading("Replay Room", "Análise de partidas", colors))
            .child(small_label("SESSÃO ATUAL", colors))
            .child(info_card("Gravação", "Selecione um vídeo local para revisar a partida.", colors))
            .child(info_card("Marcadores", "Destaques, decisões e momentos importantes.", colors))
            .child(div().flex_1())
            .child(info_card("Arquivos locais", "O seletor de arquivos e o player de vídeo exigem integração nativa adicional.", colors))
    }

    fn render_communities_panel(&self, colors: Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let selected_community = self.active_community.as_deref()
            .and_then(|id| self.communities.iter().find(|community| community.id == id));
        let community_name = selected_community
            .map(|community| community.name.clone())
            .unwrap_or_else(|| "Comunidade".to_string());

        let mut text_channels = div().flex().flex_col().gap_1();
        let mut voice_channels = div().flex().flex_col().gap_1();

        if self.communities_loading {
            text_channels = text_channels.child(info_card(
                "Carregando comunidades",
                "Buscando suas comunidades.",
                colors,
            ));
        } else if let Some(error) = self.communities_feedback.as_ref() {
            text_channels = text_channels.child(feedback_card(error.clone(), colors));
        } else if selected_community.is_none() {
            text_channels = text_channels.child(info_card(
                "Nenhuma comunidade selecionada",
                "Escolha uma comunidade pelos ícones do dock inferior.",
                colors,
            ));
        } else if self.community_channels_loading {
            text_channels = text_channels.child(info_card(
                "Carregando canais",
                "Buscando os canais desta comunidade.",
                colors,
            ));
        } else if let Some(error) = self.community_channels_feedback.as_ref() {
            text_channels = text_channels.child(feedback_card(error.clone(), colors));
        } else {
            let mut text_count = 0usize;
            let mut voice_count = 0usize;
            for channel in &self.community_channels {
                let is_voice = channel.channel_type.as_deref() == Some("voice");
                let selected = self.selected_channel.as_deref() == Some(channel.id.as_str());
                if is_voice {
                    voice_count += 1;
                    voice_channels = voice_channels.child(channel_button(
                        channel.name.clone(),
                        channel.id.clone(),
                        true,
                        selected,
                        colors,
                        cx,
                    ));
                } else {
                    text_count += 1;
                    text_channels = text_channels.child(channel_button(
                        channel.name.clone(),
                        channel.id.clone(),
                        false,
                        selected,
                        colors,
                        cx,
                    ));
                }
            }

            if text_count == 0 {
                text_channels = text_channels.child(div().px_2().py_2().text_xs()
                    .text_color(rgb(colors.muted)).child("Esta comunidade ainda não tem canais de texto."));
            }
            if voice_count == 0 {
                voice_channels = voice_channels.child(div().px_2().py_2().text_xs()
                    .text_color(rgb(colors.muted)).child("Nenhum canal de voz nesta comunidade."));
            }
        }

        div().w(px(292.0)).h_full().min_h(px(0.0)).overflow_hidden()
            .flex_none().flex().flex_col().gap_3().p_3().bg(rgb(colors.panel))
            .child(section_heading("Canais", &community_name, colors))
            .child(div().flex_1().min_h(px(0.0)).overflow_y_scrollbar()
                .flex().flex_col().gap_3()
                .child(small_label("CANAIS DE TEXTO", colors))
                .child(text_channels)
                .child(small_label("CANAIS DE VOZ", colors))
                .child(voice_channels))
            .child(text_action(
                if self.channel_messages_loading { "Atualizando conversa..." } else { "Atualizar conversa" },
                "refresh-channel-messages",
                colors,
            ).on_click(cx.listener(|this, _, _, cx| {
                if let Some(channel_id) = this.selected_channel.clone() {
                    this.load_channel_messages(&channel_id, cx);
                }
            })))
    }

    fn render_main_content(&self, colors: Colors, cx: &mut Context<Self>) -> gpui::AnyElement {
        match self.section {
            Section::Friends => self.render_friends_content(colors).into_any_element(),
            Section::SquadIq => self.render_squad_iq_content(colors).into_any_element(),
            Section::SquadBoard => self.render_squad_board_content(colors).into_any_element(),
            Section::ReplayRoom => self.render_replay_content(colors).into_any_element(),
            Section::Communities => self.render_communities_content(colors, cx).into_any_element(),
        }
    }

    fn render_friends_content(&self, colors: Colors) -> impl IntoElement {
        let selected_profile = self.selected_friend.as_deref().and_then(|selected_id| {
            self.friends
                .iter()
                .find(|friend| friend.id.as_str() == selected_id)
        });

        let conversation = match selected_profile {
            Some(friend) => div()
                .flex_1()
                .flex()
                .flex_col()
                .gap_3()
                .p_5()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(avatar_element(
                            friend.avatar_url.as_deref(),
                            &friend.username,
                            52.0,
                            colors,
                        ))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xl()
                                        .text_color(rgb(colors.text))
                                        .child(format!("Conversa com {}", friend.username)),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(rgb(colors.muted))
                                        .child("Amigo da sua lista"),
                                ),
                        ),
                )
                .child(
                    div()
                        .flex_1()
                        .items_center()
                        .justify_center()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(
                            div()
                                .text_lg()
                                .text_color(rgb(colors.text))
                                .child("Suas conversas começam aqui"),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_color(rgb(colors.muted))
                                .child("A integração de mensagens privadas e tempo real ainda precisa ser portada para o serviço nativo."),
                        ),
                )
                .into_any_element(),
            None => div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .p_5()
                .child(
                    div()
                        .w(px(64.0))
                        .h(px(64.0))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_lg()
                        .bg(rgb(colors.card))
                        .text_lg()
                        .text_color(rgb(colors.accent))
                        .child("PV"),
                )
                .child(
                    div()
                        .text_xl()
                        .text_color(rgb(colors.text))
                        .child("Suas conversas começam aqui"),
                )
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(colors.muted))
                        .child("Escolha um amigo no painel ao lado para abrir uma conversa."),
                )
                .into_any_element(),
        };

        div()
            .flex_1()
            .flex()
            .flex_col()
            .bg(rgb(colors.background))
            .child(page_header(
                "Amigos & PV",
                "Converse e mantenha contato com seus amigos.",
                colors,
            ))
            .child(conversation)
            .child(
                div()
                    .flex_none()
                    .p_3()
                    .bg(rgb(colors.panel))
                    .child(info_card(
                        "Mensagens privadas",
                        "O envio, os anexos, emojis e a sincronização em tempo real serão ligados ao Supabase na etapa de serviço social.",
                        colors,
                    )),
            )
    }

    fn render_squad_iq_content(&self, colors: Colors) -> impl IntoElement {
        div().flex_1().flex().flex_col().bg(rgb(colors.background))
            .child(page_header("Playnory Squad IQ", "Encontre jogadores que combinam com seu jeito de jogar.", colors))
            .child(div().flex_1().flex().flex_col().gap_3().p_5()
                .child(info_card("Seu perfil de jogo", "Configure jogos favoritos, estilo, experiência, função e disponibilidade para voz.", colors))
                .child(info_card("Jogadores compatíveis", "O App.jsx calcula compatibilidade usando as preferências compartilhadas.", colors))
                .child(info_card("Descoberta de equipe", "A migração vai manter filtros, preferências e resultados reais, sem inserir jogadores fictícios.", colors)))
    }

    fn render_squad_board_content(&self, colors: Colors) -> impl IntoElement {
        div().flex_1().flex().flex_col().bg(rgb(colors.background))
            .child(page_header("Playnory Squad Board", "Planeje a partida e organize sua equipe.", colors))
            .child(div().flex_1().flex().flex_col().gap_3().p_5()
                .child(info_card("Operação da equipe", "Defina o jogo, o objetivo e o plano da partida.", colors))
                .child(div().flex().gap_3()
                    .child(div().flex_1().child(info_card("Jogadores e funções", "Participantes, funções e prontidão.", colors)))
                    .child(div().flex_1().child(info_card("Mapa tático", "Mapa, marcações e pontos estratégicos.", colors))))
                .child(div().flex().gap_3()
                    .child(div().flex_1().child(info_card("Estratégia", "Anotações e plano de execução.", colors)))
                    .child(div().flex_1().child(info_card("Checklist", "Objetivos e tarefas antes da partida.", colors)))))
    }

    fn render_replay_content(&self, colors: Colors) -> impl IntoElement {
        div().flex_1().flex().flex_col().bg(rgb(colors.background))
            .child(page_header("Playnory Replay Room", "Revise jogadas, registre momentos e prepare a próxima partida.", colors))
            .child(div().flex_1().flex().flex_col().gap_3().p_5()
                .child(div().flex_1().w_full().flex().items_center().justify_center().rounded_lg().border_1().border_color(rgb(colors.border)).bg(rgb(colors.card))
                    .child(div().text_lg().text_color(rgb(colors.muted)).child("Área de reprodução de vídeo")))
                .child(info_card("Timeline e marcações", "Os marcadores de momentos importantes serão exibidos nesta área.", colors))
                .child(info_card("Anotações da partida", "Registre boas jogadas, decisões e pontos de melhoria.", colors)))
    }

    fn render_call_chat_content(
        &self,
        colors: Colors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let mut chat = div().flex_1().min_h(px(0.0)).overflow_hidden()
            .flex().flex_col().gap_3();

        if self.channel_messages_loading {
            chat = chat.child(info_card(
                "Carregando chat da call",
                "Buscando as mensagens deste canal de voz.",
                colors,
            ));
        } else if let Some(error) = self.channel_messages_feedback.as_ref() {
            chat = chat.child(feedback_card(error.clone(), colors));
        } else if self.channel_messages.is_empty() {
            chat = chat.child(div().flex_1().flex().flex_col().items_center().justify_center().gap_2()
                .child(div().w(px(54.0)).h(px(54.0)).rounded_full()
                    .bg(rgb(colors.card)).border_1().border_color(rgb(colors.border))
                    .flex().items_center().justify_center()
                    .text_xl().text_color(rgb(colors.muted)).child("✦"))
                .child(div().text_lg().text_color(rgb(colors.text)).child("Conversa da call"))
                .child(div().text_sm().text_color(rgb(colors.muted))
                    .child("Compartilhe mensagens e links com quem está na chamada.")));
        } else {
            let mut messages = div().id("call-chat-message-history")
                .flex_1().min_h(px(0.0)).overflow_y_scrollbar()
                .flex().flex_col().gap_3().p_2();
            for message in &self.channel_messages {
                let username = message.profile.as_ref()
                    .map(|profile| profile.username.clone())
                    .unwrap_or_else(|| "Jogador".to_string());
                let avatar_url = message.profile.as_ref().and_then(|profile| profile.avatar_url.as_deref());
                let timestamp = message.created_at.as_deref()
                    .and_then(|value| value.split('T').nth(1))
                    .map(|value| value.chars().take(5).collect::<String>())
                    .unwrap_or_default();
                let mut message_body = div().flex().flex_col().gap_1().flex_1()
                    .child(div().flex().items_center().gap_2()
                        .child(div().text_sm().text_color(rgb(colors.text)).child(username.clone()))
                        .child(div().text_xs().text_color(rgb(colors.muted)).child(timestamp)));
                if !message.display_text.trim().is_empty() {
                    message_body = message_body.child(
                        div().text_sm().text_color(rgb(colors.text)).child(message.display_text.clone())
                    );
                }
                if let Some(attachment) = message.attachment.as_ref() {
                    let mime = attachment.mime_type.as_deref().unwrap_or("");
                    if mime.starts_with("image/") {
                        if let Some(url) = message.media_url.as_ref() {
                            message_body = message_body.child(
                                img(url.clone())
                                    .id(format!("call-chat-media-{}", message.id))
                                    .w(px(360.0)).h(px(260.0)).rounded_md()
                            );
                        } else {
                            message_body = message_body.child(div().text_xs().text_color(rgb(colors.muted))
                                .child("Anexo indisponível."));
                        }
                    } else {
                        message_body = message_body.child(
                            div().px_3().py_2().rounded_md().bg(rgb(colors.card))
                                .border_1().border_color(rgb(colors.border))
                                .text_xs().text_color(rgb(colors.muted))
                                .child(format!("Arquivo anexado: {}", attachment.name.as_deref().unwrap_or("Arquivo")))
                        );
                    }
                }
                messages = messages.child(div().w_full().flex().items_start().gap_3()
                    .child(avatar_element(avatar_url, &username, 36.0, colors))
                    .child(message_body));
            }
            chat = chat.child(messages);
        }

        if self.emoji_picker_open {
            let mut picker = div().w_full().flex().flex_wrap().gap_1().p_2()
                .border_1().border_color(rgb(colors.border)).rounded_md().bg(rgb(colors.card));
            for (index, emoji) in CHAT_EMOJIS.iter().enumerate() {
                let emoji_value = *emoji;
                picker = picker.child(
                    div().id(format!("call-chat-emoji-{index}")).w(px(32.0)).h(px(32.0))
                        .flex().items_center().justify_center().rounded_md().cursor_pointer()
                        .hover(|style| style.bg(rgb(colors.hover)))
                        .text_lg().child(emoji_value)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.append_chat_emoji(emoji_value, window, cx);
                        }))
                );
            }
            chat = chat.child(picker);
        }

        let composer = div().w_full().flex().items_center().gap_2().p_3()
            .border_1().border_color(rgb(colors.border)).rounded_lg().bg(rgb(colors.panel))
            .child(div().id("call-chat-attach").w(px(40.0)).h(px(42.0))
                .flex().items_center().justify_center().rounded_md().bg(rgb(colors.card))
                .border_1().border_color(rgb(colors.border)).hover(|style| style.bg(rgb(colors.hover)))
                .cursor_pointer().text_lg().text_color(rgb(colors.text)).child("＋")
                .on_click(cx.listener(|this, _, window, cx| this.pick_channel_attachment(window, cx))))
            .child(div().id("call-chat-emoji-toggle").w(px(40.0)).h(px(42.0))
                .flex().items_center().justify_center().rounded_md().bg(rgb(colors.card))
                .border_1().border_color(rgb(if self.emoji_picker_open { colors.accent } else { colors.border }))
                .hover(|style| style.bg(rgb(colors.hover))).cursor_pointer()
                .text_lg().text_color(rgb(colors.text)).child("☺")
                .on_click(cx.listener(|this, _, _, cx| {
                    this.emoji_picker_open = !this.emoji_picker_open;
                    cx.notify();
                })))
            .child(div().flex_1().h(px(44.0)).px_3().flex().items_center()
                .border_1().border_color(rgb(colors.border)).rounded_md().bg(rgb(colors.card))
                .child(Input::new(&self.message_input)))
            .child(div().id("call-chat-send").px_4().h(px(42.0))
                .flex().items_center().justify_center().rounded_md()
                .bg(rgb(if self.message_sending { colors.card } else { colors.accent }))
                .hover(|style| style.bg(rgb(colors.hover)))
                .text_sm().text_color(rgb(if self.message_sending { colors.muted } else { colors.accent_text }))
                .cursor_pointer()
                .child(if self.message_sending { "Enviando..." } else if self.media_uploading { "Anexando..." } else { "Enviar" })
                .on_click(cx.listener(|this, _, window, cx| this.send_channel_message(window, cx))));

        chat.child(composer)
    }

    fn render_call_content(
        &self,
        colors: Colors,
        community_name: String,
        channel_name: String,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let participant_count = self.call_participants.len().max(if self.call_connected { 1 } else { 0 });
        let elapsed = format_call_time(self.call_seconds);
        let mut stage = div().flex_1().min_h(px(0.0)).overflow_hidden()
            .flex().flex_col().gap_3().p_4()
            .rounded_lg().border_1().border_color(rgb(colors.border))
            .bg(rgb(0x0C0E12));

        if self.call_connected {
            let screen_share_feature = self.call_participants.iter().find_map(|participant| {
                self.call_video_frames
                    .get(&format!("{}:screen", participant.identity))
                    .cloned()
                    .map(|frame| (participant.identity.clone(), participant.name.clone(), frame))
            });
            let featured_identity = screen_share_feature.as_ref().map(|(identity, _, _)| identity.as_str());
            let featured_screen = screen_share_feature.is_some();

            let mut participant_tiles = if featured_screen {
                div().w_full().h(px(156.0)).flex_none().overflow_x_scrollbar()
                    .flex().items_center().gap_2().p_2()
            } else {
                div().flex_1().min_h(px(0.0)).overflow_y_scrollbar()
                    .flex().flex_wrap().items_center().justify_center().gap_3().p_3()
            };
            for (index, participant) in self.call_participants.iter().enumerate() {
                if featured_identity == Some(participant.identity.as_str()) {
                    continue;
                }
                let tile_width = if featured_screen {
                    if self.call_grid_mode { 164.0 } else { 190.0 }
                } else if self.call_grid_mode { 188.0 } else { 226.0 };
                let tile_height = if featured_screen {
                    if self.call_grid_mode { 132.0 } else { 144.0 }
                } else if self.call_grid_mode { 188.0 } else { 226.0 };
                let initial = participant.name.chars().next().unwrap_or('J').to_uppercase().to_string();
                let speaking = participant.is_speaking;
                let state_text = if participant.sharing_screen {
                    "Transmitindo tela"
                } else if participant.camera_enabled {
                    "Câmera ativa"
                } else if participant.microphone_muted {
                    "Microfone desligado"
                } else if speaking {
                    "Falando agora"
                } else {
                    "Conectado"
                };
                let role_text = if participant.is_local { "VOCÊ" } else { "PARTICIPANTE" };
                let screen_frame = self.call_video_frames
                    .get(&format!("{}:screen", participant.identity)).cloned();
                let camera_frame = self.call_video_frames
                    .get(&format!("{}:camera", participant.identity)).cloned();
                let video_preview = if let Some(frame) = screen_frame.or(camera_frame) {
                    img(frame).w(px(if featured_screen { 144.0 } else { 188.0 })).h(px(if featured_screen { 76.0 } else { 118.0 })).rounded_md().into_any_element()
                } else {
                    div().w(px(if featured_screen { 52.0 } else { 76.0 })).h(px(if featured_screen { 52.0 } else { 76.0 })).rounded_full()
                        .border_2().border_color(rgb(if speaking { colors.accent } else { colors.border }))
                        .bg(rgb(if speaking { colors.active } else { 0x222630 }))
                        .flex().items_center().justify_center()
                        .text_2xl().text_color(rgb(colors.text)).child(initial).into_any_element()
                };
                participant_tiles = participant_tiles.child(
                    div().id(format!("call-tile-{}-{index}", participant.identity))
                        .w(px(tile_width)).h(px(tile_height)).flex_none()
                        .flex().flex_col().items_center().justify_center().gap_2().p_2()
                        .rounded_lg().border_1()
                        .border_color(rgb(if speaking { colors.accent } else { colors.border }))
                        .bg(rgb(if speaking { 0x191D24 } else { 0x14171D }))
                        .child(div().w_full().flex().items_center().justify_between()
                            .child(div().px_2().py_1().rounded_full()
                                .bg(rgb(if participant.is_local { colors.active } else { colors.card }))
                                .text_xs().text_color(rgb(colors.muted)).child(role_text))
                            .child(div().text_xs().text_color(rgb(if speaking { colors.accent } else { colors.muted }))
                                .child(if speaking { "● FALANDO" } else if participant.sharing_screen { "TELA AO VIVO" } else { " " })))
                        .child(video_preview)
                        .child(div().w_full().flex().items_center().justify_between().gap_1()
                            .child(div().flex_1().min_w(px(0.0)).flex().flex_col().gap_1()
                                .child(div().text_sm().text_color(rgb(colors.text)).child(participant.name.clone()))
                                .child(div().text_xs().text_color(rgb(colors.muted)).child(state_text)))
                            .child(div().px_2().py_1().rounded_md().bg(rgb(colors.card))
                                .text_xs().text_color(rgb(if participant.microphone_muted { 0xE4A49A } else { 0x9DD5B6 }))
                                .child(if participant.microphone_muted { "MIC OFF" } else { "MIC ON" })))
                );
            }

            let mut participants_panel = div().w(px(238.0)).flex_none().min_h(px(0.0))
                .overflow_y_scrollbar().flex().flex_col().gap_3().p_3().rounded_lg()
                .border_1().border_color(rgb(colors.border)).bg(rgb(0x12151A))
                .child(div().flex().items_center().justify_between()
                    .child(div().flex().flex_col().gap_1()
                        .child(div().text_sm().text_color(rgb(colors.text)).child("Na chamada"))
                        .child(div().text_xs().text_color(rgb(colors.muted)).child(format!("{participant_count} participantes"))))
                    .child(div().px_2().py_1().rounded_md().bg(rgb(0x1D2824))
                        .text_xs().text_color(rgb(0x9DD5B6)).child("AO VIVO")));
            for participant in &self.call_participants {
                let initial = participant.name.chars().next().unwrap_or('J').to_uppercase().to_string();
                participants_panel = participants_panel.child(
                    div().flex().items_center().gap_2().p_2().rounded_md()
                        .bg(rgb(if participant.is_speaking { colors.active } else { colors.card }))
                        .child(div().w(px(34.0)).h(px(34.0)).rounded_full()
                            .bg(rgb(0x252A33)).flex().items_center().justify_center()
                            .text_sm().text_color(rgb(colors.text)).child(initial))
                        .child(div().flex_1().min_w(px(0.0)).flex().flex_col().gap_1()
                            .child(div().text_sm().text_color(rgb(colors.text)).child(participant.name.clone()))
                            .child(div().text_xs().text_color(rgb(colors.muted))
                                .child(if participant.is_local { "Sua conta" } else if participant.is_speaking { "Falando agora" } else { "Na sala" })))
                        .child(div().text_xs().text_color(rgb(if participant.microphone_muted { 0xE4A49A } else { colors.muted }))
                            .child(if participant.microphone_muted { "×" } else { "●" }))
                );
            }

            let media_stage = if let Some((_identity, presenter_name, frame)) = screen_share_feature {
                div().flex_1().min_h(px(0.0)).flex().flex_col().gap_2()
                    .child(div().flex_none().flex().items_center().justify_between().px_2()
                        .child(div().flex().items_center().gap_2()
                            .child(div().w(px(7.0)).h(px(7.0)).rounded_full().bg(rgb(0x78C69A)))
                            .child(div().text_sm().text_color(rgb(colors.text))
                                .child(format!("Tela compartilhada por {presenter_name}"))))
                        .child(div().px_2().py_1().rounded_md().bg(rgb(0x1D2824))
                            .text_xs().text_color(rgb(0x9DD5B6)).child("AO VIVO")))
                    .child(div().flex_1().min_h(px(0.0)).overflow_hidden()
                        .rounded_lg().border_1().border_color(rgb(colors.border))
                        .bg(rgb(0x070809)).flex().items_center().justify_center()
                        .child(img(frame).w_full().h_full().rounded_md()))
                    .child(participant_tiles)
                    .into_any_element()
            } else {
                div().flex_1().min_h(px(0.0)).overflow_y_scrollbar()
                    .rounded_lg().border_1().border_color(rgb(colors.border))
                    .bg(rgb(0x0A0B0E)).flex().items_center().justify_center()
                    .child(participant_tiles)
                    .into_any_element()
            };

            stage = stage
                .child(div().flex_none().flex().items_center().justify_between()
                    .child(div().flex().items_center().gap_3()
                        .child(div().w(px(9.0)).h(px(9.0)).rounded_full().bg(rgb(0x78C69A)))
                        .child(div().flex().flex_col().gap_1()
                            .child(div().text_sm().text_color(rgb(colors.text)).child(format!("{community_name} · {channel_name}")))
                            .child(div().text_xs().text_color(rgb(colors.muted)).child("Chamada de voz protegida pelo LiveKit"))))
                    .child(div().flex().items_center().gap_2()
                        .child(call_tab_button("Call", "call-stage-call", !self.call_chat_open, colors)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.call_chat_open = false;
                                cx.notify();
                            })))
                        .child(call_tab_button("Chat", "call-stage-chat", self.call_chat_open, colors)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.call_chat_open = true;
                                if let Some(channel_id) = this.selected_channel.clone() {
                                    this.load_channel_messages(&channel_id, cx);
                                } else {
                                    cx.notify();
                                }
                            })))
                        .child(div().px_3().py_2().rounded_md().bg(rgb(colors.card)).border_1().border_color(rgb(colors.border))
                            .text_xs().text_color(rgb(colors.text)).child(format!("◷  {elapsed}")))
                        .child(div().px_3().py_2().rounded_md().bg(rgb(0x1D2824))
                            .text_xs().text_color(rgb(0x9DD5B6)).child("CONECTADO"))))
                .when(self.call_chat_open, |this| this.child(self.render_call_chat_content(colors, cx)))
                .when(!self.call_chat_open, |this| this
                    .child(div().flex_1().min_h(px(0.0)).flex().gap_3()
                        .child(div().flex_1().min_w(px(0.0)).min_h(px(0.0))
                            .child(media_stage))
                        .when(self.call_participants_open, |panel| panel.child(participants_panel))))
                .child(div().flex_none().w_full().flex().items_center().justify_center()
                    .child(div().flex().flex_wrap().items_center().gap_2().p_2()
                        .rounded_lg().border_1().border_color(rgb(colors.border))
                        .bg(rgb(0x171A20))
                        .child(call_control(
                            if self.call_microphone_enabled { "Microfone" } else { "Ativar mic" },
                            if self.call_microphone_enabled { "MIC ON" } else { "MIC OFF" },
                            "call-mic-toggle",
                            self.call_microphone_enabled,
                            false,
                            colors,
                            cx,
                        ).on_click(cx.listener(|this, _, _, cx| {
                            let enabled = !this.call_microphone_enabled;
                            this.set_call_microphone(enabled, cx);
                        })))
                        .child(call_control(
                            if self.call_camera_enabled { "Câmera" } else { "Ligar câmera" },
                            if self.call_camera_enabled { "CAM ON" } else { "CAM OFF" },
                            "call-camera-toggle",
                            self.call_camera_enabled,
                            false,
                            colors,
                            cx,
                        ).on_click(cx.listener(|this, _, _, cx| {
                            let enabled = !this.call_camera_enabled;
                            this.set_call_camera(enabled, cx);
                        })))
                        .child(call_control(
                            if self.call_screen_share_enabled { "Parar tela" } else { "Compartilhar" },
                            if self.call_screen_share_enabled { "PARAR" } else { "TELA" },
                            "call-screen-toggle",
                            self.call_screen_share_enabled,
                            false,
                            colors,
                            cx,
                        ).on_click(cx.listener(|this, _, _, cx| {
                            if this.call_screen_share_enabled {
                                this.set_call_screen_share(false, cx);
                            } else {
                                this.call_share_options_open = !this.call_share_options_open;
                                if (this.call_share_options_open) {
                                    this.load_call_capture_sources(this.call_capture_window, cx);
                                } else {
                                    cx.notify();
                                }
                            }
                        })))
                        .child(call_control(
                            if self.call_deafened { "Ouvir" } else { "Ensurdecer" },
                            if self.call_deafened { "OUVIR" } else { "MUDO" },
                            "call-deafen-toggle",
                            self.call_deafened,
                            false,
                            colors,
                            cx,
                        ).on_click(cx.listener(|this, _, _, cx| {
                            let deafened = !this.call_deafened;
                            this.set_call_deafened(deafened, cx);
                        })))
                        .child(call_control(
                            if self.call_grid_mode { "Grade padrão" } else { "Grade compacta" },
                            if self.call_grid_mode { "GRADE +" } else { "GRADE" },
                            "call-grid-mode",
                            self.call_grid_mode,
                            false,
                            colors,
                            cx,
                        ).on_click(cx.listener(|this, _, _, cx| {
                            this.call_grid_mode = !this.call_grid_mode;
                            cx.notify();
                        })))
                        .child(call_control(
                            "Participantes",
                            "PESSOAS",
                            "call-participants-toggle",
                            self.call_participants_open,
                            false,
                            colors,
                            cx,
                        ).on_click(cx.listener(|this, _, _, cx| {
                            this.call_participants_open = !this.call_participants_open;
                            cx.notify();
                        })))
                        .child(call_control(
                            if self.call_hand_raised { "Abaixar mão" } else { "Levantar mão" },
                            if self.call_hand_raised { "MÃO ↓" } else { "MÃO ↑" },
                            "call-hand-toggle",
                            self.call_hand_raised,
                            false,
                            colors,
                            cx,
                        ).on_click(cx.listener(|this, _, _, cx| {
                            this.call_hand_raised = !this.call_hand_raised;
                            this.call_notice = Some(if this.call_hand_raised {
                                "Você levantou a mão.".to_string()
                            } else {
                                "Você abaixou a mão.".to_string()
                            });
                            cx.notify();
                        })))
                        .child(call_control(
                            "Sair da call",
                            "SAIR",
                            "call-leave",
                            false,
                            true,
                            colors,
                            cx,
                        ).on_click(cx.listener(|this, _, _, cx| this.leave_call(cx)))))
                );

            if self.call_share_options_open && !self.call_screen_share_enabled {
                let mut settings = div().flex_none().w_full().p_3().rounded_lg()
                    .border_1().border_color(rgb(colors.border)).bg(rgb(0x12151A))
                    .flex().flex_col().gap_3()
                    .child(div().flex().items_center().justify_between()
                        .child(div().flex().flex_col().gap_1()
                            .child(div().text_sm().text_color(rgb(colors.text)).child("Configurar transmissão"))
                            .child(div().text_xs().text_color(rgb(colors.muted)).child("Escolha a origem e a qualidade antes de compartilhar.")))
                        .child(text_action("Fechar", "close-share-options", colors)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.call_share_options_open = false;
                                cx.notify();
                            }))))
                    .child(div().flex().items_center().gap_2()
                        .child(small_label("QUALIDADE", colors)));
                let qualities = [
                    ("480p · 30", "480p30"),
                    ("720p · 30", "720p30"),
                    ("720p · 60", "720p60"),
                    ("1080p · 30", "1080p30"),
                    ("1080p · 60", "1080p60"),
                    ("4K · 120", "4k120"),
                ];
                let mut quality_row = div().flex().flex_wrap().items_center().gap_2();
                for (index, (label, quality)) in qualities.iter().enumerate() {
                    let quality_value = (*quality).to_string();
                    quality_row = quality_row.child(
                        call_option_button(
                            label,
                            if self.call_share_quality == *quality { "quality-selected" } else { "quality-option" },
                            self.call_share_quality == *quality,
                            colors,
                        ).on_click(cx.listener(move |this, _, _, cx| {
                            this.call_share_quality = quality_value.clone();
                            cx.notify();
                        }))
                    );
                    let _ = index;
                }
                settings = settings.child(quality_row)
                    .child(div().flex().items_center().justify_between().p_2().rounded_md().bg(rgb(colors.card))
                        .child(div().flex().flex_col().gap_1()
                            .child(div().text_sm().text_color(rgb(colors.text)).child("Áudio do dispositivo"))
                            .child(div().text_xs().text_color(rgb(colors.muted)).child("Inclui o som do jogo e de outros aplicativos.")))
                        .child(call_option_button(
                            if self.call_share_audio_enabled { "Ativado" } else { "Desativado" },
                            "share-audio-toggle",
                            self.call_share_audio_enabled,
                            colors,
                        ).on_click(cx.listener(|this, _, _, cx| {
                            this.call_share_audio_enabled = !this.call_share_audio_enabled;
                            cx.notify();
                        }))))
                    .child(div().flex().items_center().justify_between()
                        .child(div().flex().flex_col().gap_1()
                            .child(div().text_sm().text_color(rgb(colors.text)).child("Origem da captura"))
                            .child(div().text_xs().text_color(rgb(colors.muted))
                                .child(if self.call_capture_window { "Uma janela específica" } else { "Tela inteira" })))
                        .child(call_option_button(
                            if self.call_capture_window { "Usar tela" } else { "Capturar janela" },
                            "capture-source-toggle",
                            self.call_capture_window,
                            colors,
                        ).on_click(cx.listener(|this, _, _, cx| {
                            let capture_window = !this.call_capture_window;
                            this.load_call_capture_sources(capture_window, cx);
                        }))))
                    .child(div().flex().flex_col().gap_2()
                        .child(div().flex().items_center().justify_between()
                            .child(div().text_sm().text_color(rgb(colors.text)).child(
                                if self.call_capture_window { "Janelas disponíveis" } else { "Telas disponíveis" }
                            ))
                            .child(div().text_xs().text_color(rgb(colors.muted)).child(
                                if self.call_capture_sources_loading {
                                    "Buscando...".to_string()
                                } else {
                                    format!("{} disponíveis", self.call_capture_sources.len())
                                }
                            )))
                        .when(self.call_capture_sources.is_empty(), |this| this.child(
                            div().p_3().rounded_md().bg(rgb(colors.card))
                                .text_xs().text_color(rgb(colors.muted))
                                .child(if self.call_capture_sources_loading {
                                    "Buscando telas e janelas do Windows..."
                                } else {
                                    "Nenhuma origem encontrada. Atualize a lista."
                                })
                        )));
                for source in &self.call_capture_sources {
                    let source_id = source.id;
                    let source_title = source.title.clone();
                    let selected = self.call_selected_source_id == Some(source_id);
                    settings = settings.child(
                        div().id(format!("call-capture-source-{source_id}"))
                            .w_full().px_3().py_2().rounded_md().border_1()
                            .border_color(rgb(if selected { colors.accent } else { colors.border }))
                            .bg(rgb(if selected { colors.active } else { colors.card }))
                            .hover(|style| style.bg(rgb(colors.hover)))
                            .cursor_pointer().flex().items_center().justify_between()
                            .child(div().flex().flex_col().gap_1()
                                .child(div().text_sm().text_color(rgb(colors.text)).child(source_title))
                                .child(div().text_xs().text_color(rgb(colors.muted))
                                    .child(if self.call_capture_window { "Janela de aplicativo" } else { "Monitor" })))
                            .child(div().text_xs().text_color(rgb(if selected { colors.accent } else { colors.muted }))
                                .child(if selected { "SELECIONADA" } else { "Selecionar" }))
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.call_selected_source_id = Some(source_id);
                                this.call_notice = None;
                                cx.notify();
                            }))
                    );
                }
                settings = settings.child(primary_action(
                    if self.call_selected_source_id.is_some() { "Iniciar transmissão" } else { "Atualizar origens" },
                        "start-screen-share",
                        colors,
                    ).on_click(cx.listener(|this, _, _, cx| {
                        if this.call_selected_source_id.is_some() {
                            this.set_call_screen_share(true, cx);
                        } else {
                            this.load_call_capture_sources(this.call_capture_window, cx);
                        }
                    })));
                stage = stage.child(settings);
            }
        } else {
            stage = stage
                .child(div().flex_none().flex().items_center().justify_between()
                    .child(div().flex().items_center().gap_3()
                        .child(div().w(px(10.0)).h(px(10.0)).rounded_full().bg(rgb(colors.accent)))
                        .child(div().flex().flex_col().gap_1()
                            .child(div().text_sm().text_color(rgb(colors.text)).child(format!("{community_name} · {channel_name}")))
                            .child(div().text_xs().text_color(rgb(colors.muted)).child("Sala de voz da comunidade"))))
                    .child(div().px_3().py_2().rounded_md().bg(rgb(colors.card))
                        .text_xs().text_color(rgb(colors.muted)).child("PRONTO PARA CONECTAR")))
                .child(div().flex_1().min_h(px(0.0)).flex().flex_col().items_center().justify_center().gap_4()
                    .child(div().w(px(104.0)).h(px(104.0)).rounded_full()
                        .border_1().border_color(rgb(colors.border)).bg(rgb(0x171B22))
                        .flex().items_center().justify_center()
                        .text_3xl().text_color(rgb(colors.text)).child("◖"))
                    .child(div().flex().flex_col().items_center().gap_2()
                        .child(div().text_2xl().text_color(rgb(colors.text)).child("A call começa com o seu squad."))
                        .child(div().text_sm().text_color(rgb(colors.muted)).child("Entre no canal para conversar em tempo real, sem sair da Playnory.")))
                    .child(div().id("call-join").w(px(250.0)).h(px(48.0)).rounded_md()
                        .bg(rgb(if self.call_connecting { colors.card } else { colors.accent }))
                        .hover(|style| style.bg(rgb(colors.hover))).cursor_pointer()
                        .flex().items_center().justify_center()
                        .text_sm().text_color(rgb(if self.call_connecting { colors.muted } else { colors.accent_text }))
                        .child(if self.call_connecting { "Conectando..." } else { "Entrar na call" })
                        .on_click(cx.listener(|this, _, _, cx| this.join_call(cx))))
                    .child(div().flex().items_center().gap_2()
                        .child(div().text_xs().text_color(rgb(colors.muted)).child("Microfone começa desligado"))
                        .child(div().w(px(3.0)).h(px(3.0)).rounded_full().bg(rgb(colors.border)))
                        .child(div().text_xs().text_color(rgb(colors.muted)).child("Você controla quando falar"))));
        }

        if let Some(notice) = self.call_notice.as_ref() {
            stage = stage.child(div().flex_none().w_full().px_3().py_2().rounded_md()
                .border_1().border_color(rgb(colors.border)).bg(rgb(colors.card))
                .text_xs().text_color(rgb(colors.muted)).child(notice.clone()));
        }
        stage
    }

    fn render_communities_content(&self, colors: Colors, cx: &mut Context<Self>) -> impl IntoElement {
        let selected_community = self.active_community.as_deref()
            .and_then(|id| self.communities.iter().find(|community| community.id == id));
        let community_name = selected_community
            .map(|community| community.name.clone())
            .unwrap_or_else(|| "Nenhuma comunidade selecionada".to_string());
        let selected_channel = self.selected_channel.as_deref()
            .and_then(|id| self.community_channels.iter().find(|channel| channel.id == id));
        let is_voice = selected_channel
            .and_then(|channel| channel.channel_type.as_deref()) == Some("voice");
        let channel_label = selected_channel.map(|channel| {
            if channel.channel_type.as_deref() == Some("voice") {
                format!("Canal de voz · {}", channel.name)
            } else {
                format!("Canal #{}", channel.name)
            }
        }).unwrap_or_else(|| "Selecione um canal no painel lateral".to_string());

        let mut content = div().flex_1().min_h(px(0.0)).overflow_hidden()
            .flex().flex_col().gap_3().p_4();
        if self.community_channels_loading {
            content = content.child(info_card(
                "Carregando canais",
                "Aguarde enquanto os canais desta comunidade são carregados.",
                colors,
            ));
        } else if let Some(error) = self.community_channels_feedback.as_ref() {
            content = content.child(feedback_card(error.clone(), colors));
        } else if is_voice {
            content = content.child(self.render_call_content(
                colors,
                community_name.clone(),
                selected_channel.map(|channel| channel.name.clone()).unwrap_or_else(|| "Canal de voz".to_string()),
                cx,
            ));
        } else if selected_channel.is_none() {
            content = content.child(info_card(
                "Escolha um canal",
                "Selecione um canal de texto ou voz no painel lateral desta comunidade.",
                colors,
            ));
        } else if self.channel_messages_loading {
            content = content.child(info_card(
                "Carregando conversa",
                "Buscando as mensagens deste canal.",
                colors,
            ));
        } else if let Some(error) = self.channel_messages_feedback.as_ref() {
            content = content.child(feedback_card(error.clone(), colors));
        } else if self.channel_messages.is_empty() {
            content = content.child(div().flex_1().flex().flex_col().items_center().justify_center().gap_2()
                .child(div().w(px(56.0)).h(px(56.0)).rounded_full().bg(rgb(colors.card))
                    .border_1().border_color(rgb(colors.border)).flex().items_center().justify_center()
                    .text_xl().text_color(rgb(colors.muted)).child("#"))
                .child(div().text_lg().text_color(rgb(colors.text)).child("O início de uma conversa."))
                .child(div().text_sm().text_color(rgb(colors.muted)).child("Envie a primeira mensagem neste canal.")));
        } else {
            let mut messages = div().id("community-message-history")
                .flex_1().min_h(px(0.0)).overflow_y_scrollbar()
                .flex().flex_col().gap_3();
            for message in &self.channel_messages {
                let username = message.profile.as_ref()
                    .map(|profile| profile.username.clone())
                    .unwrap_or_else(|| "Jogador".to_string());
                let avatar_url = message.profile.as_ref().and_then(|profile| profile.avatar_url.as_deref());
                let timestamp = message.created_at.as_deref()
                    .and_then(|value| value.split('T').nth(1))
                    .map(|value| value.chars().take(5).collect::<String>())
                    .unwrap_or_default();

                let mut message_body = div().flex().flex_col().gap_1().flex_1()
                    .child(div().flex().items_center().gap_2()
                        .child(div().text_sm().text_color(rgb(colors.text)).child(username.clone()))
                        .child(div().text_xs().text_color(rgb(colors.muted)).child(timestamp)));

                if !message.display_text.trim().is_empty() {
                    message_body = message_body.child(
                        div().text_sm().text_color(rgb(colors.text)).child(message.display_text.clone())
                    );
                }

                if let Some(attachment) = message.attachment.as_ref() {
                    let mime = attachment.mime_type.as_deref().unwrap_or("");
                    if mime.starts_with("image/") {
                        if let Some(url) = message.media_url.as_ref() {
                            message_body = message_body.child(
                                img(url.clone())
                                    .id(format!("channel-message-media-{}", message.id))
                                    .w(px(360.0)).h(px(260.0)).rounded_md()
                            );
                        } else {
                            message_body = message_body.child(div().text_xs().text_color(rgb(colors.muted))
                                .child("Anexo indisponível. Verifique as permissões do bucket chat-media."));
                        }
                    } else {
                        message_body = message_body.child(
                            div().px_3().py_2().rounded_md().bg(rgb(colors.card))
                                .border_1().border_color(rgb(colors.border))
                                .text_xs().text_color(rgb(colors.muted))
                                .child(format!("Arquivo anexado: {}", attachment.name.as_deref().unwrap_or("Vídeo ou arquivo")))
                        );
                    }
                }

                messages = messages.child(div().w_full().flex().items_start().gap_3()
                    .child(avatar_element(avatar_url, &username, 38.0, colors))
                    .child(message_body));
            }
            content = content.child(messages);
        }

        let can_compose = selected_channel.is_some() && !is_voice;
        if can_compose {
            let mut composer = div().w_full().flex().items_center().gap_2().p_3()
                .border_1().border_color(rgb(colors.border)).rounded_lg().bg(rgb(colors.panel));

            if self.emoji_picker_open {
                let mut picker = div().w_full().flex().flex_wrap().gap_1().p_2()
                    .border_1().border_color(rgb(colors.border)).rounded_md().bg(rgb(colors.card));
                for (index, emoji) in CHAT_EMOJIS.iter().enumerate() {
                    let emoji_value = *emoji;
                    picker = picker.child(
                        div().id(format!("channel-chat-emoji-{index}")).w(px(32.0)).h(px(32.0))
                            .flex().items_center().justify_center().rounded_md().cursor_pointer()
                            .hover(|style| style.bg(rgb(colors.hover)))
                            .text_lg().child(emoji_value)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.append_chat_emoji(emoji_value, window, cx);
                            }))
                    );
                }
                content = content.child(picker);
            }

            composer = composer
                .child(div().id("channel-chat-attach").w(px(40.0)).h(px(42.0))
                    .flex().items_center().justify_center().rounded_md().bg(rgb(colors.card))
                    .border_1().border_color(rgb(colors.border)).hover(|style| style.bg(rgb(colors.hover)))
                    .cursor_pointer().text_lg().text_color(rgb(colors.text))
                    .child("＋")
                    .on_click(cx.listener(|this, _, window, cx| this.pick_channel_attachment(window, cx))))
                .child(div().id("channel-chat-emoji-toggle").w(px(40.0)).h(px(42.0))
                    .flex().items_center().justify_center().rounded_md().bg(rgb(colors.card))
                    .border_1().border_color(rgb(if self.emoji_picker_open { colors.accent } else { colors.border }))
                    .hover(|style| style.bg(rgb(colors.hover))).cursor_pointer()
                    .text_lg().text_color(rgb(colors.text)).child("☺")
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.emoji_picker_open = !this.emoji_picker_open;
                        cx.notify();
                    })))
                .child(div().flex_1().h(px(44.0)).px_3().flex().items_center()
                    .border_1().border_color(rgb(colors.border)).rounded_md().bg(rgb(colors.card))
                    .child(Input::new(&self.message_input)))
                .child(div().id("channel-chat-send").px_4().h(px(42.0))
                    .flex().items_center().justify_center().rounded_md()
                    .bg(rgb(colors.accent)).hover(|style| style.bg(rgb(colors.hover)))
                    .text_sm().text_color(rgb(colors.accent_text)).cursor_pointer()
                    .child(if self.message_sending { "Enviando..." } else if self.media_uploading { "Anexando..." } else { "Enviar" })
                    .on_click(cx.listener(|this, _, window, cx| this.send_channel_message(window, cx))));

            content = content.child(composer);
            if self.media_uploading {
                content = content.child(div().text_xs().text_color(rgb(colors.muted)).child("Enviando anexo para o Supabase..."));
            }
        }

        div().flex_1().min_h(px(0.0)).overflow_hidden()
            .flex().flex_col().bg(rgb(colors.background))
            .child(page_header(
                "Comunidade",
                format!("{} · {}", community_name, channel_label),
                colors,
            ))
            .child(content)
    }
}

impl Render for PlaynoryDesktop {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl gpui::IntoElement {
        if self.auth_session.is_none() {
            return self.render_auth_screen(cx).into_any_element();
        }

        let colors = self.appearance.colors();
        let profile_name = self.current_profile.as_ref()
            .map(|profile| profile.username.clone())
            .unwrap_or_else(|| "Perfil".to_string());
        let profile_avatar = self.current_profile.as_ref().and_then(|profile| profile.avatar_url.clone());
        let profile_status = self.current_profile.as_ref().and_then(|profile| profile.status_text.clone())
            .filter(|value| !value.trim().is_empty());
        let favorite_game = self.current_profile.as_ref().and_then(|profile| profile.favorite_game.clone())
            .filter(|value| !value.trim().is_empty());
        let account_id = self.auth_session.as_ref()
            .and_then(|session| session.user().map(|user| user.id().to_string()))
            .unwrap_or_else(|| "Não disponível".to_string());
        let account_email = "Conta autenticada".to_string();

        let mut dock = div().h(px(76.0)).w_full().flex_none().flex().items_center().justify_start().gap_2().px_3()
            .border_1().border_color(rgb(colors.border)).bg(rgb(colors.panel))
            .child(dock_button("Amigos & PV", DockIcon::Friends, Section::Friends, self.section, "dock-friends", colors, cx))
            .child(dock_button("Squad IQ", DockIcon::SquadIq, Section::SquadIq, self.section, "dock-squad-iq", colors, cx))
            .child(dock_button("Squad Board", DockIcon::SquadBoard, Section::SquadBoard, self.section, "dock-squad-board", colors, cx))
            .child(dock_button("Replay Room", DockIcon::ReplayRoom, Section::ReplayRoom, self.section, "dock-replay", colors, cx))
            .child(div().w(px(1.0)).h(px(42.0)).mx_1().bg(rgb(colors.border)));

        for (index, community) in self.communities.iter().enumerate() {
            let fallback = ["🎮", "🛡️", "⛏️", "🐉"][index % 4];
            dock = dock.child(community_dock_button(
                community,
                fallback,
                self.active_community.as_deref() == Some(community.id.as_str()),
                colors,
                cx,
            ));
        }

        let mut root = div().size_full().flex().flex_col().bg(rgb(colors.background)).text_color(rgb(colors.text))
            .child(div().h(px(72.0)).flex_none().flex().items_center().gap_4().px_5().bg(rgb(colors.panel))
                .child(div().flex().items_center().gap_3()
                    .child(brand_mark(colors))
                    .child(div().flex().flex_col().gap_0()
                        .child(div().text_lg().text_color(rgb(colors.text)).child("PLAYNORY"))
                        .child(div().text_xs().text_color(rgb(colors.muted)).child("Jogue junto. Fique conectado."))))
                .child(div().flex_1())
                .child(div().flex().items_center().gap_2()
                    .child(div().px_2().py_1().rounded_md().bg(rgb(colors.card)).border_1().border_color(rgb(colors.border))
                        .text_xs().text_color(rgb(colors.muted)).child("DESKTOP BETA"))
                    .child(header_action_button("Notificações", "header-notifications", HeaderAction::Notifications, colors, cx))
                    .child(profile_header_button(&profile_name, profile_avatar.as_deref(), colors, cx))))
            .child(div().flex_1().min_h(px(0.0)).overflow_hidden()
                .flex().gap_3().p_3()
                .child(self.render_context_panel(colors, cx))
                .child(self.render_main_content(colors, cx)))
            .child(dock);

        if self.assistant_open {
            let mut assistant_messages = div().id("assistant-chat-history")
                .flex_1().min_h(px(0.0)).track_scroll(&self.assistant_scroll_handle)
                .overflow_y_scrollbar()
                .flex().flex_col().gap_2().p_2();
            for message in &self.assistant_messages {
                let bubble = div().max_w(px(300.0)).p_3().rounded_lg()
                    .border_1()
                    .border_color(rgb(if message.role == AssistantMessageRole::User { colors.accent } else { colors.border }))
                    .bg(rgb(if message.role == AssistantMessageRole::User { colors.active } else { colors.card }))
                    .text_sm().text_color(rgb(colors.text))
                    .child(message.content.clone());

                let row = match message.role {
                    AssistantMessageRole::User => {
                        div().w_full().flex().justify_end().child(bubble)
                    }
                    AssistantMessageRole::Assistant => {
                        div().w_full().flex().items_start().gap_2()
                            .child(div().w(px(26.0)).h(px(26.0)).flex_none().flex().items_center().justify_center()
                                .rounded(px(8.0)).bg(rgb(colors.card)).border_1().border_color(rgb(colors.border))
                                .child(bot_icon(15.0, colors.text)))
                            .child(bubble)
                    }
                };
                assistant_messages = assistant_messages.child(row);
            }

            if self.assistant_loading {
                assistant_messages = assistant_messages.child(div().w_full().flex().items_center().gap_2().px_2().py_1()
                    .child(div().w(px(26.0)).h(px(26.0)).flex().items_center().justify_center()
                        .rounded(px(8.0)).bg(rgb(colors.card)).border_1().border_color(rgb(colors.border))
                        .child(bot_icon(15.0, colors.text)))
                    .child(div().text_xs().text_color(rgb(colors.muted)).child("Pensando...")));
            }

            let mut panel = div().absolute().bottom(px(92.0)).right(px(20.0))
                .w(px(390.0)).h(px(560.0)).p_3().rounded_lg()
                .border_1().border_color(rgb(colors.border)).bg(rgb(colors.panel))
                .flex().flex_col().gap_3()
                .child(div().flex_none().flex().items_center().gap_3()
                    .child(div().w(px(40.0)).h(px(40.0)).flex().items_center().justify_center()
                        .rounded(px(12.0)).border_1().border_color(rgb(colors.border)).bg(rgb(colors.card))
                        .child(bot_icon(21.0, colors.text)))
                    .child(div().flex_1().flex().flex_col().gap_1()
                        .child(div().text_sm().text_color(rgb(colors.text)).child("Assistente Pessoal Gamer"))
                        .child(div().text_xs().text_color(rgb(colors.muted)).child("Gemini · Guia da Playnory")))
                    .child(header_action_button("×", "assistant-close", HeaderAction::CloseAssistant, colors, cx)))
                .child(div().flex_none().flex().items_center().gap_2().px_2().py_2().rounded_md().bg(rgb(colors.card))
                    .child(div().text_sm().text_color(rgb(colors.muted)).child("Personalidade equilibrada · Ajuda para jogadores")))
                .child(assistant_messages);

            if self.assistant_messages.len() == 1 && !self.assistant_loading {
                let mut quick_prompts = div().flex_none().flex().flex_col().gap_1()
                    .child(div().text_xs().text_color(rgb(colors.muted)).child("PERGUNTAS FREQUENTES"));
                for (index, prompt) in [
                    "Como adiciono um amigo?",
                    "Como crio uma comunidade?",
                    "Como entro em uma call?",
                    "Como compartilho minha tela?",
                ].iter().enumerate() {
                    let prompt_text = (*prompt).to_string();
                    quick_prompts = quick_prompts.child(
                        div().id(format!("assistant-quick-prompt-{index}")).w_full().px_3().py_2()
                            .rounded_md().bg(rgb(colors.card)).hover(|style| style.bg(rgb(colors.hover)))
                            .cursor_pointer().text_sm().text_color(rgb(colors.text))
                            .child(prompt_text.clone())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.submit_assistant_text(prompt_text.clone(), window, cx);
                            }))
                    );
                }
                panel = panel.child(quick_prompts);
            }

            panel = panel.child(div().flex_none().flex().items_center().gap_2()
                .child(div().flex_1().h(px(44.0)).px_3().flex().items_center()
                    .border_1().border_color(rgb(colors.border)).rounded_md().bg(rgb(colors.card))
                    .child(Input::new(&self.assistant_input)))
                .child(div().id("assistant-send").px_3().h(px(44.0)).flex().items_center().justify_center()
                    .rounded_md().bg(rgb(if self.assistant_loading { colors.card } else { colors.accent }))
                    .hover(|style| style.bg(rgb(colors.hover)))
                    .text_sm().text_color(rgb(if self.assistant_loading { colors.muted } else { colors.accent_text }))
                    .cursor_pointer()
                    .child(if self.assistant_loading { "..." } else { "Enviar" })
                    .on_click(cx.listener(|this, _, window, cx| this.send_assistant_message(window, cx)))));

            if self.assistant_client.is_none() {
                panel = panel.child(div().text_xs().text_color(rgb(colors.muted))
                    .child("Integração do Supabase não configurada."));
            }

            root = root.child(panel);
        }

        root = root.child(div().id("playnory-assistant-toggle").absolute().bottom(px(92.0)).right(px(20.0))
            .w(px(52.0)).h(px(52.0)).flex().items_center().justify_center()
            .rounded_full().border_1().border_color(rgb(colors.accent))
            .bg(rgb(colors.card)).hover(|style| style.bg(rgb(colors.hover))).cursor_pointer()
            .text_xl().text_color(rgb(colors.text))
            .child(if self.assistant_open {
                div().text_lg().text_color(rgb(colors.text)).child("×").into_any_element()
            } else {
                bot_icon(25.0, colors.text)
            })
            .on_click(cx.listener(|this, _, _, cx| { this.assistant_open = !this.assistant_open; cx.notify(); })));

        if self.notifications_open {
            root = root.child(div().absolute().top(px(78.0)).right(px(142.0)).w(px(310.0)).p_4().rounded_lg()
                .border_1().border_color(rgb(colors.border)).bg(rgb(colors.panel)).flex().flex_col().gap_2()
                .child(div().text_lg().text_color(rgb(colors.text)).child("Notificações"))
                .child(info_card("Central de notificações", "O App.jsx carrega user_notifications e notification_preferences em tempo real. Essa camada ainda precisa ser portada.", colors))
                .child(header_action_button("Fechar", "close-notifications", HeaderAction::CloseNotifications, colors, cx)));
        }

        if self.profile_open {
            let mut profile_card = div().absolute().top(px(78.0)).right(px(18.0)).w(px(350.0)).p_4().rounded_lg()
                .border_1().border_color(rgb(colors.border)).bg(rgb(colors.panel)).flex().flex_col().gap_3()
                .child(div().flex().items_center().justify_between()
                    .child(div().flex().flex_col().gap_1()
                        .child(div().text_lg().text_color(rgb(colors.text)).child("Seu perfil"))
                        .child(div().text_xs().text_color(rgb(colors.muted)).child("Identidade da sua conta Playnory")))
                    .child(header_action_button("Fechar", "close-profile", HeaderAction::CloseProfile, colors, cx)))
                .child(div().flex().items_center().gap_3().p_3().rounded_lg().bg(rgb(colors.card)).border_1().border_color(rgb(colors.border))
                    .child(avatar_element(profile_avatar.as_deref(), &profile_name, 68.0, colors))
                    .child(div().flex_1().flex().flex_col().gap_1()
                        .child(div().text_sm().text_color(rgb(colors.text)).child(profile_name.clone()))
                        .child(div().text_xs().text_color(rgb(colors.muted)).child(if self.social_loading { "Carregando dados do perfil..." } else if self.current_profile.is_some() { "Perfil carregado do Supabase" } else { "Perfil ainda não carregado" }))))
                .child(profile_detail_row("Estado", profile_status.as_deref().unwrap_or("Nenhum estado definido"), colors))
                .child(profile_detail_row("Jogo favorito", favorite_game.as_deref().unwrap_or("Não informado"), colors))
                .child(profile_detail_row("E-mail", &account_email, colors))
                .child(profile_detail_row("ID da conta", &account_id, colors))
                .child(div().flex().items_center().justify_between()
                    .child(div().text_sm().text_color(rgb(colors.text)).child("Aparência"))
                    .child(text_action(if self.appearance_open { "Ocultar temas" } else { "Personalizar" }, "appearance-toggle", colors)
                        .on_click(cx.listener(|this, _, _, cx| { this.appearance_open = !this.appearance_open; cx.notify(); }))))
                .child(info_card("Foto do perfil", "O URL avatar_url é recuperado pelo serviço social. O GPUI nativo precisa de um cliente HTTP instalado para baixar imagens remotas.", colors));

            if self.appearance_open {
                profile_card = profile_card.child(div().flex().flex_col().gap_2()
                    .child(small_label("PREFERÊNCIAS VISUAIS", colors))
                    .child(small_label("MODO DE APARÊNCIA", colors))
                    .child(div().flex().gap_2()
                        .child(appearance_mode_button("Escuro", AppearanceMode::Dark, self.appearance.mode, colors, cx))
                        .child(appearance_mode_button("Claro", AppearanceMode::Light, self.appearance.mode, colors, cx)))
                    .child(small_label("TEMAS DE DESTAQUE", colors))
                    .child(theme_button("Preto minimalista", ThemePreset::Black, self.appearance.preset, colors, cx))
                    .child(theme_button("Roxo Playnory", ThemePreset::Purple, self.appearance.preset, colors, cx))
                    .child(theme_button("Azul", ThemePreset::Blue, self.appearance.preset, colors, cx))
                    .child(theme_button("Verde", ThemePreset::Green, self.appearance.preset, colors, cx))
                    .child(theme_button("Vermelho", ThemePreset::Red, self.appearance.preset, colors, cx))
                    .child(theme_button("Rosa", ThemePreset::Pink, self.appearance.preset, colors, cx))
                    .child(theme_button("Laranja", ThemePreset::Orange, self.appearance.preset, colors, cx))
                    .child(theme_button("Ciano", ThemePreset::Cyan, self.appearance.preset, colors, cx))
                    .child(theme_button("Branco", ThemePreset::White, self.appearance.preset, colors, cx))
                    .child(small_label("COR PERSONALIZADA", colors))
                    .child(input_shell(Input::new(&self.custom_accent_input), colors))
                    .child(text_action("Aplicar cor personalizada", "appearance-apply-accent", colors)
                        .on_click(cx.listener(|this, _, _, cx| {
                            let value = this.custom_accent_input.read(cx).value().to_string();
                            if this.appearance.set_custom_accent(&value) {
                                this.appearance.save();
                                this.appearance_feedback = Some("Cor personalizada aplicada e salva.".to_string());
                            } else {
                                this.appearance_feedback = Some("Use uma cor hexadecimal válida, como #7C5CFF.".to_string());
                            }
                            cx.notify();
                        })))
                    .child(text_action("Restaurar aparência original", "appearance-reset", colors)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.appearance.reset();
                            this.appearance.save();
                            this.appearance_feedback = Some("Aparência original restaurada.".to_string());
                            cx.notify();
                        }))));

            }
            if let Some(message) = self.appearance_feedback.as_ref() {
                profile_card = profile_card.child(feedback_text(message.clone(), colors));
            }
            root = root.child(profile_card);
        }

        root.into_any_element()
    }
}

// -----------------------------------------------------------------------------
// COMPONENTES VISUAIS — tradução dos tokens dos CSS para GPUI
// -----------------------------------------------------------------------------

fn format_call_time(seconds: u64) -> String {
    let minutes = seconds / 60;
    let seconds = seconds % 60;
    format!("{minutes:02}:{seconds:02}")
}

fn call_tab_button(
    label: &'static str,
    id: &'static str,
    active: bool,
    colors: Colors,
) -> gpui::Stateful<gpui::Div> {
    div().id(id).px_3().py_2().rounded_md().border_1()
        .border_color(rgb(if active { colors.accent } else { colors.border }))
        .bg(rgb(if active { colors.active } else { colors.card }))
        .hover(|style| style.bg(rgb(colors.hover)))
        .cursor_pointer().text_sm()
        .text_color(rgb(if active { colors.text } else { colors.muted }))
        .child(label)
}

fn call_option_button(
    label: &'static str,
    id: &'static str,
    active: bool,
    colors: Colors,
) -> gpui::Stateful<gpui::Div> {
    div().id(id).px_3().py_2().rounded_md().border_1()
        .border_color(rgb(if active { colors.accent } else { colors.border }))
        .bg(rgb(if active { colors.active } else { colors.card }))
        .hover(|style| style.bg(rgb(colors.hover)))
        .cursor_pointer()
        .text_xs().text_color(rgb(if active { colors.text } else { colors.muted }))
        .child(label)
}

fn call_control(
    label: &'static str,
    glyph: &'static str,
    id: &'static str,
    active: bool,
    danger: bool,
    colors: Colors,
    _cx: &mut Context<PlaynoryDesktop>,
) -> gpui::Stateful<gpui::Div> {
    div().id(id).min_w(px(76.0)).px_3().py_2()
        .rounded_md().border_1()
        .border_color(rgb(if danger { 0x75413D } else if active { colors.accent } else { colors.border }))
        .bg(rgb(if danger { 0x39201F } else if active { colors.active } else { colors.card }))
        .hover(|style| style.bg(rgb(colors.hover)))
        .cursor_pointer().flex().flex_col().items_center().gap_1()
        .child(div().text_xs().font_weight(gpui::FontWeight::BOLD)
            .text_color(rgb(if danger { 0xFFB9A8 } else if active { colors.text } else { colors.muted }))
            .child(glyph))
        .child(div().text_xs().text_color(rgb(if danger { 0xFFB9A8 } else { colors.text })).child(label))
}

fn brand_mark(colors: Colors) -> impl IntoElement {
    div().w(px(42.0)).h(px(42.0)).flex().items_center().justify_center().rounded_lg()
        .border_1().border_color(rgb(colors.border))
        .bg(rgb(colors.accent)).text_color(rgb(colors.accent_text)).text_lg().child("P")
}

fn field_label(label: &'static str, colors: Colors) -> impl IntoElement {
    div().text_xs().text_color(rgb(colors.muted)).child(label)
}

fn input_shell(input: impl IntoElement, colors: Colors) -> impl IntoElement {
    div().w_full().h(px(46.0)).px_3().flex().items_center().rounded_md()
        .border_1().border_color(rgb(colors.border)).bg(rgb(colors.card)).child(input)
}

fn primary_action(label: &'static str, id: &'static str, colors: Colors) -> gpui::Stateful<gpui::Div> {
    div().id(id).w_full().h(px(44.0)).flex().items_center().justify_center().rounded_md()
        .bg(rgb(colors.accent)).text_color(rgb(colors.accent_text)).cursor_pointer()
        .hover(|style| style.bg(rgb(colors.hover))).child(label)
}

fn text_action(label: &'static str, id: &'static str, colors: Colors) -> gpui::Stateful<gpui::Div> {
    div().id(id).px_2().py_1().rounded_md().text_xs().text_color(rgb(colors.accent))
        .hover(|style| style.bg(rgb(colors.hover))).cursor_pointer().child(label)
}

fn feedback_text(message: String, colors: Colors) -> impl IntoElement {
    div().w_full().p_3().rounded_md().bg(rgb(colors.card)).border_1().border_color(rgb(0x75413D))
        .text_xs().text_color(rgb(0xFFB9A8)).child(message)
}

fn feedback_card(message: String, colors: Colors) -> impl IntoElement {
    div().w_full().p_3().rounded_lg().bg(rgb(colors.card)).border_1().border_color(rgb(0x75413D))
        .text_xs().text_color(rgb(0xFFB9A8)).child(message)
}

fn section_heading(title: &'static str, subtitle: impl Into<String>, colors: Colors) -> impl IntoElement {
    div().flex().flex_col().gap_1()
        .child(div().text_lg().text_color(rgb(colors.text)).child(title))
        .child(div().text_xs().text_color(rgb(colors.muted)).child(subtitle.into()))
}

fn page_header(title: &'static str, subtitle: impl Into<String>, colors: Colors) -> impl IntoElement {
    div().h(px(76.0)).flex_none().flex().flex_col().justify_center().gap_1().px_5().bg(rgb(colors.panel))
        .child(div().text_lg().text_color(rgb(colors.text)).child(title))
        .child(div().text_xs().text_color(rgb(colors.muted)).child(subtitle.into()))
}

fn small_label(label: &'static str, colors: Colors) -> impl IntoElement {
    div().px_2().py_1().text_xs().text_color(rgb(colors.muted)).child(label)
}

fn info_card(title: &'static str, body: &'static str, colors: Colors) -> impl IntoElement {
    div().w_full().p_3().rounded_lg().border_1().border_color(rgb(colors.border)).bg(rgb(colors.card))
        .flex().flex_col().gap_2()
        .child(div().text_sm().text_color(rgb(colors.text)).child(title))
        .child(div().text_xs().text_color(rgb(colors.muted)).child(body))
}

fn profile_detail_row(label: &'static str, value: &str, colors: Colors) -> impl IntoElement {
    div().w_full().p_3().rounded_md().bg(rgb(colors.card)).border_1().border_color(rgb(colors.border))
        .flex().flex_col().gap_1()
        .child(div().text_xs().text_color(rgb(colors.muted)).child(label))
        .child(div().text_sm().text_color(rgb(colors.text)).child(value.to_string()))
}

fn avatar_element(url: Option<&str>, name: &str, dimension: f32, colors: Colors) -> gpui::AnyElement {
    let safe_url = url.filter(|value| value.starts_with("https://") || value.starts_with("http://"));
    if let Some(source) = safe_url {
        let fallback_name = name.to_string();
        let loading_name = fallback_name.clone();
        img(source.to_string())
            .id(format!("profile-avatar-{name}"))
            .w(px(dimension))
            .h(px(dimension))
            .rounded_full()
            .with_loading(move || avatar_initial(&loading_name, dimension, colors).into_any_element())
            .with_fallback(move || avatar_initial(&fallback_name, dimension, colors).into_any_element())
            .into_any_element()
    } else {
        avatar_initial(name, dimension, colors).into_any_element()
    }
}

fn avatar_initial(name: &str, dimension: f32, colors: Colors) -> impl IntoElement {
    let initial = name.trim().chars().next().map(|value| value.to_uppercase().to_string()).unwrap_or_else(|| "P".to_string());
    div().w(px(dimension)).h(px(dimension)).flex().items_center().justify_center().rounded_full()
        .bg(rgb(colors.active)).border_1().border_color(rgb(colors.border))
        .text_color(rgb(colors.text)).text_lg().child(initial)
}

fn profile_header_button(name: &str, avatar_url: Option<&str>, colors: Colors, cx: &mut Context<PlaynoryDesktop>) -> impl IntoElement {
    let short_name = name.to_string();
    let avatar = avatar_element(avatar_url, name, 34.0, colors);
    div().id("header-profile").px_2().py_2().rounded_md().bg(rgb(colors.card))
        .hover(|style| style.bg(rgb(colors.hover))).cursor_pointer().flex().items_center().gap_2()
        .child(avatar)
        .child(div().text_sm().text_color(rgb(colors.text)).child(short_name))
        .on_click(cx.listener(|this, _, _, cx| {
            this.profile_open = !this.profile_open;
            this.notifications_open = false;
            cx.notify();
        }))
}

fn appearance_mode_button(label: &'static str, target: AppearanceMode, active: AppearanceMode, colors: Colors, cx: &mut Context<PlaynoryDesktop>) -> impl IntoElement {
    let id = match target {
        AppearanceMode::Dark => "appearance-mode-dark",
        AppearanceMode::Light => "appearance-mode-light",
    };
    div().id(id).flex_1().px_3().py_2().rounded_md().border_1()
        .border_color(rgb(if active == target { colors.accent } else { colors.border }))
        .bg(rgb(if active == target { colors.active } else { colors.card }))
        .hover(|style| style.bg(rgb(colors.hover))).cursor_pointer()
        .text_sm().text_color(rgb(colors.text)).child(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.appearance.mode = target;
            this.appearance.save();
            this.appearance_feedback = None;
            cx.notify();
        }))
}

fn theme_button(label: &'static str, target: ThemePreset, active: ThemePreset, colors: Colors, cx: &mut Context<PlaynoryDesktop>) -> impl IntoElement {
    div().id(match target {
        ThemePreset::Black => "theme-black",
        ThemePreset::Purple => "theme-purple",
        ThemePreset::Blue => "theme-blue",
        ThemePreset::Green => "theme-green",
        ThemePreset::Red => "theme-red",
        ThemePreset::Pink => "theme-pink",
        ThemePreset::Orange => "theme-orange",
        ThemePreset::Cyan => "theme-cyan",
        ThemePreset::White => "theme-white",
    }).w_full().px_3().py_2().rounded_md().border_1()
        .border_color(rgb(if active == target { colors.accent } else { colors.border }))
        .bg(rgb(if active == target { colors.active } else { colors.card }))
        .hover(|style| style.bg(rgb(colors.hover))).cursor_pointer()
        .text_sm().text_color(rgb(colors.text)).child(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.appearance.preset = target;
            this.appearance.clear_custom_accent();
            this.appearance.save();
            this.appearance_feedback = None;
            cx.notify();
        }))
}

fn friends_tab_button(label: &'static str, target: FriendsTab, active_tab: FriendsTab, colors: Colors, cx: &mut Context<PlaynoryDesktop>) -> impl IntoElement {
    div().id(match target {
        FriendsTab::Friends => "friends-tab-all",
        FriendsTab::Pending => "friends-tab-pending",
        FriendsTab::Add => "friends-tab-add",
    }).flex_1().px_2().py_2().rounded_md()
        .bg(rgb(if target == active_tab { colors.active } else { colors.card }))
        .border_1().border_color(rgb(if target == active_tab { colors.accent } else { colors.border }))
        .hover(|style| style.bg(rgb(colors.hover))).cursor_pointer().text_xs()
        .text_color(rgb(colors.text)).child(label)
        .on_click(cx.listener(move |this, _, _, cx| { this.friends_tab = target; cx.notify(); }))
}

fn friend_row(id: String, name: String, avatar_url: Option<String>, selected: bool, colors: Colors, cx: &mut Context<PlaynoryDesktop>) -> impl IntoElement + 'static {
    let row_id = format!("friend-row-{id}");
    let friend_id = id;
    let avatar = avatar_element(avatar_url.as_deref(), &name, 38.0, colors);
    div().id(row_id).w_full().px_3().py_2().rounded_md().border_1()
        .border_color(rgb(if selected { colors.accent } else { colors.border }))
        .bg(rgb(if selected { colors.active } else { colors.card }))
        .hover(|style| style.bg(rgb(colors.hover))).cursor_pointer()
        .flex().items_center().gap_3()
        .child(avatar)
        .child(div().flex_1().flex().flex_col().gap_1()
            .child(div().text_sm().text_color(rgb(colors.text)).child(name))
            .child(div().text_xs().text_color(rgb(colors.muted)).child("Amigo")))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.selected_friend = Some(friend_id.clone());
            cx.notify();
        }))
}

fn pending_friend_card(_request: &Friendship, profile: &SocialProfile, colors: Colors) -> impl IntoElement {
    div().w_full().p_3().rounded_lg().border_1().border_color(rgb(colors.border)).bg(rgb(colors.card))
        .flex().items_center().gap_3()
        .child(avatar_element(profile.avatar_url.as_deref(), &profile.username, 40.0, colors))
        .child(div().flex_1().flex().flex_col().gap_1()
            .child(div().text_sm().text_color(rgb(colors.text)).child(profile.username.clone()))
            .child(div().text_xs().text_color(rgb(colors.muted)).child("Solicitação recebida")))
}

fn channel_button(
    label: String,
    channel_id: String,
    is_voice: bool,
    selected: bool,
    colors: Colors,
    cx: &mut Context<PlaynoryDesktop>,
) -> impl IntoElement {
    let id = format!("community-channel-{channel_id}");
    let selected_id = channel_id;
    div().id(id).w_full().px_3().py_2().rounded_md()
        .bg(rgb(if selected { colors.active } else { colors.panel }))
        .border_1().border_color(rgb(if selected { colors.accent } else { colors.border }))
        .hover(|style| style.bg(rgb(colors.hover))).cursor_pointer().text_sm()
        .text_color(rgb(if selected { colors.text } else { colors.muted }))
        .child(format!("{}  {}", if is_voice { "♫" } else { "#" }, label))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select_channel(selected_id.clone(), cx);
        }))
}
fn bot_icon(dimension: f32, color: u32) -> gpui::AnyElement {
    Icon::new(ComponentIconName::Bot)
        .with_size(px(dimension))
        .text_color(rgb(color))
        .into_any_element()
}

fn dock_icon(glyph: DockIcon, color: u32) -> gpui::AnyElement {
    // SVGs próprios do dock: viewBox e área útil normalizados para que
    // os quatro símbolos tenham o mesmo tamanho aparente.
    let data: &'static [u8] = match glyph {
        DockIcon::Friends => include_bytes!("../assets/icons/dock-friends.svg"),
        DockIcon::SquadIq => include_bytes!("../assets/icons/dock-squad-iq.svg"),
        DockIcon::SquadBoard => include_bytes!("../assets/icons/dock-squad-board.svg"),
        DockIcon::ReplayRoom => include_bytes!("../assets/icons/dock-replay.svg"),
    };
    Icon::default()
        .data(data)
        .with_size(px(26.0))
        .text_color(rgb(color))
        .into_any_element()
}

fn dock_button(
    label: &'static str,
    glyph: DockIcon,
    target: Section,
    active_section: Section,
    id: &'static str,
    colors: Colors,
    cx: &mut Context<PlaynoryDesktop>,
) -> impl IntoElement {
    let selected = target == active_section;
    div().id(id).w(px(58.0)).h(px(68.0)).flex().flex_col().items_center().justify_start().pt_1().gap_1()
        .cursor_pointer()
        .child(div().w(px(47.0)).h(px(47.0)).flex().items_center().justify_center()
            .rounded(px(15.0)).border_1()
            .border_color(rgb(if selected { colors.accent } else { colors.border }))
            .bg(rgb(if selected { colors.active } else { colors.card }))
            .hover(|style| style.bg(rgb(colors.hover)))
            .child(div().w(px(32.0)).h(px(32.0)).flex().items_center().justify_center()
                .child(dock_icon(glyph, if selected { colors.text } else { colors.muted }))))
        .child(div().text_xs().text_color(rgb(if selected { colors.text } else { colors.muted })).child(label))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.section = target;
            this.notifications_open = false;
            this.profile_open = false;
            cx.notify();
        }))
}

fn community_dock_button(
    community: &Community,
    fallback_icon: &str,
    selected: bool,
    colors: Colors,
    cx: &mut Context<PlaynoryDesktop>,
) -> impl IntoElement {
    let community_id = community.id.clone();
    let name = community.name.clone();
    let icon = community_icon_element(
        community.icon.as_deref(),
        fallback_icon,
        &community.id,
        47.0,
        colors,
    );
    div().id(format!("dock-community-{}", community.id))
        .w(px(58.0)).h(px(68.0)).flex().flex_col().items_center().justify_start().pt_1().gap_1()
        .cursor_pointer()
        .child(div().w(px(47.0)).h(px(47.0)).flex().items_center().justify_center().border_1()
            .border_color(rgb(if selected { colors.accent } else { colors.border }))
            .rounded(px(15.0)).bg(rgb(if selected { colors.active } else { colors.card }))
            .child(icon))
        .child(div().w(px(58.0)).text_xs().text_color(rgb(if selected { colors.text } else { colors.muted }))
            .child(name))
        .on_click(cx.listener(move |this, _, _, cx| {
            this.select_community(community_id.clone(), cx);
        }))
}

fn community_icon_element(
    icon: Option<&str>,
    fallback_icon: &str,
    key: &str,
    dimension: f32,
    colors: Colors,
) -> gpui::AnyElement {
    if let Some(source) = icon.filter(|value| value.starts_with("https://") || value.starts_with("http://")) {
        let loading_icon = fallback_icon.to_string();
        let fallback = loading_icon.clone();
        img(source.to_string())
            .id(format!("community-icon-{key}"))
            .w(px(dimension)).h(px(dimension)).rounded(px(15.0))
            .with_loading(move || community_icon_badge(loading_icon.clone(), dimension, colors).into_any_element())
            .with_fallback(move || community_icon_badge(fallback.clone(), dimension, colors).into_any_element())
            .into_any_element()
    } else {
        let glyph = icon.map(str::trim).filter(|value| !value.is_empty())
            .unwrap_or(fallback_icon).to_string();
        community_icon_badge(glyph, dimension, colors).into_any_element()
    }
}

fn community_icon_badge(glyph: String, dimension: f32, colors: Colors) -> impl IntoElement {
    div().w(px(dimension)).h(px(dimension)).flex().items_center().justify_center()
        .rounded(px(15.0)).border_1().border_color(rgb(colors.border)).bg(rgb(colors.card))
        .text_lg().text_color(rgb(colors.text)).child(glyph)
}

fn header_action_button(label: &'static str, id: &'static str, action: HeaderAction, colors: Colors, cx: &mut Context<PlaynoryDesktop>) -> impl IntoElement {
    div().id(id).px_3().py_2().rounded_md().bg(rgb(colors.card))
        .hover(|style| style.bg(rgb(colors.hover))).cursor_pointer().text_sm()
        .text_color(rgb(colors.text)).child(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            match action {
                HeaderAction::Notifications => { this.notifications_open = !this.notifications_open; this.profile_open = false; }
                HeaderAction::Profile => { this.profile_open = !this.profile_open; this.notifications_open = false; }
                HeaderAction::CloseNotifications => this.notifications_open = false,
                HeaderAction::CloseProfile => this.profile_open = false,
                HeaderAction::CloseAssistant => this.assistant_open = false,
                HeaderAction::RefreshSocial => this.load_social_data(cx),
            }
            cx.notify();
        }))
}

fn main() {
    let _native_core_version = playnory_native_core::CORE_VERSION;
    application().with_assets(PlaynoryAssets).run(|cx: &mut App| {
        gpui_kit::init(cx);
        let http_client = PlaynoryHttpClient::new().expect("Não foi possível configurar HTTP para as imagens da Playnory");
        cx.set_http_client(Arc::new(http_client));
        let bounds = Bounds::centered(None, size(px(1360.0), px(860.0)), cx);
        cx.open_window(
            WindowOptions { window_bounds: Some(WindowBounds::Windowed(bounds)), ..Default::default() },
            |window, cx| cx.new(|cx| PlaynoryDesktop::new(window, cx)),
        ).detach_and_log_err(cx);
        cx.activate(true);
    });
}
