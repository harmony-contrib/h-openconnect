use std::sync::{Arc, Mutex};
use std::time::Duration;

use nsh_core::geometry::{Points, Size};
use nsh_core::platform::{Idiom, Locale, Os};
use nsh_engine::{EngineConfig, HostChannel};
use nsh_testing::Headless;
use serde_json::{Value, json};

#[derive(Debug, Clone)]
struct RecordedCommand {
    command: String,
    payload: Value,
}

#[derive(Debug)]
struct MockHostState {
    generation: u64,
    revision: u64,
    commands: Vec<RecordedCommand>,
    config: Value,
    status: Value,
    profiles: Value,
    statistics: Value,
    logs: Value,
    about: Value,
    preferences: Value,
    can_scan_qr: bool,
    can_generate_qr: bool,
    discovered_groups: Vec<Value>,
    qr_scan_result: Option<String>,
    qr_encoded_payload: String,
    exported_qr_count: usize,
}

impl Default for MockHostState {
    fn default() -> Self {
        let manual_profile = json!({
            "id": "p-hq",
            "name": "HQ Gateway",
            "server": "gw.example.com",
            "group": "Default",
            "username": "alice",
            "password": "secret",
            "protocol": "anyConnect",
            "authMethod": "password",
            "favorite": false,
            "fullTunnel": true,
            "managedByServer": null,
            "managedEntryKey": null
        });

        let server_managed_profile = json!({
            "id": "p-corp-backup",
            "name": "Corp Backup",
            "server": "backup.corp.example",
            "group": "",
            "username": "",
            "password": "",
            "protocol": "anyConnect",
            "authMethod": "password",
            "favorite": true,
            "fullTunnel": true,
            "managedByServer": "https://gw.example.com",
            "managedEntryKey": "gw.example.com|Corp Backup"
        });

        Self {
            generation: 1,
            revision: 1,
            commands: Vec::new(),
            config: json!({
                "activeConnectionId": "p-hq",
                "language": "zh-CN",
                "theme": "system",
                "systemLocale": "zh-CN",
                "systemColorMode": 1,
                "sdkReady": true,
                "backend": "openconnect"
            }),
            status: json!({
                "lifecycle": "disconnected",
                "vpnSessionId": "",
                "lastError": null,
                "disconnectReason": "none",
                "sdkReady": true,
                "backend": "openconnect",
                "pendingAuth": null,
                "operationPending": false
            }),
            profiles: json!({
                "activeConnectionId": "p-hq",
                "profiles": [manual_profile, server_managed_profile]
            }),
            statistics: json!({
                "lifecycle": "disconnected",
                "stats": {
                    "bytesSent": 0,
                    "bytesReceived": 0,
                    "packetsSent": 0,
                    "packetsReceived": 0,
                    "connectedSeconds": 0,
                    "assignedIp": "",
                    "gateway": "",
                    "mtu": 0
                },
                "network": {
                    "address": null,
                    "netmask": null,
                    "addressV6": null,
                    "netmaskV6": null,
                    "gateway": null,
                    "dns": [],
                    "mtu": 0,
                    "routes": [],
                    "splitExcludes": [],
                    "domain": null,
                    "splitDns": []
                },
                "trafficHistory": []
            }),
            logs: json!({
                "entries": [
                    {
                        "timestamp": "1733560000000",
                        "level": "info",
                        "message": "Session initialized cleanly"
                    },
                    {
                        "timestamp": "1733560005000",
                        "level": "warn",
                        "message": "DTLS probe retry scheduled"
                    }
                ],
                "recording": {
                    "enabled": true,
                    "activeFile": "hopenconnect-2026-12-07.log",
                    "archives": [
                        {
                            "fileName": "hopenconnect-2026-12-06.log",
                            "date": "2026-12-06",
                            "bytes": 4096,
                            "updatedAt": "2026-12-06 18:00:00",
                            "active": false
                        }
                    ]
                }
            }),
            about: json!({
                "appVersion": "2.1.0",
                "openconnectVersion": "9.12",
                "backend": "openconnect",
                "sdkReady": true
            }),
            preferences: json!({
                "language": "zh-CN",
                "theme": "system",
                "systemLocale": "zh-CN",
                "systemColorMode": 1
            }),
            can_scan_qr: true,
            can_generate_qr: true,
            discovered_groups: vec![
                json!({ "name": "Default", "label": "Default" }),
                json!({ "name": "Engineering", "label": "Engineering" }),
            ],
            qr_scan_result: Some("hopenconnect://profile?v=1&payload=mock".to_owned()),
            qr_encoded_payload: "hopenconnect://profile?v=1&payload=exported".to_owned(),
            exported_qr_count: 0,
        }
    }
}

impl MockHostState {
    fn launch_params(&self, device_type: &str) -> Value {
        json!({
            "preferences": self.preferences,
            "deviceType": device_type,
            "canScanQr": self.can_scan_qr,
            "canGenerateQr": self.can_generate_qr,
            "initialDomains": {
                "config": self.config,
                "status": self.status,
                "profiles": self.profiles,
                "about": self.about
            }
        })
    }

    fn domain_value(&self, domain: &str) -> Value {
        match domain {
            "config" => self.config.clone(),
            "status" => self.status.clone(),
            "profiles" => self.profiles.clone(),
            "statistics" => self.statistics.clone(),
            "logs" => self.logs.clone(),
            "about" => self.about.clone(),
            _ => Value::Null,
        }
    }
}

struct MockHost {
    channel: HostChannel,
    state: Arc<Mutex<MockHostState>>,
}

impl MockHost {
    fn new(device_type: &'static str) -> Self {
        let state = Arc::new(Mutex::new(MockHostState::default()));
        let channel = HostChannel::new();

        // Buffer initial `core.init` event just like HOpenHostServices.ets does before runApp().
        {
            let guard = state.lock().unwrap();
            channel
                .send("core.init", guard.launch_params(device_type))
                .expect("send core.init");
        }

        // Fallback `core.init` handler
        {
            let st = state.clone();
            channel.handle("core.init", move |call| {
                let payload = st.lock().unwrap().launch_params(device_type);
                call.resolve(payload);
            });
        }

        // `core.subscribe` -> returns StateChanged { generation, revision, changes }
        {
            let st = state.clone();
            channel.handle("core.subscribe", move |call| {
                let gen_id = call
                    .data()
                    .get("generation")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(1);
                let domains: Vec<String> = call
                    .data()
                    .get("domains")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .filter_map(|v| {
                                v.as_str()
                                    .or_else(|| v.get("domain").and_then(|d| d.as_str()))
                                    .map(str::to_owned)
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                let mut guard = st.lock().unwrap();
                guard.generation = gen_id;
                let rev = guard.revision;
                let changes: Vec<Value> = domains
                    .iter()
                    .map(|d| json!({ "domain": d, "revision": rev }))
                    .collect();
                call.resolve(json!({
                    "generation": gen_id,
                    "revision": rev,
                    "changes": changes
                }));
            });
        }

        // `core.query` -> returns DomainProjection { generation, domain, revision, data }
        {
            let st = state.clone();
            channel.handle("core.query", move |call| {
                let gen_id = call
                    .data()
                    .get("generation")
                    .and_then(|v| v.as_u64())
                    .unwrap_or(1);
                let domain = call
                    .data()
                    .get("domain")
                    .and_then(|v| v.as_str())
                    .unwrap_or("status")
                    .to_owned();
                let (rev, data) = {
                    let guard = st.lock().unwrap();
                    (guard.revision, guard.domain_value(&domain))
                };
                call.resolve(json!({
                    "generation": gen_id,
                    "domain": domain,
                    "revision": rev,
                    "data": data
                }));
            });
        }

        // `core.command` -> matches `{ id, command, payload }` -> returns CommandResult
        {
            let st = state.clone();
            let ch = channel.clone();
            channel.handle("core.command", move |call| {
                let req_id = call.data().get("id").and_then(|v| v.as_u64()).unwrap_or(1);
                let command = call
                    .data()
                    .get("command")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_owned();
                let payload = call.data().get("payload").cloned().unwrap_or(Value::Null);

                let (reply, emit_changed, emit_prefs) = {
                    let mut guard = st.lock().unwrap();
                    guard.commands.push(RecordedCommand {
                        command: command.clone(),
                        payload: payload.clone(),
                    });
                    let mut changed: Vec<&str> = Vec::new();
                    let mut prefs_push: Option<Value> = None;

                    let data = match command.as_str() {
                        "profiles.discoverGroups" => {
                            let groups = guard.discovered_groups.clone();
                            json!({
                                "selected": "Default",
                                "groups": groups
                            })
                        }
                        "profiles.encodeQr" => {
                            json!({
                                "name": "Corp Backup",
                                "payload": guard.qr_encoded_payload
                            })
                        }
                        "profiles.importQr" => {
                            guard.revision += 1;
                            changed.push("profiles");
                            json!({ "id": "p-qr", "name": "Scanned Branch" })
                        }
                        "profiles.select" => {
                            if let Some(id) = payload.get("id").and_then(|v| v.as_str()) {
                                guard.profiles["activeConnectionId"] = json!(id);
                                guard.config["activeConnectionId"] = json!(id);
                                guard.revision += 1;
                                changed.push("profiles");
                                changed.push("config");
                            }
                            Value::Null
                        }
                        "profiles.toggleFavorite" => {
                            let target_id = payload
                                .get("id")
                                .and_then(|v| v.as_str())
                                .unwrap_or_default()
                                .to_owned();
                            if let Some(arr) = guard.profiles["profiles"].as_array_mut() {
                                for p in arr {
                                    if p.get("id").and_then(|v| v.as_str()) == Some(&target_id) {
                                        let fav = p
                                            .get("favorite")
                                            .and_then(|v| v.as_bool())
                                            .unwrap_or(false);
                                        p["favorite"] = json!(!fav);
                                    }
                                }
                            }
                            guard.revision += 1;
                            changed.push("profiles");
                            Value::Null
                        }
                        "profiles.save" => {
                            guard.revision += 1;
                            changed.push("profiles");
                            json!({ "id": "p-new" })
                        }
                        "logs.setRecording" => {
                            let enabled = payload
                                .get("enabled")
                                .and_then(|v| v.as_bool())
                                .unwrap_or(false);
                            guard.logs["recording"]["enabled"] = json!(enabled);
                            guard.revision += 1;
                            changed.push("logs");
                            Value::Null
                        }
                        "logs.clear" => {
                            guard.logs["entries"] = json!([]);
                            guard.revision += 1;
                            changed.push("logs");
                            Value::Null
                        }
                        "preferences.set" => {
                            if let Some(lang) = payload.get("language").and_then(|v| v.as_str()) {
                                guard.preferences["language"] = json!(lang);
                                guard.config["language"] = json!(lang);
                            }
                            if let Some(theme) = payload.get("theme").and_then(|v| v.as_str()) {
                                guard.preferences["theme"] = json!(theme);
                                guard.config["theme"] = json!(theme);
                            }
                            guard.revision += 1;
                            changed.push("config");
                            prefs_push = Some(guard.preferences.clone());
                            Value::Null
                        }
                        _ => Value::Null,
                    };

                    let gen_id = guard.generation;
                    let rev = guard.revision;
                    let required: Vec<Value> = changed
                        .iter()
                        .map(|d| json!({ "domain": d, "revision": rev }))
                        .collect();
                    let barrier = if required.is_empty() {
                        Value::Null
                    } else {
                        json!({ "generation": gen_id, "required": required })
                    };
                    let reply = json!({
                        "id": req_id,
                        "ok": true,
                        "data": data,
                        "barrier": barrier
                    });
                    let change_event = if required.is_empty() {
                        None
                    } else {
                        Some(json!({
                            "generation": gen_id,
                            "revision": rev,
                            "changes": required
                        }))
                    };
                    (reply, change_event, prefs_push)
                };

                call.resolve(reply);
                if let Some(prefs) = emit_prefs {
                    let _ = ch.send("core.preferences", prefs);
                }
                if let Some(evt) = emit_changed {
                    let _ = ch.send("core.changed", evt);
                }
            });
        }

        // `platform.qr` -> matches QrService.QrImageResult { source, pngBase64 }
        channel.handle("platform.qr", move |call| {
            let b64 = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
            call.resolve(json!({
                "source": format!("data:image/png;base64,{b64}"),
                "pngBase64": b64
            }));
        });

        // `platform.exportQr`
        {
            let st = state.clone();
            channel.handle("platform.exportQr", move |call| {
                st.lock().unwrap().exported_qr_count += 1;
                call.resolve(json!({ "ok": true }));
            });
        }

        // `platform.scanQr` -> matches ScanQrResult { content }
        {
            let st = state.clone();
            channel.handle("platform.scanQr", move |call| {
                let content = st
                    .lock()
                    .unwrap()
                    .qr_scan_result
                    .clone()
                    .unwrap_or_default();
                call.resolve(json!({ "content": content }));
            });
        }

        channel.handle("platform.openUrl", move |call| {
            call.resolve(json!({ "ok": true }));
        });
        channel.handle("platform.exportLog", move |call| {
            call.resolve(json!({ "ok": true }));
        });
        channel.handle("platform.pickCertFile", move |call| {
            call.resolve(json!({ "path": "" }));
        });
        channel.handle("platform.syncAppearance", move |call| {
            call.resolve(json!({ "ok": true }));
        });

        Self { channel, state }
    }

    fn push_domains(&self, domains: &[&str], mutate: impl FnOnce(&mut MockHostState)) {
        let (gen_id, rev) = {
            let mut guard = self.state.lock().unwrap();
            mutate(&mut guard);
            guard.revision += 1;
            (guard.generation, guard.revision)
        };
        let changes: Vec<Value> = domains
            .iter()
            .map(|d| json!({ "domain": d, "revision": rev }))
            .collect();
        let _ = self.channel.send(
            "core.changed",
            json!({ "generation": gen_id, "revision": rev, "changes": changes }),
        );
    }

    fn commands(&self) -> Vec<RecordedCommand> {
        self.state.lock().unwrap().commands.clone()
    }
}

fn start_phone(host: &MockHost, locale: &str) -> Headless {
    let mut cfg = EngineConfig::new(hopenconnect_nsh::root());
    cfg.host = host.channel.clone();
    cfg.viewport = Size {
        width: Points(390.0),
        height: Points(844.0),
    };
    cfg.environment.os = Os::Android;
    cfg.environment.idiom = Idiom::Phone;
    cfg.environment.locale = Locale::parse(locale).unwrap_or(Locale::EN_US);
    Headless::start(cfg).expect("start phone headless app")
}

fn start_desktop(host: &MockHost, locale: &str) -> Headless {
    let mut cfg = EngineConfig::new(hopenconnect_nsh::root());
    cfg.host = host.channel.clone();
    cfg.viewport = Size {
        width: Points(1280.0),
        height: Points(800.0),
    };
    cfg.environment.os = Os::Linux;
    cfg.environment.idiom = Idiom::Desktop;
    cfg.environment.locale = Locale::parse(locale).unwrap_or(Locale::EN_US);
    Headless::start(cfg).expect("start desktop headless app")
}

fn contains_standalone_vpn(text: &str) -> bool {
    let bytes = text.as_bytes();
    let lower = text.to_ascii_lowercase();
    let lb = lower.as_bytes();
    let mut i = 0;
    while i + 3 <= lb.len() {
        if &lb[i..i + 3] == b"vpn" {
            let before_ok = i == 0 || !bytes[i - 1].is_ascii_alphanumeric();
            let after_ok = i + 3 == lb.len() || !bytes[i + 3].is_ascii_alphanumeric();
            if before_ok && after_ok {
                return true;
            }
        }
        i += 1;
    }
    false
}

fn assert_no_vpn_copy_on_screen(app: &Headless, context: &str) {
    let texts = app.screen().texts();
    for t in &texts {
        assert!(
            !contains_standalone_vpn(t),
            "forbidden standalone VPN word found on screen ({context}): {t:?}\nAll texts: {texts:?}"
        );
    }
}

#[test]
fn phone_cold_start_navigation_and_zero_vpn_copy_zh_and_en() {
    let host = MockHost::new("phone");
    let mut app = start_phone(&host, "zh-CN");

    // Cold start renders immediately from seeded `core.init` without a loading blocker.
    app.wait_for("id:home-status-card").unwrap();
    app.wait_for("id:bottom-navigation").unwrap();
    app.wait_for("HQ Gateway").unwrap();
    assert_no_vpn_copy_on_screen(&app, "phone-home-zh");

    // Profiles tab
    app.press("id:nav-profiles").unwrap();
    app.wait_for("id:profiles-list").unwrap();
    assert_no_vpn_copy_on_screen(&app, "phone-profiles-zh");

    // Statistics tab
    app.press("id:nav-statistics").unwrap();
    app.wait_for("id:statistics-scroll").unwrap();
    assert_no_vpn_copy_on_screen(&app, "phone-statistics-zh");

    // Settings tab + subpages (Logs, Theme, Language, About, Privacy)
    app.press("id:nav-settings").unwrap();
    app.wait_for("id:settings-scroll").unwrap();
    assert_no_vpn_copy_on_screen(&app, "phone-settings-zh");

    app.press("id:settings-open-logs").unwrap();
    app.wait_for("id:logs-list").unwrap();
    assert_no_vpn_copy_on_screen(&app, "phone-logs-zh");
    app.press("id:nav-back").unwrap();
    app.wait_for("id:settings-scroll").unwrap();

    app.press("id:settings-open-about").unwrap();
    app.wait_for("id:about-version-card").unwrap();
    assert_no_vpn_copy_on_screen(&app, "phone-about-zh");

    app.press("id:about-open-privacy").unwrap();
    app.wait_for("id:privacy-scroll").unwrap();
    assert_no_vpn_copy_on_screen(&app, "phone-privacy-zh");
    app.press("id:nav-back").unwrap();
    app.press("id:nav-back").unwrap();
    app.wait_for("id:settings-scroll").unwrap();

    // Switch language to English and verify live translation + zero VPN copy in EN
    app.press("id:settings-open-language").unwrap();
    app.wait_for("id:language-settings-scroll").unwrap();
    app.press("id:pref-language-en").unwrap();
    app.wait_for("Display language").unwrap();
    assert_no_vpn_copy_on_screen(&app, "phone-language-en");

    app.press("id:nav-back").unwrap();
    app.wait_for("Settings").unwrap();
    assert_no_vpn_copy_on_screen(&app, "phone-settings-en");

    app.press("id:nav-home").unwrap();
    app.wait_for("Overview").unwrap();
    assert_no_vpn_copy_on_screen(&app, "phone-home-en");

    app.press("id:nav-profiles").unwrap();
    app.wait_for("Connections").unwrap();
    assert_no_vpn_copy_on_screen(&app, "phone-profiles-en");

    app.press("id:nav-statistics").unwrap();
    app.wait_for("Statistics").unwrap();
    assert_no_vpn_copy_on_screen(&app, "phone-statistics-en");
}

#[test]
fn desktop_window_sidebar_and_master_detail_layout() {
    let host = MockHost::new("2in1");
    let mut app = start_desktop(&host, "zh-CN");

    // Verifies WindowedAppRoot creates the desktop window and renders wide layout.
    app.wait_for("id:desktop-sidebar").unwrap();
    app.wait_for("id:desktop-home-workspace").unwrap();
    app.wait_for("id:home-status-panel").unwrap();
    app.wait_for("id:home-profiles-panel").unwrap();
    assert!(!app.screen().matches("id:bottom-navigation").unwrap());
    assert_no_vpn_copy_on_screen(&app, "desktop-home-zh");

    // Profiles master-detail split
    app.press("id:nav-profiles").unwrap();
    app.wait_for("id:profiles-master-detail").unwrap();
    app.wait_for("id:profile-detail-card").unwrap();
    assert_no_vpn_copy_on_screen(&app, "desktop-profiles-zh");

    // Settings unified section bar
    app.press("id:nav-settings").unwrap();
    app.wait_for("id:settings-section-bar").unwrap();
    assert_no_vpn_copy_on_screen(&app, "desktop-settings-zh");
}

#[test]
fn connection_mfa_reconnecting_and_clean_network_loss_flow() {
    let host = MockHost::new("phone");
    let mut app = start_phone(&host, "zh-CN");

    app.wait_for("id:home-connection-action").unwrap();
    app.press("id:home-connection-action").unwrap();
    app.wait(Duration::from_millis(50)).unwrap();

    assert!(
        host.commands().iter().any(|c| c.command == "vpn.connect"),
        "expected vpn.connect command, got: {:?}",
        host.commands()
    );

    // Push interactive MFA auth challenge
    host.push_domains(&["status"], |s| {
        s.status = json!({
            "lifecycle": "authenticating",
            "vpnSessionId": "",
            "lastError": null,
            "disconnectReason": "none",
            "sdkReady": true,
            "backend": "openconnect",
            "operationPending": false,
            "pendingAuth": {
                "id": 1,
                "round": 1,
                "banner": "Corporate Access Portal",
                "message": "Please enter your one-time token",
                "error": null,
                "formId": "otp-form",
                "method": "post",
                "fields": [
                    {
                        "key": { "formId": "otp-form", "optionIndex": 0, "optionDigest": "otp" },
                        "name": "otp",
                        "label": "动态口令",
                        "kind": "token",
                        "value": "",
                        "choices": [],
                        "authGroup": false,
                        "secondAuth": true,
                        "required": true
                    }
                ]
            }
        });
    });

    app.wait_for("id:auth-challenge-form").unwrap();
    app.wait_for("Corporate Access Portal").unwrap();
    app.type_text("id:auth-field-0", "123456").unwrap();
    app.press("id:auth-submit").unwrap();
    app.wait(Duration::from_millis(50)).unwrap();

    assert!(
        host.commands().iter().any(|c| {
            c.command == "auth.submit"
                && c.payload["id"] == 1
                && c.payload["values"][0]["value"] == "123456"
        }),
        "expected auth.submit with OTP value, got: {:?}",
        host.commands()
    );

    // Push Connected state with active stats & network info
    host.push_domains(&["status", "statistics"], |s| {
        s.status = json!({
            "lifecycle": "connected",
            "vpnSessionId": "sess-1",
            "lastError": null,
            "disconnectReason": "none",
            "sdkReady": true,
            "backend": "openconnect",
            "pendingAuth": null,
            "operationPending": false
        });
        s.statistics = json!({
            "lifecycle": "connected",
            "stats": {
                "bytesSent": 524288,
                "bytesReceived": 1048576,
                "packetsSent": 450,
                "packetsReceived": 900,
                "connectedSeconds": 125,
                "assignedIp": "10.8.0.42",
                "gateway": "203.0.113.10",
                "mtu": 1380
            },
            "network": {
                "address": "10.8.0.42",
                "netmask": "255.255.255.0",
                "addressV6": null,
                "netmaskV6": null,
                "gateway": "203.0.113.10",
                "dns": ["10.8.0.1"],
                "mtu": 1380,
                "routes": ["10.0.0.0/8"],
                "splitExcludes": [],
                "domain": "corp.example",
                "splitDns": ["corp.example"]
            },
            "trafficHistory": [
                { "rxBytesPerSec": 100000.0, "txBytesPerSec": 50000.0 },
                { "rxBytesPerSec": 125000.0, "txBytesPerSec": 64000.0 }
            ]
        });
    });

    app.wait_for("已连接").unwrap();
    app.wait_for("id:home-session-card").unwrap();
    app.wait_for("10.8.0.42").unwrap();

    // Push Reconnecting state (network switch: TUN stays alive, Disconnect button stays clickable!)
    host.push_domains(&["status", "statistics"], |s| {
        s.status["lifecycle"] = json!("reconnecting");
        s.statistics["lifecycle"] = json!("reconnecting");
    });

    app.wait_for("重连中").unwrap();
    app.wait_for("id:home-session-card").unwrap();
    assert_no_vpn_copy_on_screen(&app, "phone-reconnecting-zh");

    // Verify Statistics page remains populated during Reconnecting
    app.press("id:nav-statistics").unwrap();
    app.wait_for("10.8.0.42 / 255.255.255.0").unwrap();
    app.wait_for("203.0.113.10").unwrap();
    assert_no_vpn_copy_on_screen(&app, "phone-statistics-reconnecting-zh");

    // Return to Home and verify Disconnect button is enabled & dispatches vpn.disconnect
    app.press("id:nav-home").unwrap();
    app.wait_for("重连中").unwrap();
    app.press("id:home-connection-action").unwrap();
    app.wait(Duration::from_millis(50)).unwrap();

    assert!(
        host.commands()
            .iter()
            .any(|c| c.command == "vpn.disconnect"),
        "expected vpn.disconnect clickable during Reconnecting, got: {:?}",
        host.commands()
    );

    // Push clean network-loss disconnect: NO red error banner should be shown!
    host.push_domains(&["status", "statistics"], |s| {
        s.status = json!({
            "lifecycle": "disconnected",
            "vpnSessionId": "",
            "lastError": null,
            "disconnectReason": "networkLost",
            "sdkReady": true,
            "backend": "openconnect",
            "pendingAuth": null,
            "operationPending": false
        });
        s.statistics["lifecycle"] = json!("disconnected");
    });

    app.wait_for("未连接").unwrap();
    assert!(
        !app.screen().matches("id:home-error-alert").unwrap(),
        "clean networkLost disconnect must not show error alert"
    );

    // Push explicit Failed state: error alert appears and can be dismissed via vpn.resetState
    host.push_domains(&["status"], |s| {
        s.status["lifecycle"] = json!("failed");
        s.status["lastError"] = json!("Gateway certificate rejected");
    });

    app.wait_for("id:home-error-alert").unwrap();
    app.wait_for("Gateway certificate rejected").unwrap();
    app.press("id:home-error-dismiss").unwrap();
    app.wait(Duration::from_millis(50)).unwrap();

    assert!(
        host.commands()
            .iter()
            .any(|c| c.command == "vpn.resetState"),
        "expected vpn.resetState when dismissing error alert, got: {:?}",
        host.commands()
    );
}

#[test]
fn server_managed_profiles_qr_export_and_scan_import() {
    let host = MockHost::new("2in1");
    let mut app = start_desktop(&host, "zh-CN");

    app.wait_for("id:desktop-sidebar").unwrap();
    app.press("id:nav-profiles").unwrap();
    app.wait_for("id:profiles-master-detail").unwrap();

    // Server-managed profile displays "服务器下发" badge
    app.wait_for("Corp Backup").unwrap();
    app.wait_for("服务器下发").unwrap();

    // Select the server-managed profile and verify source detail row
    app.press("id:profiles-list >> Corp Backup >> nth=0")
        .unwrap();
    app.wait_for("配置来源").unwrap();

    // Live search filtering keeps input focus and filters rows
    app.type_text("id:profiles-search", "Backup").unwrap();
    app.wait_for("Corp Backup").unwrap();
    app.press("id:profiles-search-clear").unwrap();
    app.wait_for("HQ Gateway").unwrap();

    // QR export opens modal with QR image and triggers platform.exportQr
    app.press("id:detail-qr-profile").unwrap();
    app.wait_for("id:profile-qr-image").unwrap();
    app.press("id:export-profile-qr").unwrap();
    app.wait(Duration::from_millis(50)).unwrap();
    assert_eq!(host.state.lock().unwrap().exported_qr_count, 1);
    app.press("id:dialog-close").unwrap();

    // Scan QR triggers platform.scanQr -> profiles.importQr
    app.press("id:header-scan-qr").unwrap();
    app.wait(Duration::from_millis(80)).unwrap();
    assert!(
        host.commands()
            .iter()
            .any(|c| c.command == "profiles.importQr"),
        "expected profiles.importQr command, got: {:?}",
        host.commands()
    );
}

#[test]
fn profile_editor_group_discovery_advanced_and_dirty_guard() {
    let host = MockHost::new("phone");
    let mut app = start_phone(&host, "zh-CN");

    app.wait_for("id:bottom-navigation").unwrap();
    app.press("id:nav-profiles").unwrap();
    app.wait_for("id:header-add-profile").unwrap();
    app.press("id:header-add-profile").unwrap();
    app.wait_for("id:profile-editor-scroll").unwrap();

    app.type_text("id:editor-name", "Tokyo Office").unwrap();
    app.type_text("id:editor-server", "tokyo.example.com")
        .unwrap();
    app.type_text("id:editor-username", "alice").unwrap();
    app.type_text("id:editor-password", "secret").unwrap();

    // Explicit group discovery button fetches groups
    app.press("id:editor-refresh-groups").unwrap();
    app.wait(Duration::from_millis(60)).unwrap();
    assert!(
        host.commands().iter().any(|c| {
            c.command == "profiles.discoverGroups"
                && c.payload["profile"]["server"] == "tokyo.example.com"
        }),
        "expected profiles.discoverGroups command, got: {:?}",
        host.commands()
    );

    // Expand advanced options
    app.press("id:editor-toggle-advanced").unwrap();
    app.wait_for("id:editor-mtu").unwrap();

    // Dirty back guard prompts before discarding unsaved edits
    app.press("id:nav-back").unwrap();
    app.wait_for("id:confirm-cancel").unwrap();
    app.press("id:confirm-cancel").unwrap();

    // Save dispatches profiles.save with entered profile values
    app.press("id:editor-save").unwrap();
    app.wait(Duration::from_millis(60)).unwrap();
    assert!(
        host.commands().iter().any(|c| {
            c.command == "profiles.save"
                && c.payload["profile"]["name"] == "Tokyo Office"
                && c.payload["profile"]["server"] == "tokyo.example.com"
        }),
        "expected profiles.save command, got: {:?}",
        host.commands()
    );
}

#[test]
fn logs_recording_archives_and_clear_confirmation() {
    let host = MockHost::new("2in1");
    let mut app = start_desktop(&host, "zh-CN");

    app.wait_for("id:desktop-sidebar").unwrap();
    app.press("id:nav-logs").unwrap();
    app.wait_for("id:logs-list").unwrap();
    app.wait_for("Session initialized cleanly").unwrap();

    // Live log search filters without losing focus
    app.type_text("id:logs-search", "DTLS").unwrap();
    app.wait_for("DTLS probe retry scheduled").unwrap();
    app.press("id:logs-search-clear").unwrap();
    app.wait_for("Session initialized cleanly").unwrap();

    // Toggle recording off
    app.press("id:logs-toggle-recording").unwrap();
    app.wait(Duration::from_millis(50)).unwrap();
    assert!(
        host.commands()
            .iter()
            .any(|c| c.command == "logs.setRecording" && c.payload["enabled"] == false),
        "expected logs.setRecording(false), got: {:?}",
        host.commands()
    );

    // Switch to archives tab
    app.press("id:logs-tab-history").unwrap();
    app.wait_for("id:logs-archives-list").unwrap();
    app.wait_for("hopenconnect-2026-12-06.log").unwrap();

    // Switch back to current logs and clear via confirmation dialog
    app.press("id:logs-tab-current").unwrap();
    app.wait_for("id:logs-clear").unwrap();
    app.press("id:logs-clear").unwrap();
    app.wait_for("id:confirm-accept").unwrap();
    app.press("id:confirm-accept").unwrap();
    app.wait(Duration::from_millis(50)).unwrap();

    assert!(
        host.commands().iter().any(|c| c.command == "logs.clear"),
        "expected logs.clear command, got: {:?}",
        host.commands()
    );
}
