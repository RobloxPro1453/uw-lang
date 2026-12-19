# process_parties.py — parties.txt (menü/AI/konum/üye/kerteriz çözümü) ve ID_parties.py

**Kapsam:** `build_module.bat` 20. adım (1,529 s; `DERLEME_SURESI.md:84`).
**Kaynak:** `Module_system 1.171/process_parties.py:1-74`.

## Görev ve amaç
`module_parties.parties` listesini `out/parties.txt` ve `./ID_parties.py` olarak yazar (`:11-63`); menü adını
`game_menus` içinde, AI hedefini `parties` içinde arar; konumu 3 kez (varsayılan davranış ve gerçek konum) yazar;
kerterizi dereceden radyana çevirir. Sidecar olarak yalnız `tag_uses` okur/yazar (`:66-70`).

## Girdi ve çıktılar
- **Girdi:** `module_parties.parties` — konumlar `process_parties.py` okumasına göre: `[0] id, [1] ad, [2] flags,
  [3] menü (ad veya sayı), [4] party_template, [5] faction, [6] personality, [7] ai_behavior, [8] ai_target (ad veya sayı),
  [9] başlangıç koordinatı `(x, y)`, [10] üye listesi `[(troop, min, max?), …]`, [11] (isteğe bağlı) yön açısı derece`.
  Kit yorumu `module_parties.py:11-26` (alan sırasıyla aynı).
- **Çıktı 1:** `out/parties.txt` (`:11-57`):
  - `partiesfile version 1\n`, sonra `"%d %d\n"` `len(parties), len(parties)` (aynı sayı **iki kez**) (`:13-14`);
  - her parti: `" 1 %d %d "` sabit `1`, `i_party`, `i_party` (`:20`); `"p_%s %s %d "` `convert_to_identifier(id)`,
    `replace_spaces(ad)`, flags (`:22`); menü tamsayısı `"%d "` (`:30-31`); beş tamsayı `"%d %d %d %d %d "`
    = `party[4], party[5], party[6], party[6], party[7]` (personality iki kez) (`:33`);
    AI hedefi iki kez `"%d %d "` (`:42`);
    konumlar: `"%f %f "` (varsayılan davranış x,y) iki kez, ardından `"%f %f 0.0 "` (gerçek x,y + sabit 0.0 z) (`:43-47`);
    üye sayısı `"%d "` (`:48-49`); her üye `"%d %d 0 %d "` = `member[0], member[1]` sabit `0`, `member[2]` (`:50-52`);
    sonra `"\n%f\n"` `bearing` (`:53-56`).
- **Çıktı 2:** `./ID_parties.py`: `p_<convert_to_identifier(parties[i][0])> = <i>\n` (`:59-63`).
- **Yan dosya:** yalnız `tag_uses.txt`: `load_tag_uses(export_dir)` → `save_tag_uses(export_dir, tag_uses)` (`:67,70`).
  `save_parties`, modül düzeyindeki global `tag_uses`'a doğrudan erişir (`:18,51,63`); variables/quick_strings okunmaz/yazılmaz.
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/parties.txt`); Native 33.181 bayt (`decompile-x5-rapor.md:59`).
  Ayrı fixture yok.

## Çalışma sırası ve dönüşümler
`print` → `load_tag_uses` → `save_python_header(parties)` → `save_parties(parties)` → `save_tag_uses` (`:66-70`).
İçeride:
- `party[5] >= 0` ise `add_tag_use(tag_uses, tag_faction, party[5])` (no-op) (`:17-18,14`).
- **Menü:** `party[3]` `StringType` ise `find_object(game_menus, menu_param)` (`header_common.py:414-424`: küçük harfe
  çevirip ilk eşleşme); bulunamazsa hata basılır (`menu_no=-1` kalır! `:27-28` dönüş `-1` yazılır). Sayıysa olduğu gibi.
- **AI hedefi:** `party[8]` string ise `find_object(parties, ai_param)` (küçük harf karşılaştırma, ilk eşleşme);
  bulunamazsa hata basılır, `-1` iki kez yazılır (`:36-41`); sayıysa olduğu gibi.
- **Konum:** `position = party[9]` 2'li demet/liste; `position[0], position[1]` float `%f` (6 ondalık). İlk iki çift
  Gerçek konumda `"0.0"` sabiti **metin** olarak yazılır (`:47`), zaten `position`'dan z gelmez.
- **Kerteriz:** varsayılan `0.0`; `len(party) > 11` ise `(3.1415926 / 180.0) * party[11]` (`:53-55`). Sabit pi yaklaşımı
  3.1415926'dır (math.pi değil); Rust aynı sabiti kullanmalıdır.
- **Üyeler:** `member` 3 elemanlı (`member[0]` troop, `member[1]` sayı, `member[2]` sayı) beklenir; `add_tag_use` no-op.
- **Kaçış:** ID ve ID dosyası `convert_to_identifier`; ad `replace_spaces`.
- **Eksik/None:** zorunlu alanlar 0–10; menü/AI string ise bulunamama durumu crash değil `-1` + mesajdır (yazım devam eder).
  `position` 2'den kısa `IndexError`; `len>11` değilse varsayılan 0.0. try/except yok.
- Windows metin kipi CRLF; her parti üç satırlık değil iki satırlık bloktur (`bearing` ayrı satırda).

## Header/ortak bağımlılık
`header_game_menus`, `header_parties` (`module_parties.py:2`), `header_common.find_object`; `module_info`,
`module_game_menus`, `module_parties`, `process_operations` (import + `tag_uses` durum fonksiyonları), `process_common`.

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/parties.txt` (`kit_identity/alex.txt`); Native 33.181 bayt (`decompile-x5-rapor.md:59`).
Kit girdisi `module_parties.py:43+` (`parties = [`; başkent/köy/partiler, menü adları string ve sayı karışık).
Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- **Konum üçlüsü:** `x y x y x y 0.0` (ilk iki çift varsayılan davranış, sonuncu `0.0` sabit **metin**); sıra ve 5 çift değil
  3 çift + bir sabit. Başta/ortada boşluklar `%f %f ` biçiminden gelir.
- **Personality iki kez** ve **AI hedefi iki kez** yazılır; ikisi de kafa karışıklığı tuzağıdır.
- `bearing = derece * (3.1415926/180.0)`; `math.pi`/`f64::consts::PI` kullanmak son basamakta fark yaratır.
- Menü/AI adı araması `find_object` ile **küçük harf** karşılaştırmadır; bulunamazsa `-1` yazılıp hata basılır (crash yok).
- `partiesfile` başlık sayısı `len len`; her parti satırı `" 1 <i> <i> "` sabitiyle başlar; `ID_parties.py` `convert_to_identifier`.
- Sidecar yalnız `tag_uses`; `add_tag_use` no-op olduğundan dosya içeriği değişmez (26 boş satır CRLF).
- Mevcut Rust'ta yazıcı yok; `uw_decomp/src/txt/records_*` okuma yapar.

**Tahmini maliyet:** 0,6–1 gün (tahmin; ad çözümü + konum/kerteriz biçimi + test; kanıtsız).
