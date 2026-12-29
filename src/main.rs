mod crypto;
mod storage;
mod sync;
mod theme_ui;

use chrono::Local;
use iced::mouse;
use iced::widget::{
    button, column, container, mouse_area, row, scrollable, stack, text,
    text_editor, text_input, Space,
};
use iced::keyboard::{self, key};
use iced::{clipboard, window, Alignment, Color, Element, Event, Length, Subscription, Task, Theme};

fn horizontal_space() -> Space {
    Space::new().width(Length::Fill)
}
use storage::{parse_notes, serialize_notes, Note};
use sync::R2Config;
use theme_ui::*;

fn password_input_id() -> iced::widget::Id {
    iced::widget::Id::new("password_input")
}

fn title_input_id() -> iced::widget::Id {
    iced::widget::Id::new("title_input")
}

fn list_search_input_id() -> iced::widget::Id {
    iced::widget::Id::new("list_search_input")
}

fn notes_list_scroll_id() -> iced::widget::Id {
    iced::widget::Id::new("notes_list_scroll")
}

fn note_body_editor_id() -> iced::widget::Id {
    iced::widget::Id::new("note_body_editor")
}

pub fn main() -> iced::Result {
    iced::application(CosmicNotes::new, CosmicNotes::update, CosmicNotes::view)
        .settings(iced::Settings {
            default_text_size: 20.0.into(),
            ..Default::default()
        })
        .default_font(iced::Font::MONOSPACE)
        .title(|_: &CosmicNotes| String::from("Classic Notes"))
        .theme(|_: &CosmicNotes| Theme::Dark)
        .style(|_, _| iced::theme::Style {
            background_color: iced::Color::TRANSPARENT,
            text_color: TEXT_PRIMARY,
        })
        .subscription(CosmicNotes::subscription)
        .window(window::Settings {
            decorations: true,
            transparent: true,
            icon: window::icon::from_rgba(
                include_bytes!("../assets/icon.rgba").to_vec(),
                64,
                64,
            )
            .ok(),
            platform_specific: window::settings::PlatformSpecific {
                #[cfg(target_os = "linux")]
                application_id: "classic-notes".to_string(),
                ..Default::default()
            },
            ..Default::default()
        })
        .run()
}

enum Screen {
    Unlock,
    List,
    NoteView,
    Trash,
}

struct CosmicNotes {
    screen: Screen,
    config: Option<R2Config>,
    config_text: String,
    password: String,
    status: String,
    notes: Vec<Note>,
    selected_id: u64,
    search_query: String,
    title_input: String,
    editor_content: text_editor::Content,
    dirty: bool,
    last_edit_ts: Option<i64>,
    busy: bool,
    fab_search_mode: bool,
    search_visible: bool,
    search_focused: bool,
    show_pinned: bool,
    is_maximized: bool,
    search_press_pos: Option<(f32, f32)>,
    pending_drag_id: Option<u64>,
    pending_was_selected: bool,
    dragging_id: Option<u64>,
    drop_target_id: Option<u64>,
    cursor_x: f32,
    cursor_y: f32,
    window_w: f32,
    window_h: f32,
    list_scroll_y: f32,
    list_scroll_dirty: bool,
    title_focused: bool,
    undo_stack: Vec<(u64, String, String)>,
    note_context_menu: Option<(f32, f32)>,
    context_selection: Option<String>,
    context_selection_range: Option<((usize, usize), (usize, usize))>,
    last_editor_selection: Option<(String, (usize, usize), (usize, usize))>,
    sync_panel_open: bool,
    cfg_endpoint: String,
    cfg_bucket: String,
    cfg_access_key: String,
    cfg_secret_key: String,
    cfg_device: String,
    cfg_auto_login: bool,
}

#[derive(Debug, Clone)]
enum Message {
    PasswordChanged(String),
    UnlockPressed(bool),
    CloudLoaded(Result<Option<Vec<u8>>, String>),
    SearchChanged(String),
    SelectNote(u64),
    OpenNote(u64),
    BackToList,
    TopFabPrimary,
    NewNoteFromEditor,
    ToggleFabMode,
    StartDragNote(u64),
    DragHoldReady(u64),
    CursorMoved(f32, f32),
    WindowResized(f32, f32),
    ListScrolled(scrollable::Viewport),
    HoverDragNote(u64),
    EndDragNote,
    TogglePin(u64),
    RestoreNote(u64),
    FocusTitle,
    FocusBody,
    TitleChanged(String),
    EditorAction(text_editor::Action),
    DragWindow,
    ResizeWindow(window::Direction),
    MinimizeWindow,
    ToggleMaximizeWindow,
    CloseApp,
    ExitReady,
    LogoutPressed,
    LogoutReady,
    ToggleListSearch,
    ToggleShowPinned,
    SearchPress,
    FocusSearch,
    ClearSearch,
    SearchScroll(mouse::ScrollDelta),
    ListUp,
    ListDown,
    ListEnter,
    TrioBtn1,
    TrioBtn2,
    TrioBtn3,
    TrioBtn3RightClick,
    MiddleClickTitle,
    MiddleClickBody,
    SelectLineTitle,
    SelectLineBody,
    PrimaryClipboardLoaded(Option<String>),
    PendingClipboard(Option<String>),
    ClipboardLoaded(Option<String>),
    SaveAndSync,
    SyncFinished(Result<(), String>),
    WindowUnfocused,
    Tick,
    TabPressed,
    UndoPressed,
    CutText,
    CopyText,
    PasteText,
    OpenNoteContextMenu,
    CloseNoteContextMenu,
    ContextCut,
    ContextCopy,
    ContextPaste,
    ContextSelectAll,
    ToggleSyncPanel,
    CfgEndpointChanged(String),
    CfgBucketChanged(String),
    CfgAccessKeyChanged(String),
    CfgSecretKeyChanged(String),
    CfgDeviceChanged(String),
    ToggleCfgAutoLogin,
    SaveSyncConfig,
}

impl CosmicNotes {
    fn new() -> (Self, Task<Message>) {
        let (config, status) = match sync::load_or_init_config() {
            Ok(cfg) => (Some(cfg), "Ingresa tu contraseña maestra".into()),
            Err(msg) => (None, msg),
        };
        let config_text = std::fs::read_to_string(sync::config_path()).unwrap_or_default();
        let saved_pass = config
            .as_ref()
            .and_then(|c| c.master_password.clone())
            .filter(|p| !p.is_empty());

        let mut app = Self {
            screen: Screen::Unlock,
            config: config.clone(),
            config_text,
            password: saved_pass.clone().unwrap_or_default(),
            status,
            notes: Vec::new(),
            selected_id: 1,
            search_query: String::new(),
            title_input: String::new(),
            editor_content: text_editor::Content::new(),
            dirty: false,
            last_edit_ts: None,
            busy: false,
            fab_search_mode: false,
            search_visible: false,
            search_focused: false,
            show_pinned: true,
            is_maximized: false,
            search_press_pos: None,
            pending_drag_id: None,
            pending_was_selected: false,
            dragging_id: None,
            drop_target_id: None,
            cursor_x: 100.0,
            cursor_y: 80.0,
            window_w: 820.0,
            window_h: 600.0,
            list_scroll_y: 0.0,
            list_scroll_dirty: false,
            title_focused: false,
            undo_stack: Vec::new(),
            note_context_menu: None,
            context_selection: None,
            context_selection_range: None,
            last_editor_selection: None,
            sync_panel_open: false,
            cfg_endpoint: config.as_ref().map(|c| c.account_endpoint.clone()).unwrap_or_default(),
            cfg_bucket: config.as_ref().map(|c| c.bucket_name.clone()).unwrap_or_default(),
            cfg_access_key: config.as_ref().map(|c| c.access_key_id.clone()).unwrap_or_default(),
            cfg_secret_key: config.as_ref().map(|c| c.secret_access_key.clone()).unwrap_or_default(),
            cfg_device: config.as_ref().map(|c| c.device_name.clone()).unwrap_or_else(|| "Desktop".into()),
            cfg_auto_login: saved_pass.is_some(),
        };

        let hide_deco = window::latest().and_then(window::toggle_decorations);
        let init_task = if saved_pass.is_some() {
            Task::batch([hide_deco, app.update(Message::UnlockPressed(false))])
        } else {
            Task::batch([hide_deco, iced::widget::operation::focus(password_input_id())])
        };
        (app, init_task)
    }

    fn subscription(&self) -> Subscription<Message> {
        if matches!(self.screen, Screen::List | Screen::NoteView | Screen::Trash) {
            let tick = iced::time::every(std::time::Duration::from_secs(2)).map(|_| Message::Tick);
            let keys = iced::event::listen_with(|event, _status, _id| match event {
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(key::Named::Tab),
                    ..
                }) => Some(Message::TabPressed),
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(key::Named::ArrowDown),
                    ..
                }) => Some(Message::ListDown),
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(key::Named::ArrowUp),
                    ..
                }) => Some(Message::ListUp),
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Named(key::Named::Enter),
                    ..
                }) => Some(Message::ListEnter),
                Event::Keyboard(keyboard::Event::KeyPressed {
                    key: keyboard::Key::Character(ref c),
                    modifiers,
                    ..
                }) if modifiers.control() => match c.to_ascii_lowercase().as_str() {
                    "z" => Some(Message::UndoPressed),
                    "x" => Some(Message::CutText),
                    "c" => Some(Message::CopyText),
                    "v" => Some(Message::PasteText),
                    "a" => Some(Message::ContextSelectAll),
                    _ => None,
                },
                Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => Some(Message::OpenNoteContextMenu),
                Event::Mouse(mouse::Event::CursorMoved { position }) => Some(Message::CursorMoved(position.x, position.y)),
                Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => Some(Message::EndDragNote),
                Event::Window(window::Event::Resized(size)) => Some(Message::WindowResized(size.width, size.height)),
                Event::Window(window::Event::Unfocused) => Some(Message::WindowUnfocused),
                _ => None,
            });
            Subscription::batch([tick, keys])
        } else {
            Subscription::none()
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::PasswordChanged(p) => {
                self.password = p;
                Task::none()
            }
            Message::UnlockPressed(force) => {
                let is_configured = self.config.as_ref().is_some_and(|c| {
                    !c.account_endpoint.trim().is_empty()
                        && !c.bucket_name.trim().is_empty()
                        && !c.access_key_id.trim().is_empty()
                        && !c.secret_access_key.trim().is_empty()
                        && !c.account_endpoint.contains("TU_ID_DE")
                        && !c.access_key_id.contains("TU_ACCESS_KEY")
                });
                if !is_configured {
                    self.sync_panel_open = true;
                    self.status = "Configura primero tus credenciales de sincronización".into();
                    return Task::none();
                }
                let cfg = self.config.clone().unwrap();
                if self.password.is_empty() {
                    self.status = "La contraseña no puede estar vacía".into();
                    return Task::none();
                }
                self.busy = true;
                self.status = "Conectando con R2...".into();
                Task::perform(
                    async move {
                        sync::acquire_lock(&cfg, force).await?;
                        sync::download_encrypted(&cfg).await
                    },
                    Message::CloudLoaded,
                )
            }
            Message::CloudLoaded(res) => {
                self.busy = false;
                match res {
                    Ok(Some(bytes)) => match crypto::decrypt_text(&bytes, &self.password) {
                        Ok(raw) => {
                            self.notes = parse_notes(&raw);
                            self.sort_notes();
                            if let Some(first) = self.notes.iter().find(|n| !n.deleted) {
                                self.selected_id = first.id;
                                self.title_input = first.raw_title();
                                self.editor_content = text_editor::Content::with_text(&first.body());
                            }
                            self.screen = Screen::List;
                            self.note_context_menu = None;
                            self.status = "Sincronizado".into();
                        }
                        Err(e) => self.status = e,
                    },
                    Ok(None) => {
                        self.notes = parse_notes("");
                        self.sort_notes();
                        self.selected_id = self.notes[0].id;
                        self.title_input = self.notes[0].raw_title();
                        self.editor_content = text_editor::Content::with_text(&self.notes[0].body());
                        self.screen = Screen::List;
                        self.note_context_menu = None;
                        self.dirty = true;
                        self.last_edit_ts = Some(Local::now().timestamp());
                        self.status = "Archivo nuevo creado".into();
                    }
                    Err(e) => self.status = e,
                }
                Task::none()
            }
            Message::SearchChanged(q) => {
                self.search_focused = true;
                self.search_query = q;
                Task::none()
            }
            Message::SelectNote(id) => {
                self.search_focused = false;
                self.selected_id = id;
                if let Some(note) = self.notes.iter().find(|n| n.id == id) {
                    self.title_input = note.raw_title();
                    self.editor_content = text_editor::Content::with_text(&note.body());
                }
                Task::none()
            }
            Message::OpenNote(id) => {
                self.search_focused = false;
                self.selected_id = id;
                if let Some(note) = self.notes.iter().find(|n| n.id == id) {
                    self.title_input = note.raw_title();
                    self.editor_content = text_editor::Content::with_text(&note.body());
                }
                self.screen = Screen::NoteView;
                self.note_context_menu = None;
                if !self.busy {
                    self.update(Message::SaveAndSync)
                } else {
                    Task::none()
                }
            }
            Message::BackToList => {
                self.search_focused = false;
                self.save_current_buffer();
                self.screen = Screen::List;
                self.note_context_menu = None;
                if !self.busy {
                    self.update(Message::SaveAndSync)
                } else {
                    Task::none()
                }
            }
            Message::TopFabPrimary => {
                if self.dirty {
                    self.update(Message::SaveAndSync)
                } else {
                    self.update(Message::BackToList)
                }
            }
            Message::NewNoteFromEditor => {
                self.save_current_buffer();
                let sync_task = if !self.busy {
                    self.update(Message::SaveAndSync)
                } else {
                    Task::none()
                };
                let next_id = self.notes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
                let now = Local::now().timestamp();
                for n in &mut self.notes {
                    n.order += 1;
                }
                self.notes.push(Note {
                    id: next_id,
                    pinned: false,
                    deleted: false,
                    order: 0,
                    updated: now,
                    content: "\n".into(),
                });
                self.sort_notes();
                self.selected_id = next_id;
                self.title_input = String::new();
                self.title_focused = true;
                self.editor_content = text_editor::Content::with_text("");
                self.screen = Screen::NoteView;
                self.note_context_menu = None;
                self.dirty = true;
                self.last_edit_ts = Some(now);
                Task::batch([sync_task, iced::widget::operation::focus(title_input_id())])
            }
            Message::ToggleFabMode => {
                if !self.dirty {
                    self.fab_search_mode = !self.fab_search_mode;
                }
                Task::none()
            }
            Message::StartDragNote(id) => {
                self.search_focused = false;
                self.pending_was_selected = self.selected_id == id;
                self.pending_drag_id = Some(id);
                let sel_task = self.update(Message::SelectNote(id));
                let hold_task = Task::perform(
                    async move {
                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                        id
                    },
                    Message::DragHoldReady,
                );
                Task::batch([sel_task, hold_task])
            }
            Message::DragHoldReady(id) => {
                if self.pending_drag_id == Some(id) {
                    self.dragging_id = Some(id);
                    self.drop_target_id = Some(id);
                }
                Task::none()
            }
            Message::CursorMoved(x, y) => {
                self.cursor_x = x;
                self.cursor_y = y;
                if let Some((sx, sy)) = self.search_press_pos {
                    if (x - sx).hypot(y - sy) > 4.0 && self.search_query.is_empty() {
                        self.search_press_pos = None;
                        return window::latest().and_then(window::drag);
                    }
                }
                Task::none()
            }
            Message::WindowResized(w, h) => {
                self.window_w = w;
                self.window_h = h;
                Task::none()
            }
            Message::ListScrolled(vp) => {
                self.list_scroll_y = vp.absolute_offset().y;
                self.list_scroll_dirty = true;
                Task::none()
            }
            Message::HoverDragNote(target_id) => {
                if let Some(drag_id) = self.dragging_id {
                    if let (Some(from), Some(to)) = (
                        self.notes.iter().position(|n| n.id == drag_id),
                        self.notes.iter().position(|n| n.id == target_id),
                    ) {
                        if self.notes[from].pinned == self.notes[to].pinned {
                            self.drop_target_id = Some(target_id);
                        }
                    }
                }
                Task::none()
            }
            Message::EndDragNote => {
                if self.search_press_pos.take().is_some() {
                    self.search_focused = true;
                    return iced::widget::operation::focus(list_search_input_id());
                }
                let was_dragging = self.dragging_id.is_some();
                let clicked_id = self.pending_drag_id.take();
                let was_selected = std::mem::take(&mut self.pending_was_selected);
                if let (Some(drag_id), Some(target_id)) = (self.dragging_id.take(), self.drop_target_id.take()) {
                    if drag_id != target_id {
                        if let (Some(from), Some(to)) = (
                            self.notes.iter().position(|n| n.id == drag_id),
                            self.notes.iter().position(|n| n.id == target_id),
                        ) {
                            let target_updated = self.notes[to].updated;
                            let item = self.notes.remove(from);
                            self.notes.insert(to, item);
                            if let Some(moved) = self.notes.get_mut(to) {
                                moved.updated = if from > to {
                                    target_updated + 1
                                } else {
                                    target_updated - 1
                                };
                            }
                            for (i, n) in self.notes.iter_mut().enumerate() {
                                n.order = i;
                            }
                            self.sort_notes();
                            self.dirty = true;
                            self.last_edit_ts = Some(Local::now().timestamp());
                        }
                    }
                } else if !was_dragging {
                    if matches!(self.screen, Screen::NoteView)
                        && self.note_context_menu.is_none()
                        && self.editor_content.selection().is_none()
                    {
                        self.last_editor_selection = None;
                    }
                    if let Some(id) = clicked_id {
                        if matches!(self.screen, Screen::List) && was_selected {
                            return self.update(Message::OpenNote(id));
                        }
                    }
                }
                Task::none()
            }
            Message::TogglePin(id) => {
                if let Some(note) = self.notes.iter_mut().find(|n| n.id == id) {
                    note.pinned = !note.pinned;
                    note.updated = Local::now().timestamp();
                }
                self.sort_notes();
                self.dirty = true;
                self.last_edit_ts = Some(Local::now().timestamp());
                Task::none()
            }
            Message::RestoreNote(id) => {
                if let Some(note) = self.notes.iter_mut().find(|n| n.id == id) {
                    note.deleted = false;
                    note.updated = Local::now().timestamp();
                }
                self.sort_notes();
                if !self.notes.iter().any(|n| n.deleted) {
                    self.screen = Screen::List;
                    self.note_context_menu = None;
                    if let Some(first) = self.notes.iter().find(|n| !n.deleted) {
                        self.selected_id = first.id;
                        self.title_input = first.raw_title();
                        self.editor_content = text_editor::Content::with_text(&first.body());
                    }
                } else if let Some(next_trash) = self.notes.iter().find(|n| n.deleted) {
                    self.selected_id = next_trash.id;
                    self.title_input = next_trash.raw_title();
                    self.editor_content = text_editor::Content::with_text(&next_trash.body());
                }
                self.dirty = true;
                self.last_edit_ts = Some(Local::now().timestamp());
                Task::none()
            }
            Message::FocusTitle => {
                self.title_focused = true;
                Task::none()
            }
            Message::FocusBody => {
                self.title_focused = false;
                Task::none()
            }
            Message::TitleChanged(new_title) => {
                self.push_undo();
                self.title_focused = true;
                self.title_input = new_title.replace(['\n', '\r'], " ");
                let now = Local::now().timestamp();
                let body = self.editor_content.text();
                if let Some(note) = self.notes.iter_mut().find(|n| n.id == self.selected_id) {
                    note.set_parts(&self.title_input, &body);
                    note.updated = now;
                }
                self.sort_notes();
                self.dirty = true;
                self.last_edit_ts = Some(now);
                Task::none()
            }
            Message::EditorAction(action) => {
                self.title_focused = false;
                if self.note_context_menu.is_some() && !action.is_edit() {
                    return Task::none();
                }
                if matches!(action, text_editor::Action::Edit(text_editor::Edit::Paste(_))) {
                    return Task::none();
                }
                let is_edit = action.is_edit();
                let should_clear_selection = is_edit || matches!(action, text_editor::Action::Move(_));
                if is_edit {
                    self.push_undo();
                }
                self.editor_content.perform(action);
                if self.note_context_menu.is_none() {
                    if let Some(sel_text) = self.editor_content.selection() {
                        if !sel_text.is_empty() {
                            let cur = self.editor_content.cursor();
                            let pos = (cur.position.line, cur.position.column);
                            let anchor = cur.selection.map(|p| (p.line, p.column)).unwrap_or(pos);
                            self.last_editor_selection = Some((sel_text, anchor, pos));
                        }
                    } else if should_clear_selection {
                        self.last_editor_selection = None;
                    }
                }
                if is_edit {
                    let now = Local::now().timestamp();
                    let body = self.editor_content.text();
                    if let Some(note) = self.notes.iter_mut().find(|n| n.id == self.selected_id) {
                        note.set_parts(&self.title_input, &body);
                        note.updated = now;
                    }
                    self.sort_notes();
                    self.dirty = true;
                    self.last_edit_ts = Some(now);
                }
                Task::none()
            }
            Message::DragWindow => window::latest().and_then(window::drag),
            Message::ResizeWindow(dir) => window::latest().and_then(move |id| window::drag_resize(id, dir)),
            Message::MinimizeWindow => window::latest().and_then(|id| window::minimize(id, true)),
            Message::ToggleMaximizeWindow => {
                self.is_maximized = !self.is_maximized;
                let max = self.is_maximized;
                window::latest().and_then(move |id| window::maximize(id, max))
            }
            Message::CloseApp => {
                if let Some(cfg) = self.config.clone() {
                    let raw = serialize_notes(&self.notes);
                    let pass = self.password.clone();
                    let was_dirty = self.dirty;
                    return Task::perform(
                        async move {
                            if was_dirty {
                                if let Ok(enc) = crypto::encrypt_text(&raw, &pass) {
                                    let _ = sync::upload_encrypted(&cfg, &enc).await;
                                }
                            }
                            sync::release_lock(&cfg).await;
                        },
                        |_| Message::ExitReady,
                    );
                }
                iced::exit()
            }
            Message::ExitReady => iced::exit(),
            Message::LogoutPressed => {
                self.save_current_buffer();
                self.search_visible = false;
                self.search_focused = false;
                self.search_query.clear();
                self.note_context_menu = None;
                if let Some(cfg) = self.config.clone() {
                    let raw = serialize_notes(&self.notes);
                    let pass = self.password.clone();
                    let was_dirty = self.dirty;
                    self.busy = true;
                    self.status = "Cerrando sesión...".into();
                    return Task::perform(
                        async move {
                            if was_dirty {
                                if let Ok(enc) = crypto::encrypt_text(&raw, &pass) {
                                    let _ = sync::upload_encrypted(&cfg, &enc).await;
                                }
                            }
                            sync::release_lock(&cfg).await;
                        },
                        |_| Message::LogoutReady,
                    );
                }
                self.update(Message::LogoutReady)
            }
            Message::LogoutReady => {
                self.busy = false;
                self.dirty = false;
                self.notes.clear();
                self.title_input.clear();
                self.editor_content = text_editor::Content::new();
                self.password.clear();
                self.screen = Screen::Unlock;
                self.status.clear();
                iced::widget::operation::focus(password_input_id())
            }
            Message::ToggleSyncPanel => {
                self.sync_panel_open = !self.sync_panel_open;
                Task::none()
            }
            Message::CfgEndpointChanged(v) => { self.cfg_endpoint = v; Task::none() }
            Message::CfgBucketChanged(v) => { self.cfg_bucket = v; Task::none() }
            Message::CfgAccessKeyChanged(v) => { self.cfg_access_key = v; Task::none() }
            Message::CfgSecretKeyChanged(v) => { self.cfg_secret_key = v; Task::none() }
            Message::CfgDeviceChanged(v) => { self.cfg_device = v; Task::none() }
            Message::ToggleCfgAutoLogin => {
                self.cfg_auto_login = !self.cfg_auto_login;
                Task::none()
            }
            Message::SaveSyncConfig => {
                let cfg = R2Config {
                    account_endpoint: self.cfg_endpoint.trim().to_string(),
                    bucket_name: self.cfg_bucket.trim().to_string(),
                    access_key_id: self.cfg_access_key.trim().to_string(),
                    secret_access_key: self.cfg_secret_key.trim().to_string(),
                    device_name: if self.cfg_device.trim().is_empty() {
                        "Desktop".into()
                    } else {
                        self.cfg_device.trim().to_string()
                    },
                    master_password: if self.cfg_auto_login && !self.password.is_empty() {
                        Some(self.password.clone())
                    } else {
                        None
                    },
                };
                match sync::save_config(&cfg) {
                    Ok(_) => {
                        self.config = Some(cfg);
                        self.sync_panel_open = false;
                        self.status = "Configuración guardada".into();
                    }
                    Err(e) => self.status = e,
                }
                Task::none()
            }
            Message::ToggleListSearch => {
                self.search_visible = !self.search_visible;
                self.search_focused = self.search_visible;
                if self.search_visible {
                    iced::widget::operation::focus(list_search_input_id())
                } else {
                    self.search_query.clear();
                    Task::none()
                }
            }
            Message::ToggleShowPinned => {
                self.show_pinned = !self.show_pinned;
                if !self.show_pinned {
                    let selected_is_pinned = self
                        .notes
                        .iter()
                        .find(|n| n.id == self.selected_id)
                        .is_some_and(|n| n.pinned);
                    if selected_is_pinned {
                        if let Some(first) = self.notes.iter().find(|n| !n.deleted && !n.pinned) {
                            self.selected_id = first.id;
                            self.title_input = first.raw_title();
                            self.editor_content = text_editor::Content::with_text(&first.body());
                        }
                    }
                }
                Task::none()
            }
            Message::SearchPress => {
                self.search_focused = true;
                if self.search_query.is_empty() {
                    self.search_press_pos = Some((self.cursor_x, self.cursor_y));
                    Task::none()
                } else {
                    iced::widget::operation::focus(list_search_input_id())
                }
            }
            Message::FocusSearch => {
                self.search_focused = true;
                iced::widget::operation::focus(list_search_input_id())
            }
            Message::ClearSearch => {
                if !self.search_query.is_empty() {
                    self.search_query.clear();
                    self.search_focused = true;
                    iced::widget::operation::focus(list_search_input_id())
                } else {
                    Task::none()
                }
            }
            Message::ListDown => {
                if self.search_visible && self.search_focused {
                    return self.update(Message::ClearSearch);
                }
                if matches!(self.screen, Screen::List | Screen::Trash) {
                    let in_trash = matches!(self.screen, Screen::Trash);
                    let q = self.search_query.to_lowercase();
                    let mut visible: Vec<u64> = Vec::new();
                    for note in &self.notes {
                        if note.deleted != in_trash {
                            continue;
                        }
                        if !in_trash && !self.show_pinned && note.pinned {
                            continue;
                        }
                        if !q.is_empty() && !note.content.to_lowercase().contains(&q) {
                            continue;
                        }
                        visible.push(note.id);
                    }
                    let next_idx = if let Some(pos) = visible.iter().position(|&id| id == self.selected_id) {
                        (pos + 1 < visible.len()).then_some(pos + 1)
                    } else {
                        (!visible.is_empty()).then_some(0)
                    };
                    if let Some(idx) = next_idx {
                        let sel_task = self.update(Message::SelectNote(visible[idx]));
                        let (item_h, row_stride, viewport_h) = self.list_row_metrics();
                        let item_bottom = (idx as f32) * row_stride + item_h;
                        if item_bottom > self.list_scroll_y + viewport_h {
                            let target_y = (item_bottom - viewport_h).max(0.0);
                            self.list_scroll_y = target_y;
                            let scroll_task = iced::widget::operation::scroll_to(
                                notes_list_scroll_id(),
                                scrollable::AbsoluteOffset { x: 0.0, y: target_y },
                            );
                            return Task::batch([sel_task, scroll_task]);
                        }
                        return sel_task;
                    }
                }
                Task::none()
            }
            Message::ListUp => {
                if !(self.search_visible && self.search_focused)
                    && matches!(self.screen, Screen::List | Screen::Trash)
                {
                    let in_trash = matches!(self.screen, Screen::Trash);
                    let q = self.search_query.to_lowercase();
                    let mut visible: Vec<u64> = Vec::new();
                    for note in &self.notes {
                        if note.deleted != in_trash {
                            continue;
                        }
                        if !in_trash && !self.show_pinned && note.pinned {
                            continue;
                        }
                        if !q.is_empty() && !note.content.to_lowercase().contains(&q) {
                            continue;
                        }
                        visible.push(note.id);
                    }
                    if let Some(pos) = visible.iter().position(|&id| id == self.selected_id) {
                        if pos > 0 {
                            let idx = pos - 1;
                            let sel_task = self.update(Message::SelectNote(visible[idx]));
                            let (_, row_stride, _) = self.list_row_metrics();
                            let item_top = (idx as f32) * row_stride;
                            if item_top < self.list_scroll_y {
                                self.list_scroll_y = item_top;
                                let scroll_task = iced::widget::operation::scroll_to(
                                    notes_list_scroll_id(),
                                    scrollable::AbsoluteOffset { x: 0.0, y: item_top },
                                );
                                return Task::batch([sel_task, scroll_task]);
                            }
                            return sel_task;
                        }
                    }
                }
                Task::none()
            }
            Message::ListEnter => {
                if !(self.search_visible && self.search_focused) && matches!(self.screen, Screen::List) {
                    return self.update(Message::OpenNote(self.selected_id));
                }
                Task::none()
            }
            Message::SearchScroll(delta) => {
                let down_or_swipe = match delta {
                    mouse::ScrollDelta::Lines { x, y } => y < 0.0 || x.abs() > 0.2,
                    mouse::ScrollDelta::Pixels { x, y } => y < 0.0 || x.abs() > 2.0,
                };
                if down_or_swipe && !self.search_query.is_empty() {
                    self.search_query.clear();
                    iced::widget::operation::focus(list_search_input_id())
                } else {
                    Task::none()
                }
            }
            Message::TrioBtn1 => {
                let next_id = self.notes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
                let now = Local::now().timestamp();
                for n in &mut self.notes {
                    n.order += 1;
                }
                self.notes.push(Note {
                    id: next_id,
                    pinned: false,
                    deleted: false,
                    order: 0,
                    updated: now,
                    content: "\n".into(),
                });
                self.sort_notes();
                self.selected_id = next_id;
                self.title_input = String::new();
                self.title_focused = true;
                self.editor_content = text_editor::Content::with_text("");
                self.screen = Screen::NoteView;
                self.note_context_menu = None;
                self.dirty = true;
                self.last_edit_ts = Some(now);
                let sync_task = if !self.busy {
                    self.update(Message::SaveAndSync)
                } else {
                    Task::none()
                };
                Task::batch([sync_task, iced::widget::operation::focus(title_input_id())])
            }
            Message::TrioBtn2 => {
                if matches!(self.screen, Screen::List | Screen::NoteView) {
                    self.screen = Screen::List;
                    self.note_context_menu = None;
                    let active_ids: Vec<u64> = self.notes.iter().filter(|n| !n.deleted).map(|n| n.id).collect();
                    if active_ids.len() > 1 {
                        if let Some(pos) = active_ids.iter().position(|&id| id == self.selected_id) {
                            if let Some(n) = self.notes.iter_mut().find(|n| n.id == self.selected_id) {
                                n.deleted = true;
                            }
                            let remaining: Vec<&Note> = self.notes.iter().filter(|n| !n.deleted).collect();
                            let next = remaining[pos.min(remaining.len() - 1)];
                            self.selected_id = next.id;
                            self.title_input = next.raw_title();
                            self.editor_content = text_editor::Content::with_text(&next.body());
                            self.dirty = true;
                            self.last_edit_ts = Some(Local::now().timestamp());
                        }
                    }
                }
                Task::none()
            }
            Message::TrioBtn3 => {
                let has_trash = self.notes.iter().any(|n| n.deleted);
                if matches!(self.screen, Screen::List | Screen::NoteView) && has_trash {
                    self.save_current_buffer();
                    self.screen = Screen::Trash;
                    self.note_context_menu = None;
                    if let Some(first_t) = self.notes.iter().find(|n| n.deleted) {
                        self.selected_id = first_t.id;
                        self.title_input = first_t.raw_title();
                        self.editor_content = text_editor::Content::with_text(&first_t.body());
                    }
                } else if matches!(self.screen, Screen::Trash) {
                    self.screen = Screen::List;
                    self.note_context_menu = None;
                    if let Some(first_a) = self.notes.iter().find(|n| !n.deleted) {
                        self.selected_id = first_a.id;
                        self.title_input = first_a.raw_title();
                        self.editor_content = text_editor::Content::with_text(&first_a.body());
                    }
                }
                Task::none()
            }
            Message::MiddleClickTitle => {
                self.title_focused = true;
                self.update(Message::PasteText)
            }
            Message::MiddleClickBody => {
                self.title_focused = false;
                self.update(Message::PasteText)
            }
            Message::SelectLineTitle => {
                self.title_focused = true;
                iced::widget::operation::select_all(title_input_id())
            }
            Message::SelectLineBody => {
                self.title_focused = false;
                let position = self.editor_content.cursor().position;
                let (line_idx, col) = (position.line, position.column);
                let line_text = self.editor_content.line(line_idx).map(|l| l.text.to_string()).unwrap_or_default();
                let total_chars = line_text.chars().count();
                let editor_px_w = (self.window_w - 254.0).max(200.0);
                let wrap_cols = ((editor_px_w / 10.6).floor() as usize).max(20);
                let visual_row = col / wrap_cols;
                let start_col = visual_row * wrap_cols;
                let end_col = ((visual_row + 1) * wrap_cols).min(total_chars);
                self.editor_content.perform(text_editor::Action::Move(text_editor::Motion::Home));
                for _ in 0..start_col {
                    self.editor_content.perform(text_editor::Action::Move(text_editor::Motion::Right));
                }
                for _ in start_col..end_col {
                    self.editor_content.perform(text_editor::Action::Select(text_editor::Motion::Right));
                }
                Task::none()
            }
            Message::PrimaryClipboardLoaded(_) => Task::none(),
            Message::PendingClipboard(Some(clip)) if !clip.is_empty() => {
                let message = if self.title_focused {
                    Message::ClipboardLoaded(Some(format!("\x01{clip}")))
                } else {
                    Message::ClipboardLoaded(Some(clip))
                };
                self.update(message)
            }
            Message::PendingClipboard(_) => Task::none(),
            Message::ClipboardLoaded(Some(clip)) if !clip.is_empty() => {
                let (force_title, actual_clip) = if let Some(stripped) = clip.strip_prefix('\x01') {
                    (true, stripped.to_string())
                } else {
                    (self.title_focused, clip)
                };
                self.push_undo();
                if force_title {
                    let clean = actual_clip.replace(['\n', '\r'], " ");
                    self.title_input.push_str(&clean);
                } else {
                    for ch in actual_clip.chars() {
                        self.editor_content.perform(text_editor::Action::Edit(text_editor::Edit::Insert(ch)));
                    }
                }
                self.save_current_buffer();
                self.last_edit_ts = Some(Local::now().timestamp());
                Task::none()
            }
            Message::ClipboardLoaded(_) => Task::none(),
            Message::TrioBtn3RightClick => {
                if matches!(self.screen, Screen::Trash) {
                    self.notes.retain(|n| !n.deleted);
                    self.screen = Screen::List;
                    self.note_context_menu = None;
                    if let Some(first_a) = self.notes.iter().find(|n| !n.deleted) {
                        self.selected_id = first_a.id;
                        self.title_input = first_a.raw_title();
                        self.editor_content = text_editor::Content::with_text(&first_a.body());
                    }
                    self.dirty = true;
                    self.last_edit_ts = Some(Local::now().timestamp());
                }
                Task::none()
            }
            Message::SaveAndSync => {
                self.save_current_buffer();
                let Some(cfg) = self.config.clone() else { return Task::none(); };
                let raw = serialize_notes(&self.notes);
                let pass = self.password.clone();
                self.busy = true;
                self.dirty = false;
                self.status = "Sincronizando...".into();
                Task::perform(
                    async move {
                        let encrypted = crypto::encrypt_text(&raw, &pass)?;
                        sync::acquire_lock(&cfg, true).await?;
                        sync::upload_encrypted(&cfg, &encrypted).await
                    },
                    Message::SyncFinished,
                )
            }
            Message::SyncFinished(res) => {
                self.busy = false;
                match res {
                    Ok(_) => {
                        self.sort_notes();
                        self.status = format!("Guardado {}", Local::now().format("%H:%M:%S"));
                    }
                    Err(e) => {
                        self.dirty = true;
                        self.status = e;
                    }
                }
                Task::none()
            }
            Message::WindowUnfocused => {
                if self.dirty && !self.busy {
                    self.update(Message::SaveAndSync)
                } else {
                    Task::none()
                }
            }
            Message::Tick => {
                if self.list_scroll_dirty && matches!(self.screen, Screen::List | Screen::Trash) {
                    self.list_scroll_dirty = false;
                    let (_, stride, _) = self.list_row_metrics();
                    let snapped_y = ((self.list_scroll_y / stride).round() * stride).max(0.0);
                    if (snapped_y - self.list_scroll_y).abs() > 1.0 {
                        self.list_scroll_y = snapped_y;
                        return iced::widget::operation::scroll_to(
                            notes_list_scroll_id(),
                            scrollable::AbsoluteOffset { x: 0.0, y: snapped_y },
                        );
                    }
                }
                let now = Local::now().timestamp();
                if self.dirty && !self.busy {
                    if let Some(last) = self.last_edit_ts {
                        if now - last >= 45 {
                            return self.update(Message::SaveAndSync);
                        }
                    }
                }
                if now % 60 < 2 {
                    if let Some(cfg) = self.config.clone() {
                        return Task::perform(async move { let _ = sync::acquire_lock(&cfg, true).await; }, |_| Message::SyncFinished(Ok(())));
                    }
                }
                Task::none()
            }
            Message::TabPressed => {
                self.title_focused = false;
                iced::widget::operation::focus_next()
            }
            Message::OpenNoteContextMenu => {
                if !matches!(self.screen, Screen::NoteView) || self.note_context_menu.is_some() {
                    return Task::none();
                }
                if !(self.cursor_x >= 10.0
                    && self.cursor_x <= self.window_w - 84.0
                    && self.cursor_y >= 58.0
                    && self.cursor_y <= self.window_h - 10.0)
                {
                    return Task::none();
                }
                if self.title_focused && !self.title_input.is_empty() {
                    self.context_selection = Some(self.title_input.clone());
                    self.context_selection_range = None;
                    self.last_editor_selection = None;
                } else {
                    let current_sel = self.editor_content.selection();
                    let remembered = self.last_editor_selection.clone();
                    if let Some(sel_text) = current_sel.clone().filter(|s| !s.is_empty()) {
                        let cur = self.editor_content.cursor();
                        let pos = (cur.position.line, cur.position.column);
                        let anchor = cur.selection.map(|p| (p.line, p.column)).unwrap_or(pos);
                        self.context_selection = Some(sel_text.clone());
                        self.context_selection_range = Some((pos, anchor));
                        self.last_editor_selection = Some((sel_text, anchor, pos));
                    } else if let Some((sel_text, anchor, pos)) = remembered {
                        self.context_selection = Some(sel_text.clone());
                        self.context_selection_range = Some((pos, anchor));
                        self.last_editor_selection = Some((sel_text.clone(), anchor, pos));

                        // Restore visual highlight in editor (right-click may have collapsed it).
                        self.editor_content.perform(text_editor::Action::Move(text_editor::Motion::DocumentStart));
                        for _ in 0..anchor.0 {
                            self.editor_content.perform(text_editor::Action::Move(text_editor::Motion::Down));
                        }
                        for _ in 0..anchor.1 {
                            self.editor_content.perform(text_editor::Action::Move(text_editor::Motion::Right));
                        }
                        if pos.0 < anchor.0 || (pos.0 == anchor.0 && pos.1 < anchor.1) {
                            // selection was made "backwards": anchor is end, pos is start
                            self.editor_content.perform(text_editor::Action::Move(text_editor::Motion::DocumentStart));
                            for _ in 0..pos.0 {
                                self.editor_content.perform(text_editor::Action::Move(text_editor::Motion::Down));
                            }
                            for _ in 0..pos.1 {
                                self.editor_content.perform(text_editor::Action::Move(text_editor::Motion::Right));
                            }
                            for _ in 0..(anchor.0.saturating_sub(pos.0)) {
                                self.editor_content.perform(text_editor::Action::Select(text_editor::Motion::Down));
                            }
                            if anchor.0 == pos.0 {
                                for _ in pos.1..anchor.1 {
                                    self.editor_content.perform(text_editor::Action::Select(text_editor::Motion::Right));
                                }
                            } else {
                                // move to line start of anchor line then right to anchor col
                                self.editor_content.perform(text_editor::Action::Select(text_editor::Motion::Home));
                                for _ in 0..anchor.1 {
                                    self.editor_content.perform(text_editor::Action::Select(text_editor::Motion::Right));
                                }
                            }
                        } else {
                            for _ in 0..(pos.0.saturating_sub(anchor.0)) {
                                self.editor_content.perform(text_editor::Action::Select(text_editor::Motion::Down));
                            }
                            if pos.0 == anchor.0 {
                                for _ in anchor.1..pos.1 {
                                    self.editor_content.perform(text_editor::Action::Select(text_editor::Motion::Right));
                                }
                            } else {
                                self.editor_content.perform(text_editor::Action::Select(text_editor::Motion::Home));
                                for _ in 0..pos.1 {
                                    self.editor_content.perform(text_editor::Action::Select(text_editor::Motion::Right));
                                }
                            }
                        }
                        // Best-effort: if the reconstructed selection text doesn't match (due to line lengths),
                        // fall back to selecting by character count from anchor to end of sel_text.
                        if self.editor_content.selection().as_deref() != Some(sel_text.as_str()) {
                            self.editor_content.perform(text_editor::Action::Move(text_editor::Motion::DocumentStart));
                            for _ in 0..anchor.0 {
                                self.editor_content.perform(text_editor::Action::Move(text_editor::Motion::Down));
                            }
                            for _ in 0..anchor.1 {
                                self.editor_content.perform(text_editor::Action::Move(text_editor::Motion::Right));
                            }
                            for _ in sel_text.chars() {
                                self.editor_content.perform(text_editor::Action::Select(text_editor::Motion::Right));
                            }
                        }
                    } else {
                        self.context_selection = current_sel;
                        let cur = self.editor_content.cursor();
                        let pos = (cur.position.line, cur.position.column);
                        let sel = cur.selection.map(|p| (p.line, p.column)).unwrap_or(pos);
                        self.context_selection_range = Some((pos, sel));
                    }
                }
                self.note_context_menu = Some((self.cursor_x, self.cursor_y));
                if self.title_focused {
                    return iced::widget::operation::focus(title_input_id());
                } else {
                    return iced::widget::operation::focus(note_body_editor_id());
                }
            }
            Message::CloseNoteContextMenu => {
                self.note_context_menu = None;
                self.context_selection = None;
                self.context_selection_range = None;
                self.last_editor_selection = None;
                Task::none()
            }
            Message::ContextCut => {
                self.note_context_menu = None;
                self.last_editor_selection = None;
                self.update(Message::CutText)
            }
            Message::ContextCopy => {
                self.note_context_menu = None;
                self.last_editor_selection = None;
                self.update(Message::CopyText)
            }
            Message::ContextPaste => {
                self.note_context_menu = None;
                self.context_selection = None;
                self.context_selection_range = None;
                self.last_editor_selection = None;
                self.update(Message::PasteText)
            }
            Message::ContextSelectAll => {
                if !matches!(self.screen, Screen::NoteView) {
                    return Task::none();
                }
                self.note_context_menu = None;
                self.context_selection = None;
                self.context_selection_range = None;
                self.last_editor_selection = None;
                if self.title_focused {
                    return iced::widget::operation::select_all(title_input_id());
                } else {
                    self.editor_content.perform(text_editor::Action::Move(text_editor::Motion::DocumentStart));
                    self.editor_content.perform(text_editor::Action::Select(text_editor::Motion::DocumentEnd));
                    if let Some(sel_text) = self.editor_content.selection() {
                        if !sel_text.is_empty() {
                            let cur = self.editor_content.cursor();
                            let pos = (cur.position.line, cur.position.column);
                            let anchor = cur.selection.map(|p| (p.line, p.column)).unwrap_or((0, 0));
                            self.last_editor_selection = Some((sel_text, anchor, pos));
                        }
                    }
                    return iced::widget::operation::focus(note_body_editor_id());
                }
            }
            Message::UndoPressed => {
                while let Some((note_id, prev_title, prev_body)) = self.undo_stack.pop() {
                    if note_id == self.selected_id {
                        self.title_input = prev_title;
                        self.editor_content = text_editor::Content::with_text(&prev_body);
                        self.save_current_buffer();
                        self.last_edit_ts = Some(Local::now().timestamp());
                        break;
                    }
                }
                Task::none()
            }
            Message::CutText => {
                if self.title_focused {
                    let sel = if !self.title_input.is_empty() {
                        Some(self.title_input.clone())
                    } else {
                        None
                    };
                    if let Some(sel) = sel {
                        self.push_undo();
                        let cut = std::mem::take(&mut self.title_input);
                        self.context_selection = None;
                        self.context_selection_range = None;
                        self.last_editor_selection = None;
                        write_wayland_clip(&cut);
                        self.save_current_buffer();
                        self.last_edit_ts = Some(Local::now().timestamp());
                        return clipboard::write(cut);
                    }
                    self.context_selection = None;
                    self.context_selection_range = None;
                    self.last_editor_selection = None;
                    return Task::none();
                } else {
                    let sel = self.context_selection.take().or_else(|| self.editor_content.selection());
                    self.context_selection_range = None;
                    self.last_editor_selection = None;
                    if let Some(sel) = sel {
                        if !sel.is_empty() {
                            self.push_undo();
                            write_wayland_clip(&sel);
                            if self.editor_content.selection().is_some() {
                                self.editor_content.perform(text_editor::Action::Edit(text_editor::Edit::Backspace));
                            } else {
                                let current = self.editor_content.text();
                                if let Some(pos) = current.find(&sel) {
                                    let mut new_text = String::with_capacity(current.len() - sel.len());
                                    new_text.push_str(&current[..pos]);
                                    new_text.push_str(&current[pos + sel.len()..]);
                                    self.editor_content = text_editor::Content::with_text(&new_text);
                                }
                            }
                            self.save_current_buffer();
                            self.last_edit_ts = Some(Local::now().timestamp());
                            return clipboard::write(sel);
                        }
                    }
                }
                Task::none()
            }
            Message::CopyText => {
                if let Some(sel) = self.context_selection.take() {
                    self.context_selection_range = None;
                    self.last_editor_selection = None;
                    if !sel.is_empty() {
                        write_wayland_clip(&sel);
                        self.status = "Copiado".into();
                        return clipboard::write(sel);
                    }
                }
                self.context_selection_range = None;
                self.last_editor_selection = None;
                let to_copy = if self.title_focused && !self.title_input.is_empty() {
                    self.title_input.clone()
                } else {
                    self.editor_content.selection().unwrap_or_else(|| self.editor_content.text())
                };
                write_wayland_clip(&to_copy);
                self.status = "Copiado".into();
                clipboard::write(to_copy)
            }
            Message::PasteText => {
                if let Some(clip) = read_wayland_clip(false) {
                    self.update(Message::PendingClipboard(Some(clip)))
                } else {
                    clipboard::read().map(Message::PendingClipboard)
                }
            }
        }
    }

    fn push_undo(&mut self) {
        let snap = (self.selected_id, self.title_input.clone(), self.editor_content.text());
        if self.undo_stack.last() != Some(&snap) {
            self.undo_stack.push(snap);
            if self.undo_stack.len() > 80 {
                self.undo_stack.remove(0);
            }
        }
    }

    fn save_current_buffer(&mut self) {
        let body = self.editor_content.text();
        let combined = format!("{}\n{}", self.title_input.replace(['\n', '\r'], " "), body);
        let mut changed = false;
        if let Some(note) = self.notes.iter_mut().find(|n| n.id == self.selected_id) {
            if note.content != combined {
                note.content = combined;
                note.updated = Local::now().timestamp();
                self.dirty = true;
                changed = true;
            }
        }
        if changed {
            self.sort_notes();
        }
    }

    fn sort_notes(&mut self) {
        self.notes.sort_by(|a, b| b.pinned.cmp(&a.pinned).then_with(|| b.updated.cmp(&a.updated)));
    }

    fn list_row_metrics(&self) -> (f32, f32, f32) {
        // Alto interior del contenedor de la lista: window_h - (padding_top 10 + top_bar 38 + spacing 10 + padding_bottom 10 + border/padding_panel 22)
        let inner_h = (self.window_h - 90.0).max(48.0);
        let spacing = 10.0;
        let count = ((inner_h + spacing) / (48.0 + spacing)).floor().max(1.0);
        let item_h = ((inner_h - (count - 1.0) * spacing) / count).max(36.0);
        let stride = item_h + spacing;
        (item_h, stride, inner_h)
    }

    fn view(&self) -> Element<'_, Message> {
        let inner = match self.screen {
            Screen::Unlock => self.view_unlock(),
            Screen::List | Screen::Trash => self.view_list(),
            Screen::NoteView => self.view_note(),
        };

        let content = container(inner)
            .width(Length::Fill)
            .height(Length::Fill)
            .clip(true)
            .style(root_container);

        #[derive(Clone)]
        struct CornerResize(window::Direction);

        let corner_handle = |direction: window::Direction,
                             cursor: mouse::Interaction|
         -> Element<'_, CornerResize> {
            mouse_area(Space::new().width(16).height(16))
                .interaction(cursor)
                .on_press(CornerResize(direction))
                .into()
        };

        let corners_overlay: Element<'_, Message> = Element::new(
            column![
                row![
                    corner_handle(
                        window::Direction::NorthWest,
                        mouse::Interaction::ResizingDiagonallyDown,
                    ),
                    Space::new().width(Length::Fill),
                    corner_handle(
                        window::Direction::NorthEast,
                        mouse::Interaction::ResizingDiagonallyUp,
                    ),
                ],
                Space::new().height(Length::Fill),
                row![
                    corner_handle(
                        window::Direction::SouthWest,
                        mouse::Interaction::ResizingDiagonallyUp,
                    ),
                    Space::new().width(Length::Fill),
                    corner_handle(
                        window::Direction::SouthEast,
                        mouse::Interaction::ResizingDiagonallyDown,
                    ),
                ],
            ]
            .width(Length::Fill)
            .height(Length::Fill),
        )
        .map(|CornerResize(dir)| Message::ResizeWindow(dir));

        stack![content, corners_overlay]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn top_bar_widget(&self) -> Element<'_, Message> {
        if self.search_visible {
            let is_empty = self.search_query.is_empty();
            let input = text_input("", &self.search_query)
                .id(list_search_input_id())
                .on_input(Message::SearchChanged)
                .style(title_input_style)
                .size(20)
                .padding([0, 6])
                .width(Length::Fill);

            let mut inner_row = row![input].spacing(6).align_y(Alignment::Center);
            if !is_empty {
                let clear_btn = button(
                    container(make_icon(Icon::Close, TEXT_PRIMARY, 12.0))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .center_x(Length::Fill)
                        .center_y(Length::Fill),
                )
                .padding(0)
                .width(Length::Fixed(24.0))
                .height(Length::Fixed(24.0))
                .style(round_floating_button)
                .on_press(Message::ClearSearch);
                inner_row = inner_row.push(clear_btn);
            }

            let box_container = container(inner_row)
                .padding([0, 10])
                .width(Length::Fill)
                .height(Length::Fixed(38.0))
                .align_y(Alignment::Center)
                .style(title_bubble);

            let area = mouse_area(box_container)
                .on_scroll(Message::SearchScroll)
                .on_right_press(Message::ClearSearch);

            row![Space::new().width(Length::Fixed(10.0)), area, self.window_controls()]
                .spacing(10)
                .align_y(Alignment::Center)
                .into()
        } else {
            let drag_area = mouse_area(
                container(horizontal_space())
                    .width(Length::Fill)
                    .height(Length::Fixed(38.0)),
            )
            .on_press(Message::DragWindow);

            row![drag_area, self.window_controls()]
                .spacing(10)
                .align_y(Alignment::Center)
                .into()
        }
    }

    fn window_controls(&self) -> Element<'_, Message> {
        let make_win_btn = |icon: Icon, color: Color, size: f32, msg: Message| {
            button(
                container(make_icon(icon, color, size))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .padding(0)
            .width(Length::Fixed(38.0))
            .height(Length::Fixed(38.0))
            .style(round_floating_button)
            .on_press(msg)
        };

        row![
            make_win_btn(Icon::Minimize, TEXT_SECONDARY, 20.0, Message::MinimizeWindow),
            make_win_btn(Icon::Maximize, TEXT_SECONDARY, 18.0, Message::ToggleMaximizeWindow),
            make_win_btn(Icon::Close, TEXT_PRIMARY, 20.0, Message::CloseApp),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into()
    }

    fn side_buttons_widget(&self, in_note_view: bool) -> Element<'_, Message> {
        let has_trash = self.notes.iter().any(|n| n.deleted);
        let trash_icon = if has_trash { Icon::TrashFull } else { Icon::TrashEmpty };

        let make_side_btn = |icon: Icon, msg: Message, rc_msg: Option<Message>| {
            let btn = button(
                container(make_icon(icon, TEXT_PRIMARY, 24.0))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .width(Length::Fixed(54.0))
            .height(Length::Fixed(54.0))
            .style(round_floating_button)
            .on_press(msg);

            let area = mouse_area(btn);
            if let Some(rc) = rc_msg {
                area.on_right_press(rc)
            } else {
                area
            }
        };

        let mut col = column![].spacing(10).align_x(Alignment::Center);

        if in_note_view {
            let nav_icon = if self.dirty { Icon::Check } else { Icon::Back };
            col = col.push(make_side_btn(nav_icon, Message::TopFabPrimary, None));
            col = col.push(Space::new().height(Length::Fill));
        } else {
            col = col.push(Space::new().height(Length::Fill));
            col = col.push(make_side_btn(Icon::Logout, Message::LogoutPressed, None));
            let pin_color = if self.show_pinned {
                TEXT_PRIMARY
            } else {
                Color { a: 0.4, ..TEXT_SECONDARY }
            };
            let pin_btn = button(
                container(make_icon(Icon::Pin, pin_color, 22.0))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .center_x(Length::Fill)
                    .center_y(Length::Fill),
            )
            .width(Length::Fixed(54.0))
            .height(Length::Fixed(54.0))
            .style(round_floating_button)
            .on_press(Message::ToggleShowPinned);
            col = col.push(pin_btn);
        }

        // Orden de arriba hacia abajo para que desde el borde inferior hacia arriba queden: +, -, lupa, papelera (y flecha arriba de papelera en nota)
        col = col
            .push(make_side_btn(trash_icon, Message::TrioBtn3, Some(Message::TrioBtn3RightClick)))
            .push(make_side_btn(Icon::Search, Message::ToggleListSearch, None))
            .push(make_side_btn(Icon::Minus, Message::TrioBtn2, None))
            .push(make_side_btn(Icon::Plus, Message::TrioBtn1, None));

        container(col)
            .padding(10)
            .height(Length::Fill)
            .style(buffer_panel)
            .into()
    }

    fn view_unlock(&self) -> Element<'_, Message> {
        let top_bar = row![
            mouse_area(
                container(horizontal_space())
                    .width(Length::Fill)
                    .height(Length::Fixed(38.0)),
            )
            .on_press(Message::DragWindow),
            self.window_controls(),
        ]
        .spacing(10)
        .align_y(Alignment::Center);

        let input = text_input("Contraseña maestra...", &self.password)
            .id(password_input_id())
            .secure(true)
            .on_input(Message::PasswordChanged)
            .on_submit(Message::UnlockPressed(false))
            .style(search_input_style)
            .size(20)
            .padding([10, 14])
            .width(Length::Fixed(370.0));

        let unlock_btn = button(
            container(text("Desbloquear").size(16).color(TEXT_PRIMARY))
                .width(Length::Fill)
                .center_x(Length::Fill),
        )
        .on_press(Message::UnlockPressed(false))
        .style(sidebar_note_button(false))
        .padding([10, 0])
        .width(Length::Fixed(180.0));

        let force_btn = button(
            container(text("Forzar sesión").size(16).color(TEXT_PRIMARY))
                .width(Length::Fill)
                .center_x(Length::Fill),
        )
        .on_press(Message::UnlockPressed(true))
        .style(sidebar_note_button(false))
        .padding([10, 0])
        .width(Length::Fixed(180.0));

        let sync_btn = button(
            container(text("Sincronizar").size(16).color(TEXT_PRIMARY))
                .width(Length::Fill)
                .center_x(Length::Fill),
        )
        .on_press(Message::ToggleSyncPanel)
        .style(sidebar_note_button(false))
        .padding([10, 0])
        .width(Length::Fixed(180.0));

        let mut center = column![
            text("Classic Notes").size(26).color(TEXT_PRIMARY),
            input,
            row![unlock_btn, force_btn].spacing(10),
            sync_btn,
        ]
        .spacing(14)
        .align_x(Alignment::Center);

        if self.sync_panel_open {
            let sync_bubble = container(
                column![
                    text_input("Endpoint (R2 / S3 / Google Drive S3)", &self.cfg_endpoint)
                        .on_input(Message::CfgEndpointChanged)
                        .style(search_input_style)
                        .size(15)
                        .padding(8)
                        .width(Length::Fill),
                    text_input("Bucket", &self.cfg_bucket)
                        .on_input(Message::CfgBucketChanged)
                        .style(search_input_style)
                        .size(15)
                        .padding(8)
                        .width(Length::Fill),
                    text_input("Access Key ID", &self.cfg_access_key)
                        .on_input(Message::CfgAccessKeyChanged)
                        .style(search_input_style)
                        .size(15)
                        .padding(8)
                        .width(Length::Fill),
                    text_input("Secret Access Key", &self.cfg_secret_key)
                        .secure(true)
                        .on_input(Message::CfgSecretKeyChanged)
                        .style(search_input_style)
                        .size(15)
                        .padding(8)
                        .width(Length::Fill),
                    text_input("Nombre del dispositivo", &self.cfg_device)
                        .on_input(Message::CfgDeviceChanged)
                        .style(search_input_style)
                        .size(15)
                        .padding(8)
                        .width(Length::Fill),
                    button(
                        container(text(if self.cfg_auto_login {
                            "Recordar contraseña: Sí"
                        } else {
                            "Recordar contraseña: No"
                        }).size(15).color(TEXT_PRIMARY))
                            .width(Length::Fill)
                            .center_x(Length::Fill),
                    )
                    .on_press(Message::ToggleCfgAutoLogin)
                    .style(sidebar_note_button(false))
                    .padding([8, 0])
                    .width(Length::Fill),
                    button(
                        container(text("Guardar").size(15).color(TEXT_PRIMARY))
                            .width(Length::Fill)
                            .center_x(Length::Fill),
                    )
                    .on_press(Message::SaveSyncConfig)
                    .style(sidebar_note_button(false))
                    .padding([8, 0])
                    .width(Length::Fill),
                ]
                .spacing(8),
            )
            .padding(14)
            .width(Length::Fixed(370.0))
            .style(title_bubble);
            center = center.push(sync_bubble);
        }

        if !self.status.is_empty() && self.status != "Ingresa tu contraseña maestra" {
            center = center.push(text(&self.status).size(13).color(TEXT_SECONDARY));
        }

        column![
            top_bar,
            container(center)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        ]
        .padding(10)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }

    fn view_list(&self) -> Element<'_, Message> {
        let query = self.search_query.to_lowercase();

        let top_bar = self.top_bar_widget();
        let (item_h, _, _) = self.list_row_metrics();

        let drag_from = self.dragging_id.and_then(|id| self.notes.iter().position(|n| n.id == id));
        let drop_to = self.drop_target_id.and_then(|id| self.notes.iter().position(|n| n.id == id));

        let mut list_col = column![].spacing(10);
        let in_trash = matches!(self.screen, Screen::Trash);
        for (idx, note) in self.notes.iter().enumerate() {
            if note.deleted != in_trash {
                continue;
            }
            if !in_trash && !self.show_pinned && note.pinned {
                continue;
            }
            if !query.is_empty() && !note.content.to_lowercase().contains(&query) {
                continue;
            }
            let show_line_above = matches!((drag_from, drop_to), (Some(f), Some(t)) if f != t && t == idx && t < f);
            let show_line_below = matches!((drag_from, drop_to), (Some(f), Some(t)) if f != t && t == idx && t > f);

            if show_line_above {
                list_col = list_col.push(drop_line());
            }

            let is_selected = note.id == self.selected_id;
            let is_lifted = self.dragging_id == Some(note.id);
            let txt_color = if is_lifted { Color { a: 0.25, ..TEXT_SECONDARY } } else { TEXT_PRIMARY };

            let title_text = text(note.title()).size(20).color(txt_color);
            let title_row = if note.pinned {
                row![make_icon(Icon::Pin, TEXT_SECONDARY, 13.0), title_text]
                    .spacing(8)
                    .align_y(Alignment::Center)
            } else {
                row![title_text].align_y(Alignment::Center)
            };

            let item_btn = container(container(title_row).height(Length::Fill).center_y(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fixed(item_h))
                .padding([6, 12])
                .style(sidebar_note_container(is_selected && !is_lifted, false));

            let rc_msg = if in_trash { Message::RestoreNote(note.id) } else { Message::TogglePin(note.id) };
            let drag_area = mouse_area(item_btn)
                .on_press(Message::StartDragNote(note.id))
                .on_enter(Message::HoverDragNote(note.id))
                .on_release(Message::EndDragNote)
                .on_right_press(rc_msg);

            list_col = list_col.push(drag_area);
            if show_line_below {
                list_col = list_col.push(drop_line());
            }
        }

        let notes_list_box = container(
            mouse_area(
                scrollable(list_col)
                    .id(notes_list_scroll_id())
                    .on_scroll(Message::ListScrolled)
                    .direction(scrollable::Direction::Vertical(
                        scrollable::Scrollbar::new().width(0.0).scroller_width(0.0),
                    ))
                    .height(Length::Fill),
            )
            .on_release(Message::EndDragNote),
        )
        .padding(10)
        .width(Length::Fill)
        .height(Length::Fill)
        .style(buffer_panel);

        let side_buttons_panel = self.side_buttons_widget(false);

        let middle_row = row![notes_list_box, side_buttons_panel]
            .spacing(10)
            .width(Length::Fill)
            .height(Length::Fill);

        let base_ui = column![top_bar, middle_row]
            .spacing(10)
            .padding(10)
            .width(Length::Fill)
            .height(Length::Fill);

        if self.dragging_id.is_some() {
            let top_offset = (self.cursor_y - 32.0).max(8.0);
            let pop_card = container(horizontal_space())
                .width(Length::Fill)
                .height(Length::Fixed(64.0))
                .style(elevated_note_container);

            let overlay = column![
                Space::new().height(Length::Fixed(top_offset)),
                row![
                    horizontal_space().width(Length::Fixed(10.0)),
                    pop_card,
                    horizontal_space().width(Length::Fixed(94.0)),
                ],
            ]
            .width(Length::Fill)
            .height(Length::Fill);

            return stack![base_ui, overlay].into();
        }

        base_ui.into()
    }

    fn view_note(&self) -> Element<'_, Message> {
        let status_color = if self.dirty { TEXT_SECONDARY } else { TEXT_SUCCESS };

        let top_bar = self.top_bar_widget();

        let zone_b = mouse_area(
            container(
                row![
                    text_input("", &self.title_input)
                        .id(title_input_id())
                        .on_input(Message::TitleChanged)
                        .on_submit(Message::TabPressed)
                        .style(title_input_style)
                        .size(24)
                        .padding(0)
                        .width(Length::Fill),
                    text(&self.status).size(13).color(status_color),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding([8, 14])
            .width(Length::Fill)
            .style(title_bubble),
        )
        .on_press(Message::FocusTitle)
        .on_right_press(Message::OpenNoteContextMenu)
        .on_middle_press(Message::MiddleClickTitle);

        let zone_c = mouse_area(
            text_editor(&self.editor_content)
                .id(note_body_editor_id())
                .on_action(Message::EditorAction)
                .style(editor_style)
                .font(iced::Font::MONOSPACE)
                .size(20)
                .height(Length::Fill)
                .padding(0),
        )
        .on_press(Message::FocusBody)
        .on_right_press(Message::OpenNoteContextMenu)
        .on_middle_press(Message::MiddleClickBody);

        let note_panel = container(
            column![zone_b, zone_c]
                .spacing(16)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .padding([14, 10])
        .width(Length::Fill)
        .height(Length::Fill)
        .style(buffer_panel);

        let side_buttons_panel = self.side_buttons_widget(true);

        let middle_row = row![note_panel, side_buttons_panel]
            .spacing(10)
            .width(Length::Fill)
            .height(Length::Fill);

        let base_ui = column![top_bar, middle_row]
            .spacing(10)
            .padding(10)
            .width(Length::Fill)
            .height(Length::Fill);

        if let Some((mx, my)) = self.note_context_menu {
            let menu_w = 190.0;
            let menu_h = 180.0;
            let x = mx.clamp(10.0, (self.window_w - menu_w - 10.0).max(10.0));
            let y = my.clamp(10.0, (self.window_h - menu_h - 10.0).max(10.0));

            let menu = container(
                column![
                    button(text("Cortar").size(16))
                        .width(Length::Fill)
                        .padding([8, 12])
                        .style(context_menu_item_button)
                        .on_press(Message::ContextCut),
                    button(text("Copiar").size(16))
                        .width(Length::Fill)
                        .padding([8, 12])
                        .style(context_menu_item_button)
                        .on_press(Message::ContextCopy),
                    button(text("Pegar").size(16))
                        .width(Length::Fill)
                        .padding([8, 12])
                        .style(context_menu_item_button)
                        .on_press(Message::ContextPaste),
                    button(text("Seleccionar todo").size(16))
                        .width(Length::Fill)
                        .padding([8, 12])
                        .style(context_menu_item_button)
                        .on_press(Message::ContextSelectAll),
                ]
                .spacing(4),
            )
            .padding(6)
            .width(Length::Fixed(menu_w))
            .style(|_: &Theme| container::Style {
                background: Some(iced::Background::Color(BG_GENERAL)),
                border: iced::Border {
                    radius: 12.0.into(),
                    width: 1.0,
                    color: BORDER_SUBTLE,
                },
                ..Default::default()
            });

            let backdrop = mouse_area(
                container(Space::new().width(Length::Fill).height(Length::Fill))
                    .width(Length::Fill)
                    .height(Length::Fill),
            )
            .on_press(Message::CloseNoteContextMenu);

            let menu_layer = column![
                Space::new().height(Length::Fixed(y)),
                row![
                    Space::new().width(Length::Fixed(x)),
                    menu,
                    Space::new().width(Length::Fill),
                ],
                Space::new().height(Length::Fill),
            ]
            .width(Length::Fill)
            .height(Length::Fill);

            return stack![base_ui, backdrop, menu_layer]
                .width(Length::Fill)
                .height(Length::Fill)
                .into();
        }

        base_ui.into()
    }
}

fn split_two_lines_right(title: &str, max_per_line: usize) -> (String, String) {
    let words: Vec<&str> = title.split_whitespace().collect();
    if words.is_empty() {
        return (String::new(), String::new());
    }
    let mut line1 = String::new();
    let mut idx = 0;
    while idx < words.len() {
        let w = words[idx];
        let needed = if line1.is_empty() { w.chars().count() } else { line1.chars().count() + 1 + w.chars().count() };
        if needed <= max_per_line || line1.is_empty() {
            if !line1.is_empty() { line1.push(' '); }
            line1.push_str(w);
            idx += 1;
        } else {
            break;
        }
    }
    if line1.chars().count() > max_per_line {
        line1 = format!("{}...", line1.chars().take(max_per_line.saturating_sub(3)).collect::<String>());
        return (line1, String::new());
    }
    let rest = words[idx..].join(" ");
    if rest.chars().count() > max_per_line {
        let cut = rest.chars().take(max_per_line.saturating_sub(3)).collect::<String>().trim_end().to_string();
        (line1, format!("{cut}..."))
    } else {
        (line1, rest)
    }
}

fn write_wayland_clip(text: &str) {
    use std::io::Write;
    use std::process::{Command, Stdio};
    if let Ok(mut child) = Command::new("wl-copy").stdin(Stdio::piped()).spawn() {
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(text.as_bytes());
        }
        let _ = child.wait();
    }
}

fn read_wayland_clip(primary: bool) -> Option<String> {
    let args: &[&str] = if primary { &["-p", "-n"] } else { &["-n"] };
    let out = std::process::Command::new("wl-paste").args(args).output().ok()?;
    if out.status.success() {
        String::from_utf8(out.stdout).ok().filter(|s| !s.is_empty())
    } else if primary {
        read_wayland_clip(false)
    } else {
        None
    }
}
