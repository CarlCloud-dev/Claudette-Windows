# Claudette 的 Windows 版

从要操作的 Windows 项目目录运行 `clw`。它打开 Debian Claude Code 的原版终端界面。本机可执行文件是 `%LOCALAPPDATA%\Programs\Claudette-Windows\claudette.exe`。使用 T3 Code 的内置 Claude Provider 时，在 **Binary path** 填这个可执行文件的绝对路径。

```powershell
clw +doctor
clw --version
clw
clw --continue
```

## 运行位置

Windows 客户端处理终端输入、文件工具和前台 PowerShell 7。Debian helper 维护原版 Claude 进程、会话和 SSH 传输。它用 Debian 上的 SSHFS 提供项目视图，Windows 的工作区写入由本地工具处理。Debian 用原有 Claude 登录与网络出口。Windows 配置在 `%LOCALAPPDATA%\Claudette-Windows\config.toml`。

启动时须有可以无交互认证的 SSH 主机别名。服务器需要 `sshfs`、`bubblewrap`、可用的 `/dev/fuse` 和 Claude Code。Windows 与 Linux helper 应由同一份源码构建。将 Linux x86-64 helper 存为 `claudette-linux-x64`，放在 Windows 可执行文件旁边。

## 当前覆盖

Windows 版支持 Claude 原版终端与 Agent SDK 模式、Windows 文件与图片读取、文本写入编辑、前台 PowerShell 和会话续接。Shell 工具在 Claude 事件里沿用 `Bash` 名称，实际运行 PowerShell 7。文件撤销、Windows 背景 Shell、MCP OAuth、浏览器及本机实例间消息尚未完成移植。原版终端顶部显示 Debian 挂载路径。挂载和 SSH 往返会影响原版终端的响应速度。

现有 `clb` 的会话与此 Windows 版的会话使用各自的历史。Paseo 可以用 `extends: "claude"` 设置独立 Provider。Orca 的原生 Agent 识别需要单独验收。

### Paseo Provider

在运行 Windows daemon 的 Paseo 主机，将下列条目放进 `~/.paseo/config.json` 的 `agents.providers`。将命令改为本机 Windows 可执行文件的绝对路径，然后运行 `paseo reload`。新建 Agent 时选择 **Claudette Windows**。团队角色及 Paseo CLI 使用 Provider ID `claudette-win`。

```json
{
  "claudette-win": {
    "extends": "claude",
    "label": "Claudette Windows",
    "command": ["C:/Users/your-name/AppData/Local/Programs/Claudette-Windows/claudette.exe"],
    "enabled": true
  }
}
```

客户端传入的 HTTP、SSE 和 stdio MCP 在 Windows 建连或启动，凭据由本地桥接使用。Paseo 的普通 Agent 只有普通工具。要获得 `team_delegate`，在 Ensemble 中从团队启动负责人，或在新 Agent 的团队选择器中选中团队。

前台 PowerShell 已验证会在 SDK 取消后停止。当前 Claude SDK 版本有时会把有工具运行时的取消报告为内部诊断，命令的实际停止状态可以在本机核对。

## 构建和验证

```powershell
cargo build --release --locked
cargo zigbuild --release --locked --target x86_64-unknown-linux-musl --target-dir target/zig
.scripts\install-windows.ps1 -WindowsExecutable .\target\release\claudette.exe `
    -LinuxX64Helper .\target\zig\x86_64-unknown-linux-musl\release\claudette `
    -SshDestination <SSH别名> -RemoteClaude <Debian的Claude绝对路径>
```

`tests/windows/live-terminal.py` 用 Windows 伪终端验证原版界面、输入和本机文件读取。`tests/windows/live-sdk.mjs` 通过 Claude Agent SDK 验证 Windows 图片、文件编辑、PowerShell、取消和会话恢复。两项测试会使用已登录的 Debian Claude，在指定的临时目录创建测试文件。
