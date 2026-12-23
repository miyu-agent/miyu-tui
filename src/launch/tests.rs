//! 用程序开的退路（蓝图「展示」第 7 条）：Linux 上照假的 `xdg-mime`、`gio`、浏览器和桌面文件走几条路。

mod names;
#[cfg(all(unix, not(target_os = "macos")))]
mod opener;

#[cfg(all(unix, not(target_os = "macos")))]
mod linux {
    use std::os::unix::fs::PermissionsExt;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use crate::launch::{Env, Launched, launch};

    /// 一套假的：`bin` 里放假程序（`xdg-mime query filetype` 说 `filetype`、`query default` 说 `default`，空的是没有；
    /// 别的把名字和参数记进 `log`），`share/applications` 里放桌面文件（名字、写不写 `Terminal=true`）。
    pub(super) struct Fake {
        dir: PathBuf,
        log: PathBuf,
    }

    impl Fake {
        pub(super) fn new(
            tag: &str,
            programs: &[&str],
            filetype: &str,
            default: &str,
            desktops: &[(&str, bool)],
        ) -> Fake {
            let dir =
                std::env::temp_dir().join(format!("miyu-launch-{tag}-{}", std::process::id()));
            drop(std::fs::remove_dir_all(&dir));
            let bin = dir.join("bin");
            let apps = dir.join("share/applications");
            std::fs::create_dir_all(&bin).unwrap();
            std::fs::create_dir_all(&apps).unwrap();
            let log = dir.join("log");
            std::fs::write(&log, "").unwrap();
            for name in programs {
                let body = match *name {
                    "xdg-mime" => format!(
                        "#!/bin/sh\ncase \"$2\" in\n  filetype) printf '%s' '{filetype}' ;;\n  \
                         default) printf '%s' '{default}' ;;\nesac\n"
                    ),
                    _ => format!("#!/bin/sh\necho '{name}' \"$@\" >> '{}'\n", log.display()),
                };
                let file = bin.join(name);
                std::fs::write(&file, body).unwrap();
                std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            for (name, terminal) in desktops {
                let body =
                    format!("[Desktop Entry]\nName={name}\nExec={name} %U\nTerminal={terminal}\n");
                std::fs::write(apps.join(name), body).unwrap();
            }
            Fake { dir, log }
        }

        pub(super) fn env(&self, browser: Option<&str>) -> Env {
            Env {
                path: Some(self.dir.join("bin").into()),
                browser: browser.map(Into::into),
                data_dirs: Some(vec![self.dir.join("share")]),
            }
        }

        pub(super) fn dir(&self) -> &Path {
            &self.dir
        }

        pub(super) fn log(&self) -> &Path {
            &self.log
        }

        /// 换一个 `xdg-mime`：文件说是 `filetype`，默认程序照种类答（`defaults` 里没有的种类答空的）。
        fn kinds(&self, filetype: &str, defaults: &[(&str, &str)]) {
            let answers: String = defaults
                .iter()
                .map(|(kind, id)| format!("    {kind}) printf '%s' '{id}' ;;\n"))
                .collect();
            let body = format!(
                "#!/bin/sh\nif [ \"$2\" = filetype ]; then printf '%s' '{filetype}'; exit; fi\n\
                 case \"$3\" in\n{answers}esac\n"
            );
            std::fs::write(self.dir.join("bin/xdg-mime"), body).unwrap();
        }

        /// 另放一个什么都不做、说没成的 `name`。
        pub(super) fn refuses(&self, name: &str) {
            let file = self.dir.join("bin").join(name);
            std::fs::write(&file, "#!/bin/sh\nexit 1\n").unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }

        /// 等假程序记下一行（打开它的程序在后台写）。
        pub(super) fn logged(&self) -> String {
            let end = Instant::now() + Duration::from_secs(5);
            loop {
                let text = std::fs::read_to_string(&self.log).unwrap_or_default();
                if !text.is_empty() || Instant::now() > end {
                    return text.trim().to_string();
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            drop(std::fs::remove_dir_all(&self.dir));
        }
    }

    #[test]
    fn the_default_program_is_launched_from_its_desktop_file() {
        let fake = Fake::new(
            "default",
            &["xdg-mime", "gio", "xdg-open"],
            "text/markdown",
            "typora.desktop",
            &[("typora.desktop", false)],
        );
        let got = launch(Path::new("/tmp/a.md"), "text/plain", &fake.env(None));
        assert_eq!(got, Launched::Default);
        let desktop = fake.dir().join("share/applications/typora.desktop");
        assert_eq!(
            fake.logged(),
            format!("gio launch {} /tmp/a.md", desktop.display()),
            "不交给 xdg-open 自己认"
        );
    }

    #[test]
    fn the_kind_is_asked_for_the_file_itself() {
        // 2026-10-18 项目主人验：核心认不出的给 application/octet-stream，Word 文档就被交给了别的程序；
        // 照文件本身问，问到的才是它的种类。
        let fake = Fake::new(
            "filetype",
            &["xdg-mime", "gio", "xdg-open"],
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "wordcraft.desktop",
            &[("wordcraft.desktop", false)],
        );
        let got = launch(
            Path::new("/tmp/a.docx"),
            "application/octet-stream",
            &fake.env(None),
        );
        assert_eq!(got, Launched::Default);
        let desktop = fake.dir().join("share/applications/wordcraft.desktop");
        assert_eq!(
            fake.logged(),
            format!("gio launch {} /tmp/a.docx", desktop.display())
        );
    }

    #[test]
    fn the_kind_the_core_said_is_used_when_the_file_says_nothing() {
        let fake = Fake::new(
            "fallback",
            &["xdg-mime", "gio", "xdg-open"],
            "",
            "imv.desktop",
            &[("imv.desktop", false)],
        );
        let got = launch(Path::new("/tmp/a.png"), "image/png", &fake.env(None));
        assert_eq!(got, Launched::Default);
        let desktop = fake.dir().join("share/applications/imv.desktop");
        assert_eq!(
            fake.logged(),
            format!("gio launch {} /tmp/a.png", desktop.display())
        );
    }

    #[test]
    fn a_default_that_needs_a_terminal_is_launched_too() {
        // 2026-10-18 项目主人验：gio launch 自己套一个终端窗口，vim 这样的程序照样开得起来；以前当没有默认程序。
        let fake = Fake::new(
            "terminal",
            &["xdg-mime", "gio", "chromium"],
            "text/plain",
            "vim.desktop",
            &[("vim.desktop", true)],
        );
        let got = launch(Path::new("/tmp/a.md"), "text/plain", &fake.env(None));
        assert_eq!(got, Launched::Default);
        let desktop = fake.dir().join("share/applications/vim.desktop");
        assert_eq!(
            fake.logged(),
            format!("gio launch {} /tmp/a.md", desktop.display()),
            "不交浏览器"
        );
    }

    /// 照种类 `filetype` 开 `/tmp/a`，浏览器也装着，种类库里的上下级是 `subclasses`：谁开的、收到了什么。
    fn opened(filetype: &str, defaults: &[(&str, &str)], subclasses: &str) -> (Launched, String) {
        let desktops = [("vim.desktop", true), ("firefox.desktop", false)];
        let tag = format!("kind-{}", filetype.replace('/', "-"));
        let fake = Fake::new(&tag, &["xdg-mime", "gio", "chromium"], "", "", &desktops);
        fake.kinds(filetype, defaults);
        let mime = fake.dir().join("share/mime");
        std::fs::create_dir_all(&mime).unwrap();
        std::fs::write(mime.join("subclasses"), subclasses).unwrap();
        let got = launch(Path::new("/tmp/a"), "text/plain", &fake.env(None));
        let apps = fake.dir().join("share/applications");
        let logged = fake.logged();
        (got, logged.replace(&format!("{}/", apps.display()), ""))
    }

    /// 只有纯文本有默认程序。
    const PLAIN: &[(&str, &str)] = &[("text/plain", "vim.desktop")];

    fn editor() -> (Launched, String) {
        (Launched::Default, "gio launch vim.desktop /tmp/a".into())
    }

    fn browser() -> (Launched, String) {
        (Launched::Browser, "chromium /tmp/a".into())
    }

    #[test]
    fn text_without_its_own_default_opens_with_the_one_for_plain_text() {
        // 脚本、源码大多没有自己的默认程序：`xdg-mime` 说 `.sh` 是 text/x-shellscript，原来掉进浏览器。
        assert_eq!(opened("text/x-shellscript", PLAIN, ""), editor());
        // `text/plain` 也没有的才交浏览器。
        assert_eq!(opened("text/x-python", &[], ""), browser());
        assert_eq!(opened("text/plain", &[], ""), browser());
    }

    #[test]
    fn a_page_or_a_picture_without_its_own_default_goes_to_the_browser() {
        // 2026-10-24 项目主人嫌过「点 .html 进了编辑器」。种类库里它们都在 text/plain 下面，也不算。
        let under = "text/html text/plain\napplication/xhtml+xml application/xml\n\
                     image/svg+xml application/xml\napplication/xml text/plain\n";
        for kind in ["text/html", "application/xhtml+xml", "image/svg+xml"] {
            assert_eq!(opened(kind, PLAIN, under), browser(), "{kind}");
        }
        // 自己有默认程序的照自己的。
        let own = [PLAIN[0], ("text/x-c", "firefox.desktop")];
        let got = opened("text/x-c", &own, "");
        assert_eq!(got.1, "gio launch firefox.desktop /tmp/a");
    }

    #[test]
    fn what_the_kinds_place_under_plain_text_opens_like_it() {
        // GNOME 上 `.toml` 是 application/toml，种类库里它在 text/plain 下面。
        let toml = "application/pdf application/x-other\napplication/toml text/plain\n";
        assert_eq!(opened("application/toml", PLAIN, toml), editor());
        // 隔着几层的、有几个上级的也算。
        let far = "application/b text/plain\napplication/a application/x-executable\n\
                   application/a application/b\n";
        assert_eq!(opened("application/a", PLAIN, far), editor());
        // 别的、种类库里没写的照旧进浏览器。
        assert_eq!(opened("application/pdf", PLAIN, toml), browser());
        assert_eq!(opened("application/zip", PLAIN, ""), browser());
    }

    #[test]
    fn kinds_in_a_ring_end_and_only_eight_levels_are_climbed() {
        let ring = "application/r1 application/r2\napplication/r2 application/r1\n";
        assert_eq!(opened("application/r1", PLAIN, ring), browser());
        // `levels` 层以后是 text/plain。
        let chain = |levels: usize| -> String {
            let up =
                |n: usize| format!("application/{levels}-{n} application/{levels}-{}\n", n + 1);
            let last = format!("application/{levels}-{levels} text/plain\n");
            (1..levels).map(up).chain([last]).collect()
        };
        assert_eq!(opened("application/8-1", PLAIN, &chain(8)), editor());
        assert_eq!(opened("application/9-1", PLAIN, &chain(9)), browser());
    }

    #[test]
    fn without_a_default_browser_from_the_environment_opens_it() {
        let fake = Fake::new("browser-env", &["xdg-mime", "mybrowser"], "", "", &[]);
        let got = launch(
            Path::new("/tmp/b.md"),
            "text/markdown",
            &fake.env(Some("mybrowser --new %s")),
        );
        assert_eq!(got, Launched::Browser);
        assert_eq!(fake.logged(), "mybrowser --new /tmp/b.md");
    }

    #[test]
    fn nothing_to_open_it_with_says_so() {
        let fake = Fake::new("nothing", &["xdg-mime"], "", "", &[]);
        assert_eq!(
            launch(
                Path::new("/tmp/a.bin"),
                "application/octet-stream",
                &fake.env(None)
            ),
            Launched::Nothing
        );
        assert_eq!(std::fs::read_to_string(fake.log()).unwrap(), "");
    }
}
