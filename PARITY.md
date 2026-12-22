# macOS 与上游功能对照

以 [上游固定版本](https://github.com/BnanZ0/ok-nte/tree/9b2db22cfd4dec40b4b63f0968ecd873e27ff9f2) 的注册表为准。每行对应一个任务或界面。局部执行要求已经打开对应页面。识别、回放和队列预览均不表示能完成任务。当前没有一项通过完整的 Mac 实机端到端验收。

| 上游入口 | macOS 进展 | 仍需验证或实现 |
| --- | --- | --- |
| LauncherTask | 识别游戏入口 | 客户端启动与更新 |
| DailyRoutineTask | 10 项队列的默认值、排序、去重和互斥预览 | 导航、执行、失败恢复和汇总 |
| FishingTask | 已打开钓鱼页的单轮抛竿、咬钩、离散控条和结果识别 | 实机时延、长按模式、连续轮次、买饵和售鱼 |
| AnomalyTask | 体力预算 | 选关及通关 |
| AnomalyHunter | 体力预算和队列互斥 | 追猎和结算 |
| AnomalyPilgrimage | 队列配置 | 导航和战斗编排 |
| RhythmTask | 带时间戳的四轨离线鼓点检测 | 实时捕获、演奏和重试 |
| OwnerSelectionTask | 未移植 | 店长特供 |
| AutoHeistTask | 识别开锁、倒计时和退出页 | 路线、开锁和撤离 |
| BagelAITools | 未移植 | 呗果智能体 |
| WhirlwindTask | 未移植 | 小旋风 |
| DSDFarmTask | 识别活动和商店 | 连续挑战与结算 |
| VolleyballTask | 识别队伍和结果页 | 追球、击球和重试 |
| DartTask | 未移植 | 投掷、票数和重试 |
| TracklessRealmTask | 识别站门、导航及奖励入口 | 移动、选路、战斗和结算 |
| AutoRewindCoinTask | 未移植 | 自动回溯 |
| AutoShopExchangeTask | 未移植 | 商店兑换 |
| FishFrenzyTask | E、W、Q 优先级和重新确认画面后点击 | 进入活动、连续运行和退出 |
| CombatDetectionTestTask | 图片回放、模板报告、Lv 文字、血条与目标标记连续只读统计 | 实机命中率和不同分辨率的验证 |
| DebugCharTask | 未移植 | 角色调试 |
| DailyClaimTask | 可选单条导航、活跃任务、宝箱标记、邮件及环期一键领取 | 环期整条路径、串联三项、处理奖励弹层及入账核实 |
| GiftTask | 识别羁遇页 | 选人、礼物与赠送 |
| CoffeeTask | 识别咖啡页 | 经营和领取 |
| FountainTask | 在两个选项同时可见时选择签到 | 前往喷泉、次数复核和返回 |
| FurnitureTask | 识别房屋和锁定状态 | 房屋选择和家具操作 |
| CinemaDateTask | 队列配置 | 选人和约会 |
| StoreTask | 队列配置 | 购物逻辑 |
| AutoCombatTask | 普攻、固定轮换、单角色技能评分、冷却检测及可选中键锁敌 | 实机锁敌、转向、换人、资源、反应、角色策略和实战 |
| SoundTriggerTask | 未移植 | 游戏音频和闪避反击 |
| SkipDialogTask | 跳过当前对话或按空格推进 | 后续确认、分支和消息 |
| FastTravelTask | 选中目的地后核对地图、传送图标及文字 | 多语言配置与落地复核 |
| HeistTask | 识别开锁环境 | 触发和操作 |
| AutoLoginTask | 遇到入口停止 | 登录流程未实现 |
| DailyRoutineTab | 命令行队列预览 | 可视化编辑和持久化 |
| GiftManagerTab | 未移植 | 赠礼管理 |
| CharHubTab | 未移植 | 角色管理 |
| MidiPlayerTab | 未移植 | MIDI 播放 |

## 验收方法

更新上游时运行两个生成器，核对新增和移除的入口。覆盖测试检查每个入口在本表恰有一行。离线检查包括图像、行为差分、错误场景拒绝、重复帧和进程变化。实机另需记录客户端版本、窗口比例、前后台状态、权限、实际响应、退出与恢复、完成耗时和游戏内结果。长时间稳定性需在相同任务、资源和场景下比较原版与移植版，并记录误操作、卡死、漏识别及重试次数。
