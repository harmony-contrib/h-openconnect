import { BusinessError } from "@kit.BasicServicesKit";
import { connection } from "@kit.NetworkKit";
import { hilog } from "@kit.PerformanceAnalysisKit";

const LOG_DOMAIN: number = 0x0000;
const LOG_TAG: string = "HOpenConnectNet";

export const NETWORK_LOST_DEBOUNCE_MS: number = 2500;
export const NETWORK_CHANGED_DEBOUNCE_MS: number = 500;
export const VPN_LOST_CONFIRM_MS: number = 500;
export const NETWORK_RESTORE_DEBOUNCE_MS: number = 1000;

export interface ObservedNetwork {
  netId: number;
  isVpn: boolean;
  hasInternet: boolean;
  linkSignature: string;
}

export interface NetworkReconcileActions {
  scheduleNetworkLost: boolean;
  cancelNetworkLost: boolean;
  scheduleNetworkChanged: boolean;
  cancelNetworkChanged: boolean;
  scheduleVpnLost: boolean;
  cancelVpnLost: boolean;
}

function emptyActions(): NetworkReconcileActions {
  return {
    scheduleNetworkLost: false,
    cancelNetworkLost: false,
    scheduleNetworkChanged: false,
    cancelNetworkChanged: false,
    scheduleVpnLost: false,
    cancelVpnLost: false,
  };
}

function pickPrimaryPhysical(
  physicalNets: ObservedNetwork[],
  defaultNetId: number,
): ObservedNetwork | undefined {
  if (physicalNets.length === 0) {
    return undefined;
  }
  if (defaultNetId > 0) {
    for (let i = 0; i < physicalNets.length; i++) {
      if (physicalNets[i].netId === defaultNetId) {
        return physicalNets[i];
      }
    }
  }
  return physicalNets[0];
}

/**
 * Pure state machine that distinguishes complete physical network loss,
 * uplink handoff / IP change, and system tunnel revocation without false
 * triggers on enterprise intranets lacking `NET_CAPABILITY_VALIDATED`.
 */
export class PhysicalNetworkStateTracker {
  private primaryPhysicalId: number = 0;
  private primaryLinkSignature: string = "";
  private vpnObserved: boolean = false;
  private lostPending: boolean = false;
  private vpnLostPending: boolean = false;
  private initialized: boolean = false;
  private terminated: boolean = false;

  public initialize(networks: ObservedNetwork[], defaultNetId: number): NetworkReconcileActions {
    const actions = emptyActions();
    if (this.terminated) {
      return actions;
    }
    const physicalNets = this.filterPhysicalInternet(networks);
    const hasVpn = this.hasVpnNetwork(networks);
    const primary = pickPrimaryPhysical(physicalNets, defaultNetId);

    this.initialized = true;
    this.vpnObserved = hasVpn;
    if (primary) {
      this.primaryPhysicalId = primary.netId;
      this.primaryLinkSignature = primary.linkSignature;
      this.lostPending = false;
    } else {
      this.primaryPhysicalId = 0;
      this.primaryLinkSignature = "";
      this.lostPending = true;
      actions.scheduleNetworkLost = true;
    }
    return actions;
  }

  public reconcile(networks: ObservedNetwork[], defaultNetId: number): NetworkReconcileActions {
    if (!this.initialized) {
      return this.initialize(networks, defaultNetId);
    }
    const actions = emptyActions();
    if (this.terminated) {
      return actions;
    }

    const physicalNets = this.filterPhysicalInternet(networks);
    const hasVpn = this.hasVpnNetwork(networks);
    const primary = pickPrimaryPhysical(physicalNets, defaultNetId);

    if (!primary) {
      if (!this.lostPending) {
        this.lostPending = true;
        actions.scheduleNetworkLost = true;
        actions.cancelNetworkChanged = true;
      }
    } else {
      const recoveredFromLoss = this.lostPending;
      if (this.lostPending) {
        this.lostPending = false;
        actions.cancelNetworkLost = true;
      }

      const netIdChanged = this.primaryPhysicalId !== 0 && primary.netId !== this.primaryPhysicalId;
      const linkChanged =
        this.primaryPhysicalId === primary.netId &&
        primary.linkSignature.length > 0 &&
        this.primaryLinkSignature.length > 0 &&
        primary.linkSignature !== this.primaryLinkSignature;

      if (recoveredFromLoss || netIdChanged || linkChanged) {
        actions.scheduleNetworkChanged = true;
      }

      this.primaryPhysicalId = primary.netId;
      if (primary.linkSignature.length > 0) {
        this.primaryLinkSignature = primary.linkSignature;
      } else if (netIdChanged) {
        this.primaryLinkSignature = "";
      }
    }

    if (hasVpn) {
      this.vpnObserved = true;
      if (this.vpnLostPending) {
        this.vpnLostPending = false;
        actions.cancelVpnLost = true;
      }
    } else if (this.vpnObserved && !this.vpnLostPending) {
      this.vpnLostPending = true;
      actions.scheduleVpnLost = true;
    }

    return actions;
  }

  public markTerminated(): void {
    this.terminated = true;
    this.lostPending = false;
    this.vpnLostPending = false;
  }

  public isLostPending(): boolean {
    return this.lostPending;
  }

  public isVpnLostPending(): boolean {
    return this.vpnLostPending;
  }

  private filterPhysicalInternet(networks: ObservedNetwork[]): ObservedNetwork[] {
    const result: ObservedNetwork[] = [];
    for (let i = 0; i < networks.length; i++) {
      const item = networks[i];
      if (!item.isVpn && item.hasInternet && item.netId > 0) {
        result.push(item);
      }
    }
    return result;
  }

  private hasVpnNetwork(networks: ObservedNetwork[]): boolean {
    for (let i = 0; i < networks.length; i++) {
      if (networks[i].isVpn && networks[i].netId > 0) {
        return true;
      }
    }
    return false;
  }
}

export interface TunnelNetworkMonitorCallbacks {
  onNetworkLost: (reason: string) => void;
  onNetworkChanged: () => void;
  onVpnLost: () => void;
}

function buildLinkSignature(netHandle: connection.NetHandle): string {
  try {
    const props = connection.getConnectionPropertiesSync(netHandle);
    const addresses: string[] = [];
    if (props.linkAddresses) {
      for (let i = 0; i < props.linkAddresses.length; i++) {
        const entry = props.linkAddresses[i];
        const addr = entry.address?.address ?? "";
        if (addr.length > 0) {
          addresses.push(`${addr}/${entry.prefixLength}`);
        }
      }
    }
    addresses.sort();
    const iface = props.interfaceName ?? "";
    if (iface.length === 0 && addresses.length === 0) {
      return "";
    }
    return `${iface}:${addresses.join(",")}`;
  } catch (_err) {
    return "";
  }
}

function snapshotObservedNetworks(): ObservedNetwork[] {
  const observed: ObservedNetwork[] = [];
  let handles: connection.NetHandle[] = [];
  try {
    handles = connection.getAllNetsSync();
  } catch (_err) {
    handles = [];
  }
  for (let i = 0; i < handles.length; i++) {
    const handle = handles[i];
    if (!handle || handle.netId <= 0) {
      continue;
    }
    try {
      const caps = connection.getNetCapabilitiesSync(handle);
      const bearers = caps.bearerTypes ?? [];
      const netCaps = caps.networkCap ?? [];
      const isVpn = bearers.includes(connection.NetBearType.BEARER_VPN);
      const hasInternet = netCaps.includes(connection.NetCap.NET_CAPABILITY_INTERNET);
      const linkSignature = isVpn ? "" : buildLinkSignature(handle);
      observed.push({
        netId: handle.netId,
        isVpn,
        hasInternet,
        linkSignature,
      });
    } catch (_err) {
      // Network handle can disappear between getAllNetsSync and capability query.
    }
  }
  return observed;
}

function readDefaultPhysicalNetId(): number {
  try {
    const handle = connection.getDefaultNetSync();
    if (!handle || handle.netId <= 0) {
      return 0;
    }
    const caps = connection.getNetCapabilitiesSync(handle);
    const bearers = caps.bearerTypes ?? [];
    const netCaps = caps.networkCap ?? [];
    if (
      bearers.includes(connection.NetBearType.BEARER_VPN) ||
      !netCaps.includes(connection.NetCap.NET_CAPABILITY_INTERNET)
    ) {
      return 0;
    }
    return handle.netId;
  } catch (_err) {
    return 0;
  }
}

export function hasPhysicalInternetNetwork(): boolean {
  const observed = snapshotObservedNetworks();
  for (let i = 0; i < observed.length; i++) {
    if (!observed[i].isVpn && observed[i].hasInternet && observed[i].netId > 0) {
      return true;
    }
  }
  return readDefaultPhysicalNetId() > 0;
}

/**
 * Active HarmonyOS network observer used inside `VpnExtensionAbility`.
 *
 * Watches both the physical uplink (default network changes, DHCP/IP renewals,
 * and total connectivity loss) and the `BEARER_VPN` network (system revocation).
 */
export class TunnelNetworkMonitor {
  private readonly callbacks: TunnelNetworkMonitorCallbacks;
  private readonly tracker: PhysicalNetworkStateTracker = new PhysicalNetworkStateTracker();
  private physicalConn?: connection.NetConnection;
  private vpnConn?: connection.NetConnection;
  private lostTimer: number = -1;
  private changeTimer: number = -1;
  private vpnLostTimer: number = -1;
  private started: boolean = false;
  private stopped: boolean = false;

  constructor(callbacks: TunnelNetworkMonitorCallbacks) {
    this.callbacks = callbacks;
  }

  public start(): void {
    if (this.started || this.stopped) {
      return;
    }
    this.started = true;

    const initialNetworks = snapshotObservedNetworks();
    const initialDefaultId = readDefaultPhysicalNetId();
    this.applyActions(this.tracker.initialize(initialNetworks, initialDefaultId));

    try {
      const physical = connection.createNetConnection();
      this.physicalConn = physical;
      physical.on("netAvailable", (_net: connection.NetHandle): void => {
        this.refresh();
      });
      physical.on("netLost", (_net: connection.NetHandle): void => {
        this.refresh();
      });
      physical.on("netUnavailable", (): void => {
        this.refresh();
      });
      physical.on("netCapabilitiesChange", (_info: connection.NetCapabilityInfo): void => {
        this.refresh();
      });
      physical.on(
        "netConnectionPropertiesChange",
        (_info: connection.NetConnectionPropertyInfo): void => {
          this.refresh();
        },
      );
      physical.register((err: BusinessError): void => {
        if (err) {
          hilog.warn(
            LOG_DOMAIN,
            LOG_TAG,
            "register physical net monitor failed code=%{public}d",
            err.code,
          );
        }
      });
    } catch (err) {
      hilog.warn(LOG_DOMAIN, LOG_TAG, "create physical net monitor failed %{public}s", String(err));
    }

    try {
      const vpnSpec: connection.NetSpecifier = {
        netCapabilities: {
          bearerTypes: [connection.NetBearType.BEARER_VPN],
        },
      };
      const vpn = connection.createNetConnection(vpnSpec);
      this.vpnConn = vpn;
      vpn.on("netAvailable", (_net: connection.NetHandle): void => {
        this.refresh();
      });
      vpn.on("netLost", (_net: connection.NetHandle): void => {
        this.refresh();
      });
      vpn.register((err: BusinessError): void => {
        if (err) {
          hilog.warn(
            LOG_DOMAIN,
            LOG_TAG,
            "register tunnel net monitor failed code=%{public}d",
            err.code,
          );
        }
      });
    } catch (err) {
      hilog.warn(LOG_DOMAIN, LOG_TAG, "create tunnel net monitor failed %{public}s", String(err));
    }
  }

  public stop(): void {
    if (this.stopped) {
      return;
    }
    this.stopped = true;
    this.tracker.markTerminated();
    this.clearTimers();

    if (this.physicalConn) {
      const conn = this.physicalConn;
      this.physicalConn = undefined;
      try {
        conn.unregister((_err: BusinessError): void => {});
      } catch (_err) {
        // ignore
      }
    }
    if (this.vpnConn) {
      const conn = this.vpnConn;
      this.vpnConn = undefined;
      try {
        conn.unregister((_err: BusinessError): void => {});
      } catch (_err) {
        // ignore
      }
    }
  }

  private refresh(): void {
    if (this.stopped) {
      return;
    }
    const networks = snapshotObservedNetworks();
    const defaultNetId = readDefaultPhysicalNetId();
    this.applyActions(this.tracker.reconcile(networks, defaultNetId));
  }

  private applyActions(actions: NetworkReconcileActions): void {
    if (actions.cancelNetworkLost) {
      this.clearLostTimer();
    }
    if (actions.cancelNetworkChanged) {
      this.clearChangeTimer();
    }
    if (actions.cancelVpnLost) {
      this.clearVpnLostTimer();
    }
    if (actions.scheduleNetworkLost) {
      this.scheduleLostTimer();
    }
    if (actions.scheduleNetworkChanged) {
      this.scheduleChangeTimer();
    }
    if (actions.scheduleVpnLost) {
      this.scheduleVpnLostTimer();
    }
  }

  private scheduleLostTimer(): void {
    this.clearLostTimer();
    this.lostTimer = setTimeout((): void => {
      this.lostTimer = -1;
      if (this.stopped) {
        return;
      }
      if (hasPhysicalInternetNetwork()) {
        this.refresh();
        return;
      }
      this.tracker.markTerminated();
      this.clearTimers();
      hilog.info(LOG_DOMAIN, LOG_TAG, "all physical networks lost; disconnecting tunnel");
      this.callbacks.onNetworkLost("physical network unavailable");
    }, NETWORK_LOST_DEBOUNCE_MS);
  }

  private scheduleChangeTimer(): void {
    this.clearChangeTimer();
    this.changeTimer = setTimeout((): void => {
      this.changeTimer = -1;
      if (this.stopped || this.tracker.isLostPending()) {
        return;
      }
      if (!hasPhysicalInternetNetwork()) {
        this.refresh();
        return;
      }
      hilog.info(LOG_DOMAIN, LOG_TAG, "physical uplink changed; requesting tunnel reconnect");
      this.callbacks.onNetworkChanged();
    }, NETWORK_CHANGED_DEBOUNCE_MS);
  }

  private scheduleVpnLostTimer(): void {
    this.clearVpnLostTimer();
    this.vpnLostTimer = setTimeout((): void => {
      this.vpnLostTimer = -1;
      if (this.stopped) {
        return;
      }
      const networks = snapshotObservedNetworks();
      for (let i = 0; i < networks.length; i++) {
        if (networks[i].isVpn && networks[i].netId > 0) {
          this.refresh();
          return;
        }
      }
      this.tracker.markTerminated();
      this.clearTimers();
      hilog.warn(LOG_DOMAIN, LOG_TAG, "system tunnel interface disappeared; cleaning up");
      this.callbacks.onVpnLost();
    }, VPN_LOST_CONFIRM_MS);
  }

  private clearLostTimer(): void {
    if (this.lostTimer >= 0) {
      clearTimeout(this.lostTimer);
      this.lostTimer = -1;
    }
  }

  private clearChangeTimer(): void {
    if (this.changeTimer >= 0) {
      clearTimeout(this.changeTimer);
      this.changeTimer = -1;
    }
  }

  private clearVpnLostTimer(): void {
    if (this.vpnLostTimer >= 0) {
      clearTimeout(this.vpnLostTimer);
      this.vpnLostTimer = -1;
    }
  }

  private clearTimers(): void {
    this.clearLostTimer();
    this.clearChangeTimer();
    this.clearVpnLostTimer();
  }
}

/**
 * Lightweight UI-process observer used only when a `connect_on_demand` profile
 * disconnected because all physical networks disappeared. Fires once after a
 * short settle debounce when physical connectivity returns.
 */
export class PhysicalNetworkRestoreMonitor {
  private readonly onRestored: () => void;
  private netConn?: connection.NetConnection;
  private settleTimer: number = -1;
  private stopped: boolean = false;

  constructor(onRestored: () => void) {
    this.onRestored = onRestored;
  }

  public start(): void {
    if (this.stopped || this.netConn) {
      return;
    }
    if (hasPhysicalInternetNetwork()) {
      this.scheduleRestore();
    }
    try {
      const conn = connection.createNetConnection();
      this.netConn = conn;
      conn.on("netAvailable", (_net: connection.NetHandle): void => {
        if (!this.stopped && hasPhysicalInternetNetwork()) {
          this.scheduleRestore();
        }
      });
      conn.on("netCapabilitiesChange", (_info: connection.NetCapabilityInfo): void => {
        if (!this.stopped && hasPhysicalInternetNetwork()) {
          this.scheduleRestore();
        }
      });
      conn.on("netLost", (_net: connection.NetHandle): void => {
        if (!this.stopped && !hasPhysicalInternetNetwork()) {
          this.clearSettleTimer();
        }
      });
      conn.register((err: BusinessError): void => {
        if (err) {
          hilog.warn(
            LOG_DOMAIN,
            LOG_TAG,
            "register restore net monitor failed code=%{public}d",
            err.code,
          );
        }
      });
    } catch (err) {
      hilog.warn(LOG_DOMAIN, LOG_TAG, "create restore net monitor failed %{public}s", String(err));
    }
  }

  public stop(): void {
    if (this.stopped) {
      return;
    }
    this.stopped = true;
    this.clearSettleTimer();
    if (this.netConn) {
      const conn = this.netConn;
      this.netConn = undefined;
      try {
        conn.unregister((_err: BusinessError): void => {});
      } catch (_err) {
        // ignore
      }
    }
  }

  private scheduleRestore(): void {
    if (this.stopped || this.settleTimer >= 0) {
      return;
    }
    this.settleTimer = setTimeout((): void => {
      this.settleTimer = -1;
      if (this.stopped || !hasPhysicalInternetNetwork()) {
        return;
      }
      this.stop();
      this.onRestored();
    }, NETWORK_RESTORE_DEBOUNCE_MS);
  }

  private clearSettleTimer(): void {
    if (this.settleTimer >= 0) {
      clearTimeout(this.settleTimer);
      this.settleTimer = -1;
    }
  }
}
