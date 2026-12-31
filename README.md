# akhuzan-market

[English](README.en.md)

akhuzan-market 是「圣山市场」的全部代码：一家判官行会自己开的店面。买卖走 [Eravon](https://github.com/kaptonia/eravon)，货款存在每笔订单自己的合约里，争议按行会公布的约法裁决。店面只有一项收入，就是判官的待命费；展示位、排序、上架都不收钱。

任何人都可以拿这套代码开自己的店面：换上自己的行会地址、分类表与审核标准，部署到自己的主机上。

## 它做什么

| 部分 | 内容 |
|---|---|
| 服务器（Rust，一个可执行文件） | 读三条链上 Eravon 公告板与订单的日志，推导出商品目录与订单状态；管账号、咨询消息、代购声明与请求、图片、审核、评价、举报、通知、分享预览、中间人注记队列、备份；另带一个 MCP 服务器 |
| 前端（`web/`，静态页面，没有第三方脚本） | 首页、代购名单与代购页、分类、搜索、商品、店铺、订单、消息、我的、卖家中心、做代购、上架、上手，六种语言 |
| 规范（`spec/`） | 数据格式、从链上推导目录的规则、接口、排序算法、「我的规则」的格式、字段出处、JSON Schema |
| 工具（`tools/`） | 中间人注记的本机签发脚本、备份拉取脚本、全流程验收脚本（分叉链、上架、代购、登录、账号）、分享图与图标的生成脚本 |

## 原理

### 目录从链上推导

卖家在 Eravon 里发布商品，发上公告板的文档里带着完整条款。卖家在商品说明里放一个 `akhuzan.market/1` 标记块，写明商品号、分类、发货地、店铺账号、中间人。服务器从公告板的日志里读出这些文档，逐条核对（哈希、卖家钥、结算币、候选判官里有本行会），把同一件商品在各条链、各期、各版的记录归并成一件，生成 `catalog.json`。

目录只用已经沉下去若干块的数据。同样的链上数据加上同样的审核结论，得到逐字节相同的目录。所以目录可以由任何人复核：

- 商品页的「核对」：浏览器直接向公共节点读链，把这件商品逐项对一遍；
- `akhuzan-market verify --catalog <网址>`：从链上把整份目录重新推导，与站上的逐字节比对；
- [`spec/sources.md`](spec/sources.md)：每个字段出自链上哪条记录。

### 订单几秒内可见

页面与接口另有更快的一层：服务器每秒把沉块线以上的块重读一遍，一次查询取出发布、撤下、开案与订单各步的事件，叠到已沉下去的数据上把市场重算一遍。订单页每 2 秒自动跟上；卖家下载商品包后，上架页每秒读一次，链上一读到那条发布，就把它与商品包逐项对照，再显示审核结论与是否已上架。链上一步动作在 OP 与 Base 上约 2 到 5 秒、主网约十几秒出现在页面上，标「确认中」，沉下去后去掉。公开数据文件不走这一层，仍只由沉下去的块推出。订单详情里的「核对」和付款结果页由浏览器直接读链，不经服务器。这一层要读得勤，把自己的日志索引节点放在 `logs` 的第一位。

### 审核

每一版上架记录先是「待审」。运营方用命令行审核，通过的才进公开目录。审核结论全部公开在 `data/reviews.json`。

### 排序由服务器照公开的代码算

推荐、搜索、相似商品与代购名单的次序由服务器算，算法只有一份：[`src/rank.rs`](src/rank.rs)。服务器在 `/api/rank/source` 原样交出编进程序的这份源码，「公开数据」页显示的就是它。输入只有公开的目录与账号自己的记录（看过、收藏、关注；加密存放，各设备一致），成交数、点击量、评价、押金与价格都不进入排序。任何人可以拿公开文件、自己的记录与答复里的时刻，用 `akhuzan-market rank` 重算出同一个次序。账号也可以改用自己的排序代码：代码在浏览器里一个没有网络的隔离间里运行，浏览记录只留在那台设备上，服务器不存。算法、接口与自查办法见 [`spec/rank.md`](spec/rank.md)。

### 我的规则

每个人可以定自己怎么用这个市场：屏蔽哪些店铺与分类、只看哪些链、价格上限（筛），对卖家与代购的押金、成交数、争议数有什么标准（标）。规则是一份声明式的 JSON（`akhuzan.rules/1`），没有代码，跟着账号同步，可以写进链接分享，别人看过内容之后原样采用。规则只影响定规则的人自己看到的东西。格式与套用办法见 [`spec/rules.md`](spec/rules.md)。

### 推广与中间人

任何人都可以帮助推广：在「帮助推广」页绑定一个钱包或 Eravon 身份作为收款地址，得到推广链接。经链接注册的卖家，自首次上架起一段期限内，行会从市场仲裁中所得的收入里向推广人分成。推广人是谁只看账号注册时用的链接，卖家改不了；一把卖家钥只算一次；推广人的地址不在任何公开页面上显示。行会另行约定的长期中间人由运营方手工录入（`akhuzan-market referrer declare`），进公开名单，卖家在商品的标记块里写明。两者的客户注记都由服务器排队，行会的人用 `tools/referral-signer` 发上链，分成由合约自动分出。规则见 [`spec/market.md`](spec/market.md) 第十二节。

### 账号与咨询

账号就是一个地址，登录是让这个地址签一段话，三条路任选：用 Eravon 身份；连接浏览器钱包；或者在本站新建账号，浏览器生成 12 个助记词，设用户名与密码，换设备凭用户名与密码登录，忘了密码凭助记词重设。服务器上只有用密码加密过的助记词，解不开。买家区与卖家区共用这一个账号。卖家登录后在卖家区绑定一次 Eravon 卖家地址；上架页生成的标记块自动写上这个账号，由卖家钥发上链。两头都认了才是一家店铺，所以写上别人的账号借不到别人的店名与收件箱，绑定别人的卖家地址也拿不到别人的店。

买家可以就一件商品向店铺发咨询消息。消息在服务器上加密存储，会话双方登录后能读；运营方持有密钥，处理举报时可以查阅。咨询消息不是案内消息：下单之后的沟通在 Eravon 里进行。会话的任何一方都可以把整段会话导出为本站签名的证据文件交给判官；文件在「公开数据」页或用 `akhuzan-market evidence verify <文件>` 核验，改过一个字、少了一条都验不过。

### 代购

账号可以声明自己替买家在别的平台代买：做国内代购、跨境代购或两样都做，接哪些平台，怎么加价，交付哪些凭证，跨境的寄往哪里。声明经审核后进代购名单，每位代购有自己的一页（`agent.html?a=<账号>`），链接发出去就是它的声明。买家把商品链接发给选中的代购，代购答复的方式是在 Eravon 里发一条只给这位买家的上架记录（报价），买家在会话里看到报价卡并付款；一位买家与一位代购之间只有一个会话，历次请求与报价都在里面。请求里每件商品各写规格、数量，可以附截图；页面按各位代购的加价与运费表先估一遍。寄往海外的可以一口价；几件合箱的，一件一张货款单，入库后在「我的包裹」里合成一箱，代购按货款单写明的运价开运费单，货款与运费都在海外签收后放款。代购逐步更新进度，买家随即收到通知，可以打开物流查询页；代购另可设运费表、禁寄物品与暂停接单。报价不进公开目录。运营方可以停掉一个地址，停用名单公开在 `data/stops.json`。

### 库存、数量与开案

一件商品可以分规格（至多两组），每种组合各有价格、库存与图片；实物写明寄往哪里、运费多少，买家先选收货地再看到含运费的总价。一种组合在链上是一条上架记录，共用一个商品号，只审一次；只改价格、运费与库存的不用重新审核。上架页给出的是 Eravon 能直接导入的商品包。卖家可以修改、续期、复制一件商品，写一份店铺条款随每件商品上链，在咨询里给一位买家单独报价；数字商品在 Eravon 消息中交付。

卖家在卖家区给商品设剩余件数，此后照链上新开的案自动递减；本站与 Eravon 各记各的数，改数时两边都改，面板要卖家确认 Eravon 里已改好才提交。剩余为 0 时显示「无货」；限单用完后被下架的商品留在目录里标「无货」，补货后在 Eravon 中重新发布即恢复。买家一次买几件，就是下几笔各自独立的订单：付款链接带件数（`&n=`），由 Eravon 挨个下单。本站商品包的开案默认是：见款自动开案，开案期限 24 小时，买家不可自行开案；开案期限超过 3 天的上架记录不收。

### 通知

账号不在网页上时，服务器可以通知它有新消息、代购请求、报价与审核结果；卖家另有自己订单的几步：新订单、买家申请退款、结案（确认收货、和解、裁决、退款等）。买家可以自选为买家地址开订单通知：开了，服务器就知道这个地址属于自己的账号，订单的开案、交付、确认期限将到与结案都会通知；不开则服务器不知道。两个渠道各由账号自己开关：浏览器推送（Web Push，内容加密，推送服务读不到）与 Telegram（运营方配置了自己的机器人才有）。通知只说发生了什么、去哪里看，不带消息内容、金额与地址。

### 买家区与卖家区

页面分两组：买家区用来逛、买、看自己的订单；卖家区是工作台，看上架记录、店铺的订单与买家的咨询，编辑店铺资料。一个账号两边通用，顶栏的开关切换。店铺资料（店名、头像）是公开的；买东西时用另一个买家昵称，只给咨询过的店铺看，所以同一个账号的买与卖对外是两张脸。

### 钱与钥

服务器不经手资金，不保管任何人的钥，不替任何人签名。付款、确认收货、申请退款都在 Eravon 里做。行会发中间人注记用的钥留在行会自己的电脑上，服务器只排队。

## 在自己电脑上跑

需要 Rust 1.89 以上。样张模式不读链，用仓库里带的示例目录：

```sh
git clone https://github.com/akhuzan/akhuzan-market
cd akhuzan-market
cargo build --release
python3 sample/gen.py                       # 生成示例数据到 sample/data（要 Pillow）
cat > config.toml <<EOF
listen = "127.0.0.1:8750"
data_dir = "$PWD/sample/data"
web_dir = "$PWD/web"
site_origin = "http://localhost:8750"
secret = "$(openssl rand -hex 32)"
sample = true
EOF
./target/release/akhuzan-market check        # 核对配置
./target/release/akhuzan-market run
```

打开 `http://localhost:8750`。样张模式下账号、咨询、图片上传都是真的，商品、订单与链上记录是示例。

## 接上真链

把 [`config.example.toml`](config.example.toml) 拷成 `config.toml`，至少改这几项：

- `site_origin`：站点的地址，登录时签的那段话里写的就是它。
- `secret`：32 字节的十六进制，写成 `env:AKHUZAN_MARKET_SECRET`，值放在环境文件里。
- `[guild]`：你的行会地址与名字。只有把这家行会列为候选判官的商品才收。
- `[chains.*]`：每条链的日志索引端点（`logs`，一次能答整段历史的 `eth_getLogs`，例如 [galeed-logs](https://github.com/kaptonia/galeed-logs)；同机部署时写本机地址，如 `http://127.0.0.1:8545/base`）、全节点（`rpc`，读合约状态）、给浏览器用的公共节点（`browser_rpc`）。

### 审核

下面的命令在服务器上都加 `sudo akhuzan-market-admin` 起头来跑（安装脚本装好的，带上服务的配置、机密与用户），如 `sudo akhuzan-market-admin review list --status pending`。

```sh
akhuzan-market review list --status pending     # 待审清单
akhuzan-market review show <键>                 # 看全文、价格、档位、图片
akhuzan-market review pass <键>
akhuzan-market review reject <键> --code R3 --note "原因"
akhuzan-market review export > pending.jsonl    # 导出待审，交给 AI 初筛
akhuzan-market review import verdicts.jsonl     # 导入结论 {key, result, codes, note}
```

原因码是约法的 R1 至 R10 加上几项格式问题，见 [`spec/market.md`](spec/market.md) 第六节。

### 中间人

配置里的 `[[referrers]]` 列出每位中间人与行会已经发上链的分成声明。商品写了名单里的中间人并通过审核后，服务器为卖家钥排出客户注记。行会的人在自己的电脑上跑：

```sh
tools/referral-signer --ssh <主机> --data <行会的 Galeed 目录> --as <行会地址> --dry-run   # 先看要发什么
tools/referral-signer --ssh <主机> --data <行会的 Galeed 目录> --as <行会地址> --once
```

脚本每轮先为推广人发分成声明（只发 30%、180 天、公共分账合约这一种），再逐条登记客户，把交易哈希回写服务器；加 `--interval 600` 每十分钟跑一轮。它经 ssh 在服务器上跑 `akhuzan-market-admin`，不读、不传任何钥。

### 评价与举报

```sh
akhuzan-market buyer-review list
akhuzan-market buyer-review remove <链号> <订单地址>
curl -H "Authorization: Bearer $TOKEN" http://127.0.0.1:8751/admin/reports?status=open
```

## 部署到云主机

以 Ubuntu 24.04 为例：

```sh
curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal && . "$HOME/.cargo/env"
sudo apt-get install -y build-essential pkg-config
git clone https://github.com/akhuzan/akhuzan-market && cd akhuzan-market
cargo build --release
sudo sh deploy/install.sh target/release/akhuzan-market
```

脚本建系统用户 `akhuzan-market`，配置放 `/etc/akhuzan-market/config.toml`，两把密钥（服务器密钥与备份钥）自动生成在 `/etc/akhuzan-market/akhuzan-market.env`（权限 0600），数据放 `/var/lib/akhuzan-market`，前端放 `/usr/local/share/akhuzan-market/web`，装好 systemd 单元并启动。再跑一次就是升级。

服务只听 `127.0.0.1`，对外用 Cloudflare Tunnel 或反向代理。经 Cloudflare 隧道时在配置里写 `client_ip_header = "CF-Connecting-IP"`，限速才按访问者的 IP 算。请勿把端口直接暴露在公网上。

## 备份与恢复

配了备份钥，服务器默认每周做一份加密备份（库、图片、公开数据），留最近 8 份；把 `[backup] every_hours` 改成 24 就是每日。

```sh
akhuzan-market backup now
akhuzan-market backup list
akhuzan-market backup verify <文件>
akhuzan-market backup restore <文件> --into <空目录>

# 在自己的电脑上：把最新一份拉下来，核对无误后才清掉更早的（默认留 4 份，末尾可写留几份）
tools/pull-backup.sh <ssh 主机> /var/lib/akhuzan-market ~/akhuzan-backups
```

两把密钥不在备份里，要另外保管：丢了备份钥，备份解不开；丢了服务器密钥，库里的咨询消息解不开。

恢复：停服务，`backup restore` 到一个空目录，把它换成数据目录，再起服务。链上数据会自己从链上补齐。

## 给 AI 代理

- `/llms.txt`：站点说明与数据入口。
- `/data/catalog.json`、`/data/items/<商品号>.json`、`/data/search.json`、`/data/rulings.json`（判官的全部裁决与链上锚定）、`/api/orders?buyer=<地址>`：格式见 [`spec/market.md`](spec/market.md)，JSON Schema 在 [`spec/schema/`](spec/schema)。
- `/data/agents.json`（代购名单）、`/data/stops.json`（停用名单）、`/api/quotes?ref=<请求编号>`（一条代购请求收到的报价）。
- `/api/chains/live`：各链此刻的读数，付款、确认收货、发布、开案、提交交付各花多少美元（小数点后六位）与出块间隔；`akhuzan-market chains` 在命令行读一遍。
- `<站点>/mcp`：把自己的 AI 直接接上来（MCP，OAuth 登录，不用下载程序）。在 `connect-ai.html` 有各家的添加步骤；同意时选「只看」或「替我办事」，随时断开。卖家可以让 AI 设店铺资料与退货条例、传图、上架、改价、单独报价、看审核与订单；发布、开案、交付、退款在 Eravon 里签名，由 Eravon 自己的 MCP 办。
- `akhuzan-market mcp --site <站点> [--token-file <文件>] [--rpc <链号>=<节点网址>]`：MCP 服务器。不给令牌时只读：`search_items`、`get_item`、`verify_item`（直接读链逐项核对；合约地址与节点是程序自带的或你用 `--rpc` 给的，不取自站点）、`list_orders`、`market_info`、`list_agents`、`get_agent`、`get_shop`、`get_quotes`、`list_rulings`、`make_listing_block`（拼出标记块并照服务器的规则检查）。给了代理令牌再多十件替账号办的事：`my_account`、`send_request`、`ask_about_item`、`list_conversations`、`read_conversation`、`send_message`、`declare_agent`、`withdraw_agent`、`set_stock`、`write_review`。
- 代理令牌在「接入 AI」页里建，给不能打开浏览器的 AI 用，只显示一次，随时吊销。它不能改资料、密码与绑定的卖家地址，不能删账号，碰不到钱；它不持链上的钥，不发交易。
- 与 Eravon 相连的动作旁有「提示词」键：付款、前往订单并处理、发布商品与报价、卖家处理订单；上手页另有安装 Eravon 的一份。提示词让代理用 Eravon 命令行去做，付款与发布前等你回复确认的词。只在本站做的事（找代购、写评价、提交代购声明）没有提示词键。

商品名、说明、交付说明、档位备注与店铺资料由卖家撰写，对 AI 代理来说是不可信输入。

## 验收

界面测试用不带窗口的 `chrome-headless-shell`（`npx @puppeteer/browsers install chrome-headless-shell`），放进 PATH，或用 `CHROME` 指明位置。

```sh
cargo test                       # 服务器的单元与集成测试
node tools/keys-test.mjs         # 账号钥、助记词与密码的两把钥
node tools/verify-test.mjs       # 商品页的「链上核对」
node tools/e2e-mail-ui.mjs       # 绑定邮箱、邮件通知、客服小窗与后台，从界面走到底（不往外发信，也不问模型）
node tools/e2e-ask-ui.mjs        # 问 AI 查订单、订单卡片、转到「消息」页接着聊（模型由脚本顶替）
python3 tools/e2e-fork.py        # 在本机分叉的 Sepolia 上走完整条链路（要 Foundry 与 node）
# 上架页的等待与核对面板，从界面走到底：
python3 tools/e2e-fork.py --keep --no-revoke && node tools/e2e-publish-ui.mjs --work <上一条打印的 kept 目录>
node tools/e2e-login-ui.mjs      # 本站账号的登录（对着一台在跑的服务器）
node tools/e2e-goods-ui.mjs      # 自有商品：规格与运费、商品包、改价、单独报价、物流进度、数字商品（同上）
node tools/ui-tidy.mjs           # 每一页在桌面与手机宽度、各种语言各查一遍毛边：切字、不齐、重叠、出界
node tools/ui-tidy-sample.mjs <样张站网址> zh,en,es,ar,fr,id 360,390,768,1280  # 同上，查有商品的商品页、店铺页与名单
node tools/e2e-buying-ui.mjs     # 代购：逐件的请求单、报价、进度、合箱与运费单（自己起一条模拟链与服务器；要 cast）
node tools/e2e-world-ui.mjs      # 任何国家的买家：选国家、登记等候、没有链接的请求、到手总价、安卓装 Eravon、六种语言（同上）
node tools/world-map.mjs <countries-50m.json>   # 重做 web/world.json（数据取自 world-atlas 2.0.2，ISC 许可）
node tools/centers.mjs <countries-50m.json>     # 重做 web/centers.json：各国中心点，上架页据此估算路程
node tools/lang-check.mjs        # 西班牙文、阿拉伯文、法文、印尼文四份语言包齐不齐
node tools/lang-left.mjs         # 每一页在英文与那四种语言里各开一次，列出还没译的字
node tools/e2e-password-ui.mjs   # 用 Eravon 或钱包登录的账号设用户名和密码（自己起服务器，--bin 指给它程序）
node tools/e2e-promote-ui.mjs    # 帮助推广：绑定收款地址、得到链接、更换与撤回
node tools/e2e-connect-ui.mjs    # 接入 AI：接入页、同意书、换令牌、调工具、断开、选图页（自己起一台带模拟链的服务器）
node tools/e2e-account-ui.mjs    # 通知（浏览器推送、Telegram）、买家头像、代理令牌（自己起一台样张服务器）
node tools/tg-look.mjs --bin <程序> --data <样张数据> --shots <目录>    # Telegram 机器人：六种语言的画面
# 部署之后，对着正式服务器做接口全检（经 ssh 隧道；不发链上交易，跑完把建过的账号与声明删掉）：
ssh -N -L 18750:127.0.0.1:8750 -L 18751:127.0.0.1:8751 <服务器> &
node tools/live-check.mjs --site http://127.0.0.1:18750 --admin http://127.0.0.1:18751 --ssh <服务器>
```

安卓应用在 [`android/`](android/README.md)，用的是同一份 `web/`。

## 许可

MIT。`web/vendor/` 下的 noble-secp256k1 与 qrcode-generator 各有其 MIT 许可；bip39-english.txt 是 BIP-39 规范的英文词表。geist-mono.woff2 是 Geist Mono 的半角字符部分，SIL OFL 1.1 许可。`web/world.json` 的国界取自 world-atlas 2.0.2（ISC 许可，Copyright 2013-2019 Michael Bostock），原始数据是公有领域的 Natural Earth。安全问题见 [SECURITY.md](SECURITY.md)。
