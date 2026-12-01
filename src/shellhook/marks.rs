//! 启动文件里别人写的、带一对记号的一段（旧版那一份、LiteMiyu 那一份共用，蓝图「旧版那一份」第 1 条）：认哪几行，照字节
//! 去掉。文件不是 UTF-8 的也一样。

/// 一段：第几行到第几行（含两行记号），字节从哪到哪（含结尾记号那一行的换行）。
pub(super) struct Block {
    pub first: usize,
    pub last: usize,
    pub start: usize,
    pub end: usize,
}

/// 找出 `begin`、`end` 之间的几段：一段是一个整行（两头的空白、行尾的 `\r` 不算）的结尾记号和它前面最近的那个整行的开头
/// 记号之间。开头后面没等到结尾又来一个开头的，前一个算没有结尾（被人动过的文件里，不从它一路删到后面那一段的结尾，连着
/// 中间用户自己的行）；前面没有开着的开头的结尾不算。交回几段，和没有结尾的那几个开头在第几行。
pub(super) fn scan(text: &[u8], begin: &str, end: &str) -> (Vec<Block>, Vec<usize>) {
    let mut blocks = Vec::new();
    let mut orphans = Vec::new();
    let mut open: Option<(usize, usize)> = None;
    let mut at = 0;
    for (i, line) in text.split_inclusive(|&b| b == b'\n').enumerate() {
        let bare = line.trim_ascii();
        let next = at + line.len();
        if bare == begin.as_bytes() {
            if let Some((first, _)) = open {
                orphans.push(first);
            }
            open = Some((i + 1, at));
        } else if bare == end.as_bytes()
            && let Some((first, start)) = open.take()
        {
            blocks.push(Block {
                first,
                last: i + 1,
                start,
                end: next,
            });
        }
        at = next;
    }
    orphans.extend(open.map(|(first, _)| first));
    (blocks, orphans)
}

/// 去掉那几段，别的字节一个不动。
pub(super) fn strip(text: &[u8], blocks: &[Block]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;
    for block in blocks {
        out.extend_from_slice(&text[at..block.start]);
        at = block.end;
    }
    out.extend_from_slice(&text[at..]);
    out
}
