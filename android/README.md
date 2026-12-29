# 面条和糯糯 · Android 悬浮猫

[下载 APK](https://github.com/yuntaoyulong/miantiao-and-nuonuo/releases/download/v2.5.0-beta.1/PawSprint-Android.apk) · [桌面实录](https://github.com/yuntaoyulong/miantiao-and-nuonuo/releases/download/v2.5.0-beta.1/PawSprint-Android.mp4) · [测试版与文件校验值](https://github.com/yuntaoyulong/miantiao-and-nuonuo/releases/tag/v2.5.0-beta.1)

<img src="../docs/PawSprint-Android.png" width="284" alt="面条和糯糯的手机设置页，提供悬浮窗开关、大小选择和贴边选项">

## 第一次见面

支持 Android 8.0 及以上。用手机安装 APK 即可，无需电脑、Rust、Root 或无障碍服务。可以先轻点主界面上方两只猫的合照试玩。

1. 点「开启悬浮窗」，在系统设置中找到「面条和糯糯」，打开「显示在其他应用上层」。不同手机也可能叫「悬浮窗」。
2. 返回应用。若系统询问是否允许通知，可以自行选择。允许后能从通知栏直接关闭浮窗。
3. 回到桌面，拖动两只猫。开启「松手自动贴边」后，它们会滑到近侧。关闭这个选项就能停在任意位置。

| 手势 | 动作 |
| --- | --- |
| 拖动 | 跟着八个方向慢走、快跑或转身，松手后用约一秒收步 |
| 单击 | 轮换拍球、击掌、扑球、追蝴蝶和贴贴 |
| 双击 | 两只猫一起吃鲜朗，吃完互相蹭蹭 |
| 长按 | 打开喂食、玩球、睡觉、收起、关闭菜单，点外面或等待片刻收起菜单 |
| 轻点收起后的猫爪 | 展开两只猫，猫爪也可以拖动 |
| 静置 | 自动回头、伸懒腰或洗脸，休息后会睡着 |

长按选「关闭」、在应用内关闭或点通知里的「关闭悬浮窗」，都会停止服务。只想让它们少占位置时可选「收起」。

## 权限与兼容性

- 只在手动开启后运行。悬浮窗权限用于跨应用显示，特殊用途前台服务用于在切换应用后继续陪伴。锁屏时隐藏，解锁后恢复。没有申请联网、截屏、无障碍或存储权限。
- 应用只在本地保存大小、贴边偏好、停靠位置与通知询问状态。只处理小窗内的手势。菜单打开时可收到系统提供的外部点按提示，用来收起菜单。
- 有些应用会主动隐藏悬浮窗。若切换到普通桌面仍然消失，请先在应用中检查开关和系统的悬浮窗权限，再查看手机对后台运行的限制。
- 已在 Android 15 的 AOSP 模拟器验证授权、拒绝通知、双击喂食、贴边和自由拖放、收起与展开、旋转、息屏唤醒、撤销权限和三种关闭入口。其他系统及厂商真机有待验证。

## 开发与构建

Rust 导出共用图集，每行 8 帧，手机按需加载 44 行中的最多 6 行。Android 窗口、手势和动作时序使用 Java 与系统 API。构建工具不会下载依赖或创建签名密钥。

准备 Rust、JDK 17 或更高版本、Bash、zip、Android SDK Platform 36 和 Build Tools 36.0.0。按[桌面开发指南](../docs/guide.md#从源码构建)准备字体等素材依赖。在仓库根目录执行以下命令，指定自己的 SDK、可写的中间目录和仓库外的 PKCS12 密钥库。密钥别名为 pawsprint，密钥密码与库密码相同。

```bash
export ANDROID_HOME=/path/to/android-sdk
export PAWSPRINT_ANDROID_BUILD=/path/to/build-directory
export PAWSPRINT_KEYSTORE=/path/to/private/android.p12
cargo run --release --locked --bin pawsprint
bash android/test.sh
read -rsp 'Keystore password ' PAWSPRINT_KS_PASSWORD
export PAWSPRINT_KS_PASSWORD
bash android/build.sh
unset PAWSPRINT_KS_PASSWORD
python3 android/tests/check_apk.py
```

最后一项检查需要 Pillow。安装包输出为 `dist/PawSprint-Android.apk`。用同一个签名密钥发布后续更新，并递增 `AndroidManifest.xml` 中的 versionCode。自行签名的构建无法直接覆盖不同签名的安装包。
