// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type { Channel, MeterFrame } from "@sonarithm/ipc";
import { METERS } from "@sonarithm/ipc";

/** The channel whose messages are bytes, not events. */
export const METER_CHANNEL: Channel = "meters";

/** A meter frame in the bytes of `crates/sonarithm-app/src/ipc/meters.rs`. */
export function meterBytes({
  seq = 0,
  positionS = 0,
  peak = [0, 0],
  limiting = false,
  last = false,
}: Partial<MeterFrame>): ArrayBuffer {
  const buffer = new ArrayBuffer(METERS.bytes);
  const data = new DataView(buffer);
  for (let i = 0; i < METERS.magic.length; i += 1) {
    data.setUint8(METERS.offset.magic + i, METERS.magic.charCodeAt(i));
  }
  const flags =
    (limiting ? METERS.flagLimiting : 0) | (last ? METERS.flagLast : 0);
  data.setUint16(METERS.offset.version, METERS.version, true);
  data.setUint16(METERS.offset.flags, flags, true);
  data.setBigUint64(METERS.offset.seq, BigInt(seq), true);
  data.setFloat64(METERS.offset.position, positionS, true);
  data.setFloat32(METERS.offset.peakLeft, peak[0], true);
  data.setFloat32(METERS.offset.peakRight, peak[1], true);
  return buffer;
}
