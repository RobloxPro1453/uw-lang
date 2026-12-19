# `uw_sim` — oyunsuz Module System işlem yürütücüsü

`uw_sim`, derleyicinin ürettiği Module System işlem listelerini (`(assign, …)`, `(try_begin, …)`,
`(call_script, …)` …) Mount & Blade: Warband'ı açmadan yürüten bağımlılıksız bir sanal makinedir
(`Vm`). Bilinmeyen işlem sessizce geçmez: `SimError::UnsupportedOp` döner. Host'un bağlamadığı
sembolik adlar da `Vm::unbound_names` içinde görünür.

## Bugünkü kapsam

- **İşlem sınıfları:** `supported_ops()` / `op_classes()` / `sim_only_ops()` tek kaynaktır;
  `uw sim --list` bunları JSON basar. Sınıflar (35): aritmetik, denetim akışı ve betikler, koşullar,
  slotlar, metinler, konumlar, parti harita-AI'si, parti kadrosu, fraksiyonlar/teçhizat,
  görev yaşam döngüsü, menü/ekran, zaman/mesajlar, karakter, overlay, tableau, sahne nesneleri,
  ajan/görev durumu, metin depoları, eşya kayıtları, fraksiyon/görev/sahne kayıtları ve V09
  aileleri (harita/matematik/çekirdek, ekran/UI-girdi, oyuncu/profil, çok oyunculu/sunucu/takım,
  seçenekler, konum/zaman, ses, grafik/parçacık, prop deform, doğuş/savaş, görev/karşılaşma,
  ekonomi yardımcıları). V09 sonunda 1.062 desteklenen ad: 1.058 çağrılabilir kit yereli +
  3 makro takma adı (`neq`/`lt`/`le`) + 1 yalnız-sim (`str_store_result_string`); kit önek
  bayrakları `neg`/`this_or_next` çağrılabilir işlem değildir, listede ve sınıflarda yoktur.
  `str_store_result_string` yalnız simülatöre özgü tek işlemdir (kit karşılığı yoktur).
- **Durum:** globaller, `reg0..reg127`, frame-yerel `:yereller`, 128 metin/konum yazmacı, slotlar,
  sabit noktalı aritmetik, konumlar (µm cinsinden kayıpsız), tohumlanabilir belirlenimci RNG,
  ajan/parti listeleri, `Seed` ile host verilen kahraman/görev/konum/AI/kadro/altın gerçeği.
- **Kayıt tutan (recorded) alanlar:** menü/ekran geçişleri, görev ekranı, sunum/overlay çağrıları,
  tableau çağrıları, sahne nesnesi durumu, parti AI'si. Simülatör bunları **kaydeder**; çizim,
  fizik, parti hareketi veya zamanla animasyon simüle etmez.
- **Ekran durumu (V08):** `Vm::current_presentation` / `presentation_duration` /
  `presentation_background` + `Vm::overlays` (`Overlay { layer, presentation, position, size, text,
  display, … }`). Okuma API'si: `Vm::overlay`, `overlays_in_layer_order`, `visible_overlays`,
  `presentation_overlays`, `is_presentation_active`. `Vm::register_presentation(id,
  PresentationTriggers)` sunum tetiklerini (`on_load`, `on_run`, `on_event_state_change`,
  `on_mouse_enter_leave`, `on_mouse_press`) kaydeder; `start_presentation` /
  `start_background_presentation` `on_load`'u koşar, `presentation_frame(ms)`,
  `presentation_event_state_change`, `presentation_mouse_enter_leave` ve
  `presentation_mouse_press` diğerlerini koşar. `presentation_set_duration 0`, yeni bir açılış
  veya süre dolması sunumu kapatır ve sahip olduğu overlay'leri siler.
- **Diyalog durum makinesi (V11, `src/dialog.rs`):** `DialogTable` doğrulanmış satır
  tablosudur; `DialogTable::from_records(native, uw_lines, edits)` `uw_core::Lowered`
  kayıtlarını birleştirir (`talk`/`reply` satırları durumun Native satırlarının önüne girer,
  `override dialog.<state>[n]` düzenlemeleri Native satıra uygulanır; satır kimlikleri
  `uw:<durum>:<k>` / `native:<durum>[<n>]`). `DialogMachine::new(&mut vm, &table)` gerçek bir
  `Vm` üzerinde koşar: `start(durum)` satırların koşul bloklarını gerçekten çalıştırır (ilk
  eşleşen NPC satırı seçilir, eşleşen oyuncu satırları seçenek olur), `advance()` seçilen NPC
  satırının sonuç bloğunu çalıştırıp hedef duruma geçer, `select(line_id)` oyuncu seçeneğini
  seçer; `run_until_input()` oyuncu seçimi ya da bitişe kadar NPC satırlarını ilerletir.
  `DialogPhase` (`NotStarted` / `NpcLine` / `Choosing` / `Ended`) ve `DialogEnd`
  (`CloseWindow` / `NoMatchingLine` / `Failed`) geçişleri açıktır; geçersiz durum/satır/seçenek
  kimlikleri `DialogError`, koşul-sonuç hatası `DialogError::Vm(SimError)` döner. Makinenin
  kendi adım bütçesi (`DEFAULT_DIALOG_STEP_LIMIT`, 10.000 koşul/sonuç bloğu) NPC döngülerini
  keser. Kitin yazmadığı iki kural **tahmin**dir: tarama ilk eşleşen NPC satırında durur
  (sonraki satırların koşul blokları çalışmaz); adım bütçesi bu amaçla eklenmiştir.
- **Sunum köprüsü (V11, `src/bridge.rs`):** `PresentationRecord` `uw_core::Presentation`'ın
  işlem-tarafı aynasıdır (host `to_sim_ops` ile çevirir). `Vm::load_presentations(&[record])`
  her sunumun `prsnt_<ad>` kimliğini çözer ve bağlar, `on_load`/`on_run` ile
  `ti_on_presentation_event_state_change` / `_mouse_enter_leave` / `_mouse_press`
  gövdelerini `PresentationTriggers` olarak kaydeder ve ad/bayrak/mesh bilgisini
  `Vm::presentation_infos`'a yazar (`Vm::presentation_info`, `current_presentation_info`,
  `presentation_id`). Yükleme ya tümü ya hiçtir: boş/geçersiz ad, bilinmeyen/çift tetik,
  çift ad ya da kimlik çakışması `PresentationLoadError` döner ve `Vm`'i değiştirmez.
  Tetik parametreleri her çağrıda temizlenir; kullanılmayan parametreler 0 okunur
  (`store_trigger_param_1`, `_2`, `_3`, 1 tabanlı `store_trigger_param`; `_2`/`_3` V09'da
  işlem, tetik parametresi bağı V11 testlerindedir). `tests/common/bridge.rs` gerçek derleyici
  çıktısını bu API ile otomatik yükler.
- **Arayüz yerleşim modeli (U07, `src/ui.rs`):** `uw_sim::ui` her overlay için görünen
  dikdörtgeni hesaplar (`Rect`, ekran birimi: x 0..1, y 0..0.75 tabandan yukarı). Ölçüler
  `crates/uw_core/std/ui.uw` sabitlerinden `tools/gen_editor_assets.py` ile üretilen
  `data/ui_calibration.json`'dan gelir (`Calibration::embedded`; `dx`, `w1`, `h1`, ekran
  sınırları, `text_color`). Model motorun tür başına sola kaymasını (`ui_dx_*`) görünen
  sol kenardan düşer, `game_button`/`in_game_button` boyutunu doğal bırakır, `number_box` ve
  `listbox` için `size`/`color`/`alpha` etkisizliğini uygular, konteyner çocuklarını konteyner
  kökenine göre yerleştirir. Salt metin türlerinde (`text`, `button`) renk yazılmadıysa motor
  varsayılanı siyah `#000000` sayılır; `mesh` (beyaz düzlem) renklenene dek beyazdır ve
  `listbox` siyah kutusu bilinir. `layout_overlays(&Calibration, overlays)` → `ScreenLayout`:
  `overlays` (her parça için `rect`, etkin renk/ölçek, zemin ve `on_dark_background`),
  `offscreen` (hangi kenarlar), `overlaps` (üst üste binen içerik parçaları; panel/mesh katmanı
  ve katı içerme sayılmaz), `black_on_dark` (koyu zeminde kalan siyah salt yazı). Metin
  genişliği/yüksekliği ve ölçü sabiti olmayan tür boyları koddaki `estimate` yorumlu sabitlerdir;
  `uw sim --ui <proje>` bu raporu her ekran için NDJSON olarak basar.
- **Zaman:** görev saatleri `advance_mission_ms` / `store_mission_timer_*`; oyun saati
  `advance_game_hours` / `store_current_hours` / `store_time_of_day` / `store_current_day`.
- **V09 kayıt durumu (`Vm::v09`):** ekran/UI-girdi (ekran geçişi, tuş/fare kümeleri, yüz kodu
  alanları, ayrıntı panelleri), oyuncu/profil, takım/sunucu/çok oyunculu mesaj kuyruğu,
  seçenekler, konum/zaman, ses, grafik/shader/parçacık, prop deform, doğuş/savaş, karşılaşma/not/
  başarım ve ekonomi yardımcıları host-verisi veya birebir kayıt olarak tutulur; çizim, ses,
  ağ, fizik ve AI yürütülmez. V09 testleri `tests/v09_ops.rs`'tedir.
- **Testler (`tests/`):** işlem başına `ops.rs`, uç durumlar `edges.rs`, derleyici şekilleri
  `scenarios.rs`, sınıf envanteri `coverage_classes.rs`, parti/görev `party_quest.rs`, tohum
  `seed.rs`, metin pencereleri `text_windows.rs`, akış şekilleri `flow_run.rs`, `flow_basic.rs`,
  `flow_copies.rs`, gerçek kaynaktan akışlar `bridge_flows.rs`, kayıt yükleme `flow_load.rs`,
  örnek çıktıları `c8_and_farewell.rs`, `c_ui_experiment.rs`, adım sayacı
  `tick_counter_sal_e06.rs`, diyalog makinesi `dialog_machine.rs`, sunum köprüsü
  `presentation_bridge.rs`. Tekrarlanan `Arg`/`Op` kurulum yardımcıları `tests/common/mod.rs`,
  gerçek derleyici köprüsü `tests/common/bridge.rs`'tedir.
- **Akışlar (D7):** akışların durum makinesi `uw_core/src/lower/flow.rs` ve `flow_plan.rs`'te
  üretilir; çıktı sıradan işlemlerdir (globaller, `__state`/`__due`/`__gen`, tutamaç aritmetiği,
  `try_begin` dalları). İki test çizgisi vardır:
  - **Gerçek kaynak köprüsü (`tests/common/bridge.rs`):** `uw_sim`'in dev-dependency'si olarak
    `uw_core` + `uw_atlas` kullanılır (normal bağımlılık değil; `uw_core`'un `uw_sim` dev-dep'i
    ile Cargo'nun izin verdiği test-yönü çemberi, `Cargo.lock`'ta `uw_sim` altında kayıtlı).
    `compile` /
    `compile_fresh` `.uw` kaynağını gerçek `uw_core::lower` ile indirir, `flows.lock`'u
    `FlowsLock::grow` ile büyütür; `Build::vm()` script'leri, `script_prepends/appends` ve
    script `overrides`'larını yükler, `game_start` eklerini (global başlatıcıları) koşar.
    `FlowSpec` listesi `Build::specs()` / `flow_specs()` ile indirilmiş meta + büyümüş kilitten
    okunur. İndirilen bir işlem `uw_sim::supported_ops()` dışındaysa VM hiç kurulmaz:
    `BridgeError::UnsupportedOp { script, op }` hangi script'te hangi işlemin eksik olduğunu
    söyler. (Tetik/menü gövdeleri `Lowered`'da kalır; testler `uw_mission_frame` /
    `uw_flow_step` gibi üretilmiş dispatcher script'lerini çağırır.)
  - **Elle yazılan işlem listeleri (`tests/flow_*.rs`):** `uw_core`'suz hızlı şekil testleri
    `lower/flow.rs` ve altın çıktılardan birebir yazılır.
  Test edilenler:
  - `flow_run.rs`: görev-bağlı akışın `$uw_in_mission` koruması, görev sonrası ilk harita
    adımında `uw_flow_map` iptali, haritada aralık-0 tetikle oyun-saati (`wait 1 day`) akışı.
  - `flow_basic.rs`: tek kopya `wait 1 hour` oyun-saati akışı; vadesi gelince devam; `cancel`
    sonrası devamın çalışmaması; eski kuşak tutamacıyla `cancel`in yeni koşuya zararsızlığı.
  - `flow_copies.rs`: `max 2` akışın üç kez başlatılması (yalnız iki kopya, üçüncü `none`),
    kopya başına tutamaçla tek kopyanın iptali, satır yeniden kullanılınca kopyanın `gen`inin
    artması ve eski tutamacın yeni koşuyu görmemesi.
  - `bridge_flows.rs`: altın `on_max_two_wait` (`on done(q) max 2` üç emit → iki kopya, üçüncü
    düşer, saat gelince ikisi de 9 ekler), `max 3` on dinleyicisi (dört emit → üç kopya),
    altın `wait_event_when` (`when q == 3` süzgeci, `emit`in değeri sadece bekletmesi, sonraki
    adımda devam), beklemede iken ikinci emit'in düşmesi ve `screen.map()` gibi simüle
    edilmeyen bir işlemde `BridgeError::UnsupportedOp`'un script + işlem adını vermesi.
- **Kayıt yükleme simülasyonu (`src/load.rs`, `tests/flow_load.rs`):** `flows.lock` kuşağı ile
  kaydedilmiş akış kopyalarının yüklemede ne olacağını modeller:
  - `FlowSpec` bir akışın `fid`, `generation` (kilidin `gen`i), `copies` ve global öneki
    (`prefix`, `$uw_<module>_<flow>`) bilgisidir.
  - `Vm::save_flows(&specs)` global tabloyu, `current_hours`/`time_of_day` saatini ve kaydeden
    build'in `FlowSpec` listesini `FlowSave`'e alır. (Slot/ekran/parti/RNG bu anlık görüntünün
    dışındadır.)
  - `Vm::load_flows(&save, &current)` önce global tablo + oyun saatini geri yükler; sonra
    kayıtlı her akışı `fid` ile eşler. Aynı ad/önek, aynı `gen` ve aynı `copies`: kopyalar
    sürer (gövde değişikliği `gen`i artırmadığı için yeni gövdeyle devam eder); `gen` farklı:
    tüm kayıtlı kopyaların `__state` globali `0` yapılır, sıfır olmayanlar
    `LoadReport::cancelled` içinde `CancelReason::StaleGeneration { saved_gen, current_gen }`
    ile raporlanır (durum yapısı değişikliği); `copies` farklı: `CopiesChanged`; akış yok/
    `retired`: `Removed`. Sürdürülen sıfır olmayan kopyalar `LoadReport::continued`'da
    `ContinuedCopy { copy, state, generation, .. }` olarak döner.
  - `flow_load.rs`: gerçek indirilmiş build'ler ve büyütülmüş gerçek `flows.lock` ile gövde
    değişince `gen` aynı kalıp bekleyen kopyanın yeni gövdeyle sürmesi; durum değişince (`wait`
    eklenmesi) `gen` 1→2 artıp kayıtlı kopyanın iptali ve eski vadenin geçmesinin devamı
    çalıştırmaması, ardından akışın yeni yapıyla yeniden başlatılabilmesi; `max 2` akışta iki
    kayıtlı kopyanın birlikte iptali; silinmiş (`retired`) akışın kopyasının iptali; `FlowSpec`
    state adı tek/çok kopya.

## D7'de eksik kalanlar

- **İki saat matrisinin tamamı:** tek kopya oyun-saati (`hours`/`days`/`weeks`) temel yolları
  ve görev-bağlı `seconds`/harita yolu var; `frame`/`minutes`, yeni oyunun 6-saat başlangıç
  düzeltmesinin tüm kenarları ve akış içinde `wait f()` zincirleri `flow_*.rs`'te eksik.
- **Kuşak iptalinin oyun içi yarısı (D4k-c / `flows.lock`):** Simülatörde yükleme adımı
  (`Vm::save_flows`/`Vm::load_flows`) ve gerçek `flows.lock` `gen` artışıyla iptal testi var;
  ancak derleyicinin oyuna bunu yapacak üretilmiş bir yükleme betiği eklemesi bu paketin
  kapsamı dışıdır (oyun `on load` olayı sunmaz). `load_flows` beklenen oyun davranışını
  modeller; gerçek kayıt dosyası yazma/okuma ve motorun yükleme anı simüle edilmez.
- **Görev bitişi:** `$uw_in_mission` bayrağı ve harita önsözü elle yazılan şekille `flow_run.rs`'te
  var; bunun gerçek indirilmiş programla ve görev içinde başlayıp görev bitince iptal edilen
  çok-kopyalı akışla uçtan uca sınaması eksik.
- **Çok örnek `max N`:** `max 2` ve `max 3` on dinleyicisi köprü testlerinde; `max 2` kopya
  iptali ve kuşak var. `f.count`, `f.cancel_all()`, kopya-başına olay bekleme ve iç içe
  `wait g()` kopya adreslemesi hâlâ test edilmemiş konulardır.
- **`wait olay` + `emit`:** gizli dinleyici, `when` süzgeci, beklemede iken gelen ikinci emit'in
  düşmesi ve olay değerinin adımda devralınması `bridge_flows.rs`'te; çok kopyalı akışta olay
  değerlerinin kopya başına bekletilmesi henüz `uw_sim` testlerinde kapsanmadı.
- **Özellik testi:** rastgele akış zinciri üretip `uw_sim` sonucunu Rust referans uygulamasıyla
  karşılaştıran test henüz yazılmadı.
- **Simüle edilemeyen alanlar:** desteklenmeyen kit işlemleri `UnsupportedOp` ile reddedilir
  (köprüde `BridgeError::UnsupportedOp` script'i ve işlemi adlandırır); gerçek motorun kare
  zamanlaması, kayıt dosyası yazma/okuma, çizim/fizik/harita hareketi ve motor-dışı zamanlayıcılar
  bu sanal makinenin kapsamı dışındadır (bu kalanlar "oyun gerekir" sınıfıdır,
  `tests/coverage_classes.rs` sınır testleriyle sabitlenir).
