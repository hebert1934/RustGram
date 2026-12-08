use crate::app::ChatInfo;
use crate::config::Config;
use crate::telegram::TelegramClient;
use crate::widgets::{MessageData, message_data_from_raw};
use eframe::egui;
use egui::{Align, Align2, Color32, CornerRadius, Layout, RichText, Sense, Stroke, Vec2};
use std::collections::{HashMap, HashSet};
use tokio::runtime::Runtime;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

struct AccountData {
    user_id: i64,
    chats: Vec<ChatInfo>,
}

enum GuiEvent {
    Connected(Result<(TelegramClient, Option<AccountData>), String>),
    LoginCodeSent(Result<(), String>),
    PasswordRequired,
    SignedIn(Result<AccountData, String>),
    AccountLoaded(Result<AccountData, String>),
    MessagesLoaded {
        chat_id: i64,
        result: Result<Vec<MessageData>, String>,
    },
    ProfilePhotoLoaded {
        chat_id: i64,
        result: Result<Option<Vec<u8>>, String>,
    },
    MessageSent {
        chat_id: i64,
        text: String,
        result: Result<(), String>,
    },
}

pub struct GuiApp {
    runtime: Runtime,
    sender: UnboundedSender<GuiEvent>,
    receiver: UnboundedReceiver<GuiEvent>,
    config: Option<Config>,
    telegram: Option<TelegramClient>,
    logged_in: bool,
    user_id: i64,
    chats: Vec<ChatInfo>,
    selected_chat: Option<i64>,
    messages: Vec<MessageData>,
    profile_photos: HashMap<i64, egui::TextureHandle>,
    requested_profile_photos: HashSet<i64>,
    draft: String,
    chat_filter: String,
    api_id: String,
    api_hash: String,
    phone: String,
    login_code: String,
    password: String,
    auth_step: AuthStep,
    busy: bool,
    status: Option<(String, bool)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum AuthStep {
    Phone,
    Code,
    Password,
}

impl GuiApp {
    pub fn new(runtime: Runtime, config: Option<Config>) -> Self {
        let (sender, receiver) = unbounded_channel();
        let mut app = Self {
            runtime,
            sender,
            receiver,
            config,
            telegram: None,
            logged_in: false,
            user_id: 0,
            chats: Vec::new(),
            selected_chat: None,
            messages: Vec::new(),
            profile_photos: HashMap::new(),
            requested_profile_photos: HashSet::new(),
            draft: String::new(),
            chat_filter: String::new(),
            api_id: String::new(),
            api_hash: String::new(),
            phone: String::new(),
            login_code: String::new(),
            password: String::new(),
            auth_step: AuthStep::Phone,
            busy: false,
            status: None,
        };

        if let Some(config) = app.config.clone() {
            app.phone = config.phone_number.clone().unwrap_or_default();
            app.start_connection(config);
        }

        app
    }

    fn start_connection(&mut self, config: Config) {
        self.busy = true;
        self.status = Some(("Conectando ao Telegram...".into(), false));
        let sender = self.sender.clone();
        self.runtime.spawn(async move {
            let result = async {
                let telegram = TelegramClient::connect(&config)
                    .await
                    .map_err(|error| error.to_string())?;
                let account = if telegram
                    .is_authorized()
                    .await
                    .map_err(|error| error.to_string())?
                {
                    Some(
                        load_account(&telegram)
                            .await
                            .map_err(|error| error.to_string())?,
                    )
                } else {
                    None
                };
                Ok((telegram, account))
            }
            .await;
            let _ = sender.send(GuiEvent::Connected(result));
        });
    }

    fn request_login_code(&mut self) {
        let Some(telegram) = self.telegram.clone() else {
            return;
        };
        let phone = self.phone.trim().to_owned();
        if phone.is_empty() {
            self.status = Some(("Informe seu número com código do país.".into(), true));
            return;
        }

        self.busy = true;
        self.status = Some(("Solicitando código de acesso...".into(), false));
        let sender = self.sender.clone();
        self.runtime.spawn(async move {
            let result = telegram
                .request_login_code(&phone)
                .await
                .map_err(|error| error.to_string());
            let _ = sender.send(GuiEvent::LoginCodeSent(result));
        });
    }

    fn submit_login_code(&mut self) {
        let Some(telegram) = self.telegram.clone() else {
            return;
        };
        let code = self.login_code.trim().to_owned();
        if code.is_empty() {
            self.status = Some(("Informe o código recebido no Telegram.".into(), true));
            return;
        }

        self.busy = true;
        self.status = Some(("Validando código...".into(), false));
        let sender = self.sender.clone();
        self.runtime.spawn(async move {
            let result = match telegram.sign_in_with_code(&code).await {
                Ok(true) => {
                    let _ = sender.send(GuiEvent::PasswordRequired);
                    return;
                }
                Ok(false) => load_account(&telegram)
                    .await
                    .map_err(|error| error.to_string()),
                Err(error) => Err(error.to_string()),
            };
            let _ = sender.send(GuiEvent::SignedIn(result));
        });
    }

    fn submit_password(&mut self) {
        let Some(telegram) = self.telegram.clone() else {
            return;
        };
        if self.password.is_empty() {
            self.status = Some((
                "Informe sua senha de verificação em duas etapas.".into(),
                true,
            ));
            return;
        }

        let password = self.password.clone();
        self.busy = true;
        self.status = Some(("Validando senha...".into(), false));
        let sender = self.sender.clone();
        self.runtime.spawn(async move {
            let result = match telegram.sign_in_with_password(&password).await {
                Ok(()) => load_account(&telegram)
                    .await
                    .map_err(|error| error.to_string()),
                Err(error) => Err(error.to_string()),
            };
            let _ = sender.send(GuiEvent::SignedIn(result));
        });
    }

    fn load_messages(&mut self, chat_id: i64) {
        let Some(telegram) = self.telegram.clone() else {
            return;
        };
        let user_id = self.user_id;
        let sender = self.sender.clone();
        self.runtime.spawn(async move {
            let result = telegram
                .get_messages(chat_id, 100)
                .await
                .map(|messages| message_data_from_raw(&messages, user_id))
                .map_err(|error| error.to_string());
            let _ = sender.send(GuiEvent::MessagesLoaded { chat_id, result });
        });
    }

    fn request_profile_photo(&mut self, chat_id: i64) {
        if self.profile_photos.contains_key(&chat_id)
            || !self.requested_profile_photos.insert(chat_id)
        {
            return;
        }

        let Some(telegram) = self.telegram.clone() else {
            return;
        };
        let sender = self.sender.clone();
        self.runtime.spawn(async move {
            let result = telegram
                .get_chat_photo(chat_id)
                .await
                .map_err(|error| error.to_string());
            let _ = sender.send(GuiEvent::ProfilePhotoLoaded { chat_id, result });
        });
    }

    fn refresh_account(&mut self) {
        let Some(telegram) = self.telegram.clone() else {
            return;
        };
        let sender = self.sender.clone();
        self.runtime.spawn(async move {
            let result = load_account(&telegram)
                .await
                .map_err(|error| error.to_string());
            let _ = sender.send(GuiEvent::AccountLoaded(result));
        });
    }

    fn send_message(&mut self) {
        let Some(telegram) = self.telegram.clone() else {
            return;
        };
        let Some(chat_id) = self.selected_chat else {
            return;
        };
        let text = self.draft.trim().to_owned();
        if text.is_empty() {
            return;
        }

        let sender = self.sender.clone();
        self.runtime.spawn(async move {
            let result = telegram
                .send_message(chat_id, &text)
                .await
                .map_err(|error| error.to_string());
            let _ = sender.send(GuiEvent::MessageSent {
                chat_id,
                text,
                result,
            });
        });
    }

    fn handle_events(&mut self, context: &egui::Context) {
        while let Ok(event) = self.receiver.try_recv() {
            match event {
                GuiEvent::Connected(result) => {
                    self.busy = false;
                    match result {
                        Ok((telegram, account)) => {
                            self.telegram = Some(telegram);
                            if let Some(account) = account {
                                self.show_account(account);
                                self.status = None;
                            } else {
                                self.auth_step = AuthStep::Phone;
                                self.status = Some((
                                    "Entre com seu número para receber um código de acesso.".into(),
                                    false,
                                ));
                            }
                        }
                        Err(error) => self.status = Some((error, true)),
                    }
                }
                GuiEvent::LoginCodeSent(result) => {
                    self.busy = false;
                    match result {
                        Ok(()) => {
                            let save_error = if let Some(config) = self.config.as_mut() {
                                config.phone_number = Some(self.phone.trim().to_owned());
                                config.save().err().map(|error| error.to_string())
                            } else {
                                None
                            };
                            self.auth_step = AuthStep::Code;
                            self.status = Some(match save_error {
                                Some(error) => (
                                    format!(
                                        "Código enviado, mas não foi possível salvar o número: {error}"
                                    ),
                                    true,
                                ),
                                None => (
                                    "Código enviado. Confira suas mensagens do Telegram.".into(),
                                    false,
                                ),
                            });
                        }
                        Err(error) => self.status = Some((error, true)),
                    }
                }
                GuiEvent::PasswordRequired => {
                    self.busy = false;
                    self.auth_step = AuthStep::Password;
                    self.status = Some((
                        "Sua conta exige a senha de verificação em duas etapas.".into(),
                        false,
                    ));
                }
                GuiEvent::SignedIn(result) => {
                    self.busy = false;
                    match result {
                        Ok(account) => {
                            self.show_account(account);
                            self.status = None;
                        }
                        Err(error) => self.status = Some((error, true)),
                    }
                }
                GuiEvent::AccountLoaded(result) => match result {
                    Ok(account) => {
                        self.show_account(account);
                    }
                    Err(error) => self.status = Some((error, true)),
                },
                GuiEvent::MessagesLoaded { chat_id, result } => {
                    if self.selected_chat == Some(chat_id) {
                        match result {
                            Ok(messages) => self.messages = messages,
                            Err(error) => self.status = Some((error, true)),
                        }
                    }
                }
                GuiEvent::ProfilePhotoLoaded { chat_id, result } => match result {
                    Ok(Some(bytes)) => match decode_profile_photo(&bytes) {
                        Ok(image) => {
                            let texture = context.load_texture(
                                format!("chat-profile-{chat_id}"),
                                image,
                                egui::TextureOptions::LINEAR,
                            );
                            self.profile_photos.insert(chat_id, texture);
                        }
                        Err(error) => {
                            self.status = Some((
                                format!(
                                    "Não foi possível decodificar a foto do chat {chat_id}: {error}"
                                ),
                                true,
                            ));
                        }
                    },
                    Ok(None) => {}
                    Err(error) => {
                        self.status = Some((
                            format!("Não foi possível carregar a foto do chat {chat_id}: {error}"),
                            true,
                        ));
                    }
                },
                GuiEvent::MessageSent {
                    chat_id,
                    text,
                    result,
                } => match result {
                    Ok(()) => {
                        if self.selected_chat == Some(chat_id) {
                            if self.draft.trim() == text {
                                self.draft.clear();
                            }
                            self.load_messages(chat_id);
                        }
                    }
                    Err(error) => self.status = Some((error, true)),
                },
            }
        }
    }

    fn show_account(&mut self, account: AccountData) {
        self.logged_in = true;
        self.user_id = account.user_id;
        self.chats = account.chats;
        if self
            .selected_chat
            .is_none_or(|selected| !self.chats.iter().any(|chat| chat.id == selected))
        {
            self.selected_chat = self.chats.first().map(|chat| chat.id);
        }
        if let Some(chat_id) = self.selected_chat {
            self.load_messages(chat_id);
        }
    }

    fn setup_screen(&mut self, context: &egui::Context) {
        egui::CentralPanel::default().show(context, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.12);
                ui.heading(RichText::new("Telegram Rust").size(30.0));
                ui.label("Configure sua conexão para começar.");
                ui.add_space(24.0);
                ui.set_max_width(360.0);

                ui.label("API ID");
                ui.add(
                    egui::TextEdit::singleline(&mut self.api_id)
                        .hint_text("Obtido em my.telegram.org"),
                );
                ui.add_space(10.0);
                ui.label("API Hash");
                ui.add(egui::TextEdit::singleline(&mut self.api_hash).password(true));
                ui.add_space(8.0);
                ui.hyperlink_to("Criar credenciais da API", "https://my.telegram.org");
                ui.add_space(18.0);

                if ui
                    .add_enabled(
                        !self.busy,
                        egui::Button::new("Salvar e continuar").min_size([180.0, 38.0].into()),
                    )
                    .clicked()
                {
                    self.save_credentials();
                }

                if let Some((message, is_error)) = &self.status {
                    ui.add_space(12.0);
                    ui.colored_label(status_color(*is_error), message);
                }
            });
        });
    }

    fn save_credentials(&mut self) {
        let api_id = match self.api_id.trim().parse::<i32>() {
            Ok(api_id) if api_id > 0 => api_id,
            _ => {
                self.status = Some(("API ID inválido.".into(), true));
                return;
            }
        };
        let api_hash = self.api_hash.trim().to_owned();
        if api_hash.is_empty() {
            self.status = Some(("Informe seu API Hash.".into(), true));
            return;
        }

        let result = Config::with_credentials(api_id, api_hash).and_then(|config| {
            config.save()?;
            Ok(config)
        });
        match result {
            Ok(config) => {
                self.config = Some(config.clone());
                self.start_connection(config);
            }
            Err(error) => self.status = Some((error.to_string(), true)),
        }
    }

    fn authentication_screen(&mut self, context: &egui::Context) {
        egui::CentralPanel::default().show(context, |ui| {
            ui.vertical_centered(|ui| {
                ui.add_space(ui.available_height() * 0.14);
                ui.heading(RichText::new("Telegram Rust").size(30.0));
                ui.label("Entre na sua conta do Telegram.");
                ui.add_space(24.0);
                ui.set_max_width(360.0);

                if self.telegram.is_none() {
                    if self.busy {
                        ui.spinner();
                        ui.label("Conectando ao Telegram...");
                    } else if ui.button("Tentar novamente").clicked() {
                        if let Some(config) = self.config.clone() {
                            self.start_connection(config);
                        }
                    }
                } else {
                    match self.auth_step {
                        AuthStep::Phone => {
                            ui.label("Número de telefone (formato internacional)");
                            ui.add(
                                egui::TextEdit::singleline(&mut self.phone)
                                    .hint_text("+55 11 99999-9999"),
                            );
                            ui.add_space(12.0);
                            if ui
                                .add_enabled(
                                    !self.busy,
                                    egui::Button::new("Enviar código")
                                        .min_size([180.0, 38.0].into()),
                                )
                                .clicked()
                            {
                                self.request_login_code();
                            }
                        }
                        AuthStep::Code => {
                            ui.label("Código recebido no Telegram");
                            ui.add(egui::TextEdit::singleline(&mut self.login_code));
                            ui.add_space(12.0);
                            if ui
                                .add_enabled(
                                    !self.busy,
                                    egui::Button::new("Continuar").min_size([180.0, 38.0].into()),
                                )
                                .clicked()
                            {
                                self.submit_login_code();
                            }
                            if ui.link("Voltar para o número").clicked() {
                                self.auth_step = AuthStep::Phone;
                                self.status = None;
                            }
                        }
                        AuthStep::Password => {
                            ui.label("Senha de verificação em duas etapas");
                            ui.add(egui::TextEdit::singleline(&mut self.password).password(true));
                            ui.add_space(12.0);
                            if ui
                                .add_enabled(
                                    !self.busy,
                                    egui::Button::new("Entrar").min_size([180.0, 38.0].into()),
                                )
                                .clicked()
                            {
                                self.submit_password();
                            }
                        }
                    }
                }

                if self.busy {
                    ui.add_space(12.0);
                    ui.spinner();
                }
                if let Some((message, is_error)) = &self.status {
                    ui.add_space(12.0);
                    ui.colored_label(status_color(*is_error), message);
                }
            });
        });
    }

    fn chat_screen(&mut self, context: &egui::Context) {
        egui::SidePanel::left("chat_list")
            .resizable(true)
            .default_width(330.0)
            .width_range(250.0..=420.0)
            .frame(
                egui::Frame::new()
                    .fill(sidebar_color())
                    .inner_margin(egui::Margin::same(14)),
            )
            .show(context, |ui| {
                ui.horizontal(|ui| {
                    avatar(ui, "Telegram Rust", 0, 38.0, None);
                    ui.heading(RichText::new("Telegram Rust").size(19.0));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui
                            .small_button("↻")
                            .on_hover_text("Atualizar conversas")
                            .clicked()
                        {
                            self.refresh_account();
                        }
                    });
                });
                ui.add_space(12.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.chat_filter)
                        .hint_text("⌕   Buscar conversas")
                        .margin(egui::Margin::symmetric(12, 9)),
                );
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("TODAS AS CONVERSAS").size(11.0).weak());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new(self.chats.len().to_string())
                                .size(11.0)
                                .weak(),
                        );
                    });
                });
                ui.add_space(6.0);

                egui::ScrollArea::vertical().show(ui, |ui| {
                    let filtered_chats: Vec<_> = self
                        .chats
                        .iter()
                        .filter(|chat| {
                            self.chat_filter.is_empty()
                                || chat
                                    .name
                                    .to_lowercase()
                                    .contains(&self.chat_filter.to_lowercase())
                                || chat.username.as_ref().is_some_and(|username| {
                                    username
                                        .to_lowercase()
                                        .contains(&self.chat_filter.to_lowercase())
                                })
                        })
                        .map(|chat| {
                            (
                                chat.id,
                                chat.name.clone(),
                                chat.username.clone(),
                                chat.unread,
                                chat.is_group,
                            )
                        })
                        .collect();

                    for (chat_id, name, username, unread, is_group) in filtered_chats {
                        let subtitle = username.unwrap_or_else(|| {
                            if is_group {
                                "Grupo".to_owned()
                            } else {
                                "Conversa privada".to_owned()
                            }
                        });
                        let selected = self.selected_chat == Some(chat_id);
                        let photo = self.profile_photos.get(&chat_id);
                        let row = chat_row(ui, chat_id, &name, &subtitle, unread, selected, photo);
                        if row.clicked() {
                            self.selected_chat = Some(chat_id);
                            self.messages.clear();
                            self.load_messages(chat_id);
                        }
                        if ui.is_rect_visible(row.rect) {
                            self.request_profile_photo(chat_id);
                        }
                        ui.add_space(3.0);
                    }
                });
            });

        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(chat_background())
                    .inner_margin(egui::Margin::same(0)),
            )
            .show(context, |ui| {
                ui.vertical(|ui| {
                    egui::Frame::new()
                        .fill(sidebar_color())
                        .inner_margin(egui::Margin::symmetric(20, 10))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if let Some(chat) = self
                                    .selected_chat
                                    .and_then(|id| self.chats.iter().find(|chat| chat.id == id))
                                {
                                    avatar(
                                        ui,
                                        &chat.name,
                                        chat.id,
                                        44.0,
                                        self.profile_photos.get(&chat.id),
                                    );
                                    ui.vertical(|ui| {
                                        ui.label(RichText::new(&chat.name).strong().size(16.0));
                                        let subtitle =
                                            chat.username.as_deref().unwrap_or(if chat.is_group {
                                                "Grupo"
                                            } else {
                                                "Telegram"
                                            });
                                        ui.label(RichText::new(subtitle).size(12.0).weak());
                                    });
                                } else {
                                    ui.heading("Suas conversas");
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if let Some((message, is_error)) = &self.status {
                                        ui.colored_label(status_color(*is_error), message);
                                    }
                                });
                            });
                        });

                    egui::Frame::new()
                        .fill(chat_background())
                        .inner_margin(egui::Margin::symmetric(20, 12))
                        .show(ui, |ui| {
                            egui::ScrollArea::vertical()
                                .stick_to_bottom(true)
                                .auto_shrink([false, false])
                                .show(ui, |ui| {
                                    for message in &self.messages {
                                        let fill = if message.is_outgoing {
                                            Color32::from_rgb(50, 91, 128)
                                        } else {
                                            message_color()
                                        };

                                        if message.is_outgoing {
                                            ui.with_layout(
                                                Layout::right_to_left(Align::Min),
                                                |ui| message_bubble(ui, message, fill),
                                            );
                                        } else {
                                            message_bubble(ui, message, fill);
                                        }
                                        ui.add_space(6.0);
                                    }
                                });
                        });

                    egui::Frame::new()
                        .fill(sidebar_color())
                        .inner_margin(egui::Margin::symmetric(18, 12))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                let input_width = (ui.available_width() - 112.0).max(0.0);
                                let response = egui::Frame::new()
                                    .fill(composer_color())
                                    .corner_radius(CornerRadius::same(20))
                                    .inner_margin(egui::Margin::symmetric(12, 5))
                                    .show(ui, |ui| {
                                        ui.set_width(input_width);
                                        ui.add(
                                            egui::TextEdit::multiline(&mut self.draft)
                                                .hint_text("Escreva uma mensagem...")
                                                .desired_rows(1)
                                                .frame(false),
                                        )
                                    })
                                    .inner;
                                let send_on_shortcut = response.has_focus()
                                    && ui.input(|input| {
                                        input.modifiers.ctrl && input.key_pressed(egui::Key::Enter)
                                    });

                                if ui
                                    .add_enabled(
                                        self.selected_chat.is_some()
                                            && !self.draft.trim().is_empty(),
                                        egui::Button::new("Enviar")
                                            .fill(accent_color())
                                            .corner_radius(CornerRadius::same(18))
                                            .min_size([76.0, 38.0].into()),
                                    )
                                    .clicked()
                                    || (self.selected_chat.is_some() && send_on_shortcut)
                                {
                                    self.send_message();
                                }
                            });
                        });
                });
            });
    }
}

impl eframe::App for GuiApp {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        apply_theme(context);
        self.handle_events(context);

        if self.config.is_none() {
            self.setup_screen(context);
        } else if !self.logged_in {
            self.authentication_screen(context);
        } else {
            self.chat_screen(context);
        }

        context.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

async fn load_account(telegram: &TelegramClient) -> anyhow::Result<AccountData> {
    let user_id = telegram.get_me().await?;
    let chats = telegram.get_dialogs().await?;
    Ok(AccountData { user_id, chats })
}

fn message_bubble(ui: &mut egui::Ui, message: &MessageData, fill: Color32) {
    egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(13, 9))
        .show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(620.0));
            if !message.is_outgoing {
                ui.label(
                    RichText::new(&message.sender_name)
                        .strong()
                        .color(Color32::from_rgb(139, 190, 225)),
                );
            }
            if let Some(media_type) = &message.media_type {
                ui.label(RichText::new(format!("[{media_type}]")).weak());
            }
            if !message.text.is_empty() {
                ui.label(&message.text);
            }
            if !message.reactions.is_empty() {
                let reactions = message
                    .reactions
                    .iter()
                    .map(|(emoji, count)| format!("{emoji} {count}"))
                    .collect::<Vec<_>>()
                    .join("  ");
                ui.label(RichText::new(reactions).weak());
            }
        });
}

fn chat_row(
    ui: &mut egui::Ui,
    chat_id: i64,
    name: &str,
    subtitle: &str,
    unread: u32,
    selected: bool,
    photo: Option<&egui::TextureHandle>,
) -> egui::Response {
    let fill = if selected {
        Color32::from_rgb(39, 67, 91)
    } else {
        Color32::TRANSPARENT
    };
    let row = egui::Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(egui::Margin::symmetric(9, 8))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                avatar(ui, name, chat_id, 48.0, photo);
                ui.vertical(|ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.add(
                            egui::Label::new(RichText::new(name).strong().size(14.0)).truncate(),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if unread > 0 {
                                egui::Frame::new()
                                    .fill(accent_color())
                                    .corner_radius(CornerRadius::same(10))
                                    .inner_margin(egui::Margin::symmetric(6, 2))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(unread.to_string())
                                                .size(10.0)
                                                .strong()
                                                .color(Color32::WHITE),
                                        );
                                    });
                            }
                        });
                    });
                    ui.add(egui::Label::new(RichText::new(subtitle).size(12.0).weak()).truncate());
                });
            });
        });
    ui.interact(
        row.response.rect,
        ui.id().with(("chat_row", chat_id)),
        Sense::click(),
    )
}

fn avatar(
    ui: &mut egui::Ui,
    name: &str,
    seed: i64,
    size: f32,
    photo: Option<&egui::TextureHandle>,
) {
    if let Some(photo) = photo {
        ui.add(
            egui::Image::new((photo.id(), Vec2::splat(size)))
                .fit_to_exact_size(Vec2::splat(size))
                .corner_radius(CornerRadius::same((size / 2.0) as u8)),
        );
        return;
    }

    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let color = avatar_color(seed);
    ui.painter().circle_filled(rect.center(), size / 2.0, color);

    let initials = name
        .split_whitespace()
        .filter_map(|part| part.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        initials,
        egui::FontId::proportional(size * 0.34),
        Color32::WHITE,
    );
}

fn decode_profile_photo(bytes: &[u8]) -> anyhow::Result<egui::ColorImage> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(1024);
    limits.max_image_height = Some(1024);
    limits.max_alloc = Some(4 * 1024 * 1024);
    reader.limits(limits);
    let rgba = reader.decode()?.thumbnail(128, 128).to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Ok(egui::ColorImage::from_rgba_unmultiplied(
        size,
        rgba.as_raw(),
    ))
}

fn avatar_color(seed: i64) -> Color32 {
    const COLORS: [Color32; 6] = [
        Color32::from_rgb(72, 132, 170),
        Color32::from_rgb(101, 111, 178),
        Color32::from_rgb(76, 142, 128),
        Color32::from_rgb(177, 115, 86),
        Color32::from_rgb(128, 104, 158),
        Color32::from_rgb(91, 133, 157),
    ];
    COLORS[seed.unsigned_abs() as usize % COLORS.len()]
}

fn apply_theme(context: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = chat_background();
    visuals.window_fill = sidebar_color();
    visuals.extreme_bg_color = composer_color();
    visuals.faint_bg_color = Color32::from_rgb(38, 49, 61);
    visuals.override_text_color = Some(Color32::from_rgb(226, 232, 238));
    visuals.hyperlink_color = Color32::from_rgb(111, 176, 224);
    visuals.selection.bg_fill = Color32::from_rgb(47, 105, 145);
    visuals.selection.stroke = Stroke::new(1.0_f32, Color32::from_rgb(103, 180, 226));

    visuals.widgets.noninteractive.bg_fill = sidebar_color();
    visuals.widgets.noninteractive.fg_stroke =
        Stroke::new(1.0_f32, Color32::from_rgb(226, 232, 238));
    visuals.widgets.inactive.bg_fill = composer_color();
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(48, 65, 81);
    visuals.widgets.active.bg_fill = Color32::from_rgb(54, 91, 120);
    for widget in [
        &mut visuals.widgets.inactive,
        &mut visuals.widgets.hovered,
        &mut visuals.widgets.active,
    ] {
        widget.corner_radius = CornerRadius::same(9);
        widget.bg_stroke = Stroke::NONE;
        widget.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(226, 232, 238));
    }

    context.set_visuals(visuals);
}

fn sidebar_color() -> Color32 {
    Color32::from_rgb(24, 34, 45)
}

fn chat_background() -> Color32 {
    Color32::from_rgb(16, 25, 35)
}

fn composer_color() -> Color32 {
    Color32::from_rgb(35, 47, 60)
}

fn message_color() -> Color32 {
    Color32::from_rgb(36, 48, 61)
}

fn accent_color() -> Color32 {
    Color32::from_rgb(76, 147, 191)
}

fn status_color(is_error: bool) -> Color32 {
    if is_error {
        Color32::LIGHT_RED
    } else {
        Color32::LIGHT_BLUE
    }
}
