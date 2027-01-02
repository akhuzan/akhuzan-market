//! Fixed facts of Eravon and of the market (spec §一, §八): contract addresses, event
//! topics, the chains the market knows by default, and the category table.

use crate::crypto::hex_encode;
use crate::eth::keccak256;

/// Eravon's contracts, at the same address on every chain. The market follows one generation of
/// them, the one Eravon opens new orders on (the market supports 0.1.7 and later): changing `BOARD` or `LOGIC` makes
/// every database drop what it read under the earlier one and read the chains afresh (`db`).
pub const BOARD: &str = "0x62d4040839c4d4b9480f0fb60028b257acef6420";
pub const LOGIC: &str = "0xaabe2b547b555d08c26ad09cec4d9436bd5c2f80";
pub const VERIFIER: &str = "0x86e73507bb79c888c968fe7ef733688957af18af";
pub const REGISTRY: &str = "0x5da2894fc5260832330305f50f948401b3c904d8";
pub const DEPLOYER: &str = "0x4e59b44847b379578588920ca78fbf26c0b4956c";
/// keccak256 of an order instance's runtime code.
pub const PROXY_CODE_HASH: &str = "0x231091139f91a9d0914d6e477cb7b93aaac3dc3bbffd0cf452fe6f1fd0cf5519";

pub const GUILD_ADDRESS: &str = "0x86d87a330940576b3d33e09add32542412b45931";
pub const GUILD_NAME: &str = "圣山契约行会";
pub const GUILD_NAME_EN: &str = "The Akhuzan Covenant Guild";
pub const GUILD_RULINGS_URL: &str = "https://akhuzan.xyz/rulings.html";

/// The settlement token's decimals (USDC on every chain).
pub const DECIMALS: usize = 6;
pub const CURRENCY: &str = "USDC";

/// What the market knows about a chain without being told: USDC, the block the
/// logic was deployed at (the board is older and is read from there on too), its price feed, and how soon its blocks are settled.
pub struct KnownChain {
    pub id: u64,
    pub usdc: &'static str,
    pub board_from: u64,
    pub logic_from: u64,
    /// The chain's Chainlink ETH/USD aggregator, for turning fees into dollars (spec §5.11).
    pub eth_usd: &'static str,
    /// An OP Stack chain: its fees carry a part for data posted to Ethereum.
    pub op_stack: bool,
    /// Blocks below the latest taken as settled: the fewest that keep the record right.
    /// Where proposers compete (Ethereum), two: a block with two on top outlasts the
    /// one-block reorganisations that are the ordinary kind. Where one sequencer orders the
    /// blocks (OP Stack), about six seconds' worth, so every node has the block. A deeper
    /// reorganisation heals by the indexer's re-reading of its last 64 blocks.
    pub confirmations: u64,
    /// Seconds between readings of the settled blocks: about one block where blocks are
    /// slow (half of Ethereum's twelve seconds), two seconds where they are fast.
    pub poll_secs: u64,
}

pub const KNOWN_CHAINS: [KnownChain; 6] = [
    KnownChain {
        id: 1,
        usdc: "0xa0b86991c6218b36c1d19d4a2e9eb0ce3606eb48",
        board_from: 26_717_660,
        logic_from: 26_717_660,
        eth_usd: "0x5f4ec3df9cbd43714fe2740f5e3616155c5b8419",
        op_stack: false,
        confirmations: 2,
        poll_secs: 6,
    },
    KnownChain {
        id: 10,
        usdc: "0x0b2c639c533813f4aa9d7837caf62653d097ff85",
        board_from: 161_363_659,
        logic_from: 161_363_659,
        eth_usd: "0x13e3ee699d1909e989722e753853ae30b17e08c5",
        op_stack: true,
        confirmations: 3,
        poll_secs: 2,
    },
    KnownChain {
        id: 8453,
        usdc: "0x833589fcd6edb6e08f4c7c32d4f71b54bda02913",
        board_from: 75_678_669,
        logic_from: 75_678_669,
        eth_usd: "0x71041dddad3595f9ced3dccfbe3d1f4b0a16bb70",
        op_stack: true,
        confirmations: 30,
        poll_secs: 2,
    },
    KnownChain {
        id: 11_155_111,
        usdc: "0x1c7d4b196cb0c7b01d743fbc6116a902379c7238",
        board_from: 12_419_355,
        logic_from: 12_419_355,
        eth_usd: "0x694aa1769357215de4fac081bf1f309adc325306",
        op_stack: false,
        confirmations: 2,
        poll_secs: 6,
    },
    KnownChain {
        id: 11_155_420,
        usdc: "0x5fd84259d66cd46123540766be93dfe6d43130d7",
        board_from: 53_261_611,
        logic_from: 53_261_611,
        eth_usd: "0x61ec26aa57019c486b10502285c5a3d4a4750ad7",
        op_stack: true,
        confirmations: 3,
        poll_secs: 2,
    },
    KnownChain {
        id: 84_532,
        usdc: "0x036cbd53842c5426634e7929541ec2318f3dcf7e",
        board_from: 77_019_497,
        logic_from: 77_019_497,
        eth_usd: "0x4adc67696ba383f43dd60a9e78f2c97fbbfc7cb1",
        op_stack: true,
        confirmations: 30,
        poll_secs: 2,
    },
];

/// The test networks a rehearsal may read; it refuses to start beside any other chain.
pub const TEST_CHAIN_IDS: [u64; 3] = [11_155_111, 11_155_420, 84_532];

/// Chains whose records are real money: the test admission can never be on beside them.
/// The settling depth of a chain the market does not know, unless the config gives one.
pub const CONFIRMATIONS_DEFAULT: u64 = 12;
/// How often such a chain's settled blocks are read, in seconds.
pub const POLL_SECS_DEFAULT: u64 = 15;

pub const PRODUCTION_CHAIN_IDS: [u64; 3] = [1, 10, 8453];

pub fn known_chain(id: u64) -> Option<&'static KnownChain> {
    KNOWN_CHAINS.iter().find(|c| c.id == id)
}

/// `0x` + keccak256 of an event signature: the log's topic0.
pub fn topic(signature: &str) -> String {
    format!("0x{}", hex_encode(&keccak256(signature.as_bytes())))
}

/// The first four bytes of keccak256 of a function signature, as `0x` + 8 hex digits.
pub fn selector(signature: &str) -> String {
    format!("0x{}", hex_encode(&keccak256(signature.as_bytes())[..4]))
}

/// A document published on Galeed's registry.
pub const SIG_PUBLISHED: &str = "Published(address,bytes32,bytes)";
/// What the site offers whoever brings a seller (spec §十二): this share of what the judge earns,
/// for this many days.
pub const PROMO_BPS: u32 = 3000;
pub const PROMO_DAYS: u32 = 180;
pub const SIG_POSTED: &str = "Posted(address,bytes32,bytes32,bytes)";
pub const SIG_REVOKED: &str = "Revoked(address,bytes32)";
/// An order's money going back to its buyer; cause 2 and 4 without a case having opened.
pub const SIG_REFUNDED: &str = "Refunded(uint8)";
pub const SIG_TRANSFER: &str = "Transfer(address,address,uint256)";
pub const SIG_OPENED: &str = "Opened(bytes32,address,address,address,uint256,bytes32)";

/// The instance events an order's history is read from (Eravon.sol and IGaleedVenue.sol).
/// A judge is asked to take the case: drawn or named.
pub const SEATED: &str = "Seated(address,bytes32,uint64)";

pub const INSTANCE_EVENTS: [&str; 10] = [
    "DeliveryClaimed(bytes32)",
    "Confirmed()",
    "Disputed()",
    "Settled(uint16)",
    "Ruled(uint64,bytes32)",
    "Resigned(bytes32,uint8)",
    "Lapsed(uint16)",
    "Refunded(uint8)",
    "Closed(uint8,uint256,uint256,uint256,uint256)",
    SEATED,
];

/// The fence that opens the market block in a goods text (spec §二).
pub const MARKET_FENCE: &str = "```akhuzan.market/1";

/// A main category: id, Chinese and English names, and its subcategories.
pub struct Category {
    pub id: &'static str,
    pub zh: &'static str,
    pub en: &'static str,
    pub subs: &'static [(&'static str, &'static str, &'static str)],
}

/// Spec §八, in its order.
pub const CATEGORIES: [Category; 9] = [
    Category {
        id: "electronics",
        zh: "手机数码",
        en: "Phones and electronics",
        subs: &[
            ("phones", "手机平板与配件", "Phones, tablets and accessories"),
            ("computers", "电脑与配件", "Computers and accessories"),
            ("audio", "耳机音频", "Audio"),
            ("camera", "相机影像", "Cameras"),
            ("wearables", "智能穿戴", "Wearables"),
            ("gaming", "游戏机", "Game consoles"),
        ],
    },
    Category {
        id: "home",
        zh: "家电家居",
        en: "Home and appliances",
        subs: &[
            ("appliances", "小家电", "Small appliances"),
            ("smarthome", "智能家居", "Smart home"),
            ("tableware", "厨具餐具", "Kitchen and tableware"),
            ("daily", "家纺日用", "Household goods"),
            ("lighting", "灯具", "Lighting"),
        ],
    },
    Category {
        id: "food",
        zh: "食品",
        en: "Food",
        subs: &[
            ("snacks", "零食", "Snacks"),
            ("tea", "茶叶", "Tea"),
            ("drinks", "咖啡冲饮", "Coffee and drinks"),
            ("pantry", "粮油干货", "Pantry staples"),
            ("produce", "土特产", "Local produce"),
        ],
    },
    Category {
        id: "beauty",
        zh: "美妆个护",
        en: "Beauty",
        subs: &[
            ("skincare", "护肤", "Skincare"),
            ("makeup", "彩妆", "Makeup"),
            ("perfume", "香水", "Perfume"),
            ("care", "个护", "Personal care"),
        ],
    },
    Category {
        id: "apparel",
        zh: "服饰鞋包",
        en: "Clothing and bags",
        subs: &[
            ("clothing", "服装", "Clothing"),
            ("shoes", "鞋", "Shoes"),
            ("bags", "包袋", "Bags"),
            ("accessories", "配饰", "Accessories"),
        ],
    },
    Category {
        id: "outdoor",
        zh: "运动户外",
        en: "Sports and outdoors",
        subs: &[
            ("gear", "户外装备", "Outdoor gear"),
            ("fitness", "运动器材", "Sports equipment"),
            ("cycling", "骑行", "Cycling"),
        ],
    },
    Category {
        id: "books",
        zh: "图书文创",
        en: "Books and hobbies",
        subs: &[
            ("book", "图书", "Books"),
            ("stationery", "文具", "Stationery"),
            ("toys", "潮玩手办", "Toys and figures"),
        ],
    },
    Category {
        id: "digital",
        zh: "数字商品",
        en: "Digital goods",
        subs: &[
            ("software", "软件与工具", "Software and tools"),
            ("templates", "模板与素材", "Templates and assets"),
            ("courses", "电子书与课程", "E-books and courses"),
        ],
    },
    Category {
        id: "services",
        zh: "服务",
        en: "Services",
        subs: &[
            ("dev", "开发", "Development"),
            ("design", "设计", "Design"),
            ("writing", "翻译写作", "Translation and writing"),
            ("consulting", "咨询", "Consulting"),
            ("handmade", "手作定制", "Made to order"),
            ("shipping", "国际寄送", "International shipping"),
        ],
    },
];

/// A platform a seller buys from on a buyer's behalf (spec §二): id, names, the host suffixes a
/// link to it carries, and whether its sellers are shops that can issue an invoice.
pub struct Platform {
    pub id: &'static str,
    pub zh: &'static str,
    pub en: &'static str,
    pub hosts: &'static [&'static str],
    pub shops: bool,
}

/// In matching order: a more specific host before the one it ends with. `other` matches any
/// host and stays last.
pub const PLATFORMS: [Platform; 17] = [
    Platform {
        id: "xianyu",
        zh: "闲鱼",
        en: "Xianyu",
        hosts: &["goofish.com", "2.taobao.com"],
        shops: false,
    },
    Platform {
        id: "jd",
        zh: "京东",
        en: "JD.com",
        hosts: &["jd.com", "jd.hk", "3.cn"],
        shops: true,
    },
    Platform {
        id: "tmall",
        zh: "天猫",
        en: "Tmall",
        hosts: &["tmall.com", "tmall.hk"],
        shops: true,
    },
    Platform {
        id: "taobao",
        zh: "淘宝",
        en: "Taobao",
        hosts: &["taobao.com", "tb.cn"],
        shops: true,
    },
    Platform {
        id: "pdd",
        zh: "拼多多",
        en: "Pinduoduo",
        hosts: &["pinduoduo.com", "yangkeduo.com"],
        shops: true,
    },
    Platform {
        id: "douyin",
        zh: "抖音商城",
        en: "Douyin",
        hosts: &["douyin.com", "jinritemai.com", "iesdouyin.com"],
        shops: true,
    },
    Platform {
        id: "kuaishou",
        zh: "快手小店",
        en: "Kuaishou",
        hosts: &["kuaishou.com", "kwaixiaodian.com"],
        shops: true,
    },
    Platform {
        id: "xiaohongshu",
        zh: "小红书",
        en: "Xiaohongshu",
        hosts: &["xiaohongshu.com", "xhslink.com"],
        shops: true,
    },
    Platform {
        id: "weidian",
        zh: "微店",
        en: "Weidian",
        hosts: &["weidian.com", "koudai.com"],
        shops: false,
    },
    Platform {
        id: "dewu",
        zh: "得物",
        en: "Dewu",
        hosts: &["dewu.com", "poizon.com"],
        shops: true,
    },
    Platform {
        id: "vip",
        zh: "唯品会",
        en: "Vipshop",
        hosts: &["vip.com"],
        shops: true,
    },
    Platform {
        id: "suning",
        zh: "苏宁易购",
        en: "Suning",
        hosts: &["suning.com"],
        shops: true,
    },
    Platform {
        id: "dangdang",
        zh: "当当",
        en: "Dangdang",
        hosts: &["dangdang.com"],
        shops: true,
    },
    Platform {
        id: "1688",
        zh: "1688",
        en: "1688",
        hosts: &["1688.com"],
        shops: true,
    },
    Platform {
        id: "zhuanzhuan",
        zh: "转转",
        en: "Zhuanzhuan",
        hosts: &["zhuanzhuan.com"],
        shops: false,
    },
    Platform {
        id: "kongfz",
        zh: "孔夫子旧书网",
        en: "Kongfz",
        hosts: &["kongfz.com"],
        shops: false,
    },
    Platform {
        id: "other",
        zh: "其他平台",
        en: "Other",
        hosts: &[],
        shops: false,
    },
];

/// What a seller can promise to hand over with a purchase made elsewhere (spec §二).
pub const PROOFS: [&str; 4] = ["waybill", "invoice", "serial", "record"];

/// The links one quote may carry: an agent's order for several links at once (spec §二).
pub const SOURCES_MAX: usize = 10;

/// What a quote sent abroad covers (spec §二): goods and freight at one price, the goods
/// alone up to the agent's warehouse, or the freight alone once they are packed and weighed.
pub const STAGES: [&str; 3] = ["all", "goods", "freight"];

/// Days of free storage a goods quote sent abroad promises, at least and at most.
pub const STORAGE_MIN: u32 = 7;
pub const STORAGE_MAX: u32 = 365;

/// How a buying agent sends abroad (spec §5.4): postal parcels and EMS, express couriers,
/// dedicated lines and consolidators.
pub const CHANNELS: [&str; 3] = ["post", "express", "line"];

/// Longest opening window a listing may set (spec §3.1 rule 5), in seconds: three days.
pub const OPEN_WINDOW_MAX: u64 = 3 * 86_400;
/// The opening window the market's own package sets: one day.
pub const OPEN_WINDOW_DEFAULT: u64 = 86_400;
/// Most pieces of stock a seller may set for an item.
pub const STOCK_MAX: u64 = 100_000;

/// The province-level divisions of mainland China, by their ISO 3166-2 code after `CN-`.
pub const PROVINCES: [&str; 31] = [
    "BJ", "TJ", "HE", "SX", "NM", "LN", "JL", "HL", "SH", "JS", "ZJ", "AH", "FJ", "JX", "SD", "HA", "HB", "HN", "GD", "GX", "HI", "CQ", "SC", "GZ", "YN", "XZ",
    "SN", "GS", "QH", "NX", "XJ",
];

/// Where goods are sent from: a country or region (two upper-case letters of ISO 3166-1), or
/// a province of mainland China (`CN-` and its ISO 3166-2 code).
pub fn place_ok(s: &str) -> bool {
    match s.strip_prefix("CN-") {
        Some(p) => PROVINCES.contains(&p),
        None => s.len() == 2 && s.bytes().all(|b| b.is_ascii_uppercase()) && !BARRED.contains(&s),
    }
}

/// Countries under a comprehensive embargo of the United States or the European Union: Cuba,
/// Iran and North Korea. The guild's judges take no case there (covenant R8), so nothing is
/// listed from or to them.
pub const BARRED: [&str; 3] = ["CU", "IR", "KP"];

/// Where an account's user is: a country or region of ISO 3166-1, CN included; empty for unsaid.
pub fn home_ok(s: &str) -> bool {
    s.is_empty() || s == "CN" || country_ok(s)
}

/// The languages the site is written in. The shop side is in the first two; the pages a buyer
/// reads are in all of them.
pub const LANGS: [&str; 6] = ["zh", "en", "es", "ar", "fr", "id"];

/// One of `LANGS`; the first when none is named.
pub fn lang_of(s: &str) -> Option<&'static str> {
    LANGS.iter().find(|l| **l == if s.is_empty() { "zh" } else { s }).copied()
}

/// Where a page of the site is in a language: the Chinese ones at the root.
pub fn page_in(lang: &str, page: &str) -> String {
    match lang {
        "zh" => format!("/{page}"),
        l => format!("/{l}/{page}"),
    }
}

/// A destination abroad: two upper-case letters of ISO 3166-1, other than CN and `BARRED`.
pub fn country_ok(s: &str) -> bool {
    s.len() == 2 && s.bytes().all(|b| b.is_ascii_uppercase()) && s != "CN" && !BARRED.contains(&s)
}

/// The host of an http(s) link, lower case, without port; None when it is no such link.
pub fn link_host(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next()?.rsplit('@').next()?.split(':').next()?.to_ascii_lowercase();
    let ok = host.contains('.') && !host.starts_with('.') && !host.ends_with('.') && host.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-');
    ok.then_some(host)
}

/// The platform a link belongs to: the first whose host suffix it carries, else `other`.
pub fn platform_of(url: &str) -> Option<&'static Platform> {
    let host = link_host(url)?;
    PLATFORMS
        .iter()
        .find(|p| p.hosts.iter().any(|h| host == *h || host.ends_with(&format!(".{h}"))))
        .or(PLATFORMS.last())
}

/// `main/sub` is in the table.
pub fn category_ok(main: &str, sub: &str) -> bool {
    CATEGORIES.iter().any(|c| c.id == main && c.subs.iter().any(|s| s.0 == sub))
}

/// Review codes the operator and the machine use (spec §六).
/// The largest cap a buying agent may declare on one order, in yuan (spec §5.4).
pub const AGENT_CAP_MAX: u32 = 9_999_999;

/// `M-PAUSED`: a category the site does not take for now (legal.html#paused), apart from the
/// covenant's own ten.
pub const MACHINE_CODES: [&str; 9] = [
    "M-BLOCK",
    "M-CATEGORY",
    "M-GUILD",
    "M-IMAGE",
    "M-TOKEN",
    "M-TEXT",
    "M-MISMATCH",
    "M-PAUSED",
    "M-OTHER",
];

pub fn review_code_ok(code: &str) -> bool {
    if MACHINE_CODES.contains(&code) {
        return true;
    }
    code.strip_prefix('R')
        .and_then(|n| n.parse::<u8>().ok())
        .is_some_and(|n| (1..=10).contains(&n) && code == format!("R{n}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spec_topics() {
        assert_eq!(topic(SIG_POSTED), "0xca08031897382908b25024f5c37159ed851efd7da524f9c97c2c18aded6a0c50");
        assert_eq!(topic(SIG_REVOKED), "0x6e70be4be1a4aebd688b5523bd8b6278acac3963d71ebf2bd5ea50757047664b");
        assert_eq!(topic(SIG_OPENED), "0x134d4fbd3d49f10c4ceaf0151ac322e34cf9bbb86390fba208bb02246c3022d7");
    }

    #[test]
    fn codes_and_categories() {
        assert!(review_code_ok("R1") && review_code_ok("R10") && review_code_ok("M-OTHER") && review_code_ok("M-PAUSED"));
        assert!(!review_code_ok("R0") && !review_code_ok("R11") && !review_code_ok("R01") && !review_code_ok("M-X"));
        assert!(category_ok("services", "handmade") && !category_ok("services", "audio") && !category_ok("x", "y"));
        assert_eq!(platform_of("https://item.jd.com/100.html").map(|p| p.id), Some("jd"));
        assert_eq!(platform_of("https://www.goofish.com/item?id=1").map(|p| p.id), Some("xianyu"));
        assert_eq!(platform_of("https://2.taobao.com/item.htm?id=1").map(|p| p.id), Some("xianyu"));
        assert_eq!(platform_of("https://m.tb.cn/h.abc").map(|p| p.id), Some("taobao"));
        assert_eq!(platform_of("http://shop.example.cn/p/1").map(|p| p.id), Some("other"));
        assert_eq!(platform_of("https://notjd.com.evil.example/x").map(|p| p.id), Some("other"));
        assert!(platform_of("ftp://jd.com/x").is_none() && platform_of("https://jd/x").is_none() && platform_of("javascript:alert(1)").is_none());
    }
}
