//! What reminders say in Spanish, Arabic, French and Indonesian (spec §5.6).
//! Chinese and English are in notify.rs.

/// A reminder in Spanish, Arabic, French or Indonesian; None for any other kind or language.
pub fn reminder(kind: &str, lang: &str) -> Option<&'static str> {
    let k = match lang {
        "es" => 0,
        "ar" => 1,
        "fr" => 2,
        "id" => 3,
        _ => return None,
    };
    WORDS.iter().find(|(n, _)| *n == kind).map(|(_, t)| t[k])
}

const WORDS: [(&str, [&str; 4]); 83] = [
    (
        "report",
        [
            "Hay una denuncia nueva",
            "وصل بلاغ جديد",
            "Un nouveau signalement est arrivé",
            "Ada laporan baru",
        ],
    ),
    (
        "report-done",
        [
            "Tu denuncia se ha atendido",
            "تم اتخاذ إجراء بشأن بلاغك",
            "Votre signalement a été traité",
            "Laporan Anda telah ditindaklanjuti",
        ],
    ),
    (
        "report-kept",
        [
            "Tu denuncia se ha revisado · no se halló ninguna infracción",
            "تمت مراجعة بلاغك · لم يُعثر على مخالفة",
            "Votre signalement a été examiné · aucune infraction constatée",
            "Laporan Anda telah ditinjau · tidak ditemukan pelanggaran",
        ],
    ),
    (
        "share",
        [
            "Hay una comisión de promoción pendiente de publicar en la cadena",
            "حصة ترويج بانتظار نشرها على السلسلة",
            "Une part de promotion attend d’être publiée sur la chaîne",
            "Ada bagi hasil promosi yang menunggu dicatat di rantai",
        ],
    ),
    (
        "share-done",
        [
            "Una comisión de promoción quedó registrada en la cadena",
            "سُجّلت حصة ترويج على السلسلة",
            "Une part de promotion est enregistrée sur la chaîne",
            "Bagi hasil promosi sudah tercatat di rantai",
        ],
    ),
    (
        "review",
        [
            "Hay contenido nuevo por revisar",
            "محتوى جديد بانتظار المراجعة",
            "Du contenu attend votre examen",
            "Ada konten baru yang menunggu tinjauan",
        ],
    ),
    (
        "bid",
        [
            "Una tienda cotizó tu solicitud",
            "قدّم متجر سعرًا لطلبك",
            "Une boutique a chiffré votre demande",
            "Ada toko yang menawar permintaan Anda",
        ],
    ),
    (
        "bid-ready",
        [
            "El precio que elegiste ya se puede pagar",
            "السعر الذي اخترته جاهز للدفع",
            "Le prix choisi peut être payé",
            "Harga yang Anda pilih siap dibayar",
        ],
    ),
    (
        "picked",
        [
            "Un comprador eligió tu precio · publícalo en Eravon",
            "اختار مشترٍ سعرك · انشره في Eravon",
            "Un acheteur a choisi votre prix · publiez-le dans Eravon",
            "Pembeli memilih harga Anda · terbitkan di Eravon",
        ],
    ),
    (
        "want-pass",
        [
            "Tu solicitud ya es pública",
            "أصبح طلبك علنيًا",
            "Votre demande est publique",
            "Permintaan Anda sudah tampil",
        ],
    ),
    (
        "want-reject",
        [
            "Tu solicitud no pasó la revisión",
            "لم يجتز طلبك المراجعة",
            "Votre demande n’a pas été acceptée",
            "Permintaan Anda tidak lolos tinjauan",
        ],
    ),
    (
        "want-quiet",
        [
            "Tu solicitud aún no tiene precios · prueba con un agente",
            "لا أسعار لطلبك بعد · جرّب وكيل شراء",
            "Aucun prix pour votre demande · essayez un agent",
            "Belum ada penawaran · coba kirim ke agen",
        ],
    ),
    (
        "message",
        [
            "Tienes un mensaje nuevo",
            "لديك رسالة جديدة",
            "Vous avez un nouveau message",
            "Anda punya pesan baru",
        ],
    ),
    (
        "quote",
        [
            "Un agente ha cotizado tu solicitud",
            "أرسل وكيل عرض سعر لطلبك",
            "Un agent a répondu à votre demande par un devis",
            "Agen sudah mengirim penawaran",
        ],
    ),
    (
        "declined",
        [
            "El agente no aceptó tu solicitud",
            "اعتذر الوكيل عن طلبك",
            "L’agent n’a pas accepté votre demande",
            "Agen tidak mengambil permintaan Anda",
        ],
    ),
    (
        "place",
        [
            "Ya hay un agente que envía a tu país",
            "يوجد الآن وكيل يشحن إلى بلدك",
            "Un agent livre désormais dans votre pays",
            "Kini ada agen yang mengirim ke negara Anda",
        ],
    ),
    (
        "step-ordered",
        [
            "El agente ya hizo la compra",
            "أتمّ الوكيل عملية الشراء",
            "L’agent a passé la commande",
            "Agen sudah membelikan pesanan Anda",
        ],
    ),
    (
        "step-shipped",
        [
            "Tu compra va en camino",
            "بضاعتك في الطريق",
            "Vos articles sont en route",
            "Barang Anda dalam perjalanan",
        ],
    ),
    (
        "step-stored",
        [
            "Tu compra llegó al almacén del agente",
            "وصلت بضاعتك إلى مستودع الوكيل",
            "Vos articles sont arrivés à l’entrepôt de l’agent",
            "Barang Anda sudah sampai di gudang agen",
        ],
    ),
    (
        "step-checked",
        [
            "El agente revisó tu compra",
            "فحص الوكيل بضاعتك",
            "L’agent a vérifié vos articles",
            "Agen sudah memeriksa barang Anda",
        ],
    ),
    (
        "step-sent",
        [
            "Tu paquete fue enviado",
            "تم إرسال طردك",
            "Votre colis a été expédié",
            "Paket Anda sudah dikirim",
        ],
    ),
    (
        "step-customs",
        [
            "Tu paquete está en aduana",
            "طردك في الجمارك",
            "Votre colis est en douane",
            "Paket Anda ada di bea cukai",
        ],
    ),
    (
        "return-asked",
        [
            "Un comprador pide devolver la compra · da la dirección a tiempo",
            "طلب مشترٍ إرجاع البضاعة · أعطِ عنوان الإرجاع في الموعد",
            "Un acheteur demande un retour · donnez l’adresse à temps",
            "Pembeli meminta pengembalian barang · beri alamat tepat waktu",
        ],
    ),
    (
        "return-decline",
        [
            "El vendedor rechazó la devolución",
            "رفض البائع طلب الإرجاع",
            "Le vendeur a refusé le retour",
            "Penjual menolak pengembalian barang",
        ],
    ),
    (
        "return-object",
        [
            "El vendedor objeta la devolución",
            "للبائع اعتراض على البضاعة المرتجعة",
            "Le vendeur conteste le retour",
            "Penjual keberatan atas barang yang kembali",
        ],
    ),
    (
        "return-given",
        [
            "La dirección de devolución está en tus mensajes de Eravon · envía a tiempo",
            "عنوان الإرجاع في رسائل Eravon · أرسل البضاعة في الموعد",
            "L’adresse de retour est dans vos messages Eravon · expédiez à temps",
            "Alamat pengembalian ada di pesan Eravon · kirim tepat waktu",
        ],
    ),
    (
        "return-sent",
        [
            "El comprador envió la devolución",
            "أرسل المشتري البضاعة المرتجعة",
            "L’acheteur a renvoyé les articles",
            "Pembeli sudah mengirim kembali barangnya",
        ],
    ),
    (
        "return-got",
        [
            "El vendedor recibió la devolución · reembolsa tras revisarla",
            "استلم البائع البضاعة · يُسترد المال بعد فحصها",
            "Le vendeur a reçu le retour · remboursement après contrôle",
            "Penjual menerima barang kembali · dana kembali setelah diperiksa",
        ],
    ),
    (
        "return-offer",
        [
            "El vendedor ofrece reembolsar una parte · mira el porcentaje",
            "يعرض البائع رد جزء من الثمن · اطّلع على النسبة",
            "Le vendeur propose un remboursement partiel · voyez la part",
            "Penjual menawarkan pengembalian sebagian · lihat persentasenya",
        ],
    ),
    (
        "return-part",
        [
            "Un comprador pide un reembolso parcial · responde a tiempo",
            "يطلب مشترٍ رد جزء من الثمن · أجب في الموعد",
            "Un acheteur demande un remboursement partiel · répondez à temps",
            "Pembeli meminta pengembalian sebagian · jawab tepat waktu",
        ],
    ),
    (
        "return-answer-due",
        [
            "El reembolso parcial debe responderse en un día",
            "يجب الرد على طلب رد الجزء خلال يوم",
            "Le remboursement partiel attend une réponse sous un jour",
            "Permintaan pengembalian sebagian harus dijawab dalam sehari",
        ],
    ),
    (
        "return-no-answer",
        [
            "El vendedor no respondió a tiempo · puedes abrir una disputa",
            "لم يرد البائع في الموعد · يمكنك فتح نزاع",
            "Le vendeur n’a pas répondu à temps · vous pouvez ouvrir un litige",
            "Penjual tidak menjawab tepat waktu · Anda bisa membuka sengketa",
        ],
    ),
    (
        "return-accept",
        [
            "El vendedor acepta el reembolso parcial · ahora envía el acuerdo",
            "وافق البائع على رد الجزء · يرسل التسوية الآن",
            "Le vendeur accepte le remboursement partiel · l’accord arrive ensuite",
            "Penjual setuju mengembalikan sebagian · tawaran damai menyusul",
        ],
    ),
    (
        "return-settle-due",
        [
            "El acuerdo debe enviarse en un día",
            "يجب إرسال التسوية خلال يوم",
            "L’accord est à envoyer sous un jour",
            "Tawaran damai harus dikirim dalam sehari",
        ],
    ),
    (
        "return-no-settle",
        [
            "El vendedor no envió el acuerdo a tiempo · puedes abrir una disputa",
            "لم يرسل البائع التسوية في الموعد · يمكنك فتح نزاع",
            "Le vendeur n’a pas envoyé l’accord à temps · vous pouvez ouvrir un litige",
            "Penjual tidak mengirim tawaran damai tepat waktu · Anda bisa membuka sengketa",
        ],
    ),
    (
        "return-agree",
        [
            "El comprador acepta el importe · envía el acuerdo a tiempo",
            "وافق المشتري على المبلغ · أرسل التسوية في الموعد",
            "L’acheteur accepte le montant · envoyez l’accord à temps",
            "Pembeli setuju dengan jumlahnya · kirim tawaran damai tepat waktu",
        ],
    ),
    (
        "return-cancelled",
        [
            "El comprador retiró la devolución",
            "سحب المشتري طلب الإرجاع",
            "L’acheteur a annulé le retour",
            "Pembeli membatalkan pengembalian barang",
        ],
    ),
    (
        "return-address-due",
        [
            "Debes dar la dirección de devolución en 1 día",
            "يجب إعطاء عنوان الإرجاع خلال يوم واحد",
            "L’adresse de retour est attendue sous 1 jour",
            "Alamat pengembalian harus diberikan dalam 1 hari",
        ],
    ),
    (
        "return-no-address",
        [
            "El vendedor no dio la dirección a tiempo · puedes abrir una disputa",
            "لم يعطِ البائع عنوان الإرجاع في موعده · يمكنك فتح نزاع لاسترداد المال",
            "Le vendeur n’a pas donné l’adresse à temps · vous pouvez ouvrir un litige",
            "Penjual tidak memberi alamat tepat waktu · Anda bisa membuka sengketa",
        ],
    ),
    (
        "return-send-due",
        [
            "Debes enviar la devolución en 1 día",
            "يجب إرسال البضاعة خلال يوم واحد",
            "Le retour doit partir sous 1 jour",
            "Barang harus dikirim kembali dalam 1 hari",
        ],
    ),
    (
        "return-lapsed",
        [
            "El comprador no envió a tiempo · la devolución se cerró",
            "لم يرسل المشتري البضاعة في موعدها · أُغلق طلب الإرجاع",
            "L’acheteur n’a pas expédié à temps · le retour est clos",
            "Pembeli tidak mengirim tepat waktu · pengembalian ditutup",
        ],
    ),
    (
        "return-refund-due",
        [
            "El reembolso de la devolución vence en 1 día",
            "يجب رد المال خلال يوم واحد",
            "Le remboursement du retour est attendu sous 1 jour",
            "Pengembalian dana harus selesai dalam 1 hari",
        ],
    ),
    (
        "return-no-refund",
        [
            "El vendedor recibió la devolución y no reembolsó a tiempo · puedes abrir una disputa",
            "استلم البائع البضاعة ولم يرد المال في موعده · يمكنك فتح نزاع لاسترداد المال",
            "Le vendeur a reçu le retour sans rembourser à temps · vous pouvez ouvrir un litige",
            "Penjual menerima barang tetapi belum mengembalikan dana · Anda bisa membuka sengketa",
        ],
    ),
    (
        "return-window7",
        [
            "Devolución en curso · quedan menos de 7 días para confirmar",
            "الإرجاع جارٍ · بقي أقل من 7 أيام لتأكيد الاستلام",
            "Retour en cours · moins de 7 jours pour confirmer",
            "Pengembalian berjalan · sisa kurang dari 7 hari untuk konfirmasi",
        ],
    ),
    (
        "return-window3",
        [
            "Devolución en curso · quedan menos de 3 días para confirmar",
            "الإرجاع جارٍ · بقي أقل من 3 أيام لتأكيد الاستلام",
            "Retour en cours · moins de 3 jours pour confirmer",
            "Pengembalian berjalan · sisa kurang dari 3 hari untuk konfirmasi",
        ],
    ),
    (
        "return-window1",
        [
            "Devolución en curso · queda menos de 1 día para confirmar",
            "الإرجاع جارٍ · بقي أقل من يوم لتأكيد الاستلام",
            "Retour en cours · moins d’un jour pour confirmer",
            "Pengembalian berjalan · sisa kurang dari 1 hari untuk konfirmasi",
        ],
    ),
    (
        "step-received",
        [
            "Tu paquete fue entregado · revísalo y confirma",
            "تم تسليم طردك · افحصه ثم أكّد الاستلام",
            "Votre colis a été livré · vérifiez-le, puis confirmez",
            "Paket Anda sudah diterima · periksa, lalu konfirmasi",
        ],
    ),
    (
        "step-lost",
        [
            "Tu paquete figura como perdido · revisa el pedido",
            "أُبلغ عن فقدان طردك · راجع الطلب",
            "Votre colis est signalé perdu · consultez la commande",
            "Paket Anda dilaporkan hilang · lihat pesanan",
        ],
    ),
    (
        "buy-opened",
        [
            "El vendedor abrió tu pedido · en espera de la entrega",
            "فتح البائع طلبك · بانتظار التسليم",
            "Le vendeur a ouvert votre commande · livraison en attente",
            "Penjual membuka pesanan Anda · menunggu kiriman",
        ],
    ),
    (
        "buy-seated",
        [
            "El juez aceptó tu caso · ya puedes enviar tu dirección al vendedor",
            "قبل القاضي قضيتك · يمكنك الآن إرسال عنوانك إلى البائع",
            "Le juge a accepté votre dossier · vous pouvez envoyer votre adresse au vendeur",
            "Hakim telah menerima kasus Anda · kini Anda bisa mengirim alamat ke penjual",
        ],
    ),
    (
        "buy-delivered",
        [
            "El vendedor marcó la entrega · revisa y confirma, o pide el reembolso",
            "أبلغ البائع بالتسليم · افحص ثم أكّد الاستلام أو اطلب استرداد المال",
            "Le vendeur a livré · vérifiez, puis confirmez ou demandez un remboursement",
            "Penjual sudah mengirim · periksa, lalu konfirmasi atau minta dana kembali",
        ],
    ),
    (
        "mail-in",
        [
            "Correo nuevo en soporte",
            "رسالة بريد جديدة إلى الدعم",
            "Nouvel e-mail à l’assistance",
            "Email baru untuk layanan bantuan",
        ],
    ),
    (
        "buy-due",
        [
            "Queda menos de un día para confirmar la recepción",
            "بقي أقل من يوم لتأكيد الاستلام",
            "Il reste moins d’un jour pour confirmer la réception",
            "Kurang dari sehari untuk konfirmasi terima",
        ],
    ),
    (
        "buy-released",
        [
            "Pedido cerrado · el pago pasó al vendedor",
            "أُغلق الطلب · انتقل المبلغ إلى البائع",
            "Commande close · le paiement est versé au vendeur",
            "Pesanan selesai · uang dibayar ke penjual",
        ],
    ),
    (
        "buy-settled",
        [
            "Acuerdo aceptado · pedido cerrado",
            "تمت التسوية · أُغلق الطلب",
            "Accord conclu · commande close",
            "Damai tercapai · pesanan selesai",
        ],
    ),
    (
        "buy-ruled",
        [
            "El juez decidió · pedido cerrado",
            "أصدر القاضي قراره · أُغلق الطلب",
            "Le juge a tranché · commande close",
            "Hakim sudah memutus · pesanan selesai",
        ],
    ),
    (
        "buy-refunded",
        [
            "Pedido reembolsado y cerrado",
            "أُعيد المبلغ وأُغلق الطلب",
            "Commande remboursée et close",
            "Dana dikembalikan · pesanan selesai",
        ],
    ),
    (
        "buy-resigned",
        [
            "El juez renunció · pedido cerrado",
            "استقال القاضي · أُغلق الطلب",
            "Le juge s’est retiré · commande close",
            "Hakim mundur · pesanan selesai",
        ],
    ),
    (
        "buy-declined",
        [
            "Ningún juez aceptó el caso · reembolso completo",
            "لم يقبل أي قاضٍ القضية · أُعيد المبلغ كاملًا",
            "Aucun juge n’a pris l’affaire · remboursement intégral",
            "Tidak ada hakim yang menerima · dana kembali penuh",
        ],
    ),
    (
        "buy-undrawn",
        [
            "No se sorteó juez a tiempo · reembolso completo",
            "لم يُختر قاضٍ بالقرعة في الموعد · أُعيد المبلغ كاملًا",
            "Aucun juge tiré au sort à temps · remboursement intégral",
            "Hakim tidak terundi tepat waktu · dana kembali penuh",
        ],
    ),
    (
        "buy-lapsed",
        [
            "El juez no decidió a tiempo · pedido cerrado",
            "لم يصدر القاضي قراره في الموعد · أُغلق الطلب",
            "Le juge n’a pas tranché à temps · commande close",
            "Hakim tidak memutus tepat waktu · pesanan selesai",
        ],
    ),
    (
        "shop-new",
        [
            "Una tienda que sigues tiene algo nuevo",
            "متجر تتابعه أضاف منتجًا جديدًا",
            "Une boutique que vous suivez a une nouveauté",
            "Toko yang Anda ikuti punya barang baru",
        ],
    ),
    (
        "price-drop",
        [
            "Bajó de precio un artículo que guardaste",
            "انخفض سعر منتج حفظته",
            "Le prix d’un article enregistré a baissé",
            "Harga barang yang Anda simpan turun",
        ],
    ),
    (
        "restock",
        [
            "Volvió a haber existencias de un artículo que guardaste",
            "عاد منتج حفظته إلى المخزون",
            "Un article enregistré est de nouveau en stock",
            "Barang yang Anda simpan tersedia lagi",
        ],
    ),
    (
        "test",
        [
            "Las notificaciones están activas",
            "الإشعارات مفعّلة",
            "Les notifications sont activées",
            "Notifikasi sudah aktif",
        ],
    ),
    (
        "request",
        [
            "Tienes una solicitud de compra",
            "وصلك طلب شراء",
            "Vous avez reçu une demande d’achat",
            "Ada permintaan beli baru",
        ],
    ),
    (
        "parcel",
        [
            "Un comprador pide juntar y enviar",
            "طلب مشترٍ جمع طرده وإرساله",
            "Un acheteur demande le regroupement et l’envoi",
            "Pembeli minta barangnya digabung dan dikirim",
        ],
    ),
    (
        "order-paid",
        [
            "Un comprador pagó · abre el pedido",
            "دفع أحد المشترين · افتح الطلب",
            "Un acheteur a payé · ouvrez la commande",
            "Pembeli sudah membayar · buka pesanannya",
        ],
    ),
    (
        "order",
        ["Tienes un pedido nuevo", "لديك طلب جديد", "Vous avez une nouvelle commande", "Ada pesanan baru"],
    ),
    (
        "order-disputed",
        [
            "El comprador pidió un reembolso",
            "طلب المشتري استرداد المال",
            "L’acheteur demande un remboursement",
            "Pembeli meminta dana kembali",
        ],
    ),
    (
        "order-released",
        [
            "El comprador confirmó · el dinero ya es tuyo",
            "أكّد المشتري الاستلام · وصلك المبلغ",
            "L’acheteur a confirmé · l’argent est versé",
            "Pembeli mengonfirmasi · uang sudah dibayarkan",
        ],
    ),
    (
        "order-settled",
        [
            "Acuerdo aceptado · pedido cerrado",
            "تمت التسوية · أُغلق الطلب",
            "Accord conclu · commande close",
            "Damai tercapai · pesanan selesai",
        ],
    ),
    (
        "order-ruled",
        [
            "El juez decidió · pedido cerrado",
            "أصدر القاضي قراره · أُغلق الطلب",
            "Le juge a tranché · commande close",
            "Hakim sudah memutus · pesanan selesai",
        ],
    ),
    (
        "order-refunded",
        [
            "Pedido reembolsado y cerrado",
            "أُعيد المبلغ وأُغلق الطلب",
            "Commande remboursée et close",
            "Dana dikembalikan · pesanan selesai",
        ],
    ),
    (
        "order-resigned",
        [
            "El juez renunció · pedido cerrado",
            "استقال القاضي · أُغلق الطلب",
            "Le juge s’est retiré · commande close",
            "Hakim mundur · pesanan selesai",
        ],
    ),
    (
        "order-declined",
        [
            "Ningún juez aceptó el caso · reembolso completo",
            "لم يقبل أي قاضٍ القضية · أُعيد المبلغ كاملًا",
            "Aucun juge n’a pris l’affaire · remboursement intégral",
            "Tidak ada hakim yang menerima · dana kembali penuh",
        ],
    ),
    (
        "order-undrawn",
        [
            "No se sorteó juez a tiempo · reembolso completo",
            "لم يُختر قاضٍ بالقرعة في الموعد · أُعيد المبلغ كاملًا",
            "Aucun juge tiré au sort à temps · remboursement intégral",
            "Hakim tidak terundi tepat waktu · dana kembali penuh",
        ],
    ),
    (
        "order-lapsed",
        [
            "El juez no decidió a tiempo · pedido cerrado",
            "لم يصدر القاضي قراره في الموعد · أُغلق الطلب",
            "Le juge n’a pas tranché à temps · commande close",
            "Hakim tidak memutus tepat waktu · pesanan selesai",
        ],
    ),
    (
        "expiring",
        [
            "Un artículo tuyo está por vencer: renuévalo",
            "أحد منتجاتك على وشك الانتهاء، فجدّده",
            "Un de vos articles expire bientôt : renouvelez-le",
            "Barang Anda hampir kedaluwarsa: perpanjang",
        ],
    ),
    (
        "listed",
        [
            "Tu artículo fue aprobado",
            "قُبل منتجك",
            "Votre article est validé",
            "Barang Anda lolos peninjauan",
        ],
    ),
    (
        "rejected",
        [
            "Tu artículo no fue aprobado",
            "لم يُقبل منتجك",
            "Votre article n’a pas été validé",
            "Barang Anda tidak lolos peninjauan",
        ],
    ),
    (
        "agent-pass",
        [
            "Tu declaración de agente fue aprobada",
            "قُبل إعلانك كوكيل",
            "Votre déclaration d’agent est validée",
            "Pernyataan agen Anda lolos peninjauan",
        ],
    ),
    (
        "agent-reject",
        [
            "Tu declaración de agente no fue aprobada",
            "لم يُقبل إعلانك كوكيل",
            "Votre déclaration d’agent n’a pas été validée",
            "Pernyataan agen Anda tidak lolos peninjauan",
        ],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_speaks_each_language() {
        for (k, t) in &WORDS {
            for (l, w) in ["es", "ar", "fr", "id"].iter().zip(t) {
                assert_eq!(reminder(k, l), Some(*w));
                assert!(!w.is_empty());
            }
            assert_eq!(reminder(k, "en"), None);
        }
        let mut names: Vec<_> = WORDS.iter().map(|x| x.0).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), WORDS.len());
    }
}
