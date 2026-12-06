"""Open the real Claude Code interface through a Windows pseudoconsole."""
import os
from pathlib import Path
from queue import Empty, Queue
import re
import sys
import tempfile
from threading import Thread
from time import monotonic

from winpty import PtyProcess


cli, parent = sys.argv[1:]
root = Path(tempfile.mkdtemp(prefix="原版 界面-", dir=parent))
config = tempfile.mkdtemp(prefix="tty-config-", dir=parent)
(root / "终端 输入.txt").write_text("WINDOWS-CONSOLE-76148", encoding="utf-8")
pty = PtyProcess.spawn(
    [cli, "--model", "sonnet", "--effort", "low", "--permission-mode", "acceptEdits"],
    cwd=str(root),
    env={**os.environ, "CLAUDE_CONFIG_DIR": config},
    dimensions=(32, 110),
)
output = Queue()


def read_terminal():
    try:
        while True:
            output.put(pty.read(65536))
    except (EOFError, OSError):
        output.put(None)


Thread(target=read_terminal, daemon=True).start()
ansi = re.compile(r"\x1b(?:\[[0-?]*[ -/]*[@-~]|\][^\x07]*(?:\x07|\x1b\\))")
transcript = ""


def expect(pattern, timeout):
    global transcript
    until = monotonic() + timeout
    while monotonic() < until:
        clean = ansi.sub("", transcript)
        match = re.search(pattern, clean, re.IGNORECASE)
        if match:
            return match.group(0)
        try:
            chunk = output.get(timeout=0.5)
        except Empty:
            continue
        if chunk is None:
            raise AssertionError(f"console closed before {pattern!r}: {clean[-1300:]!r}")
        transcript += chunk
    raise AssertionError(f"timed out waiting for {pattern!r}: {ansi.sub('', transcript)[-1800:]!r}")


try:
    state = expect(r"trust this folder|trust the files|Claude Code v[0-9.]+|▌|❯", 40)
    if "trust" in state.lower():
        pty.write("\r")
    expect(r"Claude Code v[0-9.]+|❯", 25)
    pty.setwinsize(36, 120)
    pty.write("Use Read on the text file in this folder and reply with its token.")
    expect(r"reply\s*with\s*its\s*token", 8)
    pty.write("\r")
    expect("WINDOWS-CONSOLE-76148", 60)
    print(f"Native Claude interface, terminal input and Windows file read passed ({root})")
    pty.write("/exit")
    pty.write("\r")
finally:
    pty.close()
