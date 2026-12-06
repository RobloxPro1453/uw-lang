# Motor sınırı yolları: "yapılamaz" denenlerin arka kapıları

2026-12-06 taraması. Soru: proje şimdiye kadar neye "motor sınırı / yapılamaz" dedi ve Warband'ın büyük modcuları
(Wukong, CS 1.6, LoL, görsel roman modları; hepsi yalnız Module System) olsa bunu nasıl yaparlardı? Kural: ön kapı
kapalıysa arka kapı, çatı, tünel. "Motor sınırı" ancak dolambaçlı her yol (en az 3) denenip kanıtlanınca yazılır
(`.evrim/otonom/KARARNAMELER.md`).

Etiketler: **[KİT]** `Module_system 1.171/` dosya:satır · **[DERLEM]** `warband-opensource-mods/mods/` dosya:satır ·
**[ÇIKARIM]** akıl yürütme, oyunda kanıtlanmadı. Light & Darkness'in **kaynak kodu bu makinede yok**; yalnız oynanış
araştırması var (`ornek mod mekanik arastirmasi (stres testi)/light-and-darkness-report/`). L&D'nin bu mekanikleri
oynanışta gösterdiği [DERLEM değil, rapor] bilgisi, "MS ile yapılabiliyor" demenin en güçlü kanıtıdır.

## 1. Bulunan "sınır" iddiaları ve hüküm

Hüküm: **yol var** (dolambaçlı yol yazıldı) · **deney** (yol var ama oyunda kanıt gerek) · **gerçek sınır** (doğrudan
yol yok; yalnız taklit).

| # | Nerede | İddia | Hüküm | Arka kapı (işlem sırası) |
|---|---|---|---|---|
| 1 | `docs/meclis/v2/STRES_LND.md` 3.1 | Haritada parti gizliliği yok | **yol var** | Gizlilik = "düşman görmüyor", görünmezlik değil. Her kare (`simple_trigger` aralık 0, [KİT] Native kullanıyor, E2/3-motor G4) yakın düşman partilerine `party_set_ai_behavior` (`header_operations.py:685`) ile kaçış/hold; `party_set_bandit_attraction` 0 (`:690`); gerekirse ana partiyi geçici tarafsız fraksiyona (`party_set_faction`); `party_set_flags pf_no_label` (`header_parties.py:26`, [DERLEM] `01-anno-domini-1257/module_parties.py:999`) ile ad gizli; `party_set_icon` (`:729`) ile soluk/küçük ikon. Bulunma şansı = mesafe × keşif becerisi, modcu kodu. L&D oynanışta bunu yapıyor (rapor `mekanik-03.md:7-11`). |
| 2 | STRES_LND 11.4 | Haritada görünmez-ama-aktif yok | **yol var** | #1 ile aynı. `disable_party` (`:529`) gerekmez. |
| 3 | STRES_LND 9.5 | Görevde gerçek AI görünmezliği yok | **yol var** | `agent_set_visibility 0` (`:1131`, yalnız görsel) + düşmanın hedef alması için `agent_set_team` (`:848`) ile oyuncuyu geçici tarafsız takıma al ya da düşmanlara `agent_ai_set_aggressiveness` (`:821`) düşük; fark edilme anında takımı geri ver (`agent_force_rethink`, `:799`). "Hidden/Attention/Exposed" = slot + `ti_on_agent_hit`. [ÇIKARIM] takım değişiminin AI'yı bırakması deney 6. |
| 4 | STRES_LND 4.9, `kit-meta/anlam/s1/bolum-1-4.md:330` | Yavaş çekim yalnız hile kipinde | **gerçek sınır (zaman), yol var (görüntü)** | `mission_set_time_speed` hile kipine bağlı ([KİT] `header_operations.py:1052-1053`; [DERLEM] `06-the-last-days/.../module_mission_templates_form_v5.py:1112` yorum satırında, kullanılmamış). Taklit: bütün ajanlara `agent_set_speed_modifier` 20–40 (`:1128`, 0–1000), atlara `agent_set_horse_speed_factor` (`:801`), ekran tonu `mission_cam_animate_to_screen_color` (`:1057`), elle kamera `mission_cam_set_mode` (`:1049`); süre bitince 100'e dön. Oklar hızlı kalır ([ÇIKARIM]); deney 5. |
| 5 | STRES_LND M4 / 6.1 | `imod_*` sabit küme | **gerçek sınır (küme), yol var (etki)** | Değiştirici listesi motorda sabit; ama kristal etkisi değiştiriciye bağlı olmak zorunda değil: (a) her birleşim için ayrı `new item` kopyası (sayı sınırlıysa), (b) eşyanın envanter yuvasına `troop_set_inventory_slot_modifier` (`:630`) + ek gücü `item slot`'ta tut, savaşta `agent_set_damage_modifier` (`:1126`) ile uygula. |
| 6 | STRES_LND 6.10, 11.10 | 3B/doku/ses dosyası MS dışı | **sınır değil, araç işi** | Motor bu dosyaları okur; MS yalnız üretmez. BRF/DDS/OGG dışarıda yapılır, mod klasörüne kopyalanır (`uw build` kopyalama işi, ROADMAP J). |
| 7 | STRES_LND 7.1 | `map.txt` arazisi MS dışı | **sınır değil, araç işi** | Harita düzenleyiciyle üretilip modla dağıtılır; partiler/ikonlar MS'te. |
| 8 | STRES_LND 2.15 | Deniz geçişi "taklit" | **yol var** | Motorun gemi desteği var: `pf_is_ship` ([KİT] `header_parties.py:15`), `ai_bhvr_travel_to_ship` (`:62`), harita ikonları `ship`/`ship_on_land` (`module_map_icons.py:54-55`). [ÇIKARIM] haritada su geçişi bu bayrak + ikonla; deney gerekir. |
| 9 | `docs/bilgi/baslangic-akisi.md:34`, `docs/PROGRESS.md:136`, ROADMAP A2 | Karakter yaratma ekranı hiç çıkmasın | **deney** | Bölüm 2. En güçlü aday: Eğitim (Tutorial) kapısı. |
| 10 | ROADMAP A8.3 (c) | Sinematikte oyuncu denetimini kilitleyen işlem yok | **yol var** | Oyuncu ajanına `agent_set_speed_modifier 0` + `agent_set_no_dynamics` ([KİT] `:835`, "cut-scene için"; [DERLEM] `01-anno-domini-1257/module_mission_templates.py:8462,8468`) + `mission_cam_set_mode 1` elle kamera + her kare `omit_key_once` (`:75`) ile saldırı/zıplama tuşları. |
| 11 | ROADMAP "Esc duraklatma menüsü" | Esc motorun menüsünü açıyor | **deney** | `ti_escape_pressed` yalnız görev tetiği ([KİT] `header_triggers.py:22`). Yollar: (a) o anda `prsntf_manual_end_only` (`header_presentations.py:20`) bayraklı bir sunum açık tut, Esc'i sunum yutsun; (b) her kare `key_clicked key_escape` + `omit_key_once key_escape`; (c) Esc'te açılan menüyü değil, kendi sunumunu aç ve menüden geri dön. Deney 4. |
| 12 | `docs/meclis/v2/calisma/E1/08-ui-menu-diyalog.md:30` | Aynı anda iki sunum yok | **gerçek sınır (tek sunum), yol var** | Tek "pencere yöneticisi" sunum: HUD + açılır pencereler aynı sunumun katmanları (`overlay_set_display` ile göster/gizle). Çinli modların tek sunumda tam arayüz kurduğu kalıp. Derleyici işi olabilir: birden çok `ui`'yi tek sunuma birleştirmek. |
| 13 | ROADMAP A4.2 | Köy menüsünde 21+ seçenek sınırı | **yol var** | Sayfalama: "Daha fazla…" seçeneği ikinci menüye `jump_to_menu`; ya da seçenek listesi sunumda (`create_button_overlay`, kaydırmalı kap). |
| 14 | ROADMAP J (ana menü düğmeleri) | Düğme kaldırma/taşıma "önce motor sınırı mı" | **deney** | Ana menü motor ekranı; ama yazılar `languages/*/ui.csv` ile değişir, arka plan dokuyla. Düğme yazısını boş vermek görünmez yapabilir [ÇIKARIM]. Deney 7. |
| 15 | ROADMAP A8 ağaç | Doğurulan nesne vuruş almıyor | **sınır değildi** | 3. turda çözüldü (çarpışma gövdesi). |
| 16 | `E2/5-sahibi.md:237` | Sokakta başlangıç kanıtlı sınır | **sınır değildi** | D4b 1. deneme: Praven sokağında başladı (`baslangic-akisi.md`). |
| 17 | `E2/6-risk.md:178` | Görevde kayıt yok varsayımı | **deney** | Görevden çıkarken durumu slotlara yaz, haritada kaydettir; görev içi "kontrol noktası" = slotlardaki durumdan sahneyi yeniden kur. |
| 18 | `E3/1-sorgu.md:65` | Oyuncu başına veri motor globaliyle olmaz | **yol var** | Slot dizileri (`base + k*W + j`), aynı belgede yazılı. |

Özet: **18 iddia**; **11'i doğrudan yol var / sınır değildi** (1, 2, 3, 6, 7, 8, 10, 13, 15, 16, 18), **3'ü gerçek sınır ama
etki dolambaçla elde edilir** (4, 5, 12), **4'ü deney** (9, 11, 14, 17). Doğrudan, hiçbir yolu olmayan tek iddia yok.

## 2. Derin dalış: karakter yaratma hiç görünmesin

Bilinen ([DENEY], `baslangic-akisi.md`): menü 0'dan kaçmak (harita, sahne, `start_phase_2`) yaratmayı **erteler**; motor
"yaratılmadı" durumunu kendinde tutar ve C'de, ya da ilk `change_screen_return`'de, yaratma kipini + yüz editörünü açar.
Kitte "bitti" bayrağı yok. Demek ki çözüm bayrağı kapatmak değil, **bayrağın hiç doğmadığı kapıdan girmek** ya da
**bayrağın açıldığı pencereye hiç yol bırakmamak**.

| Sıra | Yol | Fikir | Kanıt | Risk |
|---|---|---|---|---|
| **1** | **Eğitim (Tutorial) kapısı** | Ana menünün "Eğitim" düğmesi yeni oyunu yaratma zinciri **olmadan** açar: motor `game_quick_start`'ı çağırır ("tutorial, multiplayer and custom battle modes", [KİT] `module_scripts.py:987-993`) ve `tutorial` menüsüne girer ([KİT] `module_game_menus.py:320-327`, `mnf_disable_all_keys`). Bu menünün gövdesini UW'nin "oyun başlangıcı" yap: `game_start` işini burada yap, `change_screen_map`. Düğme yazısı `ui.csv` ile "Oyuna Başla" olur; "Yeni Oyun" yazısı boşaltılır/"—" yapılır. | Giriş [KİT]; haritanın, kaydın ve C'nin bu kipte çalışması [ÇIKARIM] | Eğitim kipinde kayıt kapalı olabilir; `$g_tutorial_entered` dönüşte `change_screen_quit` yapıyor (`:325-326`), bunu kaldırmak gerek. |
| 2 | `set_player_troop` ile hazır birliğe geçmek | `game_start`/menü 0'da tam kurulmuş `trp_hero` (ad, yüz anahtarı, statlar, eşya) yaz; `set_player_troop trp_hero` ([KİT] `header_operations.py:55`; kitte hızlı savaşta `module_scripts.py:2274`) + `change_screen_map`. Yaratma durumu `trp_player`'a bağlıysa yeni birlik onu taşımaz. | [ÇIKARIM]; A2.2 | Durum oyuna bağlıysa C yine yaratma kipinde açılır (bu kez hazır birlik için). |
| 3 | C'yi ve karakter düğmesini hiç ulaşılmaz kılmak | Oyun haritaya hiç düşmez: bütün oyun menü + görev + sunumdan oluşur (görsel roman / Çin modu kalıbı). Her menü `mnf_disable_all_keys` ([KİT] `header_game_menus.py:17`, `start_game_0` zaten böyle `:39`); "harita" kendi sunumumuz. Karakter ekranı kendi sunumumuz (statları `troop_raise_*` ile yazar). Motorun yaratma kipi hiç tetiklenmez çünkü ona giden C/düğme yok. | [KİT] bayrak; motorun menüde ekran düğmesi göstermediği [ÇIKARIM] | Dünya haritasından vazgeçmek; ilk `change_screen_return` asla kullanılmamalı. |
| 4 | Haritada C'yi yakalamak | Harita `simple_trigger` aralık 0 içinde `key_clicked key_c` → `omit_key_once key_c` ([KİT] `:71,75`; [DERLEM] `01-anno-domini-1257/module_presentations.py:6142` yalnız sunumda) → kendi karakter sunumumuzu aç. | [ÇIKARIM]: `omit_key_once` haritada ve tetik sırasında motordan önce mi çalışır, bilinmiyor | Ekrandaki "Karakter" düğmesi fareyle tıklanırsa kaçak; kısmi çözüm. |
| 5 | Kayıtla dağıtılan "başlamış oyun" | Modcu oyunu bir kez yaratıp haritada kaydeder; kayıt dosyası modla dağıtılır, oyuncu "Yükle"den başlar. Yaratma kayıtta "bitti" sayılıyorsa ([ÇIKARIM]; baslangic-akisi deney 5 bunu sınar) ekran hiç gelmez. Ad/yüz yüklemenin ilk karesinde kodla verilir. | [ÇIKARIM] | Kayıt modun her derlemesinde uyumsuzlaşabilir; dağıtım kirli. Son çare. |
| 6 | Yaratmayı bir kez, görünmeden bitirtmek | Menü 0'da hemen `change_screen_return`; motorun yaratma ekranı açılırken üstüne siyah ekran rengi (`mission_cam_set_screen_color`) mümkün değil (görev dışı). | [ÇIKARIM]: harita dışı ekranlara sunum/renk bindirilemez | Büyük olasılıkla olmaz; listede dürüstlük için. |

**Sıralama:** 1 (tek düğme, tek menü gövdesi, kanıtı en ucuz) → 2 (A2.2 zaten planlı) → 3 (her durumda çalışır, ama
haritasız oyun demek) → 4 → 5 → 6.

## 3. Oyun deneyleri (sahibi için, tek adım, görülecek sonuç)

1. **Eğitim kapısı (yol 1).** UW programı: `override menu tutorial` gövdesi = ad/yüz/stat/eşya ver + parti Praven yanında +
   `change_screen_map`. Oyunda: ana menü → **Eğitim**. Bak: (a) harita açılıyor mu, (b) **C** normal karakter ekranı mı
   (statlar düzenlenemez), (c) **Ctrl+S** / kamp menüsünden kayıt çalışıyor mu, (d) kaydı yükleyince her şey yerinde mi.
   Dördü de evetse karakter yaratma tamamen ortadan kalkar.
2. **`set_player_troop` (yol 2).** `game_start`'ta `trp_hero` kur, menü 0 gövdesi `set_player_troop trp_hero` +
   `change_screen_map`. Haritada **C**'ye bas: yaratma kipi (statlar değişebilir) mi normal mi?
3. **Kayıt ve yaratma durumu (yol 5 ön koşulu).** Menü 0 `change_screen_map` ile haritaya in, kaydet, çık, yükle, **C**.
   Yaratma kipi hâlâ geliyorsa durum kayda yazılıyor.
4. **Esc (madde 11).** Görevde bir tuşla `prsntf_manual_end_only` sunum aç; **Esc**'e bas: duraklatma menüsü geliyor mu?
   Sonra sunumsuz, her karede `omit_key_once key_escape` ile tekrar dene.
5. **Yavaş çekim taklidi (madde 4).** Bir tuşla bütün ajanlara hız 30, atlara 30, ekran hafif mavi; 3 sn sonra 100.
   Bak: yavaşlık gerçek gibi mi, oklar ne yapıyor, animasyonlar kayıyor mu?
6. **Görevde AI görmezliği (madde 3).** Oyuncuyu `agent_set_visibility 0` + tarafsız takıma al; düşman yanına yürü.
   Saldırıyor mu? Vurunca takımı geri ver: tepki veriyor mu?
7. **Ana menü düğmesi (madde 14).** `ui.csv`'de "Yeni Oyun" yazısını boş ver: düğme görünmez mi, tıklanabilir mi?
8. **Haritada C yakalama (yol 4).** Harita tetiğinde `key_clicked key_c` → `omit_key_once key_c` + mesaj. **C**'ye bas:
   motorun ekranı açılıyor mu, yalnız mesaj mı?

**En değerli üç deney:** 1 (karakter yaratmayı kökten bitirebilir), 2 (A2.2, ucuz), 4 (Esc: her sinematik ve sunumu etkiler).
