---
title: C 和其他语言
summary: 这个库、它的函数，以及传进传出的数据。
of: a1beb1ebaf
---

能调用 C 的语言都能用。库里是核心，外围的循环由你写，session 的记录也由你存。打开 `loop` 这个选项，它还会记下哪些 want 还没回答，对停不下来的任务不再等待，写入失败时让你重试：[循环](format.md#the-loop)。进出的数据都是 MessagePack，多数语言都有现成的库。

到 [release 的文件](https://github.com/Kohaku-Lab/Karyo/releases/latest)下载 `karyo-c-版本-系统`，支持 Windows、macOS、Linux 的 x86-64 和 ARM。里面有动态库和静态库、两个头文件，以及下面的示例。写 C 的话，`karyo_pack.h` 可以打包和读取这些字节。

## 函数

| 函数 | 作用 |
|---|---|
| `karyo_open(options, length, &one)` | 创建一个核心；session 的记录也放在 options 里 |
| `karyo_start(one, how, length)` | 打开后调用一次，接着做还没做完的事 |
| `karyo_step(one, inputs, length)` | 送进同一时刻发生的所有事 |
| `karyo_look(one)` | 看当前的对话、还没结束的工具调用和等待中的事件 |
| `karyo_out(one, &length)` | 上一次调用的结果：want，或 `karyo_look` 看到的内容 |
| `karyo_error(one)`、`karyo_error_at(one)` | 上一次调用为什么失败，是哪一条输入 |
| `karyo_free(one)` | 释放 |

所有函数都会马上返回。核心可以换线程用，但同一时间只能有一个线程使用。

## 最小的 Agent

<!-- code: smallest.c -->

在 Linux 和 macOS 上，到解压后的文件夹里运行：

```bash
cc -std=c11 -Iinclude smallest.c -Llib -lkaryo_c -o smallest
```

运行时，程序要找得到动态库。在 Windows 上链接 `lib/karyo_c.dll.lib`；用 MinGW 则链接 `lib/karyo_c.dll`。

## 延伸阅读

- [字节格式](format.md)：所有输入、want 和 session 的记录
- [host 要做的事](host.md)：顺序、绝对不能做的事，以及 session 需要什么
