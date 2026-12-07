use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ConnectionLifecycle {
    #[default]
    Disconnected,
    Connecting,
    Authenticating,
    Establishing,
    Connected,
    Reconnecting,
    Disconnecting,
    Failed,
}

impl ConnectionLifecycle {
    pub fn is_busy(self) -> bool {
        matches!(
            self,
            Self::Connecting
                | Self::Authenticating
                | Self::Establishing
                | Self::Reconnecting
                | Self::Disconnecting
        )
    }

    pub fn is_connected(self) -> bool {
        self == Self::Connected
    }

    pub fn is_reconnecting(self) -> bool {
        self == Self::Reconnecting
    }

    pub fn is_tunnel_live(self) -> bool {
        matches!(self, Self::Connected | Self::Reconnecting)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum DisconnectReason {
    #[default]
    None,
    User,
    NetworkLost,
    VpnRevoked,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ProtocolKind {
    #[default]
    AnyConnect,
    Ssl,
    Ipsec,
    Juniper,
    GlobalProtect,
    Pulse,
    F5,
    Fortinet,
    Array,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AuthMethod {
    #[default]
    Password,
    Certificate,
    PasswordAndCertificate,
    Saml,
}

impl AuthMethod {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Password => "password",
            Self::Certificate => "certificate",
            Self::PasswordAndCertificate => "passwordAndCertificate",
            Self::Saml => "saml",
        }
    }

    pub fn from_str_value(s: &str) -> Self {
        match s {
            "certificate" => Self::Certificate,
            "passwordAndCertificate" => Self::PasswordAndCertificate,
            "saml" => Self::Saml,
            _ => Self::Password,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SoftwareToken {
    #[default]
    Disabled,
    SecurId,
    Totp,
}

impl SoftwareToken {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Disabled => "disabled",
            Self::SecurId => "securId",
            Self::Totp => "totp",
        }
    }

    pub fn from_str_value(s: &str) -> Self {
        match s {
            "totp" => Self::Totp,
            "securId" => Self::SecurId,
            _ => Self::Disabled,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SplitTunnelMode {
    #[default]
    Auto,
    OnVpnDns,
    OnUplinkDns,
}

impl SplitTunnelMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::OnVpnDns => "onVpnDns",
            Self::OnUplinkDns => "onUplinkDns",
        }
    }

    pub fn from_str_value(s: &str) -> Self {
        match s {
            "onVpnDns" => Self::OnVpnDns,
            "onUplinkDns" => Self::OnUplinkDns,
            _ => Self::Auto,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum LanguagePreference {
    #[default]
    #[serde(rename = "system")]
    System,
    #[serde(rename = "zh-CN")]
    ZhCn,
    #[serde(rename = "en")]
    En,
}

impl LanguagePreference {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::ZhCn => "zh-CN",
            Self::En => "en",
        }
    }

    pub fn from_str_value(s: &str) -> Self {
        match s {
            "zh-CN" => Self::ZhCn,
            "en" => Self::En,
            _ => Self::System,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemePreference {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub fn from_str_value(s: &str) -> Self {
        match s {
            "light" => Self::Light,
            "dark" => Self::Dark,
            _ => Self::System,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_reported_os() -> String {
    "OpenHarmony".to_owned()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectionProfile {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub server: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub protocol: ProtocolKind,
    #[serde(default)]
    pub auth_method: AuthMethod,
    #[serde(default)]
    pub certificate: String,
    #[serde(default)]
    pub private_key: String,
    #[serde(default)]
    pub secondary_certificate: String,
    #[serde(default)]
    pub secondary_private_key: String,
    #[serde(default)]
    pub ca_certificate: String,
    #[serde(default)]
    pub key_password: String,
    #[serde(default)]
    pub secondary_key_password: String,
    #[serde(default)]
    pub http_proxy: String,
    #[serde(default)]
    pub server_cert_hash: String,
    #[serde(default)]
    pub backup_servers: String,
    #[serde(default = "default_true")]
    pub strict_certificate_trust: bool,
    #[serde(default = "default_true")]
    pub block_untrusted_servers: bool,
    #[serde(default)]
    pub allow_local_lan: bool,
    #[serde(default)]
    pub force_global: bool,
    #[serde(default)]
    pub split_tunnel_mode: SplitTunnelMode,
    #[serde(default)]
    pub split_tunnel_networks: String,
    #[serde(default)]
    pub connect_on_demand: bool,
    #[serde(default)]
    pub external_browser_auth: bool,
    #[serde(default)]
    pub fips_mode: bool,
    #[serde(default)]
    pub allow_insecure_crypto: bool,
    #[serde(default = "default_true")]
    pub use_dtls: bool,
    #[serde(default = "default_reported_os")]
    pub reported_os: String,
    #[serde(default)]
    pub user_agent: String,
    #[serde(default)]
    pub client_version: String,
    #[serde(default)]
    pub sni: String,
    #[serde(default)]
    pub require_pfs: bool,
    #[serde(default)]
    pub disable_xml_post: bool,
    #[serde(default)]
    pub dpd_seconds: u32,
    #[serde(default)]
    pub software_token: SoftwareToken,
    #[serde(default)]
    pub token_string: String,
    #[serde(default)]
    pub csd_wrapper: String,
    #[serde(default)]
    pub trusted_applications: String,
    #[serde(default)]
    pub blocked_applications: String,
    #[serde(default)]
    pub mtu: u32,
    #[serde(default)]
    pub favorite: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub managed_by_server: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub managed_entry_key: Option<String>,
}

impl Default for ConnectionProfile {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            server: String::new(),
            group: String::new(),
            username: String::new(),
            password: String::new(),
            protocol: ProtocolKind::AnyConnect,
            auth_method: AuthMethod::Password,
            certificate: String::new(),
            private_key: String::new(),
            secondary_certificate: String::new(),
            secondary_private_key: String::new(),
            ca_certificate: String::new(),
            key_password: String::new(),
            secondary_key_password: String::new(),
            http_proxy: String::new(),
            server_cert_hash: String::new(),
            backup_servers: String::new(),
            strict_certificate_trust: true,
            block_untrusted_servers: true,
            allow_local_lan: false,
            force_global: false,
            split_tunnel_mode: SplitTunnelMode::Auto,
            split_tunnel_networks: String::new(),
            connect_on_demand: false,
            external_browser_auth: false,
            fips_mode: false,
            allow_insecure_crypto: false,
            use_dtls: true,
            reported_os: default_reported_os(),
            user_agent: String::new(),
            client_version: String::new(),
            sni: String::new(),
            require_pfs: false,
            disable_xml_post: false,
            dpd_seconds: 0,
            software_token: SoftwareToken::Disabled,
            token_string: String::new(),
            csd_wrapper: String::new(),
            trusted_applications: String::new(),
            blocked_applications: String::new(),
            mtu: 0,
            favorite: false,
            managed_by_server: None,
            managed_entry_key: None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionStats {
    #[serde(default)]
    pub bytes_sent: u64,
    #[serde(default)]
    pub bytes_received: u64,
    #[serde(default)]
    pub packets_sent: u64,
    #[serde(default)]
    pub packets_received: u64,
    #[serde(default)]
    pub connected_seconds: u64,
    #[serde(default)]
    pub assigned_ip: String,
    #[serde(default)]
    pub gateway: String,
    #[serde(default)]
    pub mtu: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NetworkSnapshot {
    #[serde(default)]
    pub address: Option<String>,
    #[serde(default)]
    pub netmask: Option<String>,
    #[serde(default)]
    pub address_v6: Option<String>,
    #[serde(default)]
    pub netmask_v6: Option<String>,
    #[serde(default)]
    pub gateway: Option<String>,
    #[serde(default)]
    pub dns: Vec<String>,
    #[serde(default)]
    pub mtu: u32,
    #[serde(default)]
    pub routes: Vec<String>,
    #[serde(default)]
    pub split_excludes: Vec<String>,
    #[serde(default)]
    pub domain: Option<String>,
    #[serde(default)]
    pub split_dns: Vec<String>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrafficSample {
    #[serde(default)]
    pub rx_bytes_per_sec: f64,
    #[serde(default)]
    pub tx_bytes_per_sec: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthFieldKey {
    #[serde(default)]
    pub form_id: Option<String>,
    #[serde(default)]
    pub option_index: u32,
    #[serde(default)]
    pub option_digest: String,
}

impl AuthFieldKey {
    pub fn key_string(&self) -> String {
        format!(
            "{}:{}:{}",
            self.form_id.as_deref().unwrap_or(""),
            self.option_index,
            self.option_digest
        )
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthFieldChoice {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AuthFieldKind {
    #[default]
    Text,
    Password,
    Select,
    Token,
    Hidden,
    #[serde(other)]
    Unknown,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthField {
    #[serde(default)]
    pub key: AuthFieldKey,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub kind: AuthFieldKind,
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub choices: Vec<AuthFieldChoice>,
    #[serde(default)]
    pub auth_group: bool,
    #[serde(default)]
    pub second_auth: bool,
    #[serde(default)]
    pub required: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthChallenge {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub round: u32,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub form_id: Option<String>,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub fields: Vec<AuthField>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthFieldValue {
    pub key: AuthFieldKey,
    pub value: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthGroupDiscovery {
    #[serde(default)]
    pub selected: Option<String>,
    #[serde(default)]
    pub groups: Vec<AuthFieldChoice>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticEntry {
    #[serde(default)]
    pub level: String,
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub timestamp: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogArchiveSummary {
    #[serde(default)]
    pub file_name: String,
    #[serde(default)]
    pub date: String,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default)]
    pub updated_at: String,
    #[serde(default)]
    pub active: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogRecordingStatus {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub active_file: Option<String>,
    #[serde(default)]
    pub archives: Vec<LogArchiveSummary>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RuntimeDomain {
    Config,
    Status,
    Profiles,
    Statistics,
    Logs,
    About,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfigDomainData {
    #[serde(default)]
    pub active_connection_id: Option<String>,
    #[serde(default)]
    pub language: LanguagePreference,
    #[serde(default)]
    pub theme: ThemePreference,
    #[serde(default = "default_locale")]
    pub system_locale: String,
    #[serde(default = "default_color_mode")]
    pub system_color_mode: i32,
    #[serde(default)]
    pub sdk_ready: bool,
    #[serde(default)]
    pub backend: String,
}

fn default_locale() -> String {
    "zh-CN".to_owned()
}

fn default_color_mode() -> i32 {
    1
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusDomainData {
    #[serde(default)]
    pub lifecycle: ConnectionLifecycle,
    #[serde(default)]
    pub vpn_session_id: String,
    #[serde(default)]
    pub last_error: Option<String>,
    #[serde(default)]
    pub disconnect_reason: DisconnectReason,
    #[serde(default)]
    pub sdk_ready: bool,
    #[serde(default)]
    pub backend: String,
    #[serde(default)]
    pub pending_auth: Option<AuthChallenge>,
    #[serde(default)]
    pub operation_pending: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProfilesDomainData {
    #[serde(default)]
    pub active_connection_id: Option<String>,
    #[serde(default)]
    pub profiles: Vec<ConnectionProfile>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatisticsDomainData {
    #[serde(default)]
    pub lifecycle: ConnectionLifecycle,
    #[serde(default)]
    pub stats: SessionStats,
    #[serde(default)]
    pub network: NetworkSnapshot,
    #[serde(default)]
    pub traffic_history: Vec<TrafficSample>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogsDomainData {
    #[serde(default)]
    pub entries: Vec<DiagnosticEntry>,
    #[serde(default)]
    pub recording: LogRecordingStatus,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AboutDomainData {
    #[serde(default = "default_version")]
    pub app_version: String,
    #[serde(default)]
    pub openconnect_version: Option<String>,
    #[serde(default)]
    pub backend: String,
    #[serde(default)]
    pub sdk_ready: bool,
}

fn default_version() -> String {
    "2.0.1".to_owned()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreferencesSnapshot {
    #[serde(default)]
    pub language: LanguagePreference,
    #[serde(default)]
    pub theme: ThemePreference,
    #[serde(default = "default_locale")]
    pub system_locale: String,
    #[serde(default = "default_color_mode")]
    pub system_color_mode: i32,
}

impl Default for PreferencesSnapshot {
    fn default() -> Self {
        Self {
            language: LanguagePreference::System,
            theme: ThemePreference::System,
            system_locale: default_locale(),
            system_color_mode: default_color_mode(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitialDomains {
    #[serde(default)]
    pub config: Option<ConfigDomainData>,
    #[serde(default)]
    pub status: Option<StatusDomainData>,
    #[serde(default)]
    pub profiles: Option<ProfilesDomainData>,
    #[serde(default)]
    pub statistics: Option<StatisticsDomainData>,
    #[serde(default)]
    pub logs: Option<LogsDomainData>,
    #[serde(default)]
    pub about: Option<AboutDomainData>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchParams {
    #[serde(default)]
    pub preferences: Option<PreferencesSnapshot>,
    #[serde(default)]
    pub device_type: Option<String>,
    #[serde(default)]
    pub can_scan_qr: Option<bool>,
    #[serde(default)]
    pub can_generate_qr: Option<bool>,
    #[serde(default)]
    pub initial_domains: Option<InitialDomains>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainRevision {
    pub domain: RuntimeDomain,
    pub revision: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StateChanged {
    #[serde(default)]
    pub generation: u64,
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub changes: Vec<DomainRevision>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StateBarrier {
    #[serde(default)]
    pub generation: u64,
    #[serde(default)]
    pub required: Vec<DomainRevision>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DomainProjection {
    #[serde(default)]
    pub generation: u64,
    pub domain: RuntimeDomain,
    #[serde(default)]
    pub revision: u64,
    #[serde(default)]
    pub data: Value,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandResult {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub data: Option<Value>,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(default)]
    pub barrier: Option<StateBarrier>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QrImageData {
    pub source: String,
    pub png_base64: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncodedQrData {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub payload: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedQrData {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
}
