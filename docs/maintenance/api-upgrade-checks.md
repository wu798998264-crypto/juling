# 聚灵本地 API 升级检查

使用 Python 3.8 或更高版本。在仓库根目录运行以下命令，将示例路径改为实际的聚灵数据库路径。

```powershell
python scripts/codex_api_upgrade_check.py inspect "路径/identity.sqlite"
```

脚本只读查询 SQLite 元数据和页数，不读取聊天内容。找不到数据库、文件格式错误或无法识别聚灵表时返回失败，不会新建数据库。

- `over_archive_budget` 为真表示有效页超过 256 MiB，或者有效页超过 192 MiB 且存在空闲页。
- `full_vacuum_threshold_met` 为真表示可回收页达到 64 MiB，且数据库未使用增量回收。是否执行完整压缩还取决于维护任务的权限和剩余批次。

启动聚灵后，确认本地 API 端口，以下以 7785 为例。启用了认证时可通过当前进程环境变量 `JULING_UPGRADE_API_KEY` 提供本地 API 的密钥。请勿将密钥写进命令行或日志。

```powershell
python scripts/codex_api_upgrade_check.py wait --port 7785 --timeout 120
```

检查仅直接访问本机回环地址的 `/v1/models`，不跟随重定向，不发起模型生成请求。有效的空模型列表也表示服务已响应。遇到 401 或 403 立即停止。退出码 0 表示检查成功，1 表示失败，2 表示参数有误。
