import assert from "node:assert/strict";
import { createRequire } from "node:module";
import { mkdtemp, readFile, writeFile } from "node:fs/promises";
import path from "node:path";
import { pathToFileURL } from "node:url";

const [cli, sdkPackage, parent, image] = process.argv.slice(2);
assert(cli && sdkPackage && parent && image, "Usage: node tool-outputs.mjs <cli> <SDK package.json> <fixture parent> <PNG>");
const { query } = await import(pathToFileURL(createRequire(sdkPackage).resolve("@anthropic-ai/claude-agent-sdk")));
const cwd = await mkdtemp(path.join(parent, "SDK 工具-"));
const config = await mkdtemp(path.join(parent, "output-config-"));
const notebook = JSON.stringify({
  nbformat: 4, nbformat_minor: 5, metadata: { language_info: { name: "python" } },
  cells: [{ cell_type: "code", source: ["print(1)"], outputs: [], execution_count: null, metadata: {}, id: "cell-a" }]
});
await writeFile(path.join(cwd, "sample.ipynb"), notebook);
await writeFile(path.join(cwd, "source.txt"), "alpha\nBRIDGE_OUTPUT\nomega\n");
await writeFile(path.join(cwd, "sample.png"), await readFile(image));
const success = "[Console]::Out.WriteLine('good'); [Console]::Error.WriteLine('note')";
const failure = "[Console]::Out.WriteLine('partial'); exit 7";
const tools = ["Read", "Write", "Edit", "Glob", "Grep", "NotebookEdit", "Bash"];
const prompt = [
  "You are checking tool integration. Work only in the current scratch directory. Perform ALL of these steps using exactly the indicated tools.",
  "Call Glob for *.txt, Grep for BRIDGE_OUTPUT in source.txt with output_mode content, Read source.txt, Read sample.png and Read sample.ipynb. Use parallel calls for independent reads.",
  "Use NotebookEdit on sample.ipynb, replacing cell-a source with print(2). Use Edit on source.txt to replace alpha with beta. Use Write to create result.txt with text done.",
  "Use Bash for exactly these two PowerShell commands as two separate calls without any modification. The intentional exit 7 is expected, do not retry.",
  success, failure, "Return OK after the calls."
].join("\n");
const calls = new Map();
const seen = new Set();
const abortController = new AbortController();
const timeout = setTimeout(() => abortController.abort(), 150_000);
const worker = query({ prompt, options: {
  pathToClaudeCodeExecutable: cli, cwd, model: "sonnet", effort: "low", maxTurns: 18, abortController,
  env: { ...process.env, CLAUDE_CONFIG_DIR: config }, tools, settingSources: [], permissionMode: "acceptEdits",
  canUseTool: async (name, input) => name === "Bash" && [success, failure].includes(input.command)
    ? { behavior: "allow", updatedInput: input }
    : { behavior: "deny", message: "Only the two exact fixture commands are allowed." }
} });
let final;
try {
  for await (const event of worker) {
    if (event.type === "result") final = event;
    if (!Array.isArray(event.message?.content)) continue;
    for (const part of event.message.content) {
      if (part.type === "tool_use") calls.set(part.id, part);
      if (part.type !== "tool_result") continue;
      const call = calls.get(part.tool_use_id);
      assert(call, "unmatched tool result");
      const { name, input } = call;
      const result = event.tool_use_result;
      console.log(JSON.stringify({ tool: name, error: !!part.is_error, keys: Object.keys(result ?? {}).slice(0, 12) }));
      if (name === "Bash" && input.command === failure) {
        assert(part.is_error);
        assert.match(JSON.stringify(part.content), /Exit code 7/);
        assert.equal(result?.stdout, undefined);
        seen.add("exit");
        continue;
      }
      assert(!part.is_error, name + " failed");
      assert(result && typeof result === "object", name + " output missing");
      if (name === "Read") {
        if (result.type === "text") assert.match(result.file.content, /BRIDGE_OUTPUT/);
        if (result.type === "image") assert(result.file.dimensions.originalWidth > 0);
        if (result.type === "notebook") assert.equal(result.file.cells[0].cell_id, "cell-a");
        seen.add(result.type);
      }
      if (name === "Glob") assert(result.filenames.some(p => p.endsWith("source.txt")));
      if (name === "Grep") assert.match(result.content, /BRIDGE_OUTPUT/);
      if (name === "Edit") {
        assert.equal(input.replace_all, false);
        assert.match(result.originalFile, /^alpha/);
        assert(result.structuredPatch[0].lines.includes("+beta"));
      }
      if (name === "Write") assert.equal(result.type, "create");
      if (name === "NotebookEdit") {
        assert.equal(result.original_file, notebook);
        assert.equal(result.old_source, "print(1)");
        assert.equal(result.updated_file, await readFile(path.join(cwd, "sample.ipynb"), "utf8"));
      }
      if (name === "Bash") {
        assert.equal(result.stdout, "good");
        assert.equal(result.stderr, "note");
      }
      seen.add(name);
    }
  }
} finally {
  clearTimeout(timeout);
  worker.close();
}
assert(final && !final.is_error, "incomplete SDK turn");
for (const item of [...tools, "text", "image", "notebook", "exit"]) assert(seen.has(item), item + " was not verified");
assert.match(await readFile(path.join(cwd, "source.txt"), "utf8"), /^beta/);
assert.equal((await readFile(path.join(cwd, "result.txt"), "utf8")).trim(), "done");
console.log(JSON.stringify({ session: final.session_id, verified: [...seen] }));
