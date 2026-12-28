// SPDX-FileCopyrightText: 2026 SONARITHM contributors
// SPDX-License-Identifier: MIT OR Apache-2.0

import type {
  Event,
  LiveOutputEnd,
  LiveOutputInfo,
  LiveOutputKind,
  LiveOutputTarget,
  MockHandlers,
} from "@sonarithm/ipc";
import { IpcFailure } from "@sonarithm/ipc";

function refuse(code: string, message: string): never {
  throw new IpcFailure({ code, message, hint: null, pointer: null });
}

/** The address of an OSC target as the app core understands it, and whether it is elsewhere. */
function describe(target: LiveOutputTarget): LiveOutputInfo {
  if (target.kind === "midi") return { target, network: false };
  const address = target.address.trim().replace(/^localhost:/, "127.0.0.1:");
  const [, first, port] = /^(\d+)\.\d+\.\d+\.\d+:(\d+)$/.exec(address) ?? [];
  if (first === undefined || port === undefined) {
    refuse(
      "SNR-APP-110",
      "Type an IP address and a port, such as 127.0.0.1:57120.",
    );
  }
  if (["0", "224", "255"].includes(first) || port === "0") {
    refuse(
      "SNR-APP-110",
      "Type the address of one computer, and a port from 1 to 65535.",
    );
  }
  return { target: { kind: "osc", address }, network: first !== "127" };
}

export interface MockOutputs {
  readonly handlers: MockHandlers;
  /** What was opened, in order: the only thing that would reach a port or a socket. */
  readonly opened: readonly LiveOutputTarget[];
  /** Plugs MIDI devices in or out. */
  readonly plug: (ports: readonly string[]) => void;
  /** The next output cannot be opened. */
  readonly block: () => void;
  /** An output closes by itself. */
  readonly end: (kind: LiveOutputKind, reason: LiveOutputEnd) => void;
}

/**
 * Live output as the app core keeps it (C04-T09; ADR-0017 "Live output"): only the token of
 * the newest offer opens something, and only once.
 */
export function mockOutputs(emit: (event: Event) => void): MockOutputs {
  const opened: LiveOutputTarget[] = [];
  let open: LiveOutputInfo[] = [];
  let ports: readonly string[] = [];
  let offer: {
    readonly token: number;
    readonly output: LiveOutputInfo;
  } | null = null;
  let nextToken = 1;
  let blocked = false;
  const reply = (listed = false) => ({
    reply: "live_outputs" as const,
    outputs: [...open],
    ports: listed ? [...ports] : null,
    portsError: null,
  });
  return {
    opened,
    plug: (next) => {
      ports = next;
    },
    block: () => {
      blocked = true;
    },
    end: (kind, reason) => {
      open = open.filter(({ target }) => target.kind !== kind);
      const message = "It ended.";
      emit({
        event: "live_output_closed",
        kind,
        reason,
        error: { code: "SNR-APP-111", message, hint: null, pointer: null },
      });
    },
    handlers: {
      live_outputs: ({ args }) => reply(args.ports),
      live_output_offer: ({ args }) => {
        const output = describe(args.target);
        const token = nextToken;
        nextToken += 1;
        offer = { token, output };
        return { reply: "live_output_offer" as const, token, ...output };
      },
      live_output_open: ({ args }) => {
        const taken = offer;
        if (taken?.token !== args.token) {
          refuse(
            "SNR-APP-111",
            "This choice was used already, or there is a newer one.",
          );
        }
        offer = null;
        const { target } = taken.output;
        if (target.kind === "midi" && ports[target.port] !== target.name) {
          refuse(
            "SNR-APP-111",
            "The MIDI ports have changed. Look for them again, then choose one.",
          );
        }
        if (blocked) {
          blocked = false;
          refuse(
            "SNR-APP-111",
            "This computer does not allow sending to that address. It may stand for a whole network, or a firewall blocks it. Type the address of one computer.",
          );
        }
        opened.push(target);
        open = [...open, taken.output];
        return reply();
      },
      live_output_close: ({ args }) => {
        open = open.filter(
          ({ target }) => args.kind !== null && target.kind !== args.kind,
        );
        return reply();
      },
    },
  };
}
