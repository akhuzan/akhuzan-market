"""卖家区、规则与公开数据几页，以及条款与隐私，在西班牙文、阿拉伯文、法文、印尼文里的文字；买家区的在 lang_pages.py。
Eravon 桌面版的卖家席只有中英文，这里提到它的按键时写英文名。"""

MORE = {
    'es': {
        'covenant': 'https://akhuzan.xyz/es/covenant.html', 'guild': 'https://akhuzan.xyz/es/', 'guildHost': 'akhuzan.xyz/es', 'sellA': 'Vender con un agente de IA',
        'sItems': 'Artículos', 'sShop': 'Tienda', 'doAgent': 'Ser agente', 'sell': 'Publicar artículo',
        't_sorders': 'Pedidos de la tienda', 't_smsgs': 'Consultas de compradores', 't_sshop': 'Tienda', 't_sell': 'Publicar artículo', 't_sparcels': 'Paquetes', 't_seller': 'Zona de vendedor', 't_rulings': 'Decisiones', 't_data': 'Datos abiertos', 't_promote': 'Ayudar a promocionar', 't_legal': 'Condiciones y privacidad',
        'how': 'Tipo', 'howPhys': 'Producto físico', 'howDig': 'Producto digital', 'howPhysS': 'Se envía al comprador', 'howDigS': 'Se entrega en los mensajes de Eravon', 'limit': 'Límite de pedidos (opcional)', 'limitP': 'Sin límite',
        'sellH': 'Publicar artículo', 'steps': ('Completar', 'Publicar en Eravon', 'Revisión', 'Publicado'),
        'img': 'Imágenes', 'name': 'Nombre del artículo', 'nameP': 'Auriculares con cancelación de ruido, nuevos', 'cat': 'Categoría', 'from': 'Sale de (opcional)', 'openL': 'Plazo de apertura (opcional)', 'hourU': 'horas',
        'openHint': 'Se fija por artículo; vacío son 24 horas, máximo 72. Si el pedido no se abre a tiempo, el comprador recupera todo; antes de la apertura puede cancelar cuando quiera. Deja activado “open on payment” en Eravon; en este sitio el comprador no abre los pedidos.',
        'descL': 'Descripción', 'descP': 'Estado, características y embalaje', 'delL': 'Notas adicionales (opcional)', 'delP': 'Lo que no cubren los términos públicos, como el embalaje o la aceptación',
        'nets': 'Redes', 'netsHint': 'Comisiones calculadas con el precio actual de la red; las cobra la red, no este sitio. El vendedor paga por publicar, abrir y marcar la entrega; el comprador, por pagar y confirmar.', 'price': 'Precio', 'dd': 'Entrega', 'cd': 'Confirmación', 'day': 'días', 'phased': 'Entregar por fases', 'addPhase': 'Añadir fase', 'tiers': 'Niveles de reembolso', 'addTier': 'Añadir nivel', 'ref': 'Intermediario', 'refNone': 'Ninguno', 'addImg': 'Añadir imagen', 'dl': 'Descargar paquete', 'preview': 'Vista previa',
        'tabS': 'Vender', 'startHS': 'Guía de venta', 'sellB': 'Publicar artículo', 'covB': 'Leer las normas',
        'seller': [('Crea una identidad de vendedor', 'Instala Eravon, crea una identidad en la parte de vendedor y pon tu propia billetera como dirección de cobro.', 'dlbtn'),
                   ('Vincula tu dirección de vendedor', 'Entra y vincula tu dirección de vendedor de Eravon en la zona de vendedor, una sola vez. El bloque que crea la página de venta nombra esta cuenta; el perfil y las consultas funcionan en cuanto un artículo está en cadena.', None),
                   ('Pon el depósito', 'Cada pedido toma un depósito de tu bóveda al abrirse y lo devuelve al cerrarse. Según la tarifa actual del gremio es el 7,5 % del precio: 7,5 USDC para un artículo de 100 USDC, por cada pedido abierto a la vez. Ten también algo de ETH para las comisiones de red. Sin depósito suficiente no se abre.', None),
                   ('Publica un artículo', 'Completa los datos, elige redes, descarga el paquete y publícalo en Eravon. La página lee la cadena cada segundo y lo compara con el paquete; aparece al aprobarse.', 'sellbtn'),
                   ('Activa los mensajes', 'En Eravon, activa “Receive case messages” en Settings › Messages and notifications. Al abrirse el pedido el comprador envía ahí su dirección, y ahí entregas tú los comprobantes.', None),
                   ('Recibe y abre pedidos', 'De forma predeterminada el pedido se abre al recibirse el pago, con 24 horas de plazo, y el comprador no puede abrirlo. Cuando alguien paga, el pedido aparece en «Por abrir» en tu página de pedidos: copia el recibo y elige “Paste receipt” en Orders, en Eravon. Si vence el plazo, el comprador recupera todo.', None),
                   ('Existencias', 'Si la cantidad es limitada, pon las unidades en Artículos › Existencias y el mismo número en “orders left” de Eravon. Ambos bajan al abrirse pedidos; al agotarse, Eravon retira el artículo y el sitio muestra que no quedan.', None),
                   ('Envía', 'Al abrirse el pedido, lee la dirección en los mensajes, envía según las condiciones y entrega los comprobantes. Si falta la dirección, pídela ahí.', None),
                   ('Cuando un comprador pide un reembolso', 'Aquí no hay reembolsos sin motivo. El comprador deposita antes el 5 % del precio, la misma tasa de litigio que depositaste al abrir el pedido. El juez mira las pruebas de ambos y paga quien no tenga razón. Guarda los comprobantes de envío y revisión.', None),
                   ('Lo que no se puede vender', 'Lo que figura en los puntos R1 a R10 de las normas. Las tarjetas regalo y créditos de juego entran en R1.', 'covbtn')],
        'agentS': [('Instalar', 'Copia este texto para tu agente de IA.', 'deploy'),
                   ('Conectar el sitio', 'Con el texto de abajo tu agente puede leer solicitudes, crear bloques y consultar pedidos. Crea la clave con «Nueva clave»; se revoca en Yo › Seguridad.', 'mcp'),
                   ('Cobro y depósito', 'Usa tu propia billetera como dirección de cobro y deja en la dirección del agente solo el depósito necesario.', None),
                   ('Confirmar lo que envía', 'El agente espera tu permiso antes de publicar, marcar una entrega, reembolsar o llegar a un acuerdo.', None),
                   ('Abrir pedidos sin ti', 'El agente puede recoger recibos de este sitio cada pocos minutos y abrir los pedidos. El texto está en «Por abrir», en tu página de pedidos, y en el que recibes al publicar.', None),
                   ('Pasar a tu dispositivo', 'Instala Eravon y cambia la clave; tu identidad y tus registros se conservan.', None)],
        'faqS': [('¿Cómo me hago agente de compra?', 'Envía una declaración en «Ser agente»: las plataformas, tu recargo y los comprobantes que entregas. Al aprobarse apareces en la lista, y en esa página verás los enlaces de los compradores para cotizarlos.'),
                 ('¿Qué precio pongo?', 'El recargo lo decides tú; el sitio no fija ninguno. El comprador ve el precio de la plataforma junto a tu cotización en USDC.'),
                 ('¿Cómo recibo pedidos del extranjero?', 'En tu declaración marca «Internacional», elige destinos y vías e indica tu transitario. Si solo envías al extranjero, no marques «En China». Cada solicitud lleva su destino. Completa la tabla de tarifas de envío para que el comprador vea el total hasta su puerta.'),
                 ('¿Cómo cotizo un pedido del extranjero?', 'De dos formas. A un solo precio: artículo y envío juntos, y un error de peso corre por tu cuenta; sirve para un artículo. Primero el artículo: cotiza cada uno con la tarifa de envío; cuando estén en tu almacén y el comprador pida empacar, pesa y cotiza el envío. Todo se cobra cuando recibe.'),
                 ('¿Dónde envío las fotos de la revisión?', 'En los mensajes del pedido en Eravon: el embalaje al llegar, el artículo y accesorios, la balanza y la etiqueta al enviarlo. Sirven como prueba ante el juez; guárdalas en cada pedido.'),
                 ('¿Qué no se puede enviar?', 'Compruébalo según las reglas del destino y del transportista: baterías, líquidos, polvos, alimentos y medicinas cambian según el país. Lo que no se entregue o la aduana retenga o devuelva se reembolsa según los niveles.'),
                 ('¿Cuánto cuesta vender?', 'El sitio no cobra por publicar ni por mostrar, no cobra comisión y no vende posiciones. Las cuotas del juez salen de tu depósito según su tarifa, más la comisión de red.'),
                 ('¿Cuánto depósito necesita un pedido?', 'El importe del pedido por la suma de las cuotas de disponibilidad y litigio. La línea del depósito en la página del artículo lo muestra. Se toma de tu bóveda al abrirse; sin fondos suficientes no se abre.'),
                 ('¿Qué mira la revisión?', 'Que el artículo no esté en los puntos R1 a R10, que fotos y texto coincidan con él y que haya información suficiente. Una versión con contenido ya aprobado conserva la aprobación.'),
                 ('¿Cómo cambio o retiro un artículo?', 'Pulsa Editar en Artículos, descarga el nuevo paquete y publícalo en Eravon; conserva su número y sus reseñas. Si solo cambian precio, existencias, envío o redes, no hace falta otra revisión. Retira la versión anterior en Eravon. Los pedidos hechos no cambian.'),
                 ('¿En cuántas redes puedo publicar?', 'En Base, OP Mainnet y Ethereum, también a la vez: una publicación y un depósito por red.'),
                 ('¿Qué hago cuando alguien paga?', 'Copia el recibo en «Por abrir», en tu página de pedidos, y elige “Paste receipt” en Orders, en Eravon, dentro del plazo. Después entrega según las condiciones y marca la entrega. Si vence el plazo sin abrirse, el comprador puede recuperar el dinero.'),
                 ('¿Cuándo cobro?', 'Cuando el comprador confirma, en tu dirección de cobro. Si vence el plazo de confirmación sin respuesta, puedes cerrar el pedido según las condiciones.'),
                 ('Un comprador pidió el reembolso.', 'Aquí no hay reembolsos sin motivo. El comprador deposita antes el 5 % del precio, la misma tasa de litigio que depositaste al abrir el pedido; el juez mira las pruebas de ambos, decide según los niveles y paga quien no tenga razón. Antes de la decisión puedes reembolsar o proponer un acuerdo que firme el comprador, y la tasa de tu depósito vuelve a ti.'),
                 ('¿Puedo subir mi tienda en la lista?', 'El servidor ordena con código público, sin contar ventas, clics ni reseñas. El sitio no vende posiciones.')],
    },
    'fr': {
        'covenant': 'https://akhuzan.xyz/fr/covenant.html', 'guild': 'https://akhuzan.xyz/fr/', 'guildHost': 'akhuzan.xyz/fr', 'sellA': 'Vendre avec un agent IA',
        'sItems': 'Articles', 'sShop': 'Boutique', 'doAgent': 'Devenir agent', 'sell': 'Vendre un article',
        't_sorders': 'Commandes de la boutique', 't_smsgs': 'Questions des acheteurs', 't_sshop': 'Boutique', 't_sell': 'Vendre un article', 't_sparcels': 'Colis', 't_seller': 'Espace vendeur', 't_rulings': 'Décisions', 't_data': 'Données ouvertes', 't_promote': 'Aider à promouvoir', 't_legal': 'Conditions et confidentialité',
        'how': 'Type', 'howPhys': 'Produit physique', 'howDig': 'Produit numérique', 'howPhysS': 'Expédié à l’acheteur', 'howDigS': 'Remis dans les messages Eravon', 'limit': 'Limite de commandes (facultatif)', 'limitP': 'Sans limite',
        'sellH': 'Vendre un article', 'steps': ('Remplir', 'Publier dans Eravon', 'Vérification', 'En ligne'),
        'img': 'Images', 'name': 'Nom de l’article', 'nameP': 'Casque à réduction de bruit, neuf', 'cat': 'Catégorie', 'from': 'Expédié de (facultatif)', 'openL': 'Délai d’ouverture (facultatif)', 'hourU': 'heures',
        'openHint': 'Fixé par article ; vide, il est de 24 heures, 72 au plus. Si la commande n’est pas ouverte à temps, l’acheteur récupère tout ; avant l’ouverture, il peut annuler à tout moment. Laissez « open on payment » activé dans Eravon ; sur ce site, l’acheteur n’ouvre pas les commandes.',
        'descL': 'Description', 'descP': 'État, caractéristiques et emballage', 'delL': 'Notes complémentaires (facultatif)', 'delP': 'Ce que les conditions publiques ne disent pas : emballage, critères d’acceptation',
        'nets': 'Réseaux', 'netsHint': 'Frais estimés au prix actuel du réseau et perçus par lui, pas par ce site. Le vendeur paie pour publier, ouvrir et déclarer la livraison ; l’acheteur pour payer et confirmer.', 'price': 'Prix', 'dd': 'Livraison', 'cd': 'Confirmation', 'day': 'jours', 'phased': 'Livrer par étapes', 'addPhase': 'Ajouter une étape', 'tiers': 'Paliers de remboursement', 'addTier': 'Ajouter un palier', 'ref': 'Intermédiaire', 'refNone': 'Aucun', 'addImg': 'Ajouter une image', 'dl': 'Télécharger le paquet', 'preview': 'Aperçu',
        'tabS': 'Vendre', 'startHS': 'Guide du vendeur', 'sellB': 'Vendre un article', 'covB': 'Lire les règles',
        'seller': [('Créez une identité de vendeur', 'Installez Eravon, créez une identité côté vendeur et indiquez votre propre portefeuille comme adresse de versement.', 'dlbtn'),
                   ('Associez votre adresse de vendeur', 'Connectez-vous et associez votre adresse de vendeur Eravon dans l’espace vendeur, une seule fois. Le bloc créé par la page de vente nomme ce compte ; le profil et les questions fonctionnent dès qu’un article est sur la chaîne.', None),
                   ('Alimentez le dépôt', 'Chaque commande prélève un dépôt dans votre coffre à l’ouverture et le rend à la clôture. Au tarif actuel de la guilde, il vaut 7,5 % du prix : 7,5 USDC pour un article à 100 USDC, pour chaque commande ouverte en même temps. Gardez aussi un peu d’ETH pour les frais de réseau. Sans dépôt suffisant, elle ne s’ouvre pas.', None),
                   ('Publiez un article', 'Remplissez la fiche, choisissez les réseaux, téléchargez le paquet et publiez-le dans Eravon. La page lit la chaîne chaque seconde et compare avec le paquet ; l’article est en ligne une fois validé.', 'sellbtn'),
                   ('Activez les messages', 'Dans Eravon, activez « Receive case messages » sous Settings › Messages and notifications. À l’ouverture, l’acheteur y envoie son adresse, et vous y remettez les justificatifs.', None),
                   ('Recevez et ouvrez les commandes', 'Par défaut, la commande s’ouvre au paiement, dans un délai de 24 heures, et l’acheteur ne peut pas l’ouvrir. Après un paiement, elle apparaît sous « À ouvrir » dans vos commandes : copiez le reçu et choisissez « Paste receipt » sous Orders dans Eravon. Passé le délai, l’acheteur récupère tout.', None),
                   ('Stock', 'Si la quantité est limitée, indiquez les pièces sous Articles › Stock et le même nombre dans « orders left » d’Eravon. Les deux baissent à chaque ouverture ; à zéro, Eravon retire l’article et le site l’affiche épuisé.', None),
                   ('Expédiez', 'Après l’ouverture, lisez l’adresse dans les messages, expédiez selon les conditions et remettez les justificatifs. Si l’adresse manque, demandez-la au même endroit.', None),
                   ('Quand un acheteur demande un remboursement', 'Ici, aucun remboursement sans motif. L’acheteur dépose d’abord 5 % du prix, les mêmes frais de litige que vous avez déposés à l’ouverture. Le juge examine les preuves des deux côtés et celui qui a tort paie. Gardez vos preuves d’envoi et de contrôle.', None),
                   ('Ce qui ne peut pas être vendu', 'Tout ce que visent les points R1 à R10 des règles. Cartes cadeaux et crédits de jeu relèvent de R1.', 'covbtn')],
        'agentS': [('Installer', 'Copiez ce texte pour votre agent IA.', 'deploy'),
                   ('Connecter le site', 'Avec le texte ci-dessous, votre agent lit les demandes, crée les blocs et consulte les commandes. Créez le jeton avec « Nouveau jeton » ; il se révoque sous Moi › Sécurité.', 'mcp'),
                   ('Versement et dépôt', 'Prenez votre propre portefeuille comme adresse de versement et ne laissez à l’adresse de l’agent que le dépôt nécessaire.', None),
                   ('Valider ses envois', 'L’agent attend votre accord avant de publier, déclarer une livraison, rembourser ou conclure un accord.', None),
                   ('Ouvrir sans vous', 'L’agent peut relever les reçus sur ce site toutes les quelques minutes et ouvrir les commandes. Le texte se trouve sous « À ouvrir » dans vos commandes et dans celui remis à la publication.', None),
                   ('Passer sur votre appareil', 'Installez Eravon et changez la clé ; votre identité et vos données sont conservées.', None)],
        'faqS': [('Comment devenir agent d’achat ?', 'Envoyez une déclaration sous « Devenir agent » : vos plateformes, votre commission et vos justificatifs. Une fois validé, vous figurez dans la liste et les liens des acheteurs s’affichent sur cette page.'),
                 ('Quel prix fixer ?', 'La commission est à vous ; le site n’en impose aucune. L’acheteur voit le prix de la plateforme à côté de votre devis en USDC.'),
                 ('Comment recevoir des commandes de l’étranger ?', 'Dans la déclaration, cochez « International », choisissez destinations et voies et indiquez votre transitaire. Si vous n’envoyez qu’à l’étranger, ne cochez pas « En Chine ». Chaque demande porte sa destination. Remplissez les tarifs de transport pour que l’acheteur voie le total jusque chez lui.'),
                 ('Comment chiffrer une commande de l’étranger ?', 'De deux façons. Un seul prix : article et transport ensemble, une erreur de poids étant à votre charge ; pour un seul article. L’article d’abord : chiffrez chacun avec le tarif de transport ; quand ils sont à l’entrepôt et que l’acheteur demande l’envoi, pesez et chiffrez le transport. Tout est versé après la réception.'),
                 ('Où envoyer les photos de contrôle ?', 'Dans les messages de la commande sur Eravon : l’emballage à l’arrivée, l’article et ses accessoires, la balance et l’étiquette d’envoi. Elles servent de preuve devant le juge ; gardez-les pour chaque commande.'),
                 ('Qu’est-ce qui ne peut pas être envoyé ?', 'Vérifiez les règles du pays et du transporteur : batteries, liquides, poudres, aliments et médicaments varient selon le pays. Ce qui n’est pas livré, ou que la douane retient ou renvoie, est remboursé selon les paliers.'),
                 ('Combien coûte la vente ?', 'Le site ne prend ni frais d’annonce ni commission et ne vend aucun emplacement. Les frais du juge sortent de votre dépôt selon son tarif, plus les frais de réseau.'),
                 ('Quel dépôt faut-il ?', 'Le montant de la commande multiplié par la somme des taux d’astreinte et de litige. La ligne du dépôt sur la page de l’article l’indique. Il est prélevé dans votre coffre à l’ouverture ; s’il manque, la commande ne s’ouvre pas.'),
                 ('Que regarde la vérification ?', 'Que l’article ne relève pas de R1 à R10, que photos et texte lui correspondent et que l’information suffise. Une version au contenu déjà validé garde sa validation.'),
                 ('Comment modifier ou retirer un article ?', 'Choisissez Modifier sous Articles, téléchargez le nouveau paquet et publiez-le dans Eravon ; numéro et avis sont conservés. Si seuls prix, stock, transport ou réseaux changent, pas de nouvelle vérification. Retirez l’ancienne version dans Eravon. Les commandes passées ne changent pas.'),
                 ('Sur combien de réseaux publier ?', 'Base, OP Mainnet et Ethereum, tous à la fois si vous voulez : une annonce et un dépôt par réseau.'),
                 ('Que faire quand un acheteur paie ?', 'Copiez le reçu sous « À ouvrir » dans vos commandes, choisissez « Paste receipt » sous Orders dans Eravon avant la fin du délai, puis livrez selon les conditions et déclarez la livraison. Passé le délai sans ouverture, l’acheteur peut récupérer l’argent.'),
                 ('Quand suis-je payé ?', 'Quand l’acheteur confirme, à votre adresse de versement. Si le délai de confirmation passe sans réponse, vous pouvez clore la commande selon les conditions.'),
                 ('Un acheteur demande un remboursement.', 'Ici, aucun remboursement sans motif. L’acheteur dépose d’abord 5 % du prix, les mêmes frais de litige que vous avez déposés à l’ouverture ; le juge examine les preuves des deux côtés, tranche selon les paliers, et celui qui a tort paie. Avant la décision, vous pouvez rembourser ou proposer un accord à signer par l’acheteur, et les frais de votre dépôt vous reviennent.'),
                 ('Puis-je faire monter ma boutique ?', 'Le serveur classe avec un code public, sans compter ventes, clics ni avis. Le site ne vend aucun emplacement.')],
    },
    'id': {
        'covenant': 'https://akhuzan.xyz/id/covenant.html', 'guild': 'https://akhuzan.xyz/id/', 'guildHost': 'akhuzan.xyz/id', 'sellA': 'Jual lewat agen AI',
        'sItems': 'Barang', 'sShop': 'Toko', 'doAgent': 'Jadi agen', 'sell': 'Jual barang',
        't_sorders': 'Pesanan toko', 't_smsgs': 'Pertanyaan pembeli', 't_sshop': 'Toko', 't_sell': 'Jual barang', 't_sparcels': 'Paket', 't_seller': 'Area penjual', 't_rulings': 'Putusan', 't_data': 'Data terbuka', 't_promote': 'Bantu promosi', 't_legal': 'Ketentuan dan privasi',
        'how': 'Jenis', 'howPhys': 'Barang fisik', 'howDig': 'Barang digital', 'howPhysS': 'Dikirim ke pembeli', 'howDigS': 'Diserahkan lewat pesan Eravon', 'limit': 'Batas pesanan (opsional)', 'limitP': 'Tanpa batas',
        'sellH': 'Jual barang', 'steps': ('Isi data', 'Tayangkan di Eravon', 'Peninjauan', 'Tayang'),
        'img': 'Gambar', 'name': 'Nama barang', 'nameP': 'Headphone peredam bising, baru', 'cat': 'Kategori', 'from': 'Dikirim dari (opsional)', 'openL': 'Tenggat pembukaan (opsional)', 'hourU': 'jam',
        'openHint': 'Diatur per barang; jika kosong 24 jam, paling lama 72. Jika pesanan tidak dibuka tepat waktu, uang pembeli kembali penuh; sebelum dibuka, pembeli bisa membatalkan kapan saja. Biarkan “open on payment” menyala di Eravon; di situs ini pembeli tidak membuka pesanan.',
        'descL': 'Deskripsi', 'descP': 'Kondisi, spesifikasi, dan kemasan', 'delL': 'Catatan tambahan (opsional)', 'delP': 'Hal di luar ketentuan publik, misalnya kemasan dan syarat penerimaan',
        'nets': 'Jaringan', 'netsHint': 'Biaya dihitung dengan harga jaringan saat ini dan dipungut jaringan, bukan situs ini. Penjual membayar untuk menayangkan, membuka, dan menandai terkirim; pembeli untuk membayar dan mengonfirmasi.', 'price': 'Harga', 'dd': 'Pengiriman', 'cd': 'Konfirmasi', 'day': 'hari', 'phased': 'Serahkan bertahap', 'addPhase': 'Tambah tahap', 'tiers': 'Tingkat pengembalian dana', 'addTier': 'Tambah tingkat', 'ref': 'Perantara', 'refNone': 'Tidak ada', 'addImg': 'Tambah gambar', 'dl': 'Unduh paket', 'preview': 'Pratinjau',
        'tabS': 'Jual', 'startHS': 'Panduan penjual', 'sellB': 'Jual barang', 'covB': 'Baca aturan',
        'seller': [('Buat identitas penjual', 'Pasang Eravon, buat identitas di sisi penjual, dan isi dompet Anda sendiri sebagai alamat pembayaran.', 'dlbtn'),
                   ('Hubungkan alamat penjual', 'Masuk dan hubungkan alamat penjual Eravon Anda di area penjual, cukup sekali. Blok yang dibuat halaman jual menyebut akun ini; profil toko dan pertanyaan aktif begitu ada barang di rantai.', None),
                   ('Isi deposit', 'Tiap pesanan mengambil deposit dari brankas Anda saat dibuka dan mengembalikannya saat selesai. Menurut tarif serikat saat ini besarnya 7,5% dari harga: 7,5 USDC untuk barang 100 USDC, untuk setiap pesanan yang berjalan bersamaan. Siapkan juga sedikit ETH untuk biaya jaringan. Jika kurang, pesanan tidak bisa dibuka.', None),
                   ('Tayangkan barang', 'Isi datanya, pilih jaringan, unduh paket, lalu tayangkan di Eravon. Halaman membaca rantai tiap detik dan mencocokkannya dengan paket; barang tampil setelah lolos.', 'sellbtn'),
                   ('Nyalakan pesan', 'Di Eravon, nyalakan “Receive case messages” di Settings › Messages and notifications. Setelah pesanan dibuka, pembeli mengirim alamatnya di sana, dan Anda menyerahkan bukti di sana juga.', None),
                   ('Terima dan buka pesanan', 'Bawaannya pesanan dibuka begitu dibayar, tenggatnya 24 jam, dan pembeli tidak bisa membukanya. Setelah pembeli membayar, pesanan muncul di “Menunggu dibuka” pada halaman pesanan: salin tanda terimanya lalu pilih “Paste receipt” di Orders pada Eravon. Jika tenggat lewat, uang pembeli kembali penuh.', None),
                   ('Stok', 'Untuk barang terbatas, isi sisa barang di Barang › Stok dan angka yang sama di “orders left” pada Eravon. Keduanya berkurang saat pesanan dibuka; jika habis, Eravon menarik barangnya dan situs menampilkan habis.', None),
                   ('Kirim', 'Setelah pesanan dibuka, baca alamat di pesan, kirim sesuai ketentuan, dan serahkan buktinya. Jika alamat belum ada, minta di sana.', None),
                   ('Saat pembeli meminta dana kembali', 'Di sini tidak ada pengembalian dana tanpa alasan. Pembeli lebih dulu menaruh 5% dari harga, sama dengan biaya perkara yang Anda taruh saat pesanan dibuka. Hakim melihat bukti kedua pihak dan yang salah yang membayar. Simpan bukti pengiriman dan pemeriksaan.', None),
                   ('Yang tidak boleh dijual', 'Semua yang tercantum di butir R1 sampai R10 pada aturan. Kartu hadiah dan kredit gim termasuk R1.', 'covbtn')],
        'agentS': [('Pasang', 'Salin teks ini untuk agen AI Anda.', 'deploy'),
                   ('Hubungkan situs', 'Dengan teks di bawah, agen Anda bisa membaca permintaan, membuat blok, dan melihat pesanan. Buat tokennya lewat “Token baru”; cabut di Saya › Keamanan.', 'mcp'),
                   ('Pembayaran dan deposit', 'Pakai dompet Anda sendiri sebagai alamat pembayaran, dan simpan hanya deposit yang diperlukan di alamat agen.', None),
                   ('Setujui yang dikirim', 'Agen menunggu persetujuan Anda sebelum menayangkan, menandai terkirim, mengembalikan dana, atau berdamai.', None),
                   ('Buka pesanan tanpa Anda', 'Agen bisa mengambil tanda terima dari situs ini tiap beberapa menit dan membuka pesanannya. Teksnya ada di “Menunggu dibuka” pada halaman pesanan dan pada teks penayangan.', None),
                   ('Pindah ke perangkat Anda', 'Pasang Eravon dan ganti kuncinya; identitas dan catatan Anda tetap ada.', None)],
        'faqS': [('Bagaimana menjadi agen pembelian?', 'Kirim pernyataan di “Jadi agen”: platform, biaya jasa, dan bukti yang Anda serahkan. Setelah lolos Anda masuk daftar agen, dan tautan dari pembeli tampil di halaman itu untuk ditawar.'),
                 ('Berapa harga yang saya pasang?', 'Biaya jasa Anda tentukan sendiri; situs tidak menetapkannya. Pembeli melihat harga platform di samping penawaran USDC Anda.'),
                 ('Bagaimana menerima pesanan dari luar negeri?', 'Di pernyataan, centang “Internasional”, pilih tujuan dan jalur, dan sebutkan jasa pengiriman Anda. Jika hanya mengirim ke luar negeri, jangan centang “Tiongkok”. Tiap permintaan memuat tujuannya. Isi tarif ongkir supaya pembeli melihat total sampai rumah.'),
                 ('Bagaimana menawar pesanan dari luar negeri?', 'Ada dua cara. Satu harga: barang dan ongkir sekaligus, salah taksir berat Anda yang menanggung; cocok untuk satu barang. Barang dulu: tawar tiap barang beserta tarif ongkirnya; setelah sampai di gudang dan pembeli meminta dikemas, timbang dan tawarkan ongkirnya. Semuanya dibayarkan setelah pembeli menerima.'),
                 ('Ke mana foto pemeriksaan dikirim?', 'Lewat pesan pesanan di Eravon: kemasan saat tiba, barang dan kelengkapannya, angka timbangan, dan label saat dikirim. Semuanya menjadi bukti di depan hakim; simpan untuk tiap pesanan.'),
                 ('Apa yang tidak boleh dikirim?', 'Periksa aturan negara tujuan dan jasa pengiriman: baterai, cairan, bubuk, makanan, dan obat berbeda di tiap negara. Yang tidak sampai, atau ditahan atau dikembalikan bea cukai, dananya dikembalikan menurut tingkatnya.'),
                 ('Berapa biaya berjualan?', 'Situs tidak memungut biaya tayang atau komisi dan tidak menjual posisi. Biaya hakim diambil dari deposit Anda menurut tarifnya, ditambah biaya jaringan.'),
                 ('Berapa deposit satu pesanan?', 'Nilai pesanan dikali jumlah persentase biaya siaga dan biaya perkara. Baris deposit di halaman barang menampilkannya. Deposit diambil dari brankas saat pesanan dibuka; jika kurang, tidak bisa dibuka.'),
                 ('Apa yang diperiksa saat peninjauan?', 'Barangnya di luar butir R1 sampai R10, foto dan teks sesuai barangnya, dan informasinya cukup. Versi yang isinya sudah lolos tetap lolos.'),
                 ('Bagaimana mengubah atau menarik barang?', 'Pilih Ubah di Barang, unduh paket baru, lalu tayangkan di Eravon; nomor dan ulasannya tetap. Jika hanya harga, stok, ongkir, atau jaringan yang berubah, tidak perlu ditinjau lagi. Tarik versi lama di Eravon. Pesanan yang sudah ada tidak berubah.'),
                 ('Bisa tayang di berapa jaringan?', 'Base, OP Mainnet, dan Ethereum, boleh sekaligus: satu penayangan dan satu deposit per jaringan.'),
                 ('Apa yang dilakukan setelah pembeli membayar?', 'Salin tanda terima di “Menunggu dibuka” pada halaman pesanan, pilih “Paste receipt” di Orders pada Eravon sebelum tenggat, lalu kirim sesuai ketentuan dan tandai terkirim. Jika tenggat lewat tanpa dibuka, pembeli bisa mengambil uangnya kembali.'),
                 ('Kapan saya dibayar?', 'Saat pembeli mengonfirmasi, ke alamat pembayaran Anda. Jika masa konfirmasi lewat tanpa jawaban, Anda bisa menutup pesanan menurut ketentuan.'),
                 ('Pembeli meminta dana kembali.', 'Di sini tidak ada pengembalian dana tanpa alasan. Pembeli lebih dulu menaruh 5% dari harga, sama dengan biaya perkara yang Anda taruh saat pesanan dibuka; hakim melihat bukti kedua pihak, memutus menurut tingkatnya, dan yang salah yang membayar. Sebelum putusan, Anda bisa mengembalikan dana atau menawarkan damai untuk ditandatangani pembeli, dan biaya perkara dalam deposit kembali kepada Anda.'),
                 ('Bisakah menaikkan posisi toko saya?', 'Server mengurutkan dengan kode publik, tanpa menghitung penjualan, klik, atau ulasan. Situs tidak menjual posisi.')],
    },
    'ar': {
        'covenant': 'https://akhuzan.xyz/ar/covenant.html', 'guild': 'https://akhuzan.xyz/ar/', 'guildHost': 'akhuzan.xyz/ar', 'sellA': 'البيع عبر وكيل ذكاء اصطناعي',
        'sItems': 'المنتجات', 'sShop': 'المتجر', 'doAgent': 'كن وكيلًا', 'sell': 'اعرض منتجًا',
        't_sorders': 'طلبات المتجر', 't_smsgs': 'أسئلة المشترين', 't_sshop': 'المتجر', 't_sell': 'اعرض منتجًا', 't_sparcels': 'الطرود', 't_seller': 'قسم البائع', 't_rulings': 'القرارات', 't_data': 'بيانات مفتوحة', 't_promote': 'ساعد في الترويج', 't_legal': 'الشروط والخصوصية',
        'how': 'النوع', 'howPhys': 'منتج ملموس', 'howDig': 'منتج رقمي', 'howPhysS': 'يُشحن إلى المشتري', 'howDigS': 'يُسلّم في رسائل Eravon', 'limit': 'حد الطلبات (اختياري)', 'limitP': 'بلا حد',
        'sellH': 'اعرض منتجًا', 'steps': ('املأ البيانات', 'انشر في Eravon', 'المراجعة', 'معروض'),
        'img': 'الصور', 'name': 'اسم المنتج', 'nameP': 'سماعات عازلة للضوضاء، جديدة', 'cat': 'القسم', 'from': 'يُشحن من (اختياري)', 'openL': 'مهلة الفتح (اختياري)', 'hourU': 'ساعة',
        'openHint': 'تُحدد لكل منتج، وإن تُركت فارغة فهي 24 ساعة، والحد 72. إذا لم يُفتح الطلب في موعده استرد المشتري ماله كاملًا، وله أن يلغي متى شاء قبل الفتح. أبقِ “open on payment” مفعّلًا في Eravon، فالمشتري لا يفتح الطلبات في هذا الموقع.',
        'descL': 'الوصف', 'descP': 'الحالة والمواصفات والتغليف', 'delL': 'ملاحظات إضافية (اختياري)', 'delP': 'ما لا تذكره الشروط المعلنة، كالتغليف ومعايير القبول',
        'nets': 'الشبكات', 'netsHint': 'رسوم مقدّرة بسعر الشبكة الآن، تأخذها الشبكة لا هذا الموقع. يدفع البائع للنشر وفتح الطلب وتسجيل التسليم، ويدفع المشتري للدفع وتأكيد الاستلام.', 'price': 'السعر', 'dd': 'التسليم', 'cd': 'التأكيد', 'day': 'أيام', 'phased': 'التسليم على مراحل', 'addPhase': 'إضافة مرحلة', 'tiers': 'درجات الاسترداد', 'addTier': 'إضافة درجة', 'ref': 'الوسيط', 'refNone': 'لا يوجد', 'addImg': 'إضافة صورة', 'dl': 'تنزيل الحزمة', 'preview': 'معاينة',
        'tabS': 'البيع', 'startHS': 'دليل البائع', 'sellB': 'اعرض منتجًا', 'covB': 'اقرأ القواعد',
        'seller': [('أنشئ هوية بائع', 'ثبّت Eravon وأنشئ هوية في جهة البائع، واجعل محفظتك الخاصة عنوان الاستلام.', 'dlbtn'),
                   ('اربط عنوان البائع', 'سجّل الدخول واربط عنوان البائع في Eravon من قسم البائع، مرة واحدة. تذكر الكتلة التي تنشئها صفحة البيع هذا الحساب، فيعمل ملف المتجر والأسئلة فور ظهور منتج على السلسلة.', None),
                   ('موّل الضمان', 'يأخذ كل طلب ضمانًا من خزنتك عند فتحه ويعيده عند إغلاقه. وهو بحسب تسعيرة النقابة الحالية 7.5% من السعر: 7.5 USDC لسلعة سعرها 100 USDC، لكل طلب مفتوح في الوقت نفسه. واحتفظ أيضًا بقليل من ETH لرسوم الشبكة. ولا يُفتح الطلب إن لم يكفِ الضمان.', None),
                   ('اعرض منتجًا', 'املأ البيانات واختر الشبكات ونزّل الحزمة وانشرها في Eravon. تقرأ الصفحة السلسلة كل ثانية وتطابقها مع الحزمة، ويظهر المنتج بعد قبوله.', 'sellbtn'),
                   ('فعّل الرسائل', 'في Eravon فعّل “Receive case messages” من Settings › Messages and notifications. بعد فتح الطلب يرسل المشتري عنوانه هناك، وهناك تسلّم أنت الإثباتات.', None),
                   ('استقبل الطلبات وافتحها', 'الافتراضي أن يُفتح الطلب عند الدفع خلال 24 ساعة، ولا يفتحه المشتري. بعد الدفع يظهر الطلب تحت «بانتظار الفتح» في صفحة طلباتك: انسخ الإيصال واختر “Paste receipt” من Orders في Eravon. وإذا انقضت المهلة استرد المشتري ماله كاملًا.', None),
                   ('المخزون', 'إذا كانت الكمية محدودة فاكتب العدد في «المنتجات › المخزون» والعدد نفسه في “orders left” داخل Eravon. ينقص الاثنان مع فتح الطلبات، وعند النفاد يزيل Eravon المنتج ويظهر هنا أنه نفد.', None),
                   ('اشحن', 'بعد فتح الطلب اقرأ العنوان في الرسائل واشحن وفق الشروط وسلّم الإثباتات. وإن لم يصل العنوان فاطلبه هناك.', None),
                   ('عندما يطلب المشتري الاسترداد', 'لا استرداد هنا بلا سبب. يودع المشتري أولًا 5% من الثمن، وهو رسم التقاضي نفسه الذي أودعته عند فتح الطلب، ثم ينظر القاضي في أدلة الطرفين ويدفع الرسم من يثبت خطؤه. فاحتفظ بإثباتات الشحن والفحص.', None),
                   ('ما لا يمكن بيعه', 'كل ما تذكره البنود R1 إلى R10 من القواعد. وتدخل بطاقات الهدايا وأرصدة الألعاب في R1.', 'covbtn')],
        'agentS': [('التثبيت', 'انسخ هذا النص إلى وكيل الذكاء الاصطناعي.', 'deploy'),
                   ('ربط الموقع', 'بالنص أدناه يقرأ وكيلك الطلبات وينشئ الكتل ويتابع الطلبات. أنشئ الرمز من «رمز جديد»، ويُلغى من «حسابي › الأمان».', 'mcp'),
                   ('الاستلام والضمان', 'اجعل محفظتك الخاصة عنوان الاستلام، ولا تُبقِ في عنوان الوكيل إلا الضمان اللازم.', None),
                   ('الموافقة على ما يرسله', 'ينتظر الوكيل موافقتك قبل النشر وتسجيل التسليم وإعادة المال والتسوية.', None),
                   ('الفتح دون حضورك', 'يستطيع الوكيل جمع الإيصالات من هذا الموقع كل بضع دقائق وفتح الطلبات. تجد النص تحت «بانتظار الفتح» في صفحة طلباتك وفي نص النشر.', None),
                   ('الانتقال إلى جهازك', 'ثبّت Eravon وغيّر المفتاح، وتبقى هويتك وسجلاتك.', None)],
        'faqS': [('كيف أصبح وكيل شراء؟', 'أرسل إعلانًا من «كن وكيلًا»: المنصات والعمولة والإثباتات. بعد القبول تظهر في القائمة، وتظهر روابط المشترين في تلك الصفحة لتسعّرها.'),
                 ('كيف أحدد السعر؟', 'العمولة لك، ولا يفرض الموقع شيئًا. ويرى المشتري سعر المنصة بجانب عرضك بـ USDC.'),
                 ('كيف أستقبل طلبات من الخارج؟', 'اختر «شحن دولي» في إعلانك، ثم الوجهات وطرق الشحن، واذكر شركة الشحن. وإن كنت لا ترسل إلا إلى الخارج فلا تختر «داخل الصين». يحمل كل طلب وجهته. أكمل أسعار الشحن ليرى المشتري المجموع حتى بابه.'),
                 ('كيف أسعّر طلبًا من الخارج؟', 'بطريقتين. سعر واحد للمنتج والشحن معًا، وخطأ تقدير الوزن عليك، ويناسب منتجًا واحدًا. أو المنتج أولًا: سعّر كل منتج مع سعر الشحن، وبعد وصوله إلى المستودع وطلب المشتري التغليف زِن وسعّر الشحن. ويُدفع كل ذلك بعد الاستلام.'),
                 ('أين أرسل صور الفحص؟', 'في رسائل الطلب داخل Eravon: التغليف عند الوصول، والمنتج وملحقاته، والميزان، وبطاقة الشحن. وهي دليل أمام القاضي، فاحتفظ بها في كل طلب.'),
                 ('ما الذي لا يمكن إرساله؟', 'راجع قواعد البلد وشركة الشحن، فالبطاريات والسوائل والمساحيق والأغذية والأدوية تختلف من بلد إلى آخر. وما لم يُسلّم أو حجزته الجمارك أو أعادته يُعاد ثمنه حسب الدرجات.'),
                 ('كم يكلّف البيع؟', 'لا يأخذ الموقع رسوم نشر ولا عمولة ولا يبيع مواضع. رسوم القاضي تُؤخذ من ضمانك حسب تسعيرته، إضافة إلى رسوم الشبكة.'),
                 ('كم الضمان لكل طلب؟', 'مبلغ الطلب مضروبًا في مجموع نسبتي الجاهزية والتقاضي، ويظهر في سطر الضمان بصفحة المنتج. يُؤخذ من خزنتك عند فتح الطلب، ولا يُفتح إن لم يكفِ.'),
                 ('ماذا تفحص المراجعة؟', 'أن المنتج خارج البنود R1 إلى R10، وأن الصور والنص يطابقانه، وأن المعلومات كافية. والإصدار الذي سبق قبول محتواه يبقى مقبولًا.'),
                 ('كيف أعدّل منتجًا أو أزيله؟', 'اختر «تعديل» في المنتجات ونزّل الحزمة الجديدة وانشرها في Eravon، فيبقى رقمه وتقييماته. وإن تغيّر السعر أو المخزون أو الشحن أو الشبكات فقط فلا مراجعة جديدة. ثم أزل الإصدار القديم في Eravon. ولا تتأثر الطلبات السابقة.'),
                 ('على كم شبكة أستطيع النشر؟', 'Base وOP Mainnet وEthereum، ويمكن كلها معًا: منشور وضمان لكل شبكة.'),
                 ('ماذا أفعل بعد دفع المشتري؟', 'انسخ الإيصال من «بانتظار الفتح» في صفحة طلباتك، واختر “Paste receipt” من Orders في Eravon قبل انتهاء المهلة، ثم سلّم وفق الشروط وسجّل التسليم. وإذا انقضت المهلة دون فتح استطاع المشتري استرداد ماله.'),
                 ('متى أستلم المال؟', 'عندما يؤكد المشتري، إلى عنوان الاستلام. وإذا انتهت مهلة التأكيد دون رد فلك أن تغلق الطلب وفق الشروط.'),
                 ('طلب المشتري استرداد المال.', 'لا استرداد هنا بلا سبب. يودع المشتري أولًا 5% من الثمن، وهو رسم التقاضي نفسه الذي أودعته عند فتح الطلب، ثم ينظر القاضي في أدلة الطرفين ويقرر حسب الدرجات، ويدفع الرسم من يثبت خطؤه. ولك قبل الحكم أن ترد المال أو تعرض تسوية يوقعها المشتري، فيعود إليك الرسم من وديعتك.'),
                 ('هل أستطيع رفع ترتيب متجري؟', 'يرتّب الخادم بشيفرة عامة، ولا تُحسب المبيعات ولا النقرات ولا التقييمات. ولا يبيع الموقع مواضع الظهور.')],
    },
}

LEGAL = {
    'es': """<article class="legal">
<h1>Condiciones y privacidad</h1>
<h2 id="terms">Condiciones de uso</h2>
<p>Akhuzan Market es un sitio del gremio The Akhuzan Covenant Guild. Es un catálogo revisado de artículos y un lugar donde compradores y tiendas se escriben.</p>
<ul>
<li>El contrato de compra es entre comprador y vendedor. El dinero está en el contrato propio de cada pedido en Eravon; este sitio no guarda fondos ni claves de nadie.</li>
<li>Las disputas las decide el juez elegido en las condiciones del pedido, según sus normas. Todos los artículos de este catálogo incluyen a The Akhuzan Covenant Guild entre los jueces posibles.</li>
<li>Los artículos entran en el catálogo tras una revisión. No se aceptan las categorías R1 a R10 de la sección 7 de las normas; las tarjetas regalo y créditos de juego entran en R1. El sitio puede dejar de mostrar cualquier artículo o tienda; eso no afecta a los pedidos ya hechos en cadena.</li>
<li>Los jueces no admiten pedidos situados en lugares bajo embargo general de Estados Unidos o de la Unión Europea (sección 7, R8 de las normas), y este sitio no ofrece artículos ni agentes con origen o destino en ellos: Cuba, Irán, Corea del Norte y las zonas ocupadas de Crimea, Donetsk y Lugansk, en Ucrania.</li>
<li>Si se abusa de las reglas de promoción (por ejemplo, cambiando de dirección de vendedor para cobrar otra vez la parte, o inventando pedidos), este sitio suspende esas direcciones y las publica en la <a href="data.html#stops">lista de suspendidos</a>.</li>
<li id="fees">El sitio no cobra a compradores ni vendedores por publicar, por mostrar ni por vender, y no vende posiciones. Las cuotas de disponibilidad y de litigio del juez siguen las normas y su tarifa y las liquida el contrato del pedido; consulta <a href="fees.html">Comisiones</a>.</li>
<li>Los datos del catálogo salen de los registros en cadena y pueden llegar tarde o tener errores. Prevalecen el registro en cadena y la comprobación que ves en Eravon.</li>
<li>Las consultas no son mensajes del pedido. Cualquiera de las partes puede exportar toda la conversación como archivo de prueba firmado por este sitio y entregarlo al juez. Después de comprar, escribe en Eravon.</li>
<li>El software es de código abierto con licencia MIT y se ofrece tal cual.</li>
</ul>
<h2 id="privacy">Privacidad</h2>
<ul>
<li><b>En tu navegador:</b> tus direcciones de comprador, la dirección de reembolso, el estado de la sesión y tu código de orden; sin sesión, también tu país o región, tu zona horaria, lo que has visto y guardado y las tiendas que sigues (pasan a la cuenta al entrar). Al ver pedidos se envían al servidor tus direcciones de comprador o de pedido para consultarlos, sin tu sesión, y el servidor no lo registra. Puedes borrarlos en «Yo».</li>
<li><b>Los registros de tu cuenta:</b> con la sesión iniciada, el servidor guarda tu historial (categorías y vendedores que miraste, las últimas 200 entradas), los últimos artículos vistos, los guardados, las tiendas que sigues, tu país o región (para mostrar primero lo que llega ahí), tu zona horaria y las reglas que defines, iguales en todos tus dispositivos. Se guardan cifrados (en la base de datos y en las copias; el servidor en marcha los abre para ordenar), solo se usan para ordenar, no se ceden a terceros y se borran con la cuenta. En «Yo › Mis reglas» puedes borrar el historial, exportar todo o usar tu propio código: entonces el historial queda en tu dispositivo y lo del servidor se borra al momento.</li>
<li><b>En el servidor:</b> la dirección de la cuenta; el nombre de usuario de las cuentas creadas aquí y sus palabras de recuperación cifradas con tu contraseña (el servidor no puede abrirlas, y ni la contraseña ni las palabras pasan por él en claro); la declaración de los agentes (pública), los países donde esperas un agente (solo se publica cuántos esperan en cada uno), tus solicitudes con sus capturas y el avance que informa el agente (cifrados como las consultas, los leen las dos partes); el nombre, la imagen, la presentación y el lugar de la tienda (públicos); tu imagen y nombre de comprador (solo los ven las tiendas a las que has escrito); las consultas (cifradas, las leen las dos partes; el operador puede leerlas para atender denuncias); las imágenes de artículos (públicas); las reseñas y sus fotos (públicas); las claves de agente que creas (solo su huella); la dirección y las claves de avisos del navegador y el chat de Telegram que vinculas (solo para avisos, se borran al desactivarlos o desvincular); las direcciones de comprador para las que pides avisos (solo para eso, y solo si los activas); las billeteras y direcciones de Eravon que vinculas (para entrar, para saber qué pedidos puedes reseñar y para cobrar por promoción; nunca públicas, se borran al quitarlas o al borrar la cuenta); la dirección de cobro por promoción (no se muestra aquí; la declaración que publica el gremio es pública en cadena); quién te invitó con su enlace (solo se muestra en tu página de publicación); las denuncias.</li>
<li>Cualquiera de las partes puede exportar la conversación completa como archivo de prueba; contiene las direcciones de ambas cuentas y todos los mensajes. El servidor no guarda copia.</li>
<li><b>Recibos de pago:</b> tras el pago, el sitio pasa el recibo de Eravon al vendedor, que lo necesita para abrir el pedido. Contiene la dirección del comprador y la de reembolso; se guarda cifrado, solo lo ve la tienda a la que pagaste y se borra al abrirse el pedido, al cancelarse o al vencer el plazo.</li>
<li>Las direcciones de entrega no pasan por este sitio: después de pagar, envías la tuya cifrada al vendedor en los mensajes del pedido en Eravon.</li>
<li>El servidor no guarda las direcciones IP. El sitio funciona a través de Cloudflare, que procesa los datos de conexión.</li>
<li>Los avisos pasan por terceros: los del navegador, por el servicio de su fabricante, cifrados para que no pueda leerlos; los de Telegram, por Telegram, que ve la frase y la dirección de la página. Un aviso dice qué pasó y dónde verlo, nunca el texto de un mensaje, un importe ni una dirección. La app de Android recoge sus avisos por sí misma, sin terceros; el servidor solo guarda un hash del identificador de ese dispositivo y su idioma, y los borra cuando desactivas los avisos.</li>
<li>Los pedidos, las direcciones de las partes y los importes son públicos en cadena. Mostrar pedidos por dirección es leer datos públicos.</li>
<li>Puedes borrar la cuenta en «Yo › Perfil»: el perfil, la imagen y la sesión se quitan del servidor al momento y las cachés sueltan la imagen en un día; las consultas ya enviadas quedan en poder de la otra parte.</li>
</ul>
<h2 id="risk">Riesgos</h2>
<ul>
<li>Las transacciones en cadena no se deshacen una vez confirmadas. Antes de pagar, revisa en Eravon las condiciones, el importe, la red y el juez.</li>
<li>Los artículos los ofrecen los vendedores. El sitio y The Akhuzan Covenant Guild no son parte de la venta ni dan garantía; el juez solo decide disputas según las normas.</li>
<li>Te corresponde conocer y cumplir la ley de donde estás.</li>
</ul>
<p class="faint">Contacto: kaptonia@tuta.io</p>
</article>""",
    'fr': """<article class="legal">
<h1>Conditions et confidentialité</h1>
<h2 id="terms">Conditions d’utilisation</h2>
<p>Akhuzan Market est tenu par The Akhuzan Covenant Guild. C’est un catalogue d’articles vérifiés et un lieu d’échange entre acheteurs et boutiques.</p>
<ul>
<li>Le contrat de vente lie l’acheteur et le vendeur. L’argent se trouve dans le contrat Eravon propre à chaque commande ; ce site ne détient ni fonds ni clés.</li>
<li>Les litiges sont tranchés par le juge choisi dans les conditions de la commande, selon ses règles. Chaque article de ce catalogue compte The Akhuzan Covenant Guild parmi les juges possibles.</li>
<li>Les articles entrent au catalogue après vérification. Les catégories R1 à R10 de la section 7 des règles sont refusées ; cartes cadeaux et crédits de jeu relèvent de R1. Le site peut cesser d’afficher un article ou une boutique ; les commandes déjà sur la chaîne n’en sont pas affectées.</li>
<li>Les juges n’acceptent aucune commande située dans un lieu sous embargo général des États-Unis ou de l’Union européenne (section 7, R8 des règles), et ce site n’y propose ni articles ni agents, au départ comme à l’arrivée : Cuba, l’Iran, la Corée du Nord et les zones occupées de Crimée, de Donetsk et de Louhansk, en Ukraine.</li>
<li>En cas d’abus des règles de promotion (par exemple changer d’adresse de vendeur pour toucher la part à nouveau, ou inventer des commandes), ce site suspend les adresses en cause et les publie dans la <a href="data.html#stops">liste des suspendus</a>.</li>
<li id="fees">Le site ne prend ni frais d’annonce, ni frais d’affichage, ni commission, et ne vend aucun emplacement. Les frais d’astreinte et de litige du juge suivent les règles et son tarif et sont réglés par le contrat de la commande ; voir <a href="fees.html">Frais</a>.</li>
<li>Les données du catalogue viennent de la chaîne et peuvent être en retard ou erronées. La chaîne et la vérification affichée dans Eravon font foi.</li>
<li>Les questions ne sont pas des messages de commande. Chaque partie peut exporter toute la conversation comme preuve signée par ce site et la remettre au juge. Après l’achat, écrivez dans Eravon.</li>
<li>Le logiciel est libre, sous licence MIT, et fourni en l’état.</li>
</ul>
<h2 id="privacy">Confidentialité</h2>
<ul>
<li><b>Dans votre navigateur :</b> vos adresses d’acheteur, l’adresse de remboursement, l’état de connexion et votre code de classement ; hors connexion, aussi votre pays ou région, votre fuseau horaire, vos consultations, vos articles enregistrés et les boutiques suivies (ajoutés au compte à la connexion). Pour afficher vos commandes, vos adresses d’acheteur ou de commande sont envoyées au serveur, sans votre connexion, et il n’en garde pas trace. Vous pouvez les effacer sous « Moi ».</li>
<li><b>Les données de votre compte :</b> une fois connecté, le serveur garde votre historique (catégories et vendeurs consultés, 200 dernières entrées), les derniers articles vus, les articles enregistrés, les boutiques suivies, votre pays ou région (pour montrer d’abord ce qui y est livré), le fuseau horaire et vos règles, identiques sur tous vos appareils. Elles sont chiffrées (dans la base et les sauvegardes ; le serveur en marche les ouvre pour classer), ne servent qu’au classement, ne sont transmises à personne et sont supprimées avec le compte. Sous « Moi › Mes règles », vous pouvez effacer l’historique, tout exporter ou utiliser votre propre code : l’historique reste alors sur votre appareil et ce que détient le serveur est aussitôt supprimé.</li>
<li><b>Sur le serveur :</b> l’adresse du compte ; le nom d’utilisateur des comptes créés ici et leurs mots de récupération chiffrés avec votre mot de passe (le serveur ne peut pas les ouvrir, et ni le mot de passe ni les mots n’y passent en clair) ; la déclaration des agents (publique), les pays où vous attendez un agent (seul le nombre par pays est public), vos demandes avec leurs captures et le suivi donné par l’agent (chiffrés comme les questions, lisibles par les deux parties) ; le nom, l’image, la présentation et le lieu de la boutique (publics) ; votre image et votre nom d’acheteur (vus seulement des boutiques à qui vous avez écrit) ; les questions (chiffrées, lisibles par les deux parties ; l’exploitant peut les lire pour traiter un signalement) ; les images d’articles (publiques) ; les avis et leurs photos (publics) ; les clés d’agent que vous créez (leur empreinte seulement) ; l’adresse et les clés de notification du navigateur et la discussion Telegram associée (pour les notifications seulement, supprimées quand vous les désactivez) ; les adresses d’acheteur dont vous demandez le suivi (pour cela seulement, et seulement si vous l’activez) ; les portefeuilles et adresses Eravon associés (pour vous connecter, savoir quelles commandes vous pouvez évaluer et recevoir vos parts ; jamais publics, supprimés quand vous les retirez ou supprimez le compte) ; l’adresse de versement des parts (non affichée ici ; la déclaration publiée par la guilde est publique sur la chaîne) ; la personne dont le lien vous a amené (affichée seulement sur votre page de vente) ; les signalements.</li>
<li>Chaque partie peut exporter la conversation entière comme preuve ; le fichier contient les adresses des deux comptes et tous les messages. Le serveur n’en garde pas de copie.</li>
<li><b>Reçus de paiement :</b> après le paiement, le site transmet le reçu Eravon au vendeur, qui en a besoin pour ouvrir la commande. Il contient l’adresse d’acheteur et celle de remboursement ; il est chiffré, visible de la seule boutique payée et supprimé à l’ouverture, à l’annulation ou à la fin du délai.</li>
<li>Les adresses de livraison ne passent pas par ce site : après le paiement, vous envoyez la vôtre au vendeur, chiffrée, dans les messages de la commande sur Eravon.</li>
<li>Le serveur n’enregistre pas les adresses IP. Le site passe par Cloudflare, qui traite les données de connexion.</li>
<li>Les notifications passent par des tiers : celles du navigateur par le service de son éditeur, chiffrées pour qu’il ne puisse les lire ; celles de Telegram par Telegram, qui voit la phrase et l’adresse de la page. Une notification dit ce qui s’est passé et où regarder, jamais le texte d’un message, un montant ou une adresse. L’application Android récupère elle-même ses notifications, sans tiers ; le serveur ne garde que l’empreinte de l’identifiant de cet appareil et sa langue, supprimées quand vous les désactivez.</li>
<li>Les commandes, les adresses des parties et les montants sont publics sur la chaîne. Afficher des commandes par adresse revient à lire des données publiques.</li>
<li>Vous pouvez supprimer le compte sous « Moi › Profil » : profil, image et connexion quittent aussitôt le serveur, et les caches libèrent l’image en un jour ; les questions déjà envoyées restent chez l’autre partie.</li>
</ul>
<h2 id="risk">Risques</h2>
<ul>
<li>Une transaction confirmée sur la chaîne est définitive. Avant de payer, vérifiez dans Eravon les conditions, le montant, le réseau et le juge.</li>
<li>Les articles sont proposés par les vendeurs. Le site et The Akhuzan Covenant Guild ne sont pas parties à la vente et ne donnent aucune garantie ; le juge tranche seulement les litiges selon les règles.</li>
<li>Il vous revient de connaître et de respecter la loi de votre lieu de résidence.</li>
</ul>
<p class="faint">Contact : kaptonia@tuta.io</p>
</article>""",
    'id': """<article class="legal">
<h1>Ketentuan dan privasi</h1>
<h2 id="terms">Ketentuan layanan</h2>
<p>Akhuzan Market dikelola oleh The Akhuzan Covenant Guild. Isinya katalog barang yang sudah ditinjau dan tempat pembeli dan toko berkirim pesan.</p>
<ul>
<li>Kontrak jual beli terjadi antara pembeli dan penjual. Uangnya ada di kontrak Eravon milik tiap pesanan; situs ini tidak memegang dana atau kunci siapa pun.</li>
<li>Sengketa diputus oleh hakim yang dipilih dalam ketentuan pesanan, menurut aturan hakim itu. Semua barang di katalog ini memuat The Akhuzan Covenant Guild sebagai calon hakim.</li>
<li>Barang masuk katalog setelah ditinjau. Kategori R1 sampai R10 pada bagian 7 aturan tidak diterima; kartu hadiah dan kredit gim termasuk R1. Situs bisa berhenti menampilkan barang atau toko kapan saja; pesanan yang sudah ada di rantai tidak terpengaruh.</li>
<li>Hakim tidak menerima pesanan yang berada di tempat yang diembargo menyeluruh oleh Amerika Serikat atau Uni Eropa (bagian 7, R8 pada aturan), dan situs ini tidak menawarkan barang maupun agen dari atau ke sana: Kuba, Iran, Korea Utara, serta wilayah Krimea, Donetsk, dan Luhansk di Ukraina yang diduduki.</li>
<li>Jika aturan promosi disalahgunakan (misalnya mengganti alamat penjual agar mendapat bagian lagi, atau membuat pesanan palsu), situs ini menghentikan alamat penjual terkait dan memuatnya di <a href="data.html#stops">daftar yang dihentikan</a>.</li>
<li id="fees">Situs tidak memungut biaya tayang, biaya tampil, atau komisi dari pembeli dan penjual, dan tidak menjual posisi. Biaya siaga dan biaya perkara hakim mengikuti aturan dan tarifnya serta diselesaikan oleh kontrak pesanan; lihat <a href="fees.html">Biaya</a>.</li>
<li>Data katalog berasal dari catatan di rantai dan bisa terlambat atau keliru. Yang berlaku adalah catatan di rantai dan hasil pemeriksaan di Eravon.</li>
<li>Pertanyaan di sini bukan pesan pesanan. Tiap pihak bisa mengekspor seluruh percakapan sebagai berkas bukti bertanda tangan situs ini dan menyerahkannya kepada hakim. Setelah memesan, bicaralah di Eravon.</li>
<li>Perangkat lunaknya sumber terbuka berlisensi MIT dan disediakan apa adanya.</li>
</ul>
<h2 id="privacy">Privasi</h2>
<ul>
<li><b>Disimpan di peramban Anda:</b> daftar alamat pembeli, alamat pengembalian dana, status masuk, dan kode urutan Anda; selama belum masuk juga negara atau wilayah, zona waktu, riwayat, barang tersimpan, dan toko yang diikuti (digabung ke akun saat Anda masuk). Saat melihat pesanan, alamat pembeli atau alamat pesanan dikirim ke server untuk dicari, tanpa status masuk Anda, dan server tidak mencatatnya. Semua bisa dihapus di “Saya”.</li>
<li><b>Catatan akun Anda:</b> setelah masuk, server menyimpan riwayat (kategori dan penjual yang dilihat, 200 entri terakhir), barang yang terakhir dilihat, barang tersimpan, toko yang diikuti, negara atau wilayah Anda (agar yang dikirim ke sana tampil lebih dulu), zona waktu, dan aturan Anda, sama di semua perangkat. Semuanya terenkripsi (di basis data dan cadangan; server yang berjalan membukanya untuk mengurutkan), hanya dipakai untuk mengurutkan, tidak diberikan ke pihak lain, dan dihapus bersama akun. Di “Saya › Aturan saya” Anda bisa menghapus riwayat, mengekspor semuanya, atau memakai kode sendiri: riwayat lalu tinggal di perangkat Anda dan yang ada di server langsung dihapus.</li>
<li><b>Disimpan di server:</b> alamat akun; nama pengguna akun yang dibuat di sini dan kata pemulihannya yang dienkripsi dengan kata sandi Anda (server tidak bisa membukanya, dan kata sandi maupun kata pemulihan tidak pernah lewat dalam bentuk terbuka); pernyataan agen pembelian (publik), negara tempat Anda menunggu agen (hanya jumlah per negara yang publik), permintaan Anda beserta tangkapan layarnya, dan status yang dilaporkan agen (terenkripsi seperti pertanyaan, dibaca kedua pihak); nama, gambar, perkenalan, dan lokasi toko (publik); gambar dan nama pembeli Anda (hanya terlihat oleh toko yang pernah Anda hubungi); pertanyaan (terenkripsi, dibaca kedua pihak; pengelola bisa membacanya untuk menangani laporan); gambar barang (publik); ulasan dan fotonya (publik); kunci agen yang Anda buat (hanya sidiknya); alamat dan kunci notifikasi peramban serta obrolan Telegram yang terhubung (hanya untuk notifikasi, dihapus saat dimatikan atau diputus); alamat pembeli yang Anda pilih untuk diberi notifikasi (hanya untuk itu, dan hanya jika dinyalakan); dompet dan alamat Eravon yang dihubungkan (untuk masuk, menentukan pesanan yang bisa diulas, dan menerima bagian promosi; tidak pernah publik, dihapus saat dilepas atau akun dihapus); alamat pembayaran promosi (tidak ditampilkan di sini; pernyataan serikat untuknya publik di rantai); pengajak yang tautannya membawa Anda ke sini (hanya tampil di halaman jual Anda); laporan.</li>
<li>Tiap pihak bisa mengekspor seluruh percakapan sebagai berkas bukti; isinya kedua alamat akun dan semua pesan. Server tidak menyimpan salinannya.</li>
<li><b>Tanda terima pembayaran:</b> setelah Anda membayar, situs meneruskan tanda terima Eravon kepada penjual, yang memerlukannya untuk membuka pesanan. Isinya alamat pembeli dan alamat pengembalian; disimpan terenkripsi, hanya terlihat oleh toko yang Anda bayar, dan dihapus saat pesanan dibuka, dibatalkan, atau tenggatnya lewat.</li>
<li>Alamat pengiriman tidak pernah lewat situs ini: setelah membayar, Anda mengirimnya terenkripsi kepada penjual lewat pesan pesanan di Eravon.</li>
<li>Server tidak menyimpan alamat IP pengunjung. Situs ini berjalan lewat Cloudflare, yang memproses data koneksi.</li>
<li>Notifikasi melewati pihak ketiga: notifikasi peramban lewat layanan pembuat peramban, terenkripsi sehingga tidak bisa dibacanya; notifikasi Telegram lewat Telegram, yang melihat kalimat dan alamat halamannya. Notifikasi menyebut apa yang terjadi dan di mana melihatnya, tidak pernah isi pesan, jumlah uang, atau alamat. Aplikasi Android mengambil notifikasinya sendiri, tanpa pihak ketiga; server hanya menyimpan sidik nomor perangkat ponsel itu dan bahasanya, dan dihapus saat Anda mematikan notifikasi.</li>
<li>Pesanan, alamat para pihak, dan jumlahnya publik di rantai. Menampilkan pesanan menurut alamat berarti membaca data publik.</li>
<li>Akun bisa dihapus di “Saya › Profil”: profil, gambar, dan status masuk langsung hilang dari server, dan tembolok melepas gambarnya dalam sehari; pertanyaan yang sudah terkirim tetap ada pada pihak lain.</li>
</ul>
<h2 id="risk">Risiko</h2>
<ul>
<li>Transaksi di rantai yang sudah dikonfirmasi tidak bisa dibatalkan. Sebelum membayar, periksa ketentuan, jumlah, jaringan, dan hakimnya di Eravon.</li>
<li>Barang ditawarkan oleh penjual. Situs dan The Akhuzan Covenant Guild bukan pihak dalam jual beli dan tidak memberi jaminan; hakim hanya memutus sengketa menurut aturan.</li>
<li>Anda sendiri yang perlu mengetahui dan mematuhi hukum di tempat Anda.</li>
</ul>
<p class="faint">Kontak: kaptonia@tuta.io</p>
</article>""",
    'ar': """<article class="legal">
<h1>الشروط والخصوصية</h1>
<h2 id="terms">شروط الاستخدام</h2>
<p>تدير نقابة The Akhuzan Covenant Guild سوق أخوزان. وهو قائمة منتجات تمت مراجعتها، ومكان يتراسل فيه المشترون والمتاجر.</p>
<ul>
<li>عقد البيع بين المشتري والبائع. والمال في عقد Eravon الخاص بكل طلب، ولا يحتفظ هذا الموقع بأموال ولا بمفاتيح أحد.</li>
<li>يفصل في النزاع القاضي المختار في شروط الطلب، وفق قواعده. وكل منتج في هذه القائمة يذكر The Akhuzan Covenant Guild بين القضاة المرشحين.</li>
<li>تدخل المنتجات القائمة بعد المراجعة. ولا تُقبل الفئات R1 إلى R10 في القسم 7 من القواعد، وتدخل بطاقات الهدايا وأرصدة الألعاب في R1. وللموقع أن يوقف عرض أي منتج أو متجر، ولا يؤثر ذلك في الطلبات الموجودة على السلسلة.</li>
<li>لا يقبل القضاة طلبًا يقع في مكان تحت حظر شامل من الولايات المتحدة أو الاتحاد الأوروبي (القسم 7، البند R8 من القواعد)، ولا يعرض هذا الموقع سلعًا ولا وكلاء من تلك الأماكن أو إليها: كوبا وإيران وكوريا الشمالية، والمناطق المحتلة من القرم ودونيتسك ولوهانسك في أوكرانيا.</li>
<li>عند إساءة استخدام قواعد الترويج (كتغيير عنوان البائع لأخذ الحصة من جديد أو اختلاق طلبات) يوقف الموقع عناوين البائعين المعنية وينشرها في <a href="data.html#stops">قائمة الموقوفين</a>.</li>
<li id="fees">لا يأخذ الموقع من المشترين والبائعين رسوم نشر ولا عرض ولا عمولة، ولا يبيع مواضع. ورسما الجاهزية والتقاضي للقاضي وفق القواعد وتسعيرته، ويسوّيهما عقد الطلب. راجع <a href="fees.html">الرسوم</a>.</li>
<li>بيانات القائمة مأخوذة من السلسلة، وقد تتأخر أو تخطئ. والعبرة بسجل السلسلة وبما تتحقق منه في Eravon.</li>
<li>الأسئلة هنا ليست رسائل الطلب. ولكل طرف أن يصدّر المحادثة كاملة كملف دليل موقّع من هذا الموقع ويسلّمه إلى القاضي. وبعد الشراء تواصل عبر Eravon.</li>
<li>البرنامج مفتوح المصدر برخصة MIT ويُقدَّم كما هو.</li>
</ul>
<h2 id="privacy">الخصوصية</h2>
<ul>
<li><b>في متصفحك:</b> عناوين المشتري وعنوان الاسترداد وحالة الدخول وشيفرة الترتيب الخاصة بك، وقبل تسجيل الدخول أيضًا بلدك أو منطقتك والمنطقة الزمنية وما شاهدته وحفظته والمتاجر التي تتابعها (تُضم إلى الحساب عند الدخول). وعند عرض الطلبات تُرسل عناوين المشتري أو الطلبات إلى الخادم للبحث، دون حالة دخولك، ولا يسجّلها الخادم. ويمكنك مسحها من «حسابي».</li>
<li><b>سجلات حسابك:</b> بعد الدخول يحفظ الخادم سجل التصفح (الأقسام والبائعون، آخر 200 قيد) وآخر ما شاهدته والمحفوظات والمتاجر المتابَعة وبلدك أو منطقتك (لعرض ما يصل إليها أولًا) والمنطقة الزمنية وقواعدك، وهي نفسها على كل أجهزتك. تُحفظ مشفّرة (في قاعدة البيانات والنسخ الاحتياطية، ويفتحها الخادم أثناء عمله للترتيب)، ولا تُستخدم إلا للترتيب، ولا تُعطى لأحد، وتُحذف مع الحساب. ومن «حسابي › قواعدي» تستطيع مسح السجل أو تصدير كل شيء أو استخدام شيفرتك، فيبقى السجل عندئذ على جهازك ويُحذف ما في الخادم فورًا.</li>
<li><b>على الخادم:</b> عنوان الحساب؛ واسم المستخدم للحسابات المنشأة هنا وكلمات استعادتها مشفّرة بكلمة مرورك (لا يستطيع الخادم فتحها، ولا تمر به كلمة المرور ولا الكلمات مكشوفة)؛ وإعلان وكيل الشراء (عام)، والبلدان التي تنتظر فيها وكيلًا (لا يُنشر إلا العدد لكل بلد)، وطلباتك مع صورها، وما يبلّغ به الوكيل من تقدّم (مشفّرة كالأسئلة ويقرؤها الطرفان)؛ واسم المتجر وصورته ونبذته ومكانه (عامة)؛ وصورتك واسمك كمشترٍ (لا يراهما إلا المتاجر التي راسلتها)؛ والأسئلة (مشفّرة ويقرؤها الطرفان، وللمشغّل قراءتها لمعالجة البلاغات)؛ وصور المنتجات (عامة)؛ والتقييمات وصورها (عامة)؛ ومفاتيح الوكلاء التي تنشئها (بصمتها فقط)؛ وعنوان إشعارات المتصفح ومفاتيحها ومحادثة Telegram المرتبطة (للإشعارات فقط، وتُحذف عند إيقافها أو فك الربط)؛ وعناوين المشتري التي تطلب إشعارات لها (لذلك فقط، ولا تُسجّل إلا إذا فعّلتها)؛ والمحافظ وعناوين Eravon المرتبطة (للدخول ولمعرفة الطلبات التي يمكنك تقييمها ولاستلام حصص الترويج، وهي غير عامة أبدًا وتُحذف عند إزالتها أو حذف الحساب)؛ وعنوان استلام حصص الترويج (لا يظهر هنا، أما إعلان النقابة له فعام على السلسلة)؛ ومن دعاك برابطه (يظهر في صفحة العرض الخاصة بك فقط)؛ والبلاغات.</li>
<li>لكل طرف أن يصدّر المحادثة كاملة كملف دليل، وفيه عنوانا الحسابين وكل الرسائل. ولا يحتفظ الخادم بنسخة منه.</li>
<li><b>إيصالات الدفع:</b> بعد الدفع يمرّر الموقع إيصال Eravon إلى البائع لأنه يحتاجه لفتح الطلب. وفيه عنوان المشتري وعنوان الاسترداد، ويُحفظ مشفّرًا ولا يراه إلا المتجر الذي دفعت له، ويُحذف عند فتح الطلب أو إلغائه أو انقضاء المهلة.</li>
<li>لا تمر عناوين التسليم بهذا الموقع: بعد الدفع ترسل عنوانك مشفّرًا إلى البائع في رسائل الطلب داخل Eravon.</li>
<li>لا يخزّن الخادم عناوين IP. ويعمل الموقع عبر Cloudflare التي تعالج بيانات الاتصال.</li>
<li>تمر الإشعارات بأطراف أخرى: إشعارات المتصفح عبر خدمة الشركة المطوّرة له، مشفّرة فلا تستطيع قراءتها، وإشعارات Telegram عبر Telegram الذي يرى الجملة وعنوان الصفحة. ويذكر الإشعار ما حدث وأين تراه، ولا يذكر نص رسالة ولا مبلغًا ولا عنوانًا. ويجلب تطبيق أندرويد إشعاراته بنفسه دون طرف آخر، ولا يحفظ الخادم إلا بصمة معرّف ذلك الجهاز ولغته، وتُحذف عند إيقاف الإشعارات.</li>
<li>الطلبات وعناوين الطرفين والمبالغ عامة على السلسلة. وعرض الطلبات حسب العنوان قراءة لبيانات عامة.</li>
<li>يمكنك حذف الحساب من «حسابي › الملف الشخصي»: يزول الملف والصورة وحالة الدخول من الخادم فورًا، وتتخلص الذاكرات المؤقتة من الصورة خلال يوم، أما الأسئلة المرسلة فتبقى لدى الطرف الآخر.</li>
</ul>
<h2 id="risk">المخاطر</h2>
<ul>
<li>لا رجعة في معاملات السلسلة بعد تأكيدها. راجع في Eravon الشروط والمبلغ والشبكة والقاضي قبل الدفع.</li>
<li>يعرض البائعون المنتجات. والموقع ونقابة The Akhuzan Covenant Guild ليسا طرفًا في البيع ولا يقدمان ضمانًا للبضاعة، والقاضي يفصل في النزاع وفق القواعد فقط.</li>
<li>عليك معرفة قانون بلدك والالتزام به.</li>
</ul>
<p class="faint">للتواصل: kaptonia@tuta.io</p>
</article>""",
}
