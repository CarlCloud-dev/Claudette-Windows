<p align="center"><img src="docs/logo.svg" alt="claudette: Claude's mascot with a small bow, floating above a laptop it is tethered to" width="200"></p>

<h1 align="center">claudette</h1>

<p align="center">
  <a href="https://github.com/oshinop/claudette/actions/workflows/ci.yml"><img src="https://github.com/oshinop/claudette/actions/workflows/ci.yml/badge.svg?branch=main" alt="CI"></a>
  <a href="https://github.com/oshinop/claudette/releases/latest"><img src="https://img.shields.io/github/v/release/oshinop/claudette?include_prereleases&sort=semver" alt="Latest release"></a>
  <a href="LICENSE"><img src="https://img.shields.io/github/license/oshinop/claudette" alt="MIT license"></a>
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Linux-lightgrey" alt="macOS and Linux">
</p>

<p align="center">English · <a href="README_zh-CN.md">简体中文</a></p>

A drop-in `claude` that runs Claude Code on another machine over ssh, while its tools work on this
one. Your files, builds and git stay on the local machine, and the remote machine holds the login.

## What you get

- Anything that launches Claude Code launches claudette, and your settings, permission rules,
  hooks, skills, plugins and MCP servers apply as they would locally.
- Claude Code itself runs on the remote machine, so a modest local machine can keep many agents
  going at once, without a Claude Code install or login of its own.
- A browser on the local machine that goes online through the remote machine: `claudette +browser`
  opens one, and links that programs there open, such as sign-in pages, land in it. The managed
  browser shows websites an everyday computer with its own fingerprint, not yours.
- claudette sends no telemetry, and Claude Code's own leaves from the remote machine.
- Sessions survive the local machine sleeping or the network dropping.

## Use cases

- [T3 Code](https://github.com/pingdotgg/t3code) and [Paseo](https://paseo.sh) run many Claude
  threads at once; with claudette, they all run on a Mac mini at home
  (setup: [T3 Code](docs/hosts.md#t3-code), [Paseo](docs/hosts.md#paseo)).
- [magpie](https://usemagpie.ai) lends a Claude subscription to Codex, OpenCode and other agents;
  with claudette, the subscription signed in on the remote machine serves the local machine's agents
  ([setup](docs/hosts.md#magpie)).
- Clients that speak [ACP](https://agentclientprotocol.com), such as Zed, JetBrains AI Assistant,
  [Toad](https://github.com/batrachianai/toad) and [acpc](https://github.com/AkaraChen/acpc), run
  Claude through the [claude-agent-acp](https://github.com/agentclientprotocol/claude-agent-acp)
  adapter; with claudette behind it, Claude runs on the remote machine and works on the local machine's
  files ([setup](docs/hosts.md#acp-clients)).
- A dashboard, admin page or sign-in that only the remote machine can reach opens in a window on
  the local machine, where websites see the remote machine's address and, in the managed browser,
  a computer that isn't yours ([browsing](docs/usage.md#browsing-through-the-remote-machine)).

## Set up

This branch includes a [native Windows client](docs/windows-native.md) for a Linux Claude Code host.
For subscription usage, see the [Paseo plugin](https://github.com/CarlCloud-dev/Paseo-Plugins/tree/7894b7a141174d8ccbbf07ec33dca6a499c1dd6c/claudette-usage)
and the [Orca 1.4.304 integration](https://github.com/CarlCloud-dev/Orca-Plugins/tree/7241f0f65c48b7a89cb048d0906b21d96fe3e63c/Claudette).
The [legacy Orca adapter](integrations/orca-usage/) targets 1.4.301 only.

```sh
curl -fsSL https://raw.githubusercontent.com/oshinop/claudette/main/scripts/install.sh | CLAUDETTE_HOST=mini sh
claudette +doctor                               # checks ssh and the remote machine
ln -s "$(command -v claudette)" ~/bin/claude    # a folder on PATH, ahead of any other claude
```

`claudette +update` installs a newer release; claudette's own commands mention one when it is out.
[Installation and configuration](docs/configuration.md) covers what both machines need, the other
settings and updating.

## Use

Run `claude` as you always do. [Usage](docs/usage.md) covers what's specific to claudette and what
to watch out for. [Hosts](docs/hosts.md) explains how to point T3 Code, Paseo, an ACP client or an
Agent SDK program at it.

## Development

[Testing](docs/testing.md#development) describes how to build, test and release claudette.

## Contributing

Issues and pull requests are welcome on [GitHub](https://github.com/oshinop/claudette).

With a bug report, include the output of `claudette +doctor`, both machines' operating systems, and
the app that launched claudette, if any (T3 Code, Paseo, an ACP client). The `log` setting
([configuration](docs/configuration.md#configure)) records every message between claudette and
claude and every file the remote claude asks for. It contains prompts and file contents, so share
only the relevant part.

A report that a host from [hosts](docs/hosts.md) works or doesn't, with its version and what you
tried, helps as much as code. A pull request needs the checks and doc updates listed under
[development](docs/testing.md#development).

## Acknowledgements

The idea of running Claude Code remotely while replacing its file and shell tools with local ones
of the same names and inputs comes from [cc-remote](https://github.com/AkaraChen/cc-remote) by
AkaraChen.

## More

- [Design](docs/design.md): the workspace, settings, MCP servers, the relay
- [Startup latency](docs/latency.md)
- [Testing](docs/testing.md)
- [Limitations](docs/limitations.md)
