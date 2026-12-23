use gpui::{
    App, Bounds, Context, Render, Window, WindowBounds, WindowOptions, div, prelude::*, px, rgb,
    size,
};
use gpui_platform::application;
use gpui_kit::base::input::{Input, InputEditorStyle, InputState};
use playnory_native_core::{
    auth::SupabaseAuthClient,
    playnory_auth_session::{ActiveSession, AuthSessionManager, SignUpOutcome},
    supabase_config::SupabaseConfig,
};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq)]
enum AuthMode {
    SignIn,
    SignUp,
}

enum AuthCompletion {
    SignedIn(ActiveSession),
    EmailConfirmationRequired,
}

const BRAND_PURPLE: u32 = 0x7C5CFF;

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
enum HeaderAction {
    Notifications,
    Profile,
    CloseNotifications,
    CloseProfile,
}

#[derive(Clone, Copy)]
struct Colors {
    background: u32,
    panel: u32,
    card: u32,
    hover: u32,
    active: u32,
    border: u32,
    text: u32,
    muted: u32,
    accent: u32,
}

impl Colors {
    fn black_minimal() -> Self {
        Self {
            background: 0x0A0B0D,
            panel: 0x111317,
            card: 0x171A20,
            hover: 0x191D24,
            active: 0x1F232B,
            border: 0x22262F,
            text: 0xECEEF2,
            muted: 0x8B92A0,
            accent: 0xE6E8EC,
        }
    }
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
    selected_friend: Option<&'static str>,
    selected_channel: &'static str,
    notifications_open: bool,
    profile_open: bool,
    assistant_open: bool,

    email_input: gpui::Entity<InputState>,
    password_input: gpui::Entity<InputState>,
    username_input: gpui::Entity<InputState>,

    auth_manager: Option<Arc<AuthSessionManager>>,
    auth_config_error: Option<String>,
    auth_session: Option<ActiveSession>,
    auth_mode: AuthMode,
    auth_loading: bool,
    auth_restoring: bool,
    auth_feedback: Option<String>,
}

impl PlaynoryDesktop {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let email_input = make_auth_input(window, cx, "Seu e-mail", false);
        let password_input = make_auth_input(window, cx, "Sua senha", true);
        let username_input = make_auth_input(window, cx, "Nome de jogador", false);

        let (auth_manager, auth_config_error) =
            match SupabaseConfig::from_build_environment() {
                Some(config) => match SupabaseAuthClient::new(config) {
                    Ok(client) => (
                        Some(Arc::new(AuthSessionManager::new(client))),
                        None,
                    ),
                    Err(error) => (None, Some(error.to_string())),
                },
                None => (
                    None,
                    Some(
                        "Configuracao publica do Supabase nao encontrada. Confira o .env e compile novamente."
                            .to_string(),
                    ),
                ),
            };

        let mut app = Self {
            section: Section::Friends,
            friends_tab: FriendsTab::Friends,
            selected_friend: None,
            selected_channel: "geral",
            notifications_open: false,
            profile_open: false,
            assistant_open: false,

            email_input,
            password_input,
            username_input,

            auth_manager,
            auth_config_error,
            auth_session: None,
            auth_mode: AuthMode::SignIn,
            auth_loading: false,
            auth_restoring: false,
            auth_feedback: None,
        };

        // Restaura automaticamente uma sessao salva no cofre do Windows.
        if let Some(manager) = app.auth_manager.clone() {
            app.auth_restoring = true;

            cx.spawn(async move |view, cx| {
                let result = cx
                    .background_spawn(async move {
                        manager.restore_session()
                    })
                    .await;

                let _ = view.update(cx, |app, cx| {
                    app.auth_restoring = false;

                    match result {
                        Ok(Some(session)) => {
                            app.auth_session = Some(session);
                            app.auth_feedback = None;
                        }
                        Ok(None) => {}
                        Err(error) => {
                            app.auth_feedback = Some(format!(
                                "Nao foi possivel restaurar a sessao: {error}"
                            ));
                        }
                    }

                    cx.notify();
                });
            })
            .detach();
        }

        app
    }

    fn submit_auth(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.auth_loading || self.auth_restoring {
            return;
        }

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
            let result = cx
                .background_spawn(async move {
                    match mode {
                        AuthMode::SignIn => {
                            manager.sign_in(&email, &password)
                                .map(AuthCompletion::SignedIn)
                        }
                        AuthMode::SignUp => {
                            manager.sign_up(&email, &password, &username)
                                .map(|outcome| match outcome {
                                    SignUpOutcome::SignedIn(session) => {
                                        AuthCompletion::SignedIn(session)
                                    }
                                    SignUpOutcome::EmailConfirmationRequired => {
                                        AuthCompletion::EmailConfirmationRequired
                                    }
                                })
                        }
                    }
                })
                .await;

            let _ = view.update(cx, |app, cx| {
                app.auth_loading = false;

                match result {
                    Ok(AuthCompletion::SignedIn(session)) => {
                        app.auth_session = Some(session);
                        app.auth_feedback = None;
                    }
                    Ok(AuthCompletion::EmailConfirmationRequired) => {
                        app.auth_feedback = Some(
                            "Conta criada! Confira seu e-mail para confirmar o cadastro antes de entrar."
                                .to_string(),
                        );
                    }
                    Err(error) => {
                        app.auth_feedback = Some(error.to_string());
                    }
                }

                cx.notify();
            });
        })
        .detach();
    }

    fn render_auth_screen(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let colors = Colors::black_minimal();

        let title = match self.auth_mode {
            AuthMode::SignIn => "Bem-vindo de volta",
            AuthMode::SignUp => "Crie sua conta",
        };

        let action_label = match self.auth_mode {
            AuthMode::SignIn => "Entrar na Playnory",
            AuthMode::SignUp => "Criar minha conta",
        };

        let mut panel = div()
            .w(px(430.0))
            .p_4()
            .rounded_lg()
            .border_1()
            .border_color(rgb(colors.border))
            .bg(rgb(colors.panel))
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div()
                    .text_lg()
                    .text_color(rgb(colors.text))
                    .child("PLAYNORY"),
            )
            .child(
                div()
                    .text_lg()
                    .text_color(rgb(colors.text))
                    .child(title),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(colors.muted))
                    .child("Entre para encontrar sua equipe, conversar e jogar junto."),
            );

        if self.auth_mode == AuthMode::SignUp {
            panel = panel
                .child(
                    div()
                        .text_sm()
                        .text_color(rgb(colors.muted))
                        .child("Nome de jogador"),
                )
                .child(
                    div()
                        .w_full()
                        .h(px(46.0))
                        .px_3()
                        .flex()
                        .items_center()
                        .rounded_md()
                        .border_1()
                        .border_color(rgb(colors.border))
                        .bg(rgb(colors.card))
                        .child(Input::new(&self.username_input)),
                );
        }

        panel = panel
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(colors.muted))
                    .child("E-mail"),
            )
            .child(
                div()
                    .w_full()
                    .h(px(46.0))
                    .px_3()
                    .flex()
                    .items_center()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(colors.border))
                    .bg(rgb(colors.card))
                    .child(Input::new(&self.email_input)),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(rgb(colors.muted))
                    .child("Senha"),
            )
            .child(
                div()
                    .w_full()
                    .h(px(46.0))
                    .px_3()
                    .flex()
                    .items_center()
                    .rounded_md()
                    .border_1()
                    .border_color(rgb(colors.border))
                    .bg(rgb(colors.card))
                    .child(Input::new(&self.password_input)),
            );

        if self.auth_restoring {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(rgb(colors.muted))
                    .child("Verificando sua sessao salva..."),
            );
        }

        if let Some(message) = self
            .auth_feedback
            .as_ref()
            .or(self.auth_config_error.as_ref())
        {
            panel = panel.child(
                div()
                    .text_sm()
                    .text_color(rgb(0xFFB9A8))
                    .child(message.clone()),
            );
        }

        panel = panel.child(
            div().id("auth-submit")
                .w_full()
                .h(px(46.0))
                .flex()
                .items_center()
                .justify_center()
                .rounded_md()
                .bg(rgb(colors.accent))
                .text_color(rgb(colors.background))
                .cursor_pointer()
                .child(if self.auth_loading {
                    "Conectando..."
                } else {
                    action_label
                })
                .on_click(cx.listener(|app, _, window, cx| {
                    app.submit_auth(window, cx);
                })),
        );

        panel = panel.child(
            div().id("auth-mode-toggle")
                .w_full()
                .py_2()
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .text_sm()
                .text_color(rgb(colors.muted))
                .child(match self.auth_mode {
                    AuthMode::SignIn => "Ainda nao tem conta? Criar conta",
                    AuthMode::SignUp => "Ja tem uma conta? Entrar",
                })
                .on_click(cx.listener(|app, _, _, cx| {
                    app.auth_mode = match app.auth_mode {
                        AuthMode::SignIn => AuthMode::SignUp,
                        AuthMode::SignUp => AuthMode::SignIn,
                    };
                    app.auth_feedback = None;
                    cx.notify();
                })),
        );

        div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(rgb(colors.background))
            .child(panel)
            .into_any_element()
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
        div()
            .w(px(264.0))
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .bg(rgb(colors.panel))
            .child(section_heading(
                "Amigos & PV",
                "Suas conexões e conversas",
                colors,
            ))
            .child(
                div()
                    .flex()
                    .gap_1()
                    .child(friends_tab_button(
                        "Amigos",
                        FriendsTab::Friends,
                        self.friends_tab,
                        colors,
                        cx,
                    ))
                    .child(friends_tab_button(
                        "Pendentes",
                        FriendsTab::Pending,
                        self.friends_tab,
                        colors,
                        cx,
                    ))
                    .child(friends_tab_button(
                        "Adicionar",
                        FriendsTab::Add,
                        self.friends_tab,
                        colors,
                        cx,
                    )),
            )
            .child(div().px_1().py_1().text_xs().text_color(rgb(colors.muted)).child(
                match self.friends_tab {
                    FriendsTab::Friends => "CONVERSAS E AMIGOS",
                    FriendsTab::Pending => "PEDIDOS DE AMIZADE",
                    FriendsTab::Add => "ENCONTRAR JOGADORES",
                },
            ))
            .child(match self.friends_tab {
                FriendsTab::Friends => div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(friend_row("Jogador 1", self.selected_friend == Some("Jogador 1"), colors, cx))
                    .child(friend_row("Jogador 2", self.selected_friend == Some("Jogador 2"), colors, cx))
                    .child(friend_row("Jogador 3", self.selected_friend == Some("Jogador 3"), colors, cx))
                    .into_any_element(),
                FriendsTab::Pending => div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(info_card(
                        "Nenhum pedido pendente",
                        "Os pedidos recebidos aparecerão nesta área quando a integração for conectada.",
                        colors,
                    ))
                    .into_any_element(),
                FriendsTab::Add => div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(info_card(
                        "Adicionar amigos",
                        "A busca por nome de jogador será conectada ao serviço de amizades.",
                        colors,
                    ))
                    .into_any_element(),
            })
            .child(div().flex_1())
            .child(info_card(
                "Prévia da área social",
                "Os nomes exibidos agora são demonstrativos. As amizades e mensagens reais ainda serão integradas.",
                colors,
            ))
    }

    fn render_squad_iq_panel(&self, colors: Colors) -> impl IntoElement {
        div()
            .w(px(264.0))
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .bg(rgb(colors.panel))
            .child(section_heading("Squad IQ", "Descoberta de equipe", colors))
            .child(small_label("PREFERÊNCIAS DE JOGO", colors))
            .child(info_card("Jogo", "Fortnite · configurável", colors))
            .child(info_card("Estilo", "Casual ou competitivo", colors))
            .child(info_card("Experiência", "Nível de habilidade", colors))
            .child(info_card("Comunicação", "Preferência de voz", colors))
            .child(div().flex_1())
            .child(info_card(
                "Filtros demonstrativos",
                "Os filtros e a busca por jogadores serão implementados nesta área.",
                colors,
            ))
    }

    fn render_squad_board_panel(&self, colors: Colors) -> impl IntoElement {
        div()
            .w(px(264.0))
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .bg(rgb(colors.panel))
            .child(section_heading(
                "Squad Board",
                "Preparação da equipe",
                colors,
            ))
            .child(small_label("PLANO ATUAL", colors))
            .child(info_card("Operação", "Nova estratégia", colors))
            .child(info_card("Jogo", "Selecione o jogo da equipe", colors))
            .child(info_card("Participantes", "Jogadores e funções", colors))
            .child(div().flex_1())
            .child(info_card(
                "Quadro demonstrativo",
                "O planejamento compartilhado será integrado em uma próxima etapa.",
                colors,
            ))
    }

    fn render_replay_panel(&self, colors: Colors) -> impl IntoElement {
        div()
            .w(px(264.0))
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .bg(rgb(colors.panel))
            .child(section_heading(
                "Replay Room",
                "Análise de partidas",
                colors,
            ))
            .child(small_label("SESSÃO", colors))
            .child(info_card(
                "Revisão atual",
                "Nenhuma gravação selecionada",
                colors,
            ))
            .child(info_card("Marcadores", "Momentos importantes", colors))
            .child(div().flex_1())
            .child(info_card(
                "Arquivos locais",
                "A seleção e reprodução de gravações serão adicionadas nesta área.",
                colors,
            ))
    }

    fn render_communities_panel(&self, colors: Colors, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(264.0))
            .flex_none()
            .flex()
            .flex_col()
            .gap_3()
            .p_3()
            .bg(rgb(colors.panel))
            .child(section_heading(
                "Comunidades",
                "Canais e espaços compartilhados",
                colors,
            ))
            .child(small_label("COMUNIDADE DEMONSTRATIVA", colors))
            .child(info_card(
                "Comunidade Gamer",
                "Espaço de exemplo para a nova navegação",
                colors,
            ))
            .child(small_label("CANAIS DE TEXTO", colors))
            .child(channel_button(
                "# geral",
                "geral",
                self.selected_channel,
                colors,
                cx,
            ))
            .child(channel_button(
                "# novidades",
                "novidades",
                self.selected_channel,
                colors,
                cx,
            ))
            .child(channel_button(
                "# fórum",
                "forum",
                self.selected_channel,
                colors,
                cx,
            ))
            .child(small_label("CANAIS DE VOZ", colors))
            .child(info_card(
                "Sala de voz",
                "Os canais de voz aparecerão nesta lista.",
                colors,
            ))
            .child(div().flex_1())
            .child(info_card(
                "Estrutura em evolução",
                "Cargos, permissões, fóruns e enquetes serão integrados gradualmente.",
                colors,
            ))
    }

    fn render_main_content(&self, colors: Colors) -> gpui::AnyElement {
        match self.section {
            Section::Friends => self.render_friends_content(colors).into_any_element(),
            Section::SquadIq => self.render_squad_iq_content(colors).into_any_element(),
            Section::SquadBoard => self.render_squad_board_content(colors).into_any_element(),
            Section::ReplayRoom => self.render_replay_content(colors).into_any_element(),
            Section::Communities => self.render_communities_content(colors).into_any_element(),
        }
    }

    fn render_friends_content(&self, colors: Colors) -> impl IntoElement {
        let conversation = match self.selected_friend {
            Some(friend) => div()
                .flex_1()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .p_5()
                .child(
                    div()
                        .text_xl()
                        .text_color(rgb(colors.text))
                        .child(format!("Conversa com {friend}")),
                )
                .child(div().text_sm().text_color(rgb(colors.muted)).child(
                    "A conexão de mensagens será integrada ao Supabase nesta etapa da migração.",
                ))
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
                        "Campo de mensagem",
                        "A caixa de mensagens será conectada quando integrarmos o serviço de conversas.",
                        colors,
                    )),
            )
    }

    fn render_squad_iq_content(&self, colors: Colors) -> impl IntoElement {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .bg(rgb(colors.background))
            .child(page_header(
                "Playnory Squad IQ",
                "Encontre jogadores que combinam com seu jeito de jogar.",
                colors,
            ))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_5()
                    .child(info_card(
                        "Seu perfil de jogo",
                        "Configure jogos favoritos, estilo, experiência, função e disponibilidade para voz.",
                        colors,
                    ))
                    .child(info_card(
                        "Jogadores compatíveis",
                        "Os resultados de compatibilidade aparecerão aqui quando a busca estiver conectada.",
                        colors,
                    ))
                    .child(info_card(
                        "Descoberta de equipe",
                        "Encontre pessoas que procuram jogar os mesmos títulos.",
                        colors,
                    )),
            )
    }

    fn render_squad_board_content(&self, colors: Colors) -> impl IntoElement {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .bg(rgb(colors.background))
            .child(page_header(
                "Playnory Squad Board",
                "Planeje a partida e organize sua equipe.",
                colors,
            ))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_5()
                    .child(info_card(
                        "Operação da equipe",
                        "Defina o jogo, o objetivo e o plano da partida.",
                        colors,
                    ))
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .child(div().flex_1().child(info_card(
                                "Jogadores e funções",
                                "Participantes, funções e prontidão.",
                                colors,
                            )))
                            .child(div().flex_1().child(info_card(
                                "Mapa tático",
                                "Mapa, marcações e pontos estratégicos.",
                                colors,
                            ))),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .child(div().flex_1().child(info_card(
                                "Estratégia",
                                "Anotações e plano de execução.",
                                colors,
                            )))
                            .child(div().flex_1().child(info_card(
                                "Checklist",
                                "Objetivos e tarefas antes da partida.",
                                colors,
                            ))),
                    ),
            )
    }

    fn render_replay_content(&self, colors: Colors) -> impl IntoElement {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .bg(rgb(colors.background))
            .child(page_header(
                "Playnory Replay Room",
                "Revise jogadas, registre momentos e prepare a próxima partida.",
                colors,
            ))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_5()
                    .child(
                        div()
                            .flex_1()
                            .w_full()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded_lg()
                            .border_1()
                            .border_color(rgb(colors.border))
                            .bg(rgb(colors.card))
                            .child(
                                div()
                                    .text_lg()
                                    .text_color(rgb(colors.muted))
                                    .child("Área de reprodução de vídeo"),
                            ),
                    )
                    .child(info_card(
                        "Timeline e marcações",
                        "Os marcadores de momentos importantes serão exibidos nesta área.",
                        colors,
                    ))
                    .child(info_card(
                        "Anotações da partida",
                        "Registre boas jogadas, decisões e pontos de melhoria.",
                        colors,
                    )),
            )
    }

    fn render_communities_content(&self, colors: Colors) -> impl IntoElement {
        div()
            .flex_1()
            .flex()
            .flex_col()
            .bg(rgb(colors.background))
            .child(page_header(
                "Comunidade Gamer",
                format!("Canal #{} · espaço demonstrativo", self.selected_channel),
                colors,
            ))
            .child(
                div()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .p_5()
                    .child(info_card(
                        "Bem-vindo à comunidade",
                        "As mensagens do canal selecionado aparecerão aqui após a integração com o backend.",
                        colors,
                    ))
                    .child(info_card(
                        "Conversas e participação",
                        "Fóruns, enquetes, cargos e permissões farão parte das próximas etapas.",
                        colors,
                    )),
            )
            .child(
                div()
                    .flex_none()
                    .p_3()
                    .bg(rgb(colors.panel))
                    .child(info_card(
                        "Campo de mensagem",
                        "O envio de mensagens será conectado ao Supabase na etapa de integração.",
                        colors,
                    )),
            )
    }
}

impl Render for PlaynoryDesktop {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.auth_session.is_none() {
            return self.render_auth_screen(cx);
        }

        let colors = Colors::black_minimal();

        let dock = div()
            .h(px(72.0))
            .flex_none()
            .flex()
            .items_center()
            .gap_2()
            .px_3()
            .bg(rgb(colors.panel))
            .child(dock_button(
                "Amigos & PV",
                Section::Friends,
                self.section,
                "dock-friends",
                colors,
                cx,
            ))
            .child(dock_button(
                "Squad IQ",
                Section::SquadIq,
                self.section,
                "dock-squad-iq",
                colors,
                cx,
            ))
            .child(dock_button(
                "Squad Board",
                Section::SquadBoard,
                self.section,
                "dock-squad-board",
                colors,
                cx,
            ))
            .child(dock_button(
                "Replay Room",
                Section::ReplayRoom,
                self.section,
                "dock-replay",
                colors,
                cx,
            ))
            .child(div().w(px(1.0)).h(px(30.0)).bg(rgb(colors.border)))
            .child(dock_button(
                "Comunidades",
                Section::Communities,
                self.section,
                "dock-communities",
                colors,
                cx,
            ));

        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(colors.background))
            .text_color(rgb(colors.text))
            .child(
                div()
                    .h(px(64.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap_4()
                    .px_5()
                    .bg(rgb(colors.panel))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .w(px(34.0))
                                    .h(px(34.0))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .rounded_md()
                                    .bg(rgb(BRAND_PURPLE))
                                    .text_color(rgb(0xFFFFFF))
                                    .child("P"),
                            )
                            .child(div().text_lg().text_color(rgb(colors.text)).child("PLAYNORY")),
                    )
                    .child(
                        div()
                            .flex_1()
                            .h(px(38.0))
                            .flex()
                            .items_center()
                            .px_3()
                            .rounded_md()
                            .border_1()
                            .border_color(rgb(colors.border))
                            .bg(rgb(colors.card))
                            .text_sm()
                            .text_color(rgb(colors.muted))
                            .child("Pesquisar comunidades e jogadores"),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(header_action_button("Notificações", "header-notifications", HeaderAction::Notifications, colors, cx))
                            .child(header_action_button("Perfil", "header-profile", HeaderAction::Profile, colors, cx)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .flex()
                    .child(self.render_context_panel(colors, cx))
                    .child(self.render_main_content(colors)),
            )
            .child(dock)
            .child(
                div()
                    .absolute()
                    .bottom(px(88.0))
                    .right(px(20.0))
                    .flex()
                    .flex_col()
                    .items_end()
                    .gap_2()
                    .when(self.assistant_open, |panel| {
                        panel.child(
                            div()
                                .w(px(330.0))
                                .p_4()
                                .rounded_lg()
                                .border_1()
                                .border_color(rgb(colors.border))
                                .bg(rgb(colors.panel))
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(div().text_lg().text_color(rgb(colors.text)).child(
                                    "Assistente Pessoal Gamer",
                                ))
                                .child(info_card(
                                    "Assistente da Playnory",
                                    "Este painel será conectado ao assistente nativo. Não terá acesso a mensagens privadas nem a dados pessoais de outros usuários.",
                                    colors,
                                )),
                        )
                    })
                    .child(
                        div()
                            .id("assistant-toggle")
                            .px_3()
                            .py_2()
                            .rounded_md()
                            .border_1()
                            .border_color(rgb(colors.border))
                            .bg(rgb(colors.card))
                            .hover(|style| style.bg(rgb(colors.hover)))
                            .cursor_pointer()
                            .text_sm()
                            .text_color(rgb(colors.text))
                            .child(if self.assistant_open {
                                "Fechar assistente"
                            } else {
                                "Assistente Gamer"
                            })
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.assistant_open = !this.assistant_open;
                                cx.notify();
                            })),
                    ),
            )
            .when(self.notifications_open, |root| {
                root.child(
                    div()
                        .absolute()
                        .top(px(72.0))
                        .right(px(150.0))
                        .w(px(300.0))
                        .p_4()
                        .rounded_lg()
                        .border_1()
                        .border_color(rgb(colors.border))
                        .bg(rgb(colors.panel))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(div().text_lg().text_color(rgb(colors.text)).child("Notificações"))
                        .child(info_card(
                            "Tudo tranquilo por aqui",
                            "A central de notificações será conectada aos eventos reais da conta.",
                            colors,
                        ))
                        .child(header_action_button("Fechar", "close-notifications", HeaderAction::CloseNotifications, colors, cx)),
                )
            })
            .when(self.profile_open, |root| {
                root.child(
                    div()
                        .absolute()
                        .top(px(72.0))
                        .right(px(18.0))
                        .w(px(310.0))
                        .p_4()
                        .rounded_lg()
                        .border_1()
                        .border_color(rgb(colors.border))
                        .bg(rgb(colors.panel))
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child(div().text_lg().text_color(rgb(colors.text)).child("Perfil e aparência"))
                        .child(info_card(
                            "Personalização",
                            "As opções de perfil, tema e cores serão implementadas nesta área.",
                            colors,
                        ))
                        .child(header_action_button("Fechar", "close-profile", HeaderAction::CloseProfile, colors, cx)),
                )
            })
            .into_any_element()
    }
}

fn section_heading(
    title: &'static str,
    subtitle: &'static str,
    colors: Colors,
) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .gap_1()
        .child(div().text_lg().text_color(rgb(colors.text)).child(title))
        .child(
            div()
                .text_xs()
                .text_color(rgb(colors.muted))
                .child(subtitle),
        )
}

fn page_header(
    title: &'static str,
    subtitle: impl Into<String>,
    colors: Colors,
) -> impl IntoElement {
    div()
        .h(px(76.0))
        .flex_none()
        .flex()
        .flex_col()
        .justify_center()
        .gap_1()
        .px_5()
        .bg(rgb(colors.panel))
        .child(div().text_lg().text_color(rgb(colors.text)).child(title))
        .child(
            div()
                .text_xs()
                .text_color(rgb(colors.muted))
                .child(subtitle.into()),
        )
}

fn small_label(label: &'static str, colors: Colors) -> impl IntoElement {
    div()
        .px_2()
        .py_1()
        .text_xs()
        .text_color(rgb(colors.muted))
        .child(label)
}

fn info_card(title: &'static str, body: &'static str, colors: Colors) -> impl IntoElement {
    div()
        .w_full()
        .p_3()
        .rounded_lg()
        .border_1()
        .border_color(rgb(colors.border))
        .bg(rgb(colors.card))
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_sm().text_color(rgb(colors.text)).child(title))
        .child(div().text_xs().text_color(rgb(colors.muted)).child(body))
}

fn friends_tab_button(
    label: &'static str,
    target: FriendsTab,
    active_tab: FriendsTab,
    colors: Colors,
    cx: &mut Context<PlaynoryDesktop>,
) -> impl IntoElement {
    div()
        .id(match target {
            FriendsTab::Friends => "friends-tab-all",
            FriendsTab::Pending => "friends-tab-pending",
            FriendsTab::Add => "friends-tab-add",
        })
        .flex_1()
        .px_2()
        .py_2()
        .rounded_md()
        .bg(rgb(if target == active_tab {
            colors.active
        } else {
            colors.card
        }))
        .hover(|style| style.bg(rgb(colors.hover)))
        .cursor_pointer()
        .text_xs()
        .text_color(rgb(colors.text))
        .child(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.friends_tab = target;
            cx.notify();
        }))
}

fn friend_row(
    name: &'static str,
    selected: bool,
    colors: Colors,
    cx: &mut Context<PlaynoryDesktop>,
) -> impl IntoElement {
    div()
        .id(match name {
            "Jogador 1" => "friend-row-1",
            "Jogador 2" => "friend-row-2",
            _ => "friend-row-3",
        })
        .w_full()
        .px_3()
        .py_3()
        .rounded_md()
        .border_1()
        .border_color(rgb(if selected {
            colors.accent
        } else {
            colors.border
        }))
        .bg(rgb(if selected { colors.active } else { colors.card }))
        .hover(|style| style.bg(rgb(colors.hover)))
        .cursor_pointer()
        .text_sm()
        .text_color(rgb(colors.text))
        .child(name)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.selected_friend = Some(name);
            cx.notify();
        }))
}

fn channel_button(
    label: &'static str,
    channel: &'static str,
    selected_channel: &'static str,
    colors: Colors,
    cx: &mut Context<PlaynoryDesktop>,
) -> impl IntoElement {
    div()
        .id(match channel {
            "geral" => "community-channel-general",
            "novidades" => "community-channel-news",
            _ => "community-channel-forum",
        })
        .w_full()
        .px_3()
        .py_2()
        .rounded_md()
        .bg(rgb(if channel == selected_channel {
            colors.active
        } else {
            colors.panel
        }))
        .hover(|style| style.bg(rgb(colors.hover)))
        .cursor_pointer()
        .text_sm()
        .text_color(rgb(if channel == selected_channel {
            colors.text
        } else {
            colors.muted
        }))
        .child(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.selected_channel = channel;
            cx.notify();
        }))
}

fn dock_button(
    label: &'static str,
    target: Section,
    active_section: Section,
    id: &'static str,
    colors: Colors,
    cx: &mut Context<PlaynoryDesktop>,
) -> impl IntoElement {
    div()
        .id(id)
        .px_3()
        .py_2()
        .rounded_md()
        .border_1()
        .border_color(rgb(if target == active_section {
            colors.accent
        } else {
            colors.border
        }))
        .bg(rgb(if target == active_section {
            colors.active
        } else {
            colors.panel
        }))
        .hover(|style| style.bg(rgb(colors.hover)))
        .cursor_pointer()
        .text_sm()
        .text_color(rgb(if target == active_section {
            colors.text
        } else {
            colors.muted
        }))
        .child(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            this.section = target;
            this.notifications_open = false;
            this.profile_open = false;
            cx.notify();
        }))
}

fn header_action_button(
    label: &'static str,
    id: &'static str,
    action: HeaderAction,
    colors: Colors,
    cx: &mut Context<PlaynoryDesktop>,
) -> impl IntoElement {
    div()
        .id(id)
        .px_3()
        .py_2()
        .rounded_md()
        .bg(rgb(colors.card))
        .hover(|style| style.bg(rgb(colors.hover)))
        .cursor_pointer()
        .text_sm()
        .text_color(rgb(colors.text))
        .child(label)
        .on_click(cx.listener(move |this, _, _, cx| {
            match action {
                HeaderAction::Notifications => {
                    this.notifications_open = !this.notifications_open;
                    this.profile_open = false;
                }
                HeaderAction::Profile => {
                    this.profile_open = !this.profile_open;
                    this.notifications_open = false;
                }
                HeaderAction::CloseNotifications => this.notifications_open = false,
                HeaderAction::CloseProfile => this.profile_open = false,
            }
            cx.notify();
        }))
}

fn main() {
    // Marca o uso do núcleo compartilhado; seus serviços serão conectados nas próximas etapas.
    let _native_core_version = playnory_native_core::CORE_VERSION;

    application().run(|cx: &mut App| {
        gpui_kit::init(cx);
        let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |window, cx| cx.new(|cx| PlaynoryDesktop::new(window, cx)),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}
