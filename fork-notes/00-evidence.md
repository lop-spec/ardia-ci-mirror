> 提交版（脱敏）：个人目录以尖括号占位，原始截图、样本与安装目录不入库；完整取证原件保留在本机。

# Ardia 二创 · 取证档案（2026-12-23）

> 本文件是“方案取证”阶段的汇总；所有事实带 文件:行号 证据；推断单独标注。仓库路径 `R=<repo>`（GPLv3，fork 自 ardia-browser/ardia，远端 origin=https://github.com/lop-spec/ardia ，HEAD 9a5a272）。本机安装版：0.2.53-nightly.8（build 12873，shell=gpui），`%LOCALAPPDATA%\Programs\Ardia`。系统：Windows 10 22H2 (10.0.19045) x64，2560x1440@150%，暗色主题，32GB 内存，C 盘余 ~200GB。

## 0. 用户诉求（原文要点）
1. “二创” Ardia 并发布到用户 GitHub（已完成 fork `lop-spec/ardia`、本地克隆、本地工作区）。
2. 窗口的关闭/最大化(还原)/最小化按钮放到最右边（现在在左上角，像 macOS，UIA 实测：最小化 rect 42,33 / 向下还原 69,33 / 关闭 96,33，菜单 15,33）。
3. 删除不常用功能。
4. 参考“极速浏览器”（本机 `<jisu-browser>`，也是 lop-spec 的仓库）和 Thorium，看哪些优化适用于 Ardia。
5. 修好“身份验证器”扩展弹窗不显示的问题。
6. CDP 调试提示（“Playwright Extension — Pi Background”已开始调试此浏览器）不再显示到前台，参考极速浏览器。
7. 性能、架构、交互“优化 1000 倍”；核心是长期稳定性。
8. 流程：我做全部取证 → 与 GPT-6.3 对话反复对方案直到共识 → X 模型给意见/验收 → 新建 deepseek1214 max 会话开启目标（Goal）模式持续执行 → X 模型验收所有交付达标才结束，否则继续推进。

## 1. 架构事实（先读）
- 桌面端 = Rust GPUI 应用外壳（`crates/ardia-app-host` 为 cdylib，产物 `ardia_app_host.dll` 装配为 `ArdiaApp.dll`）+ 内嵌自编译 Chromium 引擎（`Ardia.exe` 就是引擎 zip 里的 `chrome.exe` 改名；`R\scripts\windows\gpui-layout.ps1:2-5`、`assemble-gpui.ps1:130,154-161`；`.github/workflows/windows.yml:306,635`）。
- 引擎 prebuilt 固定：`scripts/windows/engine/prebuilt.json` → release `windows-engine-efc888281c52`，Chromium 159.0.8154.112，win-x64 zip `ardia-chromium-win-x64.zip` sha256 `c14b9226…`，约 472MB 解包、chrome.dll 332MB（`spec/engine/build-windows.md:69`）。该 release 是 draft（`scripts/windows/windows.md:505-512`），非 collaborator 的 fork/CI 拿不到；**本机已安装目录里就是同一套引擎文件**（Ardia.exe/ArdiaApp.dll 之外的 chrome.dll、pak 等，597MB），本地 folder build 可直接当 engine 源。
- 版本号来自 `version.env:1`=`0.2.53-nightly.8`；装配时写 `Ardia.build.json {version,build,cpu,shell:"gpui"}`。
- 旧 WebUI/react-native 外壳已删除（`scripts/windows/windows.md:20-31`）；`gpui-adopted.json` 是本机 12-22 17:00 左右从旧壳迁移数据留下的备份标记。
- GPLv3（`R\LICENSE`）+ NOTICE；fork 公开即满足再分发义务。

## 2. 构建与交付链路（取证）
- 需 Rust 1.100.0（`rust-toolchain.toml`，edition 2024）+ target `x86_64-pc-windows-msvc`；**本机 rustup 无任何已装工具链**（`rustup toolchain list` = no installed toolchains）。
- 需 MSVC + Windows SDK + CMake（`Cargo.lock` 含 `aws-lc-sys` 走 cmake；`embed-resource` 需 rc）。**本机 VS 2022 目录为空（无 MSVC/SDK/CMake）**；有 VS Installer（`C:\Program Files (x86)\Microsoft Visual Studio\Installer\vs_installer.exe`），无 winget、无 cmake。
- Node v24.15.0、pnpm 11.3.0 已有；Git Bash 已有；Inno Setup 未装但 `make-installer.ps1` 会自动下载便携版 6.7.4（`inno-compiler.ps1`）。gh CLI 未装（`fetch-engine.ps1` 用 gh，可绕过：直接用本机安装目录当 engine 源）。
- 最短可验证路径：`cargo build --locked --profile ci-package -p ardia-app-host --target x86_64-pc-windows-msvc`（或 release）→ 解压/复制引擎 → `scripts/windows/assemble-gpui.ps1 -Engine <engine目录> -AppDll target\...\ardia_app_host.dll -Out build\Ardia -Build 1 -Version 0.2.53-nightly.8` → `scripts/windows/smoke-gpui.ps1 -App build\Ardia -Out smoke -NoFeatures`（自建 scratch-data，不碰真实 profile；靠命名管道驱动 hello/status/new_tab/list_tabs/quit）。
- 测试：`cargo test`；`cargo test -p gpui_platform --test attached_windows`；`scripts/gpui-checks.sh`。扩展弹窗相关测试：`crates/ardia-app/src/extension_window_requests_tests.rs`、`tests/integration/extension_tab_activation.rs`、`pages_and_prompts.rs`；窗口按钮相关测试 `crates/ardia-ui/src/tests/window_buttons.rs`、`window_frame_drag.rs`。
- 风险：装 VS Build Tools + Rust 工具链需要较大下载与时间；cargo 首次全量编译耗时未知（Rust 大工程）。这是 DS 执行会话要做的第一批环境工作。

## 3. 窗口按钮右置（取证）
- 样式：Windows 固定 `(WindowButtons::Native, None)`（`crates/ardia-ui/src/window/caption_buttons.rs:220-226`），按钮顺序 [Min,Max,Close]（`caption_buttons.rs:160-182`）；全屏清空（`:227-229`）。
- 位置根因：Windows 非 bare 情况 `placement` 一律 `spot=[Menu,Min,Max,Close]`（`caption_buttons.rs:301-320`）；`layout.rs:499-511,529-544,569` 的 `controls=on_screen_spot` 把 spot 放在停靠侧栏左缘（`ardia-theme/src/layout.rs:430-436`）；`caption_fit::window_controls_beside_card`（`window/caption_fit.rs:65-91`、`window/layout/docked_sidebar.rs:44,88-98`）→ `browser_window.rs:6257-6307,6545,6555` 渲染进侧栏头部左上。所以 UIA 看到左上角。
- 右上角链路已存在但 Windows 不用：`caption_corner = [card.right(), card.y + row.center]`（`layout.rs:313-315`），但 `wants_corner` 在 Windows 仅 `spot.bare()` 为真（`caption_buttons.rs:433-439`、`layout.rs:570-580`）。`corner_captions` 已含圆角底板/拖拽底板/从右往左排布（`caption_buttons.rs:1107-1178,828-841,1072-1085`，`CORNER_INSET/GAP` 824-826）。
- 样式数值：按钮 16px、间距 18px、圆角 8、字形 10（`:21-29,457-464`）；`inked_caption_button`（`:516-522,724-783`）；关闭 hover `WINDOWS_CLOSE_HOVER/PRESSED`。Windows 命中靠 `WindowControlArea::Min/Max/Close`（`:44-53,552-569`）。
- 同步避让：`corner_room`（`sidebar/header.rs:128,930`、`sidebar/header_room.rs:42-54`）、`toolbar_corner_room`（`caption_buttons.rs:843-877`）被 omnibox/tab_strip/downloads/developer_bar/incognito/pane 工具栏消费（`omnibox/view.rs:153,253`、`sidebar/tab_strip.rs:4322`、`popovers/downloads.rs:591`、`content/developer_bar.rs:371`、`content/toolbar/incognito.rs:91`、`content/toolbar/pane.rs:131`）。
- 最小改动建议（分析）：① `caption_buttons.rs:305-320` Windows 分支改 `spot:[Menu]`、`corner:shown`（bare 不变）；② `wants_corner`（`:433-439`）让 Windows 非全屏且 `controls.is_some()` 也真；③ `controls_on_screen`（`:918-957`）检查右侧 corner 是否在窗内防窄窗裁切；④ 保留 `strip_peek_controls`（`:1356-1379`）。受影响测试：`crates/ardia-ui/src/tests/window_buttons.rs:1966-1978,1203-1213,1670,2398-2531`，`caption_buttons.rs:1942-2000` 内联测试，`tests/window_frame_drag.rs`，`little_ardia/mod.rs:1300,1555`。

## 4. 精简功能候选（取证；当前用户实际设置：cliControl=false、profiles 仅 1 个 default、newTabLinksOpenIn=peek、littleArdiaShortcutFromAnyApp=false、memorySaver=true）
| 候选 | 体量/位置 | 说明/风险 |
|---|---|---|
| Automations（Air traffic/Live folders/Calendar） | `crates/ardia-ui/src/settings/automations/` 4671 行；`settings/rows.rs:19,41-43,78,1081`；state 113 行 | 与浏览无关；Pane 枚举耦合，风险中 |
| CLI/控制套接字 | `crates/ardia-app/src/cli/`、`coordinator/control_socket.rs`；`cliControl` 默认 true、`showCliPill` 默认 true（`settings.rs:470,473`） | 用户已关 cliControl；删可减攻击面并去悬浮药丸；风险低-中 |
| Sync/账号同步 | `ardia-sync` ~49.8k 行、`ardia-sync-merge` 7.7k、`ardia-mobile-sync` 9k、`settings/sync_sheets.rs` 2640、`control_ops/sync.rs` 700 | 体量最大；先删入口不改核心，风险中 |
| Little Ardia | `ardia-ui/src/little_ardia/` 3466 行；`layout.rs:590`；`settings.rs:512-517`（openLinksInLittleArdia 默认 true） | 删前把外链打开改回主窗；风险中 |
| Peek | `content/peek_*.rs` ~3895 行 | 默认交互（newTabLinksOpenIn=Peek、peekModifier=Shift），先改默认 |
| Plugins v3 | `ardia-app/src/plugins/v3/` 4064 + `ardia-ui/src/plugins/` 2950 | 风险中 |
| 遥测 | `ardia-telemetry` ~14.5k 行 | 无浏览影响，留空桩即可；风险低 |
| Memory Saver 界面/策略 | `ardia-engine/src/services.rs:652`、`ardia-state/src/auto_clean_up` 636 行 | 保留内核休眠能力，只删开关；风险低 |
| Reader | `ardia-ui/src/pages/reader.rs` 112 行 | 成本极低 |
| Containers UI | `settings/containers.rs` 612 行 | 只删 UI；风险低-中 |
- 注：Workspaces 无独立模块；翻译几乎已无（site 级 neverTranslateSites）；Profiles 是核心不可删。
- 用户机器上 `popupsOpenAsTabs=false` 等设置与这些候选无直接冲突，但删除任何默认开启的入口都要保留等价行为或改默认（参照 repo 的 owner golden rules：不丢功能、不改键位、不藏主按钮）。

## 5. 极速浏览器（jisu-browser，C++20/Win32/WebView2，非 Chromium 自编译）可借鉴点（取证）
- 调试提示条：极速浏览器**没有**隐藏 infobar 的开关/补丁；它根本不触发——原生桥实现 `chrome.debugger` 协议（`src/agent_bridge.h:1-10,58`、`src/agent_bridge.cpp:563-565,737-775,812-834`），不开 remote-debugging 端口、不装调试扩展；CDP 走 WebView2 `CallDevToolsProtocolMethodForSession` + `Target.attachToTarget`；agent 标签在屏幕外宿主（`WS_EX_TOOLWINDOW|WS_EX_NOACTIVATE`，`browser_window.cpp:2098-2105,2344-2349,1762`），不进入标签条，默认 CDP 无窗口无提示（`README.md:165-173`、`tests/agent-handoff-test.ps1:233-253`）。全仓唯一 `--silent-debugger-extension-api` 只在 benchmark 给 Thorium 对照用（`measure/agent-bench.mjs:120-137`）。
- 启动/性能：启动先画外壳首帧（默认软件 D2D，首帧实测 ~64ms vs 硬件 ~150ms）再并行预热内核（`src/options.h:27-36`、`src/main.cpp:101-127`）；书签/设置后台加载、恢复标签 lazy（`browser_window.cpp:310-318`、`browser_tabs.cpp:399,417`）；首屏后建隐藏 spare 新标签控件（`browser_window.cpp:1396-1399,1714-1720,2147-2149`）；`--preheat` 只预热内核（`options.h:38`、`browser_window.cpp:381-383,3876-3878`）；目标 G1≤70ms / G2≤500ms（预热≤300ms）（`measure/summarize-g1g2.ps1:89-91`）。
- 内存/调度：隐藏标签 `COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW`（`browser_tabs.cpp:585-592`）；隐藏满 `freezeMs` 调 `TrySuspend` + CDP `Page.setWebLifecycleState frozen`（`browser_window.cpp:1984-2013`、`agent_bridge.cpp:954-968`）；默认 `renderOnDemand=true`、`pageFreezeMs=1000`、`rasterScale=1.0`、`blockAutoplay=true`、`poolSuspendMs=15000`（`agent_bridge.h:37-58`）；52 步对照整棵树 CPU 降 59.8%（`README.md:224-235`）。
- 渲染：网页盖住时只重绘顶部 chrome（`graphics.cpp:382-388`、`browser_window.cpp:4455-4461`）；扩展首屏后或 2s 才装（`browser_window.cpp:881-884,3900-3901,4652-4657`、`browser_profile.cpp:48,154-176`）；AutoCloseOldTabs LRU 默认 10（`browser_window.h:148`）；书签 400ms/会话 1500ms 合并写盘、图标后台解码池 512（`browser_window.cpp:3138,4627-4634`、`favicons.cpp:16,40-42`）。
- UI/隐私：窗口按钮位于 `width-138/-92/-46..width`（`browser_window.cpp:4247-4249`、`graphics.cpp:411-424`），保留 `HTMAXBUTTON`（`browser_window.cpp:3536,3553-3558`）；标签压缩避让（`tab_strip.h:22-32`、`browser_window.cpp:4536-4539,4477-4479`）；主菜单只 5 项（`browser_window.cpp:3072-3079`、`README.md:119`）；无自建遥测上报（`options.h:15,36,39-40`、`metrics.cpp:101-120`、`README.md:50,120`）；`--single-argument` 防参数注入（`options.cpp:98-108`）；Cookie 守卫（`README.md:151-161`）。

## 6. Thorium 可借鉴（多数需重编引擎，本地不可行）
- 引擎级：ThinLTO/PGO/ISA 优化、并行下载默认开、静默调试器 API（`--silent-debugger-extension-api`，见上）、禁遥测/字段试验/AI 入口等（`thorium README` features 段）。Ardia 引擎 prebuilt 不能本地重编（需 Blacksmith Engine CI）；可做的是**启动参数/feature flags/设置默认值**层（如并行下载开关、字段试验、预加载默认值等）。
- 可复核 Ardia 是否已有等价项：`crates/ardia-engine/src/launch.rs:17-22`（DISABLED/ENABLED_FEATURES：LazyKeyedServiceInstantiation、DeferSpellcheckInitialization、OptimizationGuide、Segmentation 等）。

## 7. 性能/架构/GUI 现成证据（Ardia 自带 benchmark 文档；实测数字全部来自 macOS，Windows/GPUI 无官方数字）
- ratchet：`scripts/benchmarks/perf-ratchet.json:3-10` 六项上限 0（speedometer31、coldLaunchMs、tabSwitchMs、browserRssMb、idleWakeupsPerSec、frameDrop120HzPct）；`perf-ratchet.mjs:37-46,88-95` 配对 bootstrap 95%。`desktop/frames-ratchet.json` 是 RN 时代产物。
- 最近 GPUI（macOS M4，`0.2.51-to-0.2.52.md:3,11-19`）：启动到窗 613→384ms、新标签首绘 65→48ms、20 标签空闲唤醒 16.4→4.8/s、内存 754→381MB；首开页 719→917ms 退化。
- 官方未做/待决：`ideas.md`（预连接/预渲染默认关、隐私决策）、`launch-critical-path.md:145-161`（裁 locale/SwiftShader 首启 −0.4~0.6s；官方引擎 PGO −20~40ms 热启、−0.3~0.8s 冷启；裁 Chromium 启动服务 −20~50ms）、`render-census.md:485-501`（隐藏 pane 停订阅、后台进度写合并）、`speedometer.md:77,112,254,306-310`（0.2.53 实时 profile 47.4 vs Helium 60.8；20% 目标 98.12）。
- vs 浏览器（Mac，`vs-browsers.md:14-29,83-91`）：切标签 40 vs Chrome 8ms（修后 10–16ms）、20 标签内存 +29%/空闲 CPU 2.3×；每页独立合成器、display link 停摆（`vs-browsers.md` 分析）。
- GPUI Windows 渲染（`third_party/gpui/gpui_windows/src/fast/`）：`fast/partial.rs:1-45,104-115` 局部重绘仅**软件适配器**默认开（`GPUI_PARTIAL_REDRAW=1/0` 可强制；WARP 1440x900 滚动帧 ~100→19ms）；`fast/occlusion.rs:1-30,62-75` 过绘剔除同样仅软件适配器（`GPUI_OVERDRAW_CULLING`）；`fast/frame.rs` 跨帧保留绑定；`fast/frame_schedule.rs:43,52,83` 需求驱动帧/IDLE_GAP 16.667ms；`fast/composition.rs:1-20` DComp 树承载 native views；`native_views.rs:26-44` 每个 native view 一个子 HWND 容器；`atlas_pool.rs:30-38` 纹理池 32MB/staging 20MB/5s；`layers/tile_cache.rs:35-60`。测试 `fast/native_tests.rs:294-306,420`、`partial.rs:1285` 等。
- 启动路径：`crates/ardia-app/src/boot.rs:44-50,143-160,468-499`；`coordinator/launch.rs:121-164`（prewarm_automation_rules、recover_download_moves_at_launch、reclaim_dropped_crx_at_launch、load_app_icon、InstallMenu、start_live、start_tab_lifecycle、onboarding、schedule_release_notes_after_update、finish_profile_deletions）；延后机制 `coordinator/pump.rs:291-305`（after_first_windows/once_a_window_is_visible）。
- 遥测：`ardia-telemetry/src/client.rs:34-36` 批 100/30s、紧急 3s；`local.rs:27` 本地 10s；`ardia-profile/src/lib.rs:68` perf_gpui 每小时；`report.rs:477-481`；掉帧门限 `.agents/guides/gpui.md:103`（4 次漏刷/33ms 工作，`ardia-profile/src/record/cadence/limits.rs:3-7`）。本机 2026-12-23 本地遥测文件 2313 行，大量 `app_fps_drop`/`app_slow_frame`（观测：GPUI 壳在这台 Win10 机器上掉帧/慢帧频发，值得作为首要性能抓手；是否为背景/隐藏窗口产生需进一步核实）。
- 现有 5 个最值得做的性能候选（分析）：① 真 GPU 上启用/测量 partial redraw 与 overdraw culling；② 启动串行链移到首窗后 + 分段计时；③ 遥测/紧急上报降频；④ 命令栏预连接/预渲染（需默认决策）；⑤ 引擎体积裁剪/PGO（需引擎 CI）。
- 注意：`0.2.53-nightly.x` GPUI 壳在 Windows 上属新事物（本机 12-22 从旧壳迁移），仓库 benchmark 数据几乎全是 macOS；Windows 侧必须自建基线（启动耗时、帧、内存、弹窗/横幅回归）。

## 8. 身份验证器扩展弹窗不显示（现象与已证事实）
- 现象（0.2.53-nightly.5 与更新后的 .8 均复现）：点工具栏“身份验证器”（扩展 `phkihfiohlbpbcbnkllnclinmopnmcak` v8.0.2，popup 页 `view/popup.html`，320x480 CSS px）→ 弹窗位置/尺寸正确，但整块弹窗是均匀深色 `#241E1F`（暗色主题 page 背景色），无任何扩展 UI 像素；用户截图 2559x1380 中该区域 71400 采样点全部 `#241E1F`。扩展 CSS 自己的暗色背景是 `#242424`，不是 `#241E1F` → 屏幕上显示的是 GPUI 的卡片/背景色，不是扩展页面。
- 同期 UIA（AccessKit）树里有完整弹窗 DOM：`Document '身份验证器' rect=2057,77,480,720`、`Text '身份验证器'`、`Text '没有可显示的账户。现在添加您的第一个账户。'`、`Hyperlink '了解更多'` → WebContents 已渲染并布局在弹窗位置。
- 窗口层级（GetWindowRect 逻辑坐标，×1.5=物理）：GPUI 主窗 `GpuiFast::Window` 子窗 `Zed::NativeViewHost`(319x479) → `Chrome_WidgetWin_1`(319x479, 扩展视图 widget HWND) → `Chrome_RenderWidgetHostHWND`(320x480)，全部 vis=True 且定位在弹窗位置。`PopupWindow` 的 `#13299` 地址复用修复已生效（不再是 nightly.5 的 attach 到旧视图）。
- `PrintWindow(PW_RENDERFULLCONTENT)` 抓取该子窗区域仍是纯色 `#241E1F`（只有圆角抗锯齿边缘）。
- 对照：普通标签页在 Windows 上不是 GPUI NativeView 子窗，而是引擎自持顶层窗口（`coordinator.rs:365` `engine_serves_page_views()` 只对 Mac|Linux 为真 → `page_views_never_attach`；枚举可见 `Chrome_WidgetWin_1 '标题 - Ardia'` 顶层窗口），显示正常。
- 结论性推断（未逐行证实到渲染器）：扩展弹窗走了 GPUI Windows NativeViews（子 HWND 重挂到 `Zed::NativeViewHost`）路径；GPUI 复合/局部/整帧渲染的“洞 erase + backdrop”链与 Chromium 子窗呈现之间有一环没通：可见像素只有 GPUI 自己的 page 底色 `#241E1F`（`popup_body` 传入 `look.page_background()` 并 `view.set_background(background)`，`browser_window.rs:5660-5666`；`popovers/extensions.rs` popup_body 363-370 行附近），说明要么 GPUI 没擦出透明洞，要么 Chromium 扩展视图子窗没把帧呈现出来（GPUI 窗口无重定向位图，文档见 commit #5562 注记）。
- 完整链路（已取证到行）：
  - UI：`crates/ardia-ui/src/popovers/extensions.rs:164-181` popup_body 调 `natives.attach(&slot,false,handle,background)` + `set_round_visible_clip(true)`；`:217-231` 卡片 `card_surface(CardTone::Page)`（`p.card`=content_fill 半透明 `18,18,18@.5`，`tokens.rs:150`、`look.rs:273`）；调用点 `browser_window.rs:5647-5655`、`little_ardia/mod.rs:1504-1514`，background=`look.page_background()`；`window/native_views.rs:246-263` `NativeView::new`+`set_background`。
  - 引擎：`scripts/windows/engine/src/ardia/win/host.cc:1351-1439` openExtensionView/FinishOpenExtensionView → `engine/ardiacore-desktop/src/ardia/desktop/ac_desktop_extension_view.cc:150-188`（views::Widget TYPE_WINDOW、kOpaque）→ `host.cc:157-190` MakeBareExtensionView（WS_POPUP|WS_CLIPCHILDREN|WS_CLIPSIBLINGS、WS_EX_TOOLWINDOW，park −32000）→ `:1421-1427` ShowInactive；nativeView op `:1224-1230` 返回该 HWND。普通页不走这条：`host.cc:1858-1875` Host::Place 用 ClientToScreen+SetWindowPos 把引擎顶层页窗盖在 GPUI 窗上；`crates/ardia-app/src/coordinator/ui_host.rs:249-251` page_views_never_attach。
  - GPUI：`gpui_windows/src/native_views.rs:88-190` attach 建 `Zed::NativeViewHost` 子窗、ShowWindow(SW_HIDE)、去 WS_POPUP 加 WS_CHILD、SetParent、SWP_SHOWWINDOW；`window.rs:1193-1207` draw→render_frame；`directx_renderer.rs:480-502`→`upload_native_view_erases :915-948`：`native_view_erases :1634-1654`、`backdrop_regions :1656-1691`（按 native_view.background 强制 alpha=1）、`present_frame :526-558` settle_backdrop；backdrop tile 走另一 DComp target（`grow_backdrop :1403-1473`、`CreateTargetForHwnd(hwnd,false) :1409`、`fill_swap_chain :1569-1590` 纯色清屏）；erase shader `shaders.hlsl:1390-1419` 输出 (0,0,0,opacity)，混合 SRC=ZERO/DEST=INV_SRC_ALPHA（`directx_renderer.rs:2167-2182`）→ 挖 alpha=0 洞。
- 推理核对：#241E1F 恰是 `look.page_background()`（`crates/ardia-ui/src/tests/extension_corners.rs:596-615` 断言 native_view.background==page_background）；erase 输出黑+alpha，`p.card` 半透明，GPUI 不把 page_background 画成 quad，故该像素只能来自 **backdrop tile** → 洞/erase/backdrop 已生效且定位正确（与 UIA 一致）。缺的是引擎子窗像素没叠上来。最可能原因：把已在引擎侧按顶层窗口显示的 Chromium Views/DWM-DComp 窗外部 SetParent 成 GPUI 顶层 DComp 窗的 WS_CHILD，打断 Chromium 合成/呈现；GPUI 只用普通 GDI/DComp HWND 验证过子窗（`gpui_platform/tests/attached_windows.rs:1630-1880`）。
- 已排除的疑点：partial redraw 遇 native view 会直接放弃局部重绘（`fast/partial.rs:439-450` `signatures` 在 `!scene.native_views.is_empty()` 时返回 `None`；`directx_renderer.rs:504-513` 走整帧），不是本次根因。composed 路径漏 erase（`fast/composition.rs:250-293`）仍成立但全仓无 `enable_window_composition` 调用，暂不生效。
- 修复候选方向：
  - A（推荐）Windows 弹窗走页面同款引擎自持顶层窗：删 MakeBare 的 child 化，`host.cc` DispatchExtensionViewOp 加 "place"（仿 Host::Place `:1858-1875` + `RoundedRegion :410` SetWindowRgn）；UI 侧 `extensions.rs`/`browser_window.rs:5647-5655`/`little_ardia/mod.rs:1504-1514` Windows 不再 NativeView（只留阴影壳并同步位置）；`desktop_ops.rs`/`desktop.rs`/`host.rs` 加 op。风险：层级/裁切/圆角/逐帧跟随/失焦关闭。
  - B 修 GPUI 宿主或 backdrop：`gpui_windows/native_views.rs` attach 保持 WS_POPUP 为 owned 顶层窗（屏幕坐标定位+代理输入）；或 `directx_renderer.rs`/`settle_backdrop` 在 native view 可见时隐藏 backdrop（占位色失效、闪现风险）。改动在 gpui_windows，回归 `attached_windows.rs`、`fast/native_tests.rs:293`、`fast/popup_host/*`。
  - C 引擎侧改成 child 创建扩展视图（`ac_desktop_extension_view.cc` BuildWidget 支持 parent，或 SetParent 后重建窗口宿主再 Show）。风险最大，不建议先做。
- 回归测试：`tests/attached_windows.rs`、`crates/ardia-ui/src/tests/extension_corners.rs`（assert_page_background:596 及 popup/side panel 用例）、`crates/ardia-engine/src/desktop_ops.rs:1990-2110`、`scripts/windows/engine/tests/extension_view_policy_test.cc`。
- 验证：需真机视觉（截图取色）确认弹窗内出现扩展 UI 且非 `#241E1F` 纯色；同步 UIA Document 文本 + 子窗枚举 + smoke 测试。

## 9. CDP 调试提示（“已开始调试此浏览器”信息栏）

> 阅读说明：以下把已实测事实、上游源码行为与候选假设分开标注；候选假设均未当作已验收结论。
- 现象：Ardia 主窗 UIA 树出现 `[Group] '信息栏容器'` / `[Window] '信息栏'` / `[Text] '“Playwright Extension — Pi Background”已开始调试此浏览器'`（Chromium 扩展 debugger infobar）。
- 触发源：不是 Ardia 自带功能，而是本机安装的 unpacked 扩展 `%LOCALAPPDATA%\Ardia\Extensions\playwright-background`（profile `Secure Preferences` 中 location=4；由 `<pi-portable>\tools\install-background-browser.mjs:19-44` 部署、用户在 Ardia 扩展页开启开发者模式后 Load unpacked）。它调 `chrome.debugger` 时，上游 Chromium `chrome/browser/extensions/api/debugger/debugger_api.cc` 创建 `ExtensionDevToolsInfoBarDelegate`；唯一官方抑制手段是 `--silent-debugger-extension-api`（Chromium `chrome_switches`；网络核实无替代 pref/策略）。
- Windows 启动链修正：Windows 不是 GPUI 起引擎，而是 `Ardia.exe` 先起 Chromium、GPUI 作为库在其进程内运行；命令行由 `scripts/windows/engine/src/ardia/win/main.cc` 决定：`BeforeChromeMain :974` DecideTestGate → `:991` AddLaunchSwitches（`:335-374`，feature 合并见 `launch_features.h`；`:341-345` 禁用 CalculateNativeWinOcclusion 等）。非 Windows 才由 `crates/ardia-engine/src/launch.rs:17-23,111-186` to_args 组装（`launch/windows.rs:1-3` 只加 Canvas2dDeferredFlush）。
- 仓库现状（关键障碍）：该开关只出现在“会打开真实 profile”的剥离清单 `main.cc:241` 与 `engine/ardiacore/src/ardia/core/ac_main_delegate.cc:108`。`main.cc:277-293` KeepRealProfileClosed 在非测试实例（`TestGateRefusal` 非空：真实 profile 启动都算）会 `RemoveSwitch`，且 `:654-656`、`:719-721` PreEarlyInitialization 还会再剥一次；`engine/patches`、`scripts/windows/engine/patches` 无 debugger/infobar 补丁。全仓无任何添加该开关的代码 → 用户手传/GPUI 传都会被引擎剥掉。
- 引擎重编可行性：`scripts/windows/engine/prebuilt.json` 锁定 release `windows-engine-efc888281c52`（draft，外部拿不到资产）；`.github/workflows/engine-ci.yml`、`windows-engine-inputs.yml`、`engine-*.yml` 是重型 Chromium 构建（helium 补丁/seed 缓存/vouch 审核），本地 DS 不可行。
- 可行方案候选：
  1. 引擎源码补丁（提交到 fork，需上游/有权限方重编引擎后生效）：`main.cc:335` AddLaunchSwitches 后加 `AppendSwitch("silent-debugger-extension-api")`，并在 `:655`（及 `:720`）KeepRealProfileClosed 之后按需补回，或把 `:241` 从剥离表移除；非 Windows 在 `launch.rs` 加该参数并在 `ac_main_delegate.cc` 豁免；测试加 `scripts/windows/engine/tests/launch_features_test.cc`、`test_launch_switches.py` 参数断言。注意这是安全取舍（扩展可静默调试真实 profile），须写清。
  2. 引擎补丁层：新增补丁改 `debugger_api.cc` 跳过 InfoBarDelegate::Create，登记 `engine/patches` series 与 `scripts/windows/engine/accepted-patches.txt`（`check_inputs.py:6,49` 校验）；升级 CHROMIUM_VERSION 需重卷。
  3. 不触发路线（学极速浏览器）：极速无此横幅是因为它原生桥自己实现 CDP（WebView2），不装调试扩展；而 Ardia 的 Playwright 扩展是外部 Pi 工具安装的，属 Ardia 之外。若要彻底不触发，需改自动化通道（如 Pi 扩展改用 Ardia 自有 CDP/控制套接字，或启用 test-instance 通道），但会影响现有 Pi 自动化，需评估。
  4. 本地临时（不作为交付）：停用 playwright-background 扩展则横幅消失，但 Pi 浏览器自动化不能用。
- 新证据（2026-12-23，上游 Chromium 源码 `chrome/browser/extensions/api/debugger/debugger_api.cc` 与 `extensions/common/manifest.h`）：`ExtensionDevToolsClientHost::Attach()` 的 `suppress_warning = HasSwitch(kSilentDebuggerExtensionAPI) || Manifest::IsPolicyLocation(extension_->location())`，注释：policy-installed extensions circumvent the infobar（crbug.com/41302695）；`IsPolicyLocation = kExternalPolicy | kExternalPolicyDownload`。即**经企业策略强制安装的扩展不显示调试横幅**，无需开关、无需重编引擎。
- Ardia 策略根：已装 `Ardia.exe` 与 `chrome.dll` 内均含宽字符串 `SOFTWARE\Policies\Helium`（Helium 基底；公司段为空）。Playwright 扩展仅 667KB（`%LOCALAPPDATA%\Ardia\Extensions\playwright-background`，manifest version 0.4.0.8，带 key；`lib/background.mjs` 未见 `runtime.id` 依赖）。
- 因此候选新增（优先于重编引擎）：fork 自打 CRX（剥离 manifest key、用 fork 生成的 pem → 新扩展 ID）+ HTTPS 托管 `update.xml`，用 `ExtensionInstallForcelist` 或 `ExtensionSettings(force_installed+update_url)` 写 HKCU/HKLM `SOFTWARE\Policies\Helium`，使扩展以策略位安装（同 profile 已登录页可用，无需改 Pi 路由）。需实测：Ardia 是否读取 HKCU 策略、策略组件是否未被裁、update_url 校验、扩展不可被用户禁用、扩展 ID 变更对 pi-portable 配对影响、撤销脚本。
- 结论：本地不可重编引擎 → 首选策略安装路线（app/系统层可测）；失败则退隔离实例/控制管道；引擎源码补丁仅作上游化保底，不作为本地验收前提。

## 10. 待共识的问题（给 GPT-6.3）
1. 范围裁剪：哪些做（app 层 Rust 可本地构建）哪些不做/后置（引擎重编、仅 patch 提交）？
2. 精简功能：按用户“删除不常用功能”的授权，删哪些、保留哪些、如何不破坏默认键位/主按钮（repo 规则）？CLI/遥测/Automations/Sync/LittleArdia/Peek/Plugins 取舍。
3. “1000 倍”如何落地为可测指标与验收门槛（比如启动/切标签/新标签/内存/空闲 CPU/掉帧率/源码体积/测试通过率），避免空话。
4. 身份验证器弹窗修复选 A/B/C 哪条，验证方案与回归测试。
5. CDP 横幅：引擎重编本地不可行的情况下，交付引擎补丁+测试+文档是否算达标？是否要同时做“不触发”路线（替换自动化通道）？
6. 窗口按钮右置的精确布局与交互细节（避让/最大化/全屏/窄窗/拖拽/RTL）。
7. 构建环境安装（VS Build Tools、Rust 1.100.0、CMake、可选 Inno）与本地验证计划、时间/风险预算；fork 的分支策略与推送方式（推到 lop-spec/ardia 的 fork 分支还是 main）。
8. 流程：DS 执行会话的目标（Goal）拆解、里程碑、验收物（提交/构建/截图/测试日志）。
