import { spawn, type ChildProcess } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";
import { childEnv, type TempHome } from "./seed.js";

export interface WebServer {
  proc: ChildProcess;
  port: number;
  exchangeCode: string;
  launchUrl: string;
}

// Startup-wait budget (PBI 2026-12-04-08): shared runners occasionally take
// longer than the old 15 s to print the launch URL, so the launch wait is
// 30 s. Only the failure path gets slower: the fast path still resolves as
// soon as the URL line appears. The worst case per startWeb call stays
// bounded at LAUNCH_TIMEOUT_MS + READY_TIMEOUT_MS (30 s + 20 s = 50 s),
// under the 60 s per-test Playwright timeout so the stderr evidence below
// still surfaces. No inner retry loop: Playwright retries: 1 already reruns
// the whole test (including startWeb) once, so a helper-level retry would
// double-dip and risk blowing the test timeout.
const LAUNCH_TIMEOUT_MS = 30_000;
const READY_TIMEOUT_MS = 20_000;
const READY_POLL_MS = 200;
const LAUNCH_RE = /http:\/\/127\.0\.0\.1:(\d+)\/#exchange=([0-9a-fA-F]+)/;
// Failure evidence: the server's stderr is only visible through the thrown
// error (browser-side trace/screenshot/video cannot show it), so errors
// carry the last STDERR_TAIL_CHARS instead of the old 500-char window.
const STDERR_TAIL_CHARS = 4_000;

function stderrTail(stderr: string): string {
  return stderr.slice(-STDERR_TAIL_CHARS);
}

/** The repo's debug binary: the web helper launches it, tests may pre-step it. */
export const repoBinary = `${new URL("../../", import.meta.url).pathname}target/debug/saniwalens`;

export async function startWeb(
  home: TempHome,
  extraArgs: string[] = [],
  opts: { binary?: string } = {},
): Promise<WebServer> {
  // `binary` is the opt-in seam for red-evidence runs: point a current test
  // at a build of an older commit to prove the test fails without the fix.
  const bin = opts.binary ?? repoBinary;
  const proc = spawn(bin, ["web", "--no-open", "--port", "0", ...extraArgs], {
    env: childEnv(home),
    stdio: ["ignore", "pipe", "pipe"],
  });
  let stderr = "";
  const found = new Promise<WebServer>((resolve, reject) => {
    const timer = setTimeout(() => reject(new Error(`launch URL not seen; stderr=${stderrTail(stderr)}`)), LAUNCH_TIMEOUT_MS);
    proc.stderr?.on("data", (chunk: Buffer) => {
      stderr += chunk.toString();
      const m = LAUNCH_RE.exec(stderr);
      if (m) {
        clearTimeout(timer);
        resolve({
          proc,
          port: Number(m[1]),
          exchangeCode: m[2],
          launchUrl: m[0],
        });
      }
    });
    proc.on("error", reject);
    proc.on("exit", (code) => reject(new Error(`server exited early code=${code} stderr=${stderrTail(stderr)}`)));
  });
  const srv = await found;
  await waitForReady(srv.port);
  if (proc.exitCode !== null) {
    throw new Error(`server died after launch; stderr=${stderrTail(stderr)}`);
  }
  return srv;
}

async function waitForReady(port: number): Promise<void> {
  const deadline = Date.now() + READY_TIMEOUT_MS;
  for (;;) {
    try {
      const [root, app] = await Promise.all([
        fetch(`http://127.0.0.1:${port}/`),
        fetch(`http://127.0.0.1:${port}/assets/app.js`),
      ]);
      if (root.ok && app.ok) {
        return;
      }
    } catch {
      // Server not accepting connections yet, retry below.
    }
    if (Date.now() > deadline) {
      throw new Error(`server on port ${port} never served static assets`);
    }
    await delay(READY_POLL_MS);
  }
}

export async function stopWeb(srv: WebServer): Promise<void> {
  if (srv.proc.exitCode !== null) {
    return;
  }
  srv.proc.kill("SIGTERM");
  await delay(800);
  if (srv.proc.exitCode === null) {
    srv.proc.kill("SIGKILL");
    await delay(400);
  }
}

export function apiHeaders(token: string): Record<string, string> {
  return { "X-Saniwalens-Token": token, "Content-Type": "application/json" };
}
