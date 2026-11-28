# Agent 入口

1. 先读 [`agentdocs/dev-loop.md`](agentdocs/dev-loop.md)（本地门禁 + 迭代循环 + **Release 池**）。  
2. 决策与阶段以 [`docs/clash-verge-argus-ui-plan.md`](docs/clash-verge-argus-ui-plan.md) 为准。  
3. 改代码后执行：`.\scripts\check.ps1`。  
4. **功能合 main 后**：并行跑 Release 池 — `.\scripts\publish-release.ps1`（见 [`agentdocs/windows-release.md`](agentdocs/windows-release.md)）。  
5. **Windows-only**；不整仓抄 Argus / 不完整 fork Verge。  

索引：[`agentdocs/README.md`](agentdocs/README.md)。
