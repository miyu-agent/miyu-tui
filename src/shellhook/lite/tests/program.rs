//! LiteMiyu 的程序还在时：调它自己的 `uninstall`（假的 `litemiyu`，一段 sh 脚本，放在临时的家目录里），调不成的自己剪掉。

use std::fs;
use std::path::PathBuf;

use super::{AFTER, Ask, BEFORE, Home, Mode, answering, go, rc_with_lite};
use crate::shellhook::shells::Shell;

/// 在家目录的 `bin/` 里写一个假的 `litemiyu`：`body` 是它被调时跑的。调到的参数和看到的 `HOME` 记在家目录的 `called` 里。
fn fake(home: &Home, body: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let bin = home.at("bin");
    fs::create_dir_all(&bin).unwrap();
    let path = bin.join("litemiyu");
    let script = format!(
        "#!/bin/sh\n[ \"$1\" = probe ] && exit 0\nprintf '%s\\n' \"$*\" \"$HOME\" >> \"$HOME/called\"\n{body}\n"
    );
    fs::write(&path, script).unwrap();
    fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    // 别的测试线程正在起子进程时，刚写完的脚本可能还被它继承的写句柄占着（ETXTBSY）：先空跑到起得来为止。
    for _ in 0..200 {
        match std::process::Command::new(&path).arg("probe").status() {
            Ok(_) => return path,
            Err(e) if e.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
            Err(e) => panic!("{e}"),
        }
    }
    panic!("假的 litemiyu 一直起不来");
}

#[test]
fn answering_yes_in_a_terminal_runs_litemiyus_own_uninstall_then_goes_ahead() {
    let home = Home::new("yes");
    let rc = home.at(".bashrc");
    fs::write(&rc, rc_with_lite("bash")).unwrap();
    fs::write(home.at("clean"), [BEFORE, AFTER].concat()).unwrap();
    // 它自己的 `uninstall` 把那一段去掉（这里照它会留下的样子拷回去）。
    let program = fake(&home, "cp \"$HOME/clean\" \"$HOME/.bashrc\"");
    let mut asked = Vec::new();
    let mut answer = answering(" Y\n", &mut asked);
    let ask = Ask {
        replace: false,
        program: Some(program),
        given: None,
        mode: Mode::Ask(&mut answer),
    };
    let said = go(home.settle(Shell::Bash, ask));
    drop(answer);
    assert_eq!(asked.len(), 1);
    let called = fs::read_to_string(home.at("called")).unwrap();
    assert_eq!(
        called,
        format!(
            "shellhook uninstall --shell bash\n{}\n",
            home.root.display()
        ),
        "调的是它自己的命令，HOME 是这边认路径用的那一个"
    );
    assert_eq!(fs::read(&rc).unwrap(), [BEFORE, AFTER].concat());
    assert!(home.backups().is_empty(), "它自己去掉了，不再备份、不再剪");
    assert_eq!(
        said,
        ["已运行 litemiyu shellhook uninstall --shell bash，停用了 LiteMiyu 的终端集成"]
    );
}

#[test]
fn replace_does_not_ask_and_cuts_it_out_when_litemiyu_fails() {
    let home = Home::new("replace");
    let rc = home.at(".bashrc");
    fs::write(&rc, rc_with_lite("bash")).unwrap();
    let program = fake(&home, "echo boom >&2\nexit 3");
    let mut asked = Vec::new();
    let mut answer = answering("n", &mut asked);
    let ask = Ask {
        replace: true,
        program: Some(program),
        given: None,
        mode: Mode::Ask(&mut answer),
    };
    let said = go(home.settle(Shell::Bash, ask));
    drop(answer);
    assert!(asked.is_empty(), "--replace 不问");
    assert!(home.at("called").exists(), "先调了它自己的");
    assert_eq!(
        fs::read(&rc).unwrap(),
        [BEFORE, AFTER].concat(),
        "调不成的自己剪"
    );
    assert_eq!(
        fs::read(home.at(".bashrc.litemiyu-hook.bak")).unwrap(),
        rc_with_lite("bash")
    );
    assert!(said[0].contains("没有成功（boom）"), "{said:?}");
    assert!(said[1].contains("3–6") && said[1].contains(".bashrc.litemiyu-hook.bak"));
}
