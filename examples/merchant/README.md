# Kalradya: Mürekkep Yolu

Küçük sermayeyle başlayan, şehirler arasında gerçek harita yolculuğu yaptığın bir ticaret hikâyesi. Görevler ışınlamaz: yükü al, kervansız yola çık, hedef şehre kendin var. Yedi oyun günü içinde teslimat tam ücret ve itibar kazandırır; gecikme ödemeyi düşürür ama seferi başarısız saymaz.

## İlk sefer

1. Yeni oyun aç. Karakter Praven yakınında başlar; 140 dinarı ve temel yolcu eşyaları vardır.
2. Praven şehir menüsünden **Lonca defteri ve mühürlü seferler** seç.
3. Yağ testisini alıp Suno'ya git. Lonca menüsünü Suno'da tekrar açarak teslimatı kapat.
4. Defter sıradaki işi gösterir: Suno → Tihr (yün), ardından Tihr → Praven (bira).
5. Üç şehrin turu bittiğinde rota yeniden başlar; artan ücret ve itibar, işletmenin büyüdüğünü gösterir.

Yük envanterde gerçek Native eşyasıdır. Yolculuk sırasında satılırsa çıkış şehrine dönüp yenisini alabilirsin; ek masraf deftere yazılır. Teslimat, kayıp yük varken kapanmaz.

## Kervan dilimi (Tur14-S2)

`features/caravan.uw`: şehir menüsünden **Lonca kervanını yola çıkar** ücreti (100 dinar) karşılığında lonca kervanını komşu şehre gönderir; motor yapay zekâsı kervanı yürütür, saatlik mesafe kontrolü varışı haber verir, dönüşte 260 dinar kasaya girer. Kervan tanımlı bir parti kaydıdır (`new party … like …`), sefer dışında haritada uyur.

Dürüst sınır: bu dilim **derleme düzeyinde** yeşildir; kervanın oyunda gerçekten yürüyüp varması ve kayıt yüklemedeki davranışı henüz oyunda denenmedi (sahibi CHECKUP işi). Çalıştığı görülmeden amiral gemisinin kalbi sayılmaz.

Şehir fiyat farkı (U2): Suno pahalı (sefer ücreti %120), Tihr ucuz (%90), Praven referans (%100); defterdeki **Defter özeti** seçeneği gelir/masraf/fark satırını gösterir. Fiyatlar da derleme düzeyinde doğrulandı, oyun hissi denenmedi. Kervan ücreti ve kazancı da aynı deftere işlenir (W2): ücret masrafa, dönüş ödemesi gelire yazılır; özet satırında görünür. Defter özeti artık tamamlanan kervan seferi sayısını da gösterir (X2).

Kervan fiyatı da dalgalanır (Z2): ücret, çıktığın şehrin yüzdesi ve gün dalgalanmasıyla hesaplanır; ödeme ise varış şehrinin yüzdesiyle **sefer anında** deftere yazılır (dönüşte fiyat yeniden zar atılmaz).

Geri bildirim kanalları (AA1): önemli durumlar artık akıp giden günlük satırına (`display_message`) yazılmıyor — son durum defter menüsünde **Durum:** satırında kalıcı durur, ayrıca ekran üstü durum yazısı (presentation) görevlerde görünür. Günlük satırı yalnız önemsiz geçiş anlarında kullanılır (bu modda hiç kullanılmıyor).

Günlük fiyat dalgalanması (V2): her oyun günü fiyatlar −%10…+%10 arasında gün sayısından deterministik türetilir (kayıt yüklemek fiyatı yeniden zar atmaz). Dalgalanma defter etiketlerinde anlık görünür.

Güncel durum (2026-12-12 denetimi): `caravan.uw` 2026-12-12'de import'a bağlandı (Tur14'ten beri ölü koddu) ve iki kayıt-okuyucu düzeltmesiyle (`encode_ref` kind.name/yalın ad kabulü, `encode_flags` noktalı sabit yolu) kervan artık kit derlemesinden yeşil geçiyor; hikâye katmanı `features/story.uw` eklendi (H1-H8 TAMAMI: prolog, halka tepkileri, mühür kırma, Sera/Joren, köprü anısı, Veyra görüşmesi, boş sandık, dört son iskeleti, epilog rutin tepkileri). Bu, derleme düzeyinde yeşildir: oyunda gerçekten yürümesi/oynanması hâlâ sahibi CHECKUP işidir, "çalıştığı görüldü" anlamına gelmez.

## Derleme

Proje kökünden:

```text
uw build examples/merchant
```

`--no-install` yalnız derler; normal komut modülü Warband'a kurar. Yeni oyunla başla.
