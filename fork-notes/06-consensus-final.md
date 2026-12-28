# Ardia Windows 自用版｜最终架构与独立验收方案

**已达成共识：长期稳定优先，先逐件验收三项可见修复，保留现用交互，再精简、优化和快进交付。** 本文合并第三轮方案和 X 评审，作为 DS 执行和 X 复验的单一依据。取证、草稿及评审中的候选办法不是附加执行指令。M4 的目标和安全底线一致；对 X 的策略消警建议保留意见，执行边界以第 6 节为准，不把该建议记为获批或已实测。

基线 `9a5a272`，Windows 10 22H2 x64，主验 2560×1440、150%、暗色。**未验证不宣称，未复现不签修复，未编出的补丁不签功能。** 这是设计和验收标准，不是交付回执。文中的命令由后续执行会话在授权范围内使用。

## 1. 架构决策与交付范围

| 项目 | 决策 | 交付边界 |
|---|---|---|
| 窗口 | 三键以客户区物理右界定位，菜单留在原入口 | 主窗、设置和小窗都右置；右侧栏停靠、改变宽度、收放均不把三键挤走。 |
| 弹窗 | 三组对照，优先修最小原因；需要换托管方式时选 B | GPUI 协调原有顶层窗。B 失败再评估需匹配引擎的 A；不做 C。真实扩展像素和交互双验收。 |
| 自动化 | 正常完成后台任务，日常前台横幅、抢焦点、自动切标签均为 0，用户可查看并在 1 秒内停止新动作 | A 只读评估，不能在不取消原生告知的前提下采用就立即转 D 双窗测试；C 原生桥后置。引擎消警补丁不交付。 |
| 精简 | R0 建边界；第一批 R1、R2、R3、R6、R7、R8、R9、R10、R11、R12。R4 小窗、R5 Peek 保留。第二批仅 1–3 级 | 不销毁用户数据。原资料格式、Chromium 扩展、权限、核心休眠、调试告知、外链交接和本地诊断保留。 |
| 性能 | 能力相同才比较倍数；可消除的工作报 N→0；整机无退化是硬门槛 | 预先登记指标，区分改善目标和不可退让条件。单项过千倍不等于浏览器快千倍。 |
| 推送 | X 对最终候选提交验收后，仅快进到 `lop-spec/ardia` 的 `main` | 不强推、不开 PR、不推上游、不部署、不发布安装器，不覆盖日用安装。本机保留独立验证目录与启动脚本。 |

按本轮确认执行 **fork 自用版** 的右置和删减差异，记录在 fork README；不修改上游规则，不把 fork 授权当作上游授权。保留未点名的主控件、侧栏布局及快捷键；撤下的专属命令不把快捷键另分配给其他浏览器命令。独立实例、策略变更和对外发布不是管理员身份自动授予的权限。

### 路径和顺序

文中行号按本次工作树。`U` = `crates/ardia-ui/src`，`A` = `crates/ardia-app/src`，`S` = `crates/ardia-state/src`，`E` = `crates/ardia-engine/src`，`T` = `crates/ardia-telemetry/src`，`G` = `third_party/gpui/gpui/src`，`GW` = `third_party/gpui/gpui_windows/src`，`W` = `scripts/windows`，`WIN` = `scripts/windows/engine/src/ardia/win`。

M0 固定对照 → M1 建验证工具 → **M2 按钮右置 → X 验收 → M3 弹窗 → X 验收 → M4 前台零干扰 → X 验收** → M5 第一批 → 2 小时短稳 → 第二批 1–3 级 → M6 先查掉帧再做其他单变量实验 → M7 最终构建、8 小时长稳、X 复核、快进和读回。M1 仅预备 M4 测量环境。每次交 X 的是独立提交、基线失败与候选成功记录、真实回放、复跑和反向验证方法，不是提前推送。被退回先修当前项；真正阻塞则保留原行为，交 X 记录后继续独立项，不能跳过最终验收。

**A0** 是原提交，**A1** 是仅加相同测量工具的原版，**B** 是功能完成版，**C** 是逐项性能候选；最后用无探针优化档复验。功能回归对 A0，性能因果看 B→C，最终用户差异看 A0→最终版。M3/M4 的字母是各自的方案名，不是性能版本。

## 2. M0｜静默环境、裸引擎、可回退构建

1. 编排者在环境取证时已测 shell `IsInRole Administrator=True`，当时确认 VS Build Tools 与 Rust 可静默安装、无需弹出 UAC。执行环境可能换进程，开始时复核权限和已装组件。管理员仅用于已授权的工具安装；不要在高权限会话中运行日常浏览器、扩展或第三方构建脚本。装 VS 2022 Build Tools 的 C++ x64/x86、v143、Windows SDK（含 rc/fxc）、CMake，官方安装器采用静默、等待、不重启模式。检查退出码、安装日志和组件实物；要求重启则停该步，不自行重启。`where.exe cl link rc fxc`、`cmake --version`、`rustup toolchain list`、`node -v`、`pnpm -v`。无须 Inno、gh 或本地 Chromium 源码树。
2. 安装、构建、天生会开窗的 Rust 测试、smoke、录像及所有子进程都必须静默。按本机规则复用已验证的隐藏入口和 Anode 独立子会话，先查状态、会话及能力；所有可见交互、自动输入和应用启动均限隔离桌面。出现弹窗、闪窗、焦点风险，或不能证明隔离时，停该步报告，不自动退回本人桌面。`ARDIA_BACKGROUND=1` 不能单独担保静默：`U/window/mod.rs:278–279` 仍 `show: true`。不重置显卡，不改本人剪贴板及浏览器配置。安装/下载先留 2 小时，首轮构建先留半天，按实际日志调整，剩余空间低于 40 GB 暂停新增重构建。
3. `git status --short --branch`、`git rev-parse HEAD`、`git remote get-url --push origin`、`git ls-remote origin refs/heads/main`。记录完整基线 SHA，确认远端确为指定 fork。主目录已有取证草稿，禁止切掉、暂存或清理它们。用两个新路径：`git worktree add --detach <A目录> 9a5a272` 和 `git worktree add -b fork/windows-stability <B目录> 9a5a272`。已有分支/目录先核对，不覆盖。按 `.agents/guides/git-and-prs.md:17–23` 准备各自依赖和独立 `target`。
4. 优先用 `W/engine/prebuilt.json:2–7` 对应的可验证归档。拿不到时，仅从已安装的**程序文件**提取临时裸引擎：副本内把启动器复制为 `chrome.exe`，保留 `chrome.dll`、运行库、语言、SwiftShader、引擎资源；应用配套的 uBlock 及设置资源另核清单，A/B 完全一致。排除旧 `ArdiaApp.dll`、旧壳、更新/卸载器、旧标识、测试标记和用户资料。不得直接传安装目录。`W/assemble-gpui.ps1:82–98,114–130,154–183` 校验裸目录、输出空目录、入口和架构；`A/windows_updates.rs:100–104` 用卸载器识别已安装版本。记录来源、Chromium 版本与逐文件哈希，压缩包哈希不能拿来证明某个 DLL 相同。`E/engine_api.rs:263–274` 接口或任务不兼容则换匹配引擎，不改校验。

以下命令留给 DS 和 X 在**隔离环境**执行，每条原生命令检查 `$LASTEXITCODE`，失败即停该链。PowerShell 5.1 变量 `$run` 为每轮新建的私有绝对目录，`$engine` 为上一步裸副本，`$ubo` 为已核验的程序资源目录；使用各自工作树根目录。Rust 安装仅缺项时做。

```powershell
rustup toolchain install 1.100.0 --profile minimal --component rustfmt --component clippy --target x86_64-pc-windows-msvc
$t = 'x86_64-pc-windows-msvc'
$env:CARGO_TARGET_DIR = Join-Path $PWD 'target\fork-win'
$env:ARDIA_RELEASE_VERSION = & .\scripts\windows\project-version.ps1
cargo check --locked -p ardia-app-host --target $t
$p = 'ci-package'
cargo build --locked --profile $p -p ardia-app-host --target $t
$dll = Join-Path $env:CARGO_TARGET_DIR "$t\$p\ardia_app_host.dll"
$app = Join-Path $run 'app'
& .\scripts\windows\assemble-gpui.ps1 -Engine $engine -AppDll $dll -Out $app -LauncherName Ardia.exe -Build 1 -Version $env:ARDIA_RELEASE_VERSION -UboDir $ubo
Get-FileHash $dll,"$app\ArdiaApp.dll","$app\chrome.dll","$app\Ardia.exe" -Algorithm SHA256
. .\scripts\windows\gpui-layout.ps1
$testApp = New-GpuiTestCopy $app "$run\test-app"
& .\scripts\windows\smoke-gpui.ps1 -App $testApp -Out "$run\basic" -ExpectedVersion $env:ARDIA_RELEASE_VERSION -NoFeatures
& .\scripts\windows\smoke-gpui.ps1 -App $app -Out "$run\full" -ExpectedVersion $env:ARDIA_RELEASE_VERSION
```

`-UboDir` 可能在装配中启动内核，须隔离。`New-GpuiTestCopy` 优先硬链接（`W/gpui-layout.ps1:176–196`），绝不原位改测试副本二进制。基础 smoke 本身不会创建带测试标记的副本，完整 smoke 会另建一份（`W/smoke-gpui.ps1:19–27,63–73`）。因此第一条传 `$testApp`、第二条传 `$app`。另做**无标记普通实例负测**，不能只测放宽权限的测试版。最终对照把 `$p` 改为 `release`，用各自全新 `$run` 再构建至校验；`Cargo.toml:219–232` 两档优化不同。仅作本地目录验证，不代替云端发布件。

## 3. M1｜先交付能重跑的验证工具

以下为**待实现的命令契约**，不是声称仓库已有或已经跑通。优先复用 `W/smoke-gpui.ps1:130–146,176–237` 的本地服务、管道握手及退出。新增 `W/start-fork.ps1` 仅验证目标目录、可执行文件哈希、隔离会话与新资料根，再启动该版；禁止默认目录、单实例转发到本人、静默失败改前台、默认调试端口、启动时安装任何扩展。`W/fork-check.ps1` 管理场景和证据，`scripts/benchmarks/windows-paired.mjs` 做统计。代码用小写 ASCII 连字符命名，不写源码注释。

- `$a/$b` 是对照和候选应用目录。每次新建私有绝对 `ARDIA_DATA_DIR`，使用代码生成的合成场景，关同步，不复制现有资料、密钥或登录态。禁止把测试资料写进仓库。命令控制用测试副本；普通版交互用隔离桌面原生输入。记录实际 PID、进程树、会话、资料归属、屏幕缩放、GPU、刷新率、电源、应用及引擎哈希。测试和计时不同时录屏。
- 对照版至少复现左上角、真实扩展纯色、原自动化的提示与旧功能入口。未复现查版本、窗口模式和 GPU，不能宣布修复。给每一处修复增加确定性失败用例。在临时对照工作树省去该提交复跑，检查确实能失败，不改共享工作树。
- 每次输出 `manifest.json`、`samples.jsonl`、`verdict.json`、原始测试输出和仅合成场景的前后视频/局部截图。每项包含用例、输入、期望、实际、样本数、错误、是否跳过。缺失、超时、硬件回退、零用例、仅返回成功但没运行均不能签收。安全敏感信息在采集端排除，日志和录像只在本机。

## 4. M2｜物理右上角，菜单保持原位

- `U/window/caption_buttons.rs:220–240,301–320,433–439,918–957`：Windows 非 bare 的 `spot` 只放原菜单，bare 维持原菜单策略，`corner` 始终取当前可见三键。`wants_corner`、`controls_on_screen` 按真实分配计算，不能把原左侧四格当作右边可见的条件。左到右为最小化、最大化/还原、关闭；RTL 不镜像系统键；窗体和页面全屏都不画三键，退出恢复一次。
- `U/window/layout.rs:120–126,177–181,359–384,460–475,488–498,570–580`：Windows 锚点依据最上方可用行和客户区右界减外框安全边距，不随右侧栏、扩展面板、顶/右停靠区挪动。`corner_first/corner_room/corner_plate`（`caption_buttons.rs:828–877,1047–1070`）共用现有尺寸，18 是中心距，不写死宽度。用同一矩形完成布局、命中、拖动排除、无障碍和网页挖孔。缩放只换算一次。
- `U/sidebar/header_room.rs:43–62` 补右停靠避让；`sidebar/tab_strip.rs:4283`、`window/caption_fit.rs:65–97`、`window/browser_window.rs:6257–6307` 仅让相交的栏头、标签条或分屏工具条预留空间，不重复占位。窄窗先缩标题、地址栏弹性区，再用原溢出机制和最小窗宽。`U/settings/mod.rs:2767` 和 `little_ardia/mod.rs:1443,1656` 也按右锚点，分别保留原关闭动作。`GW/events.rs:1160–1166,1274,1324` 的原生命中不改。
- 测 100/125/150/200%、窄窗/最大化、左右侧栏、浮出和停靠、横排两模式、极简、分屏、面板、亮暗、RTL、全屏进出、设置及小窗。关闭键右缘与度量期望差 ≤1 物理像素，非全屏三键恰一组、热区可按、无重叠。同一客户区尺寸下，让右停靠栏在最小、默认、最大宽度间拖动并收放；逐帧比较三键相对右界距离，变化 ≤1 物理像素。
- 分开验收按钮和标题栏：`GW/events.rs:149,1158–1166,1270–1278,1314–1335`。可调整大小的窗口最大化键命中 `HTMAXBUTTON`，单击一次最大化、再击还原；邻近空白命中 `HTCAPTION`，双击切换最大化/还原。另测快速双击最大化键符合系统原有按放行为，不叠加标题栏双击。三键热区必须从拖拽区扣除；按下移出松开不触发、在空白拖拽能移窗、关闭确认正确。覆盖 `caption_buttons.rs:2149–2180,2547–2625` 的旧断言，新增 Windows 矩阵，不改 Mac/Linux。失败撤回 M2 独立提交。

**交 X 第一次验收**：至少独立抽测 150%、最窄窗口、右侧栏停靠调宽三种场景，核对截图、无障碍边界与实际命中。对照工作树撤掉布局提交后旧位置测试须重新失败。

## 5. M3｜真实扩展可见、可操作、能彻底关闭

**证据界限**：`A/coordinator.rs:391–400`、`A/extensions.rs:991–1067` 区分普通页与扩展句柄；`WIN/host.cc:183–191,1421–1438` 先停放顶层窗，`GW/native_views.rs:141–169` 才把窗口改为子窗。无障碍树与 `hasLiveFrame` 能证明页面存活，不等于桌面有像素。`GW/fast/partial.rs:439–450,1004–1007` 遇原生视图退出局部绘制，`GW/directx_renderer.rs:504–513` 改画整帧，不能把本例归给局部绘制。

1. 普通网页和新标签页上分别打开身份验证器 8.0.2 空账户及会变尺寸、有四色角标和输入框的自建测试扩展。记录 `sized`、缩放、层级、圆角裁剪、焦点及最终桌面像素。仅测试版依次独立改变原生底色、`GPUI_DISABLE_DIRECT_COMPOSITION=1`、顶层/子窗托管方式。若只有普通页失败先查 `U/content/web_slot.rs:630`、`A/coordinator/ui_host.rs:253–282` 和 `WIN/host.cc:495–507` 的页面孔。底色跟随仅说明来源，关闭合成同时改变挖孔，不单独证明根因。简单几何或遮挡修复能过关就不改托管。
2. **B**：只给扩展 popup 一种显式托管角色，`U/popovers/extensions.rs:164–180,216–239` → `U/window/native_views.rs:178–263` → `G/window/native_view.rs:273–290`、`G/platform.rs` → `GW/window.rs:1226`、`GW/native_views.rs:88–189`。保留引擎顶层窗，GPUI 只协调所有者、跟随、圆角、显示、释放；不改成子窗，不用全局置顶、不猜窗口类、不为某个扩展硬编码。`GW/fast/popup_host/mod.rs:4–27` 可借鉴跟随层级，不套用透明双窗输入代理。侧面板、其他原生视图不变。
3. 测量停放 → 尺寸有效后显示 → 移动/缩放或暂隐 → 释放。按窗口、视图、打开代次识别迟到事件。`GW/native_views.rs:192–299,347–362,413–522,614` 分清归属、位置、输入和销毁；`GW/events.rs:127–136,229,958` 驱动移动、缩放、最小化和激活，禁止每帧轮询。`U/window/browser_window/popup_focus.rs:19–69,122–159`、`A/extensions/popup_focus.rs:7–46` 保留防抢焦点逻辑，内部焦点转移不算外点。释放不销毁引擎句柄，不操作重用地址上的新窗口。
4. 若 B 出现穿透、残窗、抢焦点或纯色未解，回退 B 并记录反例。**A 仅为后手**：`WIN/host.h:111,141`、`host.cc:1220–1238,1858–1886` 由引擎负责扩展放置与生命周期；`E/desktop_ops.rs:591–629`、`desktop.rs:2518` 接入新操作。旧引擎不发送新操作，不同时保留两套定位器。需新引擎、`python scripts/windows/engine/check_inputs.py`、`python scripts/engine/series-zero-fuzz.py --platform all`、`W/engine/tests/extension_view_policy_test.cc`、获准的 Engine CI 和真实二进制重测。无重编条件则 M3 阻塞，不交付推测性补丁冒充修复。不做 C。

**像素判据**：在主验深色场景，按 UIA（Windows 无障碍树）给出的扩展文档矩形换算物理像素，裁掉圆角、阴影、边框和鼠标。用相同色彩空间的无损桌面图做直方图，记录有效像素数、主要颜色占比、标题/说明/链接三个区域的前景分布。事先锁定旧底色 `#241E1F` 邻域为 RGB 各通道相差不超过 2；该邻域占内容区一半及以上直接失败。A0 纯色样本必须被拦下。新图还须在各文字区域同时有可辨的字形和背景，测试扩展四块预期颜色位置正确、计数变化前后像素同步变化。其他主题以对应空白底色对照，不能凭色数多、换了背景色或只有边框就过关。不截真实账户或验证码。

**交 X 第二次验收**：真实硬件上标题、说明、链接可读且能点入返回；测试扩展动态计数更新、输入可用。真实身份验证器与自建扩展均验像素，各开关 100 次；切标签、切扩展、Esc、外点、菜单、移窗、跨缩放、最小化恢复、关主窗均无残窗、黑白闪帧、焦点泄漏、点击穿透。回归侧面板和 Little Ardia；每项独立修复至少抽一个对应反例，撤掉关键修复要重现纯色。无真实扩展或仅软件渲染只能给局部结论。

## 6. M4｜后台任务正常完成，日常窗口不被打扰

### 6.1 A 先做只读评估，D 同步准备，C 后置

用户要求的是“cdp 的调试提示不再显示到前台参考极速浏览器”。验收对象是日常窗口和真实任务结果，不是某种安装来源。每个任务先登记输入、结果、是否依赖原标签或特定会话、查看和停止入口。只对确实要求“在原标签继续”的任务核实页面连续性，不把换成空白页算成功。

**A 的边界**：接受 X 提出的先判定可行性、失败立即转 D。只读核对当前受管状态、原有发行身份、配对是否正常及能否自主停止，不能以二进制字符串代替生效证据。上游受管部署和当前自用安装不是同一环境；临时资料目录也不能隔离 Windows 系统策略。即便某种安装方式允许用户日后禁用扩展，也不能替代调试发生时的知情权。以免除调试警告为目的的策略安装试验不进入执行，记录为“未采用”，不写成“系统不支持”或“实测失败”；直接进入 D，不为此反复试装。

**安全底线**：无全局消警开关、无引擎消警补丁、无自动点掉/遮挡警告、无策略写入或删除。保留已批准的扩展身份、来源校验和唯一执行者，不重签或公开托管扩展，不改配对，不读取或输出令牌。任何另行批准的配对维护必须先在本机私有环境用合成资料验证备份与完整还原；备份不进仓库。没有恢复证据不得改动。用户可随时在 Pi 任务面板查看并停止任务，浏览器自身的告知和停止入口也必须正常。

### 6.2 先跑不改系统的对照，再作选择

**M4.0 对照与范围清单。** M1 时在获准的隔离桌面，用新建普通资料和本地合成登录页模拟日常窗口；不访问本人窗口、登录态、扩展存储或真实后台任务。用原工具支持的测试目标运行正常操作，若不能保证不会连到日常实例则在启动前停止。三组证据采用相同版本、窗口尺寸、抓取方式和事件时钟：

| 对照 | 操作 | 用于判定 |
|---|---|---|
| 空闲反例 | 不发任务，保持模拟日常窗口可见 | 观察器不能误报，建立焦点、活动标签、窗口几何基准。 |
| 有提示正例 | 在测试桌面明确启动一次已授权、使用原始调试告知的测试任务，再由测试者停止 | 录像和无障碍树须能检出真实提示及停止入口，停止后任务终止。看不到基准提示则检测链未校准。 |
| 实际候选 | 经获准的后台任务入口执行同样的有效工作，全程观察模拟日常窗口和执行端 | 日常窗口无新增调试提示、无焦点或标签变化；任务端结果可验证、可查看、可停止。不能通过裁剪、遮挡或关闭检测来计零。 |

**M4.1 D｜同一实例、同一测试资料的专用任务窗口。** 不预设信息栏只属于一个窗口。先做成本最低的可证伪测试，再考虑应用改动。

1. 用同一测试实例开两个正常、可查看的窗口：模拟日常窗口 W1，用户明确选择的任务窗口 W2。原有扩展和配对不变。W1 固定一张带状态标记的合成页，W2 打开同一合成站点的任务页；核对受控测试会话是否连续，不导出身份资料。先跑一次原 Pi 任务，检查调试告知是否也出现在 W1、另开窗口或重启后的窗口。若告知按浏览器或资料范围广播，D 不能满足目标，立即记录反例，不能靠反复移动窗口、自动收起警告或遮盖画面解决。
2. 若作用范围允许，复用 `A/shell/mod.rs:315–355` 的窗口归属及焦点决策、`U/lib.rs:89–121` 的窗口创建和 `U/window/mod.rs:269–280` 的显示/焦点分离。W2 保持正常可见、可切入，有明确任务标识和原生告知，不请求前台焦点。只接收用户明确交给它的任务和新建任务页；不得把用户正在使用的标签搬走、自动操作 W1 或在 W2 消失时改用当前活跃标签。若现有 Pi 入口不能明确指定目标，停止该路径，单列需批准的 Pi 改动，不能绕过 R1。无需调试的任务优先走原有正常页面操作。
3. 任务绑定本次窗口、标签及会话代次；目标被关闭、跨资料、导航到未授权范围、用户接管、取消或断线时停止发起新动作，撤销未执行项并只释放任务拥有的资源。不能抢回焦点、重放结果不明的写操作或关闭用户接管的窗口。撤销验证以 W1 的当前页、焦点、页面状态、配对和配置原样保留为准。

**M4.2 原标签例外与 C。** 在合成页面验证不能迁移的原标签任务；必须在用户当前页面上显示调试提示时保持原提示，将该任务单列为不适合无人值守。若是承诺支持的核心任务，标 `BLOCKED`，不能事后从样本删掉。C 原生桥只作后续方向：`A/control_ops/devtools.rs:177–236` 有会话归属逻辑，`spec/control-socket.md:1288` 的平台声明不足以给 Windows 签收。涉及 Pi 路由及 R1 的权限设计，须另行授权、可见可停；不以 C 的开发进度阻塞本次其他工作。

### 6.3 X 独立复跑和退出标准

1. 在 M5 之前及 R1/R6 完成后各做一次兼容性检查。最终候选上执行第 10 节 `-Case automation -Repeat 20`，每轮都完成读取、点击、输入、等待、截图、下载和正常结束，以合成页结果和临时下载文件摘要判定。另测离线、重连、浏览器重启、已获准的版本升级、并发窗口、取消、拒绝授权和任务中途断线；真实安全告知的正例单独计，不混入后台零干扰样本。
2. 同一进程内用各自窗口标识、所属标签和创建代次区分 W1/W2，不能只看进程号。观察从开始前到断开后稳定期，逐轮记录 W1 前台切换、活动标签变化、横幅出现次数，W2 的任务结果、重复操作和停止时间。无障碍事件配合完整窗口录像，不只截结束帧。检测失效、漏帧、匹配不唯一或没有工作量时该轮无效，须保留失败记录。只保存相对时间、合成标识和测试素材，不记录真实页面、配对或个人路径。
3. 单独做取消用例，不占正常成功的 20 轮。以 **Pi 任务面板“停止”按钮**被按下为 T0，使用相同单调时钟记录取消生效和最后一次新动作的开始时刻。排队、执行、断线重连三种情况下，T0 后 ≤1 秒停止发起新动作，此后至少观察 10 秒及重连后无续跑；在途完成与新动作分开计。停止入口缺失、不可用或仅改面板文字均不合格。
4. **交 X 第三次验收**：X 独立复跑 20/20，抽看至少 3 轮录像对照逐轮计数并实按停止。`PASS`：结果一致，W1 横幅、抢焦点、自动切标签均为 0，重复执行和取消生效后新增动作均为 0，正例有效且任务可见可停。任一轮干扰或失控即 `REWORK`；必要任务受平台范围或外部授权限制则 `BLOCKED`，不因未采用 A 或暂缓 C 单独阻塞。回退仅取消本任务并释放其资源，不改配置、配对或策略。交付文档写清支持的任务、原标签例外、查看和停止方式、退出行为、回归结果；其他里程碑继续。

## 7. M5 第一批｜从 Windows 成品移除入口和实际工作

### 7.1 共用规则（先做 R0）

这不是把菜单过滤一遍。依次处理**命令与设置 → 用户动作和旧链接 → 启动/唤醒/退出 → 文件与网络副作用 → 测试**。沿用 `S/platform.rs:20–29` 的平台能力和 `S/commands/availability.rs:43–56` 的 `availability.refusal_on`，让 `CommandSpec::offered_on` 和 `Command::refusal_on` 同时生效；只在适配边界区分 Windows，不造十几个用户开关。`S/commands.rs:846–848` 按枚举序号直接索引 `COMMANDS`，不能单删数组中间一项；`S/shortcuts.rs:429–430` 按可用性生成快捷键。保留旧字符串与序列化类型，未提供的命令明确返回不可用，不能静默成功或被旧快捷键重新激活。

`U/settings/rows.rs:41–69,257–307,1493` 同时处理别名、导航、显示和搜索；`settings/destination.rs:253–264`、`settings/reveal_targets.rs:16–24` 处理旧深链和定位；历史回退到同一窗口可用的设置首页。`A/control_ops/table.rs:83–117` 的功能注册、菜单、命令面板及直调路径同源。原有平台的命令与测试保持有效。禁止改动 Chrome 扩展、权限提示、自动填充、密码、隐私窗、书签、历史、下载、分屏、正常标签恢复。

资料分三组：全新、旧键全部开启且有历史数据、旧键关闭且含未知键。仅在临时目录生成。运行前后比较设置值和元数据、未知字段、规则、插件和同步目录清单及哈希；未触及的模块文件逐字节不变，可变会话按字段语义对账。**有效行为与磁盘原值分开**，不把“功能停用”保存成用户主动关闭、撤销账户或删除资料。`S/state/session.rs:30–74` 只存可保存窗口且排除 Peek；不把临时窗错误落盘，也不宣称能恢复本来就未持久化的页面。每模块独立提交，交付清单记录 R 编号与真实 SHA；回滚指反向撤掉该提交，按依赖逆序，绝不还原用户整个资料目录。

**R0｜每个删减提交的必备检查。** 首批只有 R1、R2、R3、R6、R7、R8、R9、R10、R11、R12。R4/R5 是保留项和回归用例，不是等待执行的删除项。以下约束同样适用于第二批。

1. 同一提交同步 `spec/feature-matrix.json` 的 Windows 功能、设置、命令、依赖项和 `FORK/README.md` 的删减内容、保留原因、恢复方式。逐个核对 `spec/desktop-stubs/`，有实际符号变化才更新对应模块，不新造静默空实现或虚假差异。没有对应条目的内部变化在该提交的清单记录“不涉及”和核对依据。矩阵实例如 `air-traffic-control:31`、`reader-mode:208`、`cliControl:435`、`memorySaver:778`、`managePlugins:1895`、`toggleReader:2562`。只移除 UI 不得误报内核消失；旧键尚可读取不等于功能仍开放。
2. **先解决现有校验器的表达限制**：`S/commands/availability.rs:7–39` 没有“只在 Windows 不提供”的分支，`scripts/parity-check.mjs:96–142` 对该表做严格解析；`:44–54,481–498` 也不接受自造的不适用原因。R0 如需新增 Windows fork 限定的可用性与矩阵原因，必须同步更新解析、命令一致性及 `scripts/parity-check.test.mjs:757–766` 的正反用例，限定到具体被裁项目，拒绝其他平台误用。不得伪称操作系统做不到、编造 issue 号、放宽通用基线或把未知状态一律视为通过。`scripts/desktop-stubs.mjs:310–327` 的检查照常执行。
3. 每个删减提交运行 `cargo check --locked -p ardia-app-host`、受影响模块的测试、`node --test scripts/parity-check.test.mjs`、`node scripts/parity-check.mjs`、`node apps/browser/src/conventions.test.mjs`，保存该 SHA 的矩阵/桩差异与退出码。X 核对每项删除的反向验证，至少独立抽 R1、R3、R7；R4/R5 用保留行为回归，不要求撤掉不存在的删除提交。

### 7.2 分模块实施与回滚

**R1｜控制管道：保留单实例交接和测试，日常禁止外部控制。**

- `A/boot/ipc.rs:6–8`、`coordinator/control_socket.rs:53–79` 仍保留管道。`A/ipc.rs:405–430`、`launch_open.rs:68–73`、`launch_open/handoff.rs:40–48` 允许浏览器实例间正常启动交接；不删整个 IPC。`A/program_control.rs:543–616,718–740` 的实际开关、恢复、写入和发给引擎的控制结果一致；`program_control_restore.rs:103–180` 不自动恢复，`cli_active_tab.rs:83–97` 不报告活动页，`remote_control_host/mod.rs:526–542` 在读取设备状态之前就退出。旧 `cliControl=true` 也不激活，原值不改。`U/settings/rows.rs:1232–1243`、`settings/extras.rs:1021` 删除外部控制及药丸设置，日常无会话自然不画 `U/window/page_overlays.rs:1097,1780`；**不能只藏药丸而让控制继续**。任何获准的控制会话必须保留状态和停止入口。
- 测试副本仅在引擎肯定返回测试身份、独立安全资料且测试配置明确开启时允许本地测试控制。`WIN/host.cc:1185–1196` 返回由 `engine/ardiacore-desktop/src/ardia/desktop/ac_desktop_host_core.cc:644` 写入的 `testInstance`；通过 `E/desktop/host_info.rs` 已有信息适配读取，缺字段、失败、过早查询一律不授权。`E/desktop.rs:481–485` 的 `test_gate_refusal() == None` 也可能是没有接口，不能据此批准。不得把单个环境变量当作授权。先量清完整 smoke 依赖，除五个基础方法还要支持测试所需的 `features.status`、扩展与正常基准操作；保留原协议版本和逐请求检查。
- 测 `ipc_pipe`、`program_control`、`control_protocol`、二次启动交接、旧值为真仍拒绝外部控制、无控制监听扩展面、未授权测试身份拒绝、断线/退出回收；两种 smoke 都过。R1 失败回退控制改动，不开放真实资料换取绿灯。

**R2｜Sync/账号同步及联动共享入口。**

- `U/settings/rows.rs:718–731`、`settings/sync_sheets.rs`、`sidebar/overflow_menu.rs:219` 去同步设置、设备与共享入口；`U/settings/mod.rs:406,540,677,724` 去 `new/arrive/go_to/step_history` 刷新。`A/coordinator/ui_host.rs:1725–1751`、`A/profile_sync.rs:16–33`、`control_ops/table.rs:97,111` 阻断设置写入、同步操作与共享控制。
- `A/coordinator/pump.rs:395` 不再触发 `engine`；`A/sync_engine/ui_bridge.rs:79–134,263–321,343–378` 在 `choose_then` 排队/保存之前拒绝新选择，`when_ready` 完成等待者但不启动 `warm/install`、文件监听、订阅及循环。只把 `can_build` 设假仍可能走 `save_choices`。`A/boot/shutdown.rs:185–222`、`coordinator/quit.rs:35–53` 不等待不存在的同步服务，保留会话保存、历史、文件关闭。不能调用断开设备、删密钥、清云目录。保留本地 Profiles、书签和历史，不能按文件名删 `history_sync.rs`。
- **测试联动**：`A/control_ops/features.rs:110–137` 的 `features.status` 会访问默认同步目录；`scripts/verify-packaged-features.mjs:267,795` 和 `scripts/verify-packaged-features.test.mjs:139–144` 把空文案视作失败。保留字段类型，增加明确的同步能力值；仅当 Windows fork 明确报告禁用时，要求无目录探测、同步行/搜索/后台均不存在并核验仍有正常设置。普通版本缺字段沿用旧判断，空数组不能无条件成功。测 `sync_engine`、`settings_sync_platform_copy`、`sync_sheets`、历史/书签恢复和退出；R2 回退后旧资料仍能被原版读取。

**R3｜自动化整块，含 Air Traffic、Live Folders、Calendar。**

- `U/settings/rows.rs:41–69,1081–1134`、`settings/automations/mod.rs:248–335`、`settings/mod.rs:357,570,695,731` 去面板、搜索、动态块、焦点与导航时的账号检查；`U/popovers/menu_items.rs:1856,1874` 去新建 Live Folder。`A/control_ops/table.rs:98,113` 和 `import_apply.rs:283` 不再激活或导入自动规则，历史配置不清空。
- `S/state.rs:1159–1189` 的 `route_link` 只跳过 Air Traffic 规则及自定义 fallback，保留原 `None` 分支的资料选择和 `open_links_in_little_ardia` 判断。`A/links.rs:207–259`、`coordinator/links.rs:250,284`、`launch_open/handoff.rs:84–100` 统一：外部单条普通网页按旧设置进小窗或标签；批量、非网页、隐私前台、危险协议和必要审批仍按原有规则处理。不得把所有外链强制转普通标签；旧自动化规则也不能短路权限判断。
- `A/coordinator/launch.rs:162` 不构造 `A/live/mod.rs:1735–1769` 的 Hub，退出 `start_calendar`、第三方连接与刷新，`A/coordinator/ui_host.rs:453–497` 的反馈走独立 `start_report`。禁止调用会清凭据的断开流程。`A/automations.rs:62,107` 的应用链接权限查看/撤销及 `U/settings/automations/mod.rs:293–297,342` 的高级审批移出被删面板；保留 `A/coordinator/launch.rs:125–126` 所需下载恢复与拒绝保护，不把安全审批当自动化营销入口删掉。测试规则命中、旧账号、日历、焦点、离线、私密外链、反馈草稿、下载中断恢复；R3 回退不重建任何用户账号。

**R4｜保留 Little Ardia 与小窗搜索，两批都不删。** 保留原因：外链默认进小窗是现用交互，未启用全局快捷键不能证明不用小窗。未经用户另行确认，不删除、不改默认、不重新开启已关闭的快捷键。

- `S/commands.rs:412–417`、`U/settings/rows/little_ardia.rs:3–22`、`A/global_hotkey/search.rs:43–48`、`global_hotkey/mod.rs:194–206` 保留设置、命令和既有注册条件。`A/link_activation.rs:48,159`、`A/links.rs:207`、`coordinator/ui_host.rs:179`、`A/shell/mod.rs:353`、`U/lib.rs:159` 保留创建与外链交接；`S/actions/reopen.rs:324–364` 旧 `small` 记录仍按原逻辑重开。保留 `S/actions/window_ops.rs:1352` 的提升行为，既有资料不迁移。
- R3 前后及最终版测 `global_hotkey`、`link_activation`、`launch_open`、`reopen`、`little_ardia`。单条外链、关掉小窗偏好后的普通标签、重复启动、批量顺序、隐私隔离、M2 右置和 M3 弹窗均须通过，回归则退回改变行为的提交。

**R5｜保留 Peek，两批都不删。** 保留原因：`newTabLinksOpenIn=peek` 是现用默认交互。未经用户另行确认，不删除、不改新标签打开方式、不重分配快捷键。

- 保留 `U/settings/rows.rs:950–964,1159`、`S/commands.rs:785–788`、`U/window/commands.rs:1504`、`A/control_ops/table.rs:85` 的入口与命令语义，仍受 R1 既有授权边界约束。`A/new_tab_links.rs:138–189`、`A/peek_links.rs:93–141,151–158,198–235,314–350,446`、`A/reconcile.rs:364`、`E/desktop_peek.rs:7–29` 与 `S/actions/peek.rs:133` 保持配置、真实鼠标校验、跨站、分屏、提升标签及引擎重启后的行为。不能为性能清空 Peek 列表。
- `spec/feature-matrix.json:921,974,989,1981` 的小窗及 Peek 能力不得误记为删除。测 `new_tab_links`、`peek_links`、`keys_map_to_peek_and_split`、`split_pane_handle`、弹窗登录、中键、固定页跨站、Shift/Alt、Esc、键盘打开文件；每次点击恰好一次导航，打开预览、关闭和转为标签均与 A0 相同。X 独立验证 R5 现用偏好，不以“依然能打开网页”替代。

**R6｜Plugins v3，不删 Chromium 扩展。**

- `U/settings/rows.rs:67,1135–1148`、`settings/destination.rs:264`、`S/commands.rs:752` 去插件商店、管理、官方命令与检查器；保留 `rows.rs:801–804` 和 `A/control_ops/table.rs:93` 的 Chrome 扩展。`A/boot.rs:452–453,477,535–543` 两条启动链停止预载和启动；`A/coordinator/launch.rs:31–96` 拆出并保留配置错误、主题和必要启动记录，不再等待加载线程、启日志观察和更新检查。`A/shell/mod.rs:522`、`plugins/v3/mod.rs:354–395` 不安装插件 UI、检查器和观察者。`A/boot/shutdown.rs:125–139`、`coordinator/quit.rs:45–53` 不等待未启动的插件；保留用户脚本、主题、管道正常退出。
- 测旧插件目录未读写、无更新请求与工作线程、原生扩展管理/安装、uBlock、身份验证器、主题、用户脚本、管道 smoke；保留原平台 `manager_launch_tests`。若 Chrome 扩展失效或设置空白，回退 R6 后检查两类机制误耦合，不恢复全部精简。

**R7｜遥测只留本地诊断，停掉自动上报链。**

- `A/telemetry/mod.rs:86–156` 明确本地模式，不注入网络发送器，不启动每日和小时上报。`T/daily.rs:180–220,229–260` 的每日请求独立于常规事件；`T/client.rs:689–693` 无发送器会模拟 200，故不能只改 `poster=None`，更不能把旧队列当已发清空。`T/client.rs:278–307,1424–1444,1662–1676,1798` 在创建上传线程、装载旧队列、排队、落上传文件、定时发送和重试之前切断。保留本地工作线程及本地刷新，旧上传文件不读、不追发、不篡改。
- `T/lib.rs:91,136`、`A/telemetry_snapshot.rs:65–83`、`A/engine_cli_counts.rs:136`、`A/telemetry_events.rs:488–520` 去只服务外发的定时和订阅，保留崩溃扫描、本地卡顿和 `T/crash.rs:150` 的 panic 处理。`A/report.rs:1160,1272` 手动反馈需用户主动确认，不能再开启后台分享；去 `U/settings/rows.rs:743–746` 的分享动作，保留本地可查诊断。另核对 `WIN/webui/webui_host_calls.cc:305`、`webui_telemetry.cc:106,171` 是否在目标 GPUI 构建可达；若存在独立出口要单列引擎阻塞，不能把应用侧零请求说成整机断网。
- 验收 `T` 的 `consent`、`daily`、`journeys`、崩溃和关机队列测试。新建/旧同意/旧拒绝/旧待发/离线恢复/跨天/崩溃重启全部用合成数据、拒外网环境和回环计数器；强制覆盖普通发行语义，隔离模式原本可能禁发（`T/client.rs:138–152`）。自动上报请求、专属定时触发、重试和新上传队列均为 0，本地诊断可读、退出不等网络；本地写盘、崩溃检查不冒称零唤醒。回退 R7 只在隔离资料验证，不允许意外补发历史队列。

**R8｜Containers UI。** `S/platform.rs:27–29` Windows 已报告不支持，不计虚假收益。清 `U/settings/rows.rs:775–780`、`settings/containers.rs`、`popovers/menu_items.rs:1030`、`popovers/tab_menu_extras.rs:83` 的残留创建、切换、搜索入口。旧容器字段、隔离标识和 `E/desktop/host_info.rs:55–70` 的拒绝机制保留；不能把旧隔离页自动降级到默认身份。测 `settings_containers`、`container_menus`、旧记录重开与不支持错误。R8 只回退入口。

**R9｜Reader。** `U/content/toolbar.rs:147,723`、`content/toolbar_menus.rs:298`、`popovers/site_controls.rs:12`、`window/commands.rs:1539`、`S/commands.rs:644`、`A/menu_bridge/commands/content.rs:146` 撤入口；`A/events_pump.rs:520`、`coordinator/pump.rs:391` 停调用 `reader.rs:306,345,389,406,434,476`，不注入阅读脚本，不调度检查。别删网页正文、PDF、阅读列表或无障碍。测 `reader`、`pages`、重定向和分屏，检查零探测、零只为 Reader 的脚本执行；R9 回退恢复原阅读功能。

**R10｜只删 Memory Saver 专属 UI。** `U/settings/rows.rs:1184–1194`、`settings/panes.rs:255–292,596–601,3106–3115`、`settings/reveal_targets.rs:61` 去档位、自动休眠时长和独有跳转；站点例外同时服务繁忙页警告，仍在该功能下显示并可管理。保留 `S/settings.rs:460–466` 旧值、`A/idle_profiles.rs:45`、`tab_lifecycle/budget.rs:31`、`tab_lifecycle/memory_pressure.rs:149` 与 `E/services.rs:652`。测开/关旧配置、音视频、表单、下载、站点例外及恢复，策略结果与对照一致；R10 只回退界面。

**R11｜回访与主动分享邀请。** `U/ntp/extras.rs:281,372,903–931` 在建卡片、动画和计数前排除两项；`A/coordinator/ui_host.rs:524,812`、`ntp_extras.rs:115–145` 不写假已读或同意。测新旧用户、隐私窗、七天触发点、手动反馈；R11 回退不改变分享状态。

**R12｜升级自开版本说明。** `A/app_commands.rs:118,316–365` 汇合启动和迟到通知，取消自动开页，保留手动查看及必要版本记录。`A/boot.rs:102–136` 还做引导与预载，不能整体删。原 scratch 默认就不自开，另用非隔离逻辑的合成升级测试验证；测首次、升级、降级、隐私窗和恢复原标签。R12 回退不改升级标记语义。

### 7.3 第一批合入后立即做 2 小时短稳

先在删减前的候选上记录同一场景回收后的基数。第一批全部合入后运行第 10 节的 2 小时检查，允许使用仅计数的测试构建。每 10 分钟执行同一轮：开关窗口和扩展、外链小窗、Peek 和分屏、切换设置、下载、离线恢复，回到同一标签和窗口数。每轮记录窗口、订阅、定时器、线程、句柄、私有内存、队列数量和退出耗时；短稳之前先证明计数器能观察一次创建与回收。对照关闭后仍有的对象要按所属模块解释，已移除服务的专属订阅、定时器和请求应为 0。连续三次相同回收点增长、持续新增后台任务、未解释的残窗/对象或退出卡住均退回逐提交定位。修复后重新跑满 2 小时，通过才进入下一批；不折抵最终的 8 小时。

## 8. M5 第二批｜只做 1–3 级物理删除

这一批是可选减重，不拖累功能修复。每项先跑 `cargo tree --locked -p ardia-app-host --target x86_64-pc-windows-msvc -e normal,build`，再对目标包跑 `cargo tree --locked --workspace --target all -e normal,build,dev -i <包名>`。分清“Windows 成品不链接”“其他平台仍要用”“仅测试引用”。只有无其他消费者且无数据格式责任才物理删除；共享平台仍需要的实现只从 Windows 编译路径移出。不要重写业务、把依赖搬到别处来凑删行数。

| 优先级 / 估计工程量 | 允许拆除的边界 | 不可越界与回退 |
|---|---|---|
| 1 小到中 | 先删 R8–R12 的无引用视图、专属资源与死命令、Reader 注入资产；逐项验证打包资源清单 | 仍有其他平台引用就保留；仅回退对应清理提交。 |
| 2 中到大 | 仅 `U/settings/automations/`、`A/live/`、`A/calendar/` 中已无消费者的独占实现 | 先脱开外链审批、历史恢复和反馈；保留 `S` 的旧枚举、序列化和权限解析，不碰小窗、Peek、分屏和鼠标路径。任何跨平台回归撤该模块。 |
| 3 大 | `A/plugins/v3/`、`U/plugins/` 和只为其工作的入口，再判断能否从 Windows 图中移出 `ardia-shell` | `U/shell_widgets.rs:6–8`、`crates/ardia-{app,ui,dev-dylib}/Cargo.toml:30,27,20` 仍依赖；依赖未切断不删 crate。 |

**第 4、5 级保留并结案，不进执行队列。** 第 4 级不拆 `A/sync_engine/` 或同步 crate：`A/history_sync.rs:17`、`net.rs:266`、`profile_sync.rs:12–13` 仍引用其工具，`S/json.rs:8`、`S/store.rs:20` 使用 `ardia-sync-merge`，`crates/ardia-mobile/Cargo.toml:22` 和 `crates/ardia-sync/Cargo.toml:53` 涉及移动端或测试依赖。第 5 级不物理拆遥测队列与发送实现，`ardia-telemetry` 还承载时间、同意状态、本地诊断和崩溃处理。保留源码不免除第一批 R2、R7 停止相应运行路径和外发的硬验收。

每个物理删除独立提交，执行 R0 的矩阵、桩、文档和校验要求。确需更新依赖锁时只审阅预期条目，然后重新执行 `cargo check --locked`、相关 `cargo test --locked`、完整装配、两种 smoke 及同平台回归；报告依赖图、优化档 DLL/目录字节差和改动量，不把源文件行数当速度。某模块风险高或无净收益，记录“第一批完成、第二批保留原因”。

## 9. M6｜按可验证价值排序，不拼总倍数

### 9.1 第一优先：本机掉帧、慢帧和真实 GPU 对照

本机已有 `app_fps_drop`、`app_slow_frame` 记录，值得优先处理；它们不能证明是 GPU、遮挡或后台窗口造成的。先按窗口可见性和交互场景拆分，核对 `.agents/guides/gpui.md:102–103` 的事件门槛和限流规则。保留本地诊断，不能靠 R7 减少记录来声称掉帧改善。

- `GW/fast/partial.rs:99–114`、`fast/occlusion.rs:54–73` 可在子进程分别开关局部重绘、遮挡剔除。`GW/fast/layers/tests.rs:898–907,1295–1350,1793–1809,1841–1932,2008–2143` 已有像素和失败恢复用例；可能回退 WARP（Windows 软件渲染），没有 D3D 时部分用例会提前返回成功。记录实际适配器、驱动、有效帧数、局部命中率、回落原因和剔除数量。含原生视图的帧应走全帧，不能计成局部命中。
- 同一优化档分别在本机硬件 GPU 和 WARP 上对照默认及 `GPUI_PARTIAL_REDRAW` / `GPUI_OVERDRAW_CULLING` 的 `00/10/01/11`，只改被测子进程。只在同一适配器、同一驱动内作前后性能比较，不拿软件与硬件的速度差报优化倍数。先对静态、滚动、复杂遮挡、透明、文字、圆角、动态图、移窗缩放、覆盖恢复、弹窗、小窗、Peek 和多窗口比像素，再单独计 CPU、GPU 帧耗时、掉帧、显存和输入延迟。固定场景同适配器原图与优化图逐像素一致，动态内容固定时钟及输入；不得用忽略整个内容区域的方法消掉差异。
- **自用版改默认的条件**：事前选定主场景及其主指标，优先漏刷占比；若 A/A 已在分辨率下限，改为帧工作耗时 P95 并在看候选前锁定。真实 GPU 依第 9.2 节配对统计，复测稳定改善 ≥10%，WARP 回退对照正常、画面一致、无其他关键项/功耗退化。先把胜出的最小组合做成候选默认，撤掉实验环境变量验证默认路径确实命中；同一最终 `release` 候选通过 8 小时长稳后才签收。只适用于已验证的本机范围；其他硬件保持原默认，保留原 `=0` 和全帧恢复。任一条件不满足就回退，重验最终二进制。无需第二台硬件或主动重置显卡，不能拿 WARP 冒充本机硬件。

### 9.1.1 其余候选，按顺序单独验因果

1. **首帧观察者，最清楚的同功能千倍候选。** `U/lib.rs:135–147` → `U/launch_frames.rs:47–76` 每个有时序的绘制回调都会取时并尝试标记；`G/window.rs:4304–4331,4405–4440`、`G/subscription.rs:246–262,283–288` 说明 `detach` 表示继续订阅。先测 A1，若已只调用一次就撤销假设。窗口拥有一次性订阅，首个成功提交且有 timing 的新绘制后解绑；不能用绘制前事件替代，不能形成引用环。覆盖无 timing、失败重试、首窗提前关、第二窗接棒及多观察者。两版固定 3,600 次真实新绘制，分别数回调进入、首帧记录、可用通知和 CPU 时间；期望 3,600→1，不预填结果。首帧记录和可用通知都必须正确且各一次。
2. **无待办时不做逐帧统计。** `U/launch_frames.rs:41–45`、`U/window/native_views.rs:229–231`、`T/journeys.rs:65–71,139–155,177–196`。先看 R7 后是否仍有本地消费者，有才按待办非空激活。数时钟读取、锁进入和实际分配，不把取锁等同内存分配。用 1 次真实切页夹在数千不相关绘制中，验证同样的结果和撤销、跨窗、迟到、关窗顺序；无任务变 0 单列。不得重复认领 R7 的收益。
3. **长会话的全表扫描。** `A/reconcile.rs:364` → `peek_links.rs:327–350` 在比较旧列表前收集并排序所有标签；`A/reader.rs:476–511` 与 `A/sync_engine/ui_bridge.rs:478–497` 也是高频候选。先在功能保留的对照中，按 100 页、若干真实 pin/取消与无关更新计扫描条目、排序和订阅回调；只有输出相同才可研究按变更维护、一次合并。R5 必须保留，须以实际发送给引擎的 Peek 标签列表、键位、顺序和可见行为与基线完全相同为前提；测试固定/取消固定、切换选项、恢复会话及引擎重建。R2/R9 直接删除的工作只报 N→0，不为已删功能再造缓存。另一候选 `U/window/browser_window.rs:953–1008`、`browser_window/store_draw.rs:139–181` 已跳过他窗与部分进度，只有实测同窗隐藏页仍反复触发昂贵重画才按帧合并视觉通知，状态不丢，切回首帧正确，分屏和完成/错误事件不延迟。
4. **启动与空闲。** 分段测 `A/boot.rs:452–479`、`coordinator/launch.rs:31–74,121–180`、`coordinator/pump.rs:291–323,381–396`。插件等待归 R6，不重复计。仅延后仍在主线程阻塞的非首屏工作，首用可提前，退出可取消。`A/automation_rules.rs:397–412`、`download_hooks.rs:125–145` 和 `extensions.rs:1744–1763` 已有后台路径。不得晚装权限、内容拦截、恢复或用户脚本。`GW/fast/frame_schedule.rs:62–101` 的 16.667 ms 不是空闲轮询；设备通知失败时 1 秒恢复检查保留。R7 单列上报请求、外发专属定时器及重试各自 N→0。

**参考浏览器的取舍必须进入交付文档。** 极速借鉴首屏分段、任务与日常窗口分工、按需工作、去重复写入；不照搬软件优先、秒冻、自动关页和常驻预热，避免破坏硬件加速、消息及时性、页面状态及空闲功耗。Thorium 借鉴固定构建档和重复性能对照；引擎级编译优化留给有权限的 CI，不为追分换内核、关安全功能、默认预测联网或切换用户系统 GPU 设置。每条标“采用/保留原状/后置”、原因、实际作用路径和数据，不把对照浏览器的成绩当作 Ardia 的成绩。

### 9.2 预登记的门槛

| 指标 | 固定测量方法 | 改善目标（努力达到，不等同硬承诺） |
|---|---|---|
| 启动 | 进程创建→首个有内容窗口、首次可操作、首个本地页可用分别计；新资料与已有资料重启分列，不清系统缓存 | 重启中位数 −10～15%，首个可用页不退步 |
| 切页 | 每轮交替激活两张已加载、色块不同的本地页 50 次；分别记调度至可见、实际输入至目标首个呈现像素、页面第二次动画回调。三者不得混用 | P95 −15%，争取已加载页切换 ≤1 个实测刷新周期；输入到像素 P95 单列，不照搬 Mac 数值 |
| 新标签 | 每轮新建/关闭 20 次，从输入到搜索框可见且实际可输入 | P95 −15%，争取 ≤100 ms |
| 掉帧 | 固定连续运动，按真实刷新周期统计漏掉的刷新占比。提交、呈现、录像分开 | 相对 −30%，争取 <1% |
| 空闲 | 20 静态页稳定 60 秒后，静置/最小化各采 300 秒，另测媒体场景 | 进程树 CPU 与唤醒各 −20% |
| 内存 | 1/20/100 页稳态、回到 1 页后 5 分钟；私有提交、私有工作集与句柄分列 | 20 页私有内存 −5～10%，100 页和回收不退步 |

- 用 `[Diagnostics.Stopwatch]::GetTimestamp()` 对齐单调时钟；按 PID+创建时间和父子进程事件归属，`Get-Process` 采 `TotalProcessorTime`、`PrivateMemorySize64`，`Win32_PerfRawData_PerfProc_Process.WorkingSetPrivate` 按 PID 对齐。CPU 秒/墙钟秒，单核满载记 100%。获准的隔离机以 Windows 事件跟踪核对线程等待转就绪和实际显示；不能拿上下文切换总数当唤醒，不能用 30 fps 录像、管道回复、`app_fps_drop` 条数代替屏幕时序。无法覆盖短命进程或真实呈现时该项不签。
- 先 5 对 A/A 标定、预登记噪声与判据，再 20 对 AB/BA 交错单机顺序测。每轮先算中位数、P95，再按轮配对。用 `scripts/benchmarks/desktop/vitals/stats.mjs:3–22` 的 `pairedBootstrap` 算差值 95% 区间；不伪造 `perf-ratchet.mjs:49–81` 要求的 120 Hz 数据。比率按原始同单位值算，不合并不同任务、场景或版本。
- **硬门槛**：零数据丢失、误授权、崩溃、错误渲染及停用功能复活。整机关键项候选减基线的差值区间下界 >0 即拒绝；区间跨零但点估计恶化 >5% 或超出预登记噪声，固定追加 10 对，仍不明就回退相关优化或记阻塞。接近零的指标使用事先锁定的绝对分辨率，不除以零。获益需区间上界 <0 且超过 A/A 噪声。要签“整机性能改善”，至少一项用户指标达到表中目标且其余无退化；每个目标独立列实际值，不能删掉没达成的项。
- **千倍签收独立**：同任务、同输出、等量有效样本，至少三次独立重复均 `A/B ≥ 1000`、`B > 0`，只签该项工作量。B=0 报 N→0；A=0 无收益。若未达，报告真实倍率与障碍，不以裁掉功能、调低画质、延迟首个网页、减少工作量或测试通过率替代。若用户坚持全浏览器千倍，目标仍未达，需明确重新定范围。

### 9.3 写给用户的性能回执

将下表写进 `FORK/README.md`。交付时每项一行，分列真实 GPU 和 WARP、前台和后台、整机和单项。A 是该行对照版，B 是候选版，表头旁分别给出两个提交、构建档、场景与单位；具体用 A0→最终版还是功能版→优化版须注明。只发布经核实的汇总和结论，不传原始日志。

| 项目 | A 实测 | B 实测 | 倍数与百分比 | 是否达 1000× | 未达原因或证据限制 |
|---|---:|---:|---|---|---|
| 每项按下列清单展开 | 原值、单位、样本数 | 同口径实测 | A/B、降幅、95% 区间 | 是 / 否 / 不适用 | 有实测依据的解释，无法归因就写原因未定 |

逐项覆盖启动三个时间点、切页与输入到像素、新标签、掉帧、慢帧、CPU、唤醒、20/100 页和回收内存、首帧回调、待办锁/分配、Peek 扫描、停用服务请求及定时器。成本降幅为 `(A−B)/A`，仅 A>0 时计算；B=0 只报 N→0，功能删除不算同功能提速。X 用原始配对数据独立重算。给用户的首句按结果填写：“全浏览器快 1000 倍做不到；达到千倍的单项是……，整机实测变化是……。”没有达标项直接写“没有单项达到千倍”，没有有效样本不报数值。

## 10. M7｜X 独立复跑与最终交付

X 取基线和候选的完整 SHA，新建独立工作树和输出目录，按 M0 自行构建，源码不改，编译缓存和样本分开。不要复用 DS 的通过标记。`$a/$b` 为 A0 和候选的未加测试标记优化档，`$probeA/$probeB` 为带相同计数器的两版，脚本只在需要测试控制时按 M0 生成独立测试副本。M4 使用普通实例、支持的任务入口和合成数据，不靠测试特权判通过。`-Case` 由脚本接收字符串数组，GPU 档位参数按字符串处理，避免吞掉前导零。下列工具须先由 DS 实现并有自测。

这些命令按各自里程碑执行，不等到最后才验。`$preTrim`、`$firstBatch` 分别指第一批前后的计数构建，`$gpuRef`、`$gpuTrial` 指同一优化档的功能版与 GPU 候选；`-Adapter` 只选择和核验测试环境，不修改系统配置。不具备指定适配器时明确失败，不能自动换成另一种。

```powershell
& .\scripts\windows\fork-check.ps1 -Base $a -Candidate $b -Case repro,captions -Out "$run\captions"
& .\scripts\windows\fork-check.ps1 -Base $a -Candidate $b -Case popup -Repeat 100 -Out "$run\popup"
& .\scripts\windows\fork-check.ps1 -Base $a -Candidate $b -Case automation -Repeat 20 -Out "$run\automation"
& .\scripts\windows\fork-check.ps1 -Base $a -Candidate $b -Case ipc,trim,upgrade,rollback,offline,little-ardia,peek -Out "$run\trim"
& .\scripts\windows\fork-check.ps1 -Base $preTrim -Candidate $firstBatch -Case soak -Hours 2 -Out "$run\short-soak"
& .\scripts\windows\fork-check.ps1 -Base $gpuRef -Candidate $gpuTrial -Case gpu -Adapter hardware -Modes 'default','00','10','01','11' -Out "$run\gpu"
& .\scripts\windows\fork-check.ps1 -Base $gpuRef -Candidate $gpuTrial -Case gpu -Adapter warp -Modes 'default','00','10','01','11' -Out "$run\warp"
& .\scripts\windows\fork-check.ps1 -Base $probeA -Candidate $probeB -Case first-frame -Frames 3600 -Repeat 3 -Out "$run\probe"
& .\scripts\windows\fork-check.ps1 -Base $a -Candidate $a -Case launch,switch,newtab,frames,idle,memory -Pairs 5 -Out "$run\aa"
& .\scripts\windows\fork-check.ps1 -Base $a -Candidate $b -Case launch,switch,newtab,frames,idle,memory -Pairs 20 -Out "$run\ab"
node scripts/benchmarks/windows-paired.mjs --noise "$run\aa" --pairs "$run\ab"
& .\scripts\windows\fork-check.ps1 -Candidate $b -Case soak -Hours 8 -Out "$run\soak"
```

`first-frame` 对两版先核对计数定义和实绘样本数；最后的整机/长稳使用不带探针的优化档。普通实例启动脚本由 X 单测拒绝空路径、日常资料、跨会话、错误二进制和重复启动转发；必须实际验证隔离启动成功及退出。

### 独立测试命令

```powershell
cargo fmt --all -- --check
cargo clippy --locked -p ardia-app-host -p ardia-app -p ardia-ui -p ardia-state -p ardia-engine -p ardia-telemetry -p gpui_windows --all-targets -- -D warnings
cargo test --locked -p ardia-ui --lib -- caption_buttons window_buttons window_frame_drag corner_plate_overlays extension_corners extension_popup
cargo test --locked -p ardia-app --lib -- extension_window_requests popup_focus ipc_pipe program_control control_protocol
cargo test --locked -p ardia-app --test integration -- extension_tab_activation pages_and_prompts program_control reader
cargo test --locked -p ardia-engine --lib windows_v2_opens_extension_views
cargo test --locked -p gpui_platform --test attached_windows
cargo test --locked -p ardia-app-host --test fake_engine
cargo test --locked -p ardia-app --lib -- sync_engine global_hotkey launch_open link_activation new_tab_links peek_links plugins reader tab_lifecycle release_notes
cargo test --locked -p ardia-ui --lib -- settings_sync_platform_copy sync_sheets settings_containers container_menus settings_extras ntp::extras launch_frames ambient_frames
cargo test --locked -p ardia-telemetry --test integration consent
cargo test --locked -p gpui_windows --lib -- partial_redraw culling frame_schedule --nocapture
cargo test --locked -p ardia-app -p ardia-ui -p ardia-state -p ardia-engine -p ardia-telemetry --lib
node --test scripts/verify-packaged-features.test.mjs
node --test scripts/parity-check.test.mjs
node apps/browser/src/conventions.test.mjs
node scripts/gpui-invariants.test.mjs
node scripts/parity-check.mjs
git diff --check 9a5a272...HEAD
```

先用相应 `cargo test ... -- --list` 核对筛选命中和平台条件，不允许 0 tests 充数；自带独立测试主程序的 `attached_windows`、`fake_engine` 直接在隔离环境跑，不用 `--list` 代替。改 GPUI 共用层再补 `cargo test --locked -p gpui --lib` 的相关测试、`scripts/agent/run -- scripts/gpui-checks.sh --touched fmt lint clippy test` 及受影响平台 CI。若工具入口在 Windows 不可用，交获准的对应环境跑；不能把没有跑的检查填成绿。产品差异用正反用例约束，不改高基线、不批量忽略失败。

### X 签收表

| 关卡 | 硬性证据 | 退回条件 |
|---|---|---|
| M0–M1 | 基线与候选 SHA、工具版本、引擎同源、哈希、测试隔离、两类 smoke 日志、旧版失败 | 资料目录混用、无测试身份仍可外部控制、缺实际用例 |
| M2 | 150%、窄窗、右停靠调宽三组实测；右缘误差 ≤1 物理像素、命中与双击分验、无障碍和视频 | 三键漂移、重复、抢拖拽、遮挡或误关闭 |
| M3 | 两种扩展各 100 次，真实 GPU 像素直方图、原生输入、焦点和回退复现 | 仅 mock、软件冒充硬件、旧底色主导、穿透或残窗 |
| M4 | 20/20 后台任务、逐轮日常前台三项零、Pi 停止 ≤1 秒、抽看至少 3 轮录像 | 停用任务充数、告知被移除、跨窗干扰、无法停止或检测失效 |
| M5 | R0 及十项删减逐提交矩阵与桩核对，R4/R5 保留回归，三组旧数据对账，至少 1 项回滚读回，2 小时短稳和第二批取舍 | 只藏 UI、小窗/Peek 被改、资料丢失、休眠/扩展退化、订阅或定时器泄漏 |
| M6 | X 独立重算原始样本、保留失效轮、本机 GPU/WARP 路径命中、默认启用门槛、千倍项三轮复测、用户回执 | 混档、筛数据、隐瞒回退、缺逐项 A/B、以局部次数代表整机速度 |
| M7 推送前 | X 对同一最终 SHA 完成构建、长稳和范围内各项签收，清单无敏感资料 | 候选变更后复用旧结论、未授权副作用或必需关卡未通过 |
| M7 推送后 | 独立读回目标 `main`，与 X 验收的完整 SHA 相同 | 远端不一致、推到其他仓库或只有本地提交 |

**最终长稳**：使用最终待推 SHA 的无探针 `release` 档，不强制实验开关，不靠重启清空泄漏。连续至少 8 小时运行同一进程，固定工作集穿插 100 标签、媒体、下载、分屏、Peek、小窗、休眠唤醒、离线恢复、1,000 次切页、100 次弹窗开合；另测 20 次正常重启，不计入连续时长。故障注入仅限一次性测试实例。按小时记录相同回收状态的窗口、线程、句柄、私有内存及可外部观察指标；订阅/定时器等内部计数对应第 7.3 节短稳报告，不能把探针数据标为正式档数据。检查已确认持久化的标签、书签、设置重启一致，隐私不落盘、零崩溃/卡死/误关闭/残留进程。预热后同一回收状态，末小时私有内存或句柄中位数比首稳态小时增幅 >5%，或连续三段增长，先查清再签。8 小时是准入，不代表永久稳定。

X 亲自重建最终候选并复跑关键集，核对引擎、输入与程序文件哈希，任何不一致先定位，不将不同产物视为相同。安装与编译过程日志、格式/静态检查输出、测试数量、依赖树和字节差可抽查。性能表注明实测代码 SHA，最终含报告的交付 SHA 由仓外回执记录，避免在提交内预填自身 SHA。

### 提交与主分支快进

1. 仅在执行阶段提交：代码、测试、验证脚本、脱敏后的 `fork-notes/00-evidence.md`、`fork-notes/06-consensus-final.md`、根 `README.md` 的 fork 差异入口和 `FORK/README.md` 的删减/保留清单、恢复方式、极速与 Thorium 取舍、性能实测表及局限。取证稿本机原件保留，提交版更正第 9 节前后矛盾，分开列实测、上游行为与候选假设。去除个人目录、身份信息、配对细节、凭据、消警操作、原始样本及内部链接。编号 02–05 的过程草稿和评审、安装目录、密钥、第三方包、截图日志和二进制不入库。记录自动化支持范围、告知与停止方式、无配置变更的退出及回退流程。保留 `NOTICE:4–14`、原许可及第三方声明。
2. 各工作树只按路径暂存，核对 `git status --short --branch`、`git diff --cached --stat` 和完整 staged 差异，检查所有将推送的中间提交，不能靠末次删除清理历史泄漏。检查 `.github/workflows/deploy.yml:4–26`、`windows.yml:48–49`、`engine-ci.yml:27–28` 等 main 触发条件和 fork 实际启用状态。会发版、部署或使用未授权资源就停推送，不能擅改 CI 或绕过保护。
3. X 对最终候选签字后，确认主工作树仍在 `main`、无冲突改动、远端 `main` 仍是已核准基线且只推指定 fork。若远端已经前移，先保留新工作、重新整合和验证，不重置、不强推。主工作树有同名未追踪取证稿时先保留原件、核实差异，不能覆盖。可在干净的独立发布检出中完成快进。可选备份仅在授权范围内，不默认另推远端分支。

```powershell
git remote get-url --push origin
git fetch origin main
git rev-parse 9a5a272 origin/main main fork/windows-stability
git merge-base --is-ancestor origin/main fork/windows-stability
git merge --ff-only fork/windows-stability
git rev-parse HEAD
git push origin main:refs/heads/main
git ls-remote origin refs/heads/main
git status --short --branch
```

命令在有候选本地分支的干净 `main` 检出中执行，核对 `HEAD` 等于 X 验收 SHA 后才推。远端读回相同才记“已送达 GitHub”；提交成功、排队或只存在侧分支都不算。已推回退用反向提交，保留历史。开发目录与原版并存，绝不切换默认浏览器。

## 11. 已达成共识的交付条件与交接

X（MiMo-V2.6-Pro）已完成方案评审；评审不等于验收。编排者将本稿交 DS（deepseek1214 max）Goal 会话。先交三项可见结果，各自接受一轮 X 独立验收，再交十项精简、短稳、受限物理清理、性能对照及最终长稳。小窗与 Peek 作为用户现用交互保留。M4 按第 6 节的告知与可停边界执行，不能将未做的策略安装记为通过。

X 对每项给 `PASS / REWORK / BLOCKED`，退回附复现、期望、实际和复跑命令。DS 修复后重跑关联项及全局关卡。缺少引擎重编不影响无需引擎变动的项目；只有 M3 被证明确需新引擎等实质依赖才阻塞对应关卡。无法静默、无法隔离或确需外部授权时，记录解除条件并继续能独立完成的部分，不反复空跑。

**结束条件**：X 推送前签收、远端 `main` 的 SHA 核对和交付清单三者齐备，才记完整交付。若 M4 或其他硬门槛仍阻塞，完成其余本地验证但不自动推送；只有另获明确的阶段交付授权，才可在清楚列明缺项的前提下交付已验收范围，不据此关闭完整目标。
