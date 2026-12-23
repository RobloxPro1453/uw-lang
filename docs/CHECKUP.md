# Oyunda Denenecekler (CHECKUP)

> Son düzenleme: **2026-12-18**. Bu sayfa baştan temizlendi: üstte **yalnız şu an gerçekten oynayabileceğin açık testler** adım adım ve tek tek yer alır.
> Önceki tüm sonuçların, eski turların ve teknik derleyici notlarının tamamı **silinmeden en alttaki Bölüm 5 (Arşiv)** kısmına alındı.

**Zed eklentisi (2026-12-19, tek adım; kopya zaten kuruldu):** Zed → `Ctrl+Shift+X` → **Install Dev Extension** → `%LOCALAPPDATA%\Zed\uw-dev-extension` seç → derleme bitince `examples/company/main.uw` aç: renkli mi? Bir satıra `player.fly_to_the_moon(3)` yaz, kaydet: kırmızı çizgi çıkıyor mu? (Ayrıntı: `editors/zed/README.md` "Hızlı kurulum".) **Sonuç:**

**L4 VS Code eklentisi (2026-12-18, tek adım):** `uw install-editor` → VS Code'u yeniden yükle → hatalı bir `.uw` dosyası aç (örneğin `var x = `) → kırmızı çizgi görünüyor mu? Görünmüyorsa `uw` komutunun PATH'te olduğunu ve VS Code ayarı `uw.path`i denetle; göründüyse L4'ün elle VSIX sınavı geçti. **Sonuç:**

**`inline_text_probe` — `inline fn` metin parametresi (2026-12-19, tek adım):** Önce `uw build examples/probes/inline_text_probe` (kit derlemesi `--no-install` ile doğrulandı). Launcher'dan `inline_text_probe` → **Yeni Oyun** → bir şehir/köy sahnesine gir → **Q**'ya bir kez bas. Ekranda sırayla şu satırlar çıkmalı: **`UW inline text 1: start`**, **`UW inline text 2: says plain`**, **`UW inline text 2: writes changed`**, **`UW inline text 3: says keep`**, **`UW inline text 3: writes changed`**, **`UW inline text 4: echo hello`**, **`UW inline text 5: echo tag 0`**, **`UW inline text 6: caller keep is still keep`**, **`UW inline text 7: caller tagged is still tag 0`**, **`UW inline text 8: done`**. Çağıranın `keep` ve `tag 0` metinleri değişmemeli (`writes changed` yalnız parametrenin kendi kopyasını değiştirir); eksik/farklı satır olursa tamamını yaz. **Sonuç:**

**`wait_probe` görev-iptali + saat (2026-12-18, tek adım; önce yeniden kur):** Önce `uw build examples/probes/wait_probe` (eski kurulu kopyada görev iptali kodu yok). Launcher'dan `wait_probe` → Yeni Oyun → bir sahneye gir → **K** → **`1 of 3`** görünür görünmez **Tab** ile çık → haritada ~10 sn bekle → kaleye/sahneye geri gir. **`2 of 3`** kendiliğinden gelmemeli; yine **K**'ya basınca **`1 of 3`**'ten baştan saymalı. Sonra sahne içinde bekle: **`one day starts at hour …, hour of day: …`** yazınca haritaya dön, kampta 1 gün bekle; son satır **`24 hours passed, hour of day: …`** olmalı ve iki `hour of day` aynı olmalı (`hour of day: 7` = saat 07:00, "gün 7" değil). **Sonuç:**



## Tek oturumluk büyük deneme (2026-12-23, yaklaşık 10 dakika) — önce bunu yap

**Hazırlık:** PATH'teki `uw` yeni olmalı. Masaüstünde sırayla: `uw new deneme`, `cd deneme`,
`uw add "../gerekli/+dev/universal_warband/examples/tryout"`, `uw add inn`, `uw add guildjob`, `uw add companion`, `uw build`. Oyunda `deneme` → **yeni oyun**.

**Önce pencere kipi (2026-12-23):** tam ekranda alt-tab oyunu kapattı. Günlükte mod hatasız yüklenmiş, ana menüye varmış, oyun düzenli kapanmış; Windows'ta çökme kaydı yok. Neden büyük olasılıkla tam ekran kipi, kanıtlı değil. Başlatıcı → Configure → Video → `Start Windowed` işaretle.

- [ ] **1. Tıklama:** kamp kur → `UW tryout.` → `1. Tap`'e üç kez bas. Üstteki `Taps:` sayısı her basışta değişiyor mu, yoksa eski mi kalıyor? (İkisi de olabilir, asıl soru bu.) **Sonuç: alt tab yapınca oyun çöktü hiçbirini deneyemedim**
- [ ] **2. Yazı kayıtta kalıyor mu:** `3. New motto` → `Motto:` yazısı geldi mi? Kaydet, oyundan çık, yükle, sayfayı yeniden aç: aynı yazı duruyor mu? **Sonuç:**
- [ ] **3. Döngüler:** sayfada `Loops: 20 (should be 20)` yazıyor mu? **Sonuç:**
- [ ] **4. Kılıç ve beceri:** `4. Sword...` → "Riding is 2" yazdı mı, karakter ekranında binicilik 2 mi, envanterde `Tryout Sword` var mı? **Sonuç:**
- [ ] **5. Görev:** `5. Start the two day quest` → görev defterinde açıklaması ve notu var mı? Haritada iki günden çok bekle: "Quest failed: the days ran out." çıktı mı? Sonra yeniden başlat, `5. Finish the quest`: 50 dinar geldi mi? **Sonuç:**
- [ ] **6. Savaş:** haritada bir haydut grubuyla dövüş. Sol altta yeşil çubuk var mı? Sol `Shift`e basılı tutunca azalıyor, bırakınca doluyor mu? `R`'ye basınca "Breath: ..." yazıyor mu? **Sonuç:**
- [ ] **7. Han:** bir şehre gir → hana git, hancıyla konuş; sorudan sonra aynı sorulara dönüyor mu, takılıyor mu? **Sonuç:**
- [ ] **8. İki listeli ekran (en sona bırak, oyun çökebilir; önce kaydet):** hazırlıkta `uw add ledger` de yaz. Kamp kur → `Open the ledger of Calradia.`; sekmeler arasında gez, listeleri kaydır. Çöktü mü, sütunlar düzgün mü? **Sonuç:**

## Bu gecenin denemeleri (2026-12-22, hiçbiri oyunda denenmedi)

1. **Hiç değiştirilmemiş proje:** `uw new deneme1`, `cd deneme1`, `uw build` → oyunda deneme1 açılıyor, yeni oyun başlıyor mu? (Dosyaları artık UW yazıyor.)
2. **Kendi dosyandan ekleme:** aynı klasörde `benim.uw` aç, yapıştır, `uw build` → haritada kamp kur: seçenek çıkıyor, 500 dinar geliyor mu?

```pascal
extend menu Camp;
begin
  option TellFortune 'Have your fortune told.' do
  begin
    Player.addGold(500);
    message('A bright future.');
  end;
end;
```

3. **İki mod bir arada:** `uw new karma --from "<bir mod>" --with "<başka bir mod>"`, `cd karma`, `uw build` → oyunda ikisinin özelliği de var mı?

- [ ] Kendi alanın kayıtta kalıyor mu: `mine.uw` içine `record Town; warehouse: integer; end;` ve kampa `extend menu Camp; begin option MyStock 'Depo.' do begin Praven.warehouse += 1; message('{Praven.warehouse}'); end; end;` yaz, `uw build`. Oyunda kampta iki kez bas (1, 2), kaydet, çık, yükle, bir daha bas: 3 yazmalı. **Sonuç:**

- [ ] `like`: bir dosyaya şunu yaz: `item RedSword like SwordMedievalA; begin name := 'Red Sword'; swingDamage := 40; end;` ve `extend procedure GameStart; begin Player.addItem(RedSword); end;`, `uw build`, yeni oyun aç, envantere bak: Red Sword var mı, hasarı 40 kesici mi? **Sonuç:**
- [ ] Asker değerleri: `extend procedure GameStart; begin Player.gold := 500; Player.strength := 20; Player.riding := 5; Player.riding := 2; Player.oneHanded := 150; end;` yaz, `uw build`, yeni oyun başlat, karakter ekranına bak: 500 dinar, 20 güç, binicilik 2, tek el 150 olmalı. (Becerinin **düşmesi** kitte örneksiz; asıl merak edilen o.)
- [ ] Şehir menüsüne eklenen seçenek "Leave..." üstünde mi: `extend menu Town; begin option MyShop 'My shop.' do begin message('Hello.'); end; end;`, `uw build`, bir şehre gir. **Sonuç:**

## Kendi krallığın, tek kartta (2026-12-22)

Hazırlık: PATH'teki `uw` yenilenmiş olmalı. Masaüstünde `uw new krallik`, `cd krallik`; `benim.uw` diye bir dosya aç, aşağıdakini yapıştır, `uw build`, oyunda **yeni oyun** başlat.

```pascal
kingdom MyLand;
begin
  name := 'Kingdom of My Land';
  adjective := 'Mylander';
  color := 0x3366CC;
  coherence := 0.9;
  relations := [(Outlaws, -0.05), (PeasantRebels, -0.1)];
  king := MyCaptain;
  culture := SwadianCulture;
  banner := BannerG01;
  arms := 'pic_arms_vaegir';
  king_title := 'Captain {s0}';
  towns := [Praven, Suno];
end;

king MyCaptain;
begin
  name := 'The Captain';
  faction := MyLand;
  flags := [hero];
  renown := 1500;
  inventory := [Charger, PlateArmor, GreatHelmet];
end;
```

- [ ] Haritada Praven ve Suno mavi, "Kingdom of My Land" yazıyor; lord listesinde (Notes) "Captain The Captain" gibi unvanıyla görünüyor. **Sonuç:**
- [ ] Notes → Factions → Kingdom of My Land: arkada arma resmi var (Vaegir'inki); Sarranid ve ötekilerin resmi kendi yerinde. **Sonuç:**
- [ ] Swadia'nın kartında (`factions/swadia.uw`) `king_title`/`banner` değiştir, yeni oyunda görün. **Sonuç:**

## Kendi resmin, şehrin ve yoldaşın (2026-12-22)

Aynı projede (yeni `uw new` ile kurulmuş). `uw build`, sonra **yeni oyun**.

- [ ] Klasöre bir `resim.png` koy, `game.uw` içinde `mainMenu := 'resim.png';` yaz: ana menünün arkasında senin resmin, düz ve doğru renkte. **Sonuç:**
- [ ] `sehir.uw`: `town MyTown; begin name := 'My Town'; owner := Swadia; initialCoordinates := (-60, 20); end;` Haritada çıkıyor, içine girilip sokakta yürünüyor, dükkânlar açılıyor. **Sonuç:**
- [ ] `ayse.uw`: `companion Ayse; begin name := 'Ayse'; pluralName := 'Ayse'; home := Praven; townWithContacts := Suno; intro := 'Merhaba yolcu.'; end;` Bir handa çıkıyor ve bu sözle karşılıyor; Borcha hâlâ kendi sözlerini söylüyor. **Sonuç:**
- [ ] `lord.uw`: `lord Demir; begin name := 'Lord Demir'; pluralName := 'Demir'; faction := Swadia; renown := 700; spouse := LadyElif; end;` ve `lady LadyElif; begin name := 'Lady Elif'; pluralName := 'Elif'; faction := Swadia; spouse := Demir; end;` Notes'ta Lord Demir Swadia'da, eşi Lady Elif; haritada ordusuyla dolaşıyor. **Sonuç:**
- [ ] Zed'de projeyi aç: `begin`/`end` renkli, `'yazı'` yeşil, soldaki liste kartları gösteriyor (eklentiyi yeniden kurman gerekir). **Sonuç:**

## `uw new` projesi oyunda (2026-12-20)

Hazırlık (bir kez): yeni bir terminal aç, `uw --version` yaz: `uw 0.4.0` demeli. Masaüstünde `uw new denemepro`, sonra `cd deneme4`. Aşağıdaki değişikliklerin hepsini yapıp **tek `uw build`** ile dene; oyunda Launcher'dan `denemepro` → Yeni Oyun.

- [ ] Hiç değişiklik yapmadan `uw build`: oyun açılıyor, haritaya geçiyor, kırmızı hata yok. **Sonuç: hata yok**
- [ ] Ekrandaki yer: `presentations/budget_report.uw` 12. satırda `ui(overlay).position = (260, 650)` → `(500, 650)`. Oyunda haritada Reports → "View weekly budget report.": yalnız başlık sağa kaymalı. **Sonuç: aynıydı**
- [ ] Değişmemiş savaş: haydutlarla bir savaşa gir, askerlere "beni takip et" ve "yerini koru" de; eskisi gibi olmalı (konumlar artık adla yazılıyor). **Sonuç: çalıştılar hata vermediler yani vanilladakinin aynısı yani**
- [ ] Kendi askerin ve krallığın: `mine.uw` diye bir dosya aç, `faction my_land { name "My Land" coherence 0.9 }` ve `troop my_captain { name "My Captain" faction my_land }` yaz (her alan kendi satırında); `parties/towns/praven.uw` içinde `owner my_land`, `lord my_captain`. Yeni oyunda Praven'in sahibi "My Land" görünmeli. **Sonuç: owner yapmayı unuttum ama factionslar ve karakterler menusunde gozukmuyodular, ve hala çok eksiğiz abi factionsta ya da my captainin yuzunu veya factionsta arkadaki ikonu filan seçemiyoruz!!**
- [ ] Yeni yazıyla (sürüm 3) bir karşılama: `talks/ramun.uw` ilk `say` satırını değiştir, `uw build`, oyunda köle tüccarı Ramun'la konuş. sonuç: yapmayı unuttum amg
- [ ] `uw new denemem`, `denemem/menus/camp.uw` içinde bir yazıyı değiştir, `uw build`, oyunda kamp kur: yeni yazı görünmeli. Türkçe harf de dene (ş, ğ). sonuç: çalıştı
- [ ] Zed'de ve VS Code'da aynı klasörü aç: renkler, yazarken hata, tamamlama (sunucu ve dilbilgisi testlerle kanıtlı; editörün kendi penceresinde bakılmadı). sonuç: uw 0.1.0 filan dyo hala zed

## Studio Araç Merkezi — araçları 1.174 ile tek tek dene (2026-12-19, A0)
Studio > Araçlar. Her araç için: kur, "Aç", bir UW modunun `Modules/<mod>` klasörünü göster; açılıyor mu, dosyayı okuyor mu, kaydedince oyun açılıyor mu. Sonuç `catalog.json` `tested_1174` alanına (`works` / `workaround` / `broken`). OpenBRF Redux kurulu (`%LOCALAPPDATA%\UW\tools\openbrf`), henüz açılmadı. Morgh resmî olarak ≤1.143, Thorgrim 2008: en riskliler.

## UW Studio — rafa kalkarken kalan hatalar (2026-12-19, sahibinin denemesi)
Studio rafta, düzeltilmeyecek; dönülürse önce bunlar: (1) Araçlar sayfası İndirilenler'deki dosyaların çoğunu görmedi (kod yalnız `.zip` ve adında `download_hint` geçen dosyaya bakıyor; asıl neden doğrulanmadı), (2) "Aç" bazı araçları açmıyor, hata da göstermiyor, (3) "Geri Al / Yinele" durum çubuğunda anlamsız duruyor, (4) sayfa yalnız başlatıcı gibi; araçlar arası ortak proje akışı (A2–A4) yok, (5) arka uçta kullanılmayan kod, 143 derleme uyarısı.

## UW Studio 3B çıplak gövde parçalanıyor (2026-12-19, sahibinin ekran görüntüsü)
Karakter önizlemesinde zırhsız askerin gövdesi kopuk/şişkin (kollar T duruşunda gerilmiş, eller kalçada ayrı); zırhlı askerde (Swadian Knight) görüntü doğru. Şüphe: CommonRes gövde/ten mesh'lerinin kemik ağırlığı ya da bağlama duruşu, eşya mesh'lerinden farklı okunuyor (`brf.rs` iskelet eşlemesi, `brfThree.ts`). Yeniden üretim: proje `alex`, Ordular > Karakter stüdyosu (Uzman), `knight_2_12`. Sayfa düzelene kadar yalnız Uzman modunda.

## UW Studio Terfi Ağacı Portreleri — Tek Adımlık Deneme (2026-12-19)
Masaüstü Studio'da (tarayıcı modunda 3B çizilmez): Birlikler → "Terfi ağacı" → bir birliğe tıkla (sağda 3B görünmeli) → "Portreleri çiz". Beklenen: madalyonlar sırayla birlik yüzleriyle dolar. Kırpma (üst %60) baş/göğsü göstermiyorsa `scene3d.ts` `snapshot` oranı ayarlanır.

## Boş Taban `skills.txt` + Farewell Bayrak Listesi — Tek Adımlık Denemeler (2026-12-18)

**1) `bos_taban_deneme` — Yeni Oyun `skills.txt` hatası (`~2 dk`, tek adım):** Önce `uw build examples/bos_taban_deneme` (kurulu sürümü günceller; `skills.txt`'te 42 satırın her biri 5 alanlı olmalı). Launcher'dan `bos_taban_deneme` seç → **Yeni Oyun** aç. `skills.txt` ile ilgili `rgl_error` çıkmadan haritaya geçilmeli; ekranda **"bos taban: merhaba"** mesajı görünmeli ve para **300 dinar** olmalı. **Sonuç:**

**2) `farewell` — Derleme `E0218` (`troop_flags`) hatası (`~1 dk` derleme):** Önce `uw build examples/farewell` çalıştır. Derleme `error[E0218]: troop_flags [troop.flag.hero] is not a value troop_flags takes` vermeden bitmeli. Sonra Launcher'dan `farewell` seç → **Yeni Oyun** → başlangıç köyüne git → **"Visit your father"** seç: baba sahnede doğmalı, kamera dönmeli, iki seçenekli konuşma kutusu açılmalı. **Sonuç:**

## AÇIK KRİTİK DOĞRULAMA — UW Studio Harita Editörü (`v0.3.0` Kök-Neden Onarımı, 2026-12-16)

- **Durum:** Harita Editörü'nde şehir/mekân koymanın çalışmamasının **5 gerçek kök nedeni** bulunup düzeltildi ve testlerle sabitlendi:
  1. Üretilen `features/map_parties.uw`, `map_icons.uw`, `map_scenes.uw`, `map_locations.uw` ve `lib/map_zones.uw` dosyaları `main.uw`'ye `import` edilmediği için `uw build` tarafından tamamen atlanıyordu → artık otomatik `main.uw` import yazımı + açılışta eksik import onarımı (`map_sync_main_imports`) var.
  2. Çekirdek derleyicide `on game.event_party_encounter(enc) when enc == party.<id>` içindeki `enc` parametresi türsüz sayı sanılıp `÷ 1000` (`store_div :enc, 1000`) yapıldığı için özel şehir menüsü oyunda **asla** açılmıyordu → `uw_core` `game_hook_item` + `Hook::param_kind` düzeltildi (`game_event_party_encounter_bound_party_stays_unscaled` testi yeşil).
  3. `uw_patch::record::set_part` `[pf_is_static, pf_always_visible, ...]` bayrak listesinin içindeki virgülleri böldüğü ve `table_records` kısmi `party_flags` struct'ı ürettiği için ikon değiştirmek `E0218` ile reddediliyordu → ikisi de düzeltildi (`save_single_party_icon_part_keeps_inherited_flags` testi yeşil).
  4. Menü arka plan resmi Warband'ın yoksaydığı 4. tuple yuvasına yazılıyordu → gerçek Warband `on enter { game.background_mesh = mesh.<bg> }` (`set_background_mesh`) biçimine alındı; özel BRF ikonları `on game.start { party.<id>.icon = map_icon.<id> }` ile bağlanıyor; `like none` artık geçerli bağımsız parti üretiyor.
  5. Yerleşim ekleme kartı (otomatik odak, Türkçe güvenli otomatik `id` türetme, `Enter`/`Esc`, kanvas hedef pini) ve güvenli yerleşim silme (`map_delete_party_uw`) eklendi.
- **Oyunda doğrulama adımı (~2 dk):** Harita Editörü'nde `N` ile haritaya yeni bir şehir koy → isteğe bağlı ikon/menü ekle → `uw build` → Warband'da **Yeni Oyun** açıp yeni şehrin haritada görünmesini ve tıklanınca menüsünün arka plan görseliyle açılmasını doğrula.
- **Sonuç:**

---

**Harita Editörü yerleşim menüsü (sahibi oyunda, 2026-12-18, `examples/alex` BabaproKöy):** Menü açıldı ama arka plan
resmi yok, altta kırmızı `get_object failed for mesh: mesh_pic_camp`. Yerleşim haritada tarafsız, 0 garnizonlu göründü
(`like town_1` yalnız kaydı kopyalar; krallık/garnizon ayrıca verilmezse beklenen hâl, Studio "Genel" sekmesinde açıkça
söylenmeli). **Kök neden ve düzeltme:** derleyici menünün `mesh_name` yuvasına kayıt kimliğini (`mesh_pic_camp`) yazıyordu;
motor orada BRF kaynak adını (`pic_camp`) arar → `lower/items.rs` artık `mesh_` önekini atıyor (golden `menu_flags`).
Arka planı asıl çizen `on enter { game.background_mesh = mesh.pic_camp }`; eski Studio sürümüyle üretilen
`features/map_locations.uw` bu biçime çevrildi. **Oyunda doğrulandı (sahibi, 2026-12-18):** `uw build examples/alex` →
BabaproKöy'e girildi, kamp resmi göründü, kırmızı yazı çıkmadı, şehir menüsü açıldı. Kalan: tarafsız/0 garnizon metni Studio'da.

**Düzeldi (2026-12-18, Geri Dönüşüm Kutusu; oyunda/Studio'da bir kez dene: bir dosya sil, kutudan geri al):** UW Studio'da dosya/klasör silme artık Geri Dönüşüm Kutusu'na taşıyor; kutu reddederse hiçbir şey silinmiyor.

## Başlamadan Önce — 4 Basit Kural

1. Her testte Warband launcher'ından ilgili modu seçip **Yeni Oyun** aç (aksi açıkça yazmadıkça eski kayıt kullanma).
2. Karakter yaratma / yüz ekranı çıkarsa normaldir (bilinen durum) — hızlıca geç, oyuna gir.
3. Her maddenin altındaki **`Sonuç:`** satırına gördüğünü kendi kelimelerinle yaz ("geçti", "şu hatayı verdi: …", "denemedim" hepsi değerli).
4. Bir testte oyun çökerse veya takılırsa zorlama: ekrandaki yazıyı (ya da ekran görüntüsü klasörünü) yaz, sıradaki teste geç.

---

## BÖLÜM 1 — Şu An Kurulu Modlar (Hemen Launcher'dan Seçip Oynayabilirsin · 7 Test)

> Bu modlar şu an Warband `Modules/` klasöründe **kurulu**. Hiçbir komut çalıştırmadan doğrudan launcher'dan açabilirsin.

### 1) `merchant` — Kervan Diyaloğu Kontrolü ⭐ (~3 dk)

- **Launcher'da seç:** `merchant` (güncel kurulu: 2026-12-15)
- **Ne değişti:** Önceki testte kervanda "Aren toprakları" yazıyordu ve kendi kervanına saldırabiliyordun. İki slot + faction düzeltildi (artık kendi krallığının kervanı).
- **Adım adım yap:**
  1. Yeni Oyun aç (Praven yakınında başlarsın).
  2. Praven şehir menüsüne gir → **"Lonca kervanını yola çıkar"** seçeneğine bas (100 dinar).
  3. Haritada çıkan **Lonca Kervanı**'na tıkla, yanına gidip konuş.
- **Kontrol et ve raporla:**
  - (a) Kervan haritada küçük at arabası/katır simgesiyle çıkıyor ve hedef şehre yürüyor mu?
  - (b) Kervanla konuşunca **"Aren toprakları"** gibi bozuk metin gitti mi, hedef şehir düzgün yazıyor mu?
  - (c) Artık kendi kervanına **saldırma / soygun** seçeneği yok mu?
  - (d) Varış ve geri dönüş mesajları düzgün düşüyor mu?
  - **Sonuç: a->evet, b->duzgun doğru yazıyo, c->senden birsey istiyorum seçeneğivar ama basında unut gitsin diyo saldırışeyi çıkmıyo sonuç olarak evet saldırma seçeneği yok, d-> evet dugun yazıyo(sadece kervan dondugunde "stand-down edildi" diyo anlamadım nedenini hata mı bilmiyorum), bonus->lonca kervanına gidip size bir önerim var diyince onlara refakat edebiliyoruz para karşılıgı kervan muhafzi gibi yani kendi kervanımıza paralı askerlik yapıyoruz amk saçma olmus ve refakat yptıktan sonra kervan katibi bize parayı verirken şunudiyo "Pardon -- sadece kendimle konuşuyordum [ERROR (no trigger noted]**
- **Tekrar denemesi (~2 dk, 2026-12-18, kervan düzeltmeleri):** Yeni Oyun → Praven'de **Lonca kervanını yola çıkar** → haritadaki **Lonca Kervanı**'na konuş: (a) **"Sana bir önerim var / I have an offer for you"** seçeneği **hiç çıkmamalı**; (b) kervan hedefe varıp geri dönünce durum yazısı **"Kervan … şehrine döndü ve seferden çekildi. Lonca kasasına … dinar girdi (sefer #…)."** olmalı, "stand-down edildi" yazmamalı. **Sonuç:**

---

### 2) `bos_taban_deneme` — Sıfırdan Boş Taban (`base: empty`) Açılış Kontrolü ⭐ (~3 dk)

- **Launcher'da seç:** `bos_taban_deneme` (güncel kurulu: `skills.txt` 42/42 tamamlandıktan sonraki sürüm)
- **Ne değişti:** Önceki testlerde `strings.txt`, `main_menu_background` ve eksik `skills.txt` (37/42) hataları çıkmıştı. Tüm dosya seti Native ile karşılaştırılıp eksikler kapatıldı.
- **Adım adım yap:**
  1. Launcher'dan `bos_taban_deneme` seçip oyunu başlat.
  2. Ana menünün arka planına bak, sonra **Yeni Oyun** aç.
  3. Haritaya geçebilirsen bir lordla konuşmayı ve bir sahneye girmeyi dene.
- **Kontrol et ve raporla:**
  - (a) Ana menü çökmeden ve arka plan görseliyle açıldı mı?
  - (b) Yeni Oyun takılmadan haritaya geçti mi? (Hata verirse ekrandaki tam yazıyı yaz.)
  - (c) Haritada **"bos taban: merhaba"** mesajı çıktı mı ve paran **300 dinar** arttı mı?
  - (d) Lordla konuşma ve sahnede yürüyüş (donuk mu normal mi) çalıştı mı?
- **Sonuç: a-> ana ekran geldi o klask warband arkaplanı filan, b-> bos_taban_deneme/skills.txt ile ilgili bi hata verdi rgl_error başlıklıydı attı oyundan**

---

### 3) `wait_probe` — Görevde İptal + Haritada 1 Gün Bekleme ⭐ (~4 dk)

- **Launcher'da seç:** `wait_probe` (kurulu)
- **Ne değişti:** Görev içinde çalışan `wait` akışı artık sahneden çıkınca iptal olmalı; haritada `wait 1 day` ise 6 saat erken değil tam 24 saat sonra bitmeli.
- **Adım adım yap:**
  1. Yeni Oyun aç → herhangi bir köy/şehir sokağına (sahneye) gir.
  2. **K** tuşuna bas → ekranda **`UW wait: 1 of 3`** yazısını görür görmez **Tab** ile sahneden çık ve haritada ~10 saniye bekle.
  3. Tekrar sahneye gir, tekrar **K**'ya bas ve bu sefer çıkmadan bekle.
  4. **`UW wait: one day starts at hour …, time of day …`** yazısı çıkınca haritaya dön, kamp kurup 1 gün bekle.
- **Kontrol et ve raporla:**
  - (a) İlk denemede Tab ile çıkınca haritada **`2 of 3`** / **`3 of 3`** çıkmadı mı? (Çıkmamalı = iptal çalıştı.)
  - (b) İkinci denemede **`1 of 3`**, **`2 of 3`**, **`3 of 3`** yaklaşık 2'şer saniye arayla geldi mi?
  - (c) Kampta 1 gün bekleyince çıkan son satırda **`time of day`** başlangıçtaki saatle aynı mı (ör. ikisi de `time of day 6`) ve kaç saat geçti yazdı?
- **Sonuç: a-> haritadayken çıkadı evet ama tekrar i kaleye girince 2 of 3 diye devam etti kaldıgı yerden tekrar k ye bastım stopped dedi, b-> evet stopped dedikten sorna aynı mekanda yine k ya bastım bu sefer aralık 2 saniye idi, c-> evet tam 24 saat sorna (kuşluk vakti kapma girdim gece oldu şafak lodu kuşluk vakti geldi tak diye yazdı 24 saat sonra bu duzeldi) ama day 7 filan yazdı daha oyuna yeni girmiştim 1 gun geçmişti sadece 7 değil anlamadım**

---

### 4) `alex` — Ekran Yazıları, Sinematik ve Hesap Makinesi Kontrolü (~5 dk)

- **Launcher'da seç:** `alex` (kurulu)
- **Ne değişti:** Dayanıklılık/gizlilik yazılarının envanter ve diyalog açılıp kapanınca hayatta kalması + yazmaç yeniden numaralandırması sonrası hikâye ekranları ve hesap makinesinde metin/sayı bozulması olup olmadığı kontrol edilecek.
- **Adım adım yap:**
  1. Yeni Oyun aç → bir şehir/köy sahnesine gir (sol altta `Stamina` ve sol üstte `Friends/Foes` görünür).
  2. **I** ile Envanter aç, kapa.
  3. Bir NPC ile konuşup diyaloğu kapat (ya da haritada bir lordla konuş, geri dön).
  4. Sahnede **Numpad 3**'e basıp sinematik çekimi başlat, bitmesini bekle.
  5. `alex` içindeki hesap makinesi ve hikâye yazı ekranlarını açıp 1–2 işlem yap.
- **Kontrol et ve raporla:**
  - (a) Envanter aç-kapa sonrası Stamina çubuğu geri gelip doğru değeri gösterdi mi?
  - (b) Diyalog aç-kapa sonrası yazılar üst üste binmeden geri geldi mi?
  - (c) **Numpad 3** sinematiğinde bölüm başlığı göründü mü, çekim bitince çubuklar geri geldi mi?
  - (d) Hikâye ekranlarında ve hesap makinesinde bozuk/kaymış yazı veya yanlış sayı var mı?
- **Sonuç:  a-> evet sorunsuz çalıştı hatta staminayı azalttım ı ya bastım biraz bekledim sorna geri oyuna dondum stamina kaldıgı yerdeydi bu iyi bişey, b->evet kalede garidyanla konusup diyalogu bitirdim o yazı ve bar çakışmadan düzgünce geri geldi, c->evet yazı yazıyodu üstte kucuk boyutlu(her ne kadar tam ortalı olmasa da) ve hala karakter animasyonları oluyo yurume koşma vurma filan hareket etmesek bile sinematikte olablyo hala, d->hesap makiensi açılıyo ama çalışmadı nedense tuşlara basınca bişey olmuyo**

---

### 5) `log_probe` — Gerçek Oyun Hata Günlüğü Yakalama (`A1.4` · ~2 dk)

- **Launcher'da seç:** `log_probe` (kurulu)
- **Ne değişti:** Bu mod bilerek 2 küçük betik hatası üretir; amacımız gerçek Warband `rgl_log.txt` çıktısını yakalayıp `uw log` aracının `.uw` satırını ve `kit trap` notunu doğru gösterip göstermediğini kanıtlamak.
- **Adım adım yap:**
  1. `log_probe` ile **Yeni Oyun** aç, haritaya kadar gir (oyun normal devam eder, sol altta kırmızı SCRIPT ERROR satırları çıkması beklenir).
  2. Oyundan çık.
  3. Terminalde proje klasöründe `uw log examples/log_probe` çalıştır (veya sadece `rgl_log.txt`'deki kırmızı satırları yapıştır).
- **Kontrol et ve raporla:**
  - (a) Oyunda SCRIPT ERROR satırları çıktı mı?
  - (b) `uw log` çıktısında dosya/satır numarası ve `kit trap` notu doğru göründü mü?
- **Sonuç: a-> kırmızı script error yazısını göremedim haritada dolaştımbiraz zaman geçsin diye filan ama yok çıkmadı, b->"**error: no source map at C:\Users\yasink\Desktop\gerekli+dev\universal_warband\target\uw-build\log_probe\sourcemap.json: build the mod once with `uw build` first" dedi nedense sorna uw build yaptım tekrar girdi oyuna ama yok yine script error kırmızı yazısı gelmedi
- **Yeni deneme (2026-12-18, düzeltme sonrası):** `uw build examples/log_probe` çalıştır (source map yokken de `uw log examples/log_probe` artık hata vermez; mod adını ve bu komutu yazıp ham `SCRIPT ERROR` satırlarını listeler). Sonra Warband'da `log_probe` ile **Yeni Oyun** açıp haritaya gir: ilk oyun saati içinde (birkaç saniye) sol altta **2 kırmızı `SCRIPT ERROR`** satırı çıkmalı (`Invalid Party ID: 24000`; oyun normal devam eder). Oyundan çık ve terminalde `uw log examples/log_probe` çalıştır.
- **Kontrol et:** (a) Haritada kırmızı satırlar çıktı mı? (b) `uw log` iki hatayı `features/probe.uw:12` (`party_relocate_near_party`) ve `features/probe.uw:17` (`str_store_party_name`) satırlarına bağladı mı?

---

### 6) `merchant` — Eski Kayıt Uyumluluğu Testi (`S1 / SAL-E02` · ~5 dk) ⭐

- **Launcher'da seç:** `merchant`
- **Amaç:** Bir moda sonradan yeni değişken + liste eklendiğinde **eski kayıt dosyasının bozulmadan açıldığını** kanıtlamak (en kritik kayıt güvenliği testi).
- **Adım adım yap:**
  1. `merchant` ile **Yeni Oyun** aç, Praven mesajını ("140 dinar") gör, oyunu **`S1 v1`** adıyla kaydet ve oyundan çık.
  2. `examples/merchant/main.uw` dosyasının en sonuna şu iki satırı ekle:
     ```uw
     var ziyaret = 0
     var gunler: list[4]
     ```
  3. Terminalde (veya Studio'da) `uw build examples/merchant` ile tekrar derle.
  4. Warband'ı aç → **`merchant`** → **`S1 v1`** kaydını yükle.
  5. *(Test bitince o iki satırı geri silebilirsin.)*
- **Kontrol et ve raporla:**
  - (a) Derleme hatasız geçti mi? (Hata çıktıysa tam metni yaz.)
  - (b) Eski **`S1 v1`** kaydı çökmeden açıldı mı?
  - (c) Karakter adı, özellikler ve 140 dinar aynen duruyor mu?
  - (d) Ekranda veya `uw log`'da `SCRIPT ERROR` çıktı mı?
- **Sonuç: a->derlemede şunlar yazdı tum loglar bu terminaldeki:<br>"** <br>╰─❯❯❯ uw build examples/merchant

[1/4] Kontrol       4 dosya · 'merchant' (base native (default: no base in uw.toml))

wrote     slots.lock (commit it: saved games depend on these numbers)

Game clock: 1 hidden trigger every game hour (script_uw_game_clock)

  trading:236  every 1 days  (first run at hour +0)  22 ops

  caravan:125  every 1 hours  (first run at hour +0)  31 ops

  story:225  every 1 days  (first run at hour +12)  405 ops

  busiest hour: 444 ops (hour 12 of a 24-hour cycle); quietest hour: 45 ops

(counted statically: a loop's body counts as if it ran once — a floor, not a bound)

  script_uw_game_clock: at most 745 ops in one tick (static upper bound)

  worst tick: at most 745 ops

441 assumed-number notes suppressed (declare types to silence)

[2/4] Kod üretimi   7 dosya hazırlandı

[3/4] Kit derleme   Module System 1.171 çalışıyor (yaklaşık 20–30 sn)…

kit warning: WARNING: Global variable never used: uw_main_ziyaret

      ✓ 32 dosya 63 sn içinde derlendi

wrote     variables.lock (commit it: saved games depend on this order)

record effect: silent

  slots.lock: 0 breaking, 0 warning, +3 added; variables.lock: 0 breaking, 0 warning, +1 added

  old saves stay valid

[4/4] Kurulum       C:\Program Files (x86)\Steam\steamapps\common\MountBlade Warband\Modules\merchant

✓ Hazır — Warband başlatıcısında 'merchant' modunu seçebilirsin.<br>**"<br>b->evet düzgün açıldı hata vermedi, c-> evet tek tek bakmadım da butun sayıları ezberlemedim ama duzgun gibiydi bariz bişey gormedim, d-> uw log şöyle diyo "**rgl_log.txt: no script errors in the last game session" hata yok sanırım

---

### 7) UW Studio — BRF 3B Doku & UV Kontrolü (~2 dk)

- **Uygulama:** Yeni derlenen `studio/src-tauri/target/release/uw-studio.exe`
- **Ne değişti:** Önceki testte bacak dokusunda yanlış/ters UV vardı (`1 - v` + `flipY` çift tersleme bug'ı). Düzeltildi, beyaz temel renk + `RepeatWrapping` + sağ üstte `UV çevir` düğmesi eklendi.
- **Adım adım yap:**
  1. UW Studio'yu aç, bir mod klasörü (ör. L&D veya Native `Resource/`) aç.
  2. **Mod → 3B Model (BRF)** panelini aç; bir at (`horse`), bir zırh ve daha önce bozuk çıkan bacak mesh'ine tıkla.
- **Kontrol et ve raporla:**
  - (a) Mod klasöründeki `.brf` dosyaları otomatik listelendi mi ve `wb_plus_blackjack_item.brf` gibi eski dosyalar hatasız açıldı mı?
  - (b) Bacak / at / zırh dokuları artık doğru oturuyor mu? (Değilse `UV çevir` tuşuna basınca düzeliyor mu?)
- **Sonuç: a-> evet hesi açıldı o blackjack gibi şeyler light and darkness moduna özel şeyler adam modun sahibi eklemiş onları btw, b-> şaşırtıcı derecede baktıklarıın hepsi duzgundu hatta bazıalrı duzgun ama kaymış haldeydi eskdien şuan hepsi duzgun ve kaymamış duzgun yani tamamen ben öyle gordum**

---

## BÖLÜM 2 — Önce Tek Komut `uw build` Gerektiren Hazır Modlar (3 Test)

> Bu 3 modun kodu projede **tamamen hazır**, sadece Warband `Modules/` içine güncel derlemesi yapılmamış (veya eski tarihli).
> Oynamadan önce terminalde şu 3 komutu çalıştır (istersen "bunları kur" de, ben çalıştırayım):
>
> ```powershell
> uw build examples/farewell
> uw build examples/probes/party_ai
> uw build examples/company
> ```

### 8) `farewell` — Baba ile Veda Sahnesi (`D9` Sınavı · ~5 dk) ⭐

- **Launcher'da seç:** `farewell`
- **Adım adım yap:**
  1. Yeni Oyun aç → haritada ilk köye (`village_1` / başlangıç köyü) git.
  2. Köy menüsünde **"Visit your father"** seçeneğine bas.
  3. Sahnede babanın gelişini, kameranın ona dönüşünü ve iki seçenekli konuşma kutusunu izle; sonra **Tab** ile sahneden yarım çıkıp tekrar girmeyi dene; en sonunda sahneyi tamamlayıp kaydet-yükle yap.
- **Kontrol et ve raporla:**
  - (a) Baba çökmeden, doğru yüzle sahnede doğdu mu?
  - (b) Kamera babanın önüne dönüp konuşma kutusunu açtı mı?
  - (c) Sahneyi ortasında Tab ile yarıda bırakınca akış iptal olup sonraki girişte baştan başladı mı?
  - (d) Tamamlayınca av yayı envanterde kaldı mı ve kaydet-yükle sonrası sahne tekrarlamadı mı?
- **Sonuç:<br><br>derlemede şu hatayı verdi:**<br>[1/4] Kontrol       3 dosya · 'farewell' (base native (default: no base in uw.toml))

wrote     flows.lock (commit it: saved flow copies carry these numbers)

flows     1 started, 0 gen bumped, 0 retired

wrote     slots.lock (commit it: saved games depend on these numbers)

Mission clock: 1 hidden trigger every frame + 1 at mission start (script_uw_mission_frame)

  (flows):0  flow steps (1 flow(s); also every map frame)  (every frame)  3 ops

  a usual frame: 14 ops; worst frame (every timed block due at once): 14 ops

(counted statically: a loop's body counts as if it ran once — a floor, not a bound)

  script_uw_mission_frame: at most 105 ops in one tick (static upper bound)

  worst tick: at most 105 ops

52 assumed-number notes suppressed (declare types to silence)

error: error[E0218]: `troop_flags [troop.flag.hero]` is not a value `troop_flags` takes

 --> farewell:12:3:3

  |

3 |   troop_flags [troop.flag.hero]

  |   ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^

  |

  = help: write the value as record text writes it, e.g. `level 22` or `name "Elite Crossbowman"`

---

### 9) `party_ai` — Yoldaş Partisi Tek Başına Yürüyor mu? (`L1` Probu · ~4 dk)

- **Launcher'da seç:** `party_ai`
- **Adım adım yap:**
  1. Yeni Oyun aç (Praven yanında başlarsın).
  2. **Kamp** menüsüne gir → kuryeyi/yoldaş partisini gönder.
  3. Haritada kendi karakterini hareket ettirmeden bekle; yoldaş partisi yoldayken bir kez kaydet-yükle yap.
- **Kontrol et ve raporla:**
  - (a) Yoldaş partisi sensiz tek başına hedef şehre yürüdü mü?
  - (b) Hedefe varınca varış mesajı geldi mi ve geri döndü mü?
  - (c) Yoldayken kaydet-yükle yapınca yolculuk bozulmadan devam etti mi?
- **Sonuç: a,b,c -> sorunsuz geçti**

---

### 10) `company` — Kamp Talimi & Sözleşme Zamanlı Akış + Kaydet/Yükle (~5 dk)

- **Launcher'da seç:** `company` (güncel derlendikten sonra)
- **Adım adım yap:**
  1. Yeni Oyun aç → şirkette bir kamp talimi veya süreli sözleşme başlat.
  2. Süre dolmadan önce kaydet → oyundan çık → kaydı tekrar yükle → sürenin dolmasını bekle.
  3. Bir kez de yükleme sonrası iptal (talimden vazgeçme / sözleşmeyi iptal etme) dene.
- **Kontrol et ve raporla:**
  - (a) Kaydet-yükle sonrası talim / sözleşme son tarihi doğru zamanda doldu mu (yoksa hiç bitmedi mi veya anında mı bitti)?
  - (b) Yükleme sonrası iptal seçeneği hem yazıyı hem bekleyen zamanlayıcıyı durdurdu mu?
- **Sonuç: a-> bandit avlama seçtim contract board enusunden sonra kaydedip çıktım geri girdim sozleşme duruyodu anında btmemişti ama test etmedim 72 saat bekleyip bitme durumunu, b-> onu deneyemedim**

---

## BÖLÜM 2b — A8 Sahibinin 29 Kasım Turundan Kalan Tek Adımlık Denemeler (7 Test)

> İlk 6 madde `alex` modunda; her birinin başında komut yazılı. Terminalde komutu çalıştır, Warband launcher'ından
> ilgili modu seç ve **Yeni Oyun** aç. Her madde tek adım, en fazla ~2 dakika. Gördüğünü **Sonuç:** satırına yaz.

### 1) `alex` — Dost selamı (`A8.1` · ~1 dk)

- **Komut:** `uw build examples/alex` → launcher'da `alex` → **Yeni Oyun**
- **Yap:** Hile menüsünden bir lordla ilişkini 10'un üstüne çıkar (ya da ilişkisi yüksek bir hazır kayıt kullan), o lordla konuş ve bir tık ilerle.
- **Ne görülmeli:** İlk cümle **"Ah, Alex, my friend! It is good to see you."** olmalı; bir tık sonra **"Anything else?"** gelmeli, evlilik/ziyafet cümlesi ("We look forward to the wedding…" gibi) gelmemeli. İlişkisi düşük bir lordda oyunun normal selamı çıkmalı.
- **Sonuç: evet**

### 2) `alex` — Ağaç kesme (`A8.2` · ~2 dk)

- **Komut:** `uw build examples/alex` → launcher'da `alex` → **Yeni Oyun**, bir şehir/köy sahnesine gir
- **Yap:** **Numpad 7**'ye bas; önüne çıkan ağaca kılıçla vur (gerekirse birkaç açıdan yaklaş), devrilene kadar vur.
- **Ne görülmeli:** Sol altta **"Tree ready: 300 hit points."**; her vuruşta **"Tree hit for …: … hit points left."** (kalan hiç eksiye inmez); son vuruşta ağaç yana devrilir, **"Timber! +5 wood (5 in all)."** yazar. Ağaca vurunca üstünde can çubuğu görünüyor mu? (görünmüyorsa "can çubuğu yok" yaz.)
- **Sonuç: evet sorun yok**

### 3) `alex` — Sinematik (`A8.3` · ~1 dk)

- **Komut:** `uw build examples/alex` → launcher'da `alex` → **Yeni Oyun**, bir sahneye gir
- **Yap:** **Numpad 3**'e bas; 6 saniyelik çekim boyunca **W/A/S/D**'ye ve fareyi oynat, bir kez daha **Numpad 3**'e bas; bitince yürü.
- **Ne görülmeli:** Kamera arkandan yükselip öne kayarken ekranın üst ortasında beyaz **"Chapter I - The Road to Praven"** yazısı tam ortalı görünür; stamina çubuğu, dost/düşman sayısı ve gizlilik yazısı gizlenir. Tekrar Numpad 3 çekimi baştan başlatmaz. Çekim boyunca **W/A/S/D**, yön tuşları, boşluk, Shift/Ctrl/Alt ve fare düğmeleri karakteri oynatmaz: yerinde yürüme/koşma, zıplama, yumruk ya da blok animasyonu olmaz. 6 sn sonra kamera döner, yazı kalkar, çubuklar geri gelir, karakter yürür ve vurabilir. Çekim ortasında görevden çıkıp yeni bir göreve/sahneye girince Numpad 3 sinematiği yine çalışır.
- **Sonuç:evet sorunsuz ama karakter yerinden hareket etmeden animasyonları yonatabiliyoruz wasd ve mouse ile filan yumrutk attırabiliyoruz vb**
- **Sonuç (2. deneme):**

### 4) `alex` — Konuşma kutusu portresi (`A8.4` · ~1 dk)

- **Komut:** `uw build examples/alex` → launcher'da `alex` → **Yeni Oyun**, bir sahneye gir
- **Yap:** **Numpad 6**'ya bas; ekranda Borcha'nın portresine, yazılara ve iki düğmeye bak; birini tıkla.
- **Ne görülmeli:** Altta koyu gri yarı saydam kutu; solunda Borcha'nın yüz/omuz portresi (tüm gövde değil, yazıların üstüne binmiyor) **öncekinden yaklaşık iki kat büyük** (boyut için "iyi", "küçük" ya da "büyük" yaz); adı, sözü ve iki düğme kutunun içinde; "Lead the way." yeni satıra, "I can manage alone." başka satıra götürür, "Wait, come back!" başa döndürür; **Esc** kapatır (oyunun kendi duraklatma menüsü de açılabilir, bilinen durum). Portre boyutu/konumu artık `examples/alex/features/story.uw` başındaki `portrait_size_x`, `portrait_size_y`, `portrait_x`, `portrait_y` ayarlarından değişir (mod dosyasının ayarı; derleyiciye özel kelime eklenmedi).
- **Sonuç: çeyrek kadar kucuk olmus suan portre (ve bu dil özelliği olmamalı abi adam ayarlamalı bence isterse diyalog sistemini kendisi yazar kocaman yapar kafayı isterse kucuck yapar bunu "modu duzeltmek" den ziyade "derleyiciyi duzeltmek olanak tanımak" gibi dusunelim bence)**
- **Sonuç (2. deneme):**

### 5) `alex` — Kamp görseli (`A8.5` · ~2 dk)

- **Komut:** `uw build examples/alex` → launcher'da `alex` → **Yeni Oyun** (harita)
- **Yap:** Haritada **Camp** → **"Set up a camp here"** → **"Rest until morning (8 hours)"**; dinlenirken haritadaki simgeye bak; sonra menüden **"Break camp"** de. Sonra yine Camp menüsünden **"Test: show my party as a town on the map"** ve ardından **"Test: show my party normally again"** seç.
- **Ne görülmeli:** Kamp kurulunca/dinlenirken haritada parti simgesi **kamp (çadır)** simgesine döner; "Break camp" (ya da 8 saat) sonrası normal adam/atlı simgeye döner. "Test: show my party as a town on the map" seçilince parti **şehir** simgesiyle görünür; "normally again" eski simgeye döndürür.
- **Sonuç:**

### 6) `alex` — Hesap makinesi (`A8.6` · ~1 dk)

- **Komut:** `uw build examples/alex` → launcher'da `alex` → **Yeni Oyun**, bir sahneye gir
- **Yap:** **K**'ye bas; sırayla **1, 2, +, 3, =** düğmelerine tıkla; sonra **C**, ardından **7, /, 2, =**; en son **X** (ya da Esc) ile kapat.
- **Ne görülmeli:** Koyu kahverengi kutu içinde 4×4 tuş ve üstte sonuç; `1 2 + 3 =` → **15**, `C` → **0**, `7 / 2 =` → **3**; her tuşa bir kez tıklamak sonucu hemen değiştirir (tuş takılı kalmaz). Bir tuşa basınca hiç değişmiyorsa hangi tuş olduğunu ve kaç kez denediğini yaz. X kapatır; kapatınca üstteki dost/düşman yazısı geri gelir.
- **Sonuç: tuşlar çalışmıyo hesap mkinesinin**
- **Sonuç (2. deneme):**

### 7) `start_probe` — Başlangıç akışı (`A8.7` · ~1 dk)

- **Komut:** `uw build examples/probes/start_probe` → launcher'da `start_probe` → **Yeni Oyun**
- **Yap:** Yeni Oyun'un açılışını izle; haritaya inince **C**'ye bas, **Esc** ile kapat, tekrar **C**'ye bas.
- **Ne görülmeli:** Karakter yaratma, stat/ad ekranı veya yüz editörü **hiç çıkmadan** doğrudan haritada Praven yanında başlarsın. **C**'ye basınca koyu kutulu kendi ekranımız açılır: üstte **steve**, altında **STR 7 AGI 7 INT 5 CHA 6**, **Gold 300** ve XP, "(Esc closes)"; çıplak/arkaplansız ham yazı kalmamıştır. **Esc** kapatır, tekrar **C** açar; karakter yaratma veya ad değiştirme ekranı geri gelmez.
- **Sonuç: evet**

---

## BÖLÜM 3 — Neden "44 Test" Denmişti? (Şu An Oynayamazsın — Önce Ajan Hazırlayacak)

Eski listede 40'a yakın madde görünmesinin nedeni iki gruptu — bunları üstteki listeye koymadım ki boş yere aramayasın:

1. **Henüz derlenebilir modu olmayan ~15 motor deneyi (`A6` + `S0`):**
   - `S0` (`uw_sim` 18 hesabı karşılaştırması), `s68`/`pos64` yaz-oku, `troop_set_slot 5000` kayıt boyutu, `set_player_troop`, haritada aralık-0 basit tetik & 16×5 FPS yük testi, `start_background_presentation`, `game_get_troop_wage` kanalları, `@…` metin ekle-eski kayıt yükle, `try_for_range 1e5..1e7` donma eşiği, `village` 25. seçenek sınırı, `ti_once` kaydırma.
   - **Plan:** Bunları 15 ayrı küçük mod yapmak yerine, sırası gelince tek bir **`uw_deney_paketi`** modu içinde toplayıp kuracağız; tek oyunda 5 dakikada hepsini bitireceksin.
2. **Önce ajan tarafından kodda düzeltilmesi gereken 3 eski başarısız test:**
   - `override_menu_probe` (`E11`): "the camp menu opened (after Native)" çıktı ama `"Resume travelling."` yazısı değişmedi → önce derleyici/örnek incelenip düzeltilecek.
   - `override_probe`: `game_get_money_text` (`"N UW denars"`) envanterde görünmedi → önce derleyici tarafında incelenecek.
   - `ui_probe`: ekran açılıyor ama yazılar/düğmeler üst üste biniyor ve açılır liste gri → `examples/probes/ui_probe/main.uw` yerleşimi elden geçecek.

---

## BÖLÜM 4 — UW Studio Hataları (Düzeltildi) ve Harita Editörü 2.0 (2026-12-16, v0.4.0)

- **[DÜZELTİLDİ 2026-12-16] Sahte "kaydedilmemiş değişiklik var" uyarısı:** `editor/index.tsx` artık Monaco `alternativeVersionId` + kaydedilmiş taban metin karşılaştırmasıyla çalışıyor (yükleme/CRLF normalizasyonu kirli yapmaz, `Ctrl+Z` ile geri alınca kirli işareti temizlenir); `App.tsx`/`store.tsx` sekme kapatma koruyucusunu yalnız kapatılan sekmeye (`targetPanelId`) daralttı; `tables/index.tsx` geri alınan taslak bug'ı düzeltildi ve Map/Tables çift `dirtyPaths` uyarısı kaldırıldı.
- **[DÜZELTİLDİ 2026-12-16] Harita Editörü — proje partisi koordinatlarının 1000'e bölünmesi:** `studio/src/panels/map/index.tsx` `coordsOf` düzeltildi (dünya birimleri doğrudan okunur; `Lonca Kervanı` artık Praven yanında `(-95, 25)` noktasında) ve `table_records.rs::save_updates_party_coordinates` testiyle sabitlendi.
- **[DÜZELTİLDİ 2026-12-16] Harita Editörü — 25 gizli Native motor kuklası yığılması:** `table_records.rs::native_parties_inner` `{!}` önekli ve `pf_disabled` (`256`) bayraklı sistem partilerini `system: true` olarak işaretliyor (test pinli); haritada varsayılan olarak gizli, isteğe bağlı `Sistem` anahtarıyla açılabilir.
- **[TAMAMLANDI — FAZ 1, 2026-12-16] Harita Editörü 2.0 Mekansal Katmanlar & `std.geo` Köprüsü:**
  - Harita üstünde etkileşimli **Poligon Bölge**, **Daire Bölge** ve **Devriye/Kervan Rotası** çizimi, köşe/yarıçap sürükleme, canlı imleç koordinatı, tam lejant (`Şehir / Kale / Köy / Proje / Bölge`), proje partisinde `Koda Git`, atomik `.uw-studio/map_zones.json` kaydı ve tek tık saf UW `lib/map_zones.uw` (`import std.geo`) üretimi eklendi (`map_zones.rs` `uw_core::parse` + `std_geo.rs` `uw_sim` VM testli).
  - **Sonraki faz (v0.5+):** Native şehre tek tık "Override ile taşı", haritaya sağ tık "Yeni yerleşim ekle", `uw sim` harita ısı haritası ve Three.js 3B WebGL `map.txt` + DDS arazi boyama editörü.

---

## BÖLÜM 5 — Arşiv: Tamamlanan Oyun Sonuçları ve Eski Derleyici Notları (Kayıpsız)

> Daha eski deneylerin tamamı `docs/arsiv/checkup-2026-12.md` içindedir. Aşağıdakiler 2026-12-05 – 2026-12-13 arası buradan alınıp korunan sonuçlardır.

### Tamamlanan / Geçen Oyun Testleri
- **`fn_value` tur 2 (`B3.6 / B-fnv`, 2026-12-13) — GEÇTİ:** Sahne içinde `Q` ile `"target ran, 21 doubled is 42"` satırı **3 kez** çıktı (doğrudan + ham dolaylı + UW dolaylı çağrı). Sahibi: *"evet, ss koydum klasöre"*.
- **`alex` `C-ui` iki ekran yazısı aynı anda (2026-12-13) — GEÇTİ:** Sol altta `Stamina` ve sol üstte `Friends/Foes` aynı anda ve titremeden durdu. Sahibi: *"evet titremeden duruylar guzel"*.
- **`merchant` hızlı tur (2026-12-07 & 2026-12-13) — GEÇTİ:** Praven açılışı + 140 dinar (karakter/yüz ekranı hâlâ çıkıyor — bilinen durum), Lonca defteri + kalıcı `Durum:` satırı, Praven→Suno yağ seferi deftere işlendi, kervan yoldayken kaydet-yükle bozulmadı, lord diyaloğu standart ve sorunsuz, sahnede yürüyüş/zıplama normal.
- **`merchant` kervan 1. ve 2. tur notları (2026-12-13):** 1. turda kervan çıkıyordu ama oyuncu adı görünüyordu ve saldırılabiliyordu; 2. turda oyuncu adı kalktı, "Aren toprakları" ve soygun seçeneği için Tekrar-2 yapıldı (yukarıda Madde 1).
- **`wait_probe` ilk tur (2026-12-07):** Sahnede 2 sn sayma, `K` ile durdurma ve haritada kaydet-yükle çalıştı; `wait 1 day` 6 saat erken bitiyordu, düzeltildi (tekrarı yukarıda Madde 3).
- **3. tur sonucu (2026-12-05):** #1–#7 ve değirmen seçeneği çalıştı; ertelenen `[mikro]` hatalar: (1) eğitim bayrakları yola göre dizilmiyor, (2) `alex` değirmeni haftalık bütçe raporunda görünmüyor, (3) Free Company çavuş ekibi teçhizatı Svadyalı milisle aynı.

### Önceki Başarısız / Kısmi Test Sonuçları (Kod İncelemesi Bekliyor)
- **`override_menu_probe` (`E11`, 2026-12-06):** *"the camp menu opened after native gibi bir şey yazdı kampa basınca, ama yolculuğa devam et yerine dediğin şey yazmadı."*
- **`override_probe` (2026-12-06):** *"hayır normal kendi paramızı yazıyor hâlâ dükkânda da aynı fiyatlar N UW falan yazmıyor."*
- **`bos_taban_deneme` eski turlar (2026-12-13):** Tur 1'de `strings.txt`, Tur 2'de `get_object failed for mesh: main_menu_background`, Tur 3'te eksik `skills.txt` (37/42) hatası çıktı — tamamı kapatıldı (tekrarı yukarıda Madde 2).
- **Eski turlardan açık kalan genel gözlemler (2026-11-29 / 11-30):** (1) Hesap makinesi düğmeleri ara sıra takılıyor; (2) Ekran açıkken Esc duraklatma menüsünü de açıyor; (3) Yoldaşlarla gezilebilen kamp tasarlanacak; (4) Kamp menüsünden dinlenince parti birkaç adım yürüyüp 8 saat dolmadan dönüyor; (5) Ağaç yalnız belli açılardan vuruluyor ve devrilince altı açık; (6) Konuşma/günlük portresi küçük ayarlanamıyor `[makro adayı]`.

### Ertelenen Derleyici / CodeRabbit Teknik Notları (Oyunda Denenecek Bir Şey Yok)
- `uw_sim` örnek koşusu (V10, 2026-12-19) iki **tahmin** buldu, oyunda doğrulanacak: (a) `merchant` açılışta üç ekranı (`merchant_status_screen`, `story_status_screen`, `prolog_cards`) aynı anda başlatıyor; motor tek sunum tutarsa ilk ekranın yazıları emekli olur (C6.1 "tek HUD" kararıyla aynı sorun, std.ui işinde çözülecek). (b) `alex/features/sheet.uw` kapanışta `presentation.duration = 0`dan sonra aynı blokta yazı güncelliyor; motorun bunu kare sonuna kadar kabul ettiği varsayılıyor.
- `company/camp.uw` zarları 1–5 atıyordu (`store_random_in_range` üst sınırı dahil değil); 2026-12-19 `(1, 7)` ve `(0, n)` yapıldı. Oyunda: kampta zar oyununda 12 ve 6'lı zar görülebilmeli.
- `uw_check`: `override` veya kopya kayıtta liste eleman sayısı değiştirilemez (`same_shape`, `crates/uw_check/src/lib.rs:316-344`); hata verir, bozmaz.
- `class` kurucusu (2026-12-06): satır değerlerden önce alınıyor (`Camp(label = "yeni", copy = eski.label)` eski tutamaçtan yeni metni görebilir; `max 1` doluyken satır boşaltan değer `none` verebilir).
- `inline fn` gövdesindeki hata, fonksiyonun yazıldığı dosya yerine çağıran dosya adıyla gösteriliyor (satır doğru).
- Kitin `global.current_town` gibi küresel değişkenleri türsüz (`global.current_town.mill` "unknown name" verir; parametreyle `v: party` çalışır — B tür işinde ele alınacak).
- Demet döndüren fonksiyonlarda her yolun demet döndürmesi ve `return (troop, 2)` tür karşılaştırması henüz yok; doğru/yanlış değerin `sum`'a girmesi ve kit konum sonucu bulunamazsa tanımsız kalma açık.

---

<sub>Ajanlar için: yeni deneme biçimi: numaralı başlık (mod adı + tahmini süre) · "Ne değişti" · "Adım adım yap" · "Kontrol et ve raporla" · boş **Sonuç:** satırı. Yalnız tuş ve ekranda görüneni yaz; ajan terimi kullanma; henüz modu kurulmamış deneyleri Bölüm 1'e koyma. Oyun bulgusu önce sınıflanır (`KARARNAMELER.md`): `[mikro]` sınav kodu, `[makro]` dil/derleyici.</sub>
