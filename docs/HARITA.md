# Belge haritası

> Durum: canlı. Projenin **her** belgesi burada bir satırla durur: ne işe yarar, durumu ne, ne zaman okunur.
> Haritada olmayan belge, "kayıp belge" sayılır: `cargo test` bunu yakalar (`crates/uw_cli/tests/docs_map.rs`).
> Kurallar: `.evrim/otonom/KARARNAMELER.md` > "Belge yaşam döngüsü". Arşiv (`docs/arsiv/`) varsayılan olarak **okunmaz**.

## Okuma sırası (her oturum)

1. `AGENTS.md` (kurallar + Assembly → Python perspektif anayasası) → `docs/meclis/DEVIR.md` (neredeyiz, sıradaki; kısa).
2. İşin konusuna göre aşağıdaki tablodan **yalnız ilgili** belge; büyük belgede `grep`, baştan sona okuma yok.

## Canlı belgeler (her zaman güncel; değişen gerçeği ilk bunlar yansıtır)

| Belge | Ne | Nasıl güncellenir |
|---|---|---|
| `docs/meclis/DEVIR.md` | Şu an neredeyiz, sıradaki 3-4 adım, haftanın tuzakları | Oturum sonunda baştan yazılır, ~50 satır |
| `docs/ROADMAP.md` | v1 yapım kitabı (Büyük Meclis 2): duraklar S (stres + kolaylık), A0, A, B0/B, C, E, D, F–O, P (mühürlü v1 ile kör sınav, çok mod), Q (kök neden meclisi), R (kalıcı mühür + Codex = v1 bitişi) (amaç, giriş koşulu, adımlar dosya+test, sınav, kayıt, risk, ölçü), bağımlılık grafiği, açılış/kapanış taraması | Etkin durağın adımları işaretlenir; baştan yazım yalnız durak sınırında meclisle |
| `docs/bilgi/ilerleme-yuzdesi.md` | İlerleme standardı (2026-12-11): ağırlıklı durak payı (toplam 100) + kanıt merdiveni (audit→oyun), ölçüm günlüğü, kararname metni | Yüzde sorulunca; her dalga birleşiminde yeniden ölçüm |
| `docs/bilgi/v1-yuzde50-saldiri-plani.md` | V1 %50 saldırı planı (100 ajan operasyonu): durak bazında kredi hesabı (%34,6→%50), 5 alt-dalga × 20 şerit listesi, sahibi oyun partileri, riskler | Operasyon boyunca; her alt-dalgada işaretlenir |
| `docs/bilgi/sal-e09-migrate.md` | SAL-E09 hükmü: `migrate` açılmıyor — anayasa kapısı geçer ama M-D2 kanıtı yok (S1 DENEY yok, CHECKUP #16 boş, `$uw_save_schema` globali yok); açılma sırası | `migrate` sorulunca; S1/M2 bitince |
| `docs/bilgi/sal-e02-s1-checkup.md` | SAL-E02 sahibi kartı: S1 eski kayıt deneyinin hazır adımları (merchant v1 kaydet → alan+liste ekle → v2 derle → eski kaydı yükle); `$uw_save_schema` yazımı kodda, sonuç alanı boş | S1 oyunu oynanırken; sonuç KNOWLEDGE'a `[DENEY S1]` yazılınca |
| `docs/bilgi/fn-degeri-tasarimi.md` | SAL-A07/B3.6: fonksiyon değeri `fn(T) -> U` tasarımı — yüzey + izin matrisi, B-fnv oyun sonucuna bağlı çift-yollu indirme, entegratör bağlama noktaları ve K-maddeleri; bekleyen sözdizimi `examples/probes/fn_value_syntax/` | B3.6/parser iskeleti işinde; B-fnv sonucu yazılınca yol seçimi |
| `docs/bilgi/DERLEME_SURESI.md` | Derleme süresi ölçümü (2026-12-18, HEAD 018fc7aa): `uw build examples/alex` debug duvar 38.8–40.6 s, kit %85–87 (29 Python 2.7 adımı); `UW_TIMINGS=1` alt adım ölçümü; güvenli hızlandırma önerileri ve riskleri | Derleme hızı sorusunda; kit adımları değişince yeniden ölçüm |
| `docs/ILERLEME.md` | Eski betik-temelli ilerleme standardının kaydı (yerine yukarıdaki dosya geçerli) | Tarihçe |
| `docs/PROGRESS.md` | Son 10 oturum kaydı (≤5 satır) | En üste eklenir; 10'u geçince eskiler arşive |
| `docs/VISION.md` | Sahibinin hedefi ve kararları | Yalnız sahibinin sözüyle |
| `docs/BILGI_DIZINI.md` | **Bilgi dizini:** projede neyin nerede olduğu (komutlar, kit-meta, docs/bilgi, dersler, deney döngüsü); her oturum işe başlamadan okur | Oturum başı; "bu zaten biliniyor mu?" |
| `docs/amiral-gemisi/ON_RAPOR.md` | **Amiral gemisi mod (tüccarlık) ön raporu:** sahibinin taslağı, oynanış döngüsü, UW ile yapılabilirlik, meclis gündemi, kalite çıtası, v1 bitiş ölçütü | Amiral gemisi meclisi ve tasarımı |
| `docs/CHECKUP.md` | Bilinen hatalar, sahibinin oyunda deneyecekleri | Kapanan madde silinir |
| `CHANGELOG.md` | Kullanıcının göreceği değişiklikler | En üste |

## Geçerli kararlar (mimari; değişikliği meclis ister)

| Belge | Ne | Durum |
|---|---|---|
| `docs/meclis/v2/DIL_V1.md` | **UW v1 dil şartnamesi** (donmuş tasarım): gramer, türler, modüller, olaylar, `wait`, `new`/`override`, bellek ve kayıt, hata modeli | **Tek geçerli dil tanımı**; yeni yapı yalnız meclisle buraya |
| `docs/meclis/v2/` | Büyük Meclis 2 (2026-11-29): `KARAR.md` (kararlar, oylar), `SINAVLAR.md` (v1 ile yazılmış 6 sınav programı), `TASARIM.md` (meclisin düzeni), `calisma/` (ham kâğıtlar; gerekmedikçe okunmaz) | **En güncel** yol ve dil kararı |
| `docs/meclis/v2/STRES_LND.md` | S1 stres sınavı: Light & Darkness envanterinin 113 mekaniği (rapor yeri, güven; v1 yapısı ve sonuç S1'de dolar) + S2 ölçüm seti (10 mekanik, bugünkü UW ve kit yerleri) | S durağında; açıldı 2026-11-29 (iskelet) |
| `docs/meclis/v2/S3_GUNDEM.md` | S3 sadeleştirme meclisinin gündemi (G1–G6: kısa yazımlar, troop/agent, bool, olay adları, `key_`, `;`/yapıştırma); karar vermez | S3'ten önce; S1/S2 işaretleri sona eklenir |
| `docs/DIL_PASCAL.md` | **UW'nin yeni yazılışı (Pascal gibi) ve kendi Native şablonumuz** (sahibi, 2026-12-21): dil kuralları, kartlar, bağ kitabı, P1–P9 adımları | **Geçerli yüzey ve plan**; dil işine başlamadan okunur |
| `docs/dil/CORE-v0.md` | Bugünkü derleyicinin (`uw_core`) gerçekleştirdiği dilin tanımı; v1'e geçiş `DIL_V1.md` §19 | Geçiş belgesi: durak durak v1'e çevrilir, v1 tamamlanınca arşive |
| `docs/dil/D3-SOZLUK.md` | Kitten otomatik kolay İngilizce ad üretme kuralları (`uw easy` R1–R14) | Canlı; sözlük üreticisi kuralları |
| `docs/dil/sal-b10-reading-native.md` | SAL-B10 (F12) taslağı: CORE-v0 "Reading Native" (§A) + Türkçe kılavuz §3.6 (§B) + İngilizce guide §3.7 (§C); view.rs uygulamasına göre, B01–B09 bekleyenleri dürüst işaretli | Taslaklar ilgili belgelere işlenince güncelle; §A–C işlenince bu dosya arşivlik taslaktır |
| `docs/dil/sal-c09-escape-hatch-events.md` | Kaçış kapısı (`ms { }`) + tabloya göre olaylar referansı (46 `ti_*` + 55 `game.*` kapısı, kit kanıtıyla) | SAL-C09/H7 canlı referans; `ms` ne zaman, olay hangi tabloda — bakılacak ilk yer; K-item'lar §3'te |
| `docs/dil/sal-c20-empty-base.md` | Boş taban harita ön ayarı (I10/I11): karar tablosu, harita biçimi + kanıtları, entegratör kancası ve "10 dakikada boş dünya" kılavuz taslağı | SAL-C20; R3 oyun sonucu gelince `resolve` tek satır değişir |
| `docs/bilgi/bos-taban-kayit-tasarimi.md` | Boş taban hardwired kayıtları tasarımı (Tur2-T5): 61 kaydın tablo bazında eksik-alan envanteri, seçenekler (A şema+tasarlanmış yer-tutucu önerisi, B Native kopyası reddi, C minimum alan reddi), strings pilotu adımları, meclis soruları | T5 kararı; pilot uygulama meclis onayıyla |
| `docs/bilgi/legacy-altinlari-karar.md` | 28 legacy altın kasanın taşıma/emeklilik kararı (Tur2-T15): grup tablosu (EMEKLİ hata kasaları, TAŞI kayıt/genel, KARAR BEKLER save/area), K4 kritik yolu notu | T15; taşıma adımları öncesi |
| `docs/guide.md` | Halka açık İngilizce rehber: yeni (Pascal gibi) dil; her örneği `uw_cli/tests/pieces.rs` derler | Dil değişince, örneğiyle birlikte |
| `docs/guide-classic.md` | Eski `{ }` yazımının rehberi (`uw_core/tests/guide_examples.rs` okur) | Yalnız eski yazımla yazılmış mod için |
| `docs/LLM.md` | `uw llm` üretimi LLM özet belgesi (proje düzeni + kelime işaretçileri + tuzak listesi) | `uw llm --out docs/LLM.md` ile yeniden üretilir |
| `docs/ARCHITECTURE.md` | Sistemin parçaları (13 crate, Assembly → Python ilkesi, staging, `slots.lock`, dağıtıcılar) | Mimari değişince |
| `.evrim/otonom/KARARNAMELER.md` | Kalıcı yöntem/mimari kuralları | Yeni kural eklenir; geçersizleşen "(yerini aldı: …)" işareti alır |

## Başvuru (gerekince okunur)

| Belge | Ne |
|---|---|
| `docs/DEVELOPMENT.md` | Derleme, test, çekirdek dile genel olanak ekleme |
| `docs/KNOWLEDGE.md` | Denenerek öğrenilmiş tuzaklar (kısa günlük) |
| `docs/WORKER.md` | "Çalış" denince tur düzeni |
| `docs/kilavuz/UW_KILAVUZU.md` | Eski `{ }` yazımının Türkçe kılavuzu (`guide_examples.rs` okur) |
| `docs/kilavuz/REHBER.md` | Türkçe kılavuz (yeni dil). Sözü `docs/kilavuz/rehber.metin.md`'de, örnekleri `docs/guide.md`'den; `python py/kilavuz.py` üretir, elle düzenlenmez |
| `docs/std/` | Standart kütüphane (`std.*`) başvurusu: `crates/uw_core/std/*.uw` doc yorumlarından üretilen indeks (`docs/std/README.md`) ve modül sayfaları; `python tools/gen_std_docs.py` ile yenilenir, `--check` bayatı yakalar (`std_docs` testi) |
| `docs/bilgi/README.md` | Bilgi tabanı kuralları (kanıt etiketleri) |
| `docs/bilgi/WSE2.md` | WSE2 işlem/tetik/kanca envanteri (M01): `header_operations_addon.py` 705 satır / 489 tanım / 484 benzersiz opcode, kit 1.171 ile 35 genişletilmiş + 1 çakışan kod (1004), 20+1 tetik, 11 kanca, kit sınırları (`process_operations.py:432`, `process_skins.py:47`), lisans durumu, `target = "wse2"` hedef profili tasarım önerisi/riskler/ROADMAP adayları ve 484 adlık Ek A; kod/kit-meta değişmedi | WSE2 hedef profili tasarlanırken ya da izin/bağımsız doğrulama, kit sınırı ve sürüm kapısı kararları için |
| `docs/bilgi/LUA_KARSILASTIRMA.md` | Lua (Warband-Lua-Examples, MIT) karşılaştırması (M02): 153 dosya/36 Lua/9.864 satır, olay-zamanlayıcı-UI-kayıt-kütüphane kalıplarının gerçek UW karşılıkları, tip/güvenlik/kayıt/performans/WSE2/lisans karşılaştırması, dil için 8 aday ders (LUA-1..8), 3 port fikri, açık kalanlar; kod/örnek değişmedi | Lua kalıpları veya WSE2 Lua köprüsü değerlendirilirken, dil/std/Studio aday dersleri için |
| `docs/bilgi/SAV_BICIMI.md` | Kayıt dosyası (`.sav`) biçimi araştırması (S30): 1.174 alan alan okuma haritası, `slots.lock`/`variables.lock`/`flows.lock` ↔ kayıt eşlemesi, gerçek 14 kayıtla ölçüm, mevcut kilit kodu/testleri, otomatik uyum testi tasarımı, lisans ve riskler | `.sav` okuyucu/Save Guard testi yazılırken; biçim veya kilit değişince |
| `docs/bilgi/KORPUS_ADAYLARI.md` | Korpus adayları (K01): açık kaynak Warband modlarının lisans/kaynak/boyut envanteri, mevcut 17 modun profili ve derlenmiş `.txt` durumu, `uw corpus`/`uw roundtrip --txt` gereksinimleri, korpusa eklenebilirlik hükümleri, K02 öncelikli indirme ve dışarıda tutma kuralları |
| `docs/bilgi/KORPUS_SONUC.md` | Korpus sonuçları (K02): ACAN MIT kaynak doğrulama/yerleşim, `uw corpus` 17↔18 mod profili (+62 `.py`, 417.255 satır, 227.736 kullanım, 33 yeni op, 1 yeni `ti_*`), 15 yerel read-only aday profili, 8 derlenmiş `.txt` klasöründe `uw roundtrip --txt` (61.954 blok %100, 103.725 kayıt exact) ve 6 atlama/ayrıştırma kalıbı (P1-P6), ACAN roundtrip açığı | K03 dil eksikleri sınıflandırmasında ve txt ayrıştırıcı/eski dönem biçim işlerinde |
| `docs/bilgi/KORPUS_EKSIK_SINIFLANDIRMA.md` | Korpus eksiklerinin sınıflandırılması (K03): P1–P6 kök nedenleri (0 dil eksiği; 4 eski biçim + 2 araç/okuyucu sınırı), ek araç uyarıları (U1–U6: exit 0, grup izolasyonu, sessiz id listesi), ACAN'ın 33 op + `ti_on_switch_to_map` kit/DIL_V1 değerlendirmesi, ROADMAP aday maddeleri (ROADMAP değiştirilmedi) ve K04 parite girdisi; kanıt `dosya:satır` | P1–P6 düzeltme/ROADMAP planlamasında, K04 parite modu tasarımında ve txt ayrıştırıcı işlerinde |
| `docs/bilgi/KORPUS_YEREL.md` | Yerel korpus profili (K06): Diplomacy Plus 4.3 ve Gekokujo VE lisans/kaynak durumu, dosya/boyut/satır sayıları, taze uw corpus profilleri (30/182.792/100.039/740/31; 50/202.696/108.228/744/32), Gekokujo roundtrip %100 (7.112 blok, 15.462 kayıt exact), dil kalıpları, K02/K03 karşılaştırması, riskler; kod/çıktı repoda yok | Yerel read-only mod profilleri ve Diplomacy/Gekokujo ailesi karşılaştırmalarında |
| `docs/bilgi/UI_ENVANTER.md` | Arayüz (presentation/overlay) envanteri: 52 motor işlemi + 5 sunum tetiği, bileşen türleri, animasyon/fare/klavye/koordinat/yazı sınırları, öncelik sıralı kanıtsız deney listesi (Faz 0/1) |
| `docs/bilgi/UI_KALIBRASYON.md` | Overlay türlerinin oyunda ölçülmüş davranışı: ekran birimi, tür başına kayma (dx), çapa, boyut 1 genişliği, renk/alfa, çöken yazımlar, deney 1–14 sonuçları, açık sorular (U01) |
| `docs/bilgi/STD_UI_TASARIM.md` | std.ui tam tasarımı: koordinat sözleşmesi, kalibre yerleştirme, bileşenler, düzen, ekran kalıpları, derleyici uyarıları, sim/Studio tek kaynak (U02, onaylı) |
| `docs/bilgi/SIM_EKSIK.md` | `uw_sim` eksik işlem envanteri (V01): kitin 1.060 native işleminden desteklenmeyen 737'sinin V02–V09 ailelerine tam bölümü, her işlem için anlam/açıklama kaynağı-güven kodu, zorluk/öncelik notu ve öneri sırası | V02–V09 sim işlem ailelerine başlamadan önce; `supported_ops()` değişince güncellenir |
| `docs/bilgi/STUDIO_EKOSISTEM_ONERILERI.md` | Studio'ya Bannerlord/Skyrim iş akışlarından 10 somut öneri (D03, araştırma): xEdit çatışma görüntüleyici, Harmony kanca zinciri, Bannerlord.ModuleManager/LOOT bağımlılık sağlığı, Wabbajack/BLSE yayın manifesti + ön kontrol, BUTR.CrashReport hata paketi + gruplu log, çeviri sürüm taşıma, MO2/Vortex paket dosya çakışması + dış değişiklik, UIExtenderEx hedefli Watch önbelleği, MCM mod ayarları, Harmony V3Compat uyumluluk tarayıcısı; her biri için kanıt, bugünkü karşılık, atölye, UW uyarlaması, maliyet, lisans, öncelik ve ROADMAP adayı | Studio ekosistem/iş akışı tasarım ve yapım görevleri planlanırken; onay bekleyen atölye tasarımlarıyla çakışma kontrolünde |
| `docs/bilgi/studio_denetim/` | Studio denetimi: Morgh, Thorgrim, oyun içi Edit Mode, OpenBRF ve topluluk araçlarıyla karşılaştırmalı özellik matrisleri, iş akışı farkları, tam kapsam tasarımları (birlik+eşya, harita, sahne, varlık, genel yapı) |
| `docs/bilgi/studio_gorunus/ELESTIRI.md` | Studio'nun panel panel estetik ve işlev eleştirisi (tarayıcıda gerçek veriyle açılıp görüntülendi): her yerde tekrar eden 12 sorun, panel tablosu, düzeltme ilkeleri | Studio tasarım sistemi ve panel yeniden giydirme işlerinden önce |
| `docs/bilgi/studio_gorunus/TASARIM_SISTEMI.md` | Studio tasarım sistemi (G03): üç tema (Koyu, Açık, UWLANG ortaçağ), 5 adımlı yazı ölçeği, renk anlamı, 10 düzen kuralı, geliştirici ayrıntıları anahtarı | Studio'da bir paneli yeniden düzenlemeden ya da yeni panel yazmadan önce |
| `docs/bilgi/studio_gorunus/UX_PLANI.md` | Studio UX/UI baştan kurulum planı: kök neden, araştırma kuralları, 10 iş, 28 panel → 7 alan + Uzman modu, 4 sayfa şablonu, bütçe, bileşen kiti, F0–F9 fazları | Askıda (2026-12-19): yerini ARAC_MERKEZI_PLANI aldı; yalnız §0 kök neden dersi için |
| `docs/bilgi/studio_gorunus/ARAC_MERKEZI_PLANI.md` | Studio Araç Merkezi planı: topluluk araçlarını (OpenBRF Redux, Thorgrim, Morgh, Cartographer, W.R.E.C.K., WSE2) çalışırken indirip açan, UW kaynağıyla `.txt`/`.brf` köprüsünü kuran yapı; katalog, lisans/güvenlik kuralları, A0–A6 fazları | Askıda (2026-12-19, sahibi Studio'yu rafa kaldırdı); Studio'ya dönülürse |
| `docs/bilgi/studio_tasarim/HIKAYE_ATOLYESI.md` | Hikâye Atölyesi tasarımı (S10, ONAY): diyalog + menü + akış birleşimi, Native kancaları, menü seçenekleri ve arka plan resmi, akış görselleştirme, oyun içi görünüm taklidi önizleme, yazma veri modeli ve geçiş planı | S11 Hikâye Atölyesi yapımı öncesi; ONAY sonrası başvuru |
| `docs/bilgi/studio_tasarim/YERLESIM.md` | Studio yeni yerleşim tasarımı (S02, ONAY): 27 panelin birleştirme haritası, Kayıt/Hikâye/Varlık/Harita atölyeleri, sol/sağ/alt bölge, sekmeler, komut paleti, kısayol düzeni, profiller, geçiş planı |
| `docs/bilgi/studio_tasarim/CEVIRI.md` | Çeviri Atölyesi / yerelleştirme tasarımı (S12, ONAY): bugünkü panelin durumu, Warband `languages/<dil>/*.csv` biçimi ve kenar durumları, eksik/eskimiş takibi, bağlamlı çeviri, sözlük ve denetimler, toplu içe/dışa aktarma, veri modeli, ASCII krokiler, geçiş planı ve riskler | S13 Çeviri paneli yapımı öncesi; ONAY sonrası başvuru |
| `docs/bilgi/studio_tasarim/HARITA_ATOLYESI.md` | Harita Atölyesi tasarımı (S14, ONAY): Thorgrim paritesi özellik matrisi, parti araçları, yükseklik/doku fırçaları, statik su, tel kafes, kasaba gizleme, mini harita, geri al, `map.txt` güvenli yazım sözleşmesi, prosedürel üretim ve lisans/atıf kuralları, ASCII krokiler, kısayollar, veri modeli, riskler ve S15–S17 geçiş planı | S15–S17 Harita Atölyesi yapımı öncesi; ONAY sonrası başvuru |
| `docs/bilgi/studio_tasarim/SCO_BICIMI.md` | Sahne (`.sco`) biçimi araştırması (S18): v0/v2/v3/v4 başlık, `mission_objects`, AI mesh, terrain RLE katmanları, gerçek dosya ölçümleri, oracle repack riskleri, bizdeki mevcut durum ve Studio/Edit Mode karar önerisi | S19 Sahne Atölyesi tasarımı ve `.sco` okuyucu/yazıcı işleri öncesi; biçim/ölçüm değişince |
| `docs/bilgi/studio_tasarim/SAHNE_ATOLYESI.md` | Sahne Atölyesi tasarımı (S19, ONAY): Harita Atölyesi içinde Sahneler & Proplar + Sahne belgesi, 6 mod + Sahne Ayarları, kısayollar/gizmo/dönüşüm kuralları, 3B görünüm + BRF entegrasyonu + HTTP/oyun dışı önizleme taklidi, ham bölüm korumalı `.sco` yazıcı/oturum/undo/yedek/çakışma/doğrulama, Edit Mode köprüsü, ASCII krokiler, veri modeli, P0-P2 eksikleri, lisans, geçiş planı ve riskler | Sahne Atölyesi yapım görevleri (salt-okur atölye, güvenli yazıcı + Nesneler, zemin/AI modları) öncesi; ONAY sonrası başvuru |
| `docs/bilgi/studio_tasarim/KAYIT_ATOLYESI.md` | Kayıt Atölyesi tasarımı (S05, ONAY): Morgh paritesi alan envanteri, 27 tablonun form düzeni ve ASCII krokileri, `.uw`'ye yazma / `like` ile kopyalama / kilit ve kayıt uyumu uyarısı, toplu düzenleme, iki kayıt karşılaştırma, geri al-yinele, geçiş planı, riskler | S06–S09 Kayıt Atölyesi yapımı öncesi; ONAY sonrası başvuru |
| `docs/bilgi/studio_tasarim/TWEAK_AYARLARI.md` | Oyun Ayarları Izgarası tasarımı (S29, ONAY): TweakMB-Reborn 491 kayıtlık katalog envanteri, 1.174 katalogu ile 1.171 kit kaynağı farkları, kit satırına bağlı ayar kaydı ve G/R/D sınıflaması, kitte doğrulanan 152 güvenli ayarın kit dosya:satır + UW yazım kalıpları (P1–P5), kapsam dışı alanlar, ASCII ızgara/arama/önizleme/geri al tasarımı, veri modeli, riskler ve yapım iş paketleri | Oyun ayarları ızgarası yapım görevi açılmadan önce; ONAY sonrası başvuru |
| `docs/bilgi/derleyici/DIAGNOSTIK.md` | Diyagnostik kütüphanesi kararı (L05): ariadne, annotate-snippets, miette, codespan-reporting adayları; bugünkü `uw_diag` çıktısıyla gerçek hata örnekleri, özellik/lisans/bakım/bağımlılık tablosu, geçiş maliyeti ve riskler, karar önerisi (çekirdek sıfır-dep kalır; rich katman için tek aday annotate-snippets) |
| `docs/bilgi/derleyici/HATA_DENETIMI.md` | Hata mesajı kalitesi denetimi (L12): 35 `E0xxx` kodunun örnek/tetikleyici, mesaj, yardım, did-you-mean, span ve puan tablosu; kök bulgular (kod kaybı, çift `help:`, jargon), en kötü 30 için İngilizce mesaj+yardım taslağı ve L13 öncelik sırası |
| `docs/bilgi/derleyici/INSTA.md` | Golden testlerini `insta`'ya taşıma değerlendirmesi (L06): 373 golden vaka/717 beklenen çıktının gerçek sayımı, mevcut harness'ın dokunduğu yerler, `insta`/`expect-test`/`trybuild` lisans-uygunluk-maliyet tablosu, kazanç/riskler, izole worktree'de tek aile (`regalloc_*`) pilot dalı ve geri dönüş planı, koşullu kademeli geçiş karar önerisi |
| `docs/bilgi/derleyici/FMT.md` | CST (rowan) ve `uw fmt` tasarımı (L07, ONAY): bugünkü lex/parse kaybı, kayıpsız CST ve `uw_core` geçiş planı, `uw fmt` stil/yorum/satır sonu/kırma kuralları, dört kapılı güvenlik, CLI/LSP/Studio entegrasyonu, kayıp riskleri, geri dönüş, adım planı ve test stratejisi |
| `docs/bilgi/derleyici/ARTIMLI.md` | Artımlı derleme ve LSP hızı araştırması (L08): rust-analyzer/ty/salsa dersleri, `uw check` ve `uw lsp` gerçek ölçümleri (didOpen/didSave 1.8–8.6 s, didChange 0.2–16 ms, line_col kaynaklı semanticTokens 15.5 s), basit iyileştirmeler ve Salsa kararı + adım planı | LSP/check hızı işlerinde; L09 birleşince ölçüm yenilenir |
| `docs/bilgi/REUSE.md` | REUSE uyumu değerlendirmesi (B04): SPDX başlığı mı `REUSE.toml` toplu beyanı mı, 3526 izlenen dosyanın kategori sayımı ve `reuse lint` başlangıç/pilot ölçümü, B03 lisans kapısıyla ilişki, PolyForm-Noncommercial-1.0.0 SPDX ifadesi, doğrulanmış `REUSE.toml` taslağı + CI adımı, uygulama planı, riskler ve geri dönüş; karar önerisi: toplu beyanla YAP (~0,5-1 gün) |
| `docs/acikkaynakarastirma/` | Açık kaynak araştırması: RAPOR.md (18 tema, 363 kaynak), notlar/ (18 ham not), repolar/ (274 depo için ayrı rapor + ENVANTER.md + _SABLON.md), 5 tema özeti (ozet_*.md), README.md sistem kuralları |
| `docs/bilgi/otomatik-oyun-testi.md` | Oyunu yapay zekânın kendisi denemesi: dış araçlar, hat önerisi, ilk deney |
| `docs/bilgi/baslangic-akisi.md` | Yeni oyunun başlangıç sırası ve nereden kesilir |
| `docs/bilgi/krallik-araligi.md` | Krallık/merkez/lord aralıkları (`kingdoms_begin..end` vb.): kitin tanımı, `game_start` kullanımı, 17 modun yöntemi, E12 aday karşılaştırması |
| `docs/bilgi/motor-siniri-yollari.md` | "Motor sınırı" denen her iddia, dolambaçlı yolları ve oyun deneyleri (karakter yaratmasız başlangıç dahil) |
| `docs/bilgi/diyaloglar-ve-ceviri.md` | Diyalog satır kimlikleri, resmî çeviri dosyaları |
| `docs/bilgi/harita.md` | Dünya haritası (`map.txt`) biçimi |
| `docs/bilgi/sal-d18-terrain.md` | SAL-D18/J7 terrain kararı: J-D2 olumlu kanıtı yok, `[-]` hükmü ve kanıt tablosu; araç kodu yok |
| `docs/bilgi/brf-formati.md` | BRF dosya biçimi (bölümler, köşe dalı, tuzaklar): Studio BRF görüntüleyicisinin temiz-oda belirtim notu |
| `docs/bilgi/studio_tasarim/BRF_BICIMI.md` | BRF (Warband 1.174 / 1.011) tam biçim spesifikasyonu: bölümler, mesh/deri/ek kare, iskelet/animasyon, çarpışma, malzeme/shader/doku, riskler ve okuyucu eksikleri — S21 yazıcı + S22 veri modeli girdisi |
| `docs/bilgi/studio_tasarim/VARLIK_ATOLYESI.md` | Varlık Atölyesi tasarımı (S23, ONAY): assets+model3d+audit+photo birleşimi, 8 sekme + ASCII krokiler, modül referans grafiği (eksik/kullanılmayan/çift), malzeme düzenleme, doku denetçisi, 3B/içe-dışa aktarma/LOD, veri modeli, güvenli kayıt/yedek/undo, S21/S24 geçiş planı, riskler ve P0-P2 eksik listesi | S25/S26 Varlık Atölyesi yapımı öncesi; ONAY sonrası başvuru |
| `docs/bilgi/txt-yol-haritasi.md` | **`.txt` → UW yol haritası (X0–X9):** kaynaksız modları derlenmiş `.txt`'ten UW'ye çevirme (decompile–recompile); dil-değişimi analizi, etiket çözümü, bayt eşitliği kapısı. ROADMAP G durağının `.txt` girişli karşılığı | X durağı adımları işaretlenir; ölçüler X5'te dolar |
| `docs/bilgi/decompile-x5-rapor.md` | **X5 bayt eşitliği raporu (2026-12-10):** Native 31/34 EQUAL (31/32 rebuilt bayt aynı; item_kinds 1 bayt atlas boşluğu), X3c skaler alanlar tamam (12.815 kayıt/27 tablo), bulunan 3 kök-düzeltme | X5 kapanış kanıtı |
| `docs/bilgi/turbo/` | **TurboUW hazırlığı (B02):** 33 `process_*.py` için birebir spesifikasyon (README'de kapsam tablosu, öncelik sırası, ortak davranışlar, mevcut Rust eksikleri, yol haritası önerisi) + 29 `header_*.py` ortak altyapı özeti; dosya:satır kanıtlı, lisans-güvenli özel anlatım | TurboUW yazıcıları tasarlanırken/yazılırken; kit adımı değişince |
| `docs/bilgi/sira-baglari.md` | Native kayıtlarının sıra bağları (hangi tablo sıraya bağlı) |
| `docs/bilgi/ornek-modlar.md` | `ornek-modlar/` klasöründeki 6 mod ve lisansları |
| `docs/bilgi/VIZYON_YOL_HARITASI_V2.md` | v1.0 dil bittikten sonraki uzun vadeli ürün ve ekosistem kurgusu (`TurboUW`, `UW Pack / Mod Merger`, `UW Suite`, `UW Sim`, `Worldgen`, `WSE2`) |
| `docs/bilgi/UW_STUDIO_TEMEL.md` | **UW Studio temeli (2026-12-09):** egui→Tauri kararı ve gerekçesi (8 araştırma), yığın (Monaco/xyflow/dockview), klasör düzeni, panel↔faz haritası, ertelenenler | Tauri kabuğu değişince |
| `docs/bilgi/MODCU_EKIBI_IHTIYACLARI.md` | **Modcu ekibinin Studio ihtiyaçları:** mevcut panellerin dürüst durumu, 13 yeni menü önerisi (Oyna/Çeviri/Atlas/Ekip/Varlıklar/Forge+/Yayın/Denge/Wiki/Save Guard/Harita/Sim/Sahne), dış araç karşılıkları, öncelik sırası | Yeni panel eklenince §3 işaretlenir |
| `docs/bilgi/anlam/` | Native kavramlarının anlamı (oyuncu, harita, zaman, bölgeler, diyalog, menü, asker, şehir) |
| `docs/bilgi/altyapi/` | **Maden dalga 1 özeti:** 17 modun elle kurduğu altyapı, `OZET.md` (ham taramalar arşivde) |
| `docs/bilgi/maden/` | **Maden dalga 2:** 12 konuda 17 mod karşılaştırması; her dosyanın sonunda "For UW" |
| `docs/TANITIM.md` | Tanıtım ve arama motoru (SEO): ad kuralı, yapılanlar, sırada olanlar, hazır İngilizce forum/Reddit/release/video metinleri |
| `docs/coverage-gold.txt` | `uw coverage --gold` girdisi (oyunda kanıtlanmış hücreler) |

## Makine kayıtları (insan okumaz; yalnız üzerinde çalışılan iş okunur)

| Yer | Ne |
|---|---|
| `.evrim/` | claudevolution: makbuzlar, şeritler, tur ölçümleri, otonom hafıza (DERSLER, GUNLUK, SORULAR, NOTLAR …) |
| `kit-meta/` | Kitten üretilen ya da elle tutulan veri (easy, corpus, records, core) |
| `crates/uw_core/std/` | UW ile yazılmış standart kütüphane (C1.5): `math.uw`, `ui.uw`; `uw` içine gömülü, `import std.math` ile adlanır, çağrılmayan işlev derlemeye girmez; projede `std/` klasörü hatadır |
| `crates/uw_studio/` | UW Studio **çekirdek lib'i** (penceresiz, binary yok): `engine.rs` saf `rawops.json` modeli+xref, `storage.rs` decompile klasörü yükleyici, `data.rs` `uw-flow/1` modeli + `flow_from_rawops`; `layout.rs`/`text.rs` ölü egui kalıntısı (çağıranı 0, silinmesi taşıma planında). Masaüstü uygulama `studio/` (Tauri) altındadır; eski egui kabuğu `docs/arsiv/uw_studio_egui_kabugu/` |
| `studio/` | **UW Studio uygulaması** (Tauri v2 + React, 20 komut): ön yüz `studio/src/` (App kabuğu; 14 PanelKind — welcome/editor/flow/decompile/console/problems/forge/photo/model3d/play/translate/atlas/team/assets — artı Sidebar'daki Explorer dosyası, toplam 15 panel dosyası; tek `store.tsx`, `api.ts` sözleşmesi), arka uç `studio/src-tauri/` (tek `lib.rs`). Photo ayrı tam-ekran bench modu (fabric, DDS oku/yaz; Esc ile koda dönüş). Temel: `docs/bilgi/UW_STUDIO_TEMEL.md`; bütün-repo düzen tasarısı: `yeniduzen-tasari/` (aşağıda) |
| `kit-meta/anlam/` | DeepSeek 2026-11-30 yapılandırılmış anlam verisi: işlemler (tür, birim, bağlam), `game_*`/`ti_*` kancaları, slotlar, globaller, 46 betik, S1 kit kopya kâğıdı, S2 Module System tarafı, motor tuzakları; girdiler `girdi/` (`py/anlam_prep.py`), denetim `py/anlam_check.py`; doğrulanmamış okuma, kullanmadan örnekle |
| `_yerel/stres-testi/` | Yerel, depoya girmez. `light-and-darkness-report/` = S1'in mekanik envanteri (`STRES_LND.md` kaynağı); `ligh and darkness bastan sona tum hikaye/` = **P kör sınavının tek girdisi** (Chapter I anlatı atlası; v1 mühürlenince yapay zekâ bunu okuyup modu birebir yapmaya çalışır) |
| `_yerel/arsiv/` | Yerel, depoya girmez: eski proje kopyaları (`geminiversion/`, `opencode-session/`), eski `hikayem/` dökümü, üretilmiş `flow*.json`; `README.md` neden taşındığını yazar; okunmaz |
| `_yerel/llm-raporlari/` | Dış LLM'lerin ham raporları (Manus vb.); süzülmeden karar dayanağı olmaz (`docs/bilgi/README.md` kanıt etiketleri) |
| `yardimciolabilir/README.md` | Yerel ön Ar-Ge kütüphanesi: 11 dış Warband aracı/projesi inceleme ve sentez raporları (`_raporlar/`; ön araştırma, %100 doğru kabul edilmez, yerel/depoya girmez) |
| `yeniduzen-tasari/` | **Bütün-repo modüler düzen tasarısı** (Tauri Studio evi merkezli): hedef klasör ağacı, panel/durum/backend tasarımı, adım adım taşıma planı (`09`), karar kayıtları (`10`). Taşıma bitince belgeler `docs/bilgi/` altına iner, klasör arşive iner; uygulanana kadar kod taşıması buradaki `09` sırasına göre yapılır |

## Arşiv (yerini yenisine bırakmış; varsayılan olarak okunmaz)

| Yer | Ne | Yerini alan |
|---|---|---|
| `docs/arsiv/README.md` | Resmî arşiv sicil kayıt defteri ve 3 yön değişiminin kök neden özeti | — |
| `docs/arsiv/dersler-2026-12.md` | DERSLER.md tavanı için birleştirilen/geçersizleşen 32 dersin özgün satırları (DeepSeek dönemi, kabuk, kota, bağlam, slot, setter, CodeRabbit) | Birleşik dersler `.evrim/otonom/DERSLER.md` |
| `docs/arsiv/devir-2026-12-06.md` | 2026-12-05/06 DEVIR bloklarının tamamı (temizlik planı, E durağı açılışı, oyundan kanıtlar, sahibinin yönü) | Kısa DEVIR `docs/meclis/DEVIR.md` |
| `docs/arsiv/meclis-yon1-yon2/` | İlk büyük meclis (KARAR, kanıt H1-H3, tasarım/eleştiri/itiraz), YÖN-2 proje modeli, opencode meclisi | Kalıcı kuralları KARARNAMELER + ARCHITECTURE'da; yön: maden |
| `docs/arsiv/kilavuz-yon1-yon2/` | Klasik v1 `.uw` (`uw_syntax`) döneminin 1.950 satırlık eski Türkçe kılavuzu (`UW_KILAVUZU.md`) | `docs/kilavuz/UW_KILAVUZU.md` + `docs/dil/CORE-v0.md` |
| `docs/arsiv/ogretici-eski-yazim/` | SAL-E11/E12 öğretici dersleri: eski `{ }` yazımını öğretiyordu | `docs/kilavuz/REHBER.md`, `docs/guide.md` |
| `docs/arsiv/meclis-yon3/` | YÖN-3A dünya durumu derleyicisi (`KARAR`, `M1-M4`) ve YÖN-3B ilk dil taslakları (`dil/KARAR-DIL`, `D1`, `D2`, `D4`) | `docs/arsiv/meclis-maden/KARAR.md`, `docs/dil/CORE-v0.md`, `docs/dil/D3-SOZLUK.md` |
| `docs/arsiv/MECLIS_GUNDEMI.md` | İlk meclisin gündemi | — |
| `docs/arsiv/devir-2026-11.md` | Eski devir notları (üst üste yığılmış) | `docs/meclis/DEVIR.md` |
| `docs/arsiv/roadmap-2026-11.md` | Eski yönlerin yol haritası (YÖN 2/3, Faz 0-6) | `docs/ROADMAP.md` |
| `docs/arsiv/roadmap-2026-11-29-meclis1.md` | Büyük Meclis 1. aşamanın A–O yol haritası (2. aşama bunu temel alıp yeniden kurdu) | `docs/ROADMAP.md` |
| `docs/arsiv/roadmap-2026-11-29.md` | D0–D9 dil çekirdeği, eski 11 maddelik sınav listesi, öneriler (Büyük Meclis öncesi) | `docs/ROADMAP.md` |
| `docs/arsiv/progress-2026-12.md` | PROGRESS'ten taşınan eski kayıtlar (2026-12 başı) | `docs/PROGRESS.md` |
| `docs/arsiv/progress-2026-11.md` | Eski ilerleme kayıtları (2026-11-22 ve öncesi) | `docs/PROGRESS.md` |
| `docs/arsiv/checkup-2026-11.md` | Budanmadan önceki CHECKUP (geçen/düzelen deneyler, K1–K2 anlatısı, Qwen maddeleri, eski ön yüz sınavları) | `docs/CHECKUP.md`, `docs/ROADMAP.md` A0/A |
| `docs/arsiv/knowledge-2026-11.md` | KNOWLEDGE'ın 2026-11-15 tarihçesi (Faz 0 deneyleri, ilk meclis ölçümleri) | `docs/KNOWLEDGE.md` "Eski bulguların özü" |
| `docs/arsiv/dallar-cv-2026-11.md` | 137 eski ucuz model dalı (`cv/T-*`, silinmedi): tarih, son commit, görev durumu, neden durdukları | Kodu Claude `master`'da yazar; tarifler `docs/arsiv/tasks/` |
| `docs/arsiv/tasks/` | Ucuz model tarifleri `T-001…T-225` ve raporları (2026-11-28'den beri ucuz model yok) | Tarihçe; kod Claude'da |
| `docs/arsiv/meclis-v2-calisma/`, `docs/arsiv/meclis-v2/` | Büyük Meclis 2 çalışma kâğıtları, `TASARIM`, `SABAH`, `ESKI_DENETIM` (meclis 2026-11-29 bitti) | Kararlar `docs/meclis/v2/KARAR.md`, dil `DIL_V1.md` |
| `docs/arsiv/graph_viewer/` | Menü akışı görüntüleyicisi briefi ve arşiv malzemesi (program `crates/uw_studio/`'ya terfi etti; `uw graph --json` kalır) | `uw graph` |
| `docs/arsiv/bilgi-denetim/`, `docs/arsiv/bilgi-stres/`, `docs/arsiv/bilgi-altyapi/`, `docs/arsiv/proje-kipi-deneyi.md` | Tek seferlik denetim raporları, eski ön yüzle stres ölçümü, 17 modun ham altyapı taramaları, bitmiş proje kipi deneyi (2026-12-06 temizliği) | `docs/bilgi/altyapi/OZET.md`, `docs/bilgi/maden/` |
| `docs/arsiv/meclis-v1/` | Büyük Meclis 1. aşama kararı (dört koltuk, A–O) | `docs/meclis/v2/KARAR.md` |
| `docs/arsiv/meclis-cekirdek/` | Çekirdek Dil Meclisi (kapsatma ilkesi P0, türlü değerler, dilimler) | `docs/meclis/v2/DIL_V1.md` (P0 §0'da) |
| `docs/arsiv/meclis-maden/` | Maden dil çekirdeği kararı (D0–D9, katmanlar) ve koltukları | `docs/meclis/v2/DIL_V1.md`, `docs/ROADMAP.md` |
| `docs/arsiv/dil/DIL_TAMAMLAMA_TEFTISI.md` | `uw_core` teftişi ve A/B/C tamamlama planı | `docs/ROADMAP.md` (B0, F, H) |
| `docs/arsiv/GEMINI_ONERILERI.md` | Dış modelin öneri havuzu | `docs/ROADMAP.md` "Bekleyen havuz" |
| `docs/arsiv/devir-2026-12-16.md` | DEVIR'in 2026-12-11 → 2026-12-16 eski bölümleri (Tur 2–25, öncelik sırası) | `docs/meclis/DEVIR.md` |
| `docs/arsiv/gece-roadmap-2026-12-10.md` | 2026-12-10 gece maratonu emir defteri ve sabah raporu | `docs/ROADMAP.md` |
