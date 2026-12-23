# İlerleme

En üstte en yeni. Kayıt başına **en çok 5 satır**: ne yapıldı, ne bulundu, nerede takıldı, nasıl doğrulandı, sıradaki ne. Ayrıntıyı tekrarlamayın; ilgili belgeye yönlendirin. Kayıt silinmez; 10 kaydı geçince eski aylar `docs/arsiv/progress-<yıl>-<ay>.md`'ye taşınır (2026-11: `docs/arsiv/progress-2026-11.md`; 2026-12 başı: `docs/arsiv/progress-2026-12.md`), kalıcı bilgi `docs/KNOWLEDGE.md`'ye.

> Kayıtlar tarihçedir; güncel ölçüler `docs/ROADMAP.md` ve `docs/meclis/DEVIR.md`'de.

## 2026-12-23 (sabah) · Dört cephe birleşti, yazı kayıtta kalıyor
Yaşayan görevler, geri dönülen konuşmalar, tuzak uyarıları, kayıt bozma raporu, yaşayan `uw play` (kovalama, savaş), modu tanıyan editör (açılış 31 → 7,6 sn). Yeni güç: `var motto: text;`.
Üç sessiz hata kapandı: `if Fonksiyon(x)` hep doğruydu; `game.keyIsDown(key.x)` başka tuşu soruyordu; türü bilinmeyen değişkenin `.jump`'ı menü sanılıyordu. İşlemlerin 1.060 açıklaması İngilizce.
İkinci dalga: ekranda `column`/`row`/`page`, sıralı liste, `ledger` parçası; editör yeni sözleri bilir ve tamamen İngilizce; `uw play`'de dinlenme. Hız kazancı küçük kaldı.
Üçüncü dalga: ekranda `panel`/`heading`/sarılan yazı ve her şeyin tazelenmesi; `uw test` modun bölümlerini kendisi oynar; değişmemiş projede ~1 sn; unutulan değer artık söyleniyor (sessiz yanlıştı).
Doğrulama: ilgili test takımları ve Native 12.815 kayıt aynı. Oyunda hiçbiri denenmedi. Sıradaki DEVIR'de.

## 2026-12-23 · Sekiz acemi yazar, yeni README, dört yarım cephe
Sekiz DeepSeek yazarı yalnız kılavuzla mod yazdı (7 çalışıyor, 1 kısmen); takıldıkları dil yerleri kapandı (`const` bloğu, 8'den çok değer, `every` içinde `continue`, `Player.hasItem`). `uw words <konu>` örnek gösterir.
README baştan yazıldı; başındaki değirmen modu `tests/pieces.rs`'te derlenip oynanır. Türkçe kılavuz `REHBER.md`. Yaşayan belgeler bugünkü dile göre düzeltildi.
Dört Opus cephesi (görev/konuşma, tuzaklar, taklit, editör) kendi dalında yarım; durumları DEVIR'de. Oyunda hiçbir şey denenmedi.

## 2026-12-22 (gece) · Ekranlar, hata mesajları, 7 parça, dürüst `uw test`
`screen`/`hud`, yordamı şeyin ardından söylemek, `return`, başlangıç değeri, koşulu değişkende tutmak, adsız seçenek, ne yazılacağını söyleyen hatalar (`pascal/hints.rs`); parçalar `investor`, `caravan`, `challenge`.
Dış inceleme haklı çıktı: `uw test` bilmediği işlemleri söylemiyordu; artık "Not verified" ve kaç seçenek/konuşma/yordama ulaştığı yazıyor. Kalan maddelerin kararı DEVIR'de.
Doğrulama: `tests/pieces.rs` yedi parçayı birlikte derleyip oynatıyor; Native 12.815 kayıt aynı. Oyunda hiçbiri denenmedi. Sonra: 21 editör kalıbı ve `docs/guide.md` yeni dille (ikisi de testte derlenir), ekrandan taşan parça hata. Sıradaki: görev kartında `on start/finish/fail`, tuzak uyarıları, tek deneme modu.

## 2026-12-22 · Robot, denge, karşılaştırma, kendi alanların, 10 kat hızlı taklit
`uw test` (`play/robot.rs`: her seçenek, sonra ulaştığı her yerden devam eden "ömürler"), `uw balance`, `uw compare` (`uw_decomp/src/compare.rs`), Module System kaynağından `uw new --from` (`source.rs`), `record Town; … end;` ve mod geneli listeler (`fields.rs`, numaralar `fields.lock`'ta), yazıda her değer (`{x + 1}`), çağrı denetimi. `uw play`'de ordular yürüyor.
Doğrulama: 12.815 kayıt değişmedi, 32/32 dosya aynı; hızlı taklidin çıktısı eskisiyle satırı satırına aynı (112 → 14 sn); kervan modu (scratch'te, 63 *.play beklentisinin 62'si tuttu, kalan modun rastgele olayı) robotla kervanı yola çıkardı.
Oyunda hiçbiri denenmedi (CHECKUP). Açık: robot kervan ustasıyla konuşmaya varamıyor; konuşma ekleyince `--check` oyunun satırını "silindi" sanıyor; topluluk modlarının Python kaynağı çalıştırılmadı (sahibinin izni gerek).
Aynı gün, devamı: kart türleri tablo (`Trouble[n].cost`), `troop RedGuard like SwadianFootman;`, eşyada `longsword`/`kilos`/`pierce`, silahta hasarın kopyası olan `hitPoints` gitti, `uw play` yalnız modcunun hatalarını söyler. Çıktı 32/32 aynı; oyunda denenmedi.
Akşam: `uw explain <ad>` modun içinde yerini ve kullananları gösterir; `Player.gold := 500`, `inc(Player.strength)`, `Player.riding := 5`; `for x in [A, B] do`; editörde `Player.` artık kahramanın sözcükleri. Hepsi `uw play` ile denendi, oyunda denenmedi (CHECKUP).
Gece: sahibi yönü kesinleştirdi (çeviri değil, derleyici ve ekosistem). `uw add` ve dört hazır parça, `Swadia.relation(X) := n`, `uw play`'de modun kendi değişkenleri, adlı listeler, `every 7 days`, menü etiketlerinde çakışan değer hatası düzeldi.

## 2026-12-22 · Kitsiz derleme, başka modu açma, birleştirme, `uw play`, `extend`, kendi kart türün
`txt/write.rs` oyunun dosyalarını kit olmadan yazar; `uw new --from` derlenmiş modu açar (`open.rs`), `--with` ikinciyi içine katar (`merge.rs`, Native'e göre üç yönlü); `uw play` uçbirimde oynatır; `extend` (`project/extend.rs`) ve `card` (`uw_core/src/pascal/cards.rs`) modcunun kendi dosyasında kalır. Büyük mod 50 sn → 8 sn.
Doğrulama: Native 32/32 aynı; Viking Conquest 20.290 ve Napoleonic Wars 6.855 kayıt değişmeden döndü; oyunun 827 menü ve betiğinin her birine satır eklenip derlendi (önce 6'sı derlenmiyordu: `Exact::kept`, `native_strays`). Arayüz yazısı yerinde: `ui.text('…{n}')`.
Oyunda denenmedi (CHECKUP). Sıradaki: yalnız oyunla kurulum (ajan dalında), betiklerin `s0`/`reg1` ile konuşması, kalan kart türleri.

## 2026-12-22 · Resim, ayar, şehir ve yoldaş kartları (P5, P6'nın yarısı)
Her değere kendi adı, yazılar kullanıldığı yerde; `'resim.png'` ve `game` kartı; `town`/`castle`/`village`/`companion` tek kartla (`links.toml` `usual`, `counted`; `names.txt`). Zed ve VS Code Pascal'ı renklendiriyor.
Doğrulama: 12.815/12.815 kayıt; oyunun okuduğu 31 dosya aynı, `variable_uses.txt` yalnız sırada farklı; dilbilgisi 2.435 dosyanın 2.432'sini hatasız okuyor. Oyunda denenmedi. Sıradaki: kalan kart türleri (asker, eşya, görev, savaş), bilinmeyen bağ uyarısı.

## 2026-12-22 · Pascal yazısı ve kartlar (P1–P4)
`uw new` artık Pascal yazar (`native_text = 4`, `uw_core/src/pascal/`); krallık tek kartta (`project/cards.rs` + veri `kit-meta/links.toml`): grup içine yerleşir, sırayla okunan listelerin hepsinde eşi olur, başlangıç değerleri Native'in verdiği yere yazılır. Native'in kendi kartları da bunları gösterir (`king`, `banner`, `renown`, `foodBonus`…).
Doğrulama: 12.815/12.815 kayıt, 32/32 dosya aynı; yeni krallık ve değiştirilmiş Swadia derlemesinde her fark tek tek okundu. Bulgu: bir kaydın adı `1` olabiliyor (sayıyla karışıyordu). Oyunda denenmedi (CHECKUP). Eksik: kitapta olmayan bağ için uyarı; yeni şehir (`.sco` kopyası). Sıradaki: P5.

## 2026-12-21 · Okunaklı Native 4: modcu gibi yazma denemesi
Küçük özellikler sıfırdan yazıldı, takılan yer düzeltildi: projenin kendi kayıtları birbirini tanıyor (`form::own_ref` yer tutar, `load.rs` her tablo sıralanınca numarayı koyar), konum adları kendi yazmacını alır (`spot = agent(x).position` sessizce yanlıştı), yeni kayıtta gereksiz alanlar istenmez (`form::unsaid`), hatalar doğru adı söyler (`uw_atlas::near`, `records::wrong_part`). 32/32 aynı, eski proje kopyası aynı, dilbilgisi 4.997/4.997. Oyunda denenmedi (CHECKUP). Sıradaki: konumu `fn`'e adla verip alma, `require`, ses kaydının `field_1` adları.

## 2026-12-21 · Okunaklı Native 3c: betiklerde konum adı
`Registers` artık konumları da izliyor (okunan, çağrılanın bozduğu, çağıranın sonra okuduğu; x/y eksenleri ayrı; döngünün başa dönüşü ve aynı kaydın sonraki bloğu dahil). `posN` 3.356 → 1.302; `ui(x).position = (…)` 612 → 718. 32/32 aynı, eski proje kopyası aynı, dilbilgisi 4.997/4.997; iki dosyası değiştirilmiş proje yalnız o iki kaydı değiştirdi. `cheat_mode == 1` sayı olarak kaldı (Native'de 2 ve 3 de var). Sahibinin PATH'indeki `uw` 0.3.1'di, 0.4.0 yerel derlemesiyle değiştirildi. Oyunda denenmedi (CHECKUP).
Ayrıca kanıtlandı ve düzeldi: birbirini çağıran iki kendi `fn`'i metnini aynı yazmaçta tutabiliyordu (yanlış ad görünürdü). `tidy::clashes` bulur, `Project::texts_clash` kayıtları başka yazmaçla yeniden okutur; kendini çağıran `fn` hata alır.

## 2026-12-21 · Okunaklı Native 3b: arayüz yerleri tek satır, konumlara ad
`pos1.x = 10; pos1.y = 700; ui(x).position = pos1` → `ui(x).position = (10, 700)` (612 satır); bloğun kendi kurduğu konum adlı (`player_agent_position = player_agent.position`); `posN` 5.804 → 3.356. Değişen satır kendi konumunu kurar (`init_position`, boş `pos53..59`); sonra okunan konum satırlarını korur. 32/32 aynı, eski proje kopyası aynı, dilbilgisi 4.997/4.997. Oyunda denenmedi. Sıradaki: betiklerde konum adı (çağıranların okuduğunu bilmek gerek).
