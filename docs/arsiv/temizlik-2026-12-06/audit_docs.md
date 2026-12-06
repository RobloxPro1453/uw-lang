# docs/ denetimi (2026-12-06, salt okunur; hiçbir depo dosyası değişmedi)

## 1. Sayılar (git ls-files)
- docs/ altında arşiv hariç izlenen dosya: **507**; docs/arsiv/: 92.
- Klasöre göre: tasks 382 | meclis 50 (v2/calisma 40) | bilgi 54 | kök 13 | graph_viewer 5 | dil 2 | kilavuz 1.
- Yani 507'nin 382'si (%75) docs/tasks (makine kaydı), 40'ı Büyük Meclis 2 çalışma masası. Gerçek "yaşayan" belge ~30.
- Kök 13: ARCHITECTURE, CHECKUP(1139 satır), DEVELOPMENT, HARITA(101), ILERLEME(25), KNOWLEDGE(167), PROGRESS(152), ROADMAP(1374), TANITIM(80), VISION(195), WORKER(34), guide.md(174), coverage-gold.txt.
- docs_map testi (crates/uw_cli/tests/docs_map.rs) docs/arsiv/, docs/tasks/ ve docs/graph_viewer/program önekini muaf tutuyor; diğerleri HARITA'da satır/klasör öneki ister.

## 2. Sınıflama
| Belge | Sınıf | Kanıt / not |
|---|---|---|
| README.md | STALE (küçük) | "878 tests passing" (gerçek 903); durak tablosu "S 2 of 4" vb. ROADMAP kutularından elle yazılmış, make-progress.ps1 ile ayrışabilir. Plan: sayıyı elle yazma, betikten al. |
| AGENTS.md | CURRENT | Tablo yolları var. "uw_syntax" geçmiyor. |
| docs/VISION.md | CURRENT (sahibi sözü) | dokunma |
| docs/ARCHITECTURE.md | KISMEN STALE | 12 crate doğru (ls crates = 12). uw_syntax/uw_lower satırı doğru "retiring". Ama lower/*.rs, slots.rs, view.rs, log.rs, core_build.rs gibi tek başına yazılmış adlar yol olarak doğrulanamadı (crates/uw_core/src/... altında; elle doğrulanmalı). Bugünkü iş (native_lock.rs, override, game.<hook>, kit getter'ları) yok -> güncelle. |
| docs/DEVELOPMENT.md | CURRENT/KISMEN | 63 satır; parser.rs, lower/class.rs gibi kısa adlar; test sayısı yazmıyor (iyi). Katman 1-3 test düzeni AGENTS ile çift (DUPLICATE kısmen). |
| docs/KNOWLEDGE.md | KARIŞIK | 167 satır, 5 "Oyun deneyi turu" (2026-11-29b..f) + 2 DENEY + "Flagship" = tarihçe/deney günlüğü; "Tuzaklar" + "Eski bulguların özü" asıl bilgi. Deney turları CHECKUP/arsiv-checkup ile DUPLICATE (satır 73,84,100 kendisi "sayfa arsiv/checkup-2026-11.md sonu" diyor). |
| docs/CHECKUP.md | ŞİŞMİŞ | 1139 satır, 21 başlık. Üstündeki kural "Kapanan madde silinir" ama kapananlar duruyor (DENEY geçti kayıtları). Kapananlar -> docs/arsiv/checkup-2026-12.md. |
| docs/PROGRESS.md | KURAL İHLALİ + STALE | 152 satır; kural "son 10 kayıt, ≤5 satır" ama tarihler sırasız (11-28, 11-21, 11-21, sonra 12-06...), "2026-01-15 14:30 · kısa başlık" ŞABLON satırı gerçek kayıt gibi duruyor (satır 20). Sıra düzelt, 11-2x kayıtları arşive. |
| docs/ROADMAP.md | ÇOK UZUN (aşağıda 4) | 1374 satır |
| docs/ILERLEME.md | CURRENT ama kendi başına gereksiz | 25 satır; ilerleme.cmd + assets/readme/make-progress.ps1 mevcut. ROADMAP başına 10 satırlık not olarak birleşebilir (opsiyonel). |
| docs/WORKER.md | CURRENT/KISA | 34 satır; AGENTS "çalış" kuralı ile örtüşür (DUPLICATE kısmen). |
| docs/TANITIM.md | CURRENT ama yanlış yerde | SEO/pazarlama; geliştirme belgesi değil -> docs/bilgi veya docs/yayin/ altı. |
| docs/guide.md | CURRENT (İngilizce halka açık) | CORE-v0 + DIL_V1 işaret ediyor; 174 satır. |
| docs/kilavuz/UW_KILAVUZU.md | STALE-ish | 2026-11-29 son değişiklik; "CORE-v0" kılavuzu, v1'de kalkacak kısa yazımları anlatıyor; override/on game.* yok. guide.md ile ÖRTÜŞÜR (ikisi de "bugünkü dil"). Tek kılavuz olmalı (Türkçe kılavuz + İngilizce guide ayrı dil kalabilir ama ikisi birlikte güncellenmiyor). |
| docs/dil/CORE-v0.md | CURRENT (geçiş) | 12-05 güncel, 322 satır; v1 tamamlanınca arşive (kendisi söylüyor). |
| docs/dil/D3-SOZLUK.md | CURRENT | easy ad üretimi. |
| docs/meclis/DEVIR.md | CURRENT ama 2 "EN SON" bloğu | 158 satır; hedef ~50. Aynı gün iki "EN SON" birikmiş; HARITA "~50 satır" kuralını aşıyor. Baştan yazılmalı. |
| docs/meclis/v2/DIL_V1.md | CURRENT (tek geçerli dil tanımı) | 494 satır |
| docs/meclis/v2/KARAR.md | CURRENT/karar kaydı | 101 |
| docs/meclis/v2/SINAVLAR.md | HISTORY->canlı sınav kaynağı | 420; 6 sınav programı; ROADMAP P durağı referans verir. Kalsın (karar dayanağı). |
| docs/meclis/v2/TASARIM.md, SABAH.md | HISTORY | 29 Kasım gecesi meclis tasarımı ve sahibine sabah özeti; tamamlanmış. -> arşiv |
| docs/meclis/v2/ESKI_DENETIM.md | HISTORY/kalıcı uyarı | "yanlış çıkan eski bilgiler"; KNOWLEDGE'a özetlenip arşive gidebilir. |
| docs/meclis/v2/S3_GUNDEM.md (220), STRES_LND.md (281) | KISMEN STALE | S durağı hâlâ açık (2/4) -> tut ama "meclis/v2" yerine docs/stres/ altı (aşağıda). |
| docs/meclis/v2/calisma/** (40 dosya, tümü 2026-11-29) | HISTORY | DURUM.md ilk satırı "BİTTİ 2026-11-29"; E1-E7 koltuk/sorgu/masa kâğıtları. Tüm klasör -> arşiv. HARITA'da bunlara tek tek satır yok, "docs/meclis/v2/" öneki ile örtülüyor. |
| docs/tasks/** (382) | HISTORY | README: "Durum: tarihçe", ucuz model 2026-11-28'den beri yok. T-172..T-225 yalnız veri işleri. Tümü -> arşiv. UYARI: crates/uw_decomp ve py/ kaynak/ testlerde "docs/tasks" yalnız yorum/ad olarak geçiyor (grep ilk 3 sonuçta okuma yok; taşımadan önce `grep -rn "docs/tasks" crates py` ile okuyan kod olmadığını doğrula). |
| docs/graph_viewer/ (5) | HISTORY/yan proje | "ayrı proje için app builder brief"; uw_cli flow_json.rs üretici olarak var ama belge istem/örnek. -> arşiv (flow_json.rs kalır). |
| docs/coverage-gold.txt | CURRENT (veri) | uw coverage --gold girdisi; docs/ içinde veri dosyası -> kit-meta/ ya da examples/ yerleşimi düşünülebilir (kod yolu değişir; riskli, bırak). |

### Kırık/şüpheli atıflar
- HARITA, AGENTS: crates/ ve docs/ yolları (docs/, crates/, py/, examples/, kit-meta/ önekli) taramasında **kırık yol çıkmadı** HARITA/AGENTS/README/VISION/ARCHITECTURE/DEVELOPMENT/KNOWLEDGE/CHECKUP/bilgi'de. Çıkanların tümü docs/ROADMAP.md içinde ve çoğu GELECEK dosya (planlanan): crates/uw_sim, uw_lsp, uw_patch, crates/uw_core/src/{ty,comptime,native_edit}.rs, tests/{comptime,imports,assets,ebnf_words,std_dir,std_text,merge_variables,sim_*}.rs, crates/uw_cli/{build.rs,src/assets.rs,src/deps.rs}, docs/LLM.md, docs/dil/CORE-v1.md, docs/ogretici, docs/bilgi/{bos-taban.md,engine-facts}, examples/{b1_kart,b2_gunluk,b3_ad,b4_yaris,c1_gorme,c2_alex,c3_camp,c8_dip,parite_*}. Bunların hangisi "yapıldı ama başka adla" hangisi "hâlâ plan" ROADMAP satırında yazmalı; ölçülemedi.
- README.md -> features/systems/stamina.uw: örnek yol, gerçek dosya değil (kasıtlı olabilir).
- Test count: README 878, gerçek 903 (görev notu).
- ILERLEME.md "ilerleme.cmd" ve make-progress.ps1 mevcut (kırık değil).

## 3. docs/bilgi/ (54 dosya)
| Alt klasör | Dosya | Son değişiklik | Karar |
|---|---|---|---|
| bilgi/*.md (README, otomatik-oyun-testi, baslangic-akisi, krallik-araligi, motor-siniri-yollari, diyaloglar-ve-ceviri, harita, sira-baglari, ornek-modlar, proje-kipi-deneyi, VIZYON_YOL_HARITASI_V2) | 11 | karışık | KEEP (kanıtlı bilgi). Not: proje-kipi-deneyi = bitmiş tek deney raporu -> arşive aday; VIZYON_YOL_HARITASI_V2 = plan, ROADMAP/VISION ile örtüşme riski -> docs/yayin/ ya da VISION'a özet. |
| altyapi/ | 17 mod taraması + OZET (18) | 2026-11-29 | Tek seferlik DALGA-1 raporları (T-14x görevleri), dil dili İngilizce/Türkçe karışık. Referanstır ama "tüketilmiş": sonuçları DIL_V1/OZET'e işlendi. KEEP yalnız OZET.md; 17 tarama -> bilgi/arsiv'e değil docs/arsiv/bilgi-maden-dalga1/ (silme yok). |
| maden/ | 12 konu karşılaştırması | 2026-11-29 | Dalga 2; "For UW" bölümleri var, ROADMAP "Kalıcı hat: MADEN" hâlâ kullanıyor -> KEEP ama yeniden gruplanabilir: bilgi/maden/ kalsın. |
| anlam/ | 8 dosya (130-150 satır) | 2026-11-29 | Native kavramları (menü, diyalog, asker...). HARITA'da canlı; kit-meta/anlam veri yanı var. KEEP (gerçek başvuru). Başlıkları "arsiv/meclis-yon1-yon2/kolay-dil-taslak" gibi arşive atıf yapıyor ama yol var. |
| denetim/ | 3 dosya (T-106/T-107 denetim raporları) | 2026-11-29 | Tek seferlik denetim raporu; bulguları ROADMAP A/H durağına işlendi. -> docs/arsiv/bilgi-denetim/ |
| stres/ | Diplado.md, Persistent-Kingdoms.md | 2026-11-29 | Başlıkta "DIL_V1 öncesi ölçüm (eski uw_syntax'a göre)" = kendi ifadesiyle STALE. -> arşiv. |
Hepsi docs/bilgi altında 2026-11-29'dan beri dokunulmamış (git log -1).

## 4. ROADMAP.md (1374 satır)
- Bölüm boyutları (satır / [x] / [ ] kutu): A 277/8/22 (!), E 110/0/0, A0 74/11/0, B 69/14/14, C 69/13/16, D 63/4/4, J 60/0/0, O 48/0/5, F 48/0/0, K 47/0/0, G 43/0/0, I 42/0/0, B0 41/3/6, H 38/0/0, S 38/2/2, M 36, L 34, N 30, P 18, R 12, Q 8, "Yapılanlar" 34, "Bekleyen havuz" 39.
- (Not: awk kutu sayımı yalnız `- [x]`/`- [ ]` biçimlerini sayar; E/F/G/H/I/J/K/L/M/N hiç kutu göstermiyor -> ya henüz hiç yapılmamış tamamen plan ya da farklı biçim; E durağı bugün açıldı (override/kanca) ama E'de 0 işaretli kutu, yani E'deki yapılan işler işaretlenmemiş.)
- Arşive/kısaltmaya aday: 
  1. A0 (74 satır, 11 [x] 0 açık) = TAMAMEN KAPANMIŞ -> "Yapılanlar" tablosuna 3 satır + bölümü docs/arsiv/roadmap-A0.md.
  2. A (277 satır; 8 kapalı 22 açık) kapananları ayır: açık 22 kutu kalsın, geri kalan "saha gerçeği" tarihçesi arşive.
  3. B0/B/C/D: yalnız açık kutular (B 14, C 16, D 4, B0 6) kalsın; kapanan alt maddeler arşiv.
  4. "Nasıl okunur (biçim)", "Durak açılış/sonu taraması", "İki durakta geçen işler" (~70 satır kural) -> docs/DEVELOPMENT.md ya da ayrı docs/ROADMAP_KURALLARI.md (ROADMAP'i 1374->~700 yapar).
  5. F..N, P, Q, R: hiç başlanmamış planlar; "Bekleyen havuz" ile örtüşenleri birleştir. Bunlar gerçek açık iş, arşivlenmez ama her durağın "Neden/Gerekçe" paragrafı kısaltılabilir.
- Çift kayıt: "Bekleyen havuz" (39 satır) maddeleri çoğunlukla durak içinde de var; CHECKUP'taki "ROADMAP A8" referansları (docs/KNOWLEDGE.md 116. satır) ROADMAP'e dönüyor ve döngü yapıyor.

## 5. Hedef yapı
```
README.md  AGENTS.md  CLAUDE.md  CHANGELOG.md        (kök)
docs/
  HARITA.md                  (tek harita, ~60 satıra insin)
  VISION.md  ARCHITECTURE.md  DEVELOPMENT.md  KNOWLEDGE.md  ROADMAP.md  CHECKUP.md  PROGRESS.md
  meclis/DEVIR.md            (~50 satır)
  meclis/v2/{DIL_V1,KARAR,SINAVLAR}.md      (geçerli kararlar)
  dil/{CORE-v0,D3-SOZLUK}.md
  kilavuz/{UW_KILAVUZU.md, guide.md(EN)}    (iki kılavuz yan yana)
  bilgi/ (README + 11 kök konu + anlam/ + maden/ + altyapi/OZET.md)
  yayin/{TANITIM.md, VIZYON_YOL_HARITASI_V2.md}  (isteğe bağlı)
  ilerleme/ILERLEME.md ya da ROADMAP başına
  stres/{S3_GUNDEM,STRES_LND}.md  (S durağı açık kaldıkça)
  arsiv/ ...
```
Çekirdek yaşayan sayı: ~30 dosya (507 -> ~35 + arşive 470).

## 6. git mv listesi (docs_map testi: arsiv + tasks muaf; her taşıma HARITA satırını aynı commit'te güncelle)
1. docs/tasks/ -> docs/arsiv/tasks/ (382 dosya; tarihçe, ucuz model yok). Önce `grep -rn "docs/tasks" crates py` ile okuyan kod yok mu bak ve docs_map.rs satır 26 muafiyetini ayarla.
2. docs/meclis/v2/calisma/ -> docs/arsiv/meclis-v2-calisma/ (40; DURUM.md "BİTTİ 2026-11-29").
3. docs/meclis/v2/TASARIM.md, SABAH.md, ESKI_DENETIM.md -> docs/arsiv/meclis-v2/ (tamamlanan meclis süreç belgeleri; ESKI_DENETIM'in özü KNOWLEDGE'a bir paragraf olarak geçsin).
4. docs/graph_viewer/ -> docs/arsiv/graph_viewer/ (ayrı proje briefi; uw_cli/flow_json.rs kalır; docs_map.rs'teki "graph_viewer/program" muafiyeti güncelle).
5. docs/bilgi/denetim/ -> docs/arsiv/bilgi-denetim/ (tek seferlik T-106/107 raporları).
6. docs/bilgi/stres/ -> docs/arsiv/bilgi-stres/ (eski uw_syntax'a göre ölçüm).
7. docs/bilgi/altyapi/01..17-*.md -> docs/arsiv/bilgi-altyapi/ (dalga-1 ham taramalar; OZET.md bilgi/altyapi'da kalır).
8. docs/bilgi/proje-kipi-deneyi.md -> docs/arsiv/ (bitmiş deney raporu).
9. docs/ROADMAP.md bölümleri: A0 tamamı ve A/B/C/D'nin kapanan alt maddeleri -> docs/arsiv/roadmap-2026-12-a0-a-b-c-d.md (kopyala, ROADMAP'ten çıkar; "git mv" değil böl).
10. docs/CHECKUP.md kapanan deney maddeleri -> docs/arsiv/checkup-2026-12.md.
11. docs/KNOWLEDGE.md "Oyun deneyi turu" 5 bölümü (satır 60-140) -> docs/arsiv/knowledge-2026-12.md.
12. docs/PROGRESS.md 2026-11-xx kayıtları -> docs/arsiv/progress-2026-11.md'ye ekle; şablon satırını sil.
13. docs/guide.md -> docs/kilavuz/guide.md; docs/TANITIM.md -> docs/yayin/TANITIM.md (isteğe bağlı; HARITA yolu güncelle).

## 7. Önerilen sıra (düşük risk -> yüksek)
(a) 1-8 salt taşıma (HARITA 3 satır + docs_map muafiyet) -> `cargo test --test docs_map -p uw_cli`; (b) DEVIR baştan ~50 satır, PROGRESS sırala, README'de test sayısı kaldır/güncelle; (c) ROADMAP/CHECKUP/KNOWLEDGE bölme (arşiv dosyalarına kopyala, sonra kes); (d) ARCHITECTURE'a native_lock.rs, override, on game.<hook>, kit getter bölümü ekle; UW_KILAVUZU'na override/game.* ekle ya da "guide.md bkz." yönlendirmesi.
