# Changelog

All notable changes to H-OpenConnect are documented in this file.

## [2.1.0] - 2026-12-07

### Added

- Silently import server-pushed `<AnyConnectProfile>` XML profiles after
  authentication with SHA-1 caching and host/profile update sync (via
  `anyconnect 0.1.2`).
- Synchronize VPN connection state on physical network changes, tearing down
  stale tunnels immediately on link loss, seamlessly reconnecting on brief
  switches, and supporting deferred reconnect for `connectOnDemand` profiles.

### Changed

- Migrated the NSH HarmonyOS interface to pure Rust on
  `nsh-platform-harmonyos 0.8.0` and `nsh-core 0.8`, removing the TypeScript
  UI bundle and significantly reducing package size.
- Refined Phone, Pad, and 2-in-1 PC layouts, safe-area top inset handling,
  badge wrapping, and accessibility labels.

### Fixed

- Eliminated the API 24+ first-time VPN authorization handoff deadlock by
  dispatching the platform handoff concurrently with
  `startVpnExtensionAbility` and cancelling pending waits cleanly on denial or
  abort.
- Filtered out VPN bearer interfaces when resolving the active physical
  network ID during network monitoring.

## [2.0.1] - 2026-11-30

### Fixed

- Recover unfinished tunnel sessions when connecting after an upgrade.
- Show startup errors when a tunnel cannot be started after authentication.

## [2.0.0] - 2026-11-24

### Added

- Rebuilt the native HarmonyOS interface on the NSH runtime with the Paper +
  Citrus Lime visual system and the Concentric Portal brand icon.
- Added full Pad (portrait and landscape dual-pane) and HarmonyOS 2-in-1 PC
  desktop support with pointer-density styling, seamless draggable title bar,
  keyboard shortcuts, context menus, and closable log inspector drawer.
- Added profile QR code export and camera scan import, favorites filtering,
  and dedicated diagnostic log recording and archive management.

### Changed

- Migrated interactive SAML/SSO web authentication to upstream native auth
  session handling.
- Refined disconnect, reconnect, and cold-start hydration transitions to avoid
  transient UI flicker and stale connected indicators.

## [1.0.1] - 2026-09-16

### Changed

- Refreshed the native interface with the upgraded Arkit and shadcn component
  foundation.
- Aligned VPN lifecycle and state synchronization with the extension-owned
  runtime state.

### Fixed

- Prevented stale VPN ownership and process state from being reported as an
  active connection.
- Corrected route policy, session handoff, reconnect, and disconnect behavior.
- Kept multi-round authentication input forms visible above the software
  keyboard in the bottom sheet.
