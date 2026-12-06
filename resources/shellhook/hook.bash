# miyu shellhook 的 bash 脚本：每次 bash 起来时由 `miyu shellhook script --shell bash` 现印。bash 找不到命令时把这一行交给
# 她（设计 22 第七节）。@PROGRAM@ 在印的时候换成装的时候记下的程序，
# @HOOK@ 换成这一版脚本的记号（开着的 shell 升级以后还是旧脚本：程序看记号对不上的说一声重开）。

__miyu_shellhook() {
    @PROGRAM@ shellhook --hook @HOOK@ "$@"
}

# 找不到命令、后台回报这两条路上提前敲的字（2026-11-28 审计 F3）：那时不在 readline 里，放不回命令行，程序先写进这个 shell
# 在信箱目录里的一份，画下一个提示符时问终端一句状态（`\e[5n`），终端答的 `\e[0n` 当成一个键交给 __miyu_put_back 放回命令行。
# 认不出信箱目录的（@SPOOL@ 是空的）不收。起来时清掉同一个进程号留下的旧的。
__miyu_typed_file=
[[ -n @SPOOL@ ]] && __miyu_typed_file=@SPOOL@/$$-typed
[[ -e $__miyu_typed_file ]] && rm -f -- "$__miyu_typed_file"

command_not_found_handle() {
    # 只接人在提示符上敲、回车交给 bash 执行的那一行（`__miyu_ran`），找不到的是那一行的首词、输出直接到终端的才交给她：
    # 启动文件、提示符、PROMPT_COMMAND、命令替换、管道、函数和脚本里找不到的命令照 bash 原样报错（2026-11-28 审计 F1：原来
    # 只看是不是交互式，启动文件末尾的 `eval "$(没装的工具 init bash)"` 把她的回答当代码执行了，提示符里调了没装的命令的
    # 每画一次提示符就交一轮）。
    if [[ $- != *i* || ! -t 1 || -z $__miyu_ran || $1 != "$(__miyu_head "$__miyu_ran")" ]]; then
        printf 'bash: %s: command not found\n' "$1" >&2
        return 127
    fi
    # $$ 是这个 bash（这里在子 shell 里也不变）：后台回报交回它。这里在为这条命令分出来的子进程里，提前敲的字写进这个
    # shell 的那一份（上面），回到提示符再放回去。
    [[ -n $__miyu_typed_file && ! -d ${__miyu_typed_file%/*} ]] && mkdir -p -- "${__miyu_typed_file%/*}"
    printf '%s' "$*" | __miyu_shellhook say --shell bash --shell-pid $$ ${__miyu_typed_file:+--leftover "$__miyu_typed_file"}
    # 程序收工时不亮光标（亮早了停在最后一行末尾闪一下），这里亮。
    printf '\e[?25h'
    # 收尾行和下一个提示符之间空一行（fish 的提示符自带，bash 的不一定：2026-10-20 验收贴在一起）。
    printf '\n'
    return 127
}

# 回车（同 fish 的 __miyu_accept_line）：回车绑成「先跑 __miyu_accept_line，再执行这一行」两个键。首词是普通词、又不是任何
# 命令（`type` 认不出）的是一句话，当场在这里交给她，把第二个键换成什么都不做（这一下不执行）；多行的交给程序判。别的照
# bash 原样执行。bash 跑之前擦掉了输入的那一行（只擦提示符最后一行）：照普通的字色重画，答完把提示符前面几行补上（bash 只重画
# 最后一行），提前敲的字放回命令行（实测 bash 5.3）。
__miyu_busy=
__miyu_editing=
__miyu_report_pending=
# 回车交给 bash 执行的那一行：找不到命令时照它认是不是人敲的（画下一个提示符时清掉）。
__miyu_ran=

# 首词：跳过前面的 `变量=值`。
__miyu_head() {
    local -a words
    read -r -a words <<<"$1"
    local word
    for word in "${words[@]}"; do
        [[ $word =~ ^[A-Za-z_][A-Za-z0-9_]*= ]] && continue
        printf '%s' "$word"
        return 0
    done
    return 1
}

# 首词是不是「展开后还是它自己」的普通词：引号、`$`、括号这些会把它换成别的，判不出来，照 bash 原样执行。
__miyu_plain() {
    [[ -n $1 && $1 != *[\'\"\$\(\)~\{\}%\;\&\|\<\>\#^\!\\[:space:]]* ]]
}

# 首词是不是命令：`type` 认得出。单独一个 `-` 不算（同 zsh、fish）。多行的，`time`、`test` 这几个常出现在话里的也不算，
# 交给程序判（同 fish）。
__miyu_is_command() {
    [[ $1 == - ]] && return 1
    [[ -n $2 && " time test date which type command history " == *" $1 "* ]] && return 1
    type -t -- "$1" >/dev/null 2>&1
}

__miyu_is_talk() {
    local buffer=$1 head
    [[ -z ${buffer//[[:space:]]/} ]] && return 1
    head=$(__miyu_head "$buffer")
    if [[ $buffer != *$'\n'* ]]; then
        __miyu_plain "$head" && ! __miyu_is_command "$head"
        return
    fi
    [[ -n $head ]] && __miyu_plain "$head" && __miyu_is_command "$head" multi && return 1
    # 多行：交给程序判是命令还是一句话。0 是命令，1 是话，别的（出错）照命令。
    printf '%s' "$buffer" | __miyu_shellhook classify --shell bash 2>/dev/null
    (( $? == 1 ))
}

__miyu_accept_line() {
    # /edit 放回来的那一句（在编辑）：不管首词像不像命令都交给她（2026-11-28 审计 F2：在全屏里说的「touch 报错日志 之后……」
    # 放回来，原来先判成命令、回车就执行了）。清空了的照原样。
    if [[ -z $__miyu_editing || $READLINE_LINE != *[![:space:]]* ]] && ! __miyu_is_talk "$READLINE_LINE"; then
        __miyu_editing=
        __miyu_ran=$READLINE_LINE
        bind '"\C-x\C-b": accept-line'
        return
    fi
    bind '"\C-x\C-b": ""'
    local buffer=$READLINE_LINE redo=
    [[ -n $__miyu_editing ]] && redo=--redo
    __miyu_editing=
    history -s -- "$buffer"
    local prompt=${PS1@P}
    prompt=${prompt//$'\001'/}
    prompt=${prompt//$'\002'/}
    # 交给她的那句话照普通的字色重画在提示符最后一行后面（2026-10-23 项目主人：「让文字别回车后全部变成红色了」，原来照报错色），折下来的几行缩两格（同 fish）。
    local first=${buffer%%$'\n'*} line
    printf '%s\e[0m%s' "${prompt##*$'\n'}" "$first"
    if [[ $buffer == *$'\n'* ]]; then
        while IFS= read -r line; do
            printf '\n  %s' "$line"
        done <<<"${buffer#*$'\n'}"
    fi
    printf '\e[0m\n'
    local leftover
    leftover=$(mktemp -t miyu-shellhook.XXXXXX)
    __miyu_busy=1
    printf '%s' "$buffer" | __miyu_shellhook say --shell bash --shell-pid $$ --leftover "$leftover" $redo
    printf '\e[?25h\n'
    # 答话时来的后台回报：答完印。
    if [[ -n $__miyu_report_pending ]]; then
        __miyu_report_pending=
        __miyu_report_typed && printf '\n'
        printf '\e[?25h'
    fi
    __miyu_busy=
    # bash 只重画提示符最后一行：前面几行补上。
    [[ $prompt == *$'\n'* ]] && printf '%s\n' "${prompt%$'\n'*}"
    READLINE_LINE=
    [[ -s $leftover ]] && READLINE_LINE=$(<"$leftover")
    READLINE_POINT=${#READLINE_LINE}
    # 印回报时敲的：接在后面。
    __miyu_put_back
    # /edit 放回来的：旁边有一份 .redo 标记，记着「在编辑」，下一次回车替换上一轮重来。
    if [[ -e $leftover.redo ]]; then
        __miyu_editing=1
        rm -f -- "$leftover.redo"
    fi
    rm -f -- "$leftover"
}

# Ctrl+V（同 fish）：程序自己读剪贴板，复制的文件、图收成块（`[图片 1]`），大段的字收成 `[已粘贴 14 行]`，插进命令行；
# 说这句话时换回原文、带上附件。读不到剪贴板的不动；剪贴板里有图却贴不上的（退出码 3）在命令行上面印出程序给的原因
# （bash 跑完绑的命令自己重画命令行）。
__miyu_paste() {
    local got code
    got=$(__miyu_shellhook paste --shell-pid $$ 2>/dev/null)
    code=$?
    if ((code == 3)); then
        printf '%s\n' "$got" >&2
        return
    fi
    ((code == 0)) || return
    READLINE_LINE=${READLINE_LINE:0:READLINE_POINT}$got${READLINE_LINE:READLINE_POINT}
    READLINE_POINT=$((READLINE_POINT + ${#got}))
}

# 在编辑的那一句：Ctrl+C 清了命令行、执行了别的命令（都会画新的提示符），就不算在编辑了。
__miyu_prompt() {
    # 排在后面的 PROMPT_COMMAND（提示符主题）还要看上一条命令的退出码：照原样交回去。
    local status=$?
    __miyu_editing=
    __miyu_ran=
    # 找不到命令、后台回报时敲的字等着放回命令行：问终端一句，它答的那个「键」到了 readline 就放（上面）。
    [[ -e $__miyu_typed_file ]] && printf '\e[5n'
    return $status
}

# 印后台回报：印的时候敲的字写进这个 shell 的那一份（上面）。
__miyu_report_typed() {
    [[ -n $__miyu_typed_file && ! -d ${__miyu_typed_file%/*} ]] && mkdir -p -- "${__miyu_typed_file%/*}"
    __miyu_shellhook report --shell bash --shell-pid $$ ${__miyu_typed_file:+--leftover "$__miyu_typed_file"}
}

# 放回那一份里提前敲的字：给了 before 的（终端答话到了，期间又敲了字）接在已有的前面，没给的接在后面。
__miyu_put_back() {
    [[ -e $__miyu_typed_file ]] || return 0
    local typed
    typed=$(<"$__miyu_typed_file")
    rm -f -- "$__miyu_typed_file"
    if [[ -n $1 ]]; then
        READLINE_LINE=$typed$READLINE_LINE
        READLINE_POINT=$((READLINE_POINT + ${#typed}))
    else
        READLINE_LINE+=$typed
        READLINE_POINT=${#READLINE_LINE}
    fi
}
PROMPT_COMMAND="__miyu_prompt${PROMPT_COMMAND:+;$PROMPT_COMMAND}"

# readline 每次读一行都把终端的特殊键（stty 的 lnext 是 ^V）重新绑回它自己的（quoted-insert），盖掉下面的 Ctrl+V
# （2026-10-22 验收：bash 里 Ctrl+V 没反应）。关掉：退格、Ctrl+U、Ctrl+W 这些默认键表里本来就绑着。
bind 'set bind-tty-special-chars off'
# Ctrl+J 在命令行里换行（同 fish），敲多行的话。
__miyu_newline() {
    READLINE_LINE=${READLINE_LINE:0:READLINE_POINT}$'\n'${READLINE_LINE:READLINE_POINT}
    READLINE_POINT=$((READLINE_POINT + 1))
}

# vi 的命令模式按回车也走判断（Esc 以后回车）。
for __miyu_map in emacs vi-insert vi-command; do
    bind -m "$__miyu_map" -x '"\C-x\C-a": __miyu_accept_line'
    bind -m "$__miyu_map" '"\C-x\C-b": accept-line'
    bind -m "$__miyu_map" '"\C-m": "\C-x\C-a\C-x\C-b"'
    bind -m "$__miyu_map" -x '"\C-v": __miyu_paste'
    # 终端答 `\e[5n` 的那一句（见 __miyu_prompt）。
    bind -m "$__miyu_map" -x '"\e[0n": __miyu_put_back before'
done
for __miyu_map in emacs vi-insert; do
    bind -m "$__miyu_map" -x '"\C-j": __miyu_newline'
done
unset __miyu_map

# 后台回报（设计 22 第七节「后台任务和回报」）：盯后台的进程给这个 bash 发 SIGUSR1。bash 停在提示符上等你敲的时候不办
# 信号，等你回车、这一行读完、命令还没跑的时候才办；前台在跑命令（vim、她正在答）的，等它结束才办（实测 bash 5.3）。
# 那时都不在画提示符：直接印。所以停在提示符上来的回报，要等你下一次回车，印在那条命令前面。
__miyu_report() {
    # 她正在答（回车那一下里）：答完再印。
    if [[ -n $__miyu_busy ]]; then
        __miyu_report_pending=1
        return
    fi
    __miyu_report_typed && printf '\n'
    printf '\e[?25h'
}
trap '__miyu_report' USR1
