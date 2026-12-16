# SAL-E19 yeniden-denetimi — yöntem + taban anlık görüntüsü (%34,6, taban `6db0324`)

> **Durum:** SAL-E19 şeridi (saldırı planı §8, `docs/bilgi/v1-yuzde50-saldiri-plani.md:179`).
> Bu dosya **yöntem + taban anlık görüntüsüdür; son yüzdeyi vermez.** Diğer 99 şerit
> indikten sonra son hesabı yalnız entegratör yapar (§4 listesi). `docs/bilgi/ilerleme-yuzdesi.md`
> bu turda **düzenlenmedi** (bilinçli; entegratör §6 günlüğüne satırı kendi ekler).
> Kapsam: yalnız bu yeni dosya yazıldı; HARITA satırı entegratöre ait bir borcu olarak K1'de
> açıkça yazılıdır (`docs_map` o satır eklenene dek bu dosyayı yetim sayar).

## 1. Sayı disiplini (bu dosyadaki her sayı için)

- **Ölçülen sayılar** yalnız bu turda koşulan komutların çıktısından alındı (§5 Ek). Ezberden
  ya da başka belgenin iddiasından sayı yazılmadı.
- **Kaynak sayılar** açık etiketlidir: plan §1 kredi tablosu ve `ilerleme-yuzdesi.md` §6
  aralığı dosyadan okunup komutla toplandı; "yeniden ölçüldü" diye yazılmadı.
- Ölçüm ağacı **HEAD'dir** (`git ls-tree` / `git grep HEAD`), çalışma ağacı değil. Anlık
  görüntüde 3 commit'siz giriş vardı (`examples/alex/uw/`, `examples/probes/override_menu_probe/native.lock`,
  `yeniduzen-tasari/`) ve **sayılmadı** (K7).
- Tarih + taban commit her yüzdeyle birlikte yazılır; tarihsiz sayı bayattır
  (`ilerleme-yuzdesi.md` §3 kural 4).

## 2. Standart özeti (uygulanan kural; metin kaynağı `ilerleme-yuzdesi.md` §2–§3)

**Ağırlıklar (§2, toplam 100; çekirdek S–D = 45):** S1, A0 3, A4, B0 4, B8, C6, E11, D8,
F6, G9, H8, I8, J4, K4, L5, M5, N4, O2. P/Q/R, Bekleyen havuz, MADEN hattı = **0**
(P puan vermez, kredi geri alır; Q'nun işi sahibi durakta yeniden açılır; R yetenek değil
Codex'tir). Ağırlık = iş payı (~oturum tahmini), önem değil.

**Kanıt merdiveni (§3):** yok 0,00 / audit 0,10 / iskelet+birim test 0,30 / golden 0,60 /
kit derlemesi 0,80 / oyunda (CHECKUP kaydı) 1,00. Bir madde en yüksek **kanıtlı** basamağı
geçemez; kutu yalnız maddenin **kendi kapısı** dolunca kapanır.

**Oyun-önleme kuralları:** (1) metin ≠ kanıt — test **dosyasının varlığı** sayılır;
(2) ikincil iş (araç/kapı/ölçü komutu) ana durağa yazılamaz, aynı test iki durağa yazılamaz;
(3) ilk geçen durak sahibi, arşive taşınan kutu yeniden puanlanmaz; (4) kanıt dosyası
gösterilemeyen `[x]` ölçümde 0,30 tavan, tarihsiz yüzde bayat; (5) "oyunda denenmedi"
metni ≤0,80 tavan; (6) P bulgusu maddeyi sahibi durakta yeniden açar (kredi 0);
(7) bölme (`<ID>k Kalan`) puan artırmaz, `[~]` grup dışı bırakılamaz, kısmi kredi açık yazılır.

**Kapsama ekseni ayrıdır,** başlığa toplanmaz; altın hücre yalnız golden + doluluk +
`docs/coverage-gold.txt` üçlüsüyle sayılır.

## 3. Taban anlık görüntüsü — bugün, taban `6db03240f9fe892ce03f43d781abde46f30c36a6`

### 3.1 Ham sayılar (komut çıktısı; hiçbiri başlık değildir)

| Ölçüm | Değer (komut çıktısı) |
|---|---|
| HEAD toplam dosya (`git ls-tree -r HEAD`) | 2002 |
| `docs/ROADMAP.md` satır-başı kutu | `[x]` 43, `[ ]` 76, `[~]` 1 |
| `docs/arsiv/roadmap-2026-12-a0-a-b-c-d.md` satır-başı kutu | `[x]` 53, `[ ]` 0, `[~]` 0 |
| Birleşik ham (arşivli) | 96 `[x]` / 76 açık → 96/172 = %55,8 **ham oran** (maddesiz duraklar paydada yok; başlık değil) |
| `.uw` dosyaları (HEAD) | 218 (crates 160, examples 57, lib 1) |
| `crates/*/tests/*.rs` test dosyası | 130 |
| `#[test]` oluşumu (`git grep -c` toplamı, crates) | 1851 — **oluşum sayısıdır, geçen test sayısı değildir** (K9) |
| Crate dizini (`ls crates`) | 15 (… içinde `uw_lsp` **yok**) |
| `docs/bilgi/*.md` (HEAD) | 38 (bu dosya commit'siz olduğundan HEAD sayısına girmez) |
| `examples/` üst girişi | 12 (README.md dahil); örnek üst dizinleri: alex, c8_dip, company, farewell, log_probe, menu_demo, merchant, praven_start, probes, sahibindenemesi, steve |

**Eski ham model (`pwsh assets/readme/make-progress.ps1`, `-Svg` olmadan — dosya yazmaz):**
grup bitmiş/toplam ve Test%/İddia%: S 2/4 %0/%50 · A0 11/11 %100/%100 · A 9/30 %20/%30 ·
B0 5/9 %55,6/%55,6 · B 14/22 %70,5/%70,5 · C **12/24** %52,1/%52,1 · E 18/27 %63/%66,7 ·
D **11/19** %57,9/%57,9 · L 3/10 %20/%30 · O 0/5 %0/%0; yazılmamış: F, G, H, I, J, K, M, N, P, Q, R.
Çıktı satırı: `v1 = %24,5 (iddia %26,5) çekirdek = %57,2 (iddia %60,8) kapsam: %48,9`.
Bu betik **eski ağırlıkları** kullanır (P/Q/R dahil, toplam normalize değil) — yalnız ham
eksen olarak okunur, **başlık değildir** (K3).

### 3.2 Kanıt envanteri bugün (HEAD ağacından ölçüldü)

| Kanıt sınıfı | Bugünkü değer | Komut özeti |
|---|---:|---|
| Golden kasa girdisi (`tests/golden/*/input.uw`) | **153** (uw_core 125 + uw_cli 28) | `git ls-tree` desen sayımı |
| Golden altı dosya | **492** | aynı |
| uw_core golden beklenenleri | `expected.lock` 125, `expected.ops` 125 | dosya-adı gruplama |
| Ayrı `covers:` etiketi | **28** = op 14 + `hook.ti_*` 3 + `game_hook.game_start` 1 + tablo-eylem 10 | altın girdilerinde tekilleştirme (§5) |
| `op.*` etiketleri | 14: assign, call_script, change_screen_map, display_message, eq, ge, gt, party_is_active, party_relocate_near_party, store_agent_hit_points, troop_add_gold, troop_set_type, try_begin, try_end | liste komut çıktısından |
| Tablo-eylem etiketleri (10) | dialogs.new, factions.override, items.like, menus.new, menus.override, parties.like, scripts.hook, simple_triggers.new, skills.override, troops.like | aynı |
| `docs/coverage-gold.txt` yorum-dışı satır | **3**: `menus.new`, `hook.ti_on_agent_spawn`, `op.display_message` | dosya okuma |
| CHECKUP'ta `Sonuç:` içeren satır | 55 (satır sayısı ≠ oyunda-kanıtlı madde sayısı; madde madde Sonuç imzası §4'te ayrıca denetlenir) | metin sayımı |
| KNOWLEDGE `[DENEY]` kaydı | 4 | metin sayımı |
| `crates/uw_core/std/*.uw` | 4: list, math, text, ui | `git ls-tree` |
| `crates/uw_sim/tests/*.rs` | 7: c8_and_farewell, edges, ops, party_quest, scenarios, seed, text_windows | `git ls-tree` |
| Varlığı ölçülen dosyalar | `uw_core/src/view.rs` ✓, `uw_cli/src/view.rs` ✓, `uw_core/src/lower/ms.rs` ✓, `uw_decomp/src/project/mod.rs` ✓, `uw_decomp/src/decompile.rs` ✓, `uw_studio/src/brf.rs` ✓, `uw_cli/src/assets.rs` ✓, `uw_cli/tests/determinism.rs` ✓, `uw_cli/src/coverage.rs` ✓, `uw_core/src/ty.rs` ✓, `uw_core/src/check.rs` ✓; `docs/bilgi/bos-taban.md` ✗, `examples/pilot/main.uw` ✗, `docs/ogretici/` ✗ | yol varlığı (HEAD) |

### 3.3 Durak bazında taban tablosu (baz %34,6'nın dökümü)

Baz krediler plan §1'den **kaynak** etiketlidir; katkılar (ağırlık × kredi) bu turda plan
tablosu ayrıştırılarak komutla toplandı: ağırlık toplamı 100, toplam **34,576 → %34,6**,
çekirdek 28,856/45 → **%64,1**. Bu, mevcut başlığın aritmetik tutarlılığıdır; yeni ölçüm
değildir. Aralık %30,4–%38,7 `ilerleme-yuzdesi.md` §6 son satırından **kaynak** etiketiyle
durur, bu turda yeniden hesaplanmadı (K2).

| Durak | §2 ağırlık | Baz kredi* | Katkı | Bugün HEAD'de ölçülen kanıt/gruplar |
|---|---:|---:|---:|---|
| S | 1 | .500 | 0,500 | ROADMAP ham 2 `[x]`/2 açık; grup 2/4 (test %0, iddia %50) |
| A0 | 3 | .900 | 2,700 | Arşiv dahil grup 11/11 %100/%100 (tavan gerekçesi §4.2 kaynağı) |
| A | 4 | .242 | 0,968 | ROADMAP ham 1 `[x]`/21 açık/1 `[~]` (+arşiv kapananları) ; grup 9/30 %20/%30 |
| B0 | 4 | .656 | 2,624 | Grup 5/9 %55,6/%55,6; `ty.rs`+`check.rs` HEAD'de var |
| B | 8 | .780 | 6,240 | Grup 14/22 %70,5/%70,5 |
| C | 6 | .642 | 3,852 | Grup **12/24** %52,1 (K4: önceki günlük satırındaki 10/24'ten bugün ölçülen fark) |
| E | 11 | .652 | 7,172 | Grup 18/27 %63/%66,7; ROADMAP ham 18 `[x]`/9 açık |
| D | 8 | .600 | 4,800 | Grup **11/19** %57,9 (K4); ROADMAP ham 7 `[x]`/8 açık (+arşiv) |
| **Çekirdek (S–D)** | **45** | — | **28,856 → %64,1** | çekirdek %64,1 baz kaynaktır (yukarıdaki toplama tutarlı) |
| F | 6 | .100 | 0,600 | Grup 0/0 yazılmamış; `view.rs` (core+cli) var; `covers:` op etiketi 14 |
| G | 9 | .250 | 2,250 | Grup 0/0 yazılmamış; `uw_decomp` project/mod.rs + decompile.rs var |
| H | 8 | .120 | 0,960 | Grup 0/0 yazılmamış; `lower/ms.rs` var; kanca etiketi 4 (`hook.ti_*` 3 + `game_hook.game_start` 1) |
| I | 8 | .000 | 0,000 | Grup 0/0 yazılmamış; `docs/bilgi/bos-taban.md` yok |
| J | 4 | .100 | 0,400 | Grup 0/0 yazılmamış; `uw_studio/src/brf.rs` ve `uw_cli/src/assets.rs` var |
| K | 4 | .000 | 0,000 | Grup 0/0 yazılmamış; `std/` 4 dosya var ama baz kredisi 0 — std ui/math B/C altında sayılır (kural 2, kaynak) |
| L | 5 | .290 | 1,450 | Grup 3/10 %20/%30; ROADMAP ham 3 `[x]`/7 açık; `uw_lsp` crate'i yok (15 crate içinde yok) |
| M | 5 | .000 | 0,000 | Grup 0/0 yazılmamış; `uw_cli/tests/determinism.rs` var ama bazda E7 altında sayıldı (kural 2, kaynak) |
| N | 4 | .000 | 0,000 | Grup 0/0 yazılmamış; `examples/pilot/main.uw` yok, `docs/ogretici/` yok |
| O | 2 | .030 | 0,060 | Grup 0/5; `coverage.rs` var; altın dosya bugün 3 satır |
| P / Q / R | 0 | — | 0,000 | Başlığa girmez (P geri alır). Eski betikte grupları 0/0 görünür; ağırlıkları eski modelindir |
| **Başlık (baz)** | **100** | — | **34,576 → %34,6** | Aralık %30,4–%38,7 (kaynak: `ilerleme-yuzdesi.md` §6; K2) |

\* Baz kredi: `docs/bilgi/v1-yuzde50-saldiri-plani.md` §1 tablosundan okundu (kaynak).
Katkı ve toplamlar bu turda o tabloyu ayrıştıran komutla hesaplandı (§5).

### 3.4 Dalga 9 borcu (bu dosyada kredi **yazılmadı**)

Taban `6db0324`, dalga 9 birleşiminin üstündedir; kayıtlarda başlık %34,6 korunup kanıt
yeniden denetimi borcu açık bırakılmıştır (`docs/PROGRESS.md` en üst kayıt; kaynak etiketli,
bu turda kredi olarak yazılmadı). Aşağıdakiler entegratörün §4 listesinde **tek tek**
doğrulayacağı adaylardır — toplu kredi yoktur:

- L1 parti probu (otonom yoldaş partisi): prob dosyası HEAD'de var mı, madde kapısı ne,
  oyun adımı ayrı mı?
- D3k-b / D3k-c uçtan uca iddiaları: golden kasaları + `[~]`/kapalı kutu durumu.
- Legacy checker dönüştürücüsü faz-0 "55/55 varyant" iddiası: koşum çıktısı dosyada mı?
- Sim genişlemesi (148 op iddiası): op envanteri komutuyla sayılır (`uw_sim` test dosyaları
  bugün 7 ölçüldü; op sayısı bu turda **ölçülmedi**).
- J-lite varlık tarama/kopyalama, K-lite std bileşenleri: §3.2'deki yol varlıkları
  (`assets.rs` var, std 4 dosya var) tek başına kredi değildir; madde kapısı ayrıca denetlenir.

## 4. Entegratör sonrası yeniden-denetim listesi (sırayla, atlamadan)

Önkoşul: 99 şerit indi, ağaç entegratör dosyaları dışında temiz. Son yüzdeyi yalnız
entegratör yazar; şerit "bitti" demesi kredi üretmez.

1. **Dondur:** `git rev-parse HEAD` (yeni taban) ve ölçüm tarihini kaydet. `git status --short`
   temizliğini doğrula; commit'siz artık varsa sayıya katma/katma kararını yazıya dök (K7).
2. **Ham kutular:** §5'teki Python bloğunu ROADMAP + `docs/arsiv/roadmap-2026-12-*.md` için
   koş; `[x]`/`[ ]`/`[~]` sayılarını yaz. Ham oran başlık değildir, yalnız çapraz kontroldür.
3. **Eski betik ham ekseni:** `pwsh assets/readme/make-progress.ps1` (`-Svg` **olmadan**)
   çıktısını aynen al. Grup bitmiş/toplam değerleri durak tablosuna işle; eski ağırlıkların
   sonucunu (%24,5/%26,5 çizgisi) başlık yerine **yazma** (K3). Grafik yalnız adım 9'da.
4. **Değişen kutuların diff'i:** `git diff <eski-taban-6db0324>..HEAD -- docs/ROADMAP.md docs/arsiv/`
   ile kapanan/açılan/tilda olan her grubu listele. Her grup için **kendi kapısını** oku
   (madde satırındaki "Test:" / "oyunda" ifadesi). Kapı dolmadan kutu kredi alamaz.
5. **Kanıt dosyası denetimi (madde madde):** Her kapanan grup için HEAD ağacında göster:
   golden kasa yolu (`input.uw` + beklenen dosyalar), test dosyası yolu (`#[test]` içeren
   `.rs`), kit-derlemesi testi yolu, ya da imzalı CHECKUP `Sonuç:` satırı (tarih+taban ile).
   Gösterilemeyene 0,30 tavan (kural 4). "oyunda denenmedi" metni taraması yap, bulunanlara
   0,80 tavanı uygula: `git grep -n "oyunda denenmedi" HEAD -- docs/ROADMAP.md docs/arsiv/`.
6. **Merdiven atama:** Her gruba L0–L5'ten en yüksek **kanıtlı** basamağı ver; belirsizde
   alt basamak. Aynı test/golden yolunun iki durağa yazılmadığını listeyle doğrula (kural 2);
   `<ID>k` bölmelerini ebeveyn grupta say (kural 7); `[~]`ları dışarıda bırakma.
7. **Kapsama ayrı eksen:** §5'teki `covers:` tekilleştirmesini yeniden koş (önekler:
   `op.`, `hook.ti_*`, `game_hook.game_start`, tablo-eylem; K5). `docs/coverage-gold.txt`
   yorum-dışı satırlarını say (bugün 3). Kitli makinede `uw coverage` gerçek çıktısını al;
   altın hücre = golden + doluluk + altın-dosya üçlüsü (üçü de dosyada). Kapsama oranını
   başlığa **ekleme**. Paydaları (op/kanca/tablo hücre sayıları) o günkü envanter komutuyla
   yeniden ölç; eski oranları tarihsiz kopyalama.
8. **Topla:** Durak kredisi = grup kesirlerinin kanıt-düzeltmeli ortalaması (yazılmamış
   duraklarda yalnız adlandırılmış artifact için §3'teki gibi kısmi kredi, süresi dolan düşer).
   Başlık = Σ(ağırlık × kredi)/100, çekirdek = Σ(S–D)/45'in yüzdesi. Yuvarlama 1 ondalık
   (örnek: 34,576 → %34,6). **Aralık:** alt uç = grup kesri + tavanlar, açık kısmi kredi yok;
   üst uç = işaretli her belirsizlik bir basamak yukarı. İki ucu da yaz.
9. **Köprü:** Eski başlıktan (%34,6) yeniye farkı durak durak listele; her puan artışının
   kanıt yolu + basamağı yanında yazılı olsun. Kanıtı gösterilemeyen fark = 0 (borç K-listesine).
   Dalga 9 adaylarının (§3.4) ve her SAL şeridinin plan hedef kredisinin (plan §§4–8)
   tek tek hükmünü köprüde ver. Ağırlık değiştiyse eski-yeni köprüsü şart; ağırlık yalnız
   sahip onayıyla değişir, değişmediyse §2 tablosu aynen kalır.
10. **Yaz-back (entegratör, sayılar kilitlenince):** (a) `ilerleme-yuzdesi.md` §6'ya yeni
    satır: tarih, taban hash, başlık, aralık, çekirdek, kaydeden, köprü notu;
    (b) `docs/meclis/DEVIR.md`'ye tek satır; (c) README badging satırı + durak tablosu betik
    çıktısıyla; (d) bu dosyanın HARITA satırı (K1 — yoksa `docs_map` kırılır);
    (e) grafik istenirse `make-progress.ps1 -Svg` ve diff'in yalnız `progress.svg` olduğunu doğrula.
11. **Kapılar (sayılar koşum çıktısından):** Kod değiştiyse Katman 3 tam kapı:
    `cargo build --workspace` + `cargo test --workspace`; ayrıca
    `cargo test --test docs_map -p uw_cli`. Geçen/ kalan test sayısını koşum çıktısının
    kuyruğundan al, ezberden yazma. Bilinen istisna (`kit_identity`) hâlâ kırmızıysa
    çıktıda göster ve not et; bless sahibi kararı olmadan dokunma.
12. **Şişirme taraması (son kontrol):** (i) her yüzdede tarih+taban var mı;
    (ii) iki durağa yazılan aynı kanıt yolu var mı; (iii) kanıtsız `[x]` listesi boş mu;
    (iv) `[~]`lar grup kesrinde mi; (v) P/Q/R ağırlığı 0 mı; (vi) başlıkta kapsama
    yüzdesi toplanmış mı (toplanmamış olmalı). Sahibi oyun partisi sonrası Sonuç satırları
    yalnız ilgili maddeleri 0,80 tavanının üstüne (1,00) taşır — hedef hesap onsuz da tutar.

## 5. Ek — bu turda koşulan komutlar (sayıların kaynağı)

```powershell
git rev-parse HEAD                                   # 6db03240f9fe892ce03f43d781abde46f30c36a6
git status --short                                   # 3 commit'siz giriş (sayılmadı)
pwsh assets/readme/make-progress.ps1                 # §3.1 eski-model grup tablosu + %24,5/%26,5 · %57,2/%60,8
git ls-tree -r --name-only HEAD                      # 2002 dosya; desen sayımları §3.2
git grep -h 'covers:' HEAD -- 'crates/*/tests/golden/*/input.uw'   # 28 ayrı etiket (§3.2)
git grep -c '#\[test\]' HEAD -- crates                # toplam oluşum 1851 (geçen sayısı değil)
```

Python ölçüm bloğu (özet; ROADMAP/arşiv kutuları, golden/std/örnek desen sayımları,
`covers:` tekilleştirme, `coverage-gold.txt` yorum-dışı satır, CHECKUP/KNOWLEDGE sayımları,
plan §1 tablo ayrıştırması ve toplamı 34,576):

```python
import pathlib, re, subprocess
def sh(*a): return subprocess.check_output(a, text=True, encoding='utf-8', errors='replace')
files = sh('git','ls-tree','-r','--name-only','HEAD').splitlines()
for p in ['docs/ROADMAP.md'] + sorted(str(x) for x in pathlib.Path('docs/arsiv').glob('roadmap-2026-12-*.md')):
    ls = pathlib.Path(p).read_text(encoding='utf-8').splitlines()
    print(p, 'x=', sum(1 for l in ls if l.startswith('- [x]')),
          'open=', sum(1 for l in ls if l.startswith('- [ ]')),
          'tilde=', sum(1 for l in ls if l.startswith('- [~]')))
labels = set()
for f in files:
    if re.search(r'tests/golden/[^/]+/input\.uw$', f):
        for m in re.finditer(r'covers:\s*(\S+)', pathlib.Path(f).read_text(encoding='utf-8', errors='replace')):
            labels.add(m.group(1).rstrip(','))
print('covers distinct', len(labels))
plan = pathlib.Path('docs/bilgi/v1-yuzde50-saldiri-plani.md').read_text(encoding='utf-8')
rows = [(m.group(1), int(m.group(2)), float('0.'+m.group(3)))
        for m in re.finditer(r'^\| ([A-Z]\d?) \| (\d+) \| \.(\d+) \|', plan, re.M)]
print('baseline total', round(sum(w*c for _,w,c in rows), 3))
```

## 6. K-listesi (entegratöre açık borçlar)

| ID | Borç / risk | Entegratör aksiyonu |
|---|---|---|
| K1 | Bu dosyanın HARITA satırı yok → `docs_map` yetim sayar (bu şeridin kapsamı tek dosya olduğundan eklenmedi) | Adım 10(d): HARITA'ya satır ekle, `docs_map` koş |
| K2 | Aralık %30,4–%38,7 kaynak satırdan (taban `2686219`); `6db0324`'te yeniden hesaplanmadı | Adım 8: iki ucu yeni tabanda hesapla |
| K3 | `make-progress.ps1` eski ağırlıklar (P/Q/R dahil) kullanır; `%24,5/%26,5` başlık sanılabilir | Ham eksen etiketiyle yaz; başlığa karıştırma |
| K4 | Grup sayıları C 12/24, D 11/19 bugün ölçüldü; kredi etkisi hükümsüz | Adım 4–6'da madde madde hüküm ver |
| K5 | `covers:` önekleri `hook.ti_*`/`game_hook.*` biçiminde; eski `ti_*` varsayımı kanca sayısını bozar | Adım 7 sınıflandırması bu öneklerle |
| K6 | Altın 3 hücre (§3.2) doluluk üçlüsüyle bu turda doğrulanmadı | Adım 7: her hücrede golden+ doluluk + altın satırı |
| K7 | Anlık görüntüde 3 commit'siz giriş sayılmadı | Adım 1: temiz ağaç ya da açık dışlama kararı |
| K8 | §3.4 dalga-9 aday iddiaları (sim 148, legacy 55/55 vb.) bu turda kredilendirilmedi | Adım 9 köprüsünde tek tek doğrula ya da 0 bırak |
| K9 | `#[test]` 1851 oluşum sayısıdır, geçen sayısı değildir | Geçen sayısı yalnız koşum çıktısından (adım 11) |
| K10 | Golden "kasa" sayısı tanıma bağlıdır (girdi 153 ölçüldü; cli kasalarında beklenen çok dosyalı) | Adım 5–7'de kasayı koşum/test koşucusunun tanımıyla say |
