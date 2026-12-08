use std::path::Path;

const ENTRY_ABILITY: &str =
    include_str!("../../../entry/src/main/ets/entryability/EntryAbility.ets");
const TUNNEL_ABILITY: &str =
    include_str!("../../../entry/src/main/ets/vpnability/HOpenConnectVpnExtensionAbility.ets");
const INDEX_PAGE: &str = include_str!("../../../entry/src/main/ets/pages/Index.ets");
const HOST_SERVICES: &str = include_str!("../../../entry/src/main/ets/host/HOpenHostServices.ets");
const PLATFORM_IDENTITY: &str =
    include_str!("../../../entry/src/main/ets/common/PlatformIdentity.ets");
const PACKAGE_MANIFEST: &str = include_str!("../../../oh-package.json5");
const BASE_STRINGS: &str =
    include_str!("../../../entry/src/main/resources/base/element/string.json");
const APP_SANITIZE: &str = include_str!("../../hopenconnect_app/src/sanitize.rs");
const APP_OBSERVATION: &str = include_str!("../../hopenconnect_app/src/observation.rs");
const UI_LIB: &str = include_str!("../src/lib.rs");
const WEB_AUTH: &str = include_str!("../src/web_auth.rs");
const WEB_AUTH_SESSION: &str = include_str!("../../../entry/src/main/ets/host/WebAuthSession.ets");

const NSH_HOME_PAGE: &str = include_str!("../../../ui/rust/src/pages/home.rs");
const NSH_PROFILES_PAGE: &str = include_str!("../../../ui/rust/src/pages/profiles.rs");
const NSH_EDITOR_PAGE: &str = include_str!("../../../ui/rust/src/pages/profile_editor.rs");
const NSH_CHALLENGE_PAGE: &str = include_str!("../../../ui/rust/src/pages/auth_challenge.rs");
const NSH_STATS_PAGE: &str = include_str!("../../../ui/rust/src/pages/statistics.rs");
const NSH_LOGS_PAGE: &str = include_str!("../../../ui/rust/src/pages/logs.rs");
const NSH_SETTINGS_PAGE: &str = include_str!("../../../ui/rust/src/pages/settings.rs");
const NSH_DESKTOP_NAV: &str = include_str!("../../../ui/rust/src/desktop_nav.rs");
const NSH_APP_SHELL: &str = include_str!("../../../ui/rust/src/app.rs");

fn contains_vpn_word(source: &str) -> bool {
    source
        .split(|character: char| !character.is_ascii_alphanumeric())
        .any(|word| word.eq_ignore_ascii_case("vpn"))
}

/// Checks double-quoted string literals inside Rust UI source so internal
/// command IDs (`"vpn.connect"`) or enum wire values (`"onVpnDns"`) do not
/// false-positive while user-facing copy is strictly audited.
fn contains_vpn_word_in_user_copy(source: &str) -> bool {
    let mut in_quote = false;
    let mut escaped = false;
    let mut current = String::new();
    for ch in source.chars() {
        if in_quote {
            if escaped {
                current.push(ch);
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_quote = false;
                let trimmed = current.trim();
                let is_internal_id = trimmed.starts_with("vpn.") || trimmed == "onVpnDns";
                if !is_internal_id && contains_vpn_word(trimmed) {
                    return true;
                }
                current.clear();
            } else {
                current.push(ch);
            }
        } else if ch == '"' {
            in_quote = true;
            current.clear();
        }
    }
    false
}

#[test]
fn startup_opens_the_nsh_surface_without_a_privacy_gate() {
    let removed_gate = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../entry/src/main/ets/common/PrivacyConsent.ets");

    assert!(!removed_gate.exists());
    assert!(INDEX_PAGE.contains("NshSurface"));
    assert!(INDEX_PAGE.contains("ContentSlot(this.surface.content)"));
    assert!(!INDEX_PAGE.contains("PrivacyConsent"));
    assert!(!INDEX_PAGE.contains("privacyAccepted"));
    assert!(!INDEX_PAGE.contains("agreeAndContinue"));
    assert!(!INDEX_PAGE.contains("declineAndExit"));
    assert!(!INDEX_PAGE.contains("grantPrivacyConsent"));
    assert!(!INDEX_PAGE.contains("hasPrivacyConsent"));
}

#[test]
fn platform_identity_is_configured_without_consent_state() {
    assert!(PLATFORM_IDENTITY.contains("export function configureNativePlatformIdentity("));
    assert!(PLATFORM_IDENTITY.contains("deviceInfo.ODID"));
    assert_eq!(PLATFORM_IDENTITY.matches("    deviceInfo.ODID,").count(), 1);
    assert!(!PLATFORM_IDENTITY.contains("PrivacyConsent"));
    assert!(!PLATFORM_IDENTITY.contains("hasPrivacyConsent"));
    assert!(!PLATFORM_IDENTITY.contains("IfConsented"));

    for startup_source in [ENTRY_ABILITY, TUNNEL_ABILITY] {
        assert!(startup_source.contains("configureNativePlatformIdentity(this.context"));
        assert!(!startup_source.contains("IfConsented"));
        assert!(!startup_source.contains("privacy policy consent is required"));
    }
}

#[test]
fn user_visible_copy_does_not_contain_the_vpn_term() {
    for (name, source) in [
        ("ArkUI entry page", INDEX_PAGE),
        ("package description", PACKAGE_MANIFEST),
        ("base string resources", BASE_STRINGS),
    ] {
        assert!(!contains_vpn_word(source), "{name} contains the VPN term");
    }

    for (name, source) in [
        ("Home page", NSH_HOME_PAGE),
        ("Profiles page", NSH_PROFILES_PAGE),
        ("Profile editor page", NSH_EDITOR_PAGE),
        ("Auth challenge page", NSH_CHALLENGE_PAGE),
        ("Statistics page", NSH_STATS_PAGE),
        ("Logs page", NSH_LOGS_PAGE),
        ("Settings/About/Privacy page", NSH_SETTINGS_PAGE),
        ("Desktop navigation", NSH_DESKTOP_NAV),
        ("App shell", NSH_APP_SHELL),
    ] {
        assert!(
            !contains_vpn_word_in_user_copy(source),
            "{name} contains the VPN term in user-visible copy"
        );
    }
}

#[test]
fn dynamic_text_is_sanitized_at_the_application_observation_boundary() {
    assert!(APP_SANITIZE.contains("pub fn sanitize_display_text"));
    assert!(APP_SANITIZE.contains("normalized.match_indices(\"vpn\")"));
    assert!(APP_OBSERVATION.contains("sanitize_auth_challenge"));
    assert!(APP_OBSERVATION.contains("sanitize_diagnostic_entry"));
    assert!(APP_OBSERVATION.contains("sanitize_optional"));
}

#[test]
fn interactive_sso_uses_web_auth_session_and_browser_bridge() {
    assert!(WEB_AUTH.contains("set_external_browser_handler"));
    assert!(UI_LIB.contains("register_external_browser_handler"));
    assert!(WEB_AUTH_SESSION.contains("export class WebAuthSession"));
    assert!(HOST_SERVICES.contains("WebAuthSession"));
    assert!(HOST_SERVICES.contains("registerExternalBrowserHandler"));
    assert!(INDEX_PAGE.contains("this.surface.runApp()"));
    assert!(!INDEX_PAGE.contains("hopenconnect.bundle.nshc"));
}

#[test]
fn app_home_enables_native_openconnect_progress_logging_in_both_processes() {
    assert_eq!(UI_LIB.matches("set_var(\"HANYCONNECT_HOME\"").count(), 2);
}
