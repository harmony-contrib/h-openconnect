use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::time::Duration;

use nsh_core::prelude::*;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use crate::locale::sanitize_display_text;
use crate::model::{
    AboutDomainData, AuthChallenge, CommandResult, ConfigDomainData, DomainProjection,
    DomainRevision, InitialDomains, LaunchParams, LogsDomainData, PreferencesSnapshot,
    ProfilesDomainData, QrImageData, RuntimeDomain, StateBarrier, StateChanged,
    StatisticsDomainData, StatusDomainData,
};

fn is_interactive_command(command: &str) -> bool {
    matches!(
        command,
        "vpn.connect"
            | "vpn.disconnect"
            | "vpn.cancelConnect"
            | "vpn.resetState"
            | "auth.submit"
            | "auth.cancel"
            | "profiles.discoverGroups"
            | "platform.pickCertFile"
            | "platform.exportLog"
            | "platform.exportQr"
            | "platform.scanQr"
    )
}

#[derive(Default)]
struct DomainSyncState {
    generation: u64,
    active_set: BTreeSet<RuntimeDomain>,
    revisions: BTreeMap<RuntimeDomain, u64>,
    target_revisions: BTreeMap<RuntimeDomain, u64>,
    in_flight: BTreeSet<RuntimeDomain>,
    rerun_needed: BTreeSet<RuntimeDomain>,
}

#[derive(Clone)]
pub struct CoreClient {
    inner: Rc<CoreClientInner>,
}

struct CoreClientInner {
    pub device_type: Signal<String>,
    pub can_scan_qr: Signal<bool>,
    pub can_generate_qr: Signal<bool>,
    pub preferences: Signal<PreferencesSnapshot>,

    pub config: Signal<Option<ConfigDomainData>>,
    pub status: Signal<Option<StatusDomainData>>,
    pub profiles: Signal<Option<ProfilesDomainData>>,
    pub statistics: Signal<Option<StatisticsDomainData>>,
    pub logs: Signal<Option<LogsDomainData>>,
    pub about: Signal<Option<AboutDomainData>>,

    pub error: Signal<(u64, String)>,
    pub warning: Signal<(u64, String)>,
    pub notice: Signal<(u64, String)>,
    pub pending: Signal<u32>,
    pub pending_commands: Signal<BTreeMap<String, u32>>,
    pub barrier_tick: Signal<u64>,

    sync: RefCell<DomainSyncState>,
    owner: Owner,
    next_request_id: Cell<u64>,
    next_message_seq: Cell<u64>,
    disposed: Cell<bool>,
    init_applied: Cell<bool>,
}

impl CoreClient {
    pub fn new() -> Self {
        let desktop = is_desktop();
        let inner = Rc::new(CoreClientInner {
            device_type: signal(if desktop { "2in1" } else { "phone" }.to_owned()),
            can_scan_qr: signal(!desktop),
            can_generate_qr: signal(true),
            preferences: signal(PreferencesSnapshot::default()),
            config: signal(None),
            status: signal(None),
            profiles: signal(None),
            statistics: signal(None),
            logs: signal(None),
            about: signal(None),
            error: signal((0, String::new())),
            warning: signal((0, String::new())),
            notice: signal((0, String::new())),
            pending: signal(0),
            pending_commands: signal(BTreeMap::new()),
            barrier_tick: signal(0),
            sync: RefCell::new(DomainSyncState::default()),
            owner: Owner::current(),
            next_request_id: Cell::new(1),
            next_message_seq: Cell::new(1),
            disposed: Cell::new(false),
            init_applied: Cell::new(false),
        });
        let client = Self { inner };

        // Subscribe to initial launch params sent before `runApp()` (buffered in HostInbox).
        let c_init = client.clone();
        on_host_event("core.init", move |data| {
            if !c_init.inner.disposed.get()
                && let Ok(params) = serde_json::from_value::<LaunchParams>(data.clone())
            {
                c_init.apply_launch_params(params);
            }
        });

        let c_changed = client.clone();
        on_host_event("core.changed", move |data| {
            if !c_changed.inner.disposed.get()
                && let Ok(change) = serde_json::from_value::<StateChanged>(data.clone())
            {
                c_changed.apply_changed(change);
            }
        });

        let c_prefs = client.clone();
        on_host_event("core.preferences", move |data| {
            if !c_prefs.inner.disposed.get()
                && let Ok(prefs) = serde_json::from_value::<PreferencesSnapshot>(data.clone())
            {
                c_prefs.inner.preferences.set(prefs);
            }
        });

        // Fallback query if the host registered a `core.init` handler without pre-sending.
        let c_fallback = client.clone();
        client.spawn_task(async move {
            if c_fallback.inner.disposed.get() || c_fallback.inner.init_applied.get() {
                return;
            }
            if let Ok(val) = host_call("core.init", Value::Null).await
                && !c_fallback.inner.disposed.get()
                && !c_fallback.inner.init_applied.get()
                && let Ok(params) = serde_json::from_value::<LaunchParams>(val)
            {
                c_fallback.apply_launch_params(params);
            }
        });

        let c_dispose = client.clone();
        cleanup(move || {
            c_dispose.inner.disposed.set(true);
        });

        client
    }

    /// Spawns an async task owned by the app-lifetime root owner rather than
    /// the ephemeral `dynamic` branch or `effect` that triggered it.
    pub fn spawn_task<F: std::future::Future<Output = ()> + 'static>(&self, fut: F) {
        if self.inner.disposed.get() || !self.inner.owner.is_live() {
            return;
        }
        self.inner.owner.run(|| {
            spawn(fut);
        });
    }

    /// Schedules a one-shot timer owned by the app-lifetime root owner.
    pub fn set_timeout(&self, delay: Duration, f: impl FnOnce() + 'static) {
        if self.inner.disposed.get() || !self.inner.owner.is_live() {
            return;
        }
        self.inner.owner.run(|| {
            set_timeout(delay, f);
        });
    }

    pub fn apply_launch_params(&self, params: LaunchParams) {
        self.inner.init_applied.set(true);
        batch(|| {
            if let Some(device_type) = params.device_type
                && !device_type.is_empty()
            {
                self.inner.device_type.set(device_type);
            }
            if let Some(can_scan) = params.can_scan_qr {
                self.inner.can_scan_qr.set(can_scan);
            }
            if let Some(can_gen) = params.can_generate_qr {
                self.inner.can_generate_qr.set(can_gen);
            }
            if let Some(prefs) = params.preferences {
                self.inner.preferences.set(prefs);
            }
            if let Some(initial) = params.initial_domains {
                self.seed_domains(initial);
            }
        });
    }

    fn seed_domains(&self, initial: InitialDomains) {
        if let Some(cfg) = initial.config
            && self.inner.config.get_untracked().is_none()
        {
            self.inner.config.set(Some(cfg));
        }
        if let Some(mut st) = initial.status
            && self.inner.status.get_untracked().is_none()
        {
            st.last_error = st.last_error.map(|e| sanitize_display_text(&e));
            if let Some(auth) = st.pending_auth.as_mut() {
                sanitize_auth(auth);
            }
            self.inner.status.set(Some(st));
        }
        if let Some(prof) = initial.profiles
            && self.inner.profiles.get_untracked().is_none()
        {
            self.inner.profiles.set(Some(prof));
        }
        if let Some(stats) = initial.statistics
            && self.inner.statistics.get_untracked().is_none()
        {
            self.inner.statistics.set(Some(stats));
        }
        if let Some(logs) = initial.logs
            && self.inner.logs.get_untracked().is_none()
        {
            self.inner.logs.set(Some(logs));
        }
        if let Some(about) = initial.about
            && self.inner.about.get_untracked().is_none()
        {
            self.inner.about.set(Some(about));
        }
    }

    pub fn preferences(&self) -> PreferencesSnapshot {
        self.inner.preferences.get()
    }

    pub fn set_preferences_local(&self, prefs: PreferencesSnapshot) {
        self.inner.preferences.set(prefs);
    }

    pub fn can_scan_qr(&self) -> bool {
        self.inner.can_scan_qr.get()
    }

    pub fn can_generate_qr(&self) -> bool {
        self.inner.can_generate_qr.get()
    }

    pub fn config(&self) -> Option<ConfigDomainData> {
        self.inner.config.get()
    }

    pub fn status(&self) -> Option<StatusDomainData> {
        self.inner.status.get()
    }

    pub fn profiles(&self) -> Option<ProfilesDomainData> {
        self.inner.profiles.get()
    }

    pub fn statistics(&self) -> Option<StatisticsDomainData> {
        self.inner.statistics.get()
    }

    pub fn logs(&self) -> Option<LogsDomainData> {
        self.inner.logs.get()
    }

    pub fn about(&self) -> Option<AboutDomainData> {
        self.inner.about.get()
    }

    pub fn error_signal(&self) -> Signal<(u64, String)> {
        self.inner.error
    }

    pub fn warning_signal(&self) -> Signal<(u64, String)> {
        self.inner.warning
    }

    pub fn notice_signal(&self) -> Signal<(u64, String)> {
        self.inner.notice
    }

    pub fn pending(&self) -> u32 {
        self.inner.pending.get()
    }

    pub fn is_pending(&self, command: &str) -> bool {
        self.inner
            .pending_commands
            .with(|map| map.get(command).copied().unwrap_or(0) > 0)
    }

    pub fn has_domains(&self, domains: &[RuntimeDomain]) -> bool {
        domains.iter().all(|domain| match domain {
            RuntimeDomain::Config => self.inner.config.with(Option::is_some),
            RuntimeDomain::Status => self.inner.status.with(Option::is_some),
            RuntimeDomain::Profiles => self.inner.profiles.with(Option::is_some),
            RuntimeDomain::Statistics => self.inner.statistics.with(Option::is_some),
            RuntimeDomain::Logs => self.inner.logs.with(Option::is_some),
            RuntimeDomain::About => self.inner.about.with(Option::is_some),
        })
    }

    pub fn push_error(&self, message: impl AsRef<str>) {
        let clean = sanitize_display_text(message.as_ref()).trim().to_owned();
        if clean.is_empty() {
            return;
        }
        let seq = self.inner.next_message_seq.get();
        self.inner.next_message_seq.set(seq + 1);
        self.inner.error.set((seq, clean));
    }

    pub fn push_warning(&self, message: impl AsRef<str>) {
        let clean = sanitize_display_text(message.as_ref()).trim().to_owned();
        if clean.is_empty() {
            return;
        }
        let seq = self.inner.next_message_seq.get();
        self.inner.next_message_seq.set(seq + 1);
        self.inner.warning.set((seq, clean));
    }

    pub fn push_notice(&self, message: impl AsRef<str>) {
        let clean = sanitize_display_text(message.as_ref()).trim().to_owned();
        if clean.is_empty() {
            return;
        }
        let seq = self.inner.next_message_seq.get();
        self.inner.next_message_seq.set(seq + 1);
        self.inner.notice.set((seq, clean));
    }

    pub fn set_interests(&self, domains: &[RuntimeDomain]) {
        if self.inner.disposed.get() {
            return;
        }
        let mut next = BTreeSet::new();
        next.insert(RuntimeDomain::Config);
        next.insert(RuntimeDomain::Status);
        for &d in domains {
            next.insert(d);
        }

        let generation = {
            let mut sync = self.inner.sync.borrow_mut();
            if sync.generation > 0 && sync.active_set == next {
                return;
            }
            sync.generation += 1;
            sync.active_set = next.clone();
            sync.in_flight.clear();
            sync.rerun_needed.clear();
            sync.generation
        };
        self.bump_barrier_tick();

        let keys: Vec<Value> = next.into_iter().map(|d| json!({ "domain": d })).collect();
        let client = self.clone();
        self.spawn_task(async move {
            let res = host_call(
                "core.subscribe",
                json!({ "generation": generation, "domains": keys }),
            )
            .await;
            if client.inner.disposed.get() || client.inner.sync.borrow().generation != generation {
                return;
            }
            match res {
                Ok(val) => {
                    if let Ok(changed) = serde_json::from_value::<StateChanged>(val) {
                        client.apply_changed(changed);
                    }
                }
                Err(err) => {
                    if !matches!(err, HostError::Unavailable) {
                        client.push_error(err.to_string());
                    }
                }
            }
        });
    }

    pub fn refresh_domains(&self, domains: &[RuntimeDomain]) {
        if self.inner.disposed.get() {
            return;
        }
        let items: Vec<DomainRevision> = {
            let sync = self.inner.sync.borrow();
            if sync.generation == 0 {
                return;
            }
            domains
                .iter()
                .filter(|d| sync.active_set.contains(d))
                .map(|&domain| {
                    let next_rev = sync.target_revisions.get(&domain).copied().unwrap_or(0) + 1;
                    DomainRevision {
                        domain,
                        revision: next_rev,
                    }
                })
                .collect()
        };
        for item in items {
            self.schedule_fetch(item);
        }
    }

    fn apply_changed(&self, change: StateChanged) {
        if self.inner.disposed.get() {
            return;
        }
        let current_gen = self.inner.sync.borrow().generation;
        if change.generation != 0 && change.generation != current_gen {
            return;
        }
        for item in change.changes {
            self.schedule_fetch(item);
        }
    }

    fn schedule_fetch(&self, item: DomainRevision) {
        let generation = {
            let mut sync = self.inner.sync.borrow_mut();
            if !sync.active_set.contains(&item.domain) {
                return;
            }
            let prev = sync
                .target_revisions
                .get(&item.domain)
                .copied()
                .unwrap_or(0);
            let newer = item.revision > prev;
            if newer {
                sync.target_revisions.insert(item.domain, item.revision);
            }
            if sync.in_flight.contains(&item.domain) {
                if newer {
                    sync.rerun_needed.insert(item.domain);
                }
                return;
            }
            sync.in_flight.insert(item.domain);
            sync.generation
        };
        self.fetch_domain(generation, item.domain);
    }

    fn fetch_domain(&self, generation: u64, domain: RuntimeDomain) {
        let client = self.clone();
        self.spawn_task(async move {
            let res = host_call(
                "core.query",
                json!({ "generation": generation, "domain": domain }),
            )
            .await;
            if client.inner.disposed.get() {
                return;
            }
            match res {
                Ok(val) => {
                    if client.inner.sync.borrow().generation == generation
                        && let Ok(proj) = serde_json::from_value::<DomainProjection>(val)
                    {
                        client.apply_projection(proj);
                    }
                }
                Err(err) => {
                    if client.inner.sync.borrow().generation == generation {
                        let msg = err.to_string();
                        if !msg.contains("superseded")
                            && !msg.contains("already in flight")
                            && !msg.contains("closed")
                            && !matches!(err, HostError::Unavailable)
                        {
                            client.push_error(msg);
                        }
                    }
                }
            }
            let rerun = {
                let mut sync = client.inner.sync.borrow_mut();
                if sync.generation == generation {
                    sync.in_flight.remove(&domain);
                    if sync.rerun_needed.remove(&domain) {
                        sync.in_flight.insert(domain);
                        true
                    } else {
                        false
                    }
                } else {
                    false
                }
            };
            if rerun {
                client.fetch_domain(generation, domain);
            }
        });
    }

    fn apply_projection(&self, proj: DomainProjection) {
        batch(|| {
            match proj.domain {
                RuntimeDomain::Config => {
                    if let Ok(data) = serde_json::from_value::<ConfigDomainData>(proj.data)
                        && self.inner.config.get_untracked().as_ref() != Some(&data)
                    {
                        self.inner.config.set(Some(data));
                    }
                }
                RuntimeDomain::Status => {
                    if let Ok(mut data) = serde_json::from_value::<StatusDomainData>(proj.data) {
                        data.last_error = data.last_error.map(|e| sanitize_display_text(&e));
                        if let Some(auth) = data.pending_auth.as_mut() {
                            sanitize_auth(auth);
                        }
                        if self.inner.status.get_untracked().as_ref() != Some(&data) {
                            self.inner.status.set(Some(data));
                        }
                    }
                }
                RuntimeDomain::Profiles => {
                    if let Ok(data) = serde_json::from_value::<ProfilesDomainData>(proj.data)
                        && self.inner.profiles.get_untracked().as_ref() != Some(&data)
                    {
                        self.inner.profiles.set(Some(data));
                    }
                }
                RuntimeDomain::Statistics => {
                    if let Ok(data) = serde_json::from_value::<StatisticsDomainData>(proj.data)
                        && self.inner.statistics.get_untracked().as_ref() != Some(&data)
                    {
                        self.inner.statistics.set(Some(data));
                    }
                }
                RuntimeDomain::Logs => {
                    if let Ok(data) = serde_json::from_value::<LogsDomainData>(proj.data)
                        && self.inner.logs.get_untracked().as_ref() != Some(&data)
                    {
                        self.inner.logs.set(Some(data));
                    }
                }
                RuntimeDomain::About => {
                    if let Ok(data) = serde_json::from_value::<AboutDomainData>(proj.data)
                        && self.inner.about.get_untracked().as_ref() != Some(&data)
                    {
                        self.inner.about.set(Some(data));
                    }
                }
            }
            {
                let mut sync = self.inner.sync.borrow_mut();
                let entry = sync.revisions.entry(proj.domain).or_insert(0);
                *entry = (*entry).max(proj.revision);
            }
            self.bump_barrier_tick();
        });
    }

    fn bump_barrier_tick(&self) {
        let next = self.inner.barrier_tick.get_untracked().wrapping_add(1);
        self.inner.barrier_tick.set(next);
    }

    async fn wait_for_barrier(&self, barrier: &StateBarrier) {
        if self.inner.disposed.get() || barrier.required.is_empty() {
            return;
        }
        let relevant: Vec<DomainRevision> = {
            let sync = self.inner.sync.borrow();
            if barrier.generation != 0 && barrier.generation != sync.generation {
                return;
            }
            barrier
                .required
                .iter()
                .filter(|item| sync.active_set.contains(&item.domain))
                .cloned()
                .collect()
        };
        if relevant.is_empty() {
            return;
        }
        for item in &relevant {
            let seen = self
                .inner
                .sync
                .borrow()
                .revisions
                .get(&item.domain)
                .copied()
                .unwrap_or(0);
            if seen < item.revision {
                self.schedule_fetch(item.clone());
            }
        }
        let deadline = nsh_core::time::now() + Duration::from_secs(4);
        loop {
            if self.inner.disposed.get() {
                return;
            }
            let satisfied = {
                let sync = self.inner.sync.borrow();
                (barrier.generation != 0 && barrier.generation != sync.generation)
                    || relevant.iter().all(|item| {
                        !sync.active_set.contains(&item.domain)
                            || sync.revisions.get(&item.domain).copied().unwrap_or(0)
                                >= item.revision
                    })
            };
            if satisfied || nsh_core::time::now() >= deadline {
                return;
            }
            timer(Duration::from_millis(15)).await;
        }
    }

    fn bump_pending(&self, command: &str, delta: i32) {
        batch(|| {
            let cur = self.inner.pending.get_untracked() as i32;
            self.inner.pending.set((cur + delta).max(0) as u32);
            self.inner.pending_commands.update(|map| {
                let prev = map.get(command).copied().unwrap_or(0) as i32;
                let next = (prev + delta).max(0) as u32;
                if next == 0 {
                    map.remove(command);
                } else {
                    map.insert(command.to_owned(), next);
                }
            });
        });
    }

    pub async fn run_raw(
        &self,
        command: &str,
        payload: Value,
        success_notice: Option<String>,
    ) -> Option<Value> {
        if self.inner.disposed.get() {
            return None;
        }
        let id = self.inner.next_request_id.get();
        self.inner.next_request_id.set(id + 1);
        self.bump_pending(command, 1);

        let opts = if is_interactive_command(command) {
            HostCallOptions::default().timeout(Duration::ZERO)
        } else {
            HostCallOptions::default()
        };

        let call_res = host_call_with(
            "core.command",
            json!({ "id": id, "command": command, "payload": payload }),
            opts,
        )
        .await;

        let out = match call_res {
            Ok(val) => {
                if self.inner.disposed.get() {
                    None
                } else {
                    match serde_json::from_value::<CommandResult>(val) {
                        Ok(result) if result.ok => {
                            if command == "preferences.set"
                                && let Some(ref data) = result.data
                                && let Ok(prefs) =
                                    serde_json::from_value::<PreferencesSnapshot>(data.clone())
                            {
                                self.inner.preferences.set(prefs);
                            }
                            if let Some(ref barrier) = result.barrier {
                                self.wait_for_barrier(barrier).await;
                            }
                            if self.inner.disposed.get() {
                                None
                            } else {
                                if let Some(msg) = success_notice {
                                    self.push_notice(msg);
                                }
                                Some(result.data.unwrap_or(Value::Null))
                            }
                        }
                        Ok(result) => {
                            self.push_error(
                                result
                                    .error
                                    .unwrap_or_else(|| "Operation failed".to_owned()),
                            );
                            None
                        }
                        Err(err) => {
                            self.push_error(err.to_string());
                            None
                        }
                    }
                }
            }
            Err(err) => {
                if !self.inner.disposed.get() {
                    self.push_error(err.to_string());
                }
                None
            }
        };

        self.bump_pending(command, -1);
        out
    }

    pub async fn run_typed<T: DeserializeOwned>(
        &self,
        command: &str,
        payload: Value,
        success_notice: Option<String>,
    ) -> Option<T> {
        let val = self.run_raw(command, payload, success_notice).await?;
        serde_json::from_value(val).ok()
    }

    pub async fn pick_cert_file(&self, kind: &str) -> Option<String> {
        if self.inner.disposed.get() {
            return None;
        }
        self.bump_pending("platform.pickCertFile", 1);
        let opts = HostCallOptions::default().timeout(Duration::ZERO);
        let res = host_call_with("platform.pickCertFile", json!({ "kind": kind }), opts).await;
        self.bump_pending("platform.pickCertFile", -1);
        match res {
            Ok(val) => val
                .get("path")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
                .filter(|p| !p.is_empty()),
            Err(err) => {
                if !self.inner.disposed.get() {
                    self.push_error(err.to_string());
                }
                None
            }
        }
    }

    pub async fn export_log(
        &self,
        file_name: &str,
        content: Option<&str>,
        success_notice: Option<String>,
    ) -> bool {
        if self.inner.disposed.get() {
            return false;
        }
        self.bump_pending("platform.exportLog", 1);
        let opts = HostCallOptions::default().timeout(Duration::ZERO);
        let payload = match content {
            Some(c) => json!({ "fileName": file_name, "content": c }),
            None => json!({ "fileName": file_name }),
        };
        let res = host_call_with("platform.exportLog", payload, opts).await;
        self.bump_pending("platform.exportLog", -1);
        match res {
            Ok(_) => {
                if let Some(msg) = success_notice
                    && !self.inner.disposed.get()
                {
                    self.push_notice(msg);
                }
                true
            }
            Err(err) => {
                let msg = err.to_string();
                if !self.inner.disposed.get() && !msg.to_ascii_lowercase().contains("cancel") {
                    self.push_error(msg);
                }
                false
            }
        }
    }

    pub async fn open_external_url(&self, url: &str) {
        if self.inner.disposed.get() {
            return;
        }
        if let Err(err) = host_call("platform.openUrl", json!({ "url": url })).await
            && !self.inner.disposed.get()
        {
            self.push_error(err.to_string());
        }
    }

    pub async fn generate_qr(&self, text: &str) -> Option<QrImageData> {
        if self.inner.disposed.get() {
            return None;
        }
        self.bump_pending("platform.qr", 1);
        let res = host_call("platform.qr", json!({ "text": text })).await;
        self.bump_pending("platform.qr", -1);
        match res {
            Ok(val) => serde_json::from_value::<QrImageData>(val).ok(),
            Err(err) => {
                if !self.inner.disposed.get() {
                    self.push_error(err.to_string());
                }
                None
            }
        }
    }

    pub async fn export_qr(
        &self,
        name: &str,
        png_base64: &str,
        success_notice: Option<String>,
    ) -> bool {
        if self.inner.disposed.get() {
            return false;
        }
        self.bump_pending("platform.exportQr", 1);
        let opts = HostCallOptions::default().timeout(Duration::ZERO);
        let res = host_call_with(
            "platform.exportQr",
            json!({ "name": name, "pngBase64": png_base64 }),
            opts,
        )
        .await;
        self.bump_pending("platform.exportQr", -1);
        match res {
            Ok(_) => {
                if let Some(msg) = success_notice
                    && !self.inner.disposed.get()
                {
                    self.push_notice(msg);
                }
                true
            }
            Err(err) => {
                let msg = err.to_string();
                if !self.inner.disposed.get() && !msg.to_ascii_lowercase().contains("cancel") {
                    self.push_error(msg);
                }
                false
            }
        }
    }

    pub async fn scan_qr(&self) -> Option<String> {
        if self.inner.disposed.get() {
            return None;
        }
        self.bump_pending("platform.scanQr", 1);
        let opts = HostCallOptions::default().timeout(Duration::ZERO);
        let res = host_call_with("platform.scanQr", json!({}), opts).await;
        self.bump_pending("platform.scanQr", -1);
        match res {
            Ok(val) => val
                .get("content")
                .and_then(Value::as_str)
                .map(|s| s.trim().to_owned())
                .filter(|s| !s.is_empty()),
            Err(err) => {
                let msg = err.to_string();
                if !self.inner.disposed.get() && !msg.to_ascii_lowercase().contains("cancel") {
                    self.push_error(msg);
                }
                None
            }
        }
    }
}

fn sanitize_auth(auth: &mut AuthChallenge) {
    auth.banner = auth.banner.as_deref().map(sanitize_display_text);
    auth.message = auth.message.as_deref().map(sanitize_display_text);
    auth.error = auth.error.as_deref().map(sanitize_display_text);
    for field in &mut auth.fields {
        field.label = sanitize_display_text(&field.label);
        for choice in &mut field.choices {
            choice.label = sanitize_display_text(&choice.label);
        }
    }
}
