# rustserial — Agent 技术概览

目的：为自动修复/扩展 agent 提供快速定位、复现与修改本仓库串口 TUI 功能所需的关键信息。

项目定位
- 二进制：`rustserial`，基于 Rust，提供串口监控与交互的终端 UI。
- 入口：`src/main.rs`。

关键源码位置
- TUI 主逻辑：[src/tui/ui.rs](src/tui/ui.rs#L1) — 绘图、输入处理、过滤、滚动、自动滚动。
- 串口读写工作线程：`src/serial/worker.rs`。
- CLI 参数：`src/cli/args.rs`。

主要功能（概要）
- 串口 RX/TX 日志显示（按行追加）。
- 发送字符串到串口（底部输入框，按 Enter 发送）。
- 过滤（filter）：支持按子串匹配（`String::contains`，区分大小写）。通过 Ctrl+F 进入过滤模式，输入关键词，按 Enter 应用；空关键词取消过滤。
- 滚动与自动滚动：支持 ↑/↓、PageUp/PageDown、Home/End。自动滚动可切换（Ctrl+A），开启时保持视图贴底；关闭时用户可以手动滚动且收到新数据不会自动重新打开自动滚动。
- 命令快捷键改为 Ctrl+<key>，避免与普通输入冲突：Ctrl+A（切换 auto-scroll）、Ctrl+F（进入 filter）、Ctrl+Q（退出）。

实现细节（重要）
- 视图可见行数计算：使用终端高度减去固定偏置（margin 与上下窗格）得到 `visible_count`，用于计算 `scroll`。
- 滤波逻辑：当 `filter` 为 `Some(keyword)` 时，接收新条目仅在 `entry.contains(keyword)` 为真时才 `push` 到 `lines`；已缓冲的旧条目不会被自动重筛（除非 agent 主动实现）。
- 缓冲限制：`self.max_lines`（默认 100）控制 `lines` 最大长度，超过时从头删除旧行。
- 自动滚动策略：代码已修改为“用户控制优先”——发送/应用过滤时不会强制开启 `auto_scroll`；仅当 `auto_scroll==true` 时，收到新数据或发送后才滚到底部。
- 日志内可写入系统消息（如 `[system] AutoScroll: On`）用于可视化状态变更。

已知限制/历史问题（可作为调查点）
- 早期实现曾把命令字符（`a`、`/` 等）与普通输入混淆，现统一为 Ctrl+ 组合键。
- 过滤不支持不区分大小写或正则；若需要改进，需要在 `src/tui/ui.rs` 中替换 `contains` 检查并实现对已缓冲行的重筛。
- visible_count 的偏置是估算值（减 10），在不同终端布局/主题下可能需微调为更准确的计算方式。

如何编译与运行（Agent 用）
```bash
cargo build --release
./target/release/rustserial -p /dev/your-port -b 115200 --timestamp
```

调试与开发建议
- 复现问题：先在 UI 中观察 Info 行（显示 `AutoScroll: On/Off`、`Filter: ...`），并在 RX/TX 区观察 `[system] ...` 条目。
- 快速定位：修改 `src/tui/ui.rs`，在关键分支加入临时 `self.lines.push(format!("[dbg] ..."))` 便于在 UI 中观察逻辑流。
- 如果修改滚动/过滤逻辑，添加单元或集成测试（尽管 UI 交互难以自动化），并在提交说明中记录交互边界条件。

建议的后续功能/改进（优先级可按需调整）
- 支持不区分大小写与正则过滤（高价值）；
- 对已有缓冲行支持即时重筛（当改变 filter 时）；
- 可配置的 visible_count 计算或自动适配不同终端布局；
- 支持复制粘贴、鼠标滚轮（若依赖库支持）。

维护者笔记
- 任何有关滚动或过滤的修复，优先保证“用户显式关闭自动滚动后不被自动重新开启”。

---
（此文件供 agent/修复自动化或开发者参考，记录了当前实现关键细节与历史决策。）
