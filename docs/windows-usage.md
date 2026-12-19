# 聚灵 Windows 使用与升级

在聚灵的「关于」页查看当前版本。新版安装包和更新记录均来自[聚灵发布页](https://github.com/wu798998264-crypto/juling/releases/latest)。

## 安装与更新

- 已安装聚灵时，优先使用「检查更新」。开启自动检查后，聚灵会按设置的间隔检查新版本。关闭自动检查后仍可手动检查。
- 手动下载时，普通 Intel 或 AMD 电脑选文件名以 `_x64-setup.exe` 结尾的安装包，Windows on ARM 电脑选 `_arm64-setup.exe`。安装前保存工作，暂停正在进行的本地 API 调用。
- 使用 x64 便携版时，完整解压 `_x64-portable.zip` 后再打开「聚灵.exe」。请保留同目录下的图标、许可和其他资源。
- 使用 Windows 10 或 11，并安装 Microsoft Edge WebView2 Runtime。程序可直接在桌面运行。授权、额度查询、模型请求和检查更新等功能需要联网。

## 商店版 Codex 启动

从聚灵 1.6.4 起，商店版 Codex 的主入口 App 和辅助入口 Skydive 共用 ChatGPT.exe 时，聚灵会选择 App。遇到旧版的 `Ambiguous registered Codex GUI applications` 提示，请先升级聚灵，然后重试原来的启动操作。无需删除会话、清空账号或重装 Codex。

如果仍提示多个入口冲突，请提供聚灵版本、Codex 商店包版本和入口名称。请勿提交登录文件、密钥或完整的个人目录。若聚灵提示在官方客户端登录，可启动未绑定账号的桌面实例，在 Codex 内完成登录。聚灵的独立授权用于账号管理和本地 API。

## 数据与签名

账号和设置保存在 Windows 用户目录中。请避免同时用多个程序修改同一客户端。回退程序版本不会自动回退账号数据。

「修复会话索引」的历史索引模式会先备份并核对原始记录，检测到并发变化时中止。其他会话修复模式请按照界面提示操作。

聚灵内置更新器会校验安装包的更新签名。Windows 可执行文件未使用 Authenticode 代码签名，系统可能提示发布者未知。手动下载时可使用发布页的 `SHA256SUMS.txt` 核对文件。

Gemini 和 Antigravity 的内置 Google 登录需要单独配置，也可手动选择导出的文件导入。安装包未包含 Mihomo。更多信息见发布页和同目录的 NOTICE.txt。
