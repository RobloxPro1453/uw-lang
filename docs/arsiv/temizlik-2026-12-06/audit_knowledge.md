# Bilgi denetimi (salt okunur, 2026-12-06)

## 1. kit-meta/ envanteri (boyut = du, kod = include_str!/dosya adı grep'i, doc = AGENTS/README/docs/*.md/DEVIR/KARARNAME)

| Yol | İçerik | Boyut | Kodu okuyan | Belge talimatı |
|---|---|---|---|---|
| easy/ops.json, constants.json, slots.json | kitten üretilen kolay sözlük (1.060 işlem, sabitler, slot adları); `uw easy` üretir | 1,1 MB | uw_core lower/kit.rs (include_str!), uw_easy, uw_cli easy/corpus/flow_json | AGENTS (Perspektif 3), ARCHITECTURE, KARARNAME, ROADMAP: VAR |
| easy/manual.toml, prefixes.toml | elle düzeltmeler, önek kuralları | küçük | uw_easy, easy.rs | yalnız ROADMAP; prefixes.toml hiçbir belgede yok |
| easy/manual-names/part-1..4.toml | ad eşleme parçaları | küçük | HİÇBİR KOD yok | yalnız docs/tasks/T-167..170 (tarihçe): UNUTULMUŞ |
| core/{words,properties,aspects,targets}.toml | dilin kapalı kelime/özellik listesi, hedefler | 14 KB | uw_check, uw_cli words/coverage/build, lower/expr | README, ARCHITECTURE, DEVELOPMENT: VAR |
| records/*.toml (27) | Native kayıt şemaları ve değerleri (troops, items...) | 113 KB | uw_cli embedded_meta.rs (include_str!) ve build/roundtrip | README, ARCHITECTURE, HARITA: VAR |
| hooks.toml, engine_hooks.toml | 49 game_* + motor kancaları, [DENEY] sonuçları (`required`) | 20+4 KB | lower/items.rs, kit.rs, mod.rs | KNOWLEDGE, DEVIR, ROADMAP: VAR |
| hardwired.toml | motorun sabit kodlu davranış listesi (items 17 sınırı vb.) | 20 KB | yalnız TEST (uw_decomp hardwired_t122) + py/anlam_prep.py | yalnız ROADMAP: zayıf |
| registers.toml, slot_bases.toml, event_tables.toml | Native yazmaç/slot tabanı/olay tablosu işgali; Native belleği güvenliği | 4-8 KB | lower/mod.rs, expr.rs, py/*.py | ARCHITECTURE, KARARNAME (A0 kapısı): VAR |
| native.baseline.json | Native çıktı referansı (uw_kitrun karşılaştırması) | 8 KB | uw_kitrun, build_project | KARARNAME: VAR |
| aciklama/{ops,scripts,scenes,menus,mission_templates,presentations}.json | düz dille açıklamalar (py/describe.py üretir); `uw explain`/graph/hata mesajında görünür | 1,3 MB | flow_json.rs, main.rs, words.rs, kinds.rs | yalnız PROGRESS/ROADMAP; sessiz çalışır |
| corpus/{ops,ti,summary}.json + README | 17 modda hangi işlem/ti kaç kez kullanılmış (`uw corpus`) | 560 KB | corpus.rs (üretir), yalnız yazar | HARITA, ROADMAP; okuyan kod yok (başvuru verisi) |
| anlam/islemler/ops-01..06.json | her işlemin parametre anlamı/türü/birimi | 2 MB'ın bir kısmı | lower/kit.rs include_str! (DERLENİR) | HARITA, ROADMAP |
| anlam/{kancalar/game,ti.json; slotlar; globaller; betikler; girdi/}.json | kancalar, slotlar, globaller, 46 betiğin anlamı (DeepSeek, 2026-11-30) | ~1,5 MB | HİÇBİR derleyici kodu; yalnız py/anlam_prep.py, anlam_check.py (üreten/doğrulayan) | HARITA satır 74, ROADMAP 1354, CHECKUP; AGENTS/DEVIR/KNOWLEDGE yok |
| anlam/s1/*.md, s2/module-system-tarafi.md | stres sınavı kanıtı (113 mekanik) ve MS tarafı | küçük | yok | ROADMAP S1 |
| anlam/tuzaklar/tuzak-1.md, tuzak-2.md (77 satır) | kitin tuzakları (kanıtlı) | küçük | yok | HİÇBİR belge doğrudan yönlendirmiyor: UNUTULMUŞ (en değerli) |

Bayrak: ünutulmuş / yarı gömülü = `easy/manual-names`, `anlam/tuzaklar`, `anlam/kancalar|slotlar|globaller|betikler` (kodsuz; `uw explain` bunları göstermiyor), `hardwired.toml`, `corpus`. Öneri: `uw explain` anlam/kancalar+slotlar+betikler'i de okusun (include_str!) ya da index "grep ile bak" desin.

## 2. docs/bilgi + KNOWLEDGE.md
- bilgi/README: kanıt etiketleri [KİT]/[DENEY]/[MOD]/[İDDİA]; 613 KB toplam, 60 dosya.
- Tek konulu başvurular (HARITA'da var; AGENTS/DEVIR'de yalnız baslangic-akisi, motor-siniri-yollari, otomatik-oyun-testi, krallik-araligi anılıyor): baslangic-akisi (new game akışı), motor-siniri-yollari ("motor sınırı" itirazı), krallik-araligi (E12), sira-baglari, harita, diyaloglar-ve-ceviri, proje-kipi-deneyi, ornek-modlar.
- Madencilik: altyapi/ (17 mod, OZET.md), maden/ (12 konu, İngilizce, sonda "For UW"; engine-quirks.md, native-patching.md, scripts-style.md en işe yarar), stres/ (Diplado, Persistent-Kingdoms), anlam/ (8 kavram: menüler, diyaloglar, şehir/krallık...), denetim/ (3 modder-gözü raporu). DEVIR/ROADMAP bunlara dönmüyor: bir oturum "yeni araştırma" diye yeniden maden yapabilir.
- Referanssız: VIZYON_YOL_HARITASI_V2 (yalnız HARITA+ROADMAP 1314), denetim/*, maden/* (yalnız HARITA).
- KNOWLEDGE.md 167 satır: Tuzaklar (ln 5), [DENEY] kancalar (37), override (42), eski bulguların özü (46), 5 oyun deneyi turu (60-135), sınıflama (116), ekranlar (141), flagship dil boşlukları (148). 21 DENEY geçişi. AGENTS "Nereye bakmalı" tablosunda var, ama DENEY girişlerinin ANAHTAR kelimesi/dizini yok.

## 3. .evrim/otonom
### DERSLER (58 satır; durum 51/40 ders; 49 madde + tarihçe işaretli)
Önerilen birleştirme (hedef ≤ 40):
1. Birleştir: PATH'teki eski uw (ln "PATH'teki eski uw") + self_update dersi (evrensel "Kurulu CLI") → 1 madde.
2. Birleştir (kota yanıltması): "cv guard kota tahmini..." + "Kota kancasının kalibre tahmini..." → 1 (get_usage ile doğrula).
3. Birleştir (bağlam/limit): "Uzun oturumda..." + "Tek devasa konuşma..." + "Plan limiti yüzdesi..." → 1 (bağlam ~250k'da devir; test çıktısını filtrele).
4. Birleştir (DeepSeek şerit): "Ucuz kod modeline dar tarif" + "ucuz model testleri gerçek veri" + "worktree'lerinde atlas yok" + "Şerit worktree git-ignored" + "list_files target/" + "bilgisayar yeniden başlayınca ölür" + "Antigravity swarm" → hepsi [tarihçe]: ucuz model 2026-11-28'den beri YOK. SİL (docs/arsiv/dersler-tarihce.md'ye taşı, silme yok kuralı) = -7.
5. Birleştir (Native slot/yazmaç): "troop slots free değil" + "Slot/yazmaç kilit testleri" → 1.
6. Birleştir (kit setter ölçeği): "Kit setter test ederken..." + "Kit setter'ına giden değer ölçek" → 1; "agent.moving" dersi ile ilgili (properties.toml'a mekanik ekleme) → KARARNAME (Perspektif/kelimeler oyundan gelir) zaten var: SİL.
7. Birleştir (CodeRabbit): iki 2026-12-02 dersi + "Paralel oturumda ayrı CodeRabbit koyma" → 1.
8. Birleştir (tur verimi): "Verimli tur kalıbı" + "Kendi kendine Değdi: evet" + "En hızlı ilerleme (probe)" → ikisi KARARNAME'ye; probe döngüsü ayrı kalsın.
9. KARARNAME'ye taşı (kural, ders değil): "Sahibine mod tasarımı sorma", "Beyin fırtınası 8-12 soru", "Ad uydurma" (zaten KARARNAME 'Ad uydurma yasağı'), "Dış LLM raporları doğrula" (zaten 'Sahibin sözü ham girdi'), "Belge haritası" (KARARNAME 'Belge yaşam döngüsü').
10. Eskimiş SİL/arşivle: "heredoc \b backspace", "tek tırnak Türkçe Bash EOF", "kabuk sed -i i\\" (3 kabuk dersi → 1: 'kabukta düzenleme yapma, Edit kullan'), "claudevolution paket testleri projects.json" (paket işi), "serde_json arbitrary_precision" (kodda çözüldüyse), "Esc duraklatma" (KNOWLEDGE'a), "tuş seçimi P" (CHECKUP kuralı), "İlerleme yüzdesi" (memory'de var).
11. Yeni birleşik: cargo --no-fail-fast + worktree origin/main (iki 2026-12-06 dersi) kalır.
Net: 51 -> ~34.

### KARARNAMELER başlıkları (302 satır)
Etkin çekirdek: Kit üstüne oturur; Kit bilgisi betikle çıkar; Önce dikey dilim; Doğrulama=altın test; Tasarım ilkeleri; Çekirdek ilkel verir mekanik vermez; Evrensellik UW⊇MS; Mimari meclis kararı; Ad uydurma yasağı; Belge yaşam döngüsü; Hiçbir şey silinmez; Mikro/makro; Native belleği ölçülür (A0); MS eşitlik kapısı (2026-12-05); Madde ya kapanır ya bölünür; Tur verimi; Yol haritası=yapım kitabı; DIL_V1 donmuş; CodeRabbit. Yerini alanlar (YÖN-3, maden, sözdizimi, önce temel) işaretli ama dosyada duruyor; 300 satır her oturum okunmaz: üstte 15 satırlık "ETKİN ÖZET" olmalı.

### GUNLUK son 30 satır + `cv status` metrik bulguları
1. Her GUNLUK girişinde `commit: 0` (2026-11-29, 12-06 02:59 ve 14:35 dahil) oysa git log'da onlarca commit var (fc99202, d5a6250, f79b8d2 ...). cv status: "commit'siz üst üste: 3, boşa giden: 4": sayaç kota-kapısı altında açılan çevrimleri kaydetmiyor. KURAL: otonom becerisi bitişte `git rev-list --count <çevrim başı>..HEAD` ile commit sayısını kendisi yazsın; 0 ise 'boşa' sayılsın ve yalnız gerçekten 0 ise.
2. "Değdi: evet" her girişte. Kural: Değdi satırı sayısal olsun ("+N test, kapanan madde id'leri, kanıtlanan [DENEY]"); 'evet' tek başına geçersiz (DERSLER'de zaten var, hâlâ uygulanmıyor).
3. Kota yanılgısı: cv status "yerel 5s blok %100, tahmin 112M tok TAVANA YAKIN" ve her araç çıktısında KOTA_UYARI haftalık %61 / bugünkü tavan %27; oysa son kayıt 5s %33. Hook çıktısı sahibi kuralı ("yalnız 5 saatlik fren") ile çelişiyor ve her Bash çağrısına yinelenen bağlam yükü ekliyor. KURAL: guard post hook'u yalnız 5s ölçülmüş kota >= %85'te uyarsın (kalibre tahmin uyarı vermesin); karar get_usage ile.
4. Tur kaydı: tur 19 "açık, 2026-12-05T15:26Z'den beri" (bir günden fazla) = kapanmayan çevrim; turlar 15-16 quotaEnd=null; tur 17 5 çağrı 3 dk (ölçü gürültüsü). `cv status` 'kod +N' tur 18'de +1653 ama 2026-12-06 turları (kancalar/override/E10) ölçülmemiş görünüyor. KURAL: oturum sonu `cv round close` (komut adı `.evrim\cv.cmd help` ile doğrulanmalı) ve metrics'e quotaEnd zorunlu.
5. Maliyet kalibresi: tur 16 yük 6,1 → +675 satır; tur 18 yük 3,2 → +1653 satır (3,6x verim). 12-06 oturumları (hook_probe → override_probe → E10, 2 [DENEY]/yarım saat) kod satırı değil KANITLANAN DAVRANIŞ başına değerli; metrik 'kod +N' bunu görmüyor. KURAL: tura 'deney sayısı' (KNOWLEDGE [DENEY] satır farkı) ve 'kapanan ROADMAP id' alanı eklensin.
6. Hafıza/ders sayacı: status "51/40", dosyada 49 ders satırı, tarihçe/evrensel-taşındı satırları tavanı şişiriyor. KURAL: `[evrensel→taşındı]` ve `[tarihçe]` satırları sayaçtan düşsün/arşive gitsin.

## 4. Bilgi dizini taslağı (Türkçe, ≤60 satır) — yeni docs/BILGI_DIZINI.md; AGENTS "Oturumun ilk işi"ne tek satır bağ

```markdown
# Bilgi dizini (her oturum okur, ≤60 satır). Önce burada ara, sonra yeniden yap.
Kural: "bu zaten biliniyor mu?" sorusunun cevabı bu tabloda. Yeni bilgi türü eklenince buraya satır.

## A. Komutlar (doğrudan soru sor; `cargo run -q -p uw_cli --bin uw -- help`)
| Kaynak | Ne var | Ne zaman bak | Nasıl |
|---|---|---|---|
| `uw explain <ad>` | bir Native adının/işlemin düz anlamı + kimler kullanıyor (aciklama + atlas) | "bu menü/betik/işlem ne yapar?" | `uw explain mnu_camp`, `--json` |
| `uw words [dir]` | .uw'da yazılabilen tüm adlar/anahtarlar/alanlar | ad uydurmadan önce (Ad uydurma yasağı) | `uw words \| grep agent` |
| `uw find "<metin>"` | oyun içi metinleri (.uw + csv çeviri) arar | oyunda gördüğüm yazı nereden? | `uw find "Hoş geldin" --part` |
| `uw graph <ad>` | bir şeyin nereye götürdüğü (ağaç/mermaid/html) | akış/etki analizi, "bunu değiştirirsem?" | `uw graph mnu_camp --depth 3` |
| `uw browse` | Native'i pencerede gezme | keşif | `uw browse praven` |
| `uw coverage [--all]` | Module System kapsama yüzdesi (MS eşitlik kapısı) | her duraktan sonra ilerleme % | `uw coverage --json` |
| `uw roundtrip`, `uw corpus` | Native'i UW'ye çevir-geri-derle oranı; 17 modda işlem kullanım sayısı | derleyici doğruluğu / "mod yazarlar bunu kullanıyor mu?" | `kit-meta/corpus/summary.json` |
| `uw log [dir]` | oyunun rgl_log.txt hatasını .uw satırına çevirir | oyunda "hiçbir şey olmadı" / game_ hata uyarısı | `uw log examples/hook_probe` |
| atlas.json (`uw setup` üretir; target/uw-staging) | kitin tüm kayıtları, 27 tablo, ad→id | kayıt/id/ad sorusu | `uw explain`, ya da jq |

## B. kit-meta (kitten üretilmiş, elle değiştirme; üreticiyi koş)
| Kaynak | Ne var | Ne zaman | Nasıl |
|---|---|---|---|
| kit-meta/easy/ops.json | 1.060 işlem: ad, parametre, birim | yeni dil kelimesi önermeden önce | `grep -n '"agent_set' kit-meta/easy/ops.json` |
| kit-meta/anlam/islemler/ | işlem parametre anlamı/ölçü (derleyiciye gömülü) | birim/ölçek (×1000) şüphesi | grep işlem adı |
| kit-meta/anlam/kancalar/game.json, ti.json | 49 game_* + 45 ti_* kancasının ne zaman/hangi parametreyle çağrıldığı | kanca (`game.<x>`, `ti_*`) yazmadan önce | `grep -n game_get_party_speed kit-meta/anlam/kancalar/game.json` |
| kit-meta/anlam/tuzaklar/ | kitin kanıtlı tuzakları (ters yorum, gizli slot vb.) | her yeni işlem/slot kullanımı, "garip davranış" | okuyup grep |
| kit-meta/anlam/{slotlar,globaller,betikler}/ | slot/global/46 betiğin anlamı ve yazar/okuyan | slot/global seçmeden önce | grep slot_ adı |
| kit-meta/{hooks,engine_hooks}.toml | motor kancaları + [DENEY] sonuçları (required, motorun eksikte tepkisi) | override/kanca davranışı | `grep -n required kit-meta/engine_hooks.toml` |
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
| docs/bilgi/maden/ (12 konu), altyapi/OZET.md, stres/ | 17 modun yöntemi (engine-quirks, scripts-style, native-patching...) | yeni mekanik kurarken "başkası nasıl yaptı?" | `grep -rn "<konu>" docs/bilgi/maden` |
| docs/bilgi/anlam/, denetim/ | Native kavramları (menü, diyalog, şehir...) modder gözüyle | anlamayı gerektiren iş | dosya adı |
| docs/meclis/v2/DIL_V1.md | donmuş dil tasarımı | sözdizimi/kelime kararı | bölüm no |
| .evrim/otonom/KARARNAMELER.md (etkin özet üstte) | proje kuralları | mimari/yöntem kararı | `grep -n '^## ' ` |
| .evrim/otonom/DERSLER.md (≤40) | pahalıya patlayan hatalar | işe başlarken tümü | baştan |
| `.evrim\cv.cmd status` | tur metrikleri, kota, ders sayısı | oturum başı ve bitişi | komut |

## D. Deney döngüsü ("probe -> 2 dk -> [DENEY]")
1. Tek kancalık mod: `examples/hook_probe`, `override_probe`, `start_probe`, `log_probe` (kopyala).
2. `uw build examples/<probe>`; sahibine tek adımlı 2 dk'lık deneme (CHECKUP'a "ne gözlenir -> sonuca göre ne").
3. Sonuç hemen `[DENEY tarih]` olarak docs/KNOWLEDGE.md + kit-meta/engine_hooks.toml'a; bilgi/ dosyası gerekiyorsa yalnız özet + bağ.
4. `uw log` ile rgl_log.txt'yi oku (WARNING: UNABLE TO MAP GAME SCRIPT CODE gibi ipuçları).
Mod yazarken bulunan dil boşluğu -> `docs/KNOWLEDGE.md` "Flagship" bölümü.
```

(Not: komut adlarının tamamı `uw help` çıktısından alındı; `cv round close` adı doğrulanmadı, `.evrim\cv.cmd help` ile bakılmalı. Tuzaklar dosyasının içeriğini satır satır okumadım.)
