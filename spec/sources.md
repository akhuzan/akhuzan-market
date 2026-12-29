# 字段与链上出处

目录里的每个字段出自链上的哪条记录、怎么自己核对。合约地址与事件签名见 [market.md](market.md) 第一节与第三、四节。

核对有三种办法，由浅到深：

1. **商品页的「核对」**：浏览器直接向公共节点读链，把这件商品在所选网络上的上架记录逐项对一遍（代码在 `web/verify.js`）。
2. **`akhuzan-market verify --catalog <网址>`**：从链上把整份目录重新推导一遍，与站上发布的逐字节比对。
3. **照本档自己读**：任何能发 JSON-RPC 的工具都行。

## 商品

| 字段 | 出处 | 怎么核 |
|---|---|---|
| `phases[].listings[].tx`、`block`、`logIndex` | 公告板的 `Posted` 日志所在的交易、块、序号 | 读这笔交易的回执，找发出者为公告板、`topic0` 为 `Posted` 的那条日志 |
| `listings[].hash` | `Posted` 的 `topic3`，即上架文档字节的 SHA-256 | 取日志 `data` 里的 `document` 字节算 SHA-256 |
| `listings[].termsHash` | `Posted` 的 `topic2`；上架文档的 `terms.hash`；`terms.inline_md` 字节的 SHA-256，三者相同 | 对 `terms.inline_md` 算 SHA-256 |
| `seller` | `Posted` 的 `topic1`（发出者）；须等于条款的 `sellerKey` | 比两处 |
| `listings[].payLink` | 由链号、`hash`、`tx` 算出：`{"chainId":…,"hash":…,"tx":…,"v":"eravon.link/1"}` 的无填充 base64url | 把链接里 `e=` 后面的部分解出来比 |
| `listings[].postedAt` | `Posted` 所在块的时间 | `eth_getBlockByNumber` |
| `listings[].expiry` | 上架文档的 `order.expiry` | 读文档 |
| `listings[].fund` | 条款的 `sellerFund` | 读条款 |
| `title` | 第 1 期条款 `goods_md` 的第一行 | 读条款 |
| `description` | `goods_md` 去掉第一行、市场标记块与图片引用块后的正文 | 读条款 |
| `docs.goods.sha256` | `goods_md` 字节的 SHA-256 | 自己算 |
| `category`、`sub`、`shipFrom`、`item`、店铺的 `account`、`referrer`、`limit.max` | `goods_md` 里的 `akhuzan.market/1` 标记块 | 读条款 |
| `images[].sha256` | `goods_md` 末尾 `eravon.goods-refs/1` 块里的 `image` 行 | 从 `/img/<sha256>.jpg` 下载原图算 SHA-256 |
| `phases[].price`、`amount` | 条款的 `amount`（USDC 最小单位，6 位小数） | 读条款 |
| `phases[].deliveryWindow`、`confirmWindow`、`openWindow`、`buyerMayOpen` | 条款同名字段（秒） | 读条款 |
| `phases[].tiers[]` | 条款的 `ladder`：`buyerBps`、`feeBearer`、`note_md` | 读条款 |
| `phases[].delivery` | 条款的 `delivery_md`（全文上板）或 `deliveryHash`（只上摘要） | 全文上板时对正文算 SHA-256 |
| `phases[].stage`、期数 | 条款的 `series.stage`、`series.stages` | 读条款 |
| 候选判官里有圣山契约行会 | 条款 `guilds[].pointer` 为 `galeed:guild:<链号>:<行会地址>` | 读条款 |
| 在售 | 标准合约上没有 `Revoked(seller, termsHash)`；`order.expiry` 未到 | `eth_call` 标准合约的 `revoked(address,bytes32)` |
| `limit.opened` | 这件商品各版条款哈希名下 `Opened` 日志的条数 | 按 `topic0 = Opened`、`topic2 = 卖家钥` 取日志，数 `termsHash` 相符的 |
| `review` | 链下：`data/reviews.json` 里的审核结论 | 读该文件 |

## 店铺

| 字段 | 出处 | 怎么核 |
|---|---|---|
| `address` | 卖家钥，即 `Posted` 的发出者 | 同上 |
| `account` | 最新一版标记块里的 `account`（卖家钥单方写的） | 读条款 |
| `keys[]` | 这家店铺用过的卖家钥：在上架记录里写了这个账号、账号也确认过（解绑后照留）的，含 `address` | 前一半读条款；账号确认是链下的，按本站自述看待 |
| `since` | `keys` 名下最早一条有效上架记录所在块的时间 | 取这些钥的全部 `Posted` 日志 |
| `funds` | 各链在售版本条款的 `sellerFund` | 读条款 |
| 可用押金（`state.json`） | `min(USDC.balanceOf(金库), USDC.allowance(金库, 标准合约))` | 两次 `eth_call` |
| `completed` | `keys` 各把钥在市场商品名下 `Closed` 日志里 `terminal` 为 1（放款）、2（和解）、3（裁决）的订单数 | 取各订单实例的日志 |
| `disputes[]` | 有 `Disputed` 日志的订单及其 `Closed` 结果 | 同上 |
| 昵称、头像、简介、`sellers`（`profiles.json`） | 链下：店铺账号在本站填的资料，以及它绑定的卖家地址（卖家钥）。卖家钥写了账号、账号也确认了卖家钥，才显示为该店铺 | 不可核，按卖家自述看待 |

## 订单

| 字段 | 出处 | 怎么核 |
|---|---|---|
| `order` | 发出 `Opened` 的合约地址（订单实例） | 其运行时代码的 keccak256 须等于 `proxyCodeHash`，地址须等于由 `caseId` 推出的 CREATE2 地址 |
| `caseId`、`seller`、`buyer` | `Opened` 的 `topic1`、`topic2`、`topic3` | 读日志 |
| `amount`、`termsHash` | `Opened` 的 `data` | 读日志 |
| `status`、`events[]` | 该实例的 `DeliveryClaimed`、`Confirmed`、`Disputed`、`Settled`、`Ruled`、`Resigned`、`Lapsed`、`Refunded`、`Closed` 日志 | 按地址取实例的全部日志 |
| `outcome`、`refundBps` | `Closed(terminal, buyerPaid, …)`：结果看 `terminal`，退款比例为 `buyerPaid ÷ amount` | 读日志 |
| `deliverBy`、`confirmBy` | 实例只读视图里的判官接案时刻与交付时刻，各加条款的期限 | `eth_call` 实例的 `seatOf`、`status` |
| 评价的作者是该订单的买家 | `Opened` 日志里的买家钥，或实例 `seatOf` 所载当事人里的买家退款地址，等于评价的 `author` | `eth_getLogs`；`eth_call` 实例的 `seatOf` |

## 不在链上的

- 审核结论（`reviews.json`）与评价正文：存在本站的库里，公开发布。
- 咨询消息：加密存在本站的库里，只有会话双方与运营方能读。
- 浏览、收藏、关注、排序：只在访问者自己的浏览器里。
- 限单的上限：Eravon 不把它发上链；目录里的 `limit.max` 是卖家在标记块里的声明，已开案数才是从链上数出来的。
