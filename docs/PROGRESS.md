# İlerleme

En üstte en yeni. Kayıt başına **en çok 5 satır**: ne yapıldı, ne bulundu, nerede takıldı, nasıl doğrulandı, sıradaki ne. Ayrıntıyı tekrarlamayın; ilgili belgeye yönlendirin. Kayıt silinmez; 10 kaydı geçince eski aylar `docs/arsiv/progress-<yıl>-<ay>.md`'ye taşınır (2026-11: `docs/arsiv/progress-2026-11.md`; 2026-12 başı: `docs/arsiv/progress-2026-12.md`), kalıcı bilgi `docs/KNOWLEDGE.md`'ye.

> Kayıtlar tarihçedir; güncel ölçüler `docs/ROADMAP.md` ve `docs/meclis/DEVIR.md`'de.

## 2026-12-21 · Okunaklı Native 4: modcu gibi yazma denemesi
Küçük özellikler sıfırdan yazıldı, takılan yer düzeltildi: projenin kendi kayıtları birbirini tanıyor (`form::own_ref` yer tutar, `load.rs` her tablo sıralanınca numarayı koyar), konum adları kendi yazmacını alır (`spot = agent(x).position` sessizce yanlıştı), yeni kayıtta gereksiz alanlar istenmez (`form::unsaid`), hatalar doğru adı söyler (`uw_atlas::near`, `records::wrong_part`). 32/32 aynı, eski proje kopyası aynı, dilbilgisi 4.997/4.997. Oyunda denenmedi (CHECKUP). Sıradaki: konumu `fn`'e adla verip alma, `require`, ses kaydının `field_1` adları.

## 2026-12-21 · Okunaklı Native 3c: betiklerde konum adı
`Registers` artık konumları da izliyor (okunan, çağrılanın bozduğu, çağıranın sonra okuduğu; x/y eksenleri ayrı; döngünün başa dönüşü ve aynı kaydın sonraki bloğu dahil). `posN` 3.356 → 1.302; `ui(x).position = (…)` 612 → 718. 32/32 aynı, eski proje kopyası aynı, dilbilgisi 4.997/4.997; iki dosyası değiştirilmiş proje yalnız o iki kaydı değiştirdi. `cheat_mode == 1` sayı olarak kaldı (Native'de 2 ve 3 de var). Sahibinin PATH'indeki `uw` 0.3.1'di, 0.4.0 yerel derlemesiyle değiştirildi. Oyunda denenmedi (CHECKUP).
Ayrıca kanıtlandı ve düzeldi: birbirini çağıran iki kendi `fn`'i metnini aynı yazmaçta tutabiliyordu (yanlış ad görünürdü). `tidy::clashes` bulur, `Project::texts_clash` kayıtları başka yazmaçla yeniden okutur; kendini çağıran `fn` hata alır.

## 2026-12-21 · Okunaklı Native 3b: arayüz yerleri tek satır, konumlara ad
`pos1.x = 10; pos1.y = 700; ui(x).position = pos1` → `ui(x).position = (10, 700)` (612 satır); bloğun kendi kurduğu konum adlı (`player_agent_position = player_agent.position`); `posN` 5.804 → 3.356. Değişen satır kendi konumunu kurar (`init_position`, boş `pos53..59`); sonra okunan konum satırlarını korur. 32/32 aynı, eski proje kopyası aynı, dilbilgisi 4.997/4.997. Oyunda denenmedi. Sıradaki: betiklerde konum adı (çağıranların okuduğunu bilmek gerek).

## 2026-12-20 · Okunaklı Native 3: yazı artık Module System'e benzemiyor
Konuşmalar tek ağaç (`talk/say/reply/goto/close`), `fn`, `mission`, numarasız `every`/`on` (`map_events.uw`), `spawn` satırları, öneksiz adlar (`talk_troop`, `occupation.x`), `native_text = 3`. 12.815 kayıt kanıtlı; 32/32 dosya kitin kendi derlemesiyle aynı. Bulgu: yeni ayrılmış kelimeler eski (sürüm 2) projeyi kırıyordu, eski proje kopyasıyla yakalandı, düzeldi ve testlendi. Oyunda denenmedi (CHECKUP). Sıradaki: oyun denemesi, N8.

## 2026-12-20 · Okunaklı Native 2: düz metin, silme, editör desteği (N5, N7)
`"{center.name} …"`, `return x`, tek satır hesap, yazım hatası önerisi, kayıt silme (turnuva sınavı), konuşmalar 1.346 → 166 dosya, Zed/VS Code (renk, hata, tamamlama, tanıma gitme). Dokunulmamış Native 32/32 aynı. Bulgu: `Atlas::resolve_ref` her aramada tabloyu baştan geziyordu; dizinle `uw new` 45,6 → 13,6 sn (debug). Oyunda ve editör penceresinde denenmedi (CHECKUP). Sıradaki: oyun denemesi, N8 (eski ön yüzü silme).

## 2026-12-20 · `uw new <mod>` = Native'in tamamı, okunaklı ve derlenir (0.4.0)
Yeni yazı dili (`uw_core::native`) ve kayıt biçimi (`records::form`): 12.815 kayıt yazılıp geri okunarak kanıtlanıyor (~7 sn), `uw build` aynı klasörü derliyor. Denendi: kayıt değiştirme, ekleme, konuşma silme, Türkçe harf, `const`, `global.`. `strings.txt` farkı iki uzun tire yüzündendi, düzeldi. Oyunda denenmedi (CHECKUP). Sıradaki: N5 (metin birleştirme), N7 (silme sınavı), Zed/VS Code renklendirmesi.

## 2026-12-19 · Öncelik: okunaklı Native
Sahibi ilk önceliği "Native'i UW ile okunaklı yapmak, yerinde değiştirmek" olarak koydu. Döküm incelendi: proje dökümü `uw view`'ın yazıcısını değil eski yazıcıyı kullanıyor (48.342 ham işlem çağrısı, 3.774 adsız slot). ROADMAP sırası N1–N8 olarak yeniden yazıldı. Kod değişmedi.

## 2026-12-19 · Studio rafa, derleyici odağı planı
Studio önce 5 sayfaya indirildi (`a7c4c1df`), sonra sahibi rafa kaldırdı. `ROADMAP.md` başına 7 adımlık derleyici sırası yazıldı. Ölçüm: üç örnekte 2.852 gizli tür belirsizliği notu, `uw coverage` debug ikiliyle 10 dakikada bitmedi, `uw new --from native` çıktısı derlenmiyor. Kod değişmedi. Sıradaki: adım 1 (ölçü ve hız).

## 2026-12-19 · Studio Araç Merkezi A1+A2 (sahibi: "başla bitir")
`ARAC_MERKEZI_PLANI`: `studio/src-tauri/tools/catalog.json` (6 araç, yalnız üst veri) + `tool_hub.rs` (sistem `curl.exe`, yalnız HTTPS ve izinli GitHub adresleri, SHA-256, zip-slip engeli, İndirilenler'den elle kurulum, `validate_launchable_exe` ile açma) + "Araçlar" sayfası. Doğrulama: `tool_hub` testleri 3/3, `tsc` temiz, OpenBRF Redux gerçekten indi ve kuruldu (SHA-256 kataloğa sabitlendi). Açılmadı (sahibi bilgisayarda çalışıyordu). Sıradaki: A0 elle 1.174 denemesi (CHECKUP), A3 `.txt` geri getirme köprüsü.

## 2026-12-19 · Kayıt sayfaları "kart" kalıbı (sahibi: "her sayfada kitap kadar yazı")
Beceriler `ux-psychology-tr`/`ui-design-review-tr`/`beautiful-ui-builder-tr` ile: Birlik sayfası sekmesiz karakter kartı (Kim/Güç/Silah ustalığı/Teçhizat, gerisi tek kapalı "Daha fazla ayar"), Eşya kartı (fiyat + türe göre ana değerler), SchemaForm ilk grup açık gerisi katlı, fraksiyon rengi renk seçici, `itp_merchandise` uyarısı kalktı. Doğrulama: `tsc` temiz, workshopModel 26/26, tarayıcıda (mock) Birlik/Eşya/Fraksiyon. Sıradaki: Oyun ayarları, Diyalog, Harita, Dosya kitaplığı aynı "önce iş, sonra ayrıntı" kalıbına.

## 2026-12-19 · Studio sayfa sadeleştirmesi (tüm sayfalar) + ağaç portreleri
Menü çubuğu tek "Menü" düğmesi; Eşyalar kullanımı sekmede; ağaçta "Portreleri çiz" (tek 3B görünüm sırayla çizer, `scene3d.snapshot`, oturum önbelleği; masaüstünde denenmedi, CHECKUP). Genel bakış görev bağlantıları; Oyun ayarları/Diyalog/Ekranlar/Harita/Dosya kitaplığı kit ayrıntıları `uw-dev` arkasında. Dosya kitaplığı boş yedek listesinde çöküyordu: düzeldi. Doğrulama: `tsc` temiz, tarayıcıda (mock) sayfalar gezildi.

## 2026-12-19 · Terfi ağacı + Eşyalar sayfası
Birlikler'de "Terfi ağacı" görünümü (`upgradeTree.ts` testli yerleşim, `UpgradeTreeView.tsx`): plan/parşömen zemin, rol madalyonları, ortak hedefe tek bağ, döngü kesilir; tıklanan birlik yandaki tek canlı 3B önizlemede (düğüm başı portre yok: WebGL bağlam sınırı ~16; sıradaki iş tek görünmez çizicide sırayla portre üretmek). ItemForm belge başlığı ve kit dilsiz. Kalan: ItemRail sağ sütunu sekmeye, üst menü çubuğu, Genel bakış/Harita/Diyalog/Ekranlar/Oyun ayarları. Doğrulama: `tsc` temiz, ağaç testleri 3/3, tarayıcıda Koyu+UWLANG (3B tarayıcı modunda çizilmez).

## 2026-12-19 · Studio kurgusu baştan (gezinme + belge sayfası)
Sahibi "hâlâ kusmuk" dedi; kurgu IDE'den mod atölyesine çevrildi (`TASARIM_SISTEMI.md` §5): `NavSidebar` (kelimeli alanlar, "Oyunda dene"), sekme şeritleri gizli (kod hariç), ikon çubuğu ve kalıcı dosya ağacı kalktı. Kayıt sayfası belge: TroopForm (Genel/Nitelikler/Ekipman/Bağlantılar, sağ sütun sekmelere), SchemaForm (Alanlar/Bağlantılar), seçiciler adla, boş sayfa eylemli. Bulgu: yüz kodları 2^53'ü aşınca `6.72e+57` gösteriliyordu (test eklendi). Doğrulama: `tsc` temiz, tablo testleri 26/26, tarayıcıda Koyu ve UWLANG. Sıradaki: Eşyalar formu (ItemForm/ItemRail), Genel bakış, Harita, Diyalog, Ekranlar aynı kalıba; üst menü çubuğu sadeleştirme.

## 2026-12-19 · Studio eleştirisi + tasarım sistemi + tarayıcı önizleme
Studio tarayıcıda gerçek veriyle açılıyor (`npm run dev:mock`); her panel görüntülendi, eleştiri `docs/bilgi/studio_gorunus/ELESTIRI.md`. Tasarım sistemi `TASARIM_SISTEMI.md` (sahibi: Koyu/Açık sade kurumsal, UWLANG ortaçağ dokunuşlu): 5 adımlı yazı ölçeği bütün Studio'ya uygulandı (2.071 yer), geliştirici ayrıntıları anahtarı (Ayarlar). Tablo Editörü: 14 düğme → arama + Projem/Tümü + Yeni + ⋯ + tek Kaydet; kit satırları/kilit tahmini/durum satırı gizli; Kimlik, Terfi ve terfi ağacı önek hataları düzeldi. Güvenlik: geri yükleme özetsiz yapılamaz. Doğrulama: `tsc` temiz, tablo testleri 25/25, tarayıcıda üç tema. Sıradaki: G08 diğer panelleri aynı kalıba.
