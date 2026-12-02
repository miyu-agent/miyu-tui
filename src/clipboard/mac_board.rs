//! macOS 上在进程里问 `NSPasteboard`（只在 macOS 上编）：读字、读复制的文件、读图、写字，都不起别的程序。挑哪一样的规矩在
//! `apple.rs`。用的是 `objc2-app-kit` 里标成安全的几个方法；每一下包在一个自动释放池里，借来的对象当场放掉。

use objc2::rc::autoreleasepool;
use objc2_app_kit::NSPasteboard;
use objc2_foundation::NSString;

/// 字（UTF-8 的纯文本）。
const TEXT: &str = "public.utf8-plain-text";

/// 系统的通用剪贴板。
pub(super) struct General;

impl super::apple::Board for General {
    fn types(&self) -> Vec<String> {
        autoreleasepool(|_| {
            NSPasteboard::generalPasteboard()
                .types()
                .map(|list| list.to_vec().iter().map(|kind| kind.to_string()).collect())
                .unwrap_or_default()
        })
    }

    fn data(&self, kind: &str) -> Option<Vec<u8>> {
        autoreleasepool(|_| {
            NSPasteboard::generalPasteboard()
                .dataForType(&NSString::from_str(kind))
                .map(|data| data.to_vec())
        })
    }

    fn file_urls(&self) -> Vec<String> {
        autoreleasepool(|_| {
            let kind = NSString::from_str(super::apple::FILE_URL);
            NSPasteboard::generalPasteboard()
                .pasteboardItems()
                .map(|items| {
                    items
                        .to_vec()
                        .iter()
                        .filter_map(|item| item.stringForType(&kind))
                        .map(|url| url.to_string())
                        .collect()
                })
                .unwrap_or_default()
        })
    }
}

/// 剪贴板里的字；没有字的是 `None`。
pub(super) fn text() -> Option<String> {
    autoreleasepool(|_| {
        NSPasteboard::generalPasteboard()
            .stringForType(&NSString::from_str(TEXT))
            .map(|text| text.to_string())
    })
}

/// 把字放进剪贴板（先清掉原来的）；放成了是 `true`。
pub(super) fn write(text: &str) -> bool {
    autoreleasepool(|_| {
        let board = NSPasteboard::generalPasteboard();
        board.clearContents();
        board.setString_forType(&NSString::from_str(text), &NSString::from_str(TEXT))
    })
}
