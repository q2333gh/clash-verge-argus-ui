# Slim ceiling（诚实上限）

测于 Asia/Taipei · 相对 pre-#22 tip `11552aa`（prod 非空行、剔除 `#[cfg(test)]` mod）。

## 数字

| 切片 | LOC | 相对 pre-#22 |
|------|-----|--------------|
| pre-#22 prod | **8982** | — |
| after #22+#23+#24 | **8688** | **−294 (−3.3%)** |
| 本轮目标（再挖废） | 再减百级 | 累计仍 ≪ 50% |
| **50% 目标** | **≤4491** | 需再砍 **~4200** |

测试模块行数上升（属性/回归锁不变量）属预期，不计入「删半」分子。

## 为何到不了 50%（不砍功能）

仓已是瘦 3-crate GPUI 应用。prod 主体是：

- Host：Mihomo REST/流、Profiles、sysproxy、TUN、snapshot/tick
- UI：Home / Proxies / Profiles / Settings / Logs / Rules / Connections / tray

审计可删废（死 API、重复 helper、表头壳、未用 palette 字段、pub 面收缩）合计约 **3–6%**。
Top-10 废计划满做也只约 **340 LOC**；#22/#23 已吃掉大半。

**要到 50% 必须功能阉割**：整页移除（例如 Logs+Rules+Connections+TUN+Profiles CRUD）或换成无 stub/无真 Mihomo 的演示壳。与「不破坏产品面」冲突。

## 本轮策略

1. 继续挖剩余死/重复 + UI 表头/行壳合并 + `UI_TICK` / `TRAFFIC_FRESH` 显式化  
2. 补齐 mine 中仍缺的 P0/P1 属性/回归测试  
3. **不**为凑百分比删用户可见页  
4. 合 main → Release 池 + 截图历史（prefs）

## 建议删除（需你批准）

规则禁止 agent 自行删文件。若接受「文档归档」减仓，可批准删除或合并历史阶段稿：

- `agentdocs/p3*.md` / `p2-*.md` / `p1-*.md` / `m1-gpui-shell.md` 等已完成阶段 laundry（约 1k+ 非空行）→ 可压成单页索引  

这仍远不够 50% prod Rust。
