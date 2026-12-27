# 圣山市场 · 安卓应用

一层很薄的原生外壳，加系统自带的网页内核。页面是网站 `web/` 那一份，由 `tools/build-site.mjs` 去掉网页的顶栏、页脚与菜单，换上应用的样式与脚本后装进安装包；商品、订单等数据仍从网站读。钱和钥都不经过应用：付款与签名去 Eravon 或外部钱包。

| 目录 | 里面是什么 |
|---|---|
| `app/` | 外壳（Kotlin）：各屏的叠放与滑动、底栏、返回手势、去 Eravon 与钱包、安装包下载与核对、文件、拍照、通知 |
| `site/` | 应用自己的界面层：`app.css` 样式，`pre.js` `mid.js` `post.js` `screens.js` 四段脚本，`text.js` 与 `words.json` 六种语言的文字，`wordmark.svg` 细体字标，目前没有页面用到（字形取自 Noto Sans CJK，SIL OFL 1.1，按网站的细字收细；安卓自带的中文字体没有细体） |
| `tools/` | 做页面、本机调试、版面巡查、整机验收 |

改了网站的页面或文字，重新编一次应用就跟上；`site/` 只写手机上要另摆的地方。

## 编译

要 JDK 17、Android SDK 35（build-tools 35.0.1）、Gradle 8.9 与 Node 22。

```
gradle assembleDebug                                   # 调试包：target/app/outputs/apk/debug/
AKHUZAN_KEYSTORE=<钥库> AKHUZAN_KEYSTORE_PASS=<口令> gradle assembleRelease   # 正式包
```

`version.properties` 是应用自己的版本号，每发一版 `code` 加一。

**发版钥。** 安卓只让同一把钥签的新版盖掉旧版。钥库丢了，已装的人只能先卸载再装，所以要留备份；它只证明安装包出自同一处，与任何账号和钱无关。

## 发一版

1. 编出正式包，用发版钥签好。
2. 在服务器上运行 `akhuzan-market app publish <安装包> --code <n> --name <版本>`，`n` 与版本照 `version.properties`。它算好 SHA-256、大小与地址，把安装包和 `latest.json` 放进数据目录的 `app/`，更新网站不会冲掉。没签名的、`code` 不比现有大的不收。手机应用在「帮助与关于」里据它提示更新，核对过 SHA-256 才安装；安卓手机的浏览器打开网站，页面顶上出现下载条。
3. 第一次发版时，把发版钥证书的 SHA-256 指纹写进服务器配置 `app_certs`（`["AA:BB:…"]`），网站就会给出 `/.well-known/assetlinks.json`，网页上那枚「在应用中继续」也随之出现，Eravon 签完名、付完款会直接回到应用。没配时先开在浏览器里，页面上有一枚「在应用中继续」。

## 调试与检查

```
node tools/build-site.mjs <目录>                                         # 只做页面
node tools/dev.mjs --site <目录>/site --api <服务器> --port 8781          # 电脑上打开 /__phone 看样机
node tools/tidy.mjs --site <目录>/site --bin <服务器程序> [--lang ar] [--dark]   # 版面巡查：六种语言、两种宽度
node tools/device.mjs --serial emulator-5580 --bin <服务器程序>             # 整机验收：真的触摸，Eravon 与钱包用 stand-ins/ 里的替身
node tools/device.mjs … --update <新一版的调试包>                          # 真的更新一次本应用；新包用 gradle assembleDebug -PappCode=2 -PappName=0.1.1 编
```

## 与网站约好的几处

- 应用的浏览器标识带 `AkhuzanApp/<版本>`；页面里有 `window.AkhuzanApp` 就是在应用里。
- 登录与绑定里「外部钱包」一项，应用里由 `window.AMHOOK` 接手（`site/mid.js`），去钱包自己的浏览器里打开网站的 `wallet.html`。
- 通知走 `POST /api/me/app` 与 `POST /api/app/notes`（规格 5.6.1）。
- 网页内核 90 以上可用；111 以下给 `app-old.css`。
