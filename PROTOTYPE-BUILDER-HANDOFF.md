# WITS Tools Prototype Builder 交接文档

## 1. 接手后先做什么

在 **New prototype** 的组件面板加入一个可拖放、可编辑、可保存的 **登录卡片（Sign-in card）**。把它作为一个完整的组合组件内置于 WITS，用现有的卡片、输入框、按钮样式和主题设计。保留画布的单列布局，沿用已经在 Windows 验证过的拖放实现。

这一轮要验证的是：**从打开空白画布开始，Vince 能否拖入一个组件、改几处文字，然后马上得到一张愿意截图展示的页面。** 先实现这一条流程，再用实际体验决定要不要扩充组件库、支持从链接导入组件，或增加布局能力。

## 2. 产品想做成什么

原始设想是从开源 GitHub 项目获得现成 UI，省去手写样式、搭建项目和处理依赖的时间，然后拖放组件，快速做出美观的原型。shadcn-vue 是 Vince 举的例子。核心体验是**拿到好用、样式一致的组件，放到想要的位置，改完即可演示**。

早期讨论同时涉及仓库启动、模板导入、组件导入和拖放，容易把它们当成互斥的方向。实际是同一个产品的不同部分：

| 入口或能力 | 用户得到什么 | 当前决定 |
| --- | --- | --- |
| **New prototype** | 空白画布，由用户决定放什么 | 主要创作入口，下一轮从这里做起 |
| **Open bundled sample** | WITS 随附的现成页面，可离线打开 | 保留作为演示入口。新组件稳定后，再考虑提供展示效果更好的样例 |
| **Import GitHub starter** | 从公开仓库取回一张已经定义好的页面 | 保留现有入口和公开格式，用于分享或复用页面起点 |
| **内置组件** | 打开应用就能拖入的精致组件 | 先做一个登录卡片，验证组件本身是否有用 |
| **从链接导入组件** | 用户向组件面板增加一个可以反复使用的组件 | 先用内置组件摸清显示、编辑和保存的约定，再测一项受支持的导入 |
| **选择拖放库** | 开发者实现拖放的工具 | 沿用当前 Windows 已验证的实现。遇到具体的多容器或嵌套需求再比较 |
| **运行整个 GitHub 项目** | 打开原项目的实际页面和交互 | 单独的产品实验。适合验证某个真实 demo 能否运行及开放可编辑区域 |

## 3. 当前实现和验证状态

代码基线为 `68e7eaf`，此前的导入和本地变体实现从 `05fdd8e` 开始。交接文件是本轮交付物，登录卡片仍是下一轮工作。

- **画布。** `New prototype` 已支持空白单列画布，现有块类型为 Heading、Text、Card、Button。支持从组件面板拖入、在块之间精准插入、重新排序、选中后编辑和移除，以及独立 **Preview** 模式。Button 是视觉占位。现有拖放使用 Pointer Events，带拖动预览、插入线、边缘滚动和取消处理。**Add** 和 **Move to position…** 提供键盘及点击方式。
- **离线示例。** 早期 **Import sample** 曾尝试拉取尚未发布的文件，导致测试失败。现在 **Open bundled sample** 直接用随应用打包的 fixture，已经在 Windows 验证。
- **GitHub starter。** WITS 只从公开仓库的默认分支读取 `examples/prototype-builder/wits-starter.json`。公开协议为 v1，内容是页面标题及有序卡片。安装或运行依赖由 WITS 已构建的组件承担，用户无需克隆仓库。曾用单独发布的公开测试仓库完成实际 Windows 导入。该仓库只用于最小 starter，并在同目录附有 MIT 许可。 [可用的公开测试仓库](https://github.com/Vincenthe3231/wits-prototype-starter)
- **本地保存。** 新保存使用 v2 文档，保存有序的类型化块和稳定 ID，GitHub 来源可选。旧 v1 变体、公开 starter 和内置样例打开时会把页面标题转换成 Heading，并将卡片转换成 Card，保留内容与顺序。旧文件在用户明确保存后才升级。文件写入保留原子替换，**Save as new** 生成独立副本。
- **验收记录。** Windows 实测过空画布插入、块间插入、边滚动边排序、画布外取消、键盘位置菜单、修改、删除、预览、关闭时保存、重启后复核原件和副本，以及公开 starter 和旧变体重开。两份验证变体留在本地。重启验证走的是本地存储，当时机器仍联网。上一轮生产构建通过，32 项前端测试和 19 项 Rust 测试通过。3 项 Crawler 测试因需要 Obscura 运行时被跳过。

### 接手入口

- [README.md](README.md) 和 [DESIGN.md](DESIGN.md) 是实现规范。延续共享主题、现有组件和交互规范。新增源文件及逻辑区块按 README 添加说明。
- [PrototypeBuilderPage.vue](src/pages/prototype-builder/PrototypeBuilderPage.vue) 负责入口、面板、画布和预览。 [组件目录](src/components/prototype-builder/)
- [use-prototype-builder.ts](src/composables/prototype-builder/use-prototype-builder.ts) 管理草稿和保存。 [use-prototype-drag.ts](src/composables/prototype-builder/use-prototype-drag.ts) 管理拖放。 [document.ts](src/utils/prototype-builder/document.ts) 管理块工厂、转换和操作。
- [prototype-builder.ts](src/api/prototype-builder.ts) 定义前端与 Tauri 间的数据模型。 [storage.rs](src-tauri/src/prototype_builder/storage.rs) 验证并读写本地文档。

## 4. 下一轮的最小交付

### 用户流程

1. 打开 **Prototype Builder → New prototype**。
2. 从组件面板拖入 **Sign-in card**，或者通过其 **Add** 操作插入。
3. 画布立即出现有标题、邮件和密码字段及提交按钮的卡片。用户通过 **Properties** 修改标题、字段标签和按钮文案。
4. 点击 **Preview** 检查视觉效果，保存，重新打开，确认文案和位置保留。

第一版把登录卡片当成**一个块**。整张卡片可以拖动，内部字段由组件布局决定。采用现有主题和组件做出一致的间距、字体和圆角。登录流程仅用于展示和输入体验，验收无需账户、网络请求或真实密码。

### 实现建议

- 先看当前 UI 中已经有的卡片、字段、按钮及主题能力，再补一个专用的组合组件。画布和 Preview 继续共用渲染器。编辑器里的字段与按钮要避免抢走拖拽或选中手势。
- 在现有块模型、组件面板、块工厂、属性编辑器和 Rust 持久化校验中增加这一种块。保存记录组件的可编辑数据，样式和交互由内置组件提供。v1 GitHub starter 继续走已验证的转换路径。新增 v2 块类型后，用同一版本的应用完成保存和重开验证。
- 优先覆盖从空白画布开始的路径。留一个可用的示例会方便展示，但这一轮的实际验收要亲手从空白画布拖入组件。

### 验收

- Windows 中能用拖放或 **Add** 插入卡片，并用现有工具移动和移除它。
- **Properties** 的所有新增字段都能即时更新画布。Preview 展示完成的页面，主题与整套 WITS 一致。
- 保存后重新打开，卡片的位置和所有编辑内容一致。旧变体、内置样例及已知公开 starter 回归通过。
- 让 Vince 做一次真实操作。记录从打开空白画布到产出截图的时间，以及最需要手工调整的一处。首要判断是结果能否直接拿来展示，耗时数据用于和原有工作流比较。

## 5. 做完登录卡片后怎么选方向

| 验收里遇到的主要限制 | 下一步 |
| --- | --- |
| 单个卡片很好用，但缺其他常用 UI | 补少量同风格的内置组件。按实际页面需求选择，例如状态区块、提示框或表单区块 |
| 组件够用，但经常要左右并排 | 先用一个双列 Section 做实验，明确哪些组件可以进入列、怎样定位落点、怎样用键盘移动 |
| 一张页面能做好，但无法演示完整流程 | 增加第二个屏幕及一个按钮跳转。用真实演示验证交互需要，继续保留可编辑的页面数据 |
| 想复用外部组件，而且已有清楚的组件约定 | 做一次单项导入实验。用一个公开、版本固定、经过审查的 registry item，验证它能进同一个 palette、开放指定属性、保存并重开 |
| 需求变成「我要保留原项目的实际行为」 | 用一个有明确入口的项目 demo 做隔离运行实验。例如 Tiptap starter kit 的 `demo/`，先启动并验证原有编辑行为，再考虑开放一个可编辑区域 |

**外部导入的边界。** GitHub starter 导入的是页面数据。外部组件 registry 分发的可能是 Vue 文件、样式与依赖；接手人应先明确是将受支持的 registry 元数据映射到 WITS 已有组件，还是要接入并构建外部组件源码。前一种足以先验证「贴链接后出现能拖的组件」的体验，后一种需要另做运行方式、依赖和隔离的决定。 [shadcn-vue registry item 文档](https://www.shadcn-vue.com/docs/registry/registry-item-json) · [Tiptap 示例仓库](https://github.com/syfxlin/tiptap-starter-kit)

### 什么时候值得换拖放库

登录卡片只增加一种块，现有引擎已经能处理这种落点。等双列或嵌套布局确实需要做时，用一个小实验判断库能省多少代码。试做「将 Palette 的卡片拖入空的右列」，再验收移动、边缘滚动、取消、键盘选择落点，以及在 Windows WebView2 的实际流畅度。保留文档模型与保存代码，把比较集中在拖放行为。此前没有做运行时性能基准。

| 候选库 | 适用场景及取舍 |
| --- | --- |
| `vue-draggable-plus` | 有序单列、简单多列、从 palette 复制到列表。上手快，复杂落点和无拖拽替代操作仍由 WITS 定义。 [API](https://vue-draggable-plus.pages.dev/en/api/) |
| `@dnd-kit/vue` | 首选的嵌套 HTML 布局实验候选。可自定义碰撞判定、容器接受规则和输入传感器。仍需将 drop 转成文档操作。 [Vue 文档](https://dndkit.com/vue/quickstart/) |
| `@vue-dnd-kit/core` | 拥有 Vue 原生 API、拖动预览、自动滚动和键盘支持。如果这些行为成为耗时点，值得与上一个候选做同场比较。 [项目文档](https://github.com/zizigy/vue-dnd-kit) |
| `vue-konva` | 适合未来明确要做像素坐标、叠放、缩放或旋转的自由画布。接入时要重新考虑 HTML 组件、表单控件和无障碍交互。 [Konva 性能说明](https://konvajs.org/docs/performance/All_Performance_Tips.html) |

