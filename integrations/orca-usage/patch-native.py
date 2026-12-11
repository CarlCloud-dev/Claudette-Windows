import argparse
import hashlib
import json
import os
import shutil
import struct
from pathlib import Path


VERSION = "1.4.301"
ORIGINAL_SHA256 = "602e004fe0a6ac364d7a697d85f27c0b169021ccd78ed450ee254a2a929c69de"
FUSE_SENTINEL = b"dL7pKGdnNz796PbbjQWNKmHXBZaB9tsX"
MAIN = "out/main/main-runtime.js"
FETCHER = "out/main/chunks/main-lazy-vault-usage-Cg9McngC.js"
TRANSPORT = "out/main/claudette-usage-transport.cjs"
MARKER = "claudetteUsageResolver"
ACTIVE_FETCH_GUARDS = (
    "this.isClaudeOAuthUsageEnabled()?this.withFetchingStatus(e,`claude`)",
    "resolveClaudeFetchApply(e,t){if(!this.isClaudeOAuthUsageEnabled())",
    "H=O||!this.isClaudeOAuthUsageEnabled()",
    "let a=this.isClaudeOAuthUsageEnabled(),o=this.claudeFetchTarget",
    "this.rememberClaudeAuthSnapshot(c,s,o),!a||!this.isClaudeOAuthUsageEnabled()",
    'filter(([e])=>e!==`claude`||this.isClaudeOAuthUsageEnabled())',
    "requestUsageReading(e,t={}){if(e===`claude`&&!this.isClaudeOAuthUsageEnabled())",
)
FETCHER_ADAPTER = """
if (e?.authPreparation?.claudetteExecutable) {
  if (e.signal?.aborted) return a.aA();
  try {
    const transport = require("../claudette-usage-transport.cjs");
    const {account, usage} = await transport.queryUsage({
      executable: e.authPreparation.claudetteExecutable,
      signal: e.signal,
    });
    const windows = transport.nativeWindows(usage);
    const session = a.fA(windows.session, 300);
    const weekly = a.fA(windows.weekly, 10080);
    const fableWeekly = a.fA(windows.fable, 10080);
    if (!session && !weekly && !fableWeekly) throw new Error("Claude 没有返回可用的额度窗口");
    const plan = String(account?.subscriptionType ?? "").trim().toLowerCase().replace(/^claude[ _-]+/, "");
    const planType = ["pro", "max", "team", "enterprise"].includes(plan) ? plan : undefined;
    return {
      provider: "claude", session, weekly, fableWeekly, monthly: null,
      extraUsage: ju(usage.rate_limits),
      ...(planType ? { planType } : {}),
      updatedAt: Date.now(), error: null, status: "ok",
      usageMetadata: { authProvenance: "system" },
    };
  } catch (error) {
    if (e.signal?.aborted) return a.aA();
    return a.cA("error", error instanceof Error ? error.message : "Claudette 额度不可用",
      {failureKind: "usage-unavailable", attemptedSources: []});
  }
}
"""


def digest(data):
    return hashlib.sha256(data).hexdigest()


def file_digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def entries(node, prefix=""):
    for name, item in node.get("files", {}).items():
        key = prefix + name
        if "files" in item:
            yield from entries(item, key + "/")
        else:
            yield key, item


def read_asar(path):
    data = path.read_bytes()
    first, header_size, payload_size, json_size = struct.unpack_from("<4I", data)
    if first != 4 or payload_size + 4 != header_size or json_size > header_size - 8:
        raise ValueError("Unsupported ASAR header")
    tree = json.loads(data[16:16 + json_size])
    return tree, data[8 + header_size:]


def unpack(payload, entry):
    offset = int(entry["offset"])
    result = payload[offset:offset + entry["size"]]
    if len(result) != entry["size"]:
        raise ValueError("Truncated ASAR file")
    return result


def replace_one(text, match, replacement):
    if text.count(match) != 1:
        raise ValueError(f"Unexpected Orca source around {match[:80]}")
    return text.replace(match, replacement, 1)


def patch_main(text):
    for anchor in ACTIVE_FETCH_GUARDS:
        text = replace_one(text, anchor, anchor.replace("isClaudeOAuthUsageEnabled", "isClaudeUsageFetchEnabled"))
    start = text.index("async readClaudeUsageForTarget(e,t,n)")
    end = text.index("async readCodexUsageForTarget", start)
    method = text[start:end]
    if method.count("this.isClaudeOAuthUsageEnabled()") != 3:
        raise ValueError("Unexpected Claude target usage checks")
    text = text[:start] + method.replace(
        "this.isClaudeOAuthUsageEnabled()", "this.isClaudeUsageFetchEnabled(e)"
    ) + text[end:]
    predicate = "isClaudeOAuthUsageEnabled(){"
    text = replace_one(text, predicate, (
        "isClaudeUsageFetchEnabled(target=this.claudeFetchTarget){"
        "return Boolean(this.claudetteUsageResolver?.(target))||this.isClaudeOAuthUsageEnabled()}"
        + predicate
    ))
    return replace_one(text, "i.setClaudeAuthPreparationResolver(e=>c.prepareForRateLimitFetch(e))", (
        'i.claudetteUsageResolver=t=>require("./claudette-usage-transport.cjs")'
        ".configuredExecutable(e.getSettings(),t),"
        "i.setClaudeAuthPreparationResolver(t=>{let executable=i.claudetteUsageResolver(t);"
        "if(!executable)return c.prepareForRateLimitFetch(t);"
        'let configDir=require("node:path").join(require("node:os").homedir(),".claude");'
        'return{claudetteExecutable:executable,runtime:"host",provenance:"system",'
        "configDir,envPatch:{CLAUDE_CONFIG_DIR:configDir}}})"
    ))


def file_integrity(data, block_size=4 * 1024 * 1024):
    return {
        "algorithm": "SHA256",
        "hash": digest(data),
        "blockSize": block_size,
        "blocks": [digest(data[i:i + block_size]) for i in range(0, len(data), block_size)],
    }


def stage_archive(original, staged):
    tree, payload = read_asar(original)
    old_entries = dict(entries(tree))
    package = json.loads(unpack(payload, old_entries["package.json"]))
    if package.get("version") != VERSION or TRANSPORT in old_entries:
        raise ValueError("This package is not the supported Orca release")
    main = unpack(payload, old_entries[MAIN]).decode("utf-8")
    fetcher = unpack(payload, old_entries[FETCHER]).decode("utf-8")
    replacements = {
        MAIN: patch_main(main).encode("utf-8"),
        FETCHER: replace_one(fetcher, "async function gd(e){", "async function gd(e){" + FETCHER_ADAPTER).encode("utf-8"),
        TRANSPORT: (Path(__file__).parent / "src" / "usage-transport.cjs").read_bytes(),
    }
    tree["files"]["out"]["files"]["main"]["files"][TRANSPORT.rsplit("/", 1)[1]] = {"offset": "0", "size": 0}
    parts = []
    offset = 0
    for key, item in entries(tree):
        if "offset" not in item:
            continue
        data = replacements[key] if key in replacements else unpack(payload, item)
        item["offset"], item["size"] = str(offset), len(data)
        if key in replacements:
            item["integrity"] = file_integrity(data, item.get("integrity", {}).get("blockSize", 4194304))
        parts.append(data)
        offset += len(data)
    header = json.dumps(tree, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    padded = header + b"\0" * (-len(header) % 4)
    prefix = struct.pack("<4I", 4, len(padded) + 8, len(padded) + 4, len(header))
    with staged.open("wb") as stream:
        stream.write(prefix)
        stream.write(padded)
        for part in parts:
            stream.write(part)
    check_tree, check_payload = read_asar(staged)
    for key, item in entries(check_tree):
        if "offset" in item and "integrity" in item:
            if digest(unpack(check_payload, item)) != item["integrity"]["hash"]:
                raise ValueError(f"Archive integrity check failed for {key}")
    if MARKER.encode() not in unpack(check_payload, dict(entries(check_tree))[MAIN]):
        raise ValueError("Native usage adapter was not staged")
    return file_digest(staged)


def verify_fuse(executable):
    binary = executable.read_bytes()
    if binary.count(FUSE_SENTINEL) != 1:
        raise ValueError("Could not verify Electron's archive policy")
    index = binary.index(FUSE_SENTINEL) + len(FUSE_SENTINEL)
    if binary[index] != 1 or binary[index + 1] < 5 or binary[index + 6:index + 7] != b"0":
        raise ValueError("Embedded ASAR validation is enabled or unknown")


def replace_file(source, target):
    temporary = target.with_name(target.name + ".claudette-new")
    shutil.copyfile(source, temporary)
    try:
        os.replace(temporary, target)
    finally:
        temporary.unlink(missing_ok=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("operation", choices=("stage", "apply", "rollback"))
    args = parser.parse_args()
    local = Path(os.environ["LOCALAPPDATA"]).resolve(strict=True)
    root = (local / "Programs" / "orca").resolve(strict=True)
    if root != local / "Programs" / "orca":
        raise ValueError("Unexpected Orca installation path")
    original = root / "resources" / "app.asar"
    state = local / "Claudette-Windows" / "orca-native-usage" / VERSION
    state.mkdir(parents=True, exist_ok=True)
    backup = state / "app.asar.original"
    staged = state / "app.asar.staged"
    manifest = state / "staged.sha256"
    installed = state / "installed.sha256"
    verify_fuse(root / "Orca.exe")
    current = file_digest(original)
    staged_digest = manifest.read_text(encoding="ascii").strip() if manifest.exists() else None
    installed_digest = installed.read_text(encoding="ascii").strip() if installed.exists() else None
    if args.operation == "stage":
        if current not in (ORIGINAL_SHA256, staged_digest, installed_digest):
            raise ValueError("Installed Orca archive does not match the supported build")
        if not backup.exists():
            if current != ORIGINAL_SHA256:
                raise ValueError("Original archive backup is missing")
            replace_file(original, backup)
        if file_digest(backup) != ORIGINAL_SHA256:
            raise ValueError("Original archive backup failed verification")
        if current != ORIGINAL_SHA256:
            installed.write_text(current + "\n", encoding="ascii")
        manifest.write_text(stage_archive(backup, staged) + "\n", encoding="ascii")
        print(f"Staged {VERSION}: {staged}")
        return
    if file_digest(backup) != ORIGINAL_SHA256:
        raise ValueError("Original archive backup failed verification")
    if args.operation == "apply":
        if current not in (ORIGINAL_SHA256, staged_digest, installed_digest) or file_digest(staged) != staged_digest:
            raise ValueError("Orca or the staged archive changed after verification")
        if current != staged_digest:
            replace_file(staged, original)
        installed.write_text(staged_digest + "\n", encoding="ascii")
        print(f"Applied native Claude usage to Orca {VERSION}")
    else:
        if current not in (staged_digest, installed_digest):
            raise ValueError("Rollback would overwrite a different Orca archive")
        replace_file(backup, original)
        installed.unlink(missing_ok=True)
        print(f"Restored Orca {VERSION}")


if __name__ == "__main__":
    main()
