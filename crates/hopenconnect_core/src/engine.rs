use crate::auth_bridge::AuthInteraction;
use crate::error::{CoreError, CoreResult};
use crate::log_recording::{self, RecordedLogBuffer, RuntimeLogBuffer, MAX_IN_MEMORY_LOGS};
use crate::model::{
    AuthChallenge, AuthChallengeReply, AuthGroupDiscovery, ConnectRequest, ConnectionLifecycle,
    ConnectionProfile, DiagnosticEntry, DisconnectReason, NetworkSnapshot, SessionSnapshot,
    SessionStats, VpnOptions,
};
use crate::platform_ipc::{PlatformIpc, PlatformIpcError};
use crate::platform_owner::{
    JournalRead, PlatformVpnOwnerJournal, PlatformVpnOwnerLease, PlatformVpnOwnerLeaseObservation,
    PlatformVpnOwnerLeaseRecord, PlatformVpnOwnerLeaseRole, PlatformVpnOwnerPhase, ProcessIdentity,
};
use crate::platform_state::{
    BrowserOpenRequest, PlatformStartOutcome, PlatformVpnState, SessionHandoff,
};
use crate::store::{Preferences, ProfileStore};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::{Arc, LazyLock, Mutex, Once, OnceLock};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::watch;
use tracing::Level;
use tracing_subscriber::prelude::*;
use tracing_subscriber::Layer;

const MAX_TRAFFIC_HISTORY: usize = 30;

/// Monotonic per-domain revision counters used by the NSH application layer to
/// push only changed domains instead of polling aggregate snapshots.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeRevisions {
    pub revision: u64,
    pub config: u64,
    pub status: u64,
    pub profiles: u64,
    pub statistics: u64,
    pub logs: u64,
    pub about: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficSample {
    pub rx_bytes_per_sec: u64,
    pub tx_bytes_per_sec: u64,
}

mod connection;
mod logging;
mod platform;
mod profiles;

use logging::{install_runtime_log_layer, merge_platform_logs, merged_logs};

#[cfg(feature = "native-anyconnect")]
use crate::native_session::{
    authenticate as native_authenticate, resume_from_options, spawn_mainloop, PendingNativeSession,
    RunningNativeSession,
};

const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
const PLATFORM_VPN_START_DEADLINE: Duration = Duration::from_secs(120);
const PLATFORM_OS_STOP_RECOVERY_DEADLINE: Duration = Duration::from_secs(30);
const PLATFORM_OS_STOP_RECOVERY_POLL_INTERVAL: Duration = Duration::from_millis(100);
const PLATFORM_HEARTBEAT_STALE_AFTER: Duration = Duration::from_secs(15);
const PLATFORM_HEARTBEAT_WAKE_GRACE: Duration = Duration::from_secs(6);

#[cfg(feature = "native-anyconnect")]
const BACKEND: &str = "anyconnect-rs";
const OBSOLETE_CROSS_PROCESS_FILES: &[&str] = &[
    "session-handoff.json",
    "browser-request.json",
    "platform-vpn-state.json",
];
#[cfg(not(feature = "native-anyconnect"))]
const BACKEND: &str = "platform-orchestrator";

static ENGINE: OnceLock<Arc<SessionEngine>> = OnceLock::new();
static RUNTIME_LOGS: LazyLock<Arc<Mutex<RuntimeLogBuffer>>> =
    LazyLock::new(|| Arc::new(Mutex::new(RuntimeLogBuffer::default())));
static INSTALL_RUNTIME_LOG_LAYER: Once = Once::new();

pub fn shared_engine() -> Arc<SessionEngine> {
    ENGINE
        .get_or_init(|| Arc::new(SessionEngine::new()))
        .clone()
}

struct Inner {
    home: PathBuf,
    snapshot: SessionSnapshot,
    store: Option<ProfileStore>,
    preferences: Preferences,
    connected_at: Option<Instant>,
    dry_run: bool,
    generation: u64,
    platform_vpn_running: bool,
    platform_vpn_starting: bool,
    platform_start_sequence: u64,
    platform_vpn_intent_epoch: u64,
    platform_os_stop_epoch: u64,
    platform_os_stop_attempt_id: String,
    platform_os_stop_in_flight: bool,
    platform_start_attempt_id: String,
    platform_start_outcome: PlatformStartOutcome,
    platform_start_delivery_observed: bool,
    platform_extension_attached: bool,
    platform_stop_requested: bool,
    platform_extension_owner_pid: u32,
    platform_extension_owner_start_time: u64,
    platform_vpn_cleanup_complete: bool,
    platform_vpn_issuer_lease: Option<PlatformVpnOwnerLease>,
    platform_vpn_extension_lease: Option<PlatformVpnOwnerLease>,
    platform_watchdog_cleanup_recoverable: bool,
    platform_session_handoff: Option<SessionHandoff>,
    platform_browser_request: Option<BrowserOpenRequest>,
    platform_browser_request_sequence: u64,
    last_platform_browser_request_id: String,
    /// Revisions are lane-local. Never let a UI publish revision mask a newer
    /// Extension heartbeat (or vice versa).
    platform_local_state_updated_at: u128,
    platform_remote_state_updated_at: u128,
    platform_remote_state_seen_at: Option<Instant>,
    platform_remote_stale_since: Option<Instant>,
    last_vpn_options: VpnOptions,
    logs: RecordedLogBuffer,
    platform_diagnostics: Vec<DiagnosticEntry>,
    traffic_history: VecDeque<TrafficSample>,
    last_sampled_rx: u64,
    last_sampled_tx: u64,
    last_sampled_at: Option<Instant>,
    #[cfg(feature = "native-anyconnect")]
    pending_native: Option<PendingNativeSession>,
    #[cfg(feature = "native-anyconnect")]
    running_native: Option<RunningNativeSession>,
}

pub struct SessionEngine {
    inner: Mutex<Inner>,
    platform_ipc: Mutex<Option<Arc<PlatformIpc>>>,
    lifecycle_tx: watch::Sender<ConnectionLifecycle>,
    platform_start_tx: watch::Sender<PlatformStartEvent>,
    revisions_tx: watch::Sender<RuntimeRevisions>,
    auth: Arc<AuthInteraction>,
}

#[derive(Debug, Clone, Copy)]
pub struct PlatformSharedMemoryFds {
    pub ashmem_fd: i32,
    pub notification_fd: i32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct PlatformStartEvent {
    attempt_id: String,
    outcome: PlatformStartOutcome,
    delivery_observed: bool,
    extension_attached: bool,
    cleanup_complete: bool,
    error: Option<String>,
}

impl SessionEngine {
    pub fn new() -> Self {
        install_runtime_log_layer();
        let (lifecycle_tx, _) = watch::channel(ConnectionLifecycle::Disconnected);
        let (platform_start_tx, _) = watch::channel(PlatformStartEvent::default());
        let initial_revisions = RuntimeRevisions {
            revision: 1,
            config: 1,
            status: 1,
            profiles: 1,
            statistics: 1,
            logs: 1,
            about: 1,
        };
        let (revisions_tx, _) = watch::channel(initial_revisions);
        let auth_revisions_tx = revisions_tx.clone();
        let auth = AuthInteraction::with_on_change(Arc::new(move || {
            auth_revisions_tx.send_modify(|rev| {
                rev.revision = rev.revision.saturating_add(1);
                rev.status = rev.status.saturating_add(1);
            });
        }));
        Self {
            inner: Mutex::new(Inner {
                home: PathBuf::from("."),
                snapshot: seed_snapshot(),
                store: None,
                preferences: Preferences::default(),
                connected_at: None,
                dry_run: false,
                generation: 0,
                platform_vpn_running: false,
                platform_vpn_starting: false,
                platform_start_sequence: 0,
                platform_vpn_intent_epoch: 0,
                platform_os_stop_epoch: 0,
                platform_os_stop_attempt_id: String::new(),
                platform_os_stop_in_flight: false,
                platform_start_attempt_id: String::new(),
                platform_start_outcome: PlatformStartOutcome::Idle,
                platform_start_delivery_observed: false,
                platform_extension_attached: false,
                platform_stop_requested: false,
                platform_extension_owner_pid: 0,
                platform_extension_owner_start_time: 0,
                platform_vpn_cleanup_complete: false,
                platform_vpn_issuer_lease: None,
                platform_vpn_extension_lease: None,
                platform_watchdog_cleanup_recoverable: false,
                platform_session_handoff: None,
                platform_browser_request: None,
                platform_browser_request_sequence: 0,
                last_platform_browser_request_id: String::new(),
                platform_local_state_updated_at: 0,
                platform_remote_state_updated_at: 0,
                platform_remote_state_seen_at: None,
                platform_remote_stale_since: None,
                last_vpn_options: VpnOptions::default(),
                logs: RecordedLogBuffer::new("."),
                platform_diagnostics: Vec::new(),
                traffic_history: VecDeque::with_capacity(MAX_TRAFFIC_HISTORY),
                last_sampled_rx: 0,
                last_sampled_tx: 0,
                last_sampled_at: None,
                #[cfg(feature = "native-anyconnect")]
                pending_native: None,
                #[cfg(feature = "native-anyconnect")]
                running_native: None,
            }),
            platform_ipc: Mutex::new(None),
            lifecycle_tx,
            platform_start_tx,
            revisions_tx,
            auth,
        }
    }
}

impl SessionEngine {
    pub(super) fn bump_revisions(&self, mutate: impl FnOnce(&mut RuntimeRevisions)) {
        self.revisions_tx.send_modify(|rev| {
            rev.revision = rev.revision.saturating_add(1);
            mutate(rev);
        });
    }

    pub fn runtime_revisions(&self) -> RuntimeRevisions {
        *self.revisions_tx.borrow()
    }

    pub fn subscribe_runtime_revisions(&self) -> watch::Receiver<RuntimeRevisions> {
        self.revisions_tx.subscribe()
    }

    pub async fn wait_for_runtime_revision(&self, after: u64) -> RuntimeRevisions {
        let mut rev_rx = self.revisions_tx.subscribe();
        let current = *rev_rx.borrow();
        if current.revision > after {
            return current;
        }
        while rev_rx.changed().await.is_ok() {
            let next = *rev_rx.borrow();
            if next.revision > after {
                return next;
            }
        }
        let last = *rev_rx.borrow();
        last
    }

    pub fn traffic_history(&self) -> CoreResult<Vec<TrafficSample>> {
        let inner = self.lock()?;
        Ok(inner.traffic_history.iter().copied().collect())
    }

    pub fn record_traffic_sample(&self) -> CoreResult<Vec<TrafficSample>> {
        let mut inner = self.lock()?;
        self.sync_platform_locked(&mut inner);
        self.refresh_stats_locked(&mut inner);
        if !inner.snapshot.lifecycle.is_tunnel_live() {
            if !inner.traffic_history.is_empty() {
                inner.traffic_history.clear();
                inner.last_sampled_rx = 0;
                inner.last_sampled_tx = 0;
                inner.last_sampled_at = None;
                self.bump_revisions(|rev| rev.statistics = rev.statistics.saturating_add(1));
            }
            return Ok(Vec::new());
        }
        if !inner.snapshot.lifecycle.is_active() {
            return Ok(inner.traffic_history.iter().copied().collect());
        }
        let now = Instant::now();
        let rx = inner.snapshot.stats.bytes_received;
        let tx = inner.snapshot.stats.bytes_sent;
        let sample = if let Some(prev_at) = inner.last_sampled_at {
            let elapsed_ms = now.duration_since(prev_at).as_millis().max(1) as u64;
            let drx = rx.saturating_sub(inner.last_sampled_rx);
            let dtx = tx.saturating_sub(inner.last_sampled_tx);
            TrafficSample {
                rx_bytes_per_sec: drx.saturating_mul(1000) / elapsed_ms,
                tx_bytes_per_sec: dtx.saturating_mul(1000) / elapsed_ms,
            }
        } else {
            TrafficSample::default()
        };
        inner.last_sampled_rx = rx;
        inner.last_sampled_tx = tx;
        inner.last_sampled_at = Some(now);
        if inner.traffic_history.len() >= MAX_TRAFFIC_HISTORY {
            inner.traffic_history.pop_front();
        }
        inner.traffic_history.push_back(sample);
        self.bump_revisions(|rev| rev.statistics = rev.statistics.saturating_add(1));
        Ok(inner.traffic_history.iter().copied().collect())
    }

    pub fn platform_status_meta(&self) -> CoreResult<(String, bool, bool)> {
        let inner = self.lock()?;
        Ok((
            inner.platform_start_attempt_id.clone(),
            inner.platform_vpn_starting || inner.platform_os_stop_in_flight,
            inner.dry_run,
        ))
    }

    fn set_lifecycle_locked(
        &self,
        inner: &mut Inner,
        lifecycle: ConnectionLifecycle,
        error: Option<String>,
    ) {
        if !lifecycle.is_tunnel_live() {
            inner.traffic_history.clear();
            inner.last_sampled_rx = 0;
            inner.last_sampled_tx = 0;
            inner.last_sampled_at = None;
        }
        inner.snapshot.lifecycle = lifecycle;
        inner.snapshot.last_error = error;
        let _ = self.lifecycle_tx.send(lifecycle);
        self.bump_revisions(|rev| {
            rev.status = rev.status.saturating_add(1);
            rev.statistics = rev.statistics.saturating_add(1);
        });
    }

    fn push_diag_locked(&self, inner: &mut Inner, level: &str, message: impl Into<String>) {
        inner.logs.push(DiagnosticEntry {
            level: level.to_owned(),
            message: message.into(),
            timestamp: now_timestamp(),
        });
        if inner.logs.enabled() {
            inner.snapshot.diagnostics = merged_logs(&inner.logs);
            self.bump_revisions(|rev| {
                rev.logs = rev.logs.saturating_add(1);
            });
        }
    }

    fn persist_preferences_locked(&self, inner: &Inner) -> CoreResult<()> {
        let Some(store) = inner.store.as_ref() else {
            return Ok(());
        };
        let mut preferences = inner.preferences.clone();
        preferences.active_connection_id = inner.snapshot.active_connection_id.clone();
        store.save_preferences(&preferences)
    }

    fn lock(&self) -> CoreResult<std::sync::MutexGuard<'_, Inner>> {
        self.inner
            .lock()
            .map_err(|_| CoreError::msg("session engine lock poisoned"))
    }
}

fn platform_ipc_error(error: PlatformIpcError) -> CoreError {
    CoreError::msg(error.to_string())
}

impl Default for SessionEngine {
    fn default() -> Self {
        Self::new()
    }
}

struct PreparedConnect {
    network: NetworkSnapshot,
    options: VpnOptions,
    downloaded_server_profile: Option<Vec<u8>>,
    #[cfg(feature = "native-anyconnect")]
    pending: Option<PendingNativeSession>,
}

fn sanitized_want_options(options: &VpnOptions) -> VpnOptions {
    VpnOptions {
        addresses: options.addresses.clone(),
        routes: options.routes.clone(),
        excluded_routes: options.excluded_routes.clone(),
        dns_addresses: options.dns_addresses.clone(),
        search_domains: options.search_domains.clone(),
        mtu: options.mtu,
        allow_bypass: options.allow_bypass,
        allow_local_lan: options.allow_local_lan,
        force_global: options.force_global,
        trusted_applications: options.trusted_applications.clone(),
        blocked_applications: options.blocked_applications.clone(),
        ..VpnOptions::default()
    }
}

fn remove_obsolete_cross_process_files(home: &std::path::Path) -> CoreResult<()> {
    for file_name in OBSOLETE_CROSS_PROCESS_FILES {
        let path = home.join(file_name);
        match std::fs::remove_file(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(CoreError::msg(format!(
                    "remove obsolete cross-process file {}: {error}",
                    path.display()
                )));
            }
        }
    }
    Ok(())
}

fn consume_platform_browser_request_locked(
    inner: &mut Inner,
    request: Option<BrowserOpenRequest>,
) -> Option<BrowserOpenRequest> {
    let request = request.filter(|request| {
        request.is_valid_for(&inner.platform_start_attempt_id)
            && request.request_id != inner.last_platform_browser_request_id
    })?;
    inner.last_platform_browser_request_id = request.request_id.clone();
    Some(request)
}

fn acknowledge_platform_browser_request_locked(inner: &mut Inner, ack: Option<&str>) -> bool {
    let acknowledged = ack.is_some_and(|ack| {
        inner
            .platform_browser_request
            .as_ref()
            .is_some_and(|request| request.request_id == ack)
    });
    if acknowledged {
        inner.platform_browser_request = None;
    }
    acknowledged
}

fn seed_snapshot() -> SessionSnapshot {
    // Pre-home bootstrap only. Real selection is restored in configure_home
    // from preferences.json; do not hard-pin demo-hq here or a restart will
    // re-select the mock profile even after the user chose something else.
    SessionSnapshot {
        lifecycle: ConnectionLifecycle::Disconnected,
        active_connection_id: None,
        connections: Vec::new(),
        stats: SessionStats::default(),
        network: NetworkSnapshot::default(),
        last_error: None,
        disconnect_reason: DisconnectReason::None,
        diagnostics: Vec::new(),
        app_version: APP_VERSION.to_owned(),
        sdk_ready: cfg!(feature = "native-anyconnect"),
        anyconnect_version: {
            #[cfg(feature = "native-anyconnect")]
            {
                Some(anyconnect::version())
            }
            #[cfg(not(feature = "native-anyconnect"))]
            {
                None
            }
        },
        backend: BACKEND.to_owned(),
        pending_auth: None,
    }
}

fn now_timestamp() -> String {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
        .to_string()
}

fn write_last_error(home: &std::path::Path, message: &str) -> CoreResult<()> {
    let path = home.join("last-connect-error.txt");
    let content = format!(
        "{}\n{}\n",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        message
    );
    crate::private_fs::write_atomic_private(&path, content.as_bytes())
}

fn cleanup_unreferenced_profile_files(inner: &Inner, removed: &ConnectionProfile) {
    let cert_root = inner.home.join("certs");
    let candidates = [
        removed.certificate.as_str(),
        removed.private_key.as_str(),
        removed.secondary_certificate.as_str(),
        removed.secondary_private_key.as_str(),
        removed.ca_certificate.as_str(),
    ];
    for candidate in candidates {
        let candidate = candidate.trim();
        if candidate.is_empty() {
            continue;
        }
        let path = std::path::Path::new(candidate);
        if path.parent() != Some(cert_root.as_path())
            || profile_path_is_referenced(&inner.snapshot.connections, candidate)
        {
            continue;
        }
        let _ = std::fs::remove_file(path);
    }
}

fn profile_path_is_referenced(profiles: &[ConnectionProfile], candidate: &str) -> bool {
    profiles.iter().any(|profile| {
        [
            profile.certificate.as_str(),
            profile.private_key.as_str(),
            profile.secondary_certificate.as_str(),
            profile.secondary_private_key.as_str(),
            profile.ca_certificate.as_str(),
        ]
        .contains(&candidate)
    })
}

#[cfg(test)]
mod tests;
