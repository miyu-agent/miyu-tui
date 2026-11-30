## Miyu 终端界面

这个仓库是 Miyu 的终端界面：一个程序 `miyu-tui`，经本机套接字和 Miyu 的核心说核心协议。核心在 [miyu-agent/miyu](https://github.com/miyu-agent/miyu)，这里在 `Cargo.toml` 里用 git 依赖钉住核心的一个提交。

### 常用命令

```bash
cargo fmt --check                                            # 格式
cargo clippy --all-targets --locked -- -D warnings           # clippy，警告当错
cargo doc --no-deps --document-private-items --locked        # 文档，也要零警告
cargo test --locked --no-fail-fast                           # 全部测试（含伪终端测试）
cargo test --release --locked --test meters -- --ignored --test-threads=1 --nocapture   # 量尺：空闲、内存、长会话的预算
cargo xtask licenses                                         # 第三方依赖的许可证，加了、升了依赖时跑
cargo xtask privacy                                          # 被跟踪的文本里有没有带真实用户名的路径
```

### 规矩

- **用核心**：只经门面 crate `miyu-client` 用核心的代码，不直接依赖核心里别的 crate；门面缺的东西在核心仓库提。
- **协议**：协议、事件的形状以核心仓库的 `docs/zh/reference/` 和 `internal/blueprint/` 为准；要改协议的先在核心仓库提。
- **升级核心**：改 `Cargo.toml` 里钉住的提交，三个平台的 CI 都过了再合。
- **代码**：每个 `.rs` 文件不超过 500 行，测试也算；clippy `-D warnings`；不吞错误，不写 `let _ =`、`.ok()` 把错误扔掉。
- **测试**：改了行为先写一条能证明问题的测试，修之前它是红的，修完变绿。真跑起来测时，数据根用沙箱（`MIYU_HOME` 指到临时目录），不碰 `~/.miyu`，不重启别人在用的核心；密钥和地址只放在命令里，不写进文件。
- **合进 main**：本机的测试（`--all-targets`）、clippy、fmt、文档全过就可以合，三个平台的 CI 在 main 上跑，红了当场修。升级核心，或者改到路径、文件系统、子进程、终端输入输出、按平台分的 `cfg` 写法的，先过三个平台的 CI 再合。PR 用 rebase 合进 main。
- **提交信息**：和核心仓库一致，见核心 AGENTS.md「施工的规矩」一节。标题写 `<类型>(<范围>): <这次改动的效果，说人话> (<编号>)`，类型是 `feat`、`fix`、`perf`、`refactor`、`docs`、`test`、`chore` 之一，例如 `feat(会话): 排队的消息点一下就撤回 (T-352)`；没有编号的不写括号。标题不写只有内部才懂的说法，也不写实现细节。正文三段：为什么、改了什么、怎么验。一件事一个提交，图纸、字表和代码进同一个提交；已经推了的不改。
- **给人看的字**：三种语言，中文是正本，住在 `resources/text/`，不写死在代码里。界面上只放人要的，说法照通用软件的短句。
- **图纸**：在 `docs/blueprint/tui.md`；改了界面先改图纸。
- **安全**：仓库是公开的，被 git 跟踪的文本里不写带真实用户名的路径、本机的临时目录、密钥和内网地址。推之前跑 `cargo xtask privacy`（CI 也跑）；测试要用家目录时，写 `xtask/src/privacy.rs` 里列的虚构名字。加第三方依赖之前先看许可证：仓库是 AGPL-3.0-or-later，依赖要能和它合在一起发。
- **平台**：主要照 Linux、macOS（M 系列）做和测。Windows 上要编得过，格式、clippy、文档、单元测试照跑；伪终端测试只在 Linux、macOS 上跑，因为 ConPTY 转按键的时序不稳，Esc 这类键会偶发丢。Unix 专用的写法关在 `cfg(unix)` 里。
