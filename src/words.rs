//! What reminders and the Telegram bot say in the languages the shop side is not written in
//! (spec §5.10). Only what a buyer hears: a reminder about a shop goes out in English.

/// A buyer's reminder in Spanish, Arabic or French; None for any other kind or language.
pub fn buyer(kind: &str, lang: &str) -> Option<&'static str> {
    let k = match lang {
        "es" => 0,
        "ar" => 1,
        "fr" => 2,
        _ => return None,
    };
    BUYER.iter().find(|(n, _)| *n == kind).map(|(_, t)| t[k])
}

const BUYER: [(&str, [&str; 3]); 25] = [
    ("message", ["Tienes un mensaje nuevo", "لديك رسالة جديدة", "Vous avez un nouveau message"]),
    (
        "quote",
        [
            "Un agente ha cotizado tu solicitud",
            "أرسل وكيل عرض سعر لطلبك",
            "Un agent a répondu à votre demande par un devis",
        ],
    ),
    (
        "declined",
        [
            "El agente no aceptó tu solicitud",
            "اعتذر الوكيل عن طلبك",
            "L’agent n’a pas accepté votre demande",
        ],
    ),
    (
        "place",
        [
            "Ya hay un agente que envía a tu país",
            "يوجد الآن وكيل يشحن إلى بلدك",
            "Un agent livre désormais dans votre pays",
        ],
    ),
    (
        "step-ordered",
        ["El agente ya hizo la compra", "أتمّ الوكيل عملية الشراء", "L’agent a passé la commande"],
    ),
    ("step-shipped", ["Tu compra va en camino", "بضاعتك في الطريق", "Vos articles sont en route"]),
    (
        "step-stored",
        [
            "Tu compra llegó al almacén del agente",
            "وصلت بضاعتك إلى مستودع الوكيل",
            "Vos articles sont arrivés à l’entrepôt de l’agent",
        ],
    ),
    (
        "step-checked",
        ["El agente revisó tu compra", "فحص الوكيل بضاعتك", "L’agent a vérifié vos articles"],
    ),
    ("step-sent", ["Tu paquete fue enviado", "تم إرسال طردك", "Votre colis a été expédié"]),
    ("step-customs", ["Tu paquete está en aduana", "طردك في الجمارك", "Votre colis est en douane"]),
    ("step-received", ["Tu paquete fue entregado", "تم تسليم طردك", "Votre colis a été livré"]),
    (
        "step-lost",
        [
            "Tu paquete figura como perdido · revisa el pedido",
            "أُبلغ عن فقدان طردك · راجع الطلب",
            "Votre colis est signalé perdu · consultez la commande",
        ],
    ),
    (
        "buy-opened",
        [
            "El vendedor abrió tu pedido · en espera de la entrega",
            "فتح البائع طلبك · بانتظار التسليم",
            "Le vendeur a ouvert votre commande · livraison en attente",
        ],
    ),
    (
        "buy-delivered",
        [
            "El vendedor marcó la entrega · revisa y confirma, o pide el reembolso",
            "أبلغ البائع بالتسليم · افحص ثم أكّد الاستلام أو اطلب استرداد المال",
            "Le vendeur a livré · vérifiez, puis confirmez ou demandez un remboursement",
        ],
    ),
    (
        "buy-due",
        [
            "Queda menos de un día para confirmar la recepción",
            "بقي أقل من يوم لتأكيد الاستلام",
            "Il reste moins d’un jour pour confirmer la réception",
        ],
    ),
    (
        "buy-released",
        [
            "Pedido cerrado · el pago pasó al vendedor",
            "أُغلق الطلب · انتقل المبلغ إلى البائع",
            "Commande close · le paiement est versé au vendeur",
        ],
    ),
    (
        "buy-settled",
        [
            "Acuerdo aceptado · pedido cerrado",
            "تمت التسوية · أُغلق الطلب",
            "Accord conclu · commande close",
        ],
    ),
    (
        "buy-ruled",
        [
            "El juez decidió · pedido cerrado",
            "أصدر القاضي قراره · أُغلق الطلب",
            "Le juge a tranché · commande close",
        ],
    ),
    (
        "buy-refunded",
        ["Pedido reembolsado y cerrado", "أُعيد المبلغ وأُغلق الطلب", "Commande remboursée et close"],
    ),
    (
        "buy-resigned",
        [
            "El juez renunció · pedido cerrado",
            "استقال القاضي · أُغلق الطلب",
            "Le juge s’est retiré · commande close",
        ],
    ),
    (
        "buy-lapsed",
        [
            "El juez no decidió a tiempo · pedido cerrado",
            "لم يصدر القاضي قراره في الموعد · أُغلق الطلب",
            "Le juge n’a pas tranché à temps · commande close",
        ],
    ),
    (
        "shop-new",
        [
            "Una tienda que sigues tiene algo nuevo",
            "متجر تتابعه أضاف منتجًا جديدًا",
            "Une boutique que vous suivez a une nouveauté",
        ],
    ),
    (
        "price-drop",
        [
            "Bajó de precio un artículo que guardaste",
            "انخفض سعر منتج حفظته",
            "Le prix d’un article enregistré a baissé",
        ],
    ),
    (
        "restock",
        [
            "Volvió a haber existencias de un artículo que guardaste",
            "عاد منتج حفظته إلى المخزون",
            "Un article enregistré est de nouveau en stock",
        ],
    ),
    (
        "test",
        ["Las notificaciones están activas", "الإشعارات مفعّلة", "Les notifications sont activées"],
    ),
];

/// What the bot answers in Spanish, Arabic or French; None for the other languages.
pub fn bot(kind: &str, lang: &str) -> Option<&'static str> {
    Some(match (lang, kind) {
        ("es", "linked") => "Vinculado. Las notificaciones de Akhuzan Market llegarán aquí. Envía /stop para desvincular.",
        ("es", "stopped") => "Desvinculado.",
        ("es", _) => "Abre este bot desde el enlace en Yo › Notificaciones de Akhuzan Market.",
        ("ar", "linked") => "تم الربط. ستصل إشعارات سوق أخوزان إلى هنا. أرسل ‎/stop لإلغاء الربط.",
        ("ar", "stopped") => "أُلغي الربط.",
        ("ar", _) => "افتح هذا البوت من الرابط في «حسابي › الإشعارات» في سوق أخوزان.",
        ("fr", "linked") => "Associé. Les notifications d’Akhuzan Market arriveront ici. Envoyez /stop pour dissocier.",
        ("fr", "stopped") => "Dissocié.",
        ("fr", _) => "Ouvrez ce bot depuis le lien dans Moi › Notifications sur Akhuzan Market.",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_buyer_kind_speaks_each_language() {
        for (k, t) in &BUYER {
            for (l, w) in ["es", "ar", "fr"].iter().zip(t) {
                assert_eq!(buyer(k, l), Some(*w));
                assert!(!w.is_empty());
            }
            assert_eq!(buyer(k, "en"), None);
        }
        assert_eq!(buyer("order", "es"), None, "a shop's reminder is in English");
        let mut names: Vec<_> = BUYER.iter().map(|x| x.0).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), BUYER.len());
        for l in ["es", "ar", "fr"] {
            assert!(["linked", "stopped", "how"].iter().all(|k| bot(k, l).is_some()));
        }
    }
}
