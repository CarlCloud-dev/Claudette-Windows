# Claudette for Orca 1.4.301

## 旧版原生「使用量」补丁

`patch-native.py` 支持 Windows Orca 1.4.301 的指定发行包。启用后，Orca 从设置里的 Claudette 启动命令查询额度，并用原生 Claude 行展示结果。Orca 的总刷新、Claude 单独刷新和用量排序均使用同一查询。适配器只处理 Windows 主机通过默认 Claudette 安装使用的账号。

运行 `python patch-native.py stage` 检查版本并准备适配。正常退出 Orca 后运行 `python patch-native.py apply`，再启动 Orca。恢复时先退出 Orca，再运行 `python patch-native.py rollback`。原档和校验记录保存在 `%LOCALAPPDATA%\Claudette-Windows\orca-native-usage\1.4.301`。Orca 升级后，新的发行包需要重新适配。

## English

The native adapter targets the specified Windows Orca 1.4.301 release. Run `python patch-native.py stage`, quit Orca, run `python patch-native.py apply`, and reopen Orca. To restore the stock archive, quit Orca and run `python patch-native.py rollback`. Orca updates require a compatible adapter.
