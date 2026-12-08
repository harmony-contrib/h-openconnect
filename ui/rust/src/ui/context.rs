use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

use nsh_core::prelude::*;

use crate::client::CoreClient;
use crate::layout::{WorkspaceLayout, workspace_layout};
use crate::locale::resolve_is_zh;
use crate::model::RuntimeDomain;
use crate::ui::tokens::StatusTone;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Page {
    Home,
    Profiles,
    ProfileEditor,
    Statistics,
    Logs,
    Settings,
    Theme,
    Language,
    About,
    Privacy,
}

impl Page {
    pub fn title_pair(self) -> (&'static str, &'static str) {
        match self {
            Self::Home => ("概览", "Overview"),
            Self::Profiles => ("配置", "Connections"),
            Self::ProfileEditor => ("编辑配置", "Connection"),
            Self::Statistics => ("统计", "Statistics"),
            Self::Logs => ("日志", "Logs"),
            Self::Settings => ("设置", "Settings"),
            Self::Theme => ("主题", "Theme"),
            Self::Language => ("语言", "Language"),
            Self::About => ("关于", "About"),
            Self::Privacy => ("隐私说明", "Privacy"),
        }
    }

    pub fn domains(self) -> &'static [RuntimeDomain] {
        match self {
            Self::Home | Self::Statistics => &[
                RuntimeDomain::Config,
                RuntimeDomain::Status,
                RuntimeDomain::Profiles,
                RuntimeDomain::Statistics,
            ],
            Self::Profiles | Self::ProfileEditor => &[
                RuntimeDomain::Config,
                RuntimeDomain::Status,
                RuntimeDomain::Profiles,
            ],
            Self::Logs => &[
                RuntimeDomain::Config,
                RuntimeDomain::Status,
                RuntimeDomain::Logs,
            ],
            Self::Settings | Self::About | Self::Privacy => &[
                RuntimeDomain::Config,
                RuntimeDomain::Status,
                RuntimeDomain::About,
            ],
            Self::Theme | Self::Language => &[RuntimeDomain::Config, RuntimeDomain::Status],
        }
    }

    pub fn measure(self, wide: bool) -> f32 {
        if !wide {
            return 640.0;
        }
        match self {
            Self::Home => 960.0,
            Self::Profiles | Self::Statistics => 1120.0,
            Self::Logs => 1180.0,
            _ => {
                if is_desktop() {
                    720.0
                } else {
                    640.0
                }
            }
        }
    }

    pub fn is_settings_section(self) -> bool {
        matches!(self, Self::Settings | Self::About)
    }

    pub fn primary_destination(self) -> Page {
        match self {
            Self::ProfileEditor => Self::Profiles,
            Self::Theme | Self::Language | Self::About | Self::Privacy => Self::Settings,
            other => other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Route {
    pub page: Page,
    pub query: Option<String>,
}

impl Route {
    pub fn new(page: Page) -> Self {
        Self { page, query: None }
    }

    pub fn with_query(page: Page, query: Option<String>) -> Self {
        Self { page, query }
    }

    pub fn required_domains(&self) -> &'static [RuntimeDomain] {
        match self.page {
            Page::Home | Page::Profiles => &[RuntimeDomain::Status, RuntimeDomain::Profiles],
            Page::ProfileEditor => {
                if self.query.is_some() {
                    &[RuntimeDomain::Profiles]
                } else {
                    &[]
                }
            }
            Page::Statistics => &[RuntimeDomain::Statistics],
            Page::Logs => &[RuntimeDomain::Logs],
            Page::About => &[RuntimeDomain::About],
            _ => &[],
        }
    }
}

#[derive(Clone)]
pub struct ConfirmRequest {
    pub title: String,
    pub description: Option<String>,
    pub action_label: String,
    pub cancel_label: String,
    pub danger: bool,
    pub on_confirm: Rc<dyn Fn()>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToastItem {
    pub id: u64,
    pub message: String,
    pub tone: StatusTone,
}

type DirtyCheck = Rc<dyn Fn() -> bool>;
type DiscardFn = Rc<dyn Fn()>;

#[derive(Clone)]
pub struct AppContext {
    inner: Rc<AppContextInner>,
}

struct AppContextInner {
    pub client: CoreClient,
    pub stacks: Signal<BTreeMap<String, Vec<Route>>>,
    pub active_workspace: Signal<String>,
    pub sidebar_expanded: Signal<Option<bool>>,
    pub confirm: Signal<Option<ConfirmRequest>>,
    pub toasts: Signal<Vec<ToastItem>>,
    pub log_recording: Signal<bool>,
    pub log_recording_intent: Signal<u64>,
    pub overlays: Signal<u32>,
    next_toast_id: Cell<u64>,
    draft_guard: RefCell<Option<(DirtyCheck, DiscardFn)>>,
}

impl AppContext {
    pub fn new(client: CoreClient) -> Self {
        let mut initial = BTreeMap::new();
        initial.insert("home".to_owned(), vec![Route::new(Page::Home)]);
        let inner = Rc::new(AppContextInner {
            client,
            stacks: signal(initial),
            active_workspace: signal("home".to_owned()),
            sidebar_expanded: signal(None),
            confirm: signal_with(None, SignalEquals::Never),
            toasts: signal(Vec::new()),
            log_recording: signal(false),
            log_recording_intent: signal(0),
            overlays: signal(0),
            next_toast_id: Cell::new(1),
            draft_guard: RefCell::new(None),
        });
        Self { inner }
    }

    pub fn client(&self) -> &CoreClient {
        &self.inner.client
    }

    pub fn is_zh(&self) -> bool {
        let prefs = self.inner.client.preferences();
        resolve_is_zh(prefs.language, &prefs.system_locale)
    }

    pub fn t(&self, zh: &str, en: &str) -> String {
        if self.is_zh() {
            zh.to_owned()
        } else {
            en.to_owned()
        }
    }

    pub fn workspace_key(&self) -> String {
        self.inner.active_workspace.get()
    }

    pub fn current_route(&self) -> Route {
        let key = self.inner.active_workspace.get();
        self.inner.stacks.with(|map| {
            map.get(&key)
                .and_then(|stack| stack.last())
                .cloned()
                .unwrap_or_else(|| Route::new(Page::Home))
        })
    }

    pub fn current_page(&self) -> Page {
        self.current_route().page
    }

    pub fn stack_depth(&self) -> usize {
        let key = self.inner.active_workspace.get();
        self.inner
            .stacks
            .with(|map| map.get(&key).map(Vec::len).unwrap_or(1))
    }

    pub fn layout(&self) -> WorkspaceLayout {
        let win = window();
        let insets = safe_area();
        let avail_w = (win.width.0 - insets.left.0 - insets.right.0).max(0.0);
        workspace_layout(
            avail_w,
            is_desktop(),
            self.inner.sidebar_expanded.get(),
            font_scale(),
            f32::INFINITY,
        )
    }

    pub fn route_layout(&self, page: Page) -> WorkspaceLayout {
        let win = window();
        let insets = safe_area();
        let avail_w = (win.width.0 - insets.left.0 - insets.right.0).max(0.0);
        let wide = is_desktop() || avail_w >= 840.0;
        workspace_layout(
            avail_w,
            is_desktop(),
            self.inner.sidebar_expanded.get(),
            font_scale(),
            page.measure(wide),
        )
    }

    pub fn toggle_sidebar(&self) {
        let cur = self.layout().expanded;
        self.inner.sidebar_expanded.set(Some(!cur));
    }

    pub fn overlays_count(&self) -> u32 {
        self.inner.overlays.get() + u32::from(self.inner.confirm.with(Option::is_some))
    }

    pub fn adjust_overlays(&self, delta: i32) {
        let cur = self.inner.overlays.get_untracked() as i32;
        self.inner.overlays.set((cur + delta).max(0) as u32);
    }

    pub fn confirm_signal(&self) -> Signal<Option<ConfirmRequest>> {
        self.inner.confirm
    }

    pub fn toasts_signal(&self) -> Signal<Vec<ToastItem>> {
        self.inner.toasts
    }

    pub fn log_recording_signal(&self) -> Signal<bool> {
        self.inner.log_recording
    }

    pub fn log_recording_intent_signal(&self) -> Signal<u64> {
        self.inner.log_recording_intent
    }

    pub fn trigger_log_recording_toggle(&self) {
        let next = self.inner.log_recording_intent.get_untracked() + 1;
        self.inner.log_recording_intent.set(next);
    }

    pub fn publish_toast(&self, message: String, tone: StatusTone) {
        if message.trim().is_empty() {
            return;
        }
        if tone != StatusTone::Info {
            announce_for_accessibility(message.clone());
        }
        let id = self.inner.next_toast_id.get();
        self.inner.next_toast_id.set(id + 1);
        self.inner.toasts.update(|list| {
            list.push(ToastItem { id, message, tone });
            if list.len() > 3 {
                let overflow = list.len() - 3;
                list.drain(0..overflow);
            }
        });
        let ctx = self.clone();
        self.inner
            .client
            .set_timeout(Duration::from_millis(3600), move || {
                ctx.dismiss_toast(id);
            });
    }

    pub fn dismiss_toast(&self, id: u64) {
        self.inner.toasts.update(|list| {
            list.retain(|item| item.id != id);
        });
    }

    pub fn request_confirm(&self, req: ConfirmRequest) {
        self.inner.confirm.set(Some(req));
    }

    pub fn close_confirm(&self) {
        self.inner.confirm.set(None);
    }

    pub fn set_draft_guard(&self, is_dirty: DirtyCheck, discard: DiscardFn) {
        *self.inner.draft_guard.borrow_mut() = Some((is_dirty, discard));
    }

    pub fn clear_draft_guard(&self) {
        *self.inner.draft_guard.borrow_mut() = None;
    }

    fn run_with_leave_guard(&self, action: impl Fn() + 'static) {
        if self.inner.confirm.with_untracked(Option::is_some) {
            return;
        }
        let guard = self.inner.draft_guard.borrow().clone();
        if let Some((is_dirty, discard)) = guard
            && is_dirty()
        {
            let ctx = self.clone();
            let action = Rc::new(action);
            self.request_confirm(ConfirmRequest {
                title: self.t("放弃未保存的更改？", "Discard unsaved changes?"),
                description: Some(self.t(
                    "您编辑的配置尚未保存，离开后将丢失这些更改。",
                    "Your changes have not been saved and will be lost if you leave.",
                )),
                action_label: self.t("放弃更改", "Discard"),
                cancel_label: self.t("继续编辑", "Keep editing"),
                danger: true,
                on_confirm: Rc::new(move || {
                    discard();
                    ctx.clear_draft_guard();
                    action();
                }),
            });
            return;
        }
        action();
    }

    pub fn switch_workspace(&self, page: Page) {
        let key = workspace_key_for(page);
        let already = self.inner.active_workspace.get_untracked() == key
            && self
                .inner
                .stacks
                .with_untracked(|m| m.get(&key).map(Vec::len).unwrap_or(0) == 1);
        if already {
            return;
        }
        let ctx = self.clone();
        self.run_with_leave_guard(move || {
            batch(|| {
                ctx.inner.stacks.update(|map| {
                    map.entry(key.clone())
                        .or_insert_with(|| vec![Route::new(page)]);
                });
                ctx.inner.active_workspace.set(key.clone());
            });
        });
    }

    pub fn switch_settings_section(&self, page: Page) {
        if self.current_page() == page {
            return;
        }
        let ctx = self.clone();
        self.run_with_leave_guard(move || {
            let key = workspace_key_for(page);
            batch(|| {
                ctx.inner.stacks.update(|map| {
                    map.insert(key.clone(), vec![Route::new(page)]);
                });
                ctx.inner.active_workspace.set(key.clone());
            });
        });
    }

    pub fn navigate(&self, page: Page, query: Option<String>) {
        let wide = self.layout().sidebar;
        let is_primary = query.is_none()
            && matches!(
                page,
                Page::Home | Page::Profiles | Page::Statistics | Page::Settings
            )
            || (query.is_none() && wide && page == Page::Logs);

        if is_primary {
            self.switch_workspace(page);
            return;
        }
        let ctx = self.clone();
        self.run_with_leave_guard(move || {
            let active = ctx.inner.active_workspace.get_untracked();
            ctx.inner.stacks.update(|map| {
                let stack = map
                    .entry(active)
                    .or_insert_with(|| vec![Route::new(Page::Home)]);
                stack.push(Route::with_query(page, query.clone()));
            });
        });
    }

    pub fn open_profile_editor(&self, profile_id: Option<String>) {
        let ctx = self.clone();
        self.run_with_leave_guard(move || {
            let active = ctx.inner.active_workspace.get_untracked();
            ctx.inner.stacks.update(|map| {
                let stack = map
                    .entry(active)
                    .or_insert_with(|| vec![Route::new(Page::Home)]);
                stack.push(Route::with_query(Page::ProfileEditor, profile_id.clone()));
            });
        });
    }

    pub fn back(&self) {
        let ctx = self.clone();
        self.run_with_leave_guard(move || {
            let active = ctx.inner.active_workspace.get_untracked();
            let depth = ctx
                .inner
                .stacks
                .with_untracked(|m| m.get(&active).map(Vec::len).unwrap_or(1));
            if depth > 1 {
                ctx.inner.stacks.update(|map| {
                    if let Some(stack) = map.get_mut(&active)
                        && stack.len() > 1
                    {
                        stack.pop();
                    }
                });
            } else {
                let page = ctx.current_page();
                if matches!(
                    page,
                    Page::About | Page::Privacy | Page::Theme | Page::Language
                ) {
                    ctx.switch_workspace(Page::Settings);
                } else if page != Page::Home {
                    ctx.switch_workspace(Page::Home);
                }
            }
        });
    }

    pub fn copy_text(&self, value: &str, notice: &str) {
        let text_val = value.to_owned();
        let notice_val = notice.to_owned();
        let client = self.inner.client.clone();
        self.inner.client.spawn_task(async move {
            let _ = set_clipboard(text_val).await;
            client.push_notice(notice_val);
        });
    }
}

fn workspace_key_for(page: Page) -> String {
    match page {
        Page::Home => "home",
        Page::Profiles => "profiles",
        Page::ProfileEditor => "profiles",
        Page::Statistics => "statistics",
        Page::Logs => "logs",
        Page::Settings => "settings",
        Page::Theme => "theme",
        Page::Language => "language",
        Page::About => "about",
        Page::Privacy => "privacy",
    }
    .to_owned()
}

pub fn use_app() -> AppContext {
    use_context::<AppContext>().expect("AppContext provided by HOpenConnectRoot")
}
