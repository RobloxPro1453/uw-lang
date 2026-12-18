# İlerleme arşivi (2026-12 başı ve öncesi)

`docs/PROGRESS.md`'den taşındı; en üstte en yeni.

## 2026-12-15 · UW Studio kurumsal yenileme + birleşik `uw` CLI/güncelleyici ekosistemi
Studio baştan sadeleştirildi: tek 34px üst çubuk (ortalanmış arama, tüm açılır menülere tekdüze SVG ikonlar, bütünleşik çalışma simgeleri), 30px daraltılabilir/sürüklenebilir Explorer (sanal kaydırma, 100k tavan, seçili klasöre oluşturma, `Delete`/`F2`/Gezgin'de göster), sağa sıfır dayalı scrollbar, adaptif sağ tık sistemi, BRF UV doku düzeltmesi, 4 tema (`Koyu`, `Açık`, dokulu `UWLang`, `Sistem`). `uw_cli`: okunaklı `uw --help` ve 4 adımlı `uw build` (`--verbose`), `uw studio`, `uw version`, `uw update` + GitHub Releases otomatik güncelleyici ve Studio Ayarlar'dan tek tık PATH eşitleme eklendi. Doğrulama: `uw_cli` 416/416 + `build_json` 8/8 + `save_break_sal_e04` 4/4 + `uw-studio` 82/82 yeşil; `uw.exe` ve `uw-studio.exe` release derlendi. Sıradaki: ana derleyici yol haritasına dönüş (S3/S4, E kalanları, D/F/G/H/I ve `CHECKUP` oyun kanıtları + Studio sahte "kaydedilmemiş değişiklik" bug'ı).

## 2026-12-15 · UW Studio 25-panel anti-slop revizyonu + gerçek map.txt arazi motoru (commit `876eddbe`)
Tüm 25 Studio paneli + `index.css`/`ui.tsx`/`TitleBar.tsx` tek seferde anti-slop düzenine geçirildi (33 dosya, -452 satır net); üst bar çift-tık tam ekran çakışması giderildi; Rust `map_terrain.rs` ile gerçek Warband `map.txt` (41.387 üçgen, hillshade+kıyı) harita katmanı eklendi. Doğrulama: `tsc --noEmit` temiz, Studio backend 81/81 yeşil, `uw-studio.exe` release derlendi. Açık kritik bug (sahip bildirimi): hiçbir değişiklik yokken her seferinde "kaydedilmemiş değişiklik var" uyarısı çıkıyor; Studio genel olarak hâlâ hatalı ve eksik — sonraki oturumda buradan devam edilecek (`docs/meclis/DEVIR.md`, `docs/CHECKUP.md`).

## 2026-12-14 · CodeRabbit 10-parça Studio taraması kapandı + yol haritası 2–5 tamamlandı (sahip emri: 23.50'ye kadar devam)\n10 parça bulguları tek tek doğrulanıp düzeltildi (components 7 minor … backend 13 major+4 minor; P9 doğrulanmamışlar kanıtla elendi/düzeltildi) — ayrıntı DEVIR CodeRabbit bloğunda. Sonra aynı hatta: Sahne/Prop paneli (kayıtlar + BRF mesh denetimi + .sco envanteri), Diyalog yazma tarafı (kritik bulgu: graf düğümleri durum; `talk_line_save` kaynak satırı yeniden-parse doğrulamasıyla yazıyor, 2 test), shape-B dürüst altkümesi (tespit + kapsam uyarısı + okunan kayıtlar, test pinli), Simülasyon paneli (proje indirilip `uw_sim` Vm'de koşuluyor; mesaj/global/adım sonucu, 2 test). Backend 79 yeşil; publish63 yayında (`52baf0ee`). Sıradaki: yeni koda CodeRabbit denetimi; sahip CHECKUP oyun kanıtları paralel.
## 2026-12-14 · claudevolution 3.0.7 + Harita ızgara/kapsam düzeltmesi (sahip ekran görüntüsü)\nSahip "1 parti + boş kanvas" gördü: panel yalnız projede tanımlı partileri çizer (merchant'ta yalnız Lonca Kervanı) — süs değil, taşı/kaydet testli. Kusurlar düzeltildi: ızgara adımı ölçeğe göre (~100px), workspace değişiminde yeniden sığdırma, "yalnız tanımlı partiler" bandı. Paket 3.0.7 senkron commit'i (10 yeni Türkçe beceri projede). Frontend build + exe yeşil.

## 2026-12-14 · Sahip düzeltme turu: konsol kalıcılığı + ray taşması + tablo tavanı\nKonsolun yarım ekranı: restore edilen düzende alt grup boyu 240px'e kısıtlı, kapalı konsol açılışta geri eklenmiyor, düzen her değişiklikte anında yazılıyor. ActivityBar ikonları kaydırılabilir orta bölüme taşındı (alt grup sabit). Harita/Tablo açlığı: kayıt tavanı tablo başına (alfabetik global tavan parties/troops'u aç bırakıyordu); Harita paneli artık yalnız parties istiyor. Backend 73 yeşil.\n## 2026-12-14 · Akademi paneli (hücum devam, dizinin son halkası)\n`academy` paneli: 8 derslik öğrenme yolu (gerçek UW parçalarıyla — talk/reply, menu, fn biçimleri repodan doğrulandı), her derste canlı aksiyon (kontrol/panel aç), localStorage ilerleme takibi. Frontend build yeşil.\n## 2026-12-14 · Paketleme Sihirbazı (hücum devam)\n`package_zip` backend komutu (zip crate; `<Klasör>/…` kökü, araç klasörleri atlanır, test pinli) + `package` paneli: module.ini/sürüm/çıktı denetim listesi, sürüm yazma (atomik), hedef seçmeli zip üretimi. Backend 73 yeşil.\n## 2026-12-14 · Watch paneli: otomatik kontrol/derleme döngüsü\n`watch_snapshot` komutu (durumsuz .uw anlık görüntü: yol+mtime+boyut, test pinli) + `watch` paneli: 2sn yoklama/diff, olay günlüğü (tıklanabilir dosyalar), 900ms debounce ile store üzerinden check (+ isteğe bağlı temizse build). Frontend build yeşil.\n## 2026-12-14 · Varlık Denetimi paneli (hücum devam)\n`audit` paneli: kayıtların mesh referansları workspace BRF'lerindeki mesh'lerle, çözülemeyen dokular BRF özetlerinden, ses örnekleri sounds.field_3'ten dosya adlarıyla karşılaştırılır; eksikler kullanan kayıtlarıyla listelenir (tık = dosyayı aç). Yeni backend yok; BRF özet cache'i panel ömrünce. Frontend build yeşil.\n## 2026-12-14 · Calradia Harita Editörü (hücum devam)\n`map` paneli: partiler `initial_coordinates`'ten kanvasa (pan/zoom/sürükle), sağ listede konumlar, Kaydet = `table_save_record_fields` ile tuple splice (yeni test pinli: party koordinat kaydı + geri okuma). Decompile klasöründe salt görüntüleme bandı. Yeni backend komutu yok. Frontend build yeşil.\n## 2026-12-14 · Hedef: Calradia Harita Editörü (sahip: devam et, arayüzü sonra kendisi yapacak)\nİnşaata kesintisiz devam kararı DEVIR'a işlendi. Sıra: Harita Editörü → Asset Denetimi → Watch+Oyna.\n## 2026-12-14 · Geri bildirim paketi 4: Flow yerleşim motoru + editör dili + Welcome hero\nFlow'a barycenter kenar-düzeltme taramaları (3 tur, başlık kartları sabit) + her iki graf panelinde onlyRenderVisibleElements; editörde yalnız .uw UW lehçesiyle (txt/md düz metin — "You" renklendirmesi kalktı); dockview mavi sekme/sash çizgileri yumuşatıldı; kenar çubuğu açıklığı kalıcı + kapanışta dock yeniden ölçümü; düzen açılışta da yazılıyor (beforeunload); Welcome'da daire mühür/filigran yerine zemine eriyen banner hero'su; Forge detayı tipli alan satırlarıyla (ham konum dökümü yedek).\n## 2026-12-14 · Geri bildirim paketi 3: Explorer + Oyna log dürüstlüğü\nExplorer: son açılanlar katlanabilir bölüm (çalışma alanı açıkken kapalı) + satır başına kaldır düğmesi; ağaç satırlarına girinti kılavuz çizgileri; kırpma notu sadeleşti. Oyna: bu oturumda başlatılmamış eski koşu günlüğü bantla işaretli; "son güncelleme" artık yoklama saati değil günlüğün son değişim anı.\n## 2026-12-14 · Geri bildirim paketi 2: decompile okuma + Welcome/Translate cilası\nTablo Editörü/Karakter artık decompile çıktısını (`rawops.json`+`records/*.uw`, örn. L&D `uw/` klasörü) salt-okur listeliyor (mode "decompile", kayıtlar kilitli; L&D ile koşan test pinli). Welcome: son projeler satır listesi + kaldır düğmesi (`forgetRecentFolder`), kartlara kenarlık, mühür/filigran küçültüldü. Translate: sürüklenebilir sütun ayırıcıları (localStorage hatırlı). Backend 70 yeşil.\n## 2026-12-14 · Sahip geri bildirimi düzeltme paketi 1 (ekran görüntüleri)\nKlasör açılınca Flow/Decompile otomatik açılması kalktı; eski oturum editör sekmeleri çalışma alanı dışındaysa budanıyor; kenar çubuğu animasyonlu kapanıyor. Referanslar ham satır aramasına geçti (`references_search`; `uw find` tırnaklı-metin sınırı kalktı, test pinli). Kapsam paneline canlı süre sayacı + localStorage önbelleği (ölçüm bu repoda ~117 sn). Diyalog Grafı erişilemez düğümleri ızgara blokta. Tablo/Karakter'e UW-projesi-değil bandı (`coreProject`). Backend 69 yeşil.\n## 2026-12-14 · Diyalog Grafı paneli (hücum, dizinin son halkası)\n`graph_flow_json` komutu (temp dosya üzerinden `uw graph --project --json`) + `dialog` paneli: BFS katmanlı @xyflow grafı, tür filtresi, erişilemez vurgusu, arama+odak, detay bölmesi (seçenekler + tıklanabilir hedefler). Salt görüntüleme; diyalog düğümü çekirdek `dialog` bildirimi varsa oluşur (panel bunu dürüstçe not eder). Merchant'ta canlı koşu: 558 düğüm/1418 kenar. Backend 68 + frontend build yeşil.\n## 2026-12-14 · Character Studio: BRF ayıklama + panel (hücum)\n`lib/brfThree.ts` (loadThree/decoders/buildMesh Model3D'den taşındı, panel buradan alıyor) + `components/BrfMeshScene` çoklu-mesh viewport + `character` paneli: asker listesi, istatistik çipleri, ekipman satırları, mesh→BRF arama (özet cache'li) + statik bindirme önizleme, yüz kodları salt-okur. Yeni backend komutu yok (Tablo backend'i + BRF komutları yeniden). Frontend build yeşil (character chunk 17,5 kB).\n## 2026-12-14 · Tablo Editörü alt-dilim C: panel (hücum)\n`panels/tables` + kayıt noktaları: tablo seçici, kayıt listesi, tipli alan editörleri (bits parçaları açılır), yazılan/kalıtım rozetleri, dirty guard (setDirtyPaths + onaylı exit guard; `dialogs.confirm` api.ts'e eklendi). Frontend build yeşil (tables chunk 15 kB); exe yeniden derleniyor.\n## 2026-12-14 · Tablo Editörü alt-dilim B: yazma komutu (hücum)\n`table_save_record_fields`: parser span'larıyla değer splice'ı (bütün alan / bits parçası / struct içi parça / yeni alan ekleme), aday yeniden parse + `patch_*` doğrulaması, atomik yazma; atlas yoksa/validation reddinde dosya dokunulmaz. 9 senaryolu test (6 yazma + redler) + tam backend 68 yeşil.\n## 2026-12-14 · Tablo Editörü alt-dilim A: tipli okuma backend'i (hücum)\nStudio backend'ine uw_core/uw_atlas/uw_decomp/uw_record_patch/uw_patch bağlandı; gömülü 27 şema + `table_project_records` komutu (decode: atlas basımı → yazılan alanları ikame → read_record_value; doğrulama patch_* üzerinden). Atlas yoksa degrade (yazılanlar + uyarı). Studio backend 67 yeşil (yeni 3 test; atlaslı decode yerel koşuda kanıtlı).\n## 2026-12-14 · Studio dilim 2: Referanslar paneli (hücum)\n`find_json` backend komutu (`uw find --json` yakalama) + `references` paneli: kelime/parça eşleşme, sonuç satırına tık = dosyayı satırda aç. Frontend build + Studio backend 64 yeşil; `uw find` örnek projede canlı koşuyla doğrulandı (hit + sıfır-sonuç çıkışı).\n## 2026-12-14 · Studio dilim 1: Kapsam paneli (hücum)\nYeni `coverage` paneli + `coverage_json` backend komutu (`uw coverage --json` yakalama; staging-atlas cwd yardımcısı `atlas_words_json` ile paylaşılıyor). Bölüm çubukları, altın hücreler, aranabilir boş-hücre listesi. Kayıt noktaları: store union + CENTER_PREFERENCE, App lazy map, ActivityBar/TitleBar/CommandPalette. Frontend build + Studio backend 64 yeşil; tam kapıyla commit.\n## 2026-12-14 · Hücum başladı: Studio programları modüler sırayla (sahip emri)\nKontrollü/modüler inşaat başladı: panel başına klasör, tek kayıt noktası, ince backend sarmalayıcı. Sıra: Kapsam → Referanslar → Tablo Editörü (amiral) → Character Studio → Diyalog Grafı. Paralel ajanlar yalnız okuma envanterinde; yazma tek elde (çakışma/çorba yok). Başlangıç `b0b46b64`.\n## 2026-12-14 · Karar: her şey UW Studio tek tezgâhı altında (sahip, gece)
İş bölümü (ince iş Claude+Antigravity, hacimli inşaat bu hat) + Studio-platform vizyonu + tasarım güvenliği kuralı KARARNAMELER'e ve DEVIR üst özetine kalıcı yazıldı. Compact sonrası hücum emri bekleniyor; inşaata başlanmadı.
## 2026-12-14 · Viewer: çağrı-biçimli getter'lar noktayla okunuyor
Konu-kimliği argümanı obje olan getter'lar (`sk.level(t)`) namespace çağrısı yerine noktayla yazılıyor — namespace biçimi inmiyordu. Pinli H1 testi + tam kapıyla.
## 2026-12-14 · Atlas: export variables.txt okunuyor (+50 global)
`atlas_dump` artık process_scripts'in tamamladığı export listesini okuyor; betiklerin atadığı 50 global (captain vb.) derleyiciye tanınıyor. Staging atlas + altın fikstürü aynı cerrahi farkla yenilendi, tazelik testi yeşil.
## 2026-12-14 · Dil: typesiz yerelde benzersiz-özellik kind çıkarımı
`player_agent.equip_item(0)` / `killer_agent_no.group` artık iniyor (tek konulu kuyruk kind'ı verir); belirsiz kuyruk reddedilir, tipli yerel ezilmez. Verify blok hatalarının baskın kökü buydu — bloklar artık ilk hatayı aşıp sonrakine takılıyor (sayı aynen 13/115). Tam kapı 2307 yeşil.
## 2026-12-14 · `uw view --verify` raporu: işlem başına ilk örnek + blokta ilk fark
Küresel ilk-10 örneği yerine işlem başına ilk neden ve blok ilk-farkı basılıyor; tanı: typesiz yerel obje kullanımları (`faction_no.banner` vb.) blok derleme hatalarının baskın kökü — kind çıkarımı ayrı tasarım işi olarak DEVIR'da kayıtlı.
## 2026-12-14 · Viewer: slot get'leri register hedefe de okunuyor
`reg0/s5/global.g_x = x.<slot>` F4 yazımıyla; düz-Int hedef kit kaynağındaki s register'ı. Ölçü +73 satır (51,4% aynen). Tam kapı 2305 yeşil.
## 2026-12-14 · Viewer: `call_script` global/metin argümanları da okunuyor
F5 arg yazımı Viewer::arg ile hizalandı: Native global `global.<ad>`, metin F8 kaçışıyla; register argümanı bilinçli ham. Ölçü %50,5→%51,4 (+765 satır). Tam kapı 2305 yeşil.
## 2026-12-14 · Viewer: register kodları `regN` olarak çözülüyor
Atlas'taki `72057594037927936+N` operandları artık `regN` okunuyor (yer yazılabilir, karşılaştırma okunaklı); `require` renderı register operandında hâlâ ham kalıyor. Ölçü %48,3→%50,5 (+1798 satır); L&D'de magic sayı 715 dosyadan 0'a indi. Tam kapı 2303 yeşil.
## 2026-12-14 · Başlık yeniden ölçüldü: %45,5 → %45,8 (çekirdek %67,9)
§5 yordamıyla (§6 günlüğü): ham kutu/betik aynen, kapsama %78,1 aynen. Hareket kanıt derinleşmesinden — F .15→.18 (viewer blok sadakati: attempt/require/slot/let-form/K1/text-store pinli geri-derlemeler; tam yazılan blok 46→63), B .83→.835 (slot aileleri iki yönde), B0 .71→.715 (sim 327). Aralık %40,8–%51,0.
## 2026-12-14 · Viewer: text-store satırları dest yazmıyor
`str_store_*` artık `text.store_troop_name(troop.player)` yazıyor (dest kayıt değeri kanalı, dilde yazılmaz); eski `…(5, …)` biçimi inmiyordu. Pinli test + aynı store'a iniş doğrulandı.
## 2026-12-14 · Viewer K1: `*_fixed_point` milli parametreler binde yazılıyor
Kit-kelimesi/koşul/getter renderında ve pozisyon bileşen setter'ında tam-sayı artık binde (`a.animation_progress = 1.5`, `p.x = 1.5`) ve aynı motor değerine geri iniyor (pinli test; `scene.day_time` ham kalıyor). F4 ifade biçimi ölçeği ayrı açık not olarak duruyor.
## 2026-12-14 · Viewer: atama satırları dürüst + `store_script_param` çağrı biçimi
Yerel hedefli bildirici atamalar (assign/store_*/getter) tek başına `let` taşıyor; sayısal parametre artık noktalı yol olmuyor (`let l0 = game.script_param(1)`, `1.script_param` inmiyordu). Verify: birebir aynı 2394→2661, assign uyumsuzluğu 840→573. Tam kapı 2300 yeşil.
## 2026-12-14 · Viewer: gövde-içi koşullar `require` olarak okunuyor
Kol başını geçmiş koşul satırları (Native betiklerinin döngü-içi bekçileri) `require <koşul>` yazılıyor ve aynı yere aynı koşulla geri iniyor; `this_or_next` çiftleri ve magic reg0'lı koşullar ham kalıyor. L&D örnekleri (assign_troop_love_interests) artık okunaklı.
## 2026-12-14 · Viewer: slot_eq/ge koşulları slot karşılaştırması olarak okunuyor
`party_slot_eq` → `party.town_6.lord == 5` (neg ge → `<`), geri-derleme get+compare ile aynı hücreyi sınıyor; sayı motor biriminde, ölçek probu yeşil (`eq` + 5). Satır ölçüsü koşulları saymadığı için %48,3 aynen; kazanç blok okunabilirliğinde.
## 2026-12-14 · Slot aileleri: `party.town_6.lord` artık okunup yazılıyor
Paylaşımlı slot uzaylarının aileleri (party'de town/center…, troop'ta lady/lord) çıplak adla yazılabiliyor; viewer da öyle yazıyor, geri-derleme aynı işlemi veriyor. Belirsiz sayılı slot (7) ham kalıyor. Ölçü %48,1→%48,3 (+199 satır). Tam kapı 2297 yeşil.
## 2026-12-14 · Viewer: koşulsuz try zincirleri `attempt` olarak okunuyor
Koşulsuz ilk kollu `try_begin…else_try…try_end`, çekirdek `attempt { } else attempt { require … } else { }` biçiminde yazılıyor (ilk kol `let`'leri attempt üstüne kaldırıldı); okuma aynı zincire geri iniyor (pinli test). L&D çekirdek dosyalarında 350 dosyada `attempt {` var. Per-op `uw view` ölçümü %48,1 aynen (ölçüm satır bazlı, örnekte koşulsuz try yok) — kazanç okunabilirlik/geri-derleme, ölçü değil.
## 2026-12-14 · Decompile okunabilirliği: giriş başına dosyalar + ham-dialekt renklendirmesi
`uw decompile` artık `uw/<tablo>/<giriş>.uw` dosyaları da yazıyor (L&D: 4.116 dosya, eski dosyalar .bak'landı); Studio Monarch'ı ham dialekti de boyuyor (`:yerel`, `$global`, yazmaçlar, `neg|`, sabitler). L&D dökümü yenilendi, exe yeniden derlendi.
## 2026-12-14 · Sim: parti-AI current çifti kayıtlı dispatch'ten okunuyor
`get_party_ai_current_behavior/object` artık destekli (327/326); sapma kuralı kanıtsız olduğu için entegre hareket yok — hız/yol motorun, atlas'ta pass_time/hız işlemi de yok. CHECKUP tekrarları için yeni ekran görüntüsü bulunamadı (sahip bekliyor).
## 2026-12-14 · Başlık yeniden ölçüldü: %45,1 → %45,5 (çekirdek %67,8)
Kutu 43x→45x (L1+L2), hareket H .42→.45 (`ms{}` tamamlandı) + L .29→.33 (LSP üçlüsü). Aralık %40,7–%50,3; kapsama %78,1 aynen. Günlük §6'da.
## 2026-12-14 · Decompile tek standart + Studio cursor düzeltmesi
Ham giriş dosyaları geri alındı (4.000 dosya kötüydü); standart: kökte tablo dökümleri + `main.uw`, `core/` okunabilir girişler. Editor cursor'ı 2–3 karakter sol kayıyordu (body letter-spacing Monaco ölçümünde yok) — yüzeyde sıfırlandı, exe yeniden derlendi. L&D yeni düzenle yenilendi.
## 2026-12-14 · Decompile `--core`: okunabilir çekirdek görünümü dosyaları
Her girişin `uw view` renderı `uw/core/<tablo>/<giriş>.uw` altına yazılıyor (L&D: 4.116 dosya; ham döküm aynen durur, başlıkta "geri-derleme garantisi yok" yazar). Örnek: `party.main_party.remove_members(troop.kidnapped_girl, 1)`.
## 2026-12-14 · `ms{}` register sayımı: ham register artık çakışmada uyarıyor
Pencere/kanal/havuz/yasaklı register'a yazan ham satır isimle uyarı alıyor, satır aynen iniyor. İki yeni test + altın yeşil + deneme modunda check çıktısında görüldü.
## 2026-12-14 · LSP tamamlama (L2 kapandı, ROADMAP 45x)
İmleç parçası filtreliyor; proje kelimeleri + çekirdek sözlük tekilleştirilip geliyor. Oyun adları çıplak/`kind.ad`/yazılı kit biçimiyle (`party.town_6` → "Praven" detayı dumanda doğrulandı). Tam kapı yeşil, detay DEVIR'da.
## 2026-12-14 · LSP hover: kelimenin altında `uw explain` metni
`textDocument/hover` noktalı kelimeler dahil bütün kelimeyi aralığıyla döndürür; metin explain yolundan (kayıt/işlem/çekirdek kelime/tuzak notu), model klasör başına cache. Duman: `assign` ve `display.message` birebir. Kalan: tamamlama.
## 2026-12-14 · LSP diagnostik sunucusu (`uw lsp`, L1)
Stdio JSON-RPC: didOpen/didSave tam `uw check --json`, didChange arabellek parse'ı. 7 çerçeveli test + gerçek binary dumanı; yanlış proje kökü tuzağı (features/) dumanında yakalandı, `main.uw` kuralıyla düzeltildi. ROADMAP L1 kapandı.
## 2026-12-14 · `ms{}` hesaplanan argümanlar: index/aritmetik/çağrı/metin deliği
Ham satır artık hesaplanmış değeri alabiliyor: ifade önce UW olarak hesaplanıp bütün birimlere çevriliyor, literal'lar aynen kalıyor. Eski ret altın kasası bilinçli bless'lendi; deneme modunda kit derlemesiyle doğrulandı. Kalan `ms{}` sınırı: register sayımı.
## 2026-12-14 · Başlık yeniden ölçüldü: %44,5 → %45,1 (çekirdek %67,8)
§5 yordamıyla: ham kutular ve betik aynen, kapsama %78,1 aynen. Hareket kanıt derinleşmesinden — fn oyunda PASS (B .83), alex C-ui PASS (C .66), sim 325 + `--list` (B0 .71, H .42), L&D geri-derleme kanıtı (G .52). Aralık %40,5–%49,6. Günlük §6'da.
## 2026-12-13 · Anonim fn (K-D3): `fn(…) { … }` artık değer
Parser, anonim fn'i `__anon<N>` adlı sentez fn'e çeviriyor; let/argüman/hemen çağrı yolları + yakalama reddi + golden ve kit derleme kanıtı tamam. Gövde params + globals görür, çevre yerelleri yok. Detay DEVIR + tasarım belgesi §9.
## 2026-12-13 · L&D kayıtları da birebir: 16.030/16.030 exact
`uw roundtrip --txt` artık kayıtları da ölçüyor: L&D'nin 27 tablodaki 16.030 kaydı UW metninden basılıp geri okunduğunda birebir aynı, 0 hata. Kod bloklarıyla birlikte L&D'nin bütün metin verisi UW'den geri üretilebiliyor. Tam kapı 2276 yeşil.
## 2026-12-13 · L&D kanıtı: 11.306 blok UW'den birebir geri derlendi + `uw roundtrip --txt`
Yeni `--txt` seçeneğiyle L&D'nin bütün işlem blokları UW metninden geri derlenip karşılaştırıldı: structured %100, failed 0. Sıfırdan `uw create` probu da kitten tam derlendi (yeni kayıtlar çıktılarda doğrulandı). Tam kapı 2275 yeşil. Detay DEVIR'da.
## 2026-12-13 · Sim: sahne-prop örnekleri (42 işlem, 16. sınıf)
Kapı/soğan kapısı yaşam döngüsü sim'de kayıtlı durumda çalışıyor: handle basma/dönme, can-hasarı-doldurma, animasyon hedefi ve replace. Fizik entegrasyonu bilerek yok (motorun işi). `--list` 325/324; tam kapı 2273 yeşil. Öncelik düzeltmesi: sim geriye, asıl iş Native üstünde mod yazabilmek.
## 2026-12-13 · Açılış denetimi: skills 42 + kervan diyalog slotları/faction
Yama-deneme yerine sistematik denetim (sahip önerisi): boş taban çıktısı Native ile dosya dosya karşılaştırıldı, tek gerçek eksik skills 37/42 bulundu ve tamamlandı. Kervan diyaloğundaki "Aren toprakları" slot eksikliğindenmiş (kit spawn satırları); soygun seçenekleri Native koşuluyla kapatıldı (kervan oyuncu faction'ıyla gidiyor). İki mod da yeniden kuruldu.

## 2026-12-13 · Sim: name-store'lar + position transform'ları (12 işlem)
Item/quest/info-page/class adları (tekil/çoğul/by_count) seed haritalarından okunuyor; position transform'ları ve floating Z dönüşü katı dönüşüm matematiğiyle çalışıyor. Kanıtsız adaylar (link biçimi, behind konvansiyonu, terrain) bilinçli dışarıda. `--list` 283/282; tam kapı 2270 yeşil.

## 2026-12-13 · Sim: tableau cursor sınıfı (26 işlem)
Tableau init çağrıları sim'de kayıtlı dispatch olarak çalışıyor: mesh/troop/horse/light eklemeleri, kamera/ışık/background ayarları, override listesi ve note malzemesi ekleri çağrı sırasıyla state'te. `--list` artık 271/270 basıyor.

## 2026-12-13 · Sim: overlay sınıfı (45 işlem)
Sunum overlay'leri sim'de kayıtlı durum olarak çalışıyor: create'ler sıralı id basıyor, setterlar metin/konum snapshot'larını tutuyor, animate çağrıları hedefiyle kaydediliyor. `--list` artık 245/244 basıyor; tam kapı 2266 yeşil. Tableau cursor ailesi sıradaki sim dilimi.

## 2026-12-13 · Sim: karakter sınıfı (seviye + altın + gün)
Sim'e 13. sınıf geldi: 7 işlem (store_current_day, seviye, altın okuma/yazma). Seviye/altın senaryo seed'inden geliyor, tohumsuz 0 okuyor; altın yazımları 0'a ve player_set_gold tavanına kısılıyor. `--list` artık 200/199 basıyor; tam kapı 2264 yeşil.

## 2026-12-13 · I5 ikinci tur: spawn_records + raw envanter testi
`spawn_records` sabit şekilli olduğu için tiplendi (raw 41→40); kalan raw'ların tamamı yeni `records_raw_count` testiyle pinli ve gerekçeli (id alanları + işlem blokları + değişken tuple'lar). Roundtrip yine 12815/12815 exact, tam kapı 2261 yeşil.

## 2026-12-13 · I5: 19 raw alan tiplendi (60→41)
Şema alanları artık kitteki gerçek tipinde: ad/dosya taşıyanlar `text`, listeler `list:` (sounds dosyaları, skins mesh/doku listeleri, items mesh çiftleri). Atlas tarafında hepsi dizgi/liste doğrulandı; roundtrip yine 12815/12815 exact, tam kapı 2260 yeşil. Kalan raw: kimlik alanları + işlem blokları (UW literal tipi yok).

## 2026-12-13 · BRF: rfver'sız mod dosyaları artık açılıyor + panel otomatik listeliyor
Hata kökü bulundu: rfver'siz ama Warband bayraklı mod BRF'leri 1.011 düzeninde kayıt tutuyor; ayrıştırıcı düzeni artık önce rfver'a göre seçiyor (tam + hızlı geçiş). Light & Darkness taraması: 2 hatalı dosya → 0. Studio BRF paneli mod klasörünü açılınca .brf'leri kendiliğinden listeliyor. Görsel onay sahibinde (CHECKUP 6 tekrarı). GitHub publish9 ile yayında (uzak `main` = `59e3f3b7`, 1993 dosya).

## 2026-12-13 · CHECKUP sonuçları: fn-değeri ve alex C-ui oyunda kanıtlandı
Sahip 6 maddeyi oynadı (ekran görüntüleriyle): fn_value üç rotada da çalışıyor (21→42 ×3, B-fnv kapandı); alex'te Stamina + Friends/Foes titremeden birlikte duruyor (C6.1 olumlu); merchant hızlı tur geçti. Kervan yürüyor ama kadrosunda oyuncu adı + saldırılabilme hatası vardı; boş taban ana menüde mesh hatasında takıldı. İkisi de düzeltildi (sıradaki kayıt). BRF ayrıştırma hatası + otomatik listeleme isteği sıradaki iş.

## 2026-12-13 · Boş taban tohumları + kervan kadrosu düzeltildi
Tohum kayıtları artık kitin gerçek referans alanını taşıyor (mesh kaynak adı, simge mesh'i, ses dosyaları, mission tipi): `main_menu_background` hatası giderildi, kurulu boş taban modunda meshes/map_icons/sounds çıktıları doğrulandı. Kervan muster'ında oyuncu kadrosu düşürülüyor + kervan tipi/home_center işleniyor; merchant yeniden kuruldu. Oyun tekrarları sahibinde (CHECKUP yenilenecek).

## 2026-12-13 · Altın fikstürü (atlas_kit.json) tazelendi ve pinlendi
Fikstürün staging atlasından farkı denetlendi: soyma kurallarıyla (line yok, imza boş, value null, skins adları value[0]'dan) birebir aynı — yeni `py/refresh_atlas_fixture.py` bayt-birebir üretti (dialog id'leri dahil, fark 0). Kurallar artık testle pinli (`kit_fixture_matches_staging_atlas_modulo_documented_stripping`); `uw_core` 874 yeşil. Sıradaki oyunsuz dilim: kayıt şemalarında `raw` alan tiplenmesi (I5) ya da sim sıradaki sınıfı; oyun kanıtları CHECKUP'ta sahibinde.

## 2026-12-13 · `uw sim --list` (H5): sim'in sınırı artık basılıyor
Sim'in çalıştırdığı 193 ad sınıflı listelendi: `uw_sim::op_classes()` (12 sınıf/192 ad) + `sim_only_ops()` (`str_store_result_string`); `uw sim --list` tek JSON satırı basar, kalan 871 kit işlemi bilerek `UnsupportedOp`. Sınıflar tek kaynakta; envanter testi kütüphaneyi senaryo beklentilerine çapraz pinliyor. Tam kapı yeşil: 2257 passed / 0 failed. GitHub publish8 ile yayında (uzak `main` = `0ce07d14`). Sıradaki: CHECKUP oyun kanıtları (sahip) + sıradaki başlık adımına göre seçim.

## 2026-12-13 · Başlık yeniden ölçüldü: %37,5 → %44,5 (çekirdek %64,8 → %67,1)
Standart §5 yordamıyla yeniden ölçüm (taban `6ae5cc54`): ham kutu (43/119) ve betik yüzdeleri (%24,5 test) değişmedi; +7,0 puan kanıt derinleşmesinden — H .14→.40 (işlem kuyruğu + ti 45/45), I .20→.45 (boş taban kit-kanıtlı), G .33→.50 (roundtrip %100 ölçümü), F .10→.15 (view %48,1), E .652→.720, B .79→.81. Aralık %40,2–%48,6; ayrıntı `docs/bilgi/ilerleme-yuzdesi.md` §6'da, README badging + kapsam paragrafları tazelendi. Kapsama ekseni aynen %78,1 (başlığa toplanmaz). Sıradaki: sahibin CHECKUP 6 maddesi (oyun kanıtı; I ve B-fnv tavanlarını ancak o kaldırır). GitHub'a publish7 ile gitti (uzak `main` = `1e5ee973`, 1991 dosya, iç belge 0 doğrulandı).

## 2026-12-13 · Staging atlas yenilendi (dialog id'leri) + corpus/roundtrip ölçümü
Atlas drift'i kapandı: kitrun (29 adım, 0 hata) + atlas_dump ile dialogs 2773/2773 id'li atlas üretildi (önceki 6 Aralık dump'ı hepsi null idi); koşullu testler artık gerçek dalda yeşil (uw_atlas, explain 17, kit_identity 5 proje). Corpus (17 mod): 937/1060 işlem kullanılıyor, 123 hiç kullanılmıyor, 45 ti_* kind — kayıtlı istatistikle bayt-aynı. Roundtrip %100: 9113/9113 op bloğu geri dönüşte birebir, 12815/12815 kayıt exact, 0 failed. Sıradaki: sahibin CHECKUP 6 maddesi (oyun kanıtı) + tam kapı her değişiklikte.

## 2026-12-13 · CodeRabbit turu: fn-değeri sertleştirme + metin bölme düzeltmesi (gece kapanışı)
CodeRabbit 3 major + 2 minor buldu; hepsi ve doğrulanmış unverified'lar düzeltildi (commit `224cb9d7`, DEVIR'de madde madde): patchload tetik başlıkları, dolaylı-çağrı operand snapshot'ı, fn parametre gölgelemesi, scene-prop wait çözücüsü, noktalı menü kaydı. Fn-değeri artık imza denetiminden geçiyor (yanlış şekil reddedilir), pos/tuple dönüşlü dolaylı çağrı sessiz yanlış kanal yerine açık reddediliyor; sim dolaylı çağrıyı gerçekten çalıştırıyor. En önemlisi: metin operandları (shader adı gibi) 1000'e bölünüyordu — bozuktu, düzeltildi; 4 altın dosya farkları okunarak bless'lendi. Boş-taban seed ofseti ve map_icon tetik alanı şekil-duyarlı oldu. Hedefli takımlar yeşil (fn 6, sim 49, patchload 22, golden 301); tam kapı + GitHub yayını yarın ilk iş (DEVIR).

## 2026-12-13 · Kapsam kapanışı + fn-değeri dilim 1 (büyük tur)
Kapsam ekseni %71,5→%78,1: işlemler 1055/1060, ti_* 45/45, tablolar 76/135 (ölçü: uw coverage --json). Ref_tag'siz 6 tabloda sıfırdan new + like/override kapıları açıldı (prob kit'ten tam derleniyor); item/map_icon/basit-tetik olay yazımları ve son işlemler (ban_player, store_troop_kind_count, set_shader_param_float4x4) altınlandı. Fn-değeri dilim 1: dolaylı çağrı iki rotada da iner, köprü script indeksini çözer; oyun kanıtı CHECKUP'ta (fn_value tur 2, prob güncel+kurulu). CHECKUP sade yarın-listesine çevrildi (6 madde); alex yeniden derlenip kuruldu; BRF arka ucu gerçek Native dosyalarıyla doğrulandı. Tam kapı: 2247 passed / 0 failed / 21 ignored.

## 2026-12-12 · Beş-ajan denetimi düzeltmeleri tamam (uygulama turu)
Beş denetim raporundaki bütün kritikler ve orta bulguların çoğu kapatıldı (risk sırasıyla commit'li; özet DEVIR'de): SAL-E04 restore-on-refusal, atomik lock/install takasları, decompile iki-faz + hash'li manifest, `007` panic düzeltmesi, 64 MiB stack'li derleme girişleri, lock tavanları, Studio atomik save/dürüst check/CSP, sim position/trig düzeltmeleri, üreteç+runtime CI kapıları. 86 `allow(dead_code)` temizlendi; checker/lowering fuzz hedefi eklendi. Tam workspace kapısı koşuldu (kalan tek kırmızı: 6 Aralık staging atlas drift'i — dialog idsiz dump, testler koşullu uyarlandı). Bilinçli kalanlar DEVIR'de listeli; CHECKUP hâlâ sahip işi.

## 2026-12-12 · Tur26 kapanış (dalga 1-41 + merchant hikâye katmanı + fn dilim 0)
Kapsam kampanyası dalga 1-41: genel %14,8→%69,6 (`uw coverage --json`, 2026-12-12: işlemler 949/1060, tablolar 68/135, `ti_*` 34/45, `game_*` 49/49 tamam; altın hücre 3 aynen, kanıtsız etiket 0). Merchant: `caravan.uw` import düzeltmesi + iki kayıt-okuyucu düzeltmesi (`encode_ref` kind.name/yalın ad, `encode_flags` noktalı sabit yolu) ve story katmanı H1-H8 TAMAMI kit derlemesinden yeşil (oyun kanıtı CHECKUP'ta sahibi işi). Fn dilim 0: `Ty::Fn` şekli + fn-türü parametre + const takma-adı çağrıları iner, çalışma-zamanı değer çağrısı reddedilir (B-fnv bekler). Dalga 41: kayıt-disable reddi pinlendi, `ti_*` item-olay taslağı yazıldı (kod yok). HEAD `e089152`; GitHub mezar taşı aynen, push yok.

## 2026-12-12 · Tur 23 tamam (ajan dilimleri AC2–AC4; AC1 sahibi bekler)
Sahip yön değişikliği: hedef gerçek VSCode — AB1'in Apple/web hap yönü geri alındı. AC2: tokenlar VS Code düzenine döndü; tüm paneller ekran görüntüsüyle denetlendi ve düzeltildi (editör düğme kümesi kalktı, Gezgin/Konsol simge eylemler, Çeviri eğitim bandı+rozetler kalktı, Flow/3B boş kartları kalktı, Atlas/Play/Forge/Team başlıkları simgeye indi, Varlıklar gereksiz Aç kalktı). AC3: kirli kapatma canlı doğrulandı (Hayır bırakır, Evet kapatır). AC4: roundtrip_measure spot yeşil (16 sn). Tur 24 DEVIR'de (sahip denemesi AD1, düzeltmeler AD2, ilk izlenim AD3, spot AD4). GitHub mezar taşı aynen; push yok.

## 2026-12-11 · Tur 22 tamam (ajan dilimleri AB1–AB5) + kapatma düzeltmesi
AB1: Apple-grade koyu/açık tokenlar + paylaşılan kart/düğme sınıfları; editör araç çubuğu, Gezgin ve Photocraft düzeni aynı dile çekildi. AB2: photo editörü tek bayrakla gizlendi. AB3: sunucusuz tek exe (`tauri build --no-bundle`, ekran görüntüsüyle kanıtlı; düz cargo tuzağı KNOWLEDGE'da). AB4: Welcome filigranı/kartları, hap etkinlik rayı, Konsol/Sorunlar düğmeleri. AB5: values_kit spot koşu yeşil (70 sn). Sahip bulgusu: kapatma düğmesi çalışmıyordu — onay dialog eklentisine taşındı, destroy ACL izni eklendi, canlı testle kapanıyor. Tur 23 DEVIR'de (sahip denemesi AC1, derin paneller AC2, kirli-kapatma canlı testi AC3, spot koşu AC4). GitHub mezar taşı aynen; push yok.

## 2026-12-11 · Tur 21 tamam (AA1–AA4) + Tur 22 başladı
AA1: flagship'te 22 kritik mesaj akıp giden günlük satırından kalıcı kanala taşındı (kayıtlı durum + defter satırı + HUD yazısı), tam kit derlemesi yeşil. AA2: Studio panel düzeni oturumlar arası korunuyor. AA3: game ekseni 2/49, genel kapsam %14,8. AA4: determinism spot koşu yeşil (61 sn). CodeRabbit 2 minor buldu, ikisi de düzeltildi. Tur 22 (sahip hükmü): sunucusuz tek exe + Apple-grade arayüz; AB1 tasarım dili ve AB2 photo gizleme tamam, AB3 bağımsız exe doğrulaması sürüyor. GitHub mezar taşı aynen; push yok.

## 2026-12-11 · Tur 20 tamam (Z1–Z4)
Z1: kapsam ekseni tazelendi — tablolar %7,4, kancalar %71,1, işlemler %1,3, genel %14,5 (altın hücre 3 aynen). Z2: kervan ücreti/ödemesi gün dalgalanmasına bağlandı (ödeme sefer anında deftere yazılır), tam derleme yeşil. Z3: Welcome'a son projeler listesi eklendi (store MRU zaten vardı, ilk ekrana taşındı), frontend build yeşil. Z4: coverage spot koşu yeşil (450 sn). Sahibi notu: `display_message` akıp giden günlük satırıdır, önemli bilgi için kalıcı kanal gerekir — Tur 21 AA1'e işlendi. Tur 21 DEVIR'de (AA1 flagship geri bildirim kanalları, AA2 Studio oturum odağı, AA3 bir altın hücre daha, AA4 spot koşu). GitHub mezar taşı aynen; push yok.

## 2026-12-11 · Tur 19 tamam (Y1–Y4)
Y1: 27 tablonun tamamının boş taban durumu tek tabloda (24 kayıt tablosu tohumlu 8.670 konum + scripts hook seed'leri; Native'de kalan yalnız simple_triggers+triggers, gerekçeyle). Y2: flagship etiketleri denetlendi — çıplak route_cost/pay yalnızca tanımlarda ve _at sarmalayıcılarında, üç etiket de hizalı. Y3: Studio problems↔editor akışı iki yönde de tam (rozetler dahil) — denetimle kapandı, sahte değişiklik yapılmadı. Y4: real_brf_fast spot koşu yeşil (6 sn). Tur 20 DEVIR'de (Z1 kapsam tazeleme, Z2 flagship v4 kervan fiyatı, Z3 Studio MRU, Z4 coverage spot). GitHub mezar taşı aynen; push yok.

## 2026-12-11 · Tur 18 tamam (X1–X4)
X1: boş tabanda kullanıcı diyalog satırlarının pilotların önüne eklendiği ölçüldü (üretilen modül Python 2.7 ile çalıştırıldı; kullanıcı satırı liste başında). X2: flagship v3 — defter özeti kervan seferi sayısını da gösteriyor, tam derleme yeşil (kayıp-yük yenileme kervan partisi iç yüke uygulanamaz, sınır belgeli). X3: Studio editör UX denetimi — akışlar olgun (marker'lar, klavye erişimi, kayıt geri bildirimi), sahte iyileştirme yapılmadı. X4: view_corpus spot koşu yeşil (575 sn). Kapılar: bin 388/388, gerçek kit_identity 5/5. Tur 19 DEVIR'de (Y1 kalan tablo envanteri, Y2 flagship etiket hizası, Y3 Studio problems→editor, Y4 spot koşu). GitHub mezar taşı aynen; push yok.

## 2026-12-11 · Tur 17 tamam (W1–W4)
W1: I1 oyun deneyi paketi CHECKUP'a yazıldı (6 tek-adımlık madde, sahibi bekliyor). W2: kervan↔defter entegrasyonu (ücret masrafa, kazanç gelire, çapraz-feature çağrıyla), tam derleme yeşil. W3: ölü Photocraft gömme komutları tüm yüzeylerden kaldırıldı (frontend + backend yeşil; komut sayısı 32→29). W4: roundtrip-isimli spot koşu yeşil (653 sn). Kapılar: bin 388/388, gerçek kit_identity 5/5, Studio frontend+backend yeşil. Tur 18 DEVIR'de (X1 boş tabanda kullanıcı diyalogları, X2 flagship v3, X3 Studio editör UX, X4 view_corpus spot). GitHub mezar taşı aynen; push yok.

## 2026-12-11 · Tur 16 tamam (V1–V4)
V1: animations istisnası emekli — 670 konum pilotla tohumlandı (kit'in 5-alanlı sekans beklentisi ölçülüp pilot düzeltildi). V2: flagship fiyat dalgalanması (gün sayacından deterministik −%10…+%10, kayıt-güvenli), tam derleme yeşil. V3: Studio panelleri tembel yüklemeye çevrildi, ana paket 1.377→572 KB, frontend build yeşil. V4: naming spot koşu yeşil (686 sn). Kapılar: bin 388/388, gerçek kit_identity 5/5, sıfır uyarı (--all-targets). Tur 17 DEVIR'de (W1 I1 deney paketi, W2 flagship entegrasyon, W3 Studio ölü komut temizliği, W4 roundtrip-isimli spot). GitHub mezar taşı aynen; push yok.

## 2026-12-11 · Tur 15 tamam (U1–U4)
U1: dialogs satır dolgusu uygulandı — runtime'a isimsiz-giriş dalı eklendi, 2.773 satır üçlü-pilotla tohumlandı; kit process_dialogs kabul etti, runtime özeti bless'lendi. Tohumlanan tablo sayısı 23. U2: flagship genişletme — şehir fiyat farkı (Suno %120/Tihr %90) + defter özeti seçeneği, tam kit derlemesi yeşil. U3: tetik tabloları fizibilitesi — teknik olarak doldurulabilir ama Native tikleri kampanya kalbi; şimdilik Native'de kal kararı. U4: roundtrip spot koşu yeşil (655 sn). Kapılar: bin 386/386, gerçek kit_identity 5/5. Tur 16 DEVIR'de (V1 animations kararı, V2 flagship fiyat dalgalanması, V3 Studio editor UX, V4 naming spot). GitHub mezar taşı aynen; push yok.

## 2026-12-11 · Tur 14 tamam (S1–S4)
S1: kalan 11 basit tablo tek dilimde tohumlandı (2.287 konum; duman postfx/particle/skins pilot biçimlerini kit katılığıyla düzeltti) — tohumlanan tablo sayısı **22** (5.227 konum). S2: flagship dikey dilim v1 — merchant'a lonca kervanı (tanımlı parti + enable/relocate/AI seyahati + saatlik varış kontrolü), tam kit derlemesi yeşil; sınırı README'de dürüstçe yazılı (yürüme oyunda denenmedi). S3: dialogs satır-yolu prototipi ölçüldü — kırılma `uw_runtime.add_entry`'de (ilk alan metin sanılıyor), Tur 15 kararı tasarıma yazıldı. S4: build_json spot koşu yeşil (35 sn). Kapılar: bin 386/386, gerçek kit_identity 5/5, sıfır uyarı (--all-targets). Tur 15 DEVIR'de (U1 dialogs satır yolu, U2 flagship genişletme, U3 tetik tabloları fizibilitesi, U4 roundtrip spot). GitHub mezar taşı aynen; push yok.

## 2026-12-11 · Tur 13 tamam (R1–R4)
R1/R3: scenes (554) ve presentations (49) dolguları bağlandı — tohumlanan tablo sayısı 11, toplam 2.940 konum. R2: dialogs fizibilitesi ölçüldü/tasarlandı — kayıt değil durum-makinesi satırları (2.773 satır, 1.346 durum), tohum yolu birebir uygulanamaz; şimdilik Native dialogs, satır-yolu Tur 14+ dilimi. R4: override_tables spot koşu yeşil (33 sn). Kapılar: bin 384/384, gerçek kit_identity 5/5, docs_map yeşil. Tur 14 DEVIR'de (S1 kalan tablolar toplu, S2 flagship dikey dilim v1, S3 dialogs satır-yolu prototipi, S4 build_json spot). GitHub mezar taşı aynen; push yok.

## 2026-12-11 · Tur 12 tamam (Q1–Q4)
Q1: Studio dürüstlük + paket cilası — model3d uyarı metni düzeltildi (panel salt görüntüler), vite vendor chunk bölme (ana paket 3.702→1.377 KB), frontend build yeşil. Q2: menus dolgusu (217 konum; var adı hatası yakalanıp düzeltildi). Q3: mission_templates dolgusu (50 konum) — tohumlanan tablo sayısı 9'a çıktı (2.337 konum). Q4: native_lock_build spot koşu yeşil (240 sn). Kapılar: bin 383/383, gerçek kit_identity 5/5 (atlas kopyasıyla), studio build yeşil. Tur 13 DEVIR'de (R1 scenes dolgusu, R2 dialogs fizibilitesi, R3 presentations, R4 override_tables spot). GitHub mezar taşı aynen; push yok.

## 2026-12-11 · Tur 11 tamam (P1–P6 cilalama)
P1: `uw --help`/`help`/`new --help` sistemi (pin testli). P2: workspace uyarıları **sıfır**; bu sırada gerçek hata yakalandı — kullanıcı kaydı pilotla çakışıyordu (`SeedPlan::without` üretimde bağlı değildi), bağlandı + probe yeşil; ayrışan ölü `skeleton()` kopyası silindi. P3: Studio UX ilk dilim — Welcome'a "Boş proje oluştur" kartı, palete giriş + neden ipuçları, frontend build yeşil. P4: `$d` kalıntısı ve bayat worktree kayıtları temizlendi. P5: %37,5 denetim ölçümü günlüğe işlendi, bayat DEVIR satırları düzeltildi. P6: workspace kapısı **2199/0/21, 8:39**. Tur 12 DEVIR'de (Q1 Studio etiket/chunk, Q2 menus dolgusu, Q3 mission_templates tasarımı, Q4 native_lock spot koşu). GitHub mezar taşı aynen; push yok.

## 2026-12-11 · Tur 10 tamam (T37–T40) — iş durduruldu
T37/T38: parties (240) ve party_templates (63) referans-doldurmayla boş tabana bağlandı; boş taban artık strings, skills, factions, items, troops, parties, party_templates (+ hook scriptleri) başlatıyor. T39: roundtrip_measure spot koşu yeşil (21 sn). T40: tam workspace kapısı **2201 passed / 0 failed / 21 ignored** (ilk deneme sunucu restartında kesildi, baştan koşuldu). Sahibi talimatıyla Tur 11 kurulmadı, iş burada durdu; sıradaki doğal adımlar DEVIR "DURAKLAMA" notunda. GitHub mezar taşı aynen; push yok.

## 2026-12-11 · Tur 9 tamam (T33–T36)
T33: troops referans-doldurma bağlandı — 1072 konum token pilotu, tam derleme yeşil, kit_identity etkilenmedi. T34: son 5 `$global`'li kasa da taşındı; 28 kasanın tamamı karara bağlı (21 TAŞINDI, 4 EMEKLİ, 3 KARAR BEKLER). T35: meclis yöntemi denendi — K4 kararı: çıplak `$global` tokenı ertelendi, lexer değişmeyecek (müzakere kaydı repoda). T36: values_kit spot koşusu kırmızı verdi; kök sebep `uw easy` üretecinin `str_is_empty`'yi text saymasıydı, üreteç + veri düzeltildi, ikinci koşu yeşil (64 sn). Kapılar: bin 381/381, golden yeşil, kit_identity 5/5, uw_easy yeşil. Tur 10 DEVIR'de (T37 parties, T38 party_templates, T39 roundtrip_measure spot, T40 hızlı kapı ölçümü). GitHub mezar taşı aynen; push yok.

## 2026-12-11 · Tur 8 tamam (T29–T32)
T29: items referans-doldurma bağlandı — 620 konum token pilotu, kitin yinelediği 15 token `_2` ekiyle, `without` dolgu-kaldırma pinli, tam derleme yeşil. T30: 4 `$global`'li kasa `var` ile yeniden yazılıp pinlendi (K4 beklenmeden). T31: SAL-E05 tam kit determinism geçti (66 sn). T32: tam workspace kapısı ilk koşuda tek kırmızı verdi (kit_identity/alex); kök sebep Tur 3 K6 köprüsünün köken-yorum biçimi (`:4:1`→`:4`, değerler aynı — iki derleme yan yana diff'lenerek doğrulandı), yalnız alex okunarak bless'lendi. İkinci koşu: **2198 passed / 0 failed / 21 ignored, 12:13**. Tur 9 DEVIR'de (T33 troops dolgusu, T34 altın dilim 5, T35 meclis/K4 denemesi, T36 values_kit spot koşu). GitHub mezar taşı aynen; push yok.

## 2026-12-11 · Tur 7 tamam (T25–T28)
T25: factions v2 — 34 konumun tamamı token pilotuyla tohumlandı, tam duman derlemesi yeşil (T19 duvarı çözüldü). T26: 5 kayıt kasası core golden oldu; bu sırada golden dump'ın `native_edits`'i basmadığı bulundu, dump'a Record bölümü eklendi (eski kasalar değişmedi). T27: items referans-doldurma ölçüldü (620 pilot = 35,7 KB, engel yok; risk anlamsal). T28: determinism spot koşu geçti (16 sn). Kapı: golden bless'siz yeşil (69 sn), bin 378/378, docs_map yeşil. Tur 8 DEVIR'de (T29 items dolgusu, T30 $'siz altın dilim 4, T31 SAL-E05 spot koşu, T32 hızlı kapı ölçümü). GitHub mezar taşı aynen; push yok.

## 2026-12-11 · Tur 6 tamam (T21–T24)
T21: 3 legacy kasa daha core golden oldu (lib_words, lib_objects, override_menu_enter); lib_objects'te renown/honor/level okumaları için `ms{}` sınırı ölçüldü ve kasada belgeli. T22: items referans envanteri ölçüldü — items yalnız 5 kingdom faction'ına değiniyor, öbür tablolar 404+ item adına; factions-v2 (34 konum) önce, referans-doldurma sonra diye sıra tasarlandı. T23: text-after-wait reddi E5 kodlu, test pinli. T24: E15 ağır spot koşu geçti (1604 sn). Kapı: golden bless'siz yeşil, flows 20/20, docs_map yeşil. Tur 7 DEVIR'de (T25 factions v2, T26 altın-3, T27 referans-doldurma tasarımı, T28 determinism spot koşu). GitHub mezar taşı aynen; push yok.

## 2026-12-11 · Tur 5 tamam (T17–T20)
T17: 4 legacy altın kasa (debug_menus, every_day, fn_words, game_names) çekirdek lehçesiyle core golden oldu; `every 0.5 hours` çekirdek tam-saat sınırıyla düştü (kasa başında belgeli). T18: belirsiz `player.<word>` reddi artık E6 kodlu (üreten lowering'de zaten vardı, pin testi eklendi). T19: factions tohumu tasarlandı ama Native items'ın faction referansları yüzünden tam derleme öldü — kablolama geri alındı, duvar koruma testiyle pinli; boş taban sıralaması bağımlılık sırasına bağlandı. T20: verify toplu derleme ölçüldü (1557 satır; toplu çağrı 4,7 sn'de toptan düşüyor, satır-satır 80–108 sn) ve uygulanmadı — aynı hata kümesi, bölerek yedek tasarımı kuyrukta. Kapı: golden 53 sn yeşil, bin 378/378. Tur 6 DEVIR'de (T21 altın-2, T22 items tasarımı, T23 E5 text-after-wait, T24 ağır spot koşu). GitHub mezar taşı aynen; push yok.

## 2026-12-11 gece · Tur 2–4 ilerlemesi (T1–T16, T11 dahil)
T1 verify hızı: satır başına ~400 ms std maliyeti bulundu, `skip_std` hızlı yolu + tam lower yedeği (limit-5: 567→75 sn, sonuçlar aynı). T2/T9/T12/T13 hata kodları: E0305 regalloc'ta, E0304 parser'da, E0307 slots'ta kodlu üretiliyor; `Error.code` alanı geldi. T3/T4: `assets.lock` core build'de de büyüyor; `uw new --empty` iskeleti. T5/T10/T11/T14 boş taban: strings+skills tohumları + base-list replacement ile **boş tabanlı proje ilk kez tam derlemeyle bitti** (duman koşusu; oyun içi doğrulama I1 sahibi bekler). T6/T7 legacy emeklilik adım 1-3 (uw_patch yolu, dev-bağı, K6 köprüsü). T8 verify hızı ölçümüyle kapsam daraldı. T15 28 legacy altın kasanın karar tablosu. T16 E0306 tasarım notu. GitHub mezar taşı aynen; push yok. Tur 5 DEVIR'de (T17 altın taşıma-1, T18 E0306 dilim-1, T19 factions tohumu, T20 verify toplu deneyi).

## 2026-12-11 gece · Tur 2 tamam (T1–T6), Tur 3 kuruldu
T1: `view --verify` kök sebebi bulundu (satır başına ~400 ms std declare maliyeti; std'siz deneme 1,7 ms) — `skip_std` hızlı yolu + tam lower yedeği, limit-5 ölçümü 567→75 sn, uyumsuzluk sayıları aynı. T2: checker kodları tek tek karara bağlandı (E0301 parser'da, E0304/E0305/E0307 düz hata olarak zaten var, E0306 açık). T3: `assets.lock` core build kuyruğuna bağlandı (önce doğrula, sonra kopyala/yaz). T4: `uw new --empty` iskeleti + testi + duman koşusu. T5: boş taban kayıt tasarımı belgesi (envanter ölçüldü, strings pilotu + meclis soruları). T6: legacy emeklilik adım 2 — `uw_decomp` artık `uw_patch` tiplerini alıyor, `uw_lower` bağımlılığı düştü. Her adım kendi commit'iyle; GitHub mezar taşı aynen, push yok. Tur 3 DEVIR'de (T7 legacy adım 1+3, T8 verify extract sırası, T9 Error kod alanı, T10 boş taban pilotu karar sonrası).

## 2026-12-11 gece · Adım A–E tamam (yerel toparlanma turu)
13+1 canavar test `#[ignore]` ile hızlı kapıdan ayrıldı (koşu komutları DEVELOPMENT'ta); `kit_identity` farkları tek tek okunup bless'lendi (menu_demo E13, alex dalga-8/9 evrimi; determinizm spot koşusu yeşil), lane7 varsayılan stack'te 10/10. Kod riskleri: gizli komutlar USAGE'da, 5 bayat başlık düzeltildi, üreteni olmayan 5 hata kodu katalogda rezerve işaretlendi, boş taban kayıt tohumu tahmin edilmeden bilinen-eksik yazıldı. Tam kapı: **2187 passed / 0 failed / 21 ignored (615 sn)** — ilk koşudaki 26 kırmızı, taşınan ağacın bayat gömülü yollarıydı, temiz derlemeyle kapandı. Önemli: `cv cycle begin` VISION.md kararlarını budadı, fark edilip git'ten geri yüklendi (detay DEVIR sapma günlüğü). GitHub mezar taşı aynen duruyor, push yok. Tur 2 haritası DEVIR'de (T1 view hızı → T2 checker üretenleri → T3 assets.lock core → T4 `new --empty` → T5 boş taban kayıt tasarımı → T6 legacy faz-1 dilimi).

## 2026-12-11 · Sahip kararı: proje donduruldu, yerel toparlanma başladı (15 Aralık hedefi)
Sahibi projeyi GitHub'da kalıcı olarak kapattı (uzak `main` = tek kapanış commit'i `ac88da7`, yalnız README+logo; push kararı bitene kadar yok). Çalışma yerelde sürüyor: bütün ağacın yedeği alındı (`uw-yedek-2026-12-11`, hash doğrulandı), mayın klasörleri `.gitignore` korumasına girdi, 284 kirli yol sınıflandırıldı (çoğu gerçek iş; 38 dosya üretilmiş çöp adayı). 100 şeritlik SAL entegrasyonu hâlâ commit'siz; resmî yüzde %34,6 korunuyor (taslak %47,1 kapı koşulmadan resmî değil). Sıradaki: adım 2 belgeler tek doğru, adım 3 yerel tema commit'leri (push yok), adım 4 test diyeti, adım 5 `kit_identity` (sahip onaylı bless) + lane7, adım 6 kod riskleri/bilinen eksikler, 15 Aralık son kapısı.

## 2026-12-10 · Devrim dalgası 9 (32 şerit) birleşti
L1 kervan probu OLUMLU (otonom yoldaş partisi lowering'de kanıtlı; yürümesi oyun deneyi bekliyor, runtime spawn reg0 boşluğu belgeli). D3k-b (`max N>1` kopyalar) + D3k-c (görev-bağı iptali, `$uw_in_mission`) uçtan uca; max-1 altınları bayt-aynı. Legacy checker dönüştürücüsü faz-0 (55/55 varyant, E2-only getiri dürüstçe belgeli). uw_core parse derinlik koruması: lane7 taşması varsayılan stack'te de geçiyor. Mint-death tüketimi, gate atomikliği (hata kilit yazmadan durduruyor), E14 `uw_record_patch` crate'i, sim 148 op + Seed NDJSON, J-lite varlık tarama+kopyalama, K-lite std list/text/UI bileşenleri. Doğrulama: uw_core tam koşu yeşil (lane7 dahil), uw_cli bin 248, src-tauri 53, tsc temiz; tek bilinen kırmızı `kit_identity`. Başlık %34,6 korundu (kanıt-seviyesi yeniden denetimi borcu açık). Sıradaki: L1 oyun deneyi (sahibi), legacy dönüştürücü faz-1, D3k oyun deneyleri (W2), sim parti op'ları tamamlama.

## 2026-12-10 · Devrim dalgası 8 (41 şerit) birleşti
B0.6 minting 3. denemede TUTTU (0 OK→ERRORS; canlılık tabanlı plan + iki-pass). D4k `after` şekeri uçtan uca: parser guard + E-M1-07 sert hataları, gizli-akış desugar (`finish()` drain ile), company göçü tamam (11 handle + 18 cancel). alex HUD tamamen `screen`+keep-alive'e geçti (çapraz-feature screen adı kanıtlı yok). Kanıt yeniden denetimi: başlık **%32,9→%34,6** (çekirdek %64,1). Amiral gemisi denetimi: ALMOST (dikey dilim evet, tam şartname hayır; L1 kervan probu önerildi). Doğrulama: uw_core lib 142 + golden yeşil, uw_cli bin 217, src-tauri 52, tsc temiz; lane7 default-stack taşması tabanda da var (16MiB'de yeşil), `kit_identity` bless sahibi kararı bekliyor. Sıradaki: L1 kervan probu, D3k-b/c şeritleri, legacy checker dönüştürücüsü.

## 2026-12-10 · Devrim dalgaları 6–7 (50 şerit) birleşti
X5 bayt kapısı **32/32** tam eşit (item_kinds1 sondaki-boşluk düzeltmesi); register planı canlılık tabanlı (sahte E5 pool-full kalktı, minting 3. denemesinin yolu açık); tip/scale checker `uw build`'de (company'deki 1 gerçek E2 örnek düzeltmesiyle kapandı); tek hata kataloğu (E030x/W030x kanonik); HUD keep-alive artık 49 Native sunumunun hepsine erteliyor (eski HUD onlarla kavga ediyordu); `uw sim` 101→128 op; ilk 3 altın (oyunda kanıtlı) coverage hücresi. Sertleştirme turunda 15+ gerçek hata: slots 5 (sessiz yeniden yorumlama sınıfı), atlas yinelenen diyalog id'leri (11 kayıt gölgeleniyordu), syntax bileşik-derinlik stack taşması, experiment 7 delik (yarım yama/yol aşımı), uw_easy 2 sessiz veri kaybı, Photocraft sessiz sürüm düşürme. Doğrulama: uw_core lib 128 + golden (119 vaka) yeşil, uw_cli bin 202, uw_studio 77, src-tauri 43, frontend tsc temiz; tek bilinen kırmızı `kit_identity` (E13 göçü digest'i bayatlatmış, bless sahibi kararı bekliyor — bkz. CHECKUP). Sıradaki: B0.6 minting 3. deneme, D4k `after` parser dilimi, alex HUD göçü (stamina/stealth), editor çakışma paneli bağlantısı, amiral gemisi deneyi (sahibi tetikleyecek).

## 2026-12-11 · Gece maratonu tek koşuda bitti (GECE-ROADMAP)
6 şerit + entegratör süpürmesi: hızlı test kapısı + golden paralelleştirme (`uw_core` 164→67 sn), B0.4 ilk aşama ty/check iskeleti, `uw build --json` + `uw sim` + `uw why`, Studio motion katmanı + Photocraft ayrı-pencere akışı (embed bozuk bulundu), VC kapısı kanıtlı bloke, CHECKUP uzlaştırması + S0/A6/D8 sayfaları, B3.3k testleri. Doğrulama: workspace 1392 passed / tek bilinen kırmızı `kit_identity`; Studio build yeşil. Bilanço + `k` listesi: `GECE-ROADMAP.md` > SABAH RAPORU.

## 2026-12-11 · Devrim dalgaları 1–5 (75 şerit) + ilerleme standardı
B0.4–B0.6 iskeletleri, B1.1/B1.2/B1.4, C2.3/C2.4k (eski `while` göçü+AST kaldırma), C4.1/C4.2, C5.2/C5.3/C5.4, D5k/D6 flows.lock, E4/E6/E13, F9/F11/F12, `ms{}` çekirdeği, L5/L6/L7 araçları, C8 Diplomacy dilimleri (deny+alliance), BRF görüntüleyici; Studio: motion, veri-kaybı korumaları, dirty register+kapatma vetosu, Çeviri/Forge yazma geri. Doğrulama: dalga kapıları yeşil (tek kırmızı `kit_identity`); golden 111+ vaka. İlerleme standardı kararnamesi: `docs/bilgi/ilerleme-yuzdesi.md` — başlık **%32,9** (çekirdek %61,3), ham kutu 43/119.

## 2026-12-10 · Studio kullanılabilirlik dalgası (9 şerit) + decompile standardı
Sahibi ekran görüntüleriyle bildirdi: Flow çorba, Çeviri/Forge anlaşılmaz, Oyna sessiz kapanıyor, üst menü yok, Photocraft kırpılmış. 9 paralel şerit: Flow arka ucu seviye/küme/özet hesabı + arayüzde kümeli genel bakış/odak/sade-Türkçe detay; Çeviri 1-2-3 adımlı akış; Forge 3 bölgeli; menü çubuğu (Dosya…Yardım) + Explorer'da yeni klasör/dosya (create_dir komutu); Oyna ön-kontrol listesi + cwd + güncel-runs logu (teşhis: Steam kapalıyken oyun <0,5sn sessiz kapanır); Photo Photocraft-öncelikli (exe bu makinede YOK — panel kurulunca tek tıkla açar, mini editör ikinci sekme); Decompile paneli "Moda genel bakış".
Decompile çıktısı standardı: her .uw başına Türkçe başlık, mod.uw manifesti, REPORT+manifest `uw/.decompile/` altında, rawops kökte; storage iki düzeni de açar; X5 bayt kapısı korundu (uw_decomp yazarları değişmedi, 264 test).
Entegrasyonda 2 kök hata yakalandı+düzeltildi: boş decompile kabuğu kayıt panellerini kilitliyordu (store: 0/0 özet = decompile yok sayılır); Decompile `<details>` onToggle React 19'da currentTarget null → ErrorBoundary çökmesi (e.target ile). Doğrulama: workspace testleri yeşil (tek kırmızı önceden bilinen kit_identity), npm+tauri build yeşil, 7 ekran görüntüsü (alex + L&D). Sıradaki: gece roadmap'i (ikincil oturum), T6/T7/T8/T11/T13.

## 2026-12-10 · 12 şeritli temizlik + modüler restructure (bütün repo)
12 paralel şerit bütün kod tabanını taradı: derin girdi çökmeleri, i64 taşmaları, NaN/inf sessizliği, emit yorum enjeksiyonu, CLI bayrak hataları ve py arsiv betiklerinin ölü yolları düzeltildi (+49 test). Yapısal: ölü uw_studio layout/text silindi; Tauri arka ucu dto/state/platform/commands'a bölündü; 15 panel kendi klasörüne taşındı; Forge/Çeviri artık decompile'siz UW projelerinden de kayıt okur; paneller alt grup yerine merkezde açılır.
Doğrulama: workspace testleri yeşil (tek kırmızı önceden bilinen kit_identity), frontend+tauri build yeşil, exe ekran görüntüleriyle doğrulandı. Taşıma listesinin kalanı (T6/T7/T8/T11/T13): `yeniduzen-tasari/09-tasima-plani.md`.

## 2026-12-10 · Decompile X5 kapısı geçti + X3c tamamlandı (ayrı oturum ajanı)
Native bayt eşitliği: 31/34 EQUAL (yeniden yazılan 32 dosyadan 31'i bayt aynı; item_kinds1 1 bayt — atlas mesh adındaki sondaki boşluk .txt'de temsil edilemez; map/game_variables derleyici üretmez). X3c: 7 op tablosunun skaler kayıt gövdeleri basıldı, kayıtlar 8.981/20 → 12.815/27 tablo (sayılar atlasla birebir). Kapının yakaladığı 3 kök hata düzeltildi (reg operandı, parti koordinat blok sanılması, animasyon kuyruk alanları). Doğrulama: uw_decomp 255 test yeşil. Ayrıntı: `docs/bilgi/decompile-x5-rapor.md`.

## 2026-12-10 · UW Studio Tauri'ye geçti (egui kabuğu arşivlendi)
8 araştırma ajanı + 5 kod ajanı: taban Tauri v2 + React (Monaco editör, xyflow Flow, dockview paneller); `crates/uw_studio` saf lib oldu, arka uç `studio/src-tauri`, sözleşme `studio/src/api.ts`.
Doğrulama: frontend `tsc`+vite yeşil, `tauri build` yeşil, exe ekran görüntüsüyle bakıldı (mühür ikon, Welcome kartları, Konsol/Sorunlar); lib testleri 51 yeşil.
Kalan: Forge düzenleme (X3c), Photo DDS tezgâhı (`image_dds`), BRF paneli (Rust ayrıştırıcı), `uw build --json`. Ayrıntı: `docs/bilgi/UW_STUDIO_TEMEL.md`.

## 2026-12-09 · TXT yol haritası (X0–X9) yazıldı; decompile zemini ölçüldü
Araştırma: derlenmiş `.txt` → UW yolu. `.py` kökenli zincir canlı: `uw roundtrip` 9113 blok %100, Native dökümü derlemesi 33/34 `.txt` bayt aynı; çekirdek `view` %10,8; `.txt` okuyucu yok — etiket<<56 + sıra=kimlik çözümü probda doğrulandı.
Harita: `docs/bilgi/txt-yol-haritasi.md` (§1 dil değişimi analizi: arşiv = `.txt` + RawOp dökümü + lock, UW metni türev; X0 envanter → X8 çekirdek senkron). Sıradaki: sahibi onaylayınca X0.
## 2026-12-09 · UW Studio: decompile tarayıcısı (egui, tek exe)
Arşivdeki graph_viewer `crates/uw_studio` olarak terfi etti (10 alt ajan, dosya bazında bölünmüş); iki kip: Flow tuvali + Decompile tarayıcısı (ağaç|UW metni|xref, `rawops.json` `uw-rawops/1`).
Doğrulama: 65 birim + smoke testi yeşil; LND üzerinde ekran görüntüsü ve çift tıkla Flow→Decompile senkronu çalışıyor; release tek exe 8,6 MB. Dil değişimine dayanıklılık: kimlik = istikrarlı blok etiketi (metin konumu değil), katmanlar engine/storage/ui.
Kalan: X5 bayt eşitliği kapısı, kayıt grid'i, op tablosu kayıt gövdelerindeki skaler alanlar.

## 2026-12-09 · `uw decompile` çalışıyor: `.txt` → UW (X1–X4)
10 alt ajan dosya bazında bölünerek paralel yazdı, tek birleştirme ve düzeltmeler ana oturumda.
Native kopyası: 9113 blok %100 yapılandırılmış, 8981 kayıt; Light & Darkness (kaynaksız, 42 `.txt`):
685 script dahil tamamı yapılandırılmış, bilinmeyen işlem kodu yok. Çıktı `<klasör>/uw/`:
`<table>.uw` + `records/` + `rawops.json` (GUI-ready) + `REPORT.txt`.
Kalan: X5 bayt eşitliği kapısı, op tablolarının kayıt gövdelerindeki skaler alanlar.
`kit_identity` testi bu işten önce de kırmızıydı (temiz `main`'de doğrulandı; fixture mühürü Wave'den bayat).

## 2026-12-08 · Wave 1B ve 2B: borçlar kapandı, `uw rename` güvenli
- 1B 11/11: olay/renk, `--debug`, `menu.camp#x`, atlas-kit kontrolü, atomik+kilitli `uw rename`, ayrıştırıcı kenarları, iç içe `when`, `uw_decomp` elle incelemesi (`9c57a26`, `fcd9d8c`, `4076b58`, `103cd1d`, `5eaa4b1`).
- 2B: `uw_sim` senaryo/kenar testleri + sim_core 48 (LCG 200+224); toplam `cargo test --workspace` **1205 geçti, 0 hata** (kitsiz doğrulandı). CodeRabbit CLI yok, kapı elle incelemeyle karşılandı.
- Yan bulgu: `uw setup` atlas'a staging yolu yazıyordu; gerçek kit hash'i yazıldı (`098088c`). `S0` oyun deneyi açık/risk kayıtlı; Wave 3 açık onay bekliyor.
- Kayıt: `docs/meclis/DEVIR.md` baştan yazıldı. GitHub'a gönderim yayın onayı bekliyor.
Wave 0: `make-progress.ps1` Türkçe Windows'ta `I` durağını da sayıyor (`-cmatch`); v1 %22.3, çekirdek %54.4.
1A: `-> number` fonksiyonları ve kanca cevapları her yolda değer döndürüyor; inline biçim testi eklendi. 1B (CHECKUP borçları) yapılmadı.
Wave 2: `crates/uw_sim` (75+ işlem) + `sim_core` (4 test, 60 LCG); 2B (20+ senaryo, ≥200 LCG) açık. Deney S0 bu makinede kit/Warband olmadığı için yapılamıyor; risk kayıtlı.
Doğrulama: `cargo test --workspace` 1050 geçti, 0 hata. Kit/atlas testleri bu çalışma kopyasında koşmadı (gerçek kit ve atlas yok; ilgili testler skipped). Gemini artık yok; G3.5/G4/G5 ana sohbette.

## 2026-12-07 · küçük kalanlar tek pakette: 10 madde kapandı, ölçü düzeldi
Kapanan: A2.3, B0.8, B1.3k, B2.2, B2.5k, B3.9, C3.3k, D2k, E3, E7 (ayrıntı ROADMAP'te maddelerin yanında). Gemini'ye ayrılan maddelere girilmedi.
Ölçü: D6–D10 ve L1–L9 kutusuzdu, sayılmıyordu (L tek kutuyla "%100 iddia" görünüyordu); kutu kondu. Çekirdek testli %45,8 → %53,4, v1 %18,8 → %21,9 (eski sayımla %56,7 ve %23,3 olurdu).
Doğrulama: `cargo test --workspace` 1034 geçti, 0 hata; `values_kit.rs` gerçek kitle derledi; oyunda denenmedi. Sıradaki: D kalanları (D3k–D5k), B0.7 `uw_sim`.
Ardından: README yeniden tasarlandı (örnekleri `guide_examples.rs` derler); sürüm 0.2.0 yayınlandı, yayındaki paket indirilip denendi (1035 test, 0 hata).

## 2026-12-07 · büyük birleştirme: `wait f()`, Gemini'nin turu, C3.2k, tüccar modu
Ayrık duran dört iş master'da: akış içinden akış bekleme ve değer alma; 27 tabloda `override`, iki cevaplı kancalar, seçenek/diyalog/tetik kilidi, `uw view`, 304/306 okuyucu, `ui_probe` (Gemini G1–G3); `--debug` sınıf uyarıları; `examples/merchant`.
İki kez çözülmüş G1'de Gemini'ninki kaldı. Denetimde bulunan: metinli demette (`return ("a", f("b"))`) sayının çağrısı metni eziyordu, düzeldi.
Doğrulama: `cargo test --workspace` 1026 geçti, 0 hata; `wait_probe`, `ui_probe`, `company`, `merchant` gerçek kitle derlendi; yeni parçalar oyunda denenmedi (`ui_probe` açıldı, düzeni kötü: CHECKUP).

## 2026-12-07 · fork'un 8 düzeltmesi alındı; `wait` blokların içinde (D3k.1)
cany38'in fork'undan iki commit (2. dalga CodeRabbit'in 8 major'ı, Python 2.7'siz test). Akış gövdesi artık durum grafiği: `if`/`for`/`while` içinde `wait`, `break`/`continue`/`return`; `list[N] of number`.
Doğrulama: `cargo test --workspace` 949 geçti 0 hata; üretilen işlemler testte çalıştırıldı; `wait_probe` gerçek kitle derlendi, oyunda denenmedi. Sıradaki: Gemini'nin dalını denetleyip birleştirmek.


## 2026-12-06 akşam (2. dalga) · L3k tuzak notları her yolda, E10 metin kanalları, betikte when, E8k kilit tüm kayıtlarda
`build`/`check`/`log`/VS Code hover'da kit tuzak notu; `override -> text`/`reg0`, `override script/menu when c`; `native.lock` bütün-kayıt override'ı ve açılış bloğu değişen menüleri kilitliyor. **Davranış:** override'ın türsüz sayı parametresi artık ×1000.
Doğrulama: `cargo test --workspace` 923 geçti 0 hata geçti. Kalan: E11k (seçenek/diyalog koşulu, `ad#n`, tetik), oyun denemeleri (CHECKUP).



## 2026-12-06 akşam · paralel alt ajan turu: explain anlam/tuzak, E11 override, E8 native.lock, belge temizliği
`uw explain <ad>` kit anlam/tuzak notlarını gösteriyor (`anlam.rs`; hata çıktısına "note: kit trap"); E11: `override` menü, seçenek, diyalog satırı, kayıt (atlas doğrulamalı); E8: `native.lock` `uw build`'e bağlandı (`native_guard.rs`, `--relock`).
Belge: README yeniden tasarım, ROADMAP/CHECKUP/PROGRESS arşivlendi, `crates/uw_start` arşive, DERSLER 51→26, KARARNAMELER ETKİN ÖZET.
Doğrulama: `cargo test --workspace` 906 geçti 0 hata geçti. Kalan: E11k, E8k, L3k (ROADMAP); menü probu CHECKUP'ta, diyalog oyunda denenmedi.



## 2026-12-06 öğleden sonra · E durağı başladı: `override`, kanca cevabı, okuyucular, kilit, A2.2 kapandı (Claude + 3 alt ajan)
Oyunla kanıtlı: yaratmasız başlangıç (menü 0 → harita + C kancası 1 + kendi `screen`), `on game.X`, kitte olmayan motor kancaları (C, ok atma), `override` sarma ve kanca cevabı (ücret). Oyun denemesi 3 derleyici hatası yakaladı (×1000 reg0, tür bölmesi, `when` atlaması) → düzeldi.
Dil: `override script.x {…}` / `when false` / `native()` sarma / `-> number` kanca cevabı; 25 yeni kit okuyucusu (alt ajan: 7/32 → 32/32); `native_lock.rs` + `uw_runtime` parmak izi (alt ajan, derlemeye bağlı değil); krallık aralığı araştırması (alt ajan).
Doğrulama: `cargo test --workspace` 903 geçti 0 hata; CodeRabbit 1 major + 1 minor düzeldi. Sıradaki: E11 (menü/diyalog/kayıt override), E8 bağlama, ücret 3. deneme sonucu.



## 2026-12-06 · `on game.<hook>` bütün motor kancaları + dinleyici koşulu hatası (Claude, otonom çevrim)
Yeni derleyici yalnız `on game.start`'ı tanıyordu; artık 49 kit kancasının hepsi (`hooks.toml`) ve motorun kitte olmayan 6 kancası (`kit-meta/engine_hooks.toml`, adlar `rgl_log.txt`'den, ör. `game.character_screen_requested`) yazılabiliyor. Dile eklenen kelime yok: kanca adları veriden.
Bulunan hata: `on game.start when …` / `on menu.X.enter when …` tutmayınca sonraki dinleyiciler sessizce atlanıyordu → her dinleyici kendi `try` bloğunda.
Doğrulama: `cargo test --workspace` 886 geçti 0 hata (+7 `game_hooks.rs`); `examples/probes/hook_probe` kitle derlendi, `scripts.txt`'de `game_character_screen_requested` var. Oyun denemesi CHECKUP'ta (C tuşu).
Sıradaki: oyun sonucu gelince C kancasıyla karakter yaratmasız başlangıç deneyi (A2.2); E10 kalanı `override script.game_X -> T`.



## 2026-12-06 gece · alt ajan turu: B2.3, C3.3, C1.2k–C1.5, D1–D4 kısmi, A2.1 (Claude + 5 alt ajan)
Metin listeleri ve nesne başına metin (B2.3), `class` text/list/pos alanları + büyüme E8 (C3.3), modül yolu adları + `[modules]` kilidi + `uw rename module` + `std/` (C1), `wait`/`start`/flow temeli (D1–D4 kısmi), A2.1 araştırması (yaratma bitti koşulu kitte/modlarda yok, 6 oyun deneyi).
Doğrulama: `cargo test --workspace --no-fail-fast` 878 geçti; tek kırmızı `kit_identity` = sahibinin commit'siz alex/steve dosyaları. CodeRabbit: 4 dal + birleşik inceleme; kalan ertelenenler CHECKUP'ta.
Sıradaki: C3.2k (`f4fc119` eski tabanda, class.rs çakışması: yeniden yap), B2.3k/C3.3k, D1k–D4k + D5–D10, A2 oyun deneyleri.



## 2026-12-06 · C3.3 kısmi: class içinde `pos` alanı (Claude, otonom tek çevrim)
`class Spot max 4 { home: pos }`: 4 sütun, kurucu/atama/okuma/eksen, `none` korumalı; metin alanı B2.3'ü bekliyor (hata söylüyor).
Doğrulama: `cargo test --workspace` yeşil; tek kırmızı `kit_identity` = sahibinin commit'siz alex/steve dosyaları (DEVIR). Golden `class_pos`.
Sıradaki: CodeRabbit borcu sonucu, C3.3 liste alanı, B2.3 kalıcı metin (sonra metin alanı), C1.2k, D.

## 2026-12-05 akşam · /goal turu: fonksiyonlar, `when`, `class`, `lib/`, bölme (Claude, 4 oturum)
Dil: B3.3–B3.5 (türlü/varsayılan/adlı argüman, `-> bool`, `inline fn`), B2.4 liste parametresi, B1.3 `true`=1000, C2.1 `when` blokları,
C2.4 `every frame`, B3.2 `while` uyarısı, C1 `lib/` + `uw fix imports` + döngüsel import hatası, C3.1–C3.2 `class` (`lower/class.rs`).
Derleyici: B0.1/B0.2 altın ağ (52 vaka) + kit özdeşliği, B0.3 `lower/mod.rs` 5600 → 1403 satır (16 dosya, çıktı aynı). Bulunan: `true`(1) ile
koşul değeri (1000) uyuşmuyordu; `call.script(sayı)` kiti çökertiyordu. Doğrulama: çalışma alanı 816 test geçti 0 hata; CodeRabbit 3 tur (kalan küçükler CHECKUP).
Sıradaki: C3.3 (`text/pos` alanlar), C1.2 (`import … as`), B2.1 metin değerleri, D (`wait`).


## 2026-12-05 · A1.3 `uw log` + A1.4 `log_probe` (Claude)
`uw log` oyunun `rgl_log.txt` betik hatalarını `.uw` dosya:satırına çevirir (A1.2 biçimi); derleme her `fn` betiğinin işlem başına UW satırını `sourcemap.json`'a yazar. Biçim mod korpusundan (`At script: X. SCRIPT ERROR ON OPCODE N: …; LINE NO: M:`), `LINE NO` 0/1 tabanı belirsiz → opcode ile seçilir (KNOWLEDGE). `examples/log_probe` bilerek hatalı; CHECKUP'ta sahibine tek adım.
Bulunan: `call.script(<sayı>)` kiti çökertiyor (CHECKUP); alanı olmayan projenin 2. derlemesi `slots.lock` yok diye reddediliyordu (düzeltildi).
Doğrulama: çalışma alanı 758 test geçti, 0 hata; CodeRabbit 1 major + 3 minor, hepsi düzeltildi (`At script:` kaydı hatadan sonra gelir). Sıradaki: sahibinin gerçek `rgl_log.txt`'i → fixture; sonra S3 meclisi / B kalanları.

## 2026-12-05 · Üç dil dalı birleşti: B3.1 döngüler, B3.7 işleçler, B3.8 toplama, B2.7 demet (Claude)
`while … max N`, `break`/`continue`, `% & | ^ << >>`, `count/any/all/sum/min/max`, `return (a, b)` / `let (a, b)` / `t.0` master'da. Birleştirme 2 anlam hatası çıkardı (aggregate yeni `for_head` imzası; `while` içindeki demet dönüşü görünmüyordu), testle düzeltildi.
CodeRabbit (birleşik, `af88dda..`): 1 critical (yanlış alarm, derleniyor) + 10 major; gerçek olanlar düzeltildi (`sum - 1` çıkarma kalır; iç demet dış demeti ezmez/ödünç almaz), kalanlar CHECKUP'ta. Doğrulama: çalışma alanı 751 test geçti 0 hata; kılavuz örneği derleniyor.
Sahibi: tek fren 5 saatlik limit (`cv guard` haftalık freni durdurmaz). Sıradaki: A1.3/A1.4 `uw log`, S3 meclisi, B'nin kalanları.

## 2026-12-05 · A1.3 `uw log` + A1.4 `log_probe` (Claude)
`uw log` oyunun `rgl_log.txt` betik hatalarını `.uw` dosya:satırına çevirir (A1.2 biçimi); derleme her `fn` betiğinin işlem başına UW satırını `sourcemap.json`'a yazar. Biçim mod korpusundan (`At script: X. SCRIPT ERROR ON OPCODE N: …; LINE NO: M:`), `LINE NO` 0/1 tabanı belirsiz → opcode ile seçilir (KNOWLEDGE). `examples/log_probe` bilerek hatalı; CHECKUP'ta sahibine tek adım.
Bulunan: `call.script(<sayı>)` kiti çökertiyor (CHECKUP); alanı olmayan projenin 2. derlemesi `slots.lock` yok diye reddediliyordu (düzeltildi).
Doğrulama: çalışma alanı 758 test geçti, 0 hata; CodeRabbit 1 major + 3 minor, hepsi düzeltildi (`At script:` kaydı hatadan sonra gelir). Sıradaki: sahibinin gerçek `rgl_log.txt`'i → fixture; sonra S3 meclisi / B kalanları.

## 2026-12-05 · A1.1 `--debug` + A1.2 hata biçimi (Claude)
A1.2: çekirdek hataları `dosya:satır:sütun`, kaynak satırı, `^^^` ve ayrı `help:` önerileriyle (`core_build::Problem`, `uw_diag`); `uw check --json` gerçek sütun verir. A1.1: `uw build --debug` her `when`'i `and`/`or` parçalarına ayırıp oyunda `yes`/`NO` (+ sol değer) basar; olaylar 2 sn kısıtlı, yan etkili `fn` parçalanmaz.
CodeRabbit: A1.2'de 1 major (hata başına dosya kopyası → `Arc<str>`) + 1 minor (çok satırlı bitiş sütunu) düzeltildi. Doğrulama: çalışma alanı 696 test geçti 0 hata; company kopyası `--debug` ile kitten 32 dosya çıktı (130 hata ayıklama satırı).
Sahibi: 3. tur sonuçları CHECKUP'ta; 3 mikro hata ertelendi; Free Company test modu, amiral gemisi ekonomi modu (VISION). Sıradaki: A1.3/A1.4 (`uw log`), S3 meclisi.
## 2026-12-02 öğleden sonra · A0 tamam + Free Company 2. tur düzeltmeleri + Stop S1/S2 (Antigravity, gözetimsiz)
A0.1–A0.11 bitti (Native slot/yazmaç/olay/hardwired verisi, `--relock-native`, R15, `cooldown` silindi); CodeRabbit A0'da 2 major buldu (yazı yazmacı taşması, boş kit taraması) → düzeltildi, `--fresh` doğrulaması `blockingFindings: 0`. Free Company #1–#7 düzeldi, CodeRabbit'in bulduğu harita-menüsü bayrağı da kapandı. S1 (113 satır) + S2 (10 mekanik) dolduruldu, ROADMAP S1/S2 `[x]`.
Sıradaki: S3 sadeleştirme meclisi (`S3_GUNDEM.md` G1–G9), Free Company 3. oyun turu (`CHECKUP.md`), A0-1 oyun sınavı.

## 2026-12-02 · Sıfır-Rust `v0.1.0` Windows sürümü + esnek CodeRabbit yapılandırması (Antigravity)
`uw setup` (resmî TaleWorlds Module System 1.171 otomatik indir/SHA-256 doğrula/güvenli aç/`atlas.json` üret), gömülü 27 şema + `lib/core.uw`, mod/features içinden çıplak `uw build`/`uw check`, Steam VDF/Registry/GOG bulucu ve `.github/workflows/release.yml` (`uw-v0.1.0-windows-x64.zip` statik CRT + taşınabilir Python 2.7.18 + `uw-v0.1.0-examples-compiled.zip` + Discord duyurusu) eklendi.
`.coderabbit.yaml` yaşayan mimari/tasarım belgelerini bağlam olarak açık bırakıp ucu açık ilkelere gevşetildi; CodeRabbit evrimsel dersleri `.evrim/otonom/DERSLER.md` ve `KARARNAMELER.md`'ye işlendi.
Doğrulama: `cargo test --workspace` 672 geçti 0 hata (1 yok sayılan); temiz oda testinde `uw setup` otomatik indirme/SHA-256/atlas + `examples/company` (32 `.txt`) + mod içinden çıplak `uw build` `examples/alex` (32 `.txt`) + `features/` içinden çıplak `uw check` yeşil.
Sıradaki: derleyici geliştirme — ROADMAP S durağı (veya A0 / Free Company 2. tur bulguları).

## 2026-12-02 · CodeRabbit CLI kalıcı kurulum + ilk raporun 18 bulgusu ve doğrulaması (Antigravity)
`before-coderabbit` etiketi alındı; `.coderabbit.yaml` (kod odaklı, `.md`/belge/fixture/kit-meta hariç) ve otomatik ajan denetim/karar sistemi (`AGENTS.md`, `KARARNAMELER.md`, `DEVELOPMENT.md`, `WORKER.md`) eklendi.
`_yerel/coderabbit-rapor.md` içindeki 18 bulgunun tamamı (`uw_core` bellek/kilit/yazmaç/`pos63`/karşılaştırma/erişilebilirlik/aspects.toml, `uw_kitrun`, `self_update`, `examples/company`, `py/describe.py` CWE-201, `py/anlam_check.py`, `loop.md`/`otonom`) düzeltildi ve yeni testler eklendi.
Doğrulama: `cargo test --workspace` 666 geçti 0 hata; `examples/company` ve `examples/alex` gerçek kitle derlendi; Python güvenlik testleri yeşil; CodeRabbit `--fresh --gate major` doğrulaması `exit 0` (`blockingFindings: 0`, kalan tek `minor` de düzeltildi).
Sıradaki: ROADMAP S durağı (veya CHECKUP Free Company 2. tur bulguları).
