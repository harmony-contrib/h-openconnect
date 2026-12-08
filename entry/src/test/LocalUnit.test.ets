import { describe, it, expect } from "@ohos/hypium";
import {
  buildVpnConfig,
  readOptionsJson,
  readPlatformSharedMemoryFds,
  readPlatformStartAttemptId,
  parseOptions,
} from "../main/ets/vpnability/VpnConfig";
import {
  ObservedNetwork,
  PhysicalNetworkStateTracker,
} from "../main/ets/vpnability/NetworkMonitor";
import { Want } from "@kit.AbilityKit";

export default function localUnitTest() {
  describe("VpnConfig", () => {
    it("mapsHeadendConfigurationWithoutSynthesis", 0, () => {
      const options = parseOptions(
        JSON.stringify({
          addresses: ["11.36.24.95/26"],
          routes: ["11.36.24.64/26"],
          excludedRoutes: ["192.168.3.0/24"],
          dnsAddresses: ["11.1.1.53"],
          searchDomains: ["corp.example"],
          mtu: 1309,
        }),
      );
      const config = buildVpnConfig(options);

      expect(config.addresses?.length).assertEqual(1);
      expect(config.routes?.length).assertEqual(2);
      expect(config.dnsAddresses?.length).assertEqual(1);
      expect(config.mtu).assertEqual(1309);
    });

    it("rejectsMissingAssignedAddress", 0, () => {
      let rejected = false;
      try {
        parseOptions(
          JSON.stringify({
            routes: ["0.0.0.0/0"],
            dnsAddresses: ["8.8.8.8"],
          }),
        );
      } catch (_err) {
        rejected = true;
      }
      expect(rejected).assertEqual(true);
    });

    it("rejectsEmptyRoutesInsteadOfPlatformDefaultRouteFallback", 0, () => {
      let rejected = false;
      try {
        buildVpnConfig(
          parseOptions(
            JSON.stringify({
              addresses: ["10.10.10.2/24"],
              routes: [],
              dnsAddresses: ["8.8.8.8"],
            }),
          ),
        );
      } catch (_err) {
        rejected = true;
      }
      expect(rejected).assertEqual(true);
    });

    it("rejectsMalformedOptionsInsteadOfUsingDefaults", 0, () => {
      let rejected = false;
      try {
        parseOptions("{not-json");
      } catch (_err) {
        rejected = true;
      }
      expect(rejected).assertEqual(true);
    });

    it("readsDirectVpnExtensionWant", 0, () => {
      const want = {
        parameters: {
          optionsJson: '{"addresses":["10.0.0.2/24"]}',
          hopenconnectStartAttemptId: "attempt-direct",
        },
        fds: {
          hopenconnectPlatformAshmem: 21,
          hopenconnectPlatformNotification: 22,
        },
      } as Want;

      const sharedMemory = readPlatformSharedMemoryFds(want);
      expect(readOptionsJson(want)).assertEqual('{"addresses":["10.0.0.2/24"]}');
      expect(readPlatformStartAttemptId(want)).assertEqual("attempt-direct");
      expect(sharedMemory?.ashmemFd).assertEqual(21);
      expect(sharedMemory?.notificationFd).assertEqual(22);
    });

    it("readsFirstAuthorizationVpnExtensionWant", 0, () => {
      const want = {
        parameters: {
          callingUid: 20010048,
          callingPid: 1234,
          myParams: {
            optionsJson: '{"addresses":["10.0.0.2/24"]}',
            hopenconnectStartAttemptId: "attempt-first-authorization",
            hopenconnectPlatformAshmem: {
              type: "FD",
              value: 31,
            },
            hopenconnectPlatformNotification: {
              type: "FD",
              value: 32,
            },
          },
        },
      } as Want;

      const sharedMemory = readPlatformSharedMemoryFds(want);
      expect(readOptionsJson(want)).assertEqual('{"addresses":["10.0.0.2/24"]}');
      expect(readPlatformStartAttemptId(want)).assertEqual("attempt-first-authorization");
      expect(sharedMemory?.ashmemFd).assertEqual(31);
      expect(sharedMemory?.notificationFd).assertEqual(32);
    });

    it("rejectsMalformedNestedFileDescriptors", 0, () => {
      const want = {
        parameters: {
          myParams: {
            optionsJson: '{"addresses":["10.0.0.2/24"]}',
            hopenconnectPlatformAshmem: {
              type: "not-an-fd",
              value: 31,
            },
            hopenconnectPlatformNotification: {
              type: "FD",
              value: -1,
            },
          },
        },
      } as Want;

      expect(readPlatformSharedMemoryFds(want) === undefined).assertEqual(true);
    });

    it("acceptsDescriptorFreeAuthorizationBootstrapAsPending", 0, () => {
      const want = {
        parameters: {
          callingUid: 20010048,
          callingPid: 1234,
        },
      } as Want;

      expect(readPlatformSharedMemoryFds(want) === undefined).assertEqual(true);
    });
  });

  describe("PhysicalNetworkStateTracker", () => {
    it("schedulesLossWhenAllPhysicalUplinksDisappear", 0, () => {
      const tracker = new PhysicalNetworkStateTracker();
      const wifi: ObservedNetwork = {
        netId: 101,
        isVpn: false,
        hasInternet: true,
        linkSignature: "wlan0:192.168.1.10/24",
      };
      const vpn: ObservedNetwork = {
        netId: 200,
        isVpn: true,
        hasInternet: true,
        linkSignature: "",
      };

      const init = tracker.initialize([wifi, vpn], 101);
      expect(init.scheduleNetworkLost).assertEqual(false);
      expect(init.scheduleNetworkChanged).assertEqual(false);

      // Only the VPN network remains -> physical network is completely lost.
      const lost = tracker.reconcile([vpn], 0);
      expect(lost.scheduleNetworkLost).assertEqual(true);
      expect(lost.cancelNetworkChanged).assertEqual(true);
      expect(tracker.isLostPending()).assertEqual(true);
    });

    it("cancelsLossDebounceAndEmitsSingleSwitchOnWifiToCellularHandoff", 0, () => {
      const tracker = new PhysicalNetworkStateTracker();
      const wifi: ObservedNetwork = {
        netId: 101,
        isVpn: false,
        hasInternet: true,
        linkSignature: "wlan0:192.168.1.10/24",
      };
      const cellular: ObservedNetwork = {
        netId: 105,
        isVpn: false,
        hasInternet: true,
        linkSignature: "rmnet0:10.20.30.40/32",
      };
      const vpn: ObservedNetwork = {
        netId: 200,
        isVpn: true,
        hasInternet: true,
        linkSignature: "",
      };

      tracker.initialize([wifi, vpn], 101);
      const briefGap = tracker.reconcile([vpn], 0);
      expect(briefGap.scheduleNetworkLost).assertEqual(true);

      const handoff = tracker.reconcile([cellular, vpn], 105);
      expect(handoff.cancelNetworkLost).assertEqual(true);
      expect(handoff.scheduleNetworkChanged).assertEqual(true);
      expect(tracker.isLostPending()).assertEqual(false);
    });

    it("detectsLinkAddressChangeAndIgnoresValidatedOnlyNoise", 0, () => {
      const tracker = new PhysicalNetworkStateTracker();
      const initialWifi: ObservedNetwork = {
        netId: 101,
        isVpn: false,
        hasInternet: true,
        linkSignature: "wlan0:192.168.1.10/24",
      };
      tracker.initialize([initialWifi], 101);

      // Same netId + same linkSignature (e.g. NET_CAPABILITY_VALIDATED toggled) -> no-op.
      const unchanged = tracker.reconcile([initialWifi], 101);
      expect(unchanged.scheduleNetworkChanged).assertEqual(false);
      expect(unchanged.scheduleNetworkLost).assertEqual(false);

      // DHCP renewed a new address on the same interface -> network changed.
      const renewedWifi: ObservedNetwork = {
        netId: 101,
        isVpn: false,
        hasInternet: true,
        linkSignature: "wlan0:192.168.1.42/24",
      };
      const renewed = tracker.reconcile([renewedWifi], 101);
      expect(renewed.scheduleNetworkChanged).assertEqual(true);
    });

    it("detectsSystemVpnRevocationOnlyAfterVpnObserved", 0, () => {
      const tracker = new PhysicalNetworkStateTracker();
      const wifi: ObservedNetwork = {
        netId: 101,
        isVpn: false,
        hasInternet: true,
        linkSignature: "wlan0:192.168.1.10/24",
      };
      const vpn: ObservedNetwork = {
        netId: 200,
        isVpn: true,
        hasInternet: true,
        linkSignature: "",
      };

      // Before VPN net appears, absence of VPN does not trigger revocation.
      const beforeVpn = tracker.initialize([wifi], 101);
      expect(beforeVpn.scheduleVpnLost).assertEqual(false);

      // VPN appears.
      const vpnUp = tracker.reconcile([wifi, vpn], 101);
      expect(vpnUp.scheduleVpnLost).assertEqual(false);

      // VPN disappears -> schedules revocation check.
      const vpnDown = tracker.reconcile([wifi], 101);
      expect(vpnDown.scheduleVpnLost).assertEqual(true);
      expect(tracker.isVpnLostPending()).assertEqual(true);

      // If VPN immediately comes back, cancels revocation check.
      const vpnRecovered = tracker.reconcile([wifi, vpn], 101);
      expect(vpnRecovered.cancelVpnLost).assertEqual(true);
      expect(tracker.isVpnLostPending()).assertEqual(false);
    });
  });
}
