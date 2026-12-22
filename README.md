# NTE Mac · 0.1.0-alpha.5-dev

[ok-nte](https://github.com/BnanZ0/ok-nte) 的非官方 macOS 移植。Rust 负责识别、决策和执行边界，Objective-C 负责连接 Apple 框架。当前为实验性源码预览，**尚未在真实游戏中验证后台输入或奖励到账**。请勿无人值守运行。

## 快速开始

首次使用建议编译只读版。请在源码根目录运行以下命令。

```sh
bash tools/bundle.sh --inspect-only
open "target/NTE Mac 只读诊断.app"
```

1. 将国服《异环》切到普通窗口，保留在当前桌面，避免最小化。
2. 在只读版申请录屏权限，重开应用并选择「只读识别」。无需辅助功能。首次构建后的更新版本请使用打包脚本最后输出的实际路径。
3. 在游戏入口应当停止。进入已有角色后，手动打开探索指南的活跃度页再检查。识别到领取勾选仅说明界面出现了相应标记，奖励是否入账请在游戏内核对。

## 当前覆盖

[逐项查看全部 37 个上游入口](PARITY.md)。仅在指定页面使用对应模式。下表列出已接入的部分。

| 模式 | 可识别的内容 | 限制 |
| --- | --- | --- |
| 只读识别 | 游戏入口、探索指南、活跃奖励、领取标记、邮件、普通战斗、Boss 和目标锁定标记 | 不操作游戏 |
| 日常 | 已打开的活跃度页上的「领取」和亮色宝箱 | 不自动刷满 100，不消费体力。相同位置无变化会停止 |
| 邮件 | 已打开邮件页上的领取全部附件 | 只尝试一次，不删除邮件 |
| 战斗 | 敌方血条及玩家状态条，普攻、指定按键轮换和单角色技能冷却识别，可选自动锁敌 | 未移植角色规划器、自动走位、音频闪避、自动选关或重试 |
| 对话与地图 | 已打开的剧情跳过、对话推进或传送按钮 | 只执行一步，不自动选分支或发送消息 |
| 喷泉和环期 | 已打开页面的签到选项、带指定文字的环期一键领取 | 不选择投币，不自动确认 |
| 钓鱼 | 单轮 F 键抛竿、咬钩、A/D 控条和结果指示 | 实机速度未验证，不买饵或卖鱼 |
| 渔获大作战 | 根据可见提示选择 E、W、Q 并复查页面 | 需手动进入活动 |

没有实现 Windows 版本的完整日常队列、商店、抽卡、自动登录和音频捕获。无游戏内存读取或注入。屏幕识别可能误判，第三方自动化可能造成账号处罚，请先核对游戏规则。系统权限本身可覆盖其他应用。代码按国服客户端 com.pwrd.yh.ios 的进程号筛选游戏主窗口。输入模式必须找到唯一可见的合格窗口，事件只发给该进程。只读模式也可尝试捕获不可见窗口，返回的画面可能已过时，不能用来确认任务完成。建议 16:9、1080p 以上、默认中文布局。最小化、多窗口、UI 改版和游戏拒收事件都会影响结果。工具不调整音量。

## 实验版构建与使用

在 Apple Silicon、macOS 26.5.1 和 Rust 1.100.1 上编译测试，部署目标为 macOS 14。需 Apple SDK、Xcode 命令行工具和 Rust。无第三方 Cargo 依赖。

```sh
bash tools/bundle.sh
open "target/NTE Mac.app"
```

如需排查窗口和截图，请运行 `bash tools/bundle.sh --inspect-only`。独立的「NTE Mac 只读诊断」在编译时移除了事件发送和辅助功能申请代码。未授权录屏时也能显示游戏进程数、主窗口大小、层级和可见性。授权后可查询截图尺寸、亮度跨度、Vision 识别行数或具体失败阶段。界面不保存图像和文字。若结果标记为不可见，请切回游戏所在桌面，退出最小化或使用普通窗口模式后复查。

默认使用本机临时签名，未公证。临时签名跟随编译产物变化，系统设置中显示已打开的开关可能对应旧版本。打包脚本保留已存在的不同版本，新包路径打印到终端的最后一行。如已有专用签名身份，可通过环境变量 `NTE_SIGN_IDENTITY` 指定。请优先从目标应用自身核验权限。

首次打开缺少录屏权限时，选择申请后按系统提示授权。重开后先选择只读识别。图形界面执行模式仅在用户选择后运行，最多 30 秒，可点停止。请留在目标面板，实际结果以游戏画面为准。

命令行程序的权限可能与应用不同。默认只观察，只有显式添加 `--execute` 才尝试输入，后台还需要 `--background`。Ctrl-C 停止。

```sh
target/release/nte-mac catalog
target/release/nte-mac routine daily_anomaly_hunter -daily_claim
target/release/nte-mac features /path/to/fixture.png
target/release/nte-mac rhythm-replay 0=first.png 85=second.png
target/release/nte-mac doctor
target/release/nte-mac inspect
target/release/nte-mac replay /path/to/fixture.png
target/release/nte-mac daily
target/release/nte-mac daily --navigate
target/release/nte-mac combat --combo=aeaarq --seconds=15
target/release/nte-mac combat --combo=auto
target/release/nte-mac combat --combo=auto --lock-on
```

daily、mail、pass 可以选用 --navigate。程序先检查队伍、血量和退出图标，再尝试 F1、Esc 或 F2。每个导航步骤最多尝试一次，切页后需要重新识别。仅在明确选择带导航的模式并开启输入时执行。没有自动登录或购买。环期页出现购买文字可能触发保守停止。

使用 route-replay daily world.png guide.png activity.png 或 route-replay mail world.png menu.png inbox.png 回放已稳定的场景序列。仅检查像素和预计操作，忽略 OCR，不发送输入。回放未模拟真实客户端时延。

routine 仅预览队列。参数按顺序指定任务，前缀 - 表示关闭，未列出的项目按上游规则补入。rhythm-replay 仅读取按毫秒升序排列的演奏帧，输出可能的按键，不发送输入。features 显示各个区域的匹配位置和相关系数。

story、travel、fountain、pass、fish 和 frenzy 依次对应对话、传送、喷泉、环期、钓鱼和渔获大作战。combat 的 auto 选项比较普攻、技能和终结技的基础分数，连续两帧高亮并且未检测到冷却数字才尝试技能。技能使用后需要先熄灭两帧才重新参与判断。仅支持单角色。固定轮换中的 a 表示左键，e、q、r 对应上游默认技能、终结技和弧盘键。仅适用于相同物理键位。遇到暂停、购买提示、窗口变化或识别异常时应停止。不能保证识别所有弹窗。实机 Vision 请求失败会拒绝发送输入，离线回放允许使用像素规则。后台投递事件成功只代表已发出。

### 只读战斗诊断

在两种构建中都可以选择「战斗诊断」采样 10 秒。命令行可运行 `target/release/nte-mac combat-check --seconds=10`，支持 1 至 300 秒。诊断只需要录屏权限，不发送输入，不保存图像或识别出的文字。每轮间隔至少 250 毫秒，实际速度受截图和 Vision 耗时影响。窗口不可见、发生变化、识别到入口或采集出错时提前结束。

报告分别显示 Lv 文字、敌方血条、锁定菱形及战斗场景的命中帧数，并标出可能重复的帧。比如血条持续命中而标记为零时，需要对照游戏画面判断是否漏检。Lv 文字依赖 Apple Vision，未接入原版检测模型。

### 实验性锁敌

「只读识别」在战斗画面区分有无锁定标记。命令行 `features FILE` 或 `inspect` 显示标记中心及模板匹配分数。分数不代表成功概率。未看到标记可能是漏检。

仅「战斗 · 自动锁敌与技能（实验）」和命令行 `combat --lock-on --execute` 会尝试发送鼠标中键。请先确认中键绑定。连续两帧确认战斗、画面有变化且没有标记才尝试一次，之后两秒内必须在相邻两帧看到位置相近的标记才能攻击。丢失标记会暂停攻击，持续丢失半秒后允许再次锁敌。未确认就停止，避免反复切换。中键不会消耗连招步数。此功能未验证实战，暂不支持转向搜索或改键。

## 上游同步与测试

开发时另取 NOTICE.md 所列的上游修订，将 NTE_UPSTREAM 指向其根目录。使用 Python 3.9+、sips 和 rustfmt。

```sh
export NTE_UPSTREAM=/path/to/ok-nte
python3 tools/sync.py "$NTE_UPSTREAM"
python3 tools/catalog.py "$NTE_UPSTREAM"
git diff -- src/features.rs src/catalog.rs
cargo fmt --check
cargo test --release --locked -- --include-ignored
```

同步器读取上游 Python 的 AST、COCO 标注及面板样本，生成热键、阈值、判定区域和小型亮度特征。更新上游时需复核改动。体力差分测试仅运行已校验文件中两个经审阅的方法。回放测试读取上游 64 张面板和 4 张场景图片，图片不随仓库分发。部分图片用于提取特征，测试结果仅用于检查回归。原版依赖的 Windows 组件不会安装。

设置好 NTE_UPSTREAM 后，运行 `bash tools/verify.sh` 可检查两种构建、回放、打包签名及只读程序导入的系统函数。

## 验证范围

| 项目 | 结果 |
| --- | --- |
| 自动化测试 | 普通版和只读版均运行回放和状态测试，含 144 组体力、5,418 组控条、2,048 组队列差分，68 张上游图片、118 个标注自匹配和 10 万次交替状态测试 |
| 锁敌回放 | 3 个独立的带标记场景、4 个对照场景，另测位置变化、小地图遮罩、重复帧、丢失和超时。模板来源包含其中一个场景 |
| 离线回放 | 面板回放只读像素，场景回放尝试使用 Vision。文字停止条件另用模拟 OCR 数据验证 |
| 实机捕获 | 开发版在普通窗口失焦时捕获 1920×1249 画面，Vision 返回 9 行结果。识别行数不能衡量识别准确率 |
| 全屏与最小化 | 另一个桌面上的不可见全屏窗口曾返回 ScreenCaptureKit 错误 -3811。建议使用普通窗口 |
| 尚待实测 | 最新构建的实机识别、后台键鼠响应、实际奖励到账、实战战斗和其他屏幕比例 |

当前发布仅含源码、说明和测试。没有经过公证的安装包。

GPL-3.0，详见 [来源说明](NOTICE.md) 与 [许可证](LICENSE)。
