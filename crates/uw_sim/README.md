# `uw_sim` — oyunsuz Module System işlem yürütücüsü

`uw_sim`, derleyicinin ürettiği Module System işlem listelerini (`(assign, …)`, `(try_begin, …)`,
`(call_script, …)` …) Mount & Blade: Warband'ı açmadan yürüten bağımlılıksız bir sanal makinedir
(`Vm`). Bilinmeyen işlem sessizce geçmez: `SimError::UnsupportedOp` döner. Host'un bağlamadığı
sembolik adlar da `Vm::unbound_names` içinde görünür.

## Bugünkü kapsam

- **İşlem sınıfları:** `supported_ops()` / `op_classes()` / `sim_only_ops()` tek kaynaktır;
  `uw sim --list` bunları JSON basar. Sınıflar: aritmetik, denetim akışı ve betikler, koşullar,
  slotlar (6 uzay), metinler, konumlar, parti harita-AI'si, parti kadrosu, fraksiyonlar/teçhizat,
  görev yaşam döngüsü, menü/ekran, zaman/mesajlar, karakter, overlay, tableau ve sahne nesneleri.
  `str_store_result_string` yalnız simülatöre özgü tek işlemdir (kit karşılığı yoktur).
- **Durum:** globaller, `reg0..reg127`, frame-yerel `:yereller`, 128 metin/konum yazmacı, slotlar,
  sabit noktalı aritmetik, konumlar (µm cinsinden kayıpsız), tohumlanabilir belirlenimci RNG,
  ajan/parti listeleri, `Seed` ile host verilen kahraman/görev/konum/AI/kadro/altın gerçeği.
- **Kayıt tutan (recorded) alanlar:** menü/ekran geçişleri, görev ekranı, sunum/overlay çağrıları,
  tableau çağrıları, sahne nesnesi durumu, parti AI'si. Simülatör bunları **kaydeder**; çizim,
  fizik, parti hareketi veya zamanla animasyon simüle etmez.
- **Zaman:** görev saatleri `advance_mission_ms` / `store_mission_timer_*`; oyun saati
  `advance_game_hours` / `store_current_hours` / `store_time_of_day` / `store_current_day`.
- **Testler (`tests/`):** işlem başına `ops.rs`, uç durumlar `edges.rs`, derleyici şekilleri
  `scenarios.rs`, sınıf envanteri `coverage_classes.rs`, parti/görev `party_quest.rs`, tohum
  `seed.rs`, metin pencereleri `text_windows.rs`, akış şekilleri `flow_run.rs`, `flow_basic.rs`,
  `flow_copies.rs`, örnek çıktıları `c8_and_farewell.rs`, `c_ui_experiment.rs`, adım sayacı
  `tick_counter_sal_e06.rs`. Tekrarlanan `Arg`/`Op` kurulum yardımcıları `tests/common/mod.rs`'tedir.
- **Akışlar (D7):** akışların durum makinesi `uw_core/src/lower/flow.rs` ve `flow_plan.rs`'te
  üretilir; çıktı sıradan işlemlerdir (globaller, `__state`/`__due`/`__gen`, tutamaç aritmetiği,
  `try_begin` dalları). `uw_sim` yüksek seviyeli akış API'si sunmaz ve `.uw` derlemez; `uw_core`
  zaten `uw_sim`'e dev-dependency olduğu için ters yönde bağımlılık döngü olur. Bu yüzden
  `tests/flow_*.rs` işlem listelerini `lower/flow.rs` ve altın çıktılardaki şekillerden birebir
  yazar (mevcut `tests/flow_run.rs` çizgisi). Test edilenler:
  - `flow_run.rs`: görev-bağlı akışın `$uw_in_mission` koruması, görev sonrası ilk harita
    adımında `uw_flow_map` iptali, haritada aralık-0 tetikle oyun-saati (`wait 1 day`) akışı.
  - `flow_basic.rs`: tek kopya `wait 1 hour` oyun-saati akışı; vadesi gelince devam; `cancel`
    sonrası devamın çalışmaması; eski kuşak tutamacıyla `cancel`in yeni koşuya zararsızlığı.
  - `flow_copies.rs`: `max 2` akışın üç kez başlatılması (yalnız iki kopya, üçüncü `none`),
    kopya başına tutamaçla tek kopyanın iptali, satır yeniden kullanılınca kopyanın `gen`inin
    artması ve eski tutamacın yeni koşuyu görmemesi.

## D7'de eksik kalanlar

- **Gerçek `.uw` → `uw_core` indirme → `uw_sim` uçtan uca akış testi:** `uw_sim` `uw_core`'u
  import edemez (döngü); akış testleri indirilmiş şekilleri elle yazar. Derleyici tarafındaki
  `crates/uw_core/tests/flow_run.rs` kendi küçük `Machine`'ini kullanır, `sim_core.rs` ise
  `Lowered`'ı `Vm`'e aktarır. Akış programlarının gerçek `Lowered` çıktısıyla `uw_sim`'de
  koşulduğu bir köprü testi `uw_core/tests` tarafında eklenmelidir (bu paketin sınırı dışında).
- **İki saat matrisinin tamamı:** tek kopya oyun-saati (`hours`/`days`/`weeks`) temel yolları
  ve görev-bağlı `seconds`/harita yolu var; `frame`/`minutes`, yeni oyunun 6-saat başlangıç
  düzeltmesinin tüm kenarları ve akış içinde `wait f()` zincirleri `flow_*.rs`'te eksik.
- **Kuşak iptalinin derleme-zamanı yarısı (D4k-c / `flows.lock`):** `flows_lock.rs`'teki `gen`
  parmak izi artışı ve "states changed → saved copies cancelled on load" raporu `uw_core`'da
  test edilir. Yükleme anında eski `flows.lock` kuşağındaki kayıtlı kopyayı iptal eden üretilmiş
  kod henüz yoktur ve `uw_sim`'in kayıt yükleme modeli de yoktur; simülatörde test edilen kuşak
  davranışı çalışma-zamanı kopya `gen`i ve bayat tutamaç davranışıdır.
- **Görev bitişi:** `$uw_in_mission` bayrağı ve harita önsözü elle yazılan şekille `flow_run.rs`'te
  var; bunun gerçek indirilmiş programla ve görev içinde başlayıp görev bitince iptal edilen
  çok-kopyalı akışla uçtan uca sınaması eksik.
- **Çok örnek `max N`:** `max 2` için temel başlatma, üçüncü `none`, kopya iptali ve kuşak var.
  Genel `N` (3+ kopya), `f.count`, `f.cancel_all()`, kopya-başına olay bekleme ve iç içe
  `wait g()` kopya adreslemesi `flow_*.rs`'te henüz yok.
- **`wait olay` + `emit`:** gizli dinleyici, `when` süzgeci, meşgulken gelen olayın düşmesi
  ("busy → none") ve olay değerlerinin kopya başına bekletilmesi `uw_sim/tests/flow_*.rs`'te
  kapsanmadı (derleyici tarafı `uw_core/tests/flows.rs` / `flow_run.rs`'te sınanıyor).
- **Özellik testi:** rastgele akış zinciri üretip `uw_sim` sonucunu Rust referans uygulamasıyla
  karşılaştıran test henüz yazılmadı.
- **Simüle edilemeyen alanlar:** desteklenmeyen kit işlemleri `UnsupportedOp` ile reddedilir;
  gerçek motorun kare zamanlaması, kayıt dosyası yazma/okuma, çizim/fizik/harita hareketi ve
  motor-dışı zamanlayıcılar bu sanal makinenin kapsamı dışındadır (bu kalanlar "oyun gerekir"
  sınıfıdır, `tests/coverage_classes.rs` sınır testleriyle sabitlenir).
