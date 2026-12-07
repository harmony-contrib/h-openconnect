use super::*;
use crate::model::ProtocolKind;
use tempfile::tempdir;

fn begin_platform_vpn_start(engine: &SessionEngine) -> String {
    let (attempt_id, home, issuer) = {
        let mut inner = engine.lock().unwrap();
        let sequence = inner.platform_start_sequence.saturating_add(1);
        let attempt_id = format!("test-attempt-{sequence}");
        let issuer = ProcessIdentity {
            boot_id: "test-boot".to_owned(),
            pid: 1000 + sequence as u32,
            start_time: 2000 + sequence,
        };
        inner.platform_vpn_intent_epoch = inner.platform_vpn_intent_epoch.saturating_add(1);
        (attempt_id, inner.home.clone(), issuer)
    };
    let lease = crate::platform_owner::acquire_owner_lease_exact(
        &home.join("runtime/platform-vpn-owner.issuer.lease"),
        PlatformVpnOwnerLeaseRecord {
            attempt_id: attempt_id.clone(),
            identity: issuer.clone(),
            role: PlatformVpnOwnerLeaseRole::Issuer,
        },
    )
    .unwrap();
    crate::platform_owner::create_pending_exact(
        &home.join("runtime/platform-vpn-owner.json"),
        PlatformVpnOwnerJournal {
            attempt_id: attempt_id.clone(),
            issuer,
            extension: None,
            phase: PlatformVpnOwnerPhase::Pending,
        },
    )
    .unwrap();
    let mut inner = engine.lock().unwrap();
    inner.platform_vpn_issuer_lease = Some(lease);
    inner.platform_start_sequence = inner.platform_start_sequence.saturating_add(1);
    inner.platform_start_attempt_id = attempt_id.clone();
    inner.platform_start_outcome = PlatformStartOutcome::Pending;
    inner.platform_start_delivery_observed = false;
    inner.platform_extension_attached = false;
    inner.platform_stop_requested = false;
    inner.platform_extension_owner_pid = 0;
    inner.platform_extension_owner_start_time = 0;
    inner.platform_vpn_cleanup_complete = false;
    inner.platform_vpn_starting = true;
    inner.platform_vpn_running = false;
    if let Some(handoff) = inner.platform_session_handoff.as_mut() {
        handoff.attempt_id = attempt_id.clone();
        handoff.updated_at = PlatformVpnState::now_nanos();
    }
    attempt_id
}

#[tokio::test]
async fn dry_run_prepare_connect_succeeds() {
    let engine = SessionEngine::new();
    let dir = tempdir().unwrap();
    engine.configure_home(dir.path()).unwrap();
    let mut profile = ConnectionProfile::new_draft();
    profile.id = "t1".to_owned();
    profile.name = "Test".to_owned();
    profile.server = "vpn.example.com".to_owned();
    profile.protocol = ProtocolKind::Ssl;
    let options = engine
        .prepare_connect(ConnectRequest {
            profile,
            dry_run: true,
        })
        .await
        .unwrap();
    assert!(!options.addresses.is_empty());
    let snap = engine.snapshot().unwrap();
    assert_eq!(snap.lifecycle, ConnectionLifecycle::Establishing);
}

#[tokio::test]
async fn upgraded_client_retires_unattached_owner_before_starting_again() {
    let dir = tempdir().unwrap();
    {
        let old = SessionEngine::new();
        old.configure_home(dir.path()).unwrap();
        begin_platform_vpn_start(&old);
    }
    let engine = SessionEngine::new();
    engine.configure_home(dir.path()).unwrap();
    let mut profile = ConnectionProfile::new_draft();
    profile.name = "Upgrade".into();
    profile.server = "vpn.example.com".into();
    engine
        .prepare_connect(ConnectRequest {
            profile,
            dry_run: true,
        })
        .await
        .unwrap();
    let intent = engine.advance_platform_vpn_intent().unwrap();
    assert!(engine
        .claim_current_platform_vpn_stop(intent)
        .unwrap()
        .is_empty());
    assert!(!engine.is_platform_vpn_stop_current(intent, "").unwrap());
    assert!(!dir.path().join("runtime/platform-vpn-owner.json").exists());
    assert!(engine.lock().unwrap().platform_session_handoff.is_some());
    #[cfg(target_os = "linux")]
    assert!(engine.begin_platform_vpn_start_for_intent(intent).is_ok());
}

#[test]
fn live_pending_issuer_still_requires_confirmed_os_stop() {
    let dir = tempdir().unwrap();
    let old = SessionEngine::new();
    old.configure_home(dir.path()).unwrap();
    let previous_id = begin_platform_vpn_start(&old);
    let engine = SessionEngine::new();
    engine.configure_home(dir.path()).unwrap();
    let intent = engine.advance_platform_vpn_intent().unwrap();
    assert_eq!(
        engine.claim_current_platform_vpn_stop(intent).unwrap(),
        previous_id
    );
    assert!(engine
        .is_platform_vpn_stop_current(intent, &previous_id)
        .unwrap());
    assert!(dir.path().join("runtime/platform-vpn-owner.json").exists());
}

#[tokio::test]
async fn cold_client_accepts_cleanup_completed_by_the_old_extension() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("runtime/platform-vpn-owner.json");
    let old = SessionEngine::new();
    old.configure_home(dir.path()).unwrap();
    let previous_id = begin_platform_vpn_start(&old);
    let JournalRead::Present(owner) = crate::platform_owner::read(&path).unwrap() else {
        panic!("expected pending owner");
    };
    let extension = ProcessIdentity {
        boot_id: owner.issuer.boot_id.clone(),
        pid: 42,
        start_time: 500,
    };
    crate::platform_owner::upgrade_attached_exact(
        &path,
        &previous_id,
        owner.issuer,
        extension.clone(),
    )
    .unwrap();
    drop(old);

    let engine = SessionEngine::new();
    engine.configure_home(dir.path()).unwrap();
    let intent = engine.advance_platform_vpn_intent().unwrap();
    assert_eq!(
        engine.claim_current_platform_vpn_stop(intent).unwrap(),
        previous_id
    );
    assert!(engine
        .begin_platform_vpn_os_stop(intent, &previous_id)
        .unwrap());
    assert!(crate::platform_owner::delete_exact(&path, &previous_id, Some(extension)).unwrap());
    assert!(engine
        .complete_platform_vpn_os_stop(intent, &previous_id)
        .unwrap());
    assert!(engine
        .recover_platform_vpn_cleanup_after_confirmed_stop(&previous_id)
        .await
        .unwrap());
}

#[tokio::test]
async fn prepared_start_failure_is_visible_and_scoped_to_the_current_intent() {
    let dir = tempdir().unwrap();
    let engine = SessionEngine::new();
    engine.configure_home(dir.path()).unwrap();
    let mut profile = ConnectionProfile::new_draft();
    profile.name = "Retry".into();
    profile.server = "vpn.example.com".into();
    let request = ConnectRequest {
        profile,
        dry_run: true,
    };
    engine.prepare_connect(request.clone()).await.unwrap();
    let stale = engine.advance_platform_vpn_intent().unwrap();
    let current = engine.advance_platform_vpn_intent().unwrap();
    assert!(!engine
        .fail_prepared_platform_vpn_start(stale, "stale".into())
        .unwrap());
    assert_eq!(
        engine.snapshot().unwrap().lifecycle,
        ConnectionLifecycle::Establishing
    );
    assert!(engine
        .fail_prepared_platform_vpn_start(current, "could not stop old tunnel".into())
        .unwrap());
    let snapshot = engine.snapshot().unwrap();
    assert_eq!(snapshot.lifecycle, ConnectionLifecycle::Failed);
    assert_eq!(
        snapshot.last_error.as_deref(),
        Some("could not stop old tunnel")
    );
    assert!(!engine.platform_status_meta().unwrap().1);
    assert!(engine.lock().unwrap().platform_session_handoff.is_none());
    assert!(!engine
        .fail_prepared_platform_vpn_start(current, "late".into())
        .unwrap());
    engine.prepare_connect(request).await.unwrap();
}

#[tokio::test]
async fn dry_run_invalid_server_fails() {
    let engine = SessionEngine::new();
    let dir = tempdir().unwrap();
    engine.configure_home(dir.path()).unwrap();
    let mut profile = ConnectionProfile::new_draft();
    profile.name = "Invalid".to_owned();
    profile.server = "invalid.example".to_owned();
    let err = engine
        .prepare_connect(ConnectRequest {
            profile,
            dry_run: true,
        })
        .await
        .unwrap_err();
    assert!(err.to_string().contains("invalid"));
}

#[tokio::test]
async fn platform_start_completes_only_on_matching_connected_terminal() {
    let engine = SessionEngine::new();
    let dir = tempdir().unwrap();
    engine.configure_home(dir.path()).unwrap();
    let attempt_id = begin_platform_vpn_start(&engine);

    assert!(!engine
        .fail_platform_vpn_start("older-attempt", "late rejection".to_owned())
        .unwrap());
    engine.set_platform_vpn_running(true).unwrap();

    assert_eq!(
        engine.await_platform_vpn_start(&attempt_id).await.unwrap(),
        PlatformStartOutcome::Connected
    );
    assert!(!engine
        .fail_platform_vpn_start(&attempt_id, "late rejection".to_owned())
        .unwrap());
}

#[tokio::test]
async fn platform_start_failure_is_exactly_once() {
    let engine = SessionEngine::new();
    let dir = tempdir().unwrap();
    engine.configure_home(dir.path()).unwrap();
    let attempt_id = begin_platform_vpn_start(&engine);

    assert!(engine
        .fail_platform_vpn_start(&attempt_id, "system rejected".to_owned())
        .unwrap());
    assert!(!engine.cancel_platform_vpn_start(&attempt_id).unwrap());
    let error = engine
        .await_platform_vpn_start(&attempt_id)
        .await
        .unwrap_err();
    assert!(error.to_string().contains("system rejected"));
}

#[test]
fn system_rejection_only_fails_before_extension_attachment() {
    let engine = SessionEngine::new();
    let dir = tempdir().unwrap();
    engine.configure_home(dir.path()).unwrap();
    let unattached = begin_platform_vpn_start(&engine);
    assert!(engine
        .fail_unattached_platform_vpn_start(&unattached, "system rejected".to_owned(),)
        .unwrap());

    let attached = begin_platform_vpn_start(&engine);
    engine.lock().unwrap().platform_extension_attached = true;
    assert!(!engine
        .fail_unattached_platform_vpn_start(&attached, "late system rejection".to_owned(),)
        .unwrap());
    engine.set_platform_vpn_running(true).unwrap();
    assert!(!engine
        .fail_unattached_platform_vpn_start(&attached, "late timeout".to_owned())
        .unwrap());
}

#[tokio::test]
async fn platform_start_deadline_produces_one_failed_terminal() {
    let engine = SessionEngine::new();
    let dir = tempdir().unwrap();
    engine.configure_home(dir.path()).unwrap();
    let attempt_id = begin_platform_vpn_start(&engine);

    let error = engine
        .await_platform_vpn_start_with_deadline(&attempt_id, Duration::from_millis(10))
        .await
        .unwrap_err();
    assert!(error.to_string().contains("startup deadline"));
    assert!(!engine
        .fail_platform_vpn_start(&attempt_id, "late failure".to_owned())
        .unwrap());
    assert!(!engine.cancel_platform_vpn_start(&attempt_id).unwrap());
}

#[tokio::test]
#[cfg(feature = "native-anyconnect")]
async fn attach_tun_without_pending_is_rejected() {
    let engine = SessionEngine::new();
    let dir = tempfile::tempdir().unwrap();
    engine.configure_home(dir.path()).unwrap();
    let error = engine.attach_tun(3, "{}").await.unwrap_err();
    assert!(error.to_string().contains("ashmem"));
}

#[test]
fn platform_vpn_state_revision_is_strictly_monotonic() {
    let dir = tempfile::tempdir().unwrap();
    let engine = SessionEngine::new();
    engine.configure_home(dir.path()).unwrap();
    let future_revision = PlatformVpnState::now_nanos().saturating_add(3_600_000_000_000);
    {
        let mut inner = engine.lock().unwrap();
        inner.platform_local_state_updated_at = future_revision;
    }

    engine.set_platform_vpn_starting(true).unwrap();

    let revision = engine.lock().unwrap().platform_local_state_updated_at;
    assert_eq!(revision, future_revision + 1);
}

#[test]
fn stale_native_exit_cannot_clobber_a_newer_generation() {
    let engine = SessionEngine::new();
    {
        let mut inner = engine.lock().unwrap();
        inner.generation = 7;
        inner.platform_vpn_running = true;
        engine.set_lifecycle_locked(&mut inner, ConnectionLifecycle::Connected, None);
    }

    engine
        .on_native_session_ended(6, Some("old worker failed".to_owned()))
        .unwrap();

    let snapshot = engine.snapshot().unwrap();
    assert_eq!(snapshot.lifecycle, ConnectionLifecycle::Connected);
    assert!(snapshot.last_error.is_none());
}

#[test]
fn current_native_exit_publishes_a_terminal_state() {
    let engine = SessionEngine::new();
    {
        let mut inner = engine.lock().unwrap();
        inner.generation = 7;
        inner.platform_vpn_running = true;
        inner.platform_start_outcome = PlatformStartOutcome::Connected;
        engine.set_lifecycle_locked(&mut inner, ConnectionLifecycle::Connected, None);
    }

    engine
        .on_native_session_ended(7, Some("peer closed".to_owned()))
        .unwrap();

    let snapshot = engine.snapshot().unwrap();
    assert_eq!(snapshot.lifecycle, ConnectionLifecycle::Failed);
    assert_eq!(snapshot.last_error.as_deref(), Some("peer closed"));
}

#[test]
fn connected_native_clean_exit_is_still_a_failure() {
    let engine = SessionEngine::new();
    {
        let mut inner = engine.lock().unwrap();
        inner.generation = 7;
        inner.platform_vpn_running = true;
        inner.platform_start_outcome = PlatformStartOutcome::Connected;
        engine.set_lifecycle_locked(&mut inner, ConnectionLifecycle::Connected, None);
    }

    engine.on_native_session_ended(7, None).unwrap();

    let snapshot = engine.snapshot().unwrap();
    assert_eq!(snapshot.lifecycle, ConnectionLifecycle::Failed);
    assert_eq!(
        snapshot.last_error.as_deref(),
        Some("native VPN worker is not running")
    );
}

#[test]
fn released_extension_owner_lease_publishes_failure_immediately() {
    let root = tempfile::tempdir().unwrap();
    let engine = SessionEngine::new();
    engine.configure_home(root.path()).unwrap();
    let identity = ProcessIdentity {
        boot_id: "ohos-test-boot".to_owned(),
        pid: 4242,
        start_time: 77,
    };
    let issuer = ProcessIdentity {
        boot_id: "ohos-test-boot".to_owned(),
        pid: 4141,
        start_time: 66,
    };
    let issuer_record = PlatformVpnOwnerLeaseRecord {
        attempt_id: "attempt-owner-exit".to_owned(),
        identity: issuer.clone(),
        role: PlatformVpnOwnerLeaseRole::Issuer,
    };
    let extension_record = PlatformVpnOwnerLeaseRecord {
        attempt_id: "attempt-owner-exit".to_owned(),
        identity: identity.clone(),
        role: PlatformVpnOwnerLeaseRole::Extension,
    };
    let _issuer_lease = crate::platform_owner::acquire_owner_lease_exact(
        &root.path().join("runtime/platform-vpn-owner.issuer.lease"),
        issuer_record,
    )
    .unwrap();
    let lease = crate::platform_owner::acquire_owner_lease_exact(
        &root
            .path()
            .join("runtime/platform-vpn-owner.extension.lease"),
        extension_record,
    )
    .unwrap();
    let journal_path = root.path().join("runtime/platform-vpn-owner.json");
    crate::platform_owner::create_pending_exact(
        &journal_path,
        PlatformVpnOwnerJournal {
            attempt_id: "attempt-owner-exit".to_owned(),
            issuer: issuer.clone(),
            extension: None,
            phase: PlatformVpnOwnerPhase::Pending,
        },
    )
    .unwrap();
    crate::platform_owner::upgrade_attached_exact(
        &journal_path,
        "attempt-owner-exit",
        issuer,
        identity.clone(),
    )
    .unwrap();
    {
        let mut inner = engine.lock().unwrap();
        inner.platform_start_attempt_id = "attempt-owner-exit".to_owned();
        inner.platform_start_outcome = PlatformStartOutcome::Connected;
        inner.platform_start_delivery_observed = true;
        inner.platform_extension_attached = true;
        inner.platform_extension_owner_pid = identity.pid;
        inner.platform_extension_owner_start_time = identity.start_time;
        inner.platform_vpn_cleanup_complete = false;
        inner.platform_vpn_running = true;
        engine.set_lifecycle_locked(&mut inner, ConnectionLifecycle::Connected, None);
        engine
            .refresh_platform_vpn_owner_liveness_locked(&mut inner)
            .unwrap();
        assert_eq!(inner.snapshot.lifecycle, ConnectionLifecycle::Connected);
    }

    drop(lease);
    let mut inner = engine.lock().unwrap();
    engine
        .refresh_platform_vpn_owner_liveness_locked(&mut inner)
        .unwrap();
    assert_eq!(inner.snapshot.lifecycle, ConnectionLifecycle::Failed);
    assert_eq!(
        inner.snapshot.last_error.as_deref(),
        Some("VPN extension owner lease was released")
    );
    assert!(!inner.platform_vpn_running);
    assert!(!inner.platform_vpn_cleanup_complete);

    let late_owner_frame = crate::platform_ipc::PlatformEnvelope {
        state: Some(PlatformVpnState {
            start_attempt_id: "attempt-owner-exit".to_owned(),
            start_outcome: PlatformStartOutcome::Connected,
            delivery_observed: true,
            extension_attached: true,
            extension_owner_pid: identity.pid,
            extension_owner_start_time: identity.start_time,
            running: true,
            lifecycle: ConnectionLifecycle::Connected,
            updated_at: 2,
            ..PlatformVpnState::default()
        }),
        ..crate::platform_ipc::PlatformEnvelope::default()
    };
    engine.apply_platform_envelope_locked(&mut inner, true, None, late_owner_frame);
    assert_eq!(inner.snapshot.lifecycle, ConnectionLifecycle::Failed);
    assert!(!inner.platform_vpn_running);
}

#[test]
fn delayed_starting_ipc_frame_cannot_revive_a_cancelled_attempt() {
    let engine = SessionEngine::new();
    let mut inner = engine.lock().unwrap();
    inner.platform_start_attempt_id = "attempt-cancelled".to_owned();
    inner.platform_start_outcome = PlatformStartOutcome::Cancelled;
    inner.platform_vpn_starting = false;
    inner.platform_vpn_running = false;
    engine.set_lifecycle_locked(&mut inner, ConnectionLifecycle::Disconnected, None);

    let delayed = crate::platform_ipc::PlatformEnvelope {
        state: Some(PlatformVpnState {
            start_attempt_id: "attempt-cancelled".to_owned(),
            start_outcome: PlatformStartOutcome::Pending,
            extension_attached: true,
            starting: true,
            lifecycle: ConnectionLifecycle::Establishing,
            updated_at: 9,
            ..PlatformVpnState::default()
        }),
        ..crate::platform_ipc::PlatformEnvelope::default()
    };

    engine.apply_platform_envelope_locked(&mut inner, true, None, delayed);

    assert_eq!(inner.snapshot.lifecycle, ConnectionLifecycle::Disconnected);
    assert_eq!(
        inner.platform_start_outcome,
        PlatformStartOutcome::Cancelled
    );
    assert!(!inner.platform_vpn_starting);
    assert!(!inner.platform_vpn_running);
}

#[test]
fn pending_attachment_frame_does_not_cancel_start_before_extension_runs() {
    let engine = SessionEngine::new();
    let mut inner = engine.lock().unwrap();
    inner.platform_start_attempt_id = "attempt-starting".to_owned();
    inner.platform_start_outcome = PlatformStartOutcome::Pending;
    inner.platform_vpn_starting = true;
    engine.set_lifecycle_locked(&mut inner, ConnectionLifecycle::Establishing, None);

    let attachment = crate::platform_ipc::PlatformEnvelope {
        state: Some(PlatformVpnState {
            start_attempt_id: "attempt-starting".to_owned(),
            start_outcome: PlatformStartOutcome::Pending,
            extension_attached: true,
            starting: true,
            lifecycle: ConnectionLifecycle::Establishing,
            updated_at: 20,
            ..PlatformVpnState::default()
        }),
        ..crate::platform_ipc::PlatformEnvelope::default()
    };
    engine.apply_platform_envelope_locked(&mut inner, true, None, attachment);
    assert_eq!(inner.snapshot.lifecycle, ConnectionLifecycle::Establishing);
    assert_eq!(inner.platform_start_outcome, PlatformStartOutcome::Pending);
    assert!(inner.platform_vpn_starting);
    assert!(!inner.platform_vpn_running);

    let starting = crate::platform_ipc::PlatformEnvelope {
        state: Some(PlatformVpnState {
            start_attempt_id: "attempt-starting".to_owned(),
            start_outcome: PlatformStartOutcome::Pending,
            extension_attached: true,
            starting: true,
            lifecycle: ConnectionLifecycle::Establishing,
            updated_at: 21,
            ..PlatformVpnState::default()
        }),
        ..crate::platform_ipc::PlatformEnvelope::default()
    };
    engine.apply_platform_envelope_locked(&mut inner, true, None, starting);
    assert_eq!(inner.snapshot.lifecycle, ConnectionLifecycle::Establishing);
    assert!(inner.platform_vpn_starting);

    let connected = crate::platform_ipc::PlatformEnvelope {
        state: Some(PlatformVpnState {
            start_attempt_id: "attempt-starting".to_owned(),
            start_outcome: PlatformStartOutcome::Connected,
            extension_attached: true,
            running: true,
            lifecycle: ConnectionLifecycle::Connected,
            updated_at: 22,
            ..PlatformVpnState::default()
        }),
        ..crate::platform_ipc::PlatformEnvelope::default()
    };
    engine.apply_platform_envelope_locked(&mut inner, true, None, connected);
    assert_eq!(inner.snapshot.lifecycle, ConnectionLifecycle::Connected);
    assert!(inner.platform_vpn_running);
}

#[test]
fn cancelled_after_pending_attachment_reaches_disconnected_terminal() {
    let engine = SessionEngine::new();
    let mut inner = engine.lock().unwrap();
    inner.platform_start_attempt_id = "attempt-cancel".to_owned();
    inner.platform_start_outcome = PlatformStartOutcome::Pending;
    inner.platform_vpn_starting = true;
    engine.set_lifecycle_locked(&mut inner, ConnectionLifecycle::Establishing, None);

    for (updated_at, outcome) in [
        (40, PlatformStartOutcome::Pending),
        (41, PlatformStartOutcome::Cancelled),
    ] {
        engine.apply_platform_envelope_locked(
            &mut inner,
            true,
            None,
            crate::platform_ipc::PlatformEnvelope {
                state: Some(PlatformVpnState {
                    start_attempt_id: "attempt-cancel".to_owned(),
                    start_outcome: outcome,
                    extension_attached: true,
                    lifecycle: ConnectionLifecycle::Disconnected,
                    updated_at,
                    ..PlatformVpnState::default()
                }),
                ..crate::platform_ipc::PlatformEnvelope::default()
            },
        );
    }

    assert_eq!(
        inner.platform_start_outcome,
        PlatformStartOutcome::Cancelled
    );
    assert_eq!(inner.snapshot.lifecycle, ConnectionLifecycle::Disconnected);
    assert!(!inner.platform_vpn_starting);
    assert!(!inner.platform_vpn_running);
}

#[test]
fn extension_adopts_new_pending_attempt_as_establishing() {
    let engine = SessionEngine::new();
    let mut inner = engine.lock().unwrap();

    let start = crate::platform_ipc::PlatformEnvelope {
        state: Some(PlatformVpnState {
            start_attempt_id: "attempt-new".to_owned(),
            start_outcome: PlatformStartOutcome::Pending,
            starting: true,
            lifecycle: ConnectionLifecycle::Establishing,
            updated_at: 30,
            ..PlatformVpnState::default()
        }),
        ..crate::platform_ipc::PlatformEnvelope::default()
    };
    engine.apply_platform_envelope_locked(&mut inner, false, Some("attempt-new"), start);

    assert_eq!(inner.platform_start_attempt_id, "attempt-new");
    assert_eq!(inner.snapshot.lifecycle, ConnectionLifecycle::Establishing);
    assert!(inner.platform_vpn_starting);
}

#[test]
fn extension_attempt_adoption_requires_the_exact_explicit_want() {
    let engine = SessionEngine::new();
    let mut inner = engine.lock().unwrap();
    inner.generation = 7;
    inner.platform_start_attempt_id = "attempt-old".to_owned();
    inner.platform_start_outcome = PlatformStartOutcome::Failed;
    engine.set_lifecycle_locked(
        &mut inner,
        ConnectionLifecycle::Failed,
        Some("old mainloop exited".to_owned()),
    );

    let next = crate::platform_ipc::PlatformEnvelope {
        state: Some(PlatformVpnState {
            start_attempt_id: "attempt-next".to_owned(),
            start_outcome: PlatformStartOutcome::Pending,
            starting: true,
            lifecycle: ConnectionLifecycle::Establishing,
            updated_at: 31,
            ..PlatformVpnState::default()
        }),
        ..crate::platform_ipc::PlatformEnvelope::default()
    };

    // An old cleanup heartbeat and a stale old Want must not acquire the new
    // transaction merely because it is now visible in the shared UI lane.
    let stale_error =
        super::platform::validate_platform_start_envelope(&next, "attempt-old").unwrap_err();
    assert!(stale_error.to_string().contains("attempt-next"));
    engine.apply_platform_envelope_locked(&mut inner, false, None, next.clone());
    engine.apply_platform_envelope_locked(&mut inner, false, Some("attempt-old"), next.clone());
    assert_eq!(inner.platform_start_attempt_id, "attempt-old");
    assert_eq!(inner.generation, 7);
    assert_eq!(inner.platform_start_outcome, PlatformStartOutcome::Failed);
    assert_eq!(inner.snapshot.lifecycle, ConnectionLifecycle::Failed);

    // The onRequest path carrying the exact new id is the ownership boundary.
    engine.apply_platform_envelope_locked(&mut inner, false, Some("attempt-next"), next);
    assert_eq!(inner.platform_start_attempt_id, "attempt-next");
    assert_eq!(inner.generation, 8);
    assert_eq!(inner.platform_start_outcome, PlatformStartOutcome::Pending);
    assert_eq!(inner.snapshot.lifecycle, ConnectionLifecycle::Establishing);
    assert!(inner.platform_vpn_starting);
}

#[tokio::test]
async fn stale_disconnect_completion_does_not_overwrite_a_new_attempt() {
    let engine = Arc::new(SessionEngine::new());
    {
        let mut inner = engine.lock().unwrap();
        inner.generation = 10;
        inner.platform_start_attempt_id = "attempt-old".to_owned();
        inner.platform_start_outcome = PlatformStartOutcome::Failed;
        inner.platform_vpn_running = false;
        engine.set_lifecycle_locked(
            &mut inner,
            ConnectionLifecycle::Failed,
            Some("old mainloop exited".to_owned()),
        );
    }

    let cleanup = {
        let engine = Arc::clone(&engine);
        tokio::spawn(async move { engine.disconnect_platform_attempt("attempt-old").await })
    };
    tokio::time::sleep(Duration::from_millis(20)).await;
    {
        let mut inner = engine.lock().unwrap();
        inner.generation = inner.generation.saturating_add(1);
        inner.platform_start_attempt_id = "attempt-next".to_owned();
        inner.platform_start_outcome = PlatformStartOutcome::Pending;
        inner.platform_vpn_starting = true;
        engine.set_lifecycle_locked(&mut inner, ConnectionLifecycle::Establishing, None);
    }

    assert!(!cleanup.await.unwrap().unwrap());
    let inner = engine.lock().unwrap();
    assert_eq!(inner.platform_start_attempt_id, "attempt-next");
    assert_eq!(inner.platform_start_outcome, PlatformStartOutcome::Pending);
    assert_eq!(inner.snapshot.lifecycle, ConnectionLifecycle::Establishing);
    assert!(inner.platform_vpn_starting);
}

#[test]
#[cfg(feature = "native-anyconnect")]
fn matching_extension_attachment_releases_ui_auth_client_for_reconnect() {
    let engine = SessionEngine::new();
    let mut inner = engine.lock().unwrap();
    inner.platform_start_attempt_id = "attempt-connected".to_owned();
    inner.platform_start_outcome = PlatformStartOutcome::Pending;
    inner.platform_vpn_starting = true;
    inner.pending_native = Some(crate::native_session::test_pending_native_session());
    engine.set_lifecycle_locked(&mut inner, ConnectionLifecycle::Establishing, None);

    let connected = crate::platform_ipc::PlatformEnvelope {
        state: Some(PlatformVpnState {
            start_attempt_id: "attempt-connected".to_owned(),
            start_outcome: PlatformStartOutcome::Connected,
            extension_attached: true,
            running: true,
            lifecycle: ConnectionLifecycle::Connected,
            updated_at: 10,
            ..PlatformVpnState::default()
        }),
        ..crate::platform_ipc::PlatformEnvelope::default()
    };

    engine.apply_platform_envelope_locked(&mut inner, true, None, connected);

    assert!(inner.pending_native.is_none());
    assert_eq!(inner.snapshot.lifecycle, ConnectionLifecycle::Connected);
}

#[test]
#[cfg(feature = "native-anyconnect")]
fn auth_client_release_is_scoped_to_ui_and_matching_attempt() {
    let remote_state = |attempt_id: &str, updated_at: u128| PlatformVpnState {
        start_attempt_id: attempt_id.to_owned(),
        start_outcome: PlatformStartOutcome::Connected,
        extension_attached: true,
        running: true,
        lifecycle: ConnectionLifecycle::Connected,
        updated_at,
        ..PlatformVpnState::default()
    };

    let extension = SessionEngine::new();
    let mut extension_inner = extension.lock().unwrap();
    extension_inner.platform_start_attempt_id = "attempt-current".to_owned();
    extension_inner.pending_native = Some(crate::native_session::test_pending_native_session());
    extension.apply_platform_envelope_locked(
        &mut extension_inner,
        false,
        None,
        crate::platform_ipc::PlatformEnvelope {
            state: Some(remote_state("attempt-current", 11)),
            ..crate::platform_ipc::PlatformEnvelope::default()
        },
    );
    assert!(extension_inner.pending_native.is_some());
    drop(extension_inner);

    let ui = SessionEngine::new();
    let mut ui_inner = ui.lock().unwrap();
    ui_inner.platform_start_attempt_id = "attempt-current".to_owned();
    ui_inner.pending_native = Some(crate::native_session::test_pending_native_session());
    ui.apply_platform_envelope_locked(
        &mut ui_inner,
        true,
        None,
        crate::platform_ipc::PlatformEnvelope {
            state: Some(remote_state("attempt-old", 12)),
            ..crate::platform_ipc::PlatformEnvelope::default()
        },
    );
    assert!(ui_inner.pending_native.is_some());
}

#[test]
fn heartbeat_watchdog_uses_monotonic_wake_grace_and_clears_on_refresh() {
    let engine = SessionEngine::new();
    let mut inner = engine.lock().unwrap();
    inner.platform_vpn_running = true;
    let now = Instant::now();
    inner.platform_remote_state_seen_at =
        Some(now - PLATFORM_HEARTBEAT_STALE_AFTER - PLATFORM_HEARTBEAT_WAKE_GRACE);

    // The first stale observation starts a fresh wake-up grace period.
    assert!(!super::platform::heartbeat_watchdog_expired(
        &mut inner, now, true, true, true, false,
    ));
    inner.platform_remote_stale_since = Some(now - PLATFORM_HEARTBEAT_WAKE_GRACE);
    assert!(super::platform::heartbeat_watchdog_expired(
        &mut inner, now, true, true, true, false,
    ));

    assert!(!super::platform::heartbeat_watchdog_expired(
        &mut inner, now, true, true, true, true,
    ));
    assert!(inner.platform_remote_stale_since.is_none());
}

#[test]
fn selected_profile_survives_restart() {
    let dir = tempdir().unwrap();
    let engine = SessionEngine::new();
    engine.configure_home(dir.path()).unwrap();
    let mut first = ConnectionProfile::new_draft();
    first.id = "first".to_owned();
    first.name = "First".to_owned();
    first.server = "vpn-a.example.test".to_owned();
    engine.upsert_profile(first).unwrap();
    let mut second_profile = ConnectionProfile::new_draft();
    second_profile.id = "second".to_owned();
    second_profile.name = "Second".to_owned();
    second_profile.server = "vpn-b.example.test".to_owned();
    let second = second_profile.id.clone();
    engine.upsert_profile(second_profile).unwrap();
    engine.select_profile(&second).unwrap();
    assert_eq!(
        engine.snapshot().unwrap().active_connection_id.as_deref(),
        Some(second.as_str())
    );

    let restarted = SessionEngine::new();
    restarted.configure_home(dir.path()).unwrap();
    assert_eq!(
        restarted
            .snapshot()
            .unwrap()
            .active_connection_id
            .as_deref(),
        Some(second.as_str())
    );
}

#[test]
fn production_store_starts_empty_and_stays_empty() {
    let dir = tempdir().unwrap();
    let engine = SessionEngine::new();
    engine.configure_home(dir.path()).unwrap();
    assert!(engine.snapshot().unwrap().connections.is_empty());
    // Idempotent delete must not panic.
    engine.delete_profile("missing-id").unwrap();

    let restarted = SessionEngine::new();
    restarted.configure_home(dir.path()).unwrap();
    assert!(
        restarted.snapshot().unwrap().connections.is_empty(),
        "empty store must not re-inject mock Corporate HQ / Lab Network"
    );
}

#[test]
fn log_recording_is_opt_in_and_archives_the_enabled_session() {
    let dir = tempdir().unwrap();
    let engine = SessionEngine::new();
    engine.configure_home(dir.path()).unwrap();

    assert!(!engine.log_recording_status().unwrap().enabled);
    assert!(engine.snapshot().unwrap().diagnostics.is_empty());

    let status = engine.set_log_recording_enabled(true).unwrap();
    assert!(status.enabled);
    {
        let mut inner = engine.lock().unwrap();
        engine.push_diag_locked(&mut inner, "warning", "recorded session event");
    }
    assert!(engine
        .snapshot()
        .unwrap()
        .diagnostics
        .iter()
        .any(|entry| entry.message == "recorded session event"));

    let stopped = engine.set_log_recording_enabled(false).unwrap();
    assert!(!stopped.enabled);
    assert!(engine.snapshot().unwrap().diagnostics.is_empty());
    assert_eq!(stopped.archives.len(), 1);
    let file_name = stopped.archives[0].file_name.clone();
    let content = engine.read_log_archive(&file_name).unwrap();
    assert!(content.contains("log recording enabled"));
    assert!(content.contains("recorded session event"));
    assert!(content.contains("log recording disabled"));

    let deleted = engine.delete_log_archive(&file_name).unwrap();
    assert!(deleted.archives.is_empty());
}

#[test]
fn authenticated_handoff_is_attempt_scoped_in_ashmem() {
    let ui = SessionEngine::new();
    let dir = tempdir().unwrap();
    ui.configure_home(dir.path()).unwrap();
    {
        let mut inner = ui.lock().unwrap();
        inner.platform_session_handoff = Some(SessionHandoff {
            attempt_id: String::new(),
            options: VpnOptions {
                cookie: Some("session-cookie".to_owned()),
                ..VpnOptions::default()
            },
            network: NetworkSnapshot::default(),
            updated_at: PlatformVpnState::now_nanos(),
        });
    }
    let attempt_id = begin_platform_vpn_start(&ui);

    let handoff = ui.lock().unwrap().platform_session_handoff.clone().unwrap();
    assert!(handoff.is_valid_for(&attempt_id));
    assert_eq!(handoff.options.cookie.as_deref(), Some("session-cookie"));

    ui.clear_platform_session_handoff(&attempt_id).unwrap();
    assert!(ui.lock().unwrap().platform_session_handoff.is_none());
}

#[test]
fn browser_open_request_is_attempt_scoped_and_consumed_once() {
    let ui = SessionEngine::new();
    let dir = tempdir().unwrap();
    ui.configure_home(dir.path()).unwrap();
    let attempt_id = begin_platform_vpn_start(&ui);
    let request = BrowserOpenRequest {
        request_id: "browser-1".to_owned(),
        attempt_id: attempt_id.clone(),
        uri: "https://idp.example/sso".to_owned(),
        requested_at_ms: PlatformVpnState::now_millis(),
    };
    let mut inner = ui.lock().unwrap();
    let request = consume_platform_browser_request_locked(&mut inner, Some(request.clone()))
        .expect("browser request");
    assert_eq!(request.attempt_id, attempt_id);
    assert_eq!(request.uri, "https://idp.example/sso");
    assert!(consume_platform_browser_request_locked(&mut inner, Some(request)).is_none());
}

#[test]
fn browser_open_request_is_cleared_only_by_its_matching_ui_ack() {
    let engine = SessionEngine::new();
    let mut inner = engine.lock().unwrap();
    inner.platform_browser_request = Some(BrowserOpenRequest {
        request_id: "browser-1".to_owned(),
        attempt_id: "attempt-1".to_owned(),
        uri: "https://idp.example/sso".to_owned(),
        requested_at_ms: PlatformVpnState::now_millis(),
    });

    assert!(!acknowledge_platform_browser_request_locked(
        &mut inner,
        Some("browser-stale")
    ));
    assert!(inner.platform_browser_request.is_some());
    assert!(acknowledge_platform_browser_request_locked(
        &mut inner,
        Some("browser-1")
    ));
    assert!(inner.platform_browser_request.is_none());
}

#[test]
fn configure_home_removes_obsolete_cross_process_files() {
    let dir = tempdir().unwrap();
    for file_name in OBSOLETE_CROSS_PROCESS_FILES {
        std::fs::write(dir.path().join(file_name), b"obsolete").unwrap();
    }

    let engine = SessionEngine::new();
    engine.configure_home(dir.path()).unwrap();

    for file_name in OBSOLETE_CROSS_PROCESS_FILES {
        assert!(!dir.path().join(file_name).exists());
    }
}

#[test]
fn platform_want_options_exclude_authenticated_secrets() {
    let options = VpnOptions {
        addresses: vec!["10.0.0.2/24".to_owned()],
        username: Some("alice".to_owned()),
        password: Some("password".to_owned()),
        cookie: Some("cookie".to_owned()),
        key_password: "key-password".to_owned(),
        token_string: "token".to_owned(),
        ..VpnOptions::default()
    };

    let sanitized = sanitized_want_options(&options);
    assert_eq!(sanitized.addresses, options.addresses);
    assert!(sanitized.username.is_none());
    assert!(sanitized.password.is_none());
    assert!(sanitized.cookie.is_none());
    assert!(sanitized.key_password.is_empty());
    assert!(sanitized.token_string.is_empty());
}

#[tokio::test]
async fn reset_from_failed_transitions_directly_to_disconnected_without_disconnecting_flash() {
    let engine = SessionEngine::new();
    let mut rx = engine.lifecycle_tx.subscribe();
    let observed = Arc::new(std::sync::Mutex::new(Vec::new()));
    let observed_bg = Arc::clone(&observed);
    let watcher = tokio::spawn(async move {
        while rx.changed().await.is_ok() {
            let state = *rx.borrow_and_update();
            observed_bg.lock().unwrap().push(state);
            if state == ConnectionLifecycle::Disconnected {
                break;
            }
        }
    });
    tokio::task::yield_now().await;
    {
        let mut inner = engine.lock().unwrap();
        engine.set_lifecycle_locked(
            &mut inner,
            ConnectionLifecycle::Failed,
            Some("auth rejected".to_owned()),
        );
    }
    tokio::task::yield_now().await;

    engine.disconnect().await.unwrap();
    tokio::time::timeout(Duration::from_secs(1), watcher)
        .await
        .unwrap()
        .unwrap();

    let states = observed.lock().unwrap().clone();
    assert!(
        !states.contains(&ConnectionLifecycle::Disconnecting),
        "resetting from Failed must never emit Disconnecting: {states:?}"
    );
    assert_eq!(
        states.last().copied(),
        Some(ConnectionLifecycle::Disconnected)
    );

    let snap = engine.snapshot().unwrap();
    assert_eq!(snap.lifecycle, ConnectionLifecycle::Disconnected);
    assert!(snap.last_error.is_none());
}

#[test]
fn server_pushed_xml_silently_persists_profiles_and_ignores_invalid_xml() {
    let dir = tempdir().unwrap();
    let engine = SessionEngine::new();
    engine.configure_home(dir.path()).unwrap();

    let mut manual = ConnectionProfile::new_draft();
    manual.id = "manual-1".to_owned();
    manual.name = "Manual HQ".to_owned();
    manual.server = "vpn-hq.example.com".to_owned();
    engine.upsert_profile(manual).unwrap();

    let rev_before = engine.runtime_revisions();
    let xml = br#"<AnyConnectProfile xmlns="http://schemas.xmlsoap.org/encoding/">
      <ServerList>
        <HostEntry>
          <HostName>HQ Gateway</HostName>
          <HostAddress>vpn-hq.example.com</HostAddress>
        </HostEntry>
        <HostEntry>
          <HostName>APAC Gateway</HostName>
          <HostAddress>vpn-apac.example.com:8443</HostAddress>
          <UserGroup>Remote</UserGroup>
        </HostEntry>
      </ServerList>
    </AnyConnectProfile>"#;

    {
        let mut inner = engine.lock().unwrap();
        engine.apply_downloaded_server_profile_locked(
            &mut inner,
            "https://vpn-hq.example.com",
            xml,
        );
    }

    let rev_after = engine.runtime_revisions();
    assert!(rev_after.profiles > rev_before.profiles);
    assert!(rev_after.config > rev_before.config);

    let snap = engine.snapshot().unwrap();
    assert_eq!(snap.connections.len(), 2);
    assert_eq!(snap.connections[0].name, "Manual HQ");
    assert_eq!(snap.connections[1].name, "APAC Gateway");
    assert_eq!(snap.connections[1].server, "vpn-apac.example.com:8443");
    assert_eq!(snap.connections[1].group, "Remote");

    // Verify persisted to disk for fresh engine reload.
    let reloaded = SessionEngine::new();
    reloaded.configure_home(dir.path()).unwrap();
    assert_eq!(reloaded.snapshot().unwrap().connections.len(), 2);

    // Malformed XML must be ignored without corrupting existing profiles.
    {
        let mut inner = engine.lock().unwrap();
        engine.apply_downloaded_server_profile_locked(
            &mut inner,
            "https://vpn-hq.example.com",
            b"<not valid xml",
        );
    }
    assert_eq!(engine.snapshot().unwrap().connections.len(), 2);
}

#[test]
fn network_change_and_loss_propagate_reconnecting_and_clean_disconnect_to_ui() {
    let dir = tempdir().unwrap();
    let engine = SessionEngine::new();
    engine.configure_home(dir.path()).unwrap();
    let attempt_id = begin_platform_vpn_start(&engine);
    engine.lock().unwrap().platform_extension_attached = true;
    engine.set_platform_vpn_running(true).unwrap();

    // 1. Network switch -> Reconnecting (TUN stays live).
    assert!(engine.notify_platform_network_changed(&attempt_id).unwrap());
    let snap = engine.snapshot().unwrap();
    assert_eq!(snap.lifecycle, ConnectionLifecycle::Reconnecting);
    assert_eq!(snap.disconnect_reason, DisconnectReason::None);
    assert_eq!(engine.extension_tick(&attempt_id).unwrap(), "reconnecting");

    // UI mirrors Reconnecting from Extension ashmem frame, then returns to Connected.
    let ui = SessionEngine::new();
    ui.configure_home(dir.path()).unwrap();
    {
        let mut inner = ui.lock().unwrap();
        inner.platform_start_attempt_id = attempt_id.clone();
        inner.platform_start_outcome = PlatformStartOutcome::Connected;
        inner.platform_vpn_running = true;
        ui.set_lifecycle_locked(&mut inner, ConnectionLifecycle::Connected, None);
        ui.apply_platform_envelope_locked(
            &mut inner,
            true,
            None,
            crate::platform_ipc::PlatformEnvelope {
                state: Some(PlatformVpnState {
                    start_attempt_id: attempt_id.clone(),
                    start_outcome: PlatformStartOutcome::Connected,
                    extension_attached: true,
                    running: true,
                    lifecycle: ConnectionLifecycle::Reconnecting,
                    updated_at: 100,
                    ..PlatformVpnState::default()
                }),
                ..crate::platform_ipc::PlatformEnvelope::default()
            },
        );
        assert_eq!(inner.snapshot.lifecycle, ConnectionLifecycle::Reconnecting);
        ui.apply_platform_envelope_locked(
            &mut inner,
            true,
            None,
            crate::platform_ipc::PlatformEnvelope {
                state: Some(PlatformVpnState {
                    start_attempt_id: attempt_id.clone(),
                    start_outcome: PlatformStartOutcome::Connected,
                    extension_attached: true,
                    running: true,
                    lifecycle: ConnectionLifecycle::Connected,
                    updated_at: 200,
                    ..PlatformVpnState::default()
                }),
                ..crate::platform_ipc::PlatformEnvelope::default()
            },
        );
        assert_eq!(inner.snapshot.lifecycle, ConnectionLifecycle::Connected);
    }

    // 2. Native reconnected callback restores Connected on Extension.
    let generation = engine.lock().unwrap().generation;
    engine
        .on_native_reconnected(generation, &attempt_id)
        .unwrap();
    assert_eq!(
        engine.snapshot().unwrap().lifecycle,
        ConnectionLifecycle::Connected
    );

    // 3. Complete physical network loss -> clean Disconnected with NetworkLost.
    assert!(engine
        .notify_platform_network_lost(&attempt_id, "all uplinks lost".to_owned())
        .unwrap());
    let lost_snap = engine.snapshot().unwrap();
    assert_eq!(lost_snap.lifecycle, ConnectionLifecycle::Disconnected);
    assert_eq!(lost_snap.disconnect_reason, DisconnectReason::NetworkLost);
    assert!(lost_snap.last_error.is_none());
    assert_eq!(engine.extension_tick(&attempt_id).unwrap(), "disconnected");

    // UI mirrors clean Disconnected + NetworkLost without error.
    {
        let mut inner = ui.lock().unwrap();
        ui.apply_platform_envelope_locked(
            &mut inner,
            true,
            None,
            crate::platform_ipc::PlatformEnvelope {
                state: Some(PlatformVpnState {
                    start_attempt_id: attempt_id.clone(),
                    start_outcome: PlatformStartOutcome::Cancelled,
                    extension_attached: false,
                    cleanup_complete: true,
                    running: false,
                    lifecycle: ConnectionLifecycle::Disconnected,
                    disconnect_reason: DisconnectReason::NetworkLost,
                    updated_at: 300,
                    ..PlatformVpnState::default()
                }),
                ..crate::platform_ipc::PlatformEnvelope::default()
            },
        );
        assert_eq!(inner.snapshot.lifecycle, ConnectionLifecycle::Disconnected);
        assert_eq!(
            inner.snapshot.disconnect_reason,
            DisconnectReason::NetworkLost
        );
        assert!(inner.snapshot.last_error.is_none());
        assert!(inner.platform_vpn_cleanup_complete);
    }
}

#[test]
fn vpn_revocation_marks_disconnected_with_vpn_revoked_reason() {
    let dir = tempdir().unwrap();
    let engine = SessionEngine::new();
    engine.configure_home(dir.path()).unwrap();
    let attempt_id = begin_platform_vpn_start(&engine);
    engine.lock().unwrap().platform_extension_attached = true;
    engine.set_platform_vpn_running(true).unwrap();

    assert!(engine.notify_platform_vpn_lost(&attempt_id).unwrap());
    let snap = engine.snapshot().unwrap();
    assert_eq!(snap.lifecycle, ConnectionLifecycle::Disconnected);
    assert_eq!(snap.disconnect_reason, DisconnectReason::VpnRevoked);
    assert!(snap.last_error.is_none());
}
