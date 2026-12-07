import { vpnExtension } from "@kit.NetworkKit";
import { hilog } from "@kit.PerformanceAnalysisKit";
import hopenconnectUi from "libhopenconnect_ui.so";
import { describeError } from "../common/Errors";
import { buildVpnBootstrapWant, HOpenPlatformSharedMemoryFds } from "./VpnConfig";

const LOG_DOMAIN: number = 0x0000;
const LOG_TAG: string = "HOpenConnectVpn";

/**
 * Start the real system VPN Extension without descriptors, then transfer the
 * existing ashmem descriptors over the one-time native handoff channel.
 *
 * Some emulator VPN dispatchers acknowledge an FD-bearing Want but never
 * create the Extension process. Keeping descriptors out of the system start
 * also avoids making NetManager the owner of application session transport.
 *
 * Importantly, on API 24+ first-time VPN authorization, `com.ohos.vpndialog`
 * launches the VPN Extension directly when the user taps Allow while the
 * caller's `startVpnExtensionAbility()` Promise remains pending indefinitely
 * (on both Allow and Cancel). Starting the abstract-socket handoff sender
 * concurrently with `startVpnExtensionAbility()` ensures:
 * - First-time Allow completes the FD handoff immediately as soon as the
 *   Extension connects, without waiting on the stuck dialog Promise.
 * - First-time Cancel never blocks `awaitPlatformVpnStart()`, which enforces
 *   the 120s global startup deadline and cancels the handoff waiter cleanly.
 * - Immediate system rejections cancel the handoff waiter and fail the
 *   unattached attempt right away.
 */
export async function startVpnExtensionWithHandoff(
  optionsJson: string,
  attemptId: string,
  sharedMemory: HOpenPlatformSharedMemoryFds,
): Promise<void> {
  let handoffToken: string;
  try {
    handoffToken = hopenconnectUi.preparePlatformVpnHandoff(attemptId);
  } catch (err) {
    throw new Error(describeError(err) || "prepare VPN session FD handoff failed");
  }

  hilog.info(LOG_DOMAIN, LOG_TAG, "sending VPN session FD handoff attempt %{public}s", attemptId);
  void hopenconnectUi
    .sendPlatformVpnHandoff(
      sharedMemory.ashmemFd,
      sharedMemory.notificationFd,
      attemptId,
      optionsJson,
    )
    .then((sent: boolean): void => {
      if (sent) {
        hilog.info(
          LOG_DOMAIN,
          LOG_TAG,
          "VPN session FD handoff completed attempt %{public}s",
          attemptId,
        );
      }
    })
    .catch((err: Error): void => {
      const message = describeError(err) || "VPN session FD handoff failed";
      hilog.warn(
        LOG_DOMAIN,
        LOG_TAG,
        "VPN session FD handoff failed attempt %{public}s %{public}s",
        attemptId,
        message,
      );
      try {
        hopenconnectUi.failUnattachedPlatformVpnStart(attemptId, message);
      } catch (_innerErr) {
        // ignore if already terminal or superseded
      }
    });

  hilog.info(
    LOG_DOMAIN,
    LOG_TAG,
    "dispatching descriptor-free system VPN bootstrap attempt %{public}s",
    attemptId,
  );
  void vpnExtension
    .startVpnExtensionAbility(buildVpnBootstrapWant(attemptId, handoffToken))
    .then((): void => {
      hilog.info(LOG_DOMAIN, LOG_TAG, "system VPN bootstrap accepted attempt %{public}s", attemptId);
    })
    .catch((err: Error): void => {
      const message = describeError(err) || "start VPN Extension with session handoff failed";
      hilog.warn(
        LOG_DOMAIN,
        LOG_TAG,
        "system VPN bootstrap rejected attempt %{public}s %{public}s",
        attemptId,
        message,
      );
      try {
        hopenconnectUi.cancelPlatformVpnHandoff(attemptId);
      } catch (_cancelErr) {
        // ignore
      }
      try {
        hopenconnectUi.failUnattachedPlatformVpnStart(attemptId, message);
      } catch (_innerErr) {
        // ignore if already terminal or superseded
      }
    });
}
