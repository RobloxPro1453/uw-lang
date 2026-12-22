# İlerleme

En üstte en yeni. Kayıt başına **en çok 5 satır**: ne yapıldı, ne bulundu, nerede takıldı, nasıl doğrulandı, sıradaki ne. Ayrıntıyı tekrarlamayın; ilgili belgeye yönlendirin. Kayıt silinmez; 10 kaydı geçince eski aylar `docs/arsiv/progress-<yıl>-<ay>.md`'ye taşınır (2026-11: `docs/arsiv/progress-2026-11.md`; 2026-12 başı: `docs/arsiv/progress-2026-12.md`), kalıcı bilgi `docs/KNOWLEDGE.md`'ye.

> Kayıtlar tarihçedir; güncel ölçüler `docs/ROADMAP.md` ve `docs/meclis/DEVIR.md`'de.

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

