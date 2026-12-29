# 面条和糯糯 · 使用与开发指南

[返回首页](../README.md) · [下载与更新](https://github.com/yuntaoyulong/miantiao-and-nuonuo/releases/latest)

## 鼠标按键和滚轮

| 操作 | 反应 |
| --- | --- |
| 单击左键 | 面条拍红色毛线球 |
| 单击右键 | 糯糯拨蓝色毛线球 |
| 按下滚轮中键 | 两只猫举爪击掌 |
| 左键双击 | 两只猫一起扑球 |
| 按住左键拖动 | 面条叼球，糯糯跟上，松手结束 |
| 滚轮向上或向下 | 抬爪追羽毛或向下扑，连续滚动接着播放 |

双击判定为两次左键按下间隔不超过 320 毫秒，落点相距不超过 8 个逻辑像素。按住左键移动至少 6 个逻辑像素触发拖动。拖动过程中不识别投喂或玩球手势。以上规则仅控制猫的反应，系统点击、右键菜单、滚动及拖放按原方式工作。

普通停留约 1.5 秒后，双猫根据方向、速度、上次操作和停留次序选一段动作。它们会回头贴贴、伸懒腰后趴下、洗脸后回望，或者看蝴蝶再碰鼻。每次停留只选一次，连续停下会换动作。约 8 秒后相拥或各自蜷睡。移动、点击或滚动都会唤醒它们。

## 和两只猫玩

| 在普通指针下试试 | 两只猫会做什么 |
| --- | --- |
| 画一圈，回到起点附近停住 | 面条和糯糯凑到同一碗鲜朗猫粮前，轮流低头吃，吃完抬头舔嘴 |
| 沿水平方向左右来回两趟，停住 | 绕着彼此追两圈，再互相拨球，最后举爪击掌 |

画圈用 0.3 到 3 秒，直径至少 50 个逻辑像素，顺逆时针都可以。左右来回用 1.6 秒以内，每段至少 32 个逻辑像素。不用按键。画完停约 0.18 秒触发，再移动立即回到跟随。吃饭或玩耍会持续 4.8 秒，之后依偎、入睡。系统加载时优先显示思考。

**打开 `PawSprint.html` 可以离线试用。** 用 `PawSprint.html#click` 查看按键示范。可在点阵区试按键和手势，也可点击下方卡片重播。网页仅在点阵区内接管滚轮、右键菜单和中键默认动作，移出该区域后恢复正常。`PawSprint-click.gif` 以便于观察的速度展示各动作。点击「缓停」或用 `PawSprint.html#brake` 重播快跑后的减速、收步和站定。`PawSprint-brake.gif` 展示指针停下后直到伸懒腰的完整过程。用 `PawSprint.html#feed` 直达投喂。「动作图鉴」也保留了单独的站姿、趴下和睡眠。`PawSprint-together.gif` 并排播放四组互动。`PawSprint.gif` 通过示例轨迹驱动 Linux 版的动作代码，省去入睡前静止的 2.8 秒。

## 让双猫响应系统指针

打开 `PawSprint.html#think` 直接看思考动作。「事件图鉴」中的 26 张卡片可以固定事件，移动鼠标也能观察同一动作。按 Esc 或点「恢复跟随」退出。下方的「系统光标实测」通过 22 种 CSS 光标请求测试浏览器和系统的实际映射。`PawSprint-events.gif` 可以快速查看四种代表动作。

| 当前指针 | 面条和糯糯的反应 |
| --- | --- |
| 等待、后台加载 | 抬头、托腮、歪头，错开两拍思考，气泡中的三点依次亮起。每轮 1.2 秒，加载结束时恢复 |
| 链接、帮助、菜单 | 伸爪够链接、歪头表示疑惑、伸爪选择 |
| 文本、竖排文本、表格、手写 | 低头看字、仰身伸爪、靠近细看、用爪点地 |
| 精确选择、放大、缩小 | 伏低瞄准、凑近观察、抬头舒展 |
| 可抓取、正在拖动、复制、移动、快捷方式 | 抬爪准备、抓紧、抱住尾巴、起跳、朝目标伸爪 |
| 禁止操作 | 两只猫一起捂脸 |
| 横纵向、两种斜向调整 | 朝对应轴向伸懒腰、举爪、斜扑 |
| 向上、联系人、位置 | 举爪、歪头吐舌、抬爪指路 |

事件由应用请求的系统指针触发。网页自己画的加载图标、应用内部正在处理的任务、按快捷键复制等若未改变系统指针，就不会触发对应动作。等待时优先思考，拖放和改变大小时保持姿势。其他操作在停稳后显示，移动时保留走跑。持续静置约 8 秒后仍会入睡，加载中例外。各平台可映射的系统角色不同。

## 怎样控制它们

| 鼠标动作 | 猫咪反应 |
| --- | --- |
| 水平、竖直或斜着移动 | 朝对应的八个方向之一行走。向上时看到背影，向下时迎面跑来 |
| 加速或减速 | 约每秒 520 个逻辑像素时切到快跑。减速到更低速度才换回慢走，防止临界点反复切换 |
| 急转或反向 | 原地逐步转向，随后约 70 毫秒追上指针。小角度修正直接跟随 |
| 快跑后停住 | 保持最后的方向和迈步节奏，逐渐放慢、小跑、慢走、收爪，约 1.38 秒站稳。再移动立即响应 |
| 慢走后停住 | 用约 0.56 秒收步。一次移动合计不足 16 个逻辑像素时直接站定 |
| 停住约 1.5 秒 | 两只猫选定本次待机动作。从鼠标停下时开始计时，收步时间已包含在内 |
| 持续静置 | 8 秒后开始相拥或各自趴下，约 9 秒时蜷睡，呼吸轻轻起伏。再移动就醒来 |

粉色猫爪左上角的小爪尖是默认的点击落点。选字、调整大小和忙碌等操作仍用相应的功能指针。两只猫由独立的透明窗口绘制，点击和拖拽穿过它交给下方窗口。跟随程序关闭时保留系统指针。各平台的采样频率、转向时间和速度阈值略有差异。

## 安装和恢复

下载对应系统的压缩包，完整解压。安装无需 Rust 或 Cargo。包内另附各平台的中文说明。

### Linux

在支持可选 include 的 niri 中，进入解压目录执行 `sh install.sh --niri 64`。这会安装猫爪，开启跟随程序以及当前账户的图形会话自启动。主题安装器需要 Python 3.8 或更新版。

- 只装指针可运行 `sh install.sh`，并在桌面设置中选择 PawSprint。旧版 niri 用户用此命令原地更新，原有尺寸会保留。
- 仅安装或更新跟随程序用 `sh Live/enable.sh`。预编译版适用于 x86_64、Wayland、layer-shell、systemd 用户服务及 libdrm，已在 niri 上验证。需要现有账户能读取硬件光标平面。使用软件光标、隐藏光标或显示设备不兼容时，可能只显示系统指针。
- 在 Linux 上，按键和滚轮动画使用现有账户权限，以只读方式打开经 udev 和设备能力筛选的独立物理鼠标接口。仅接收左、右、中键及垂直滚轮，不打开键盘接口，不独占设备，不记录输入。若设备不可用或无法设置事件过滤，仍会保留移动跟随。可在 systemd 用户服务的 `[Service]` 中添加 `Environment=PAWSPRINT_BUTTONS=0`，重启服务关闭按键和滚轮反应。
- 临时隐藏双猫用 `systemctl --user stop pawsprint-live.service`，恢复用 `systemctl --user start pawsprint-live.service`。
- 仅移除跟随程序和自启动用 `sh Live/disable.sh`。完整卸载用 `sh uninstall.sh`，同时还原安装器管理的 niri 设置。

### Windows 10 / 11

把解压目录保存在固定位置，双击 `Install.cmd` 应用猫爪并启动跟随。使用系统自带的 Windows PowerShell 和 .NET。通知区域右键菜单可暂停或退出，单独启动用 `Live/Launch.cmd`。如需登录自启，双击 `Live/EnableStartup.cmd`。双击 `Uninstall.cmd` 卸载并恢复原指针。组织策略限制运行脚本时请遵循管理员要求。

### macOS

双击 `Live/启动.command` 开启双猫，点菜单栏的猫爪退出，或双击 `Live/停止.command`。要把系统指针换成猫爪，用 [Mousecape](https://github.com/alexzielenski/Mousecape/releases) 导入 `PawSprint.cape`，右键选 Apply。还原时选 Restore Defaults 或重新应用原主题。Mousecape 使用私有接口，兼容性随 macOS 版本变化。

## 可选的内嵌图片版

退出跟随程序后可单独使用图片版，鼠标图案中直接包含两只猫。操作类型由系统选择，等待和后台加载自带动画。图片版不随方向、速度和静止时间变化。请勿同时启用两套猫。

- Linux 将 `Portraits/PawSprint` 整个目录复制到 `~/.local/share/icons/PawSprint-Portraits` 并保留软链接，选择目录名对应的主题。使用独立目录，以免替换跟随版。
- Windows 从鼠标属性的「指针」页浏览 `Portraits` 里的 ANI，可选 32、48、64 或 96 像素。
- macOS 在 Mousecape 导入并应用 `PawSprint-Portraits.cape`。

## 实现与验证

Rust 将按实拍参考重建的透明素材生成为一张 8 列、44 行的运动图集、一张 8 列、26 行的事件图集，以及各平台的指针文件。每格 128 × 128 像素。运动图集的前 16 行为两种步速和八个方向，接着四行为站姿、回头、趴下和睡眠，再接着五行为碰鼻、追逐、玩球、进食和相拥睡。之后八行分别是八个方向的缓停动作，每行的末帧和对应站姿相同。末尾十一行包含七种鼠标反应、伸懒腰、洗脸、看蝴蝶和各自睡觉。粮袋由 Rust 绘制，采用[鲜朗包装的参考配色](https://www.lookingpet.com/productInfo?id=52197d3e2255aa486039182a9664bc73cdd67105)，文字和图案按光标尺寸重新设计。发布包不含原始照片和视频。

手势仅使用内存中最近约 3 秒的指针采样，停稳判定后清空。跟随程序不写入轨迹文件，不监听键盘，不联网。

- Linux 使用 Rust、Wayland 和 libdrm。跟随位置来自硬件光标平面。niri 的事件识别用 Wayland 的 wlr-screencopy 区域接口，仅在硬件指针缓冲区可能变化时和有限的重试中核对指针内部的 2 × 1 像素颜色标记。只接受 8 字节的两像素结果，在内存中匹配并清空，不读取整屏，也不保存图像。此功能要求 1:1 显示缩放、兼容的硬件指针和本主题。通过 systemd 用户服务设置环境变量 `PAWSPRINT_EVENTS=0` 后重启服务即可关闭颜色匹配并保留普通双猫跟随。Xcursor 有 26 种指针、145 个别名和六种尺寸。
- Windows 使用 C# 和系统 PowerShell，匹配标准系统光标句柄，使用 Raw Input 接收鼠标事件。四种尺寸各有 26 个 ANI，方案自动应用其中 17 种。
- macOS 使用 JXA 和 AppKit。按键以约 60 Hz 采样，过短的点击可能漏掉。全局滚轮监听不可用时保留其他动作。系统允许时比对指针图像和热点，已弃用的 NSCursor.currentSystemCursor 可能返回空值。应用自绘指针以及系统彩球可能无法识别。Mousecape 文件有 22 种指针，映射到 44 个标识，提供 1× 和 2× 图像。
- 已验证 Linux 实机显示、动作状态和三平台文件格式。Windows、macOS 的桌面显示与穿透效果仍需在对应系统上验证。重启使用旧指针缓存的应用后再查看效果。

## 从源码构建

在 x86_64 Linux 的项目根目录执行。构建需要 Rust、Cargo、libdrm 开发文件、Python 3、FFmpeg（包含 drawtext）、ffprobe、Fontconfig 和 Noto Sans CJK 字体。以下示例将编译输出放在同一目标目录，可用 CARGO_TARGET_DIR 指定其他位置。

~~~sh
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$PWD/target}"
cargo build --release --locked --manifest-path live/Cargo.toml
cargo build --release --locked --bins
PAWSPRINT_LIVE_BIN="$CARGO_TARGET_DIR/release/pawsprint-live" "$CARGO_TARGET_DIR/release/pawsprint"
python3 tools/gallery.py
sh tools/preview.sh
python3 tools/package.py
(cd dist && sha256sum -c SHA256SUMS)
~~~

构建后，打开 `dist/preview/greeting.png` 可以查看两只猫碰鼻前的原尺寸画面。面条的虹膜位置和糯糯的毛色范围标在原图坐标上。替换动作图集时，请同步检查 `src/motion/iris_solo.rs`、`iris_pair.rs` 和 `pair_mask.rs`。

测试需要 Python 的 Pillow、系统 libXcursor 和 niri。Linux 安装测试使用临时目录。

~~~sh
cargo test --release --locked --bin pawsprint
cargo test --release --locked --manifest-path live/Cargo.toml
python3 tests/live_check.py dist
python3 tests/linux_validate.py dist/Linux
python3 tests/windows_check.py dist/Windows
python3 tests/windows_check.py dist/Windows/Portraits
python3 tests/macos_check.py dist/macOS
~~~
