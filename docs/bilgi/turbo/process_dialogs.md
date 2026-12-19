# process_dialogs.py — triggers.txt, dialog_states.txt, conversation.txt (auto-id + durum token'ları)

**Kapsam:** `build_module.bat` 27. adım (2,881 s; `DERLEME_SURESI.md:91`).
**Kaynak:** `Module_system 1.171/process_dialogs.py:1-206`.

## Görev ve amaç
Üç çıktı üretir: (1) `out/triggers.txt` — `module_triggers.triggers` listesi (`:46-61`);
(2) `out/dialog_states.txt` — durum token tablosu (`:24-28,65-107`); (3) `out/conversation.txt` — diyalog satırları
(`:162-188`). Auto dialog ID'lerini durum/çıktı token'ları üzerinden türetir. Sidecar olarak variables/tag_uses/
quick_strings okur ve üçünü yazar (`:193-205`). ID dosyası üretmez; `module_dialogs` 1,4 MB olduğundan yavaştır.

## Girdi ve çıktılar
- **Girdiler:** `module_triggers.triggers`; `module_dialogs.dialogs` (kodda `sentences` parametresi);
  konum sabitleri `:12-18`: `konuşmacı=0, giriş_token'ı=1, koşullar=2, metin=3, çıkış_token'ı=4, sonuçlar=5,
  voice_over=6`. Kit yorumu `module_dialogs.py:16-28` (alan sırası aynı; konuşmacı troop/faction/party_tpl/`plyr`/`anyone`…
  bayraklarının tamsayı birleşimi, `header_dialogs.py:15-30`).
  `triggers` demeti konumları `header_triggers.py` sonu (`trigger_check_pos=0, delay=1, rearm=2, conditions=3, consequences=4`).
- **Çıktılar:**
  - `out/triggers.txt` (`:46-61`): `triggersfile version 1\n`, `"%d\n"` `len(triggers)`; her tetik
    `"%f %f %f "` (check, delay, rearm) + koşul bloğu + sonuç bloğu + `"\n"` (`:52-60`). Dosya sonu ek boş satır yok.
  - `out/dialog_states.txt` (`:24-28`): **başlık/sayaç yok**, satır başına bir durum adı (`%s\n`).
  - `out/conversation.txt` (`:162-188`): `dialogsfile version 2\n`, `"%d\n"` `len(sentences)`; her satır:
    1. `"%s %d %d "` = auto `dialog_id`, konuşmacı tamsayısı, `input_states[i]` (giriş token indeksi);
    2. koşul bloğu (`save_statement_block`, başta `" %d "`);
    3. `"%s "` `string.replace(metin, " ", "_")`; metin boşsa (`len==0`) ayrıca `"NO_TEXT "` yazılır
       (bu nedenle boş metinde `" NO_TEXT "` gibi ek boşluk oluşur, `:175-177`);
    4. `" %d "` `output_states[i]` (çıkış token indeksi);
    5. sonuç bloğu;
    6. `len(sentence) > 6` ise `"%s "` `sentence[6]` (ses dosyası adı), değilse `"NO_VOICEOVER "` (`:180-183`);
    7. `"\n"` (`:184`).
- **Fixtures:** `examples/alex` + `kit_identity/alex.txt` (`out/triggers.txt`, `out/dialog_states.txt`, `out/conversation.txt`);
  Native boyutları `decompile-x5-rapor.md:46-47,75` (conversation 863.921, dialog_states 37.720, triggers 15.166 bayt).
  Ayrı fixture yok.

## Çalışma sırası ve dönüşümler
1. `load_variables`, `load_tag_uses`, `load_quick_strings` (`:194-197`).
2. `save_triggers(...)` (`:199`): `triggers.txt` yukarıdaki biçimde yazılır; koşul/sonuç blokları operand formalismine tabidir.
3. `compile_sentence_tokens(dialogs)` (`:65-107`, çağrı `:201`):
   - **Başlangıç listesi 15 sabit durum** (sırayla): `start, party_encounter, prisoner_liberated, enemy_defeated,
     party_relieved, event_triggered, close_window, trade, exchange_members, trade_prisoners, buy_mercenaries,
     view_char, training, member_chat, prisoner_chat` (`:68`); kullanım sayaçları 15'i için başlangıçta `1` (`:69`).
   - **1. geçiş (çıkış token'ları):** her cümlede `output_token = sentence[4]`; listede ilk eşleşen indeks; yoksa
     listeye sona **eklenir** (kullanım sayacı 0) ve yeni indeks `output_tokens`'a yazılır (`:70-83`). Yani yeni durum
     yalnız çıkış token'larından doğar, ilk görülme sırasıyla.
   - `dialog_states.txt` bu listeyle **önce** yazılır (`:103`).
   - **2. geçiş (giriş token'ları):** her cümlede `input_token = sentence[1]`; listede aranır, bulunursa usage +1 ve
     indeks `input_tokens`'a eklenir (`:84-93`); **bulunamazsa** ekrana 5 satır (giriş token'ı, metin, çıkış token'ı,
     yıldız çizgiler, `ERROR: INPUT TOKEN NOT FOUND:<token>`, çizgiler) basılır ve `input_token_id` **-1 kalır**
     (`:94-102`) — cümle yine yazılır, giriş durumu `-1` olur.
   - Sonra her durum için kullanım sayacı 0 ise `"ERROR: Output token not found: <durum>"` basılır (`:104-106`);
     mesaj metni yanıltıcıdır, koşul bu durumun hiç **giriş** olarak kullanılmamış olmasıdır.
   - Dönüş: `(input_tokens, output_tokens)` (`:107`).
4. `save_sentences(...)` (`:162-188`, çağrı `:202`): her cümle `try/except` içindedir (`:170-187`);
   hata olursa `"Error in dialog line:"` + cümle basılır ve **o kayıt atlanır** (başlıktaki `len(sentences)` yine tüm listeyi sayar).
5. `save_variables`, `save_tag_uses`, `save_quick_strings` (`:203-205`).

## Auto dialog ID — `create_auto_id2` (`:140-160`)
- `create_auto_id` (`:109-138`) tanımlıdır ama **kullanılmaz**; kullanılan `create_auto_id2`'dir (`:171`).
- Anahtar: `"dlga_" + convert_to_identifier(giriş_token'ı) + ":" + convert_to_identifier(çıkış_token'ı)` (`:142-145`).
  Metin karşılaştırması ham `sentence[3]` üzerinden yapılır (küçültme/`_` dönüşümü yok, `:150`).
- `auto_ids` sözlüğünde anahtar yoksa yeni ID olduğu gibi kullanılır; varsa ve metin aynıysa o ID tekrar kullanılır;
  metin farklıysa `"." + str(1)`'den başlayarak ilk boş `.<n>` soneki bulunur (`:147-158`). Her durumda
  `auto_ids[auto_id] = text` (`:159`). Sözlük sırası önemli değildir; ilk cümlede temel ID, çakışanlarda `.1`, `.2`…
  Deterministik çünkü cümle sırası sabittir.

## Kritik kurallar
- **Durum token'ları ID değil sıra:** `conversation.txt` giriş/çıkış durumlarını tamsayı indeks olarak yazar;
  `dialog_states.txt` satır sırası bu indekslerin tablosudur. Başlangıç 15 sabitinin sırası ve ilk-görülme ekleme kuralı
  kayıt uyumu açısından kritiktir.
- **Kaçış:** diyalog metninde yalnız boşluk `_` olur (`string.replace(metin, " ", "_")`); sekme/kesme/büyük harf korunur.
  Voice-over alanı olduğu gibi `%s` yazılır; yoksa `"NO_VOICEOVER "`.
- **Biçim:** blok çağrıları `save_statement_block` ile aynı satırdadır; `"%s %d %d "` + blok `" %d "` (çift boşluk),
  metin `"%s "` + boşsa `"NO_TEXT "`, çıkış `" %d "` (baştaki boşluk), blok, ses `"%s "`/`"NO_VOICEOVER "`, `\n`.
  `triggers.txt`'te her tetik `"%f %f %f "` + blok + blok + `"\n"`.
- **Eksik/None:** çıkış token'ı yoksa 1. geçiş yeni durum ekler; giriş token'ı yoksa `-1` + hata (cümle yazılır).
  `sentence[6]` yoksa `NO_VOICEOVER`; 6. alan varsa `None` bile `%s` ile `"None"` basılabilir. try/except yalnız
  `save_sentences` gövdesindedir, `compile_sentence_tokens` hataları crash eder.
- Windows metin kipi CRLF.

## Header/ortak bağımlılık
`module_triggers`/`module_dialogs` `header_common`, `header_dialogs`, `header_operations`, `header_parties`,
`header_item_modifiers`, `header_skills`, `header_triggers`, `ID_troops`, `ID_party_templates`, `module_constants`
(`module_dialogs.py:1-13`). `process_dialogs`: `module_info`, `module_triggers`, `module_dialogs`, `process_common`,
`process_operations` (`save_statement_block`, sidecar'lar).

## Entegrasyon testi
Kanonik golden `examples/alex` → `out/triggers.txt`, `out/dialog_states.txt`, `out/conversation.txt`
(`kit_identity/alex.txt`). Native baytları: conversation 863.921, dialog_states 37.720, triggers 15.166
(`decompile-x5-rapor.md:46-47,75`). X5'te dialog kayıtları 2.773 (`:117`) ve `dialog_states.txt` sırası okuyucu için
durum indeksi kaynağıdır (`:111`). Kit girdisi `module_dialogs.py:15+` (`dialogs = [`; `start`/`party_encounter` dışı
durumlar, `plyr`/`party_tpl`/`other(...)` konuşmacı bayrakları, ses alanlı/alansız satırlar). Ayrı fixture yok.

## Rust ile birebir eşleşme tuzakları
- **Auto-id algoritması:** anahtar `dlga_<convert(ipt)>:<convert(opt)>`; aynı anahtar + aynı ham metin → tekrar kullan;
  farklı metin → `.1`, `.2`… (nokta + sayı, sıfır dolgusu yok). `create_auto_id` (20 karakter önekli) kullanılmaz.
- **15 sabit durum ve sıra** (`process_dialogs.py:68`) sabit kodludur; yeni çıkış durumları ilk görülme sırasıyla sona eklenir.
  Giriş token'ı sabit 15 + önceki çıkışlarda yoksa `-1` yazılır ve hata basılır (yazım durmaz; bu yüzden bozuk modda yine tablo oluşur).
- **Uyarı metinleri** "Output token not found" ters anlamlıdır (aslında hiç giriş olarak kullanılmayan çıkış durumu); sayı/uyarı
  davranışı birebir istenirse bu koşul aynen kullanılır.
- **Boş metin** iki parça yazar (`""` + `" "` + `"NO_TEXT "`): ekstra boşluk; `NO_VOICEOVER` ile benzeri.
- `triggers.txt` içinde `save_statement_block` başında `" %d "` ve `%f %f %f ` sonrası boşluk → çift boşluk; her tetik tek satır.
- `save_sentences` try/except: hatalı satır atlanır ama başlık toplam sayıyı korur — TurboUW'de hata politikası bilinçli
  seçilmeli (kit ile bayt eşitliği için aynı atlama veya derlemeyi durdurma; bu fark raporda belirtilmelidir).
- Mevcut Rust'ta yazıcı yok; `uw_kitrun` bu adımı Python'da koşturur; `uw_decomp/src/txt/menus.rs` diyalog okumasını yapar.

**Tahmini maliyet:** 1–1,5 gün (tahmin; durum token'ları + auto-id + üç çıktı + hata politikası; kanıtsız).
