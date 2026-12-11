//! 管道交来那句话以后，把标准输入接回终端（issue #532）。
//!
//! 接的是终端的真实设备（`/dev/ttys003`、`/dev/pts/2`），不是 `/dev/tty`：macOS 的 kqueue 认不得 `/dev/tty`（注册报
//! EINVAL，poll 回 POLLNVAL），crossterm 读不了按键，问 kitty 键盘协议时在它自己的循环里空转、再也不返回。真实设备两边都认。

use std::io::{self, IsTerminal};
use std::os::fd::AsFd;
use std::path::PathBuf;

/// 哪个都不是终端时退回的：Linux 上照样读得了，macOS 上读不了的由 [`crate::modes::keyboard`] 当场报错。
const FALLBACK: &str = "/dev/tty";

/// 标准输入不是终端（管道交来的）的接回终端：照标准输出、标准错误连着的那个终端的设备开。
pub(super) fn stdin_to_tty() -> io::Result<()> {
    if io::stdin().is_terminal() {
        return Ok(());
    }
    let path = device_of(&[io::stdout().as_fd(), io::stderr().as_fd()]);
    let tty = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)?;
    rustix::stdio::dup2_stdin(&tty)?;
    Ok(())
}

/// `fds` 里头一个连着终端的那个终端的设备路径；都不是终端、问不到名字的是 `/dev/tty`。
fn device_of(fds: &[std::os::fd::BorrowedFd<'_>]) -> PathBuf {
    fds.iter()
        .filter(|fd| rustix::termios::isatty(fd))
        .find_map(|fd| rustix::termios::ttyname(fd, Vec::new()).ok())
        .and_then(|name| name.into_string().ok())
        .map_or_else(|| PathBuf::from(FALLBACK), PathBuf::from)
}

#[cfg(test)]
mod tests {
    use std::fs::File;
    use std::os::fd::AsFd;
    use std::path::PathBuf;

    use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};

    use super::device_of;

    /// 一对伪终端，交回从属那头开着的文件和它的路径。
    fn pty() -> (rustix::fd::OwnedFd, File, PathBuf) {
        let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY).unwrap();
        grantpt(&master).unwrap();
        unlockpt(&master).unwrap();
        let name = ptsname(&master, Vec::new()).unwrap().into_string().unwrap();
        let slave = File::options().read(true).write(true).open(&name).unwrap();
        (master, slave, PathBuf::from(name))
    }

    #[test]
    fn picks_the_real_device_not_dev_tty() {
        let (_master, slave, name) = pty();
        let null = File::open("/dev/null").unwrap();
        assert_eq!(device_of(&[null.as_fd(), slave.as_fd()]), name);
    }

    #[test]
    fn falls_back_to_dev_tty_without_a_terminal() {
        let null = File::open("/dev/null").unwrap();
        assert_eq!(
            device_of(&[null.as_fd(), null.as_fd()]),
            PathBuf::from("/dev/tty")
        );
    }
}
