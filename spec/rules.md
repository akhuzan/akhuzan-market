# 我的规则 akhuzan.rules/1

每个人可以定自己怎么用这个市场：不想看到什么（筛），对卖家与代购的标准（标）。一套规则是一份小的 JSON 文档，只有设置，没有代码；可以写进一条链接分享，别人看过内容之后原样采用。规则由页面套用（`web/base.js`），服务器只负责把账号的那一套随账号的记录存好（总规范 §5.12），并检查交来的规则成不成形（`src/rules.rs`）。

规则只决定定规则的人自己看到什么。它不改目录，不影响别人，卖家无从借它改变买家看到的次序。排序是另一回事，见 [`rank.md`](rank.md)。

## 格式

```json
{
  "format": "akhuzan.rules/1",
  "name": "谨慎买家",
  "items": {
    "hideSellers": ["0x…"],
    "hideCategories": ["food", "apparel/shoes"],
    "chains": [10, 8453],
    "delivery": "physical",
    "priceMax": 100,
    "assurance": ["verifiable", "own"]
  },
  "standard": {
    "depositMin": 500,
    "completedMin": 3,
    "noDisputes": true,
    "sinceDays": 30,
    "bound": true,
    "onFail": "mark"
  },
  "agents": {
    "hide": ["0x…"],
    "depositMin": 300,
    "completedMin": 5,
    "disputesMax": 0,
    "sinceDays": 30,
    "onFail": "hide"
  }
}
```

各项都可以不写，不写就是不设这个条件。服务器不收带有不认识的项的规则，从分享链接采用时不认识的项被丢掉：无论走哪条路，规则里都放不进别的东西。

- `name`：至多 40 字。
- `items`（筛）：
  - `hideSellers`：屏蔽的店铺，至多 200 个地址。可以是卖家钥，也可以是店铺的账号：卖家钥与账号互认时，写账号就屏蔽它名下的各把卖家钥。
  - `hideCategories`：屏蔽的分类，写分类号或「分类号/小类号」，至多 100 个。
  - `chains`：只看在这几条链之一上架的商品，写链号；空表不限。
  - `delivery`：`physical`（实物）或 `digital`（数字）；空串不限。
  - `priceMax`：价格上限（USDC）；0 不限。
  - `assurance`：只看来源属于这几种的商品：`verifiable`（可核对）、`recorded`（留证）、`sourced`（代购）、`own`（自有）；空表不限。
- `standard`（标，对商品的卖家）：
  - `depositMin`：卖家在它上架的各条链上，可用押金最多的那一条不低于这个数（USDC，取自 `state.json`）。
  - `completedMin`：成交不少于几单。
  - `noDisputes`：没有争议记录。
  - `sinceDays`：开店（目录里卖家的 `since`）至今满多少天。
  - `bound`：卖家钥与一个账号互认（有店铺）。
  - `onFail`：不符合时怎么办。`mark`（默认）只在商品上写明原因；`hide` 把这位卖家的商品也筛掉。
- `agents`（代购名单的筛与标）：`hide` 是屏蔽的代购账号（至多 200 个）；`depositMin`、`completedMin`、`sinceDays` 同上，取自 `agents.json`；`disputesMax` 是争议至多几次，`-1`（默认）不限；`onFail` 同上。

数额在 0 至十亿之间，单数至多一百万，天数至多 36500。

## 套用

- **筛**在把商品交给排序之前做：首页、分类、搜索、搜索框的建议、相似商品里都不出现被筛掉的商品。直接打开商品页、店铺页或代购页仍然看得到；被屏蔽的店铺与代购的页面上写明「你屏蔽了它」，并可当场取消。
- 只要有东西被筛掉，列表上方就有一行：藏了几件、「显示全部」、「管理规则」。「显示全部」只在这个标签页里暂停规则，可随时恢复。
- **标**：设了标准后，商品卡片、商品页、店铺页与代购卡片上，符合的标「符合我的标准」，不符合的写明第一条原因（其余在悬停提示里）。
- 我的收藏、足迹、关注与订单不受规则影响。

## 存放与分享

- 没登录时规则只存在浏览器里；登录后随账号的记录存在服务器上（加密存放），各设备一致。登录时，设备上的规则只在账号还没有规则时并入。
- `PUT /api/me/rules`（请求体就是一套规则）→ `{rules}`，交回的是检查过的规范形；`DELETE /api/me/rules` 恢复默认；`GET /api/me/records` 的 `rules` 一项是账号现在的规则，没有时为 `null`。
- 分享链接是 `me.html#rules/<规则的 JSON 经 base64url 编码>`：内容在 `#` 之后，不发给服务器。打开链接的人先看到这套规则的内容（说成几句话），点「采用」才生效；采用后替换原来的过滤与卖家标准，排序方式不变。存下这条链接即是备份。
- 链接里不成形的条目被丢掉，剩下的成形才收；根本不是规则的不收。
