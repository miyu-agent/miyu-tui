//! 伪终端测试里跑着的那份核心（从 `home.rs` 拆出来，2026-10-11）：照剧本回话，测试可以停掉它、再起来，好测断线和
//! 重连（review B 批）。停掉是丢掉监听器、锁和每一条连接，和核心进程退出一样；数据根照旧，再起来读回原来的会话。
//! 冻住是整个运行时卡住、什么都不收发：界面这时发的请求停在路上，接着停掉，就是「请求在途时断了线」。

use std::future::Future;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use miyu_endpoint::config::Config;
use miyu_endpoint::{Core, run};
use miyu_ipc::{Dirs, OpenError, Opened, open};
use miyu_session::testkit::Script;
use miyu_store::resources::ResourceRoot;
use miyu_store::root::DataRoot;
use miyu_tool::{Catalog, Tool};
use tokio::sync::mpsc::error::TryRecvError;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::{WAIT, resources};

/// 叫核心停、起、冻住。
enum Switch {
    Stop,
    Start,
    Freeze,
}

/// 跑在自己线程的运行时里的核心；丢掉它时线程照旧跑着，跟着测试进程走。
pub struct Running {
    switch: UnboundedSender<Switch>,
    /// 登记哪些工具：每次（重新）起来照这时的读，停着时能换（[`Running::restart_with`]）。
    tools: Arc<Mutex<Tools>>,
    /// 停好了、起好了各报一声。
    done: Receiver<()>,
    _thread: std::thread::JoinHandle<()>,
}

/// 核心登记哪些工具。
#[derive(Clone)]
pub enum Tools {
    /// 没有工具。
    None,
    /// 照出厂清单登记（读写文件、跑命令这些）。
    Shipped,
    /// 同 `Shipped`，`shell` 换成假的（核心 BS-1 中）：她调 `shell` 时参数写 `{"commands": [[工具, 参数原文], …]}`，命令里的
    /// `miyu pkg` 照先后经通道调这几件（装卸包不在她的工具面上了，只能这样调）。
    CommandShell,
    /// 只有这几件（带显示名的假工具这类，`miyu_tool::testkit`）。
    Only(Vec<Arc<dyn Tool>>),
    /// 同 `Shipped`，`package` 所在的那一包换成这一件（访问类别 `install` 的假 `package`，同核心命令行测试的
    /// `support/asking.rs`）：完全放开下装包每次都问人，端到端测试拿它引出确认（核心 SEC-8 起高危命令不再问，HZ-3 起也不再拦）。
    Installer(Arc<dyn Tool>),
}

impl Running {
    /// 在 `root` 上起核心，等它在听了才交回，工具照 `tools` 登记。
    pub fn start(root: DataRoot, script: Script, tools: Tools) -> Running {
        let (switch, mut orders) = unbounded_channel();
        let (report, done) = channel();
        let script = Arc::new(script);
        let tools = Arc::new(Mutex::new(tools));
        let shared = Arc::clone(&tools);
        let thread = std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .expect("起得来运行时");
            runtime.block_on(async move {
                let dirs = Dirs {
                    runtime_dir: None,
                    ..Dirs::current()
                };
                loop {
                    let opened = open_when_free(&root, &dirs).await;
                    let now = shared
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .clone();
                    let core = Arc::new(build(&root, Arc::clone(&script), now, opened.token));
                    // 照开关拉起开着的扩展，和真核心起来时一样（界面块的测试装了扩展，`tests/widgets.rs`）。
                    core.start_extensions();
                    // 唤醒表也照真核心起来（ACC-1121-#1：原来不起，`/loop` 收下了却从不到点，循环交进会话的那一句测不到）。
                    // 核心没了它下一次醒来就收手，句柄不用留。
                    drop(core.start_schedules());
                    if report.send(()).is_err() {
                        return;
                    }
                    if !serve_until_stopped(run(opened.listener, core), &mut orders, &report).await
                    {
                        return;
                    }
                    // 让被丢掉的连接收完尾再报停好了。
                    tokio::task::yield_now().await;
                    if report.send(()).is_err()
                        || !matches!(orders.recv().await, Some(Switch::Start))
                    {
                        return;
                    }
                }
            });
        });
        done.recv_timeout(WAIT).expect("核心起来了");
        Running {
            switch,
            tools,
            done,
            _thread: thread,
        }
    }

    /// 停掉，换成登记这些工具，再起来（工具出了目录以后的样子）。
    pub fn restart_with(&self, tools: Tools) {
        self.stop();
        *self.tools.lock().unwrap_or_else(PoisonError::into_inner) = tools;
        self.restart();
    }

    /// 停掉核心：连着的界面断线。
    pub fn stop(&self) {
        self.order(Switch::Stop, "核心停了");
    }

    /// 冻住：什么都不收发，界面发的请求停在路上；接着只能 [`Running::stop`]。
    pub fn freeze(&self) {
        self.order(Switch::Freeze, "核心冻住了");
    }

    /// 再起来：界面重连上来。
    pub fn restart(&self) {
        self.order(Switch::Start, "核心又起来了");
    }

    fn order(&self, order: Switch, what: &str) {
        if self.switch.send(order).is_err() {
            panic!("核心的线程没了");
        }
        self.done.recv_timeout(WAIT).expect(what);
    }
}

/// 打开数据根。重启时上一份刚丢掉，它起的任务在负载下可能还没收完尾、锁还没放开（2026-10-12 整组跑 10 次红 1 次：
/// 「已经有一个核心在跑」）：让出去等一会再试，旧的任务好收尾，最多 [`WAIT`]。
async fn open_when_free(root: &DataRoot, dirs: &Dirs) -> Opened {
    let end = Instant::now() + WAIT;
    loop {
        match open(root, dirs) {
            Ok(opened) => return opened,
            Err(OpenError::Running) if Instant::now() < end => {
                tokio::time::sleep(Duration::from_millis(20)).await;
            }
            Err(error) => panic!("起不来：{error}"),
        }
    }
}

/// 跑着 `serving`，等到叫停（交回 `true`）；交回时丢掉它，监听器、锁、每条连接都跟着没了。叫冻住的，卡住整个运行时等叫停。
async fn serve_until_stopped(
    serving: impl Future,
    orders: &mut UnboundedReceiver<Switch>,
    report: &Sender<()>,
) -> bool {
    tokio::pin!(serving);
    tokio::select! {
        _ = &mut serving => false,
        order = orders.recv() => match order {
            Some(Switch::Stop) => true,
            Some(Switch::Freeze) => report.send(()).is_ok() && frozen(orders),
            _ => false,
        },
    }
}

/// 卡住这个线程（运行时跟着停），等叫停。
fn frozen(orders: &mut UnboundedReceiver<Switch>) -> bool {
    loop {
        match orders.try_recv() {
            Ok(Switch::Stop) => return true,
            Err(TryRecvError::Empty) => std::thread::sleep(Duration::from_millis(10)),
            _ => return false,
        }
    }
}

/// 照核心起来时那样造一份：配置读登记的全部配置项接上软件包清单声明的（出厂的，加上装进家里的终端的 `tui.*` 这些，照
/// 发行包的样子：程序都算在），环境变量一个都不认。
fn build(root: &DataRoot, script: Arc<Script>, tools: Tools, token: String) -> Core {
    let shipped_root = ResourceRoot::at(resources());
    // 系统加装层（核心 SD-1）不看这台机器上装了什么：一处都不给。
    let found = || miyu_store::packages::Packages::new(&shipped_root, root, Vec::new()).read();
    let config = Config::load(
        root,
        None,
        miyu_core::settings::Packaged::as_released(&mut found()).all(),
        miyu_endpoint::config::Environment::of(&[]),
    );
    let catalog = match tools {
        // 照出厂的、装了的清单登记（核心 F-2 起：装了的内置包才登记工具）。
        Tools::Shipped => miyu_core::tools(&shipped_root, &found()).expect("工具登记得上"),
        Tools::CommandShell => {
            command_shell(miyu_core::tools(&shipped_root, &found()).expect("工具登记得上"))
        }
        Tools::Only(tools) => Catalog::new(tools).expect("登记得上"),
        Tools::Installer(tool) => installer(
            miyu_core::tools(&shipped_root, &found()).expect("工具登记得上"),
            tool,
        ),
        Tools::None => Catalog::default(),
    };
    Core::new(
        root.clone(),
        ResourceRoot::at(resources()),
        script,
        catalog,
        None::<PathBuf>,
        token,
    )
    .with_config(config)
}

/// 出厂的那一份，`shell` 换成照 `commands` 经通道调工具的假的（同核心 `miyu-endpoint` 测试的 `support/pkg.rs`）。
fn command_shell(shipped: Catalog) -> Catalog {
    let package = shipped
        .package_of("shell")
        .expect("出厂有 shell")
        .to_string();
    let mut tools: Vec<Arc<dyn Tool>> = shipped
        .specs()
        .filter(|spec| spec.name != "shell" && shipped.package_of(&spec.name) == Some(&package))
        .filter_map(|spec| shipped.get(&spec.name).cloned())
        .collect();
    tools.push(miyu_tool::testkit::Fake::commanding(
        "shell",
        // 读：假的 `shell` 自己不用问人，问的只有它经通道调的那几次。
        miyu_kernel::tool::Access::Read,
        Some(miyu_tool::RUN_IN_BACKGROUND),
        miyu_tool::testkit::Act::Commands,
    ));
    shipped.placing(&package, tools).expect("登记得上")
}

/// 出厂的那一份，`package` 所在的那一包换成 `tool`（[`Tools::Installer`]）。
fn installer(shipped: Catalog, tool: Arc<dyn Tool>) -> Catalog {
    let package = shipped
        .package_of(miyu_tool::PACKAGE)
        .expect("出厂有 package")
        .to_string();
    shipped.replacing(&package, vec![tool]).expect("登记得上")
}
