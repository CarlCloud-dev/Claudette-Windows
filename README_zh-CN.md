<p align="center"><img src="docs/logo.svg" alt="claudette：戴着小蝴蝶结的 Claude 吉祥物，悬浮在通过连接线与它相连的笔记本上方" width="200"></p>

<a id="claudette"></a>
<h1 align="center">claudette</h1>

<p align="center">
  <a href="https://github.com/oshinop/claudette/actions/workflows/ci.yml"><img src="https://github.com/oshinop/claudette/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="https://github.com/oshinop/claudette/releases/latest"><img src="https://img.shields.io/github/v/release/oshinop/claudette?include_prereleases&sort=semver" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/oshinop/claudette" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Linux-lightgrey" alt="macOS and Linux">
</p>
<p align="center"><a href="README.md">English</a> · 简体中文</p>

可直接替代 `claude`：通过 ssh 在另一台机器上运行 Claude Code，它的工具则在这台机器上工作。文件、构建和 git 都留在本地机器上，登录信息保存在远程机器上。

<a id="what-you-get"></a>
## 你能获得什么

- 任何启动 Claude Code 的程序都能原样启动 claudette，你的设置、权限规则、hook、skill、插件和 MCP 服务器也都像在本地一样生效。
- Claude Code 本身在远程机器上运行，所以配置一般的本地机器也能同时跑多个 agent，本机不必安装或登录 Claude Code。
- 本地机器上有一个经由远程机器联网的浏览器：`claudette +browser` 会打开它，远程机器上的程序打开的链接（例如登录页面）也会来到这里。托管浏览器向网站呈现的是一台有自己指纹的普通电脑，而不是你的。
- claudette 不发送遥测数据，Claude Code 自己的遥测从远程机器发出。
- 本地机器休眠或断网后，会话依然保留。

<a id="use-cases"></a>
## 使用场景

- [T3 Code](https://github.com/pingdotgg/t3code) 和 [Paseo](https://paseo.sh) 会同时运行多个 Claude 线程；用了 claudette，这些线程都在家里的 Mac mini 上运行（配置方法：[T3 Code](docs/zh-CN/hosts.md#t3-code)、[Paseo](docs/zh-CN/hosts.md#paseo)）。
- [magpie](https://usemagpie.ai) 将 Claude 订阅提供给 Codex、OpenCode 和其他 agent 使用；使用 claudette 后，远程机器上已登录的订阅就能供本地机器上的 agent 使用（[配置方法](docs/zh-CN/hosts.md#magpie)）。
- 支持 [ACP](https://agentclientprotocol.com) 的客户端，例如 Zed、JetBrains AI Assistant、[Toad](https://github.com/batrachianai/toad) 和 [acpc](https://github.com/AkaraChen/acpc)，通过 [claude-agent-acp](https://github.com/agentclientprotocol/claude-agent-acp) 适配器运行 Claude；在适配器后面接上 claudette，Claude 就在远程机器上运行，处理的是本地机器上的文件（[配置方法](docs/zh-CN/hosts.md#acp-clients)）。
- 只有远程机器才能访问的面板、管理页面或登录页面，可以在本地机器的窗口中打开；网站看到的是远程机器的地址，在托管浏览器中还会看到一台不属于你的电脑（[浏览](docs/zh-CN/usage.md#browsing-through-the-remote-machine)）。

<a id="set-up"></a>
## 安装配置

本分支提供连接 Linux 远程机器的 [Windows 原生客户端](docs/windows-native.md)。
订阅额度接入见 [Paseo 插件](https://github.com/CarlCloud-dev/Paseo-Plugins/tree/7894b7a141174d8ccbbf07ec33dca6a499c1dd6c/claudette-usage)和 [Orca 1.4.304 原生适配](https://github.com/CarlCloud-dev/Orca-Plugins/tree/7241f0f65c48b7a89cb048d0906b21d96fe3e63c/Claudette)。
本仓库中的 [Orca 旧版适配](integrations/orca-usage/)仅适用于 1.4.301。

```sh
curl -fsSL https://raw.githubusercontent.com/oshinop/claudette/main/scripts/install.sh | CLAUDETTE_HOST=mini sh
claudette +doctor                               # 检查 ssh 和远程机器
ln -s "$(command -v claudette)" ~/bin/claude    # 此目录需在 PATH 中，且排在其他 claude 所在目录之前
```

`claudette +update` 安装较新的发行版；有新版本时，claudette 自身的命令会提示。[安装与配置](docs/zh-CN/configuration.md)介绍了两台机器各自的要求、其他设置和更新方法。

<a id="use"></a>
## 使用

像往常一样运行 `claude` 即可。[使用说明](docs/zh-CN/usage.md)介绍 claudette 特有的用法和注意事项。[宿主（host）](docs/zh-CN/hosts.md)介绍如何让 T3 Code、Paseo、ACP 客户端或 Agent SDK 程序使用它。

<a id="development"></a>
## 开发

[测试](docs/zh-CN/testing.md#development)一文介绍如何构建、测试和发布 claudette。

<a id="contributing"></a>
## 参与贡献

欢迎在 [GitHub](https://github.com/oshinop/claudette) 上提交 issue 和 pull request。

报告缺陷时，请附上 `claudette +doctor` 的输出、两台机器的操作系统，以及启动 claudette 的程序（如有，例如 T3 Code、Paseo、ACP 客户端）。`log` 设置（参见[配置](docs/zh-CN/configuration.md#configure)）会记录 claudette 与 claude 之间的每条消息，以及远程 claude 请求的每个文件。日志里有提示词和文件内容，请只分享相关部分。

告诉我们[宿主列表](docs/zh-CN/hosts.md)中的某个宿主能否正常工作，附上版本号和你尝试过的操作，与贡献代码一样有帮助。Pull request 需要通过的检查和要更新的文档列在[开发](docs/zh-CN/testing.md#development)中。

<a id="acknowledgements"></a>
## 致谢

在远程运行 Claude Code，同时用名称和输入相同的本地工具替换其文件与 shell 工具，这一思路来自 AkaraChen 的 [cc-remote](https://github.com/AkaraChen/cc-remote)。

<a id="more"></a>
## 更多

- [设计](docs/zh-CN/design.md)：工作区、设置、MCP 服务器、中继（relay）
- [启动延迟](docs/zh-CN/latency.md)
- [测试](docs/zh-CN/testing.md)
- [限制](docs/zh-CN/limitations.md)
