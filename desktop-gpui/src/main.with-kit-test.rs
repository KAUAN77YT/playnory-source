use gpui::{
    App, Bounds, Context, Render, Window, WindowBounds, WindowOptions, div, prelude::*, px, rgb,
    size,
};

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

struct PlaynoryDesktop {
    section: Section,
    friends_tab: FriendsTab,
    selected_friend: Option<&'static str>,
    selected_channel: &'static str,
    notifications_open: bool,
    profile_open: bool,
    assistant_open: bool,
}

impl PlaynoryDesktop {
    fn new() -> Self {
        Self {
            section: Section::Friends,
            friends_tab: FriendsTab::Friends,
            selected_friend: None,
            selected_channel: "geral",
            notifications_open: false,
            profile_open: false,
            assistant_open: false,
        }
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
                "Suas conexÃµes e conversas",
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
                        "Os pedidos recebidos aparecerÃ£o nesta Ã¡rea quando a integraÃ§Ã£o for conectada.",
                        colors,
                    ))
                    .into_any_element(),
                FriendsTab::Add => div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(info_card(
                        "Adicionar amigos",
                        "A busca por nome de jogador serÃ¡ conectada ao serviÃ§o de amizades.",
                        colors,
                    ))
                    .into_any_element(),
            })
            .child(div().flex_1())
            .child(info_card(
                "PrÃ©via da Ã¡rea social",
                "Os nomes exibidos agora sÃ£o demonstrativos. As amizades e mensagens reais ainda serÃ£o integradas.",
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
            .child(small_label("PREFERÃŠNCIAS DE JOGO", colors))
            .child(info_card("Jogo", "Fortnite Â· configurÃ¡vel", colors))
            .child(info_card("Estilo", "Casual ou competitivo", colors))
            .child(info_card("ExperiÃªncia", "NÃ­vel de habilidade", colors))
            .child(info_card("ComunicaÃ§Ã£o", "PreferÃªncia de voz", colors))
            .child(div().flex_1())
            .child(info_card(
                "Filtros demonstrativos",
                "Os filtros e a busca por jogadores serÃ£o implementados nesta Ã¡rea.",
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
                "PreparaÃ§Ã£o da equipe",
                colors,
            ))
            .child(small_label("PLANO ATUAL", colors))
            .child(info_card("OperaÃ§Ã£o", "Nova estratÃ©gia", colors))
            .child(info_card("Jogo", "Selecione o jogo da equipe", colors))
            .child(info_card("Participantes", "Jogadores e funÃ§Ãµes", colors))
            .child(div().flex_1())
            .child(info_card(
                "Quadro demonstrativo",
                "O planejamento compartilhado serÃ¡ integrado em uma prÃ³xima etapa.",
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
                "AnÃ¡lise de partidas",
                colors,
            ))
            .child(small_label("SESSÃƒO", colors))
            .child(info_card(
                "RevisÃ£o atual",
                "Nenhuma gravaÃ§Ã£o selecionada",
                colors,
            ))
            .child(info_card("Marcadores", "Momentos importantes", colors))
            .child(div().flex_1())
            .child(info_card(
                "Arquivos locais",
                "A seleÃ§Ã£o e reproduÃ§Ã£o de gravaÃ§Ãµes serÃ£o adicionadas nesta Ã¡rea.",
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
                "Canais e espaÃ§os compartilhados",
                colors,
            ))
            .child(small_label("COMUNIDADE DEMONSTRATIVA", colors))
            .child(info_card(
                "Comunidade Gamer",
                "EspaÃ§o de exemplo para a nova navegaÃ§Ã£o",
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
                "# fÃ³rum",
                "forum",
                self.selected_channel,
                colors,
                cx,
            ))
            .child(small_label("CANAIS DE VOZ", colors))
            .child(info_card(
                "Sala de voz",
                "Os canais de voz aparecerÃ£o nesta lista.",
                colors,
            ))
            .child(div().flex_1())
            .child(info_card(
                "Estrutura em evoluÃ§Ã£o",
                "Cargos, permissÃµes, fÃ³runs e enquetes serÃ£o integrados gradualmente.",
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
                    "A conexÃ£o de mensagens serÃ¡ integrada ao Supabase nesta etapa da migraÃ§Ã£o.",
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
                        .child("Suas conversas comeÃ§am aqui"),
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
                        "A caixa de mensagens serÃ¡ conectada quando integrarmos o serviÃ§o de conversas.",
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
                        "Configure jogos favoritos, estilo, experiÃªncia, funÃ§Ã£o e disponibilidade para voz.",
                        colors,
                    ))
                    .child(info_card(
                        "Jogadores compatÃ­veis",
                        "Os resultados de compatibilidade aparecerÃ£o aqui quando a busca estiver conectada.",
                        colors,
                    ))
                    .child(info_card(
                        "Descoberta de equipe",
                        "Encontre pessoas que procuram jogar os mesmos tÃ­tulos.",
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
                        "OperaÃ§Ã£o da equipe",
                        "Defina o jogo, o objetivo e o plano da partida.",
                        colors,
                    ))
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .child(div().flex_1().child(info_card(
                                "Jogadores e funÃ§Ãµes",
                                "Participantes, funÃ§Ãµes e prontidÃ£o.",
                                colors,
                            )))
                            .child(div().flex_1().child(info_card(
                                "Mapa tÃ¡tico",
                                "Mapa, marcaÃ§Ãµes e pontos estratÃ©gicos.",
                                colors,
                            ))),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_3()
                            .child(div().flex_1().child(info_card(
                                "EstratÃ©gia",
                                "AnotaÃ§Ãµes e plano de execuÃ§Ã£o.",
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
                "Revise jogadas, registre momentos e prepare a prÃ³xima partida.",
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
                                    .child("Ãrea de reproduÃ§Ã£o de vÃ­deo"),
                            ),
                    )
                    .child(info_card(
                        "Timeline e marcaÃ§Ãµes",
                        "Os marcadores de momentos importantes serÃ£o exibidos nesta Ã¡rea.",
                        colors,
                    ))
                    .child(info_card(
                        "AnotaÃ§Ãµes da partida",
                        "Registre boas jogadas, decisÃµes e pontos de melhoria.",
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
                format!("Canal #{} Â· espaÃ§o demonstrativo", self.selected_channel),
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
                        "Bem-vindo Ã  comunidade",
                        "As mensagens do canal selecionado aparecerÃ£o aqui apÃ³s a integraÃ§Ã£o com o backend.",
                        colors,
                    ))
                    .child(info_card(
                        "Conversas e participaÃ§Ã£o",
                        "FÃ³runs, enquetes, cargos e permissÃµes farÃ£o parte das prÃ³ximas etapas.",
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
                        "O envio de mensagens serÃ¡ conectado ao Supabase na etapa de integraÃ§Ã£o.",
                        colors,
                    )),
            )
    }
}

impl Render for PlaynoryDesktop {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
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
                            .child(header_action_button("NotificaÃ§Ãµes", "header-notifications", HeaderAction::Notifications, colors, cx))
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
                                    "Este painel serÃ¡ conectado ao assistente nativo. NÃ£o terÃ¡ acesso a mensagens privadas nem a dados pessoais de outros usuÃ¡rios.",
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
                        .child(div().text_lg().text_color(rgb(colors.text)).child("NotificaÃ§Ãµes"))
                        .child(info_card(
                            "Tudo tranquilo por aqui",
                            "A central de notificaÃ§Ãµes serÃ¡ conectada aos eventos reais da conta.",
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
                        .child(div().text_lg().text_color(rgb(colors.text)).child("Perfil e aparÃªncia"))
                        .child(info_card(
                            "PersonalizaÃ§Ã£o",
                            "As opÃ§Ãµes de perfil, tema e cores serÃ£o implementadas nesta Ã¡rea.",
                            colors,
                        ))
                        .child(header_action_button("Fechar", "close-profile", HeaderAction::CloseProfile, colors, cx)),
                )
            })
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
    // Marca o uso do nÃºcleo compartilhado; seus serviÃ§os serÃ£o conectados nas prÃ³ximas etapas.
    let _native_core_version = playnory_native_core::CORE_VERSION;

    gpui_kit::application().with_assets(gpui_kit::assets::Assets).run(|cx: &mut App| {
        gpui_kit::init(cx);
        let bounds = Bounds::centered(None, size(px(1280.0), px(800.0)), cx);
        gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            |_, cx| cx.new(|_| PlaynoryDesktop::new()),
        )
        .detach_and_log_err(cx);
        cx.activate(true);
    });
}

