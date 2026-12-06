# KNOWLEDGE arşivi: oyun deneyi turları (2026-11-29, sahibi, `alex`)

> `docs/KNOWLEDGE.md`'den 2026-12-06 büyük temizlikte taşındı (sahibi kuralı: silme, arşivle). Kalıcı sonuçlar
> KNOWLEDGE'da "Oyun deneyi turlarının kalıcı sonuçları" bölümünde.

## Oyun deneyi turu — [DENEY 2026-11-29b] (sahibi, `alex`, yeni oyun)

- **Çalıştı (8):** telefon (Numpad 1), not defteri (Numpad 2, kaydet-yükle sürüyor), Excel tablosu (U, kaydet-yükle),
  sıralama (J), envanter penceresi (R), ekran X/Esc (açık ekranda Esc yalnız ekranı kapatır), yeni asker (5 River Guard,
  yükseltince Swadia milisine), kamp mantığı (gece sayısı, 8 saat dinlenme).
- **Kısmen (4):** kamp görseli (harita simgesi kampa dönmedi) · sinematik (kamera çalıştı; yazı çıkmadı; tekrar basınca baştan
  başlıyor; oyuncu kamerada hareket edebiliyor) · konuşma kutusu (`game_party_window` tableau'su yüz yerine tüm gövde, konum
  kaymış; düğmeler çalışıyor) · dost selamı (koşul doğru, ama metin Native'in evlilik/ziyafet satırı) · hesap makinesi
  (çalışıyor, görünüş kötü, ara sıra takılıyor).
- **Çalışmadı (1):** ağaç kesme (ağaç devrik doğuyor, can çubuğu yok).
- **Başlangıç:** stat/ad ekranı ve yüz editörü yine çıkıyor; ad ve yüz sonra `const` değerleriyle eziliyor; C ekranında ad
  değiştirilebiliyor. Yorumlar ve hipotezler: ROADMAP A8.1–A8.7.

## Oyun deneyi turu — [DENEY 2026-11-29e] (sahibi, `alex` 73d563b, 4. tur; sayfa `docs/arsiv/checkup-2026-11.md` sonu)
- **HUD yazısı görünüyor [DENEY]:** "Chapter I" bildirimsel HUD `ui.text` olarak (renk `16777215`, `visible = playing == 1`) çıktı ve
  çekim bitince kayboldu. Aynı metin modcu ekranında (`screen`, renksiz) üç turdur çıkmıyordu: fark ekran yolunda (renk/sunum).
- **Gizlilik durum yazısı [DENEY]:** dört `ui.text` + `visible` çalışıyor; şehirde HIDDEN, savaşta EXPOSED, saklanınca SEARCHING.
- **Vuruş mesajı [DENEY]:** `trigger.param_2` hasarı veriyor; son vuruşta can eksiye iniyor (motor eksi değeri tutuyor), ağaç devriliyor.
- **Portre:** `troop_note_mesh` boyutu 0.35'te de çok küçük; iki satıra bölünen yazı panelin içinde (`^` satır sonu çalışıyor).
- **Kamp:** "Rests taken" sayacı doğru, ama etkileşimli dinlenme `$auto_menu` varken 8 saat dolmadan (~1 saatte) menüye döndü.
  Native aynı çifti kullanır (`module_game_menus.py:8138-8139` `rest_for_hours_interactive` + `$auto_menu`); tetik her karede
  `map_free` ile bakar (`module_simple_triggers.py:99-128`). Erken dönüşün nedeni bilinmiyor.
- **Sinematik:** HUD (HIDDEN, stamina çubuğu) çekim boyunca ekranda kaldı; Alt ile stamina azaldı (oyuncu donuk ama girdi sürüyor).

## Oyun deneyi turu — [DENEY 2026-11-29d] (sahibi, `alex` 663c2fd, 3. tur; sayfa `docs/arsiv/checkup-2026-11.md` sonu)
- **Esc [DENEY, 3 ekran]:** Praven sokağında telefon, hesap makinesi, Excel açıkken Esc: önce oyunun duraklatma menüsü açılır,
  ardından ekran kapanır; sahibi "eskiden de öyleydi" dedi. Yani tek oyunculu görevde `ti_escape_pressed` tetiği motorun
  duraklatma menüsünü **engellemiyor** (önceki [HİPOTEZ] çürüdü); tetik yine çalışıyor (ekran kapanıyor). Gerileme değil.
- **`ti_on_scene_prop_hit` sırası [DENEY]:** tetik hasar düşülmeden çalışır: ilk vuruşta `scene_prop_get_hit_points` hâlâ 300
  verdi, sonraki vuruşlarda azaldı. Hasar 2. tetik parametresindedir (`header_triggers.py:44-48`).
- **Doğurulan yıkılabilir nesne [DENEY]:** `spawn_scene_prop` ile doğan `sokf_moveable|sokf_destructible` nesnede init tetiği
  çalışır ve can kurulur ("Tree ready: 300"); vuruşlar algılanır. Ağaç (`bo_tree_a01`) yalnız belli açılardan vuruş alıyor,
  kitin `dummy_a` hedefi her yönden alıyor (çarpışma gövdesi farkı). `tree_a01` yana devrilince kesik tabanı açık (mesh altı kapalı değil).
- **`agent_set_no_dynamics` [DENEY]:** `1` oyuncuyu yerinde tutar (yürüme hareketi yapar, ilerlemez), `0` geri verir.
- **Kamp:** `$auto_menu` ile dinlenme durunca menü geri geliyor; menüden yeniden dinlenince parti tıklanan yere biraz yürüyüp
  duruyor (neden bilinmiyor). Sahibinin asıl istediği: yoldaşlarla gezilebilen bir kamp sahnesi (yeni sınav).
- **Diğer:** atta koşma/stamina artık yok; yayada sürüyor · şehirde gizlilik uyarısı çıkmıyor; savaşta düşman görünce çıkıyor,
  ama Native yapay zekâsı oyuncuyu uyarıdan çok önce fark edip ok atıyor (bizim görüş modelimiz motorun AI algısından ayrı) ·
  portre 0.20 boyutta çok küçük, konuşma yazısı panelden taşıyor · ekrandaki "Chapter I" yazısı yine çıkmadı.

## Oyun deneyi turu — [DENEY 2026-11-29c] (sahibi, `alex` 444e0b4, yeni oyun; sayfa `docs/arsiv/checkup-2026-11.md` sonu)
- **Çalıştı:** kamp simgesi dinlenirken kampa döner, bitince normale döner · dik ağaç doğar · sinematik kamerası ve
  "oynarken tuş yok sayılır" · portre artık yüz/omuz · bayraklar düz ve eğimli yerde toprağa oturur, yarış/sıralama sürüyor ·
  dost selamı: "my friend" → tık → "Anything else?", evlilik/ziyafet cümlesi gelmedi; düşük ilişkide Native selamı ·
  kamp dinlenmesi, telefon, hesap makinesi açılıyor · yeni oyun hatasız açılıyor.
- **Çalışmadı:** dinlenme haritaya tıklanınca durur ve kamp menüsü geri gelmez ("Break camp" denemez) · ağaçta can çubuğu yok,
  elle/kılıçla vurulamıyor · `agent.no_dynamics = 0` sinematik sırasında oyuncuyu dondurmadı, `= 1` sonrasında oyuncuyu
  "yerinde yürür" hâle getirdi (kit başlık yorumu ters: `header_operations.py:835` "0 = turn dynamics off"; Native düğün
  sahnesi kişiyi `1` ile sabitler, `module_mission_templates.py:4450`) · "Chapter I" yazısı yine yok · portre yazıların
  üstüne, sağa taşıyor · 10.000 altınla da "Build a mill" yok · hesap makinesi açıkken Esc duraklatma menüsünü açtı.
- **Yeni gözlem:** at üstünde Alt basılıyken stamina azalıyor (sprint at kontrolü yapmıyor).
- **Denenmedi:** gizlilik (sahibi: deneme çok katmanlı; şehirde uyarı artık sürekli çıkmıyor).
- **Native kamp akışı [KİT]:** çadır/nesne kurulmaz; kamp = kamp simgesiyle bekleme (`module_game_menus.py:3016-3032`,
  `rest_for_hours_interactive 24*365`). Haritaya tıklayınca dinlenme biter; basit tetik `$auto_menu ≥ 1` ise o menüyü açar,
  yoksa `$g_camp_mode` ile simgeyi normale döndürür (`module_simple_triggers.py:122-140`).

## Oyun deneyi 5. tur — [DENEY 2026-11-29f] (sahibi, alex, K-RENK/K-SİMGE düzeltmesinden sonra)

- 7 denemenin hepsi çalıştı: ekran arka plan renkleri yazılan renkte (K-RENK oyunda düzeldi); partiye `map_icon.town`
  atanınca haritada şehir simgesi görünüyor (K-SİMGE oyunda düzeldi); sinematikte HUD temiz, gizlilik yazısı sırası, ağaç
  mesajı, eski sinematik yazı yolu çalışıyor. Kalan: konuşma kutusunda yüz biraz küçük (sınav kodu, mikro).
