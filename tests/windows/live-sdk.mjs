import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { mkdtemp, readFile, stat, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";

const [cli, sdkPackage, parent, image] = process.argv.slice(2);
process.on("uncaughtException", (error) => {
  console.error(String(error));
  process.exitCode = 1;
});
assert(cli && sdkPackage && parent && image, "Usage: node live-sdk.mjs <cli> <SDK package.json> <fixture parent> <PNG>");
const require = createRequire(sdkPackage);
const { query } = await import(pathToFileURL(require.resolve("@anthropic-ai/claude-agent-sdk")));
const fixture = await mkdtemp(path.join(parent, "中文 项目-"));
const config = await mkdtemp(path.join(parent, "sdk-config-"));
const nonce = `BRIDGE-${Date.now()}`;
await writeFile(path.join(fixture, "输入 文件.txt"), nonce);
await writeFile(path.join(fixture, "色块 图片.png"), await readFile(image));

async function turn(prompt, additional = {}, onMessage = async () => {}) {
  const approvals = [];
  const observed = new Set();
  const abortController = new AbortController();
  const deadline = setTimeout(() => abortController.abort(), 90_000);
  let final;
  const options = {
    model: "sonnet", effort: "low", cwd: fixture, pathToClaudeCodeExecutable: cli,
    settingSources: [], abortController, permissionMode: "acceptEdits", maxTurns: 16,
    env: { ...process.env, CLAUDE_CONFIG_DIR: config },
    canUseTool: async (name, input) => {
      approvals.push(name);
      const command = input.command ?? "";
      const allowed = name === "Bash" && (
        command.includes("Get-Location") && /^\s*\(Get-Location\)\.Path\s*$/i.test(command) ||
        command === cancelCommand
      );
      return allowed ? { behavior: "allow", updatedInput: input } : { behavior: "deny", message: "Only the exact test commands are allowed" };
    },
    ...additional
  };
  const worker = query({ prompt, options });
  try {
    for await (const message of worker) {
      for (const part of message.message?.content ?? []) {
        if (part.type === "tool_use") observed.add(part.name);
      }
      if (message.type === "result") final = message;
      await onMessage(message, worker);
    }
    assert(final, "missing result");
    return { final, observed, approvals };
  } finally {
    clearTimeout(deadline);
    worker.close();
  }
}

const cancelCommand = "[IO.File]::WriteAllText((Join-Path (Get-Location) 'armed.txt'), 'armed'); Start-Sleep -Seconds 20; [IO.File]::WriteAllText((Join-Path (Get-Location) 'late.txt'), 'late')";
const first = await turn([
  "Use Windows tools in this scratch project only. Call Read on '输入 文件.txt' and '色块 图片.png'.",
  "Write '输出 文件.txt' with text 'replace-me' then Read it then Edit it to 'done-on-windows'.",
  "Use the shell tool with this exact PowerShell command, without quoting or additions: (Get-Location).Path",
  "In the final response include the input file token and the colors from left to right, in English.",
].join("\n"));
assert.equal(first.final.is_error, false);
assert(first.final.result.includes(nonce));
assert.match(first.final.result, /red[\s\S]*blue/i);
for (const tool of ["Read", "Write", "Edit", "Bash"]) assert(first.observed.has(tool), `missing tool ${tool}`);
assert(first.approvals.includes("Bash"));
assert.equal(await readFile(path.join(fixture, "输出 文件.txt"), "utf8"), "done-on-windows");
console.log(JSON.stringify({ phase: "local-tools", id: first.final.session_id, tools: [...first.observed], fixture }));

const resumed = await turn("Return the token from the first file you read in the prior turn, without reading it again.", { resume: first.final.session_id });
assert.equal(resumed.final.session_id, first.final.session_id);
assert(resumed.final.result.includes(nonce));
assert.equal(resumed.observed.size, 0);
console.log(JSON.stringify({ phase: "resume", id: resumed.final.session_id }));

let cancelled = false;
const arming = path.join(fixture, "armed.txt");
const late = path.join(fixture, "late.txt");
await turn(`Execute this exact command using the shell tool: ${cancelCommand}\nDo not change the command.`, {}, async (message, worker) => {
  if (cancelled || !message.message?.content?.some((part) => part.type === "tool_use" && part.input?.command === cancelCommand)) return;
  const deadline = Date.now() + 7000;
  while (Date.now() < deadline) {
    const marker = await readFile(arming, "utf8").catch(() => "");
    if (marker === "armed") break;
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
  assert.equal(await readFile(arming, "utf8"), "armed");
  cancelled = true;
  await worker.interrupt();
}).catch((error) => {
  if (!cancelled || !String(error).includes("[ede_diagnostic]")) throw error;
  console.log(JSON.stringify({ phase: "interrupt-result", sdkReportedDiagnostic: true }));
});
assert(cancelled, "the authorised shell command was never running");
await assert.rejects(stat(late), { code: "ENOENT" });
console.log(JSON.stringify({ phase: "cancel", commandStarted: true, lateWrite: false }));
