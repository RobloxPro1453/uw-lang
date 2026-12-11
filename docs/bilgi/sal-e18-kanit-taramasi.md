# SAL-E18 — Kanıt taraması (coverage-gold + CHECKUP Sonuç + golden dizinleri)

> Durum: SAL-E18 şeridi çıktısı (plan §8, `docs/bilgi/v1-yuzde50-saldiri-plani.md:157-179`).
> Taban: `6db0324`. Ölçüm HEAD ağacından (`git ls-tree` / `git show HEAD:`) alındı; paralel
> şeritlerin çalışma-ağacı değişiklikleri ve izlenmeyen (untracked) golden dizinleri sayılmadı.
> Bu dosya **yeni başlık yüzdesi önermez**: `docs/coverage-gold.txt` ve
> `docs/bilgi/ilerleme-yuzdesi.md` bu şeritte değiştirilmedi; uygulama SAL-E19'da entegratöründür.

## 1. Yöntem ve komutlar

| Tarama | Komut özeti | Sonuç aşağıda |
|---|---|---|
| Altın hücreler | `git show HEAD:docs/coverage-gold.txt`, yorum dışı satırlar | §2 |
| CHECKUP sonuç yuvaları | `git show HEAD:docs/CHECKUP.md`, `Sonuç` içeren satırlar sınıflandı | §3 |
| Golden kasalar | `git ls-tree -r --name-only HEAD -- crates`, `/tests/golden/*/input.uw` | §4 |
| Golden `covers:` hücreleri | her `input.uw` içinde `covers:` etiketleri tekilleştirildi | §4 |
| Durak kutuları | `git show HEAD:docs/ROADMAP.md`, `## <Durak>` bölümleri içinde satır-başı `- [x]` / `- [ ]` / `- [~]` | §5 |

`uw coverage --json` bu turda koşulamadı: kirli çalışma ağacında paralel şerit değişikliği
`crates/uw_decomp/src/project/core_layout.rs:199` E0308 derleme hatası verdi (bkz. K2).
Bu yüzden kapsama sayıları statik `covers:` taramasındandır; `coverage.rs` kuralı gereği
etiket, beklenen çıktıda kanıtlanmadan sayılmadığından bunlar **üst sınır**dır
(`docs/bilgi/ilerleme-yuzdesi.md` §4.4).

## 2. `docs/coverage-gold.txt` — 3 altın hücre, 3'ü de golden'da

Yorum dışı satır sayısı **3** (dosya başlığı: `docs/coverage-gold.txt:1-13`):

| Hücre | Kanıt kaynağı (dosyanın kendi gösterdiği) | Golden `covers` içinde? |
|---|---|---|
| `menus.new` | `docs/CHECKUP.md:50-52` tüccar denemesi ("Sonuç: çalıştı") | evet (`new_menu/input.uw`) |
| `hook.ti_on_agent_spawn` | `docs/KNOWLEDGE.md:10-13` [DENEY] 2026-11-22 | evet (`kind_agent_field_range/input.uw`) |
| `op.display_message` | `docs/KNOWLEDGE.md:21` [DENEY] 2026-11-15 | evet (birden çok kasa) |

Yakın kaçışlar (dosya başlığındaki kural gereği altın **değil**, §2.1):
`menus.override` (E11 oyun sonucu kısmi), `scripts.hook` ve `game_hook.game_start`
(golden silver var, hücreyi doğrudan gösteren oyun kaydı yok).

## 3. CHECKUP Sonuç satırları — 53 yuva: 4 dolu, 49 boş

`Sonuç` geçen satır toplamı **56**; bunlardan 3'ü yönerge metnidir
(`CHECKUP.md:5`, `:211`, `:233-234`), gerçek sonuç yuvaları **53**'tür:

| Yuva türü | Toplam | Dolu | Boş |
|---|---:|---:|---:|
| Tek başına `- **Sonuç:**` satırları (`:28,34,37,46,52,130,180`) | 7 | 4 | 3 (`:37,130,180`) |
| Numaralı madde içi `Sonuç:` (`:136-155,161-165,186-190,196-197,203-207,213-215,221-222-223,229-231`) | 46 | 0 | 46 |
| **Toplam** | **53** | **4** | **49** |

Dolu 4 satır (hepsi eski bölümlerde; 2026-12-10 gece sayfalarındaki 46 satırın **hiçbiri dolu değil**):

| Satır | Bölüm | İçerik özeti | Kanıt yönü |
|---|---|---|---|
| `:28` | E11 override menü (`:20`) | Kamp menüsü açıldı, yazı çıktı; "yolculuğa devam" metni değişmedi | kısmi — `menus.override` altın olamaz |
| `:34` | Override metin cevabı (`:30`) | Envanter/tüccar parası "N UW denars" olmadı | olumsuz — kanıt değil, açık bug |
| `:46` | D `wait` (`:39`) | `wait` çalıştı; `wait 1 day` 6 saat erken bitti (düzeltme `:43`'te, doğrulama açık) | karma |
| `:52` | Tüccar modu (`:48`) | "çalıştı" | olumlu — `menus.new` altınının kaynağı |

Başlığında durak kodu olmayan boş bölümler (atıf E19'un kararı, bkz. K3):
veda 5 (`:182-190`), yoldaş partisi 5 (`:199-207`, prob henüz yok), şirket 3 (`:209-215`),
kayıt numaraları 3 (`:225-231`). İçeriğe göre atfedilebilenler §5'te `*` ile işaretli:
BRF 2 (J), alex HUD 3 (C6.2; `ilerleme-yuzdesi.md` §6 kaydı), `uw log` notu 1 (L, `:37`).

## 4. Golden dizinleri — 153 kasa; 28'i `covers:` taşıyor, 125'i taşımıyor

HEAD ağacında `crates/*/tests/golden/*/input.uw`:

| Crates | Kasa (`input.uw`) |
|---|---:|
| `uw_core` | 125 |
| `uw_cli` | 28 |
| **Toplam** | **153** |

`covers:` etiketi taşıyan kasa **28**, taşımayan **125**. Tekilleştirilmiş hücre **28**:
op 14, `ti_*` hook 3, `game_*` hook 1, tablo-eylem 10. Hücreler:
`dialogs.new, factions.override, game_hook.game_start, hook.ti_before_mission_start,
hook.ti_on_agent_hit, hook.ti_on_agent_spawn, items.like, menus.new, menus.override,
op.assign, op.call_script, op.change_screen_map, op.display_message, op.eq, op.ge, op.gt,
op.party_is_active, op.party_relocate_near_party, op.store_agent_hit_points,
op.troop_add_gold, op.troop_set_type, op.try_begin, op.try_end, parties.like,
scripts.hook, simple_triggers.new, skills.override, troops.like`.

Altın kesişimi: 3 altın hücrenin **3'ü de** bu 28 hücre içinde (§2 tablosu) — altın ekseni
bugünkü haliyle tutarlı. Buna karşılık 125 kasanın etiketsiz olması, durak bazında golden
atıfının `covers` üzerinden yapılamaması demektir (K5).

## 5. Durak bazında kanıt tablosu (ölçülmüş)

Kredi sütunu yeni hesap değildir: son denetim `ilerleme-yuzdesi.md` §6,
2026-12-10 W8-7 satırı (%34,6). Kutu sütunu bu turda HEAD `ROADMAP.md`'den sayıldı
(ana dosya toplamı: 43 `[x]` / 76 `[ ]` / 1 `[~]` — A0'un 53 kapanan kutusu arşiv dosyasında,
ana dosyada A0 bölümü boştur). CHECKUP sütunu yalnız başlığında durak kodu olan ya da
içerikle açıkça atfedilebilen (`*`) bölümleri sayar; atıfsız 16 boş yuva K3'tedir.
Coverage sütunu çapraz eksendir, başlığa toplanmaz (`ilerleme-yuzdesi.md` §3).

| Durak | Ağırlık | Son kredi (W8-7) | ROADMAP x/açık/~ | CHECKUP Sonuç dolu/boş | `covers` hücre atfı | Altın hücre |
|---|---:|---:|---|---|---|---|
| S | 1 | .500 | 2/2/0 | 0/0 | — | — |
| A0 | 3 | .900 | 0/0/0 (arşivde 53x) | 0/0 | — | — |
| A | 4 | .242 | 1/21/1 | 0/20 (A6, `:132-155`) | — | — |
| B0 | 4 | .656 | 2/4/0 | 0/1 (S0 sim, `:122-130`) | — | — |
| B | 8 | .780 | 6/8/0 | 0/1 (B3.6 fn, `:167-180`) | — | — |
| C | 6 | .642 | 4/12/0 | 0/3* (alex HUD, `:217-223`) | — | — |
| E | 11 | .652 | 18/9/0 | 3/0 (`:28` kısmi, `:34` olumsuz, `:52` olumlu) | tablo-eylem 10 (`scripts.hook` dahil) | `menus.new` |
| D | 8 | .600 | 7/8/0 | 1/5 (`:39-46` karma; D8 `:157-165` boş) | — | — |
| F | 6 | .100 | 0/0/0 (madde yok) | 0/0 | — | — |
| G | 9 | .250 | 0/0/0 (madde yok) | 0/0 | — | — |
| H | 8 | .120 | 0/0/0 (madde yok) | 0/0 | op 14; `ti_*` 3 + `game_*` 1 (E ile arası belirsiz) | `op.display_message`, `hook.ti_on_agent_spawn` |
| I | 8 | .000 | 0/0/0 (madde yok) | 0/0 | — | — |
| J | 4 | .020 | 0/0/0 (madde yok) | 0/2* (BRF, `:192-197`) | — | — |
| K | 4 | .000 | 0/0/0 (madde yok) | 0/0 | — | — |
| L | 5 | .290 | 3/7/0 | 0/1* (`uw log` notu, `:37`) | — | — |
| M | 5 | .000 | 0/0/0 (madde yok) | 0/0 | — | — |
| N | 4 | .000 | 0/0/0 (madde yok) | 0/0 (veda 5'i atıfsız, K3) | — | — |
| O | 2 | .030 | 0/5/0 | 0/0 | — | — |

## 6. K maddeleri (entegratör / E19 kararı gerekenler)

- **K1 — HARITA satırı eksik:** bu dosya `docs/HARITA.md`'ye kayıtsız; `docs_map` testi için
  entegratör aynı commit'te satır eklemeli (bu şerit yalnız bu dosyayı yazdı).
- **K2 — `uw coverage` koşulamadı:** kirli ağaçta `uw_decomp` E0308 (`core_layout.rs:199`,
  paralel şerit değişikliği). Temiz birleşim ağacında entegratör `uw coverage --json`
  koşup silver/gold sayısını otoriter ölçmeli; §4 sayıları üst sınırdır.
- **K3 — Atıfsız CHECKUP boşlukları:** veda 5, yoldaş partisi 5, şirket 3, kayıt numaraları 3
  = 16 boş yuva durak kodu taşımıyor. E19 bunları durağa atamalı ya da atıfsız bırakmalı.
- **K4 — Altına yakın ama eklenemez hücreler:** `menus.override` (kısmi sonuç, `CHECKUP.md:28`),
  `scripts.hook`, `game_hook.game_start` (silver var, doğrudan oyun kaydı yok). Ekleme ancak
  hücreyi doğrudan gösteren yeni CHECKUP/KNOWLEDGE kaydıyla olur; karar entegratör/sahibin.
- **K5 — Etiketsiz golden kasalar:** 153 kasanın 125'i `covers:` taşımıyor; durak bazında
  golden atfı için test dosyası okuması gerekir (E19 kapsamı).
- **K6 — Olumsuz/kısmi dolu sonuçlar kredi değildir:** `:28` (kısmi), `:34` (olumsuz),
  `:46` (zamanlama hatası) denenmiş-ama-geçmemiş kayıtlardır; E19 bunları "oyunda" basamağına saymamalı.
- **K7 — İzlenmeyen kasalar dışarıda:** tarama anında çalışma ağacında görülen 5 izlenmeyen
  `regalloc_*` golden dizini HEAD sayımına girmedi; birleşim tabanında yeniden sayılmalı.
- **K8 — Bu dosya yüzde değiştirmez:** başlık hesabı, `coverage-gold.txt` ve
  `ilerleme-yuzdesi.md` güncellemesi SAL-E19 (entegratör) işidir; burada yalnız ölçülmüş
  kanıt envanteri vardır.
