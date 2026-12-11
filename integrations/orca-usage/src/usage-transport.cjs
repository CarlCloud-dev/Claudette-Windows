const { execFile, spawn } = require("node:child_process");
const { once } = require("node:events");
const { mkdtemp, rm } = require("node:fs/promises");
const { homedir, tmpdir } = require("node:os");
const { join, win32 } = require("node:path");
const { createInterface } = require("node:readline");
const { promisify } = require("node:util");

const QUERY_TIMEOUT_MS = 35_000;
const EXIT_GRACE_MS = 1_500;
const execFileAsync = promisify(execFile);
const SYSTEM_DIRECTORY = join(process.env.SystemRoot ?? "C:\\Windows", "System32");
const CLI_ARGS = [
  "-p", "--input-format", "stream-json", "--output-format", "stream-json", "--verbose",
  "--no-session-persistence", "--strict-mcp-config", "--setting-sources=", "--tools=",
  "--permission-mode", "plan",
];

function defaultExecutable() {
  const localAppData = process.env.LOCALAPPDATA ?? join(homedir(), "AppData", "Local");
  return join(localAppData, "Programs", "Claudette-Windows", "claudette.exe");
}

function configuredExecutable(settings, target) {
  if (process.platform !== "win32" || target?.runtime !== "host") return null;
  const managedAccount = settings.activeClaudeManagedAccountIdsByRuntime?.host ?? settings.activeClaudeManagedAccountId;
  const command = settings.agentCmdOverrides?.claude?.trim().replace(/^"(.*)"$/, "$1");
  const executable = defaultExecutable();
  if (managedAccount || !command || win32.normalize(command).toLowerCase() !== executable.toLowerCase()) return null;
  return executable;
}

function askClaude(child, signal) {
  return new Promise((resolve, reject) => {
    const output = createInterface({ input: child.stdout });
    let phase = "initialize";
    let account;
    let settled = false;
    const timer = setTimeout(() => finish(new Error("额度查询超时")), QUERY_TIMEOUT_MS);
    const abort = () => finish(signal.reason);

    function finish(error, data) {
      if (settled) return;
      settled = true;
      clearTimeout(timer);
      signal?.removeEventListener("abort", abort);
      output.close();
      child.stdout.resume();
      if (error) reject(error);
      else resolve(data);
    }

    function send() {
      const request = { type: "control_request", request_id: phase, request: { subtype: phase } };
      child.stdin.write(JSON.stringify(request) + "\n");
    }

    child.once("error", () => finish(new Error("无法启动 Claudette")));
    child.stdin.on("error", () => finish(new Error("Claudette 连接提前关闭")));
    child.once("close", () => finish(new Error("Claudette 未返回额度")));
    output.on("line", (line) => {
      let message;
      try {
        message = JSON.parse(line);
      } catch {
        return;
      }
      const reply = message?.response;
      if (message?.type !== "control_response" || reply?.request_id !== phase) return;
      if (reply.subtype !== "success") {
        finish(new Error(phase === "initialize" ? "Claude 初始化失败" : "Claude 额度查询失败"));
        return;
      }
      if (phase === "initialize") {
        account = reply.response?.account;
        phase = "get_usage";
        send();
      } else {
        finish(null, { account, usage: reply.response });
      }
    });
    signal?.addEventListener("abort", abort, { once: true });
    if (signal?.aborted) abort();
    else send();
  });
}

async function stopQuery(child, closed) {
  child.stdin.end();
  const stop = setTimeout(() => {
    if (child.pid && child.exitCode === null && child.signalCode === null) {
      void execFileAsync(join(SYSTEM_DIRECTORY, "taskkill.exe"), ["/PID", String(child.pid), "/T", "/F"], {
        timeout: 4_000,
        windowsHide: true,
      }).catch(() => { if (child.exitCode === null) child.kill(); });
    }
  }, EXIT_GRACE_MS);
  try {
    await closed;
  } finally {
    clearTimeout(stop);
  }
}

async function usageEnvironment() {
  const env = Object.fromEntries(Object.entries(process.env).filter(([name]) =>
    !/^(ANTHROPIC_.*|CLAUDECODE|CLAUDE_CODE_ENTRYPOINT|CLAUDE_CODE_OAUTH_TOKEN|CLAUDETTE_(HOST|REMOTE_CLAUDE|SSH|FORWARD_ENV|FORWARD_CLAUDE_ENV))$/i.test(name)
  ));
  if (!process.env.ProgramData) {
    const { stdout } = await execFileAsync(join(SYSTEM_DIRECTORY, "reg.exe"), [
      "query", "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Shell Folders",
      "/v", "Common AppData",
    ], { timeout: 4_000, windowsHide: true });
    const folder = stdout.match(/^\s*Common AppData\s+REG_SZ\s+(.+)$/im)?.[1]?.trim();
    if (!folder) throw new Error("无法读取 Windows ProgramData 路径");
    env.ProgramData = folder;
  }
  return env;
}

async function queryUsage({ executable = defaultExecutable(), signal } = {}) {
  if (process.platform !== "win32") throw new Error("此入口需要 Windows 版 Claudette");
  signal?.throwIfAborted();
  const env = await usageEnvironment();
  const workspace = await mkdtemp(join(tmpdir(), "claudette-orca-usage-"));
  try {
    signal?.throwIfAborted();
    const child = spawn(executable, CLI_ARGS, { cwd: workspace, env, windowsHide: true, stdio: ["pipe", "pipe", "ignore"] });
    const closed = once(child, "close").catch(() => {});
    try {
      return await askClaude(child, signal);
    } finally {
      await stopQuery(child, closed);
    }
  } finally {
    void rm(workspace, { recursive: true, force: true, maxRetries: 8, retryDelay: 200 }).catch(() => {});
  }
}

function nativeWindows(usage) {
  const windows = usage?.rate_limits ?? {};
  const byModel = Array.isArray(windows.limits) ? windows.limits.filter((item) => {
    const model = item?.scope?.model;
    return /fable/i.test(`${model?.id ?? ""} ${model?.display_name ?? ""}`);
  }) : [];
  const normalize = (window) => window && {
    used_percentage: window.utilization_precise ?? window.utilization
      ?? window.percent_precise ?? window.percent ?? window.used_percentage,
    resets_at: window.resets_at,
  };
  const fableWindows = [...byModel, windows.seven_day_fable, windows.fable_weekly, windows.fable_seven_day]
    .map(normalize);
  return {
    session: normalize(windows.five_hour),
    weekly: normalize(windows.seven_day),
    fable: fableWindows.find((window) => Number.isFinite(window?.used_percentage))
      ?? fableWindows.find((window) => Number.isFinite(Date.parse(window?.resets_at ?? ""))),
  };
}

module.exports = { configuredExecutable, nativeWindows, queryUsage };
