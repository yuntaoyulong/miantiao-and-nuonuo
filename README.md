# 面条和糯糯

**面条和糯糯是天天和青青的小猫，它们非常可爱。**

面条是长毛蓝金加白，戴着一圈蓬松的白围脖，眼睛微微泛绿。旁边那只浑身纯黑的小猫叫糯糯。把它们带到桌面上，试着用鼠标画一个圈。停下来等一小会儿，它们就会凑到同一只碗边吃饭。

![面条和糯糯碰鼻、追球、吃猫粮，最后抱在一起睡觉](docs/PawSprint-together.gif)

## 带到手机上

[下载 Android 测试版 APK](https://github.com/yuntaoyulong/miantiao-and-nuonuo/releases/download/v2.5.0-beta.1/PawSprint-Android.apk) · [看 18 秒操作演示](https://github.com/yuntaoyulong/miantiao-and-nuonuo/releases/download/v2.5.0-beta.1/PawSprint-Android.mp4) · [手机安装与权限说明](android/README.md)

在 Android 8.0 及以上系统安装后，点「开启悬浮窗」，允许「面条和糯糯」显示在其他应用上层。两只猫会跟着手指跑，松手贴边。单击逗猫，双击喂食，长按可以收成一枚猫爪。手机无需安装 Rust。

## 带回桌面

[下载离线试玩页](https://github.com/yuntaoyulong/miantiao-and-nuonuo/releases/latest/download/PawSprint.html) · [全部发布文件](https://github.com/yuntaoyulong/miantiao-and-nuonuo/releases/latest) · [使用与开发指南](docs/guide.md)

下载试玩页后，用浏览器打开，在点阵区域移动鼠标。想让两只猫跟着你切换应用，就下载对应的桌面版。**安装无需 Rust。** 程序和主题在系统中使用的名字是 PawSprint。

| 下载 | 解压后怎么启动 | 适用范围 |
| --- | --- | --- |
| [Linux](https://github.com/yuntaoyulong/miantiao-and-nuonuo/releases/latest/download/PawSprint-Linux.tar.gz) | 在解压目录执行 `sh install.sh --niri 64` | 跟随版在 x86_64 的 niri 上实测，需要兼容的硬件光标。其他桌面可单用 Xcursor 主题 |
| [Windows](https://github.com/yuntaoyulong/miantiao-and-nuonuo/releases/latest/download/PawSprint-Windows.zip) | 双击 `Install.cmd` | 面向 Windows 10 和 11，使用系统 PowerShell 与 .NET |
| [macOS](https://github.com/yuntaoyulong/miantiao-and-nuonuo/releases/latest/download/PawSprint-macOS.zip) | 双击 `Live/启动.command` | 可选用 Mousecape 应用猫爪指针 |

Windows 和 macOS 已完成文件格式和模拟输入测试，仍需要真机反馈。遇到问题可以[提交 Issue](https://github.com/yuntaoyulong/miantiao-and-nuonuo/issues)，写上系统版本、桌面环境和触发动作即可。

## 陪它们玩一会儿

![左键让面条拍红球，右键让糯糯拨蓝球，滚轮控制羽毛，拖动时面条叼着球走](docs/PawSprint-click.gif)

- **左右来回两趟**，两只猫会绕着彼此跑，再拨球、击掌。
- **画一圈再停住**，顺时针和逆时针都能开饭。不用按住鼠标键。
- **快速移动再停住**，糯糯先收爪，面条慢半拍。再动一下，它们马上跟上。
- **让鼠标歇一会儿**，它们会回头、洗脸、伸懒腰或看蝴蝶。停满八秒，有时抱在一起睡，有时各自找地方趴下。

## 关于权限和素材

跟随程序在本机处理鼠标动作，不联网，不监听键盘，不把轨迹写入文件。Linux 版会尝试只读访问独立鼠标接口，并在兼容的 niri 会话中核对指针内两个像素以识别加载等状态。没有设备权限时相关动作会自动停用。[了解如何单独关闭检测、恢复原主题或卸载](docs/guide.md#linux)。

项目用 Rust 生成光标和动作图集。猫咪素材以面条和糯糯的真实照片和视频为参考，使用 AI 辅助制作。仓库保留制作动画用的透明图集，原始家庭照片和视频没有公开。

欢迎为不同桌面环境补充兼容性测试，或给两只猫设计新动作。[从源码构建](docs/guide.md#从源码构建) · [MIT 许可证](LICENSE) · [第三方声明](THIRD-PARTY-NOTICES.txt)
