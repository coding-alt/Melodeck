# 音栈 Melodeck

本地优先的桌面音乐搜索、下载、播放与文件管理工具，使用 **Tauri 2 + React 19 + Rust** 构建。

![音栈 Melodeck](docs/screenshots/search-light.png)

## 功能

- 五音源聚合搜索：酷我、网易云、酷狗、QQ 音乐、音乐库。
- 渐进式结果展示、格式过滤、字段筛选、排序与多选；完全不可用的歌曲自动过滤。
- 本地优先播放、边下边播、播放队列、循环模式、音量与逐字歌词面板。
- Range 分片下载、断点续传、暂停/继续/取消/重试、默认 4 路并行。
- 音频、`.lrc`、逐字 `.lrcx`、封面 `.jpg`/`.png` 下载；可选 MP3/FLAC 标签内嵌。
- 下载任务、500 条本地历史、已下载文件管理、批量改名与旧歌词整理。
- 无账号、无登录、无遥测；设置、历史、缓存全部保存在本机。
- Material 3 风格界面，支持浅色、深色、跟随系统与 80%–120% 字号。

## 范围与边界

- 首版仅支持 Windows、macOS、Linux 桌面端。
- 保留参考项目当前可用的五个音源；不提供付费/VIP/DRM 绕过，也不内置音频内容。
- 外部音源接口可能变更或限流。每个来源独立失败降级，不会阻塞其它来源。
- 设置与历史按平台标准目录存储，输出目录默认是系统音乐目录下的 `Melodeck`。

## 技术结构

```text
src/                         React + TypeScript 界面与状态
  components/                导航、播放器、歌词/队列抽屉、反馈组件
  pages/                     搜索、下载中心、设置
  store/                     Zustand 应用状态与播放编排
  lib/                       Tauri API、格式化与 LRC 解析
src-tauri/src/
  sources/                   五音源适配、签名/解析、第三方兜底与歌词
  downloads.rs               Range 下载、续传、封面、歌词、历史与缓存
  player.rs                  rodio/CPAL 原生音频线程
  metadata.rs                MP3 ID3v2 / FLAC 标签内嵌
  history.rs / settings.rs   本地持久化与安全写入
```

## 开发

前置环境：Node.js 22+、pnpm、Rust 1.85+、Tauri 2 对应的系统依赖。

```bash
pnpm install
pnpm tauri dev
```

浏览器界面预览可运行 `pnpm dev`；浏览器模式使用内存预览数据，真实搜索和播放需使用 Tauri。

## 检查与构建

```bash
pnpm test:run
pnpm build
cargo test --manifest-path src-tauri/Cargo.toml --lib
pnpm tauri build
```

在线音源冒烟测试：

```bash
for source in kuwo netease kugou qq yinyueku; do
  cargo run --manifest-path src-tauri/Cargo.toml --example source_smoke -- "$source" "晴天"
done
```

## 本地数据

| 平台 | 配置与会话数据 | 默认下载目录 |
| --- | --- | --- |
| macOS | `~/Library/Application Support/Melodeck` | `~/Music/Melodeck` |
| Windows | `%APPDATA%\Melodeck` | 系统音乐/下载目录下的 `Melodeck` |
| Linux | `$XDG_CONFIG_HOME/Melodeck` 或 `~/.config/Melodeck` | 系统音乐/下载目录下的 `Melodeck` |

试听缓存位于系统缓存目录的 `Melodeck/streams`，可在设置中单独修改或清空。

## 许可与致谢

Melodeck 以 Apache-2.0 许可发布。协议兼容行为参考 [LenoMusic](https://github.com/cheng8214/LenoMusic)（Apache-2.0）与 [LenoLang](https://github.com/cheng8214/LenoLang)（MIT），详情见 [NOTICE](NOTICE)。

本项目仅用于按用户请求获取公开可访问的直链并保存到本地；音频版权归各平台及权利人所有。请遵守平台条款，仅进行个人合法用途。
