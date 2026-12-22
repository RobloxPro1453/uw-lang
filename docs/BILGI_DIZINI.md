# Bilgi dizini (her oturum okur, ≤60 satır). Önce burada ara, sonra yeniden yap.
Kural: "bu zaten biliniyor mu?" sorusunun cevabı bu tabloda. Yeni bilgi türü eklenince buraya satır.

## A. Komutlar (doğrudan soru sor; `cargo run -q -p uw_cli --bin uw -- help`)
| Kaynak | Ne var | Ne zaman bak | Nasıl |
|---|---|---|---|
| `uw explain <ad>` | bir Native adının/işlemin düz anlamı + kimler kullanıyor (aciklama + atlas) | "bu menü/betik/işlem ne yapar?" | `uw explain mnu_camp`, `--json` |
| `docs/guide.md`, `docs/kilavuz/REHBER.md` | bugünkü dil (Pascal gibi); örnekleri testte derlenir | dilde bir şey nasıl yazılır? | konuya göre: `uw words money` |
| `uw words [dir]` | .uw'da yazılabilen tüm adlar/anahtarlar/alanlar | ad uydurmadan önce (Ad uydurma yasağı) | `uw words \| grep agent` |
| `uw find "<metin>"` | oyun içi metinleri (.uw + csv çeviri) arar | oyunda gördüğüm yazı nereden? | `uw find "Hoş geldin" --part` |
| `uw graph <ad>` | bir şeyin nereye götürdüğü (ağaç/mermaid/html) | akış/etki analizi, "bunu değiştirirsem?" | `uw graph mnu_camp --depth 3` |
| `uw browse` | Native'i pencerede gezme | keşif | `uw browse praven` |
| `uw view [<hedef>]` | Native kaydı/işlem bloğunu çekirdek dilde okuma + tablo başına yazılabilirlik ölçümü; `--verify` geri-derleme karşılaştırması | "bu menü/diyalog/betik ne yapıyor, dil yazabiliyor mu?" | `uw view menu.camp`, `uw view dialog.start[1]`, `uw view --verify` |
| `uw coverage [--all]` | Module System kapsama yüzdesi (MS eşitlik kapısı) | her duraktan sonra ilerleme % | `uw coverage --json` |
| `uw roundtrip`, `uw corpus` | Native'i UW'ye çevir-geri-derle oranı; 17 modda işlem kullanım sayısı | derleyici doğruluğu / "mod yazarlar bunu kullanıyor mu?" | `kit-meta/corpus/summary.json` |
| `uw log [dir]` | oyunun rgl_log.txt hatasını .uw satırına çevirir | oyunda "hiçbir şey olmadı" / game_ hata uyarısı | `uw log examples/probes/hook_probe` |
| atlas.json (`uw setup` üretir; target/uw-staging) | kitin tüm kayıtları, 27 tablo, ad→id | kayıt/id/ad sorusu | `uw explain`, ya da jq |

## B. kit-meta (kitten üretilmiş, elle değiştirme; üreticiyi koş)
| Kaynak | Ne var | Ne zaman | Nasıl |
|---|---|---|---|
| kit-meta/easy/ops.json | 1.060 işlem: ad, parametre, birim | yeni dil kelimesi önermeden önce | `grep -n '"agent_set' kit-meta/easy/ops.json` |
| kit-meta/anlam/islemler/ | işlem parametre anlamı/ölçü (derleyiciye gömülü) | birim/ölçek (×1000) şüphesi | grep işlem adı |
| kit-meta/anlam/kancalar/game.json, ti.json | 49 game_* + 45 ti_* kancasının ne zaman/hangi parametreyle çağrıldığı | kanca (`game.<x>`, `ti_*`) yazmadan önce | `grep -n game_get_party_speed kit-meta/anlam/kancalar/game.json` |
| kit-meta/anlam/tuzaklar/ | kitin kanıtlı tuzakları (ters yorum, gizli slot vb.) | her yeni işlem/slot kullanımı, "garip davranış" | okuyup grep |
| kit-meta/anlam/{slotlar,globaller,betikler}/ | slot/global/46 betiğin anlamı ve yazar/okuyan | slot/global seçmeden önce | grep slot_ adı |
| kit-meta/{hooks,engine_hooks}.toml | motor kancaları + [DENEY] sonuçları (`played`, kanal, kit yorumundaki parametre türleri) | override/kanca davranışı | `grep -n required kit-meta/engine_hooks.toml` |
| kit-meta/{registers,slot_bases,event_tables}.toml, hardwired.toml | Native'in işgal ettiği yazmaç/slot/olay aralıkları; sabit kodlu sınırlar | slot/yazmaç ayırma, "motor sınırı" iddiası | slot_bases.toml aralıkları (begin+id!) |
| kit-meta/aciklama/*.json | düz Türkçe açıklamalar (explain/graph/hata mesajı kullanır) | metin/hata iyileştirme | `py/describe.py` ile üretilir |
| kit-meta/core/*.toml, records/*.toml | dilin kapalı kelimeleri; 27 kayıt şeması | kelime/alan eklemeden önce | bkz. DIL_V1 |

## C. docs (bilgi türü -> dosya)
| Kaynak | Ne var | Ne zaman | Nasıl |
|---|---|---|---|
| docs/KNOWLEDGE.md | Tuzaklar + [DENEY] (oyunda kanıtlanmış motor davranışı) | "motor şunu yapar mı?" diye varsaymadan | `grep -n DENEY docs/KNOWLEDGE.md` |
| docs/CHECKUP.md | bilinen hata, sahibinin elle deneyeceği 2 dk'lık adımlar | deneme önermeden önce, hata bildirimi gelince | baştan |
| docs/bilgi/motor-siniri-yollari.md | "motor sınırı" itirazının dolambaçlı yolları | "bu mümkün değil" demeden önce (3+ yol kuralı) | baştan |
| docs/bilgi/baslangic-akisi.md, krallik-araligi.md, sira-baglari.md | yeni oyun akışı; krallık aralıkları; id/sıra bağları | başlangıç/kayıt ekleme işleri | başlık araması |
| docs/bilgi/maden/ (12 konu), altyapi/OZET.md | 17 modun yöntemi (engine-quirks, scripts-style, native-patching...) | yeni mekanik kurarken "başkası nasıl yaptı?" | `grep -rn "<konu>" docs/bilgi/maden` |
| docs/bilgi/anlam/ | Native kavramları (menü, diyalog, şehir...) modder gözüyle | anlamayı gerektiren iş | dosya adı |
| docs/amiral-gemisi/ON_RAPOR.md | amiral gemisi tüccarlık modu: sahibinin taslağı, düşünme tarzı (§3a), ayrıntılar (§3b), meclis gündemi | mod tasarımı, meclis, "bu mekanik nasıl olmalı?" | §3a–3b önce |
| docs/meclis/v2/DIL_V1.md | donmuş dil tasarımı | sözdizimi/kelime kararı | bölüm no |
| .evrim/otonom/KARARNAMELER.md (etkin özet üstte) | proje kuralları | mimari/yöntem kararı | `grep -n '^## ' ` |
| .evrim/otonom/DERSLER.md (≤40) | pahalıya patlayan hatalar | işe başlarken tümü | baştan |
| `.evrim/otonom/VERIM.md`, `py/verim.py` | Tur tur verim (puan / 5s kota puanı) ve yöntem karşılaştırması; sıradaki yöntem denemesi | Tur başında hangi yöntemle çalışacağına karar verirken; tur sonunda `kaydet` | `python py/verim.py durum` |
| `.evrim\cv.cmd status` | tur metrikleri, kota, ders sayısı | oturum başı ve bitişi | komut |

## D. Deney döngüsü ("probe -> 2 dk -> [DENEY]")
1. Tek kancalık mod: `examples/probes/` (hook_probe, start_probe, override_probe) ya da `examples/log_probe` (kopyala).
2. `uw build examples/<probe>`; sahibine tek adımlı 2 dk'lık deneme (CHECKUP'a "ne gözlenir -> sonuca göre ne").
3. Sonuç hemen `[DENEY tarih]` olarak docs/KNOWLEDGE.md + kit-meta/engine_hooks.toml'a; bilgi/ dosyası gerekiyorsa yalnız özet + bağ.
4. `uw log` ile rgl_log.txt'yi oku (WARNING: UNABLE TO MAP GAME SCRIPT CODE gibi ipuçları).
Mod yazarken bulunan dil boşluğu -> `docs/KNOWLEDGE.md` "Flagship" bölümü.
```

## E. Dilin oyunda kanıtlı yapı taşları (2026-12-06)
`on game.<kanca>` (55 kanca: kit 49 + motorun 6'sı), `override script.x { … }` / `when false` / `native()` sarma / `-> number` kanca cevabı, kendi `screen`, yaratmasız başlangıç (`examples/probes/start_probe`). Ayrıntı: KNOWLEDGE [DENEY 2026-12-06].
Arşiv: `docs/arsiv/` (ucuz model tarifleri `tasks/`, bitmiş meclis kâğıtları, eski taramalar) varsayılan olarak okunmaz; bir konu "daha önce araştırıldı mı?" diye `git grep -l <konu> docs/arsiv` ile bakılır.
