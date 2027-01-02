//! What the Telegram bot says, in the site's six languages (spec §5.6.1).

/// One text in the order of `consts::LANGS`: zh, en, es, ar, fr, id. `{}` is filled by the caller.
type Six = [&'static str; 6];

const WORDS: &[(&str, Six)] = &[
    (
        "hello",
        [
            "想买什么、想问什么，直接对 AI 说就行；也可以用下面的按键自己查。",
            "Tell the AI what you want to buy or ask, or use the keys below yourself.",
            "Dile a la IA qué quieres comprar o preguntar, o usa tú los botones de abajo.",
            "أخبر الذكاء الاصطناعي بما تريد شراءه أو السؤال عنه، أو استخدم الأزرار أدناه بنفسك.",
            "Dites à l’IA ce que vous voulez acheter ou demander, ou servez-vous des boutons ci-dessous.",
            "Katakan kepada AI apa yang ingin Anda beli atau tanyakan, atau pakai tombol di bawah.",
        ],
    ),
    (
        "hello-keys",
        [
            "查订单、找代购、搜商品，请按下面的按键。",
            "Look up an order, find an agent or search the goods with the keys below.",
            "Consulta un pedido, busca un agente o un artículo con los botones de abajo.",
            "تحقّق من طلب، أو ابحث عن وكيل شراء أو منتج بالأزرار أدناه.",
            "Suivez une commande, trouvez un agent d’achat ou un article avec les boutons ci-dessous.",
            "Cek pesanan, cari agen pembelian, atau cari barang dengan tombol di bawah.",
        ],
    ),
    (
        "closed",
        [
            "预览版，尚未开放交易",
            "Preview: trading is not open yet",
            "Versión preliminar: aún no se puede comprar",
            "نسخة معاينة: لم يُفتح التداول بعد",
            "Préversion : les échanges ne sont pas encore ouverts",
            "Pratinjau: perdagangan belum dibuka",
        ],
    ),
    ("ai", ["问 AI", "Ask the AI", "Preguntar a la IA", "اسأل الذكاء الاصطناعي", "Demander à l’IA", "Tanya AI"]),
    ("order", ["查订单", "Find an order", "Buscar un pedido", "البحث عن طلب", "Suivi commande", "Cari pesanan"]),
    ("agents", ["找代购", "Buying agents", "Agentes de compra", "وكلاء الشراء", "Agents d’achat", "Agen pembelian"]),
    ("search", ["搜商品", "Search goods", "Buscar artículos", "البحث عن منتجات", "Chercher un article", "Cari barang"]),
    ("my", ["我的订单", "My orders", "Mis pedidos", "طلباتي", "Mes commandes", "Pesanan saya"]),
    ("settings", ["设置", "Settings", "Ajustes", "الإعدادات", "Réglages", "Pengaturan"]),
    ("menu", ["返回菜单", "Back to the menu", "Volver al menú", "العودة إلى القائمة", "Retour au menu", "Kembali ke menu"]),
    ("language", ["语言", "Language", "Idioma", "اللغة", "Langue", "Bahasa"]),
    ("pick-lang", ["选择语言：", "Choose a language:", "Elige un idioma:", "اختر اللغة:", "Choisissez une langue :", "Pilih bahasa:"]),
    (
        "lang-now",
        ["语言：中文", "Language: English", "Idioma: español", "اللغة: العربية", "Langue : français", "Bahasa: Indonesia"],
    ),
    (
        "send-order",
        [
            "请发送订单地址、案件编号或交易哈希，也可以发送付款时用的买家地址或卖家地址。",
            "Please send the order address, case ID or a transaction hash; the buyer address you paid from or the seller address works too.",
            "Envía la dirección del pedido, el número de caso o el hash de una transacción; también sirve la dirección de comprador con la que pagaste o la del vendedor.",
            "أرسل عنوان الطلب أو رقم القضية أو بصمة معاملة، أو عنوان المشتري الذي دفعت منه أو عنوان البائع.",
            "Envoyez l’adresse de la commande, le numéro de dossier ou le hash d’une transaction ; l’adresse d’acheteur utilisée pour payer ou celle du vendeur convient aussi.",
            "Kirim alamat pesanan, nomor perkara, atau hash transaksi; bisa juga alamat pembeli yang Anda pakai untuk membayar atau alamat penjual.",
        ],
    ),
    (
        "no-order",
        [
            "没有查到订单。卖家开案以后，订单才能在这里查到；已付款、还没有开案的，请在网站的「我的订单」或 Eravon 中查看。",
            "No order was found. An order can be looked up here once the seller has opened its case; one paid but not opened yet is under My orders on the site and in Eravon.",
            "No se encontró ningún pedido. Se puede consultar aquí cuando el vendedor abre el caso; si ya pagaste y aún no se ha abierto, míralo en Mis pedidos del sitio o en Eravon.",
            "لم يُعثر على طلب. يظهر الطلب هنا بعد أن يفتح البائع القضية؛ أما المدفوع الذي لم يُفتح بعد فتجده في «طلباتي» على الموقع أو في Eravon.",
            "Aucune commande trouvée. Elle apparaît ici une fois le dossier ouvert par le vendeur ; si vous avez payé et qu’il n’est pas encore ouvert, voyez Mes commandes sur le site ou Eravon.",
            "Pesanan tidak ditemukan. Pesanan bisa dicari di sini setelah penjual membuka perkaranya; yang sudah dibayar tetapi belum dibuka ada di Pesanan saya di situs atau di Eravon.",
        ],
    ),
    (
        "which-order",
        [
            "查到 {} 张订单，请选择：",
            "{} orders found. Please choose one:",
            "Se encontraron {} pedidos. Elige uno:",
            "عُثر على {} طلبات. اختر واحدًا:",
            "{} commandes trouvées. Choisissez-en une :",
            "Ditemukan {} pesanan. Pilih salah satu:",
        ],
    ),
    ("private", ["隐私订单", "Private order", "Pedido privado", "طلب خاص", "Commande privée", "Pesanan privat"]),
    ("deliver-by", ["交付期限", "Delivery due", "Entrega hasta", "مهلة التسليم", "Livraison avant le", "Batas pengiriman"]),
    ("confirm-by", ["确认期限", "Confirm by", "Confirmar hasta", "مهلة التأكيد", "Confirmation avant le", "Batas konfirmasi"]),
    ("left", ["剩 {}", "{} left", "quedan {}", "بقي {}", "reste {}", "sisa {}"]),
    ("over", ["已到期", "past due", "vencido", "انتهت", "échu", "sudah lewat"]),
    ("days", ["{} 天", "{} d", "{} d", "{} يوم", "{} j", "{} hari"]),
    ("hours", ["{} 小时", "{} h", "{} h", "{} ساعة", "{} h", "{} jam"]),
    ("minutes", ["{} 分钟", "{} min", "{} min", "{} دقيقة", "{} min", "{} menit"]),
    ("to-buyer", ["退给买家 {}", "To the buyer {}", "Para el comprador {}", "للمشتري {}", "À l’acheteur {}", "Untuk pembeli {}"]),
    ("to-seller", ["付给卖家 {}", "To the seller {}", "Para el vendedor {}", "للبائع {}", "Au vendeur {}", "Untuk penjual {}"]),
    ("st-opened", ["已开案 · 等待交付", "Opened · waiting for delivery", "Abierto · a la espera de la entrega", "مفتوح · بانتظار التسليم", "Ouverte · livraison attendue", "Dibuka · menunggu pengiriman"]),
    ("st-delivered", ["已交付 · 等待确认收货", "Delivered · waiting for confirmation", "Entregado · falta confirmar", "تم التسليم · بانتظار التأكيد", "Livrée · à confirmer", "Dikirim · menunggu konfirmasi"]),
    ("st-disputed", ["争议中 · 等待裁决", "Disputed · waiting for a ruling", "En disputa · a la espera de decisión", "متنازع عليه · بانتظار الحكم", "En litige · décision attendue", "Sengketa · menunggu putusan"]),
    ("st-released", ["已结案 · 已付给卖家", "Closed · paid to the seller", "Cerrado · pagado al vendedor", "مغلق · دُفع للبائع", "Close · vendeur payé", "Selesai · dibayar ke penjual"]),
    ("st-refunded", ["已结案 · 全额退款", "Closed · refunded in full", "Cerrado · reembolso total", "مغلق · استرداد كامل", "Close · remboursée en entier", "Selesai · dana kembali penuh"]),
    ("st-settled", ["已结案 · 和解退 {}%", "Closed · settled, {}% refunded", "Cerrado · acuerdo, reembolso del {} %", "مغلق · تسوية، استرداد {}%", "Close · accord, {} % remboursés", "Selesai · damai, {}% kembali"]),
    ("st-ruled", ["已结案 · 裁决退 {}%", "Closed · ruled, {}% refunded", "Cerrado · decisión, reembolso del {} %", "مغلق · حكم، استرداد {}%", "Close · décision, {} % remboursés", "Selesai · putusan, {}% kembali"]),
    ("st-resigned", ["已结案 · 判官辞任，全额退款", "Closed · the judge resigned, refunded in full", "Cerrado · el juez renunció, reembolso completo", "مغلق · استقال القاضي، وأُعيد المبلغ كاملًا", "Close · juge retiré, remboursée en entier", "Selesai · hakim mundur, dana kembali penuh"]),
    ("st-left", ["已结案 · 判官辞任，退 {}%", "Closed · the judge resigned, {}% refunded", "Cerrado · el juez renunció, reembolso del {} %", "مغلق · استقال القاضي، استرداد {}%", "Close · juge retiré, {} % remboursés", "Selesai · hakim mundur, dana kembali {}%"]),
    ("st-undrawn", ["已结案 · 没有赶上抽签，全额退款", "Closed · no judge was drawn in time, refunded in full", "Cerrado · no se sorteó juez a tiempo, reembolso completo", "مغلق · لم يُختر قاضٍ بالقرعة في الموعد، وأُعيد المبلغ كاملًا", "Close · aucun juge tiré au sort à temps, remboursée en entier", "Selesai · hakim tidak terundi tepat waktu, dana kembali penuh"]),
    ("st-declined", ["已结案 · 没有判官接案，全额退款", "Closed · no judge took it, refunded in full", "Cerrado · ningún juez lo aceptó, reembolso total", "مغلق · لم يقبله قاضٍ، استرداد كامل", "Close · aucun juge, remboursée en entier", "Selesai · tidak ada hakim, dana kembali penuh"]),
    ("st-lapsed", ["已结案 · 逾期未判，退 {}%", "Closed · not ruled in time, {}% refunded", "Cerrado · sin decisión a tiempo, reembolso del {} %", "مغلق · لم يصدر حكم في الوقت، استرداد {}%", "Close · sans décision à temps, {} % remboursés", "Selesai · tidak diputus tepat waktu, {}% kembali"]),
    ("request-link", ["商品链接已填好，接着写规格、数量，选代购。", "The link is filled in. Add the variant and quantity, then choose an agent.", "El enlace ya está puesto. Añade variante y cantidad y elige un agente.", "الرابط مكتوب. أضف المواصفة والكمية ثم اختر وكيل الشراء.", "Le lien est rempli. Ajoutez la variante et la quantité, puis choisissez un agent.", "Tautan sudah terisi. Tambahkan varian dan jumlah, lalu pilih agen."]),
    ("request-new", ["写明要买的商品，再选代购。", "Say what you want to buy, then choose an agent.", "Indica qué quieres comprar y elige un agente.", "اكتب ما تريد شراءه ثم اختر وكيل الشراء.", "Indiquez ce que vous voulez acheter, puis choisissez un agent.", "Tulis barang yang ingin dibeli, lalu pilih agen."]),
    ("want", ["有代购时通知我", "Notify me", "Avísame", "أخبرني", "Me prévenir", "Beri tahu saya"]),
    ("s-handed", ["交付", "Delivered", "Entrega", "التسليم", "Livrée", "Serah"]),
    ("s-paid", ["付款", "Paid", "Pago", "الدفع", "Payée", "Bayar"]),
    ("s-opened", ["开案", "Opened", "Apertura", "الفتح", "Ouverte", "Buka"]),
    ("s-shipped", ["发货", "Shipped", "Envío", "الشحن", "Expédiée", "Kirim"]),
    ("s-received", ["签收", "Received", "Recibido", "الاستلام", "Reçue", "Tiba"]),
    ("s-done", ["确认", "Confirmed", "Confirmado", "التأكيد", "Confirmée", "Selesai"]),
    ("this-one", ["是这张", "This one", "Es este", "هذا هو", "C’est celle-ci", "Yang ini"]),
    ("it-is", ["是这张订单：{}", "It is this order: {}", "Es este pedido: {}", "هذا هو الطلب: {}", "C’est cette commande : {}", "Pesanan yang ini: {}"]),
    ("see-order", ["查看订单", "See the order", "Ver el pedido", "عرض الطلب", "Voir la commande", "Lihat pesanan"]),
    ("contract", ["查看合约", "The contract", "Ver el contrato", "عرض العقد", "Voir le contrat", "Lihat kontrak"]),
    ("ship-where", ["寄到哪里？", "Where should it be sent?", "¿Adónde se envía?", "إلى أين يُرسل؟", "Où faut-il l’envoyer ?", "Dikirim ke mana?"]),
    (
        "other-place",
        [
            "其他国家或地区请直接打字，例如「西班牙」。",
            "For another country or region, type its name.",
            "Para otro país o región, escribe su nombre.",
            "لبلد أو منطقة أخرى اكتب الاسم.",
            "Pour un autre pays ou une autre région, écrivez son nom.",
            "Untuk negara atau wilayah lain, ketik namanya.",
        ],
    ),
    (
        "no-place",
        [
            "没有认出这个国家或地区，请换个写法。",
            "That country or region was not recognised. Please write it another way.",
            "No reconozco ese país o región. Escríbelo de otra forma.",
            "لم يُعرف هذا البلد أو المنطقة. اكتبه بصيغة أخرى.",
            "Ce pays ou cette région n’a pas été reconnu. Écrivez-le autrement.",
            "Negara atau wilayah itu tidak dikenali. Tulis dengan cara lain.",
        ],
    ),
    ("link-of", ["{} 商品链接", "A {} link", "Un enlace de {}", "رابط من {}", "Un lien {}", "Tautan {}"]),
    ("agents-n", ["{} 位代购可以寄到", "{} agents ship there", "{} agentes envían allí", "{} وكلاء يرسلون إلى هناك", "{} agents y livrent", "{} agen mengirim ke sana"]),
    ("agents-0", ["暂无可以寄到的代购", "No agent ships there yet", "Aún no hay agentes que envíen allí", "لا وكيل يرسل إلى هناك بعد", "Aucun agent n’y livre pour l’instant", "Belum ada agen yang mengirim ke sana"]),
    ("fee", ["代购费 {}", "fee {}", "comisión {}", "الأجرة {}", "commission {}", "jasa {}"]),
    ("fill-request", ["填写代购请求", "Write the request", "Escribir la solicitud", "اكتب الطلب", "Rédiger la demande", "Tulis permintaan"]),
    ("all-agents", ["全部代购", "All agents", "Todos los agentes", "كل الوكلاء", "Tous les agents", "Semua agen"]),
    ("send-search", ["想找什么商品？", "What are you looking for?", "¿Qué artículo buscas?", "عمّا تبحث؟", "Que cherchez-vous ?", "Barang apa yang dicari?"]),
    ("goods-0", ["没有找到商品", "Nothing was found", "No se encontró nada", "لم يُعثر على شيء", "Rien n’a été trouvé", "Tidak ditemukan"]),
    ("see-goods", ["查看商品", "See the item", "Ver el artículo", "عرض المنتج", "Voir l’article", "Lihat barang"]),
    ("todo", ["待办", "To do", "Pendiente", "قيد الانتظار", "À faire", "Perlu ditangani"]),
    ("open-orders", ["进行中的订单", "Orders in progress", "Pedidos en curso", "الطلبات الجارية", "Commandes en cours", "Pesanan berjalan"]),
    ("todo-0", ["没有待办", "Nothing to do", "Nada pendiente", "لا شيء قيد الانتظار", "Rien à faire", "Tidak ada yang perlu ditangani"]),
    ("orders-0", ["没有进行中的订单", "No orders in progress", "No hay pedidos en curso", "لا طلبات جارية", "Aucune commande en cours", "Tidak ada pesanan berjalan"]),
    ("t-confirm", ["确认收货", "confirm receipt", "confirmar la recepción", "تأكيد الاستلام", "confirmer la réception", "konfirmasi terima"]),
    ("t-deliver", ["待交付", "to deliver", "por entregar", "للتسليم", "à livrer", "perlu dikirim"]),
    ("t-pay", ["代购已报价，等待付款", "quoted, waiting for your payment", "cotizado, falta tu pago", "وصل عرض السعر، بانتظار دفعك", "devis reçu, à payer", "sudah ada penawaran, menunggu pembayaran"]),
    ("t-quote", ["{} 条请求待报价", "{} requests to quote", "{} solicitudes por cotizar", "{} طلبات بانتظار عرض سعر", "{} demandes à chiffrer", "{} permintaan perlu ditawar"]),
    ("t-open", ["{} 张已付款的订单待开案", "{} paid orders to open", "{} pedidos pagados por abrir", "{} طلبات مدفوعة بانتظار الفتح", "{} commandes payées à ouvrir", "{} pesanan terbayar perlu dibuka"]),
    ("t-unread", ["{} 条未读消息", "{} unread messages", "{} mensajes sin leer", "{} رسائل غير مقروءة", "{} messages non lus", "{} pesan belum dibaca"]),
    ("see-quote", ["查看报价", "See the quote", "Ver la cotización", "عرض السعر", "Voir le devis", "Lihat penawaran"]),
    ("open-msgs", ["打开消息", "Open messages", "Abrir mensajes", "فتح الرسائل", "Ouvrir les messages", "Buka pesan"]),
    ("open-sorders", ["打开卖家订单", "Open sales", "Abrir ventas", "فتح المبيعات", "Ouvrir les ventes", "Buka penjualan"]),
    (
        "need-link",
        [
            "请先绑定本站账号：在网站「我的 › 通知」点「绑定」，再回到这里。",
            "Please link your account first: under Me › Notifications on the site press Link, then come back.",
            "Primero vincula tu cuenta: en Yo › Notificaciones del sitio pulsa Vincular y vuelve aquí.",
            "اربط حسابك أولًا: في «حسابي › الإشعارات» على الموقع اضغط «ربط» ثم عد إلى هنا.",
            "Associez d’abord votre compte : dans Moi › Notifications sur le site, touchez Associer, puis revenez ici.",
            "Hubungkan akun Anda dahulu: di Saya › Notifikasi pada situs tekan Hubungkan, lalu kembali ke sini.",
        ],
    ),
    ("go-link", ["去绑定", "Link the account", "Vincular la cuenta", "ربط الحساب", "Associer le compte", "Hubungkan akun"]),
    (
        "need-proof",
        [
            "买家地址还没有验证，认不出哪些是你买的。",
            "No buyer address of yours is verified yet, so the orders you bought cannot be told.",
            "Aún no has verificado ninguna dirección de comprador, así que no se sabe qué pedidos son tuyos.",
            "لم تتحقق بعد من عنوان مشترٍ، فلا يمكن معرفة ما اشتريته.",
            "Aucune adresse d’acheteur n’est vérifiée : vos achats ne peuvent pas être reconnus.",
            "Alamat pembeli Anda belum diverifikasi, jadi pesanan yang Anda beli belum bisa dikenali.",
        ],
    ),
    ("go-proof", ["去验证", "Verify an address", "Verificar una dirección", "التحقق من عنوان", "Vérifier une adresse", "Verifikasi alamat"]),
    (
        "linked",
        [
            "已绑定。圣山市场的通知会发到这里。",
            "Linked. Akhuzan Market notifications will arrive here.",
            "Vinculado. Las notificaciones de Akhuzan Market llegarán aquí.",
            "تم الربط. ستصل إشعارات سوق أخوزان إلى هنا.",
            "Associé. Les notifications d’Akhuzan Market arriveront ici.",
            "Terhubung. Notifikasi Akhuzan Market akan masuk ke sini.",
        ],
    ),
    ("stopped", ["已解除绑定。", "Unlinked.", "Desvinculado.", "أُلغي الربط.", "Dissocié.", "Sudah diputuskan."]),
    ("stale", ["绑定链接已失效，请在网站重新点「绑定」。", "That link has expired. Please press Link on the site again.", "Ese enlace caducó. Pulsa Vincular otra vez en el sitio.", "انتهت صلاحية الرابط. اضغط «ربط» على الموقع مرة أخرى.", "Ce lien a expiré. Touchez de nouveau Associer sur le site.", "Tautan itu sudah kedaluwarsa. Tekan Hubungkan lagi di situs."]),
    (
        "consent",
        [
            "你写的文字会发给 Anthropic 的 Claude 模型作答。对话加密保存 90 天，供客服查看，不带你的账号。可以随时在「设置」中撤回同意、删除对话。请勿输入密码、助记词或私钥。",
            "What you write goes to Anthropic’s Claude model for an answer. The chat is kept encrypted for 90 days for support to read, without your account. You can withdraw this and delete the chat under Settings at any time. Never enter a password, recovery words or a private key.",
            "Lo que escribas se envía al modelo Claude de Anthropic para responder. El chat se guarda cifrado 90 días para que lo lea soporte, sin tu cuenta. Puedes retirar el permiso y borrar el chat en Ajustes cuando quieras. No escribas contraseñas, palabras de recuperación ni claves privadas.",
            "يُرسل ما تكتبه إلى نموذج Claude من Anthropic للإجابة. تُحفظ المحادثة مشفّرة 90 يومًا ليطّلع عليها الدعم دون حسابك. يمكنك سحب الموافقة وحذف المحادثة من «الإعدادات» في أي وقت. لا تكتب كلمة مرور ولا كلمات استعادة ولا مفتاحًا خاصًا.",
            "Ce que vous écrivez est envoyé au modèle Claude d’Anthropic pour y répondre. La conversation est conservée chiffrée 90 jours pour l’assistance, sans votre compte. Vous pouvez retirer cet accord et effacer la conversation dans Réglages à tout moment. N’indiquez ni mot de passe, ni mots de récupération, ni clé privée.",
            "Tulisan Anda dikirim ke model Claude milik Anthropic untuk dijawab. Percakapan disimpan terenkripsi selama 90 hari untuk dibaca tim bantuan, tanpa akun Anda. Persetujuan ini bisa dicabut dan percakapan dihapus kapan saja di Pengaturan. Jangan menulis kata sandi, kata pemulihan, atau kunci pribadi.",
        ],
    ),
    ("agree", ["同意并开始", "Agree and start", "Aceptar y empezar", "موافق، ابدأ", "Accepter", "Setuju dan mulai"]),
    ("refuse", ["不使用", "No thanks", "No usarla", "لا أريد", "Ne pas l’utiliser", "Tidak usah"]),
    (
        "ai-on",
        [
            "已切换到 AI。直接说你要做什么，例如「帮我找能寄到德国的代购」「我的订单到哪了」。",
            "You are talking to the AI now. Just say what you need, for example “find an agent who ships to Germany” or “where is my order”.",
            "Ahora hablas con la IA. Di lo que necesitas, por ejemplo «busca un agente que envíe a Alemania» o «¿cómo va mi pedido?».",
            "أنت الآن تتحدث مع الذكاء الاصطناعي. قل ما تريد، مثل «ابحث عن وكيل يرسل إلى ألمانيا» أو «أين طلبي؟».",
            "Vous parlez maintenant à l’IA. Dites ce qu’il vous faut, par exemple « trouve un agent qui livre en Allemagne » ou « où en est ma commande ».",
            "Anda kini berbicara dengan AI. Katakan saja keperluan Anda, misalnya “cari agen yang mengirim ke Jerman” atau “pesanan saya sampai mana”.",
        ],
    ),
    ("ai-off", ["AI 暂未开放。请使用菜单。", "The AI is not available now. Please use the menu.", "La IA no está disponible ahora. Usa el menú.", "الذكاء الاصطناعي غير متاح الآن. استخدم القائمة.", "L’IA n’est pas disponible. Utilisez le menu.", "AI belum tersedia. Silakan pakai menu."]),
    ("ai-fail", ["暂时无法回答，请稍后重试。", "No answer can be given just now. Please try again later.", "Ahora no es posible responder. Inténtalo más tarde.", "تتعذّر الإجابة الآن. حاول لاحقًا.", "Aucune réponse possible pour le moment. Réessayez plus tard.", "Belum bisa menjawab saat ini. Coba lagi nanti."]),
    ("ai-day", ["今天的提问次数已用完，请明天再来，或使用菜单。", "Today’s questions are used up. Please come back tomorrow or use the menu.", "Se agotaron las preguntas de hoy. Vuelve mañana o usa el menú.", "نفدت أسئلة اليوم. عد غدًا أو استخدم القائمة.", "Les questions du jour sont épuisées. Revenez demain ou utilisez le menu.", "Pertanyaan hari ini sudah habis. Kembali besok atau pakai menu."]),
    ("clear", ["清除对话", "Clear the chat", "Borrar el chat", "مسح المحادثة", "Effacer la conversation", "Hapus percakapan"]),
    ("cleared", ["对话已清除", "The chat is cleared", "Chat borrado", "مُسحت المحادثة", "Conversation effacée", "Percakapan dihapus"]),
    ("human", ["问客服", "Ask support", "Preguntar a soporte", "اسأل فريق الدعم", "Assistance", "Tanya tim bantuan"]),
    ("what-to-do", ["要怎样处理这句话？", "What should be done with this?", "¿Qué hago con este mensaje?", "ماذا أفعل بهذه الرسالة؟", "Que faire de ce message ?", "Pesan ini mau diapakan?"]),
    ("s-title", ["设置", "Settings", "Ajustes", "الإعدادات", "Réglages", "Pengaturan"]),
    ("s-notices", ["通知（点一下开关）：", "Notifications (press to switch):", "Notificaciones (pulsa para cambiar):", "الإشعارات (اضغط للتبديل):", "Notifications (touchez pour changer) :", "Notifikasi (tekan untuk mengganti):"]),
    ("n-messages", ["消息", "Messages", "Mensajes", "الرسائل", "Messages", "Pesan"]),
    ("n-trade", ["请求与报价", "Requests and quotes", "Solicitudes y cotizaciones", "الطلبات والأسعار", "Demandes et devis", "Permintaan dan penawaran"]),
    ("n-orders", ["订单进度", "Order progress", "Avance de pedidos", "تقدّم الطلبات", "Suivi des commandes", "Kemajuan pesanan"]),
    ("n-due", ["期限", "Deadlines", "Plazos", "المهل", "Échéances", "Tenggat"]),
    ("n-watch", ["收藏与关注", "Saved and followed", "Guardados y seguidos", "المحفوظات والمتابَعات", "Enregistrés et suivis", "Tersimpan dan diikuti"]),
    ("due-sure", ["关闭后可能错过确认收货的期限。", "Without these you may miss the deadline to confirm receipt.", "Sin estos avisos puedes perder el plazo para confirmar.", "قد تفوتك مهلة تأكيد الاستلام.", "Sans ces rappels, vous pourriez manquer le délai de confirmation.", "Tanpa ini Anda bisa melewatkan batas konfirmasi."]),
    ("due-off", ["仍要关闭", "Switch off anyway", "Desactivar igualmente", "إيقاف على أي حال", "Désactiver", "Tetap matikan"]),
    ("ai-withdraw", ["撤回 AI 同意", "Withdraw AI consent", "Retirar el permiso de IA", "سحب موافقة الذكاء الاصطناعي", "Retirer l’accord IA", "Cabut persetujuan AI"]),
    ("ai-withdrawn", ["已撤回，AI 对话已删除。", "Withdrawn, and the AI chat is deleted.", "Retirado; el chat con la IA se borró.", "سُحبت الموافقة وحُذفت المحادثة.", "Accord retiré ; la conversation est effacée.", "Dicabut, dan percakapan AI dihapus."]),
    ("unlink", ["解除绑定", "Unlink", "Desvincular", "إلغاء الربط", "Dissocier", "Putuskan tautan"]),
    ("delete", ["删除我的数据", "Delete my data", "Borrar mis datos", "حذف بياناتي", "Supprimer mes données", "Hapus data saya"]),
    (
        "delete-sure",
        [
            "将解除绑定，并删除语言设置与 AI 对话。本站账号不受影响。",
            "This unlinks the chat and deletes its language and the AI chat. Your account on the site stays.",
            "Se desvincula el chat y se borran su idioma y el chat con la IA. Tu cuenta del sitio no cambia.",
            "سيُلغى الربط وتُحذف اللغة ومحادثة الذكاء الاصطناعي. لا يتأثر حسابك على الموقع.",
            "Le chat est dissocié ; sa langue et la conversation avec l’IA sont effacées. Votre compte sur le site ne change pas.",
            "Tautan diputus, lalu bahasa dan percakapan AI dihapus. Akun Anda di situs tidak berubah.",
        ],
    ),
    ("delete-yes", ["确认删除", "Delete", "Borrar", "تأكيد الحذف", "Supprimer", "Hapus"]),
    ("deleted", ["已删除", "Deleted", "Borrado", "حُذفت", "Supprimé", "Sudah dihapus"]),
    ("slow", ["消息太快了，请稍等一分钟。", "Too many messages. Please wait a minute.", "Demasiados mensajes. Espera un minuto.", "رسائل كثيرة. انتظر دقيقة.", "Trop de messages. Patientez une minute.", "Terlalu banyak pesan. Tunggu satu menit."]),
    ("open-site", ["打开网站", "Open the site", "Abrir el sitio", "فتح الموقع", "Ouvrir le site", "Buka situs"]),
    ("cancel", ["取消", "Cancel", "Cancelar", "إلغاء", "Annuler", "Batal"]),
    ("c-menu", ["菜单", "Menu", "Menú", "القائمة", "Menu", "Menu"]),
    ("p-notify", ["通知设置", "Notification settings", "Notificaciones", "الإشعارات", "Notifications", "Notifikasi"]),
    ("p-security", ["账号安全", "Account security", "Seguridad de la cuenta", "أمان الحساب", "Sécurité du compte", "Keamanan akun"]),
    ("p-sell", ["上架商品", "List an item", "Publicar un artículo", "عرض منتج", "Mettre en vente", "Pasang barang"]),
    ("p-agent", ["做代购", "Become an agent", "Ser agente", "كن وكيلًا", "Devenir agent", "Jadi agen"]),
    ("p-fees", ["费用", "Fees", "Tarifas", "الرسوم", "Frais", "Biaya"]),
    ("p-start", ["买家上手", "Buyer guide", "Guía del comprador", "دليل المشتري", "Guide de l’acheteur", "Panduan pembeli"]),
    ("p-seller-start", ["卖家上手", "Seller guide", "Guía del vendedor", "دليل البائع", "Guide du vendeur", "Panduan penjual"]),
    ("p-parcels", ["我的包裹", "My parcels", "Mis paquetes", "طرودي", "Mes colis", "Paket saya"]),
    ("p-promote", ["帮助推广", "Promote", "Promocionar", "الترويج", "Promouvoir", "Promosi"]),
    ("p-rulings", ["判决记录", "Rulings", "Decisiones", "الأحكام", "Décisions", "Putusan"]),
];

/// A text in a language of the site.
pub fn w(key: &str, lang: &str) -> &'static str {
    let k = crate::consts::LANGS.iter().position(|l| *l == lang).unwrap_or(1);
    WORDS.iter().find(|(n, _)| *n == key).map(|(_, t)| t[k]).unwrap_or("")
}

/// The same with its blank filled.
pub fn wf(key: &str, lang: &str, x: impl std::fmt::Display) -> String {
    w(key, lang).replacen("{}", &x.to_string(), 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_text_in_every_language() {
        for (k, t) in WORDS {
            assert_eq!(WORDS.iter().filter(|(n, _)| n == k).count(), 1, "{k} twice");
            let blanks = t[0].matches("{}").count();
            for s in t {
                assert!(!s.trim().is_empty() && s.matches("{}").count() == blanks, "{k}: {s}");
            }
        }
        assert_eq!(wf("left", "zh", wf("days", "zh", 2)), "剩 2 天");
    }
}
