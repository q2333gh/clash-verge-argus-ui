# Release 池日志

`publish-release.ps1` 每次运行写入：

```
agentdocs/release-logs/publish-yyyyMMdd-HHmmss.log
```

- **用途**：失败重试对照；回报协调者时可附路径。  
- **gitignore**：`*.log` 不入库（本机保留）；需要存档时把关键摘要写进 issue / Project internal。  
- **重跑**：修因后直接再执行 `.\scripts\publish-release.ps1`；若 `dist\cvau.exe` 已好可用 `-SkipBuild`。
