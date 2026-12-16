# SAL-E20 kapanış iskeleti — DEVIR/PROGRESS/README taslakları + verim + sahibi partileri

> **Durum: TASLAK (entegratör kapılardan sonra nihai yazıyı yazar).** Bu dosya kapanışın
> kendisidir değil, iskeletidir: §1–§3'teki metinler `docs/meclis/DEVIR.md`,
> `docs/PROGRESS.md` ve `README.md`'ye entegratörce, **ölçülmüş sayılarla** işlenecek.
> Buradaki her `<...>` yer tutucusu kapı/ölçüm çıktısından doldurulur; doldurulmadan
> kopyalanan sayı bu taslağın hatası olur. Kaynak plan:
> `docs/bilgi/v1-yuzde50-saldiri-plani.md` §8 (SAL-E20 satırı: "Kapanış:
> DEVIR/PROGRESS/README + verim analiz + güvenli nokta") ve §9 (sahibi oyun partileri).
> Taban: `6db0324` (saldırı planı commit'i). Başlangıç ölçüsü (plan §1, değişmez taban):
> başlık **%34,6**, çekirdek **%64,1** (`docs/bilgi/ilerleme-yuzdesi.md`).

## 0. Entegratör sırası (özet)

1. §6'daki kapıları koş; sayıların hepsini çıktılardan al.
2. SAL-E19 ölçümünü `docs/bilgi/ilerleme-yuzdesi.md` §6 günlüğüne işle (başlık/çekirdek/aralık).
3. §1 DEVIR taslağını, §2 PROGRESS taslağını, §3 README taslağını yerlerine işle.
4. §7 K1 gereği `docs/HARITA.md`'ye bu dosyanın satırını ekle; `docs_map` kapısını koş.
5. §4 verim checklist'ini sırayla uygula (`kaydet`, gerekirse `analiz`).
6. İngilizce commit mesajı + `git push origin HEAD:main` (güvenli nokta, plan §8).

---

## 1. DEVIR taslağı → `docs/meclis/DEVIR.md` (baştan yazılır, ~50 satır hedefi)

```markdown
# Devir (2026-12-10/11 SAL %50 saldırısı sonrası)

Eski DEVIR blokları: `docs/arsiv/devir-2026-12-06.md`. Okuma sırası: bu dosya →
`docs/BILGI_DIZINI.md`. Ölçüm standardı: `docs/bilgi/ilerleme-yuzdesi.md`
(başlık **%<E19:başlık>** SAL-E19 yeniden denetimiyle, çekirdek %<E19:çekirdek>,
aralık %<E19:alt>–%<E19:üst>; taban %34,6 → hedef %50 hesabı plan §1).
Kapanış iskeleti: `docs/bilgi/sal-e20-kapanis.md`.

## Nerede ne var
- Depo: SAL birleşimi bu yazının commit'iyle `origin/main`'e pushlandı
  (taban `6db0324`, kapanış `<kapanış hash>`).
- **Alt-dalga A (çekirdek kanıt):** <kapıda yeşil kalan SAL-A şeritleri, tek satır>.
- **Alt-dalga B (F+G okuma/döküm):** <...>.
- **Alt-dalga C (H+I motor/boş taban):** <...>.
- **Alt-dalga D (J+K+L varlık/kütüphane/araç):** <...>.
- **Alt-dalga E (M+N+O + kanıt toplama SAL-E18/E19):** <...>.
- **Doğrulama (birleşim kapısı):** <ölçüldü: paket paket karşılaştırma ile —
  örn. "uw_core lib <N>, uw_cli bin <N>, src-tauri <N>, tsc temiz;
  tek bilinen kırmızı: <varsa adı ve nedeni, yoksa 'yok'>">.

## Önce sahibinin cevabı / oyun işleri (CHECKUP.md)
- SAL oyun partileri A–E: `docs/bilgi/sal-e20-kapanis.md` §5 listesi CHECKUP'ta
  sırayla duruyor; her madde ≤2 dk, tek adım.
- `kit_identity` bless: <yapıldıysa sonucu / hâlâ bekliyorsa tek satır>;
  text_color alfa kararı; `.gitignore` wishlist; yerel `master` ff. <her biri için durum>

## Açık maddeler (büyük başlıklar)
- <kapıda düşen ya da ertelenen SAL şeritleri + ROADMAP'te sıradaki durak adımları;
  her biri tek satır, kanıt seviyesiyle>

## Kurallar (kıra)
- Commit mesajları İngilizce. Push ajanın işi, test yeşilken
  (bilinen istisnalar: <ölçüldü>).
- İlerleme yüzdesi yalnız `docs/bilgi/ilerleme-yuzdesi.md` standardıyla;
  tarihsiz yüzde bayattır.
- Dokunma: `docs/VISION.md`, `.evrim/config.json`, `Module_system 1.171/`,
  `crates/uw_lsp/`.
```

## 2. PROGRESS taslağı → `docs/PROGRESS.md` (en üste, kayıt başına ≤5 satır)

```markdown
## 2026-12-1<1> · SAL %50 saldırısı (100 şerit, A–E alt-dalgaları) birleşti
Plan tabanı %34,6'dan (çekirdek %64,1) SAL-E19 yeniden denetimi:
başlık **%<E19:başlık>** (çekirdek %<E19:çekirdek>, aralık %<E19:alt>–%<E19:üst>).
Kapanan/düşen şeritler: <ölçüldü: A <n>/20 · B <n>/20 · C <n>/20 · D <n>/20 · E <n>/20;
düşenler tek tek>. Doğrulama: <ölçüldü: kapı sayıları + tek bilinen kırmızı>.
Sıradaki: <ROADMAP'te sıradaki adım>. Ayrıntı: `docs/bilgi/sal-e20-kapanis.md`.
```

Not (§7 K6): kayıt sayısı 10'u geçerse en eskileri `docs/arsiv/progress-2026-12.md`'ye
taşı (`docs/PROGRESS.md:3` kuralı); taşıma bu kapanış commit'inde yapılırsa commit
mesajında söyle.

## 3. README taslağı → `README.md` (yalnız "Where we are" + zaman çizelgesi; İngilizce)

README İngilizcedir; taslak da öyle. Sayılar elle yazılmaz — §6'daki betik koşumu
verir. Güncellenecek yerler (satır numaraları taban `6db0324`'teki hâli; çapa metinden bul):

1. `progress.svg` grafiği + `alt` metni (`README.md:136`): betikle yenile (§6),
   alt metindeki yüzdeleri betik çıktısıyla aynı koşumda yaz.
2. Paragraf (`README.md:139-143`): başlık/çekirdek/aralık + taban hash + "Next:" cümlesi.
3. Durak tablosu (`README.md:149-161`): her satır betik çıktısından; "current stop"
   kalınlığı gerçek etkin durağa taşınır — tabanda E işaretliydi, aynen bırakma.
4. Test sayısı cümlesi (`README.md:163-164`): aynı sayım yöntemiyle yeniden say;
   kapı çıktısındaki gerçek yeşil/kırmızı durumunu yaz ("green except …" yalnız
   ölçüldüyse).
5. Zaman çizelgesi (`README.md:188` sonrasına yeni satır):

```markdown
| 11 Dec | %50 assault (100 lanes, SAL-A..E) | <only lanes that actually merged at the gate, one clause each — counts from commits, not the plan table> |
```

"Next" cümlesi şablonu (yer tutucular ölçülmüş değerle dolar):

```markdown
Progress is measured by the weighted standard in `docs/bilgi/ilerleme-yuzdesi.md`
(headline **<E19:başlık>% of v1 capability, ~<E19:çekirdek>% of the S–D core**,
evidence re-audit <tarih>, base `<kapanış hash>`, range <E19:alt>–<E19:üst>%).
Next: <next roadmap stop from ROADMAP>. The remaining in-game experiments are in
`docs/CHECKUP.md`.
```

---

## 4. Verim `kaydet`/`analiz` checklist'i (entegratör, bu sırayla)

Tanım kaynağı `py/verim.py` başlığı (satır 11–21) ve argüman listesi (satır 267–273).
`kaydet` zorunlu argümanları `--kota5s` ve `--yontem`'dir; ötekiler tamsayı, varsayılan 0.
Ölçülmemiş geriye dönük kayıt `--tahmini` işaretli olur — kapanış turu ölçülüdür, işaretsiz.

```powershell
# 1) Başlangıç durumu (bu taslağın yazıldığı anda: tur 28, son analizden beri 2 —
#    kapanışta yeniden bak, bu sayıyı kopyalama):
python py/verim.py durum

# 2) Turu kaydet. Değerler:
#    --kota5s        : bu turun (veya pencereler aşıldıysa toplamı) 5 saatlik
#                      kota puanı (get_usage öncesi/sonrası farkı; uydurma yok)
#    --yontem        : verim.py METHODS etiketleri (satır 41–49), virgüllü.
#                      SAL için çekirdek adaylar: alt-ajan-serit (20'lik partiler)
#    --kapanan       : kapıda gerçekten kapanan ROADMAP/SAL maddesi sayısı
#    --deney         : oyunda kanıtlanmış ([DENEY]) davranış sayısı.
#                      Sahibi partileri oynamadıysa 0 — oyun kanıtı uydurulmaz.
#    --hata          : entegrasyonda bulunup düzeltilen derleyici hatası sayısı
#    --test          : yeni test sayısı (kapı çıktısından; plan tablosundan değil)
#    --belge         : arşivlenen/temizlenen belge sayısı
#    --sahibi-bekleme: sahibinden bekleme (birim: önceki kayıtlarla aynı ölçek)
python py/verim.py kaydet --kota5s <ölçüldü> --yontem <etiketler> `
  --kapanan <N> --deney <N> --hata <N> --test <N> --belge <N> `
  --sahibi-bekleme <N> --not "SAL-E20 closing: A-E sub-waves + E19 audit <E19:başlık>"

# 3) kaydet çıktısı `durum` özetini de basar. ANALIZ_ZAMANI (son analizden beri
#    >= 4 tur) görürsen analizi koş — .evrim/otonom/VERIM.md üretilir ve
#    verim.jsonl'a analiz işareti düşer; VERIM.md kapanış commit'ine dahil edilir:
python py/verim.py durum
python py/verim.py analiz
```

Sıra notu: `kaydet`, commit sayısını bir önceki kayıttan beri `git rev-list` ile
sayar (verim.py:166) — tema commit'leri + push sonrası koş, kapanış belge commit'inden
önce koş ki tablo/çıktı o commit'e girebilsin. Aynı tura iki kez `kaydet` koşma
(kilit tur çakışmasını engeller ama çift kayıt puan hesabını şişirir).

## 5. Sahibi CHECKUP parti listesi (plan §9 aynen; entegratör CHECKUP'a işler)

Kural (plan §2 + `docs/CHECKUP.md:233-235`): her parti ~7 madde, her biri ≤2 dakika,
tek adım; başlık = ne + hangi tuş, sonra "Ne değişti", "Beklenen:", boş **Sonuç:**.
Mevcut CHECKUP başlıklarıyla eşleşenler yeniden yazılmaz — entegratör yalnız eksik
olanı ekler ve sırayı korur.

| Parti (plan §9) | Madde | CHECKUP'ta karşılığı (taban `6db0324`) |
|---|---|---|
| **A sonu** | S1 alan+liste+kayıt+wait ekle-yükle | A6-16 "Derle-kaydet-ekle-derle-eski kayıt" (CHECKUP:151) |
| | B-fnv probu | "B3.6 — Betik numarası değişkende" ayrı başlığı var (CHECKUP:167) |
| | C-ui ekranı | SAL-A10 sim prep'inden geliyorsa yeni kısa başlık |
| | D3k-c görev ortası kaydet/yükle | D8-W2/W4 maddeleri (CHECKUP:161-164) ile birleştir ya da ayrı başlık |
| **B sonu** | F-1 köy menüsünü `uw view` çıktısından anlat | yeni başlık (F şeritleri SAL-B01..B10) |
| | Dökülmüş Native ile bir savaş + kaydet/yükle | yeni başlık (SAL-B15/B16 karşılığı) |
| **C sonu** | Boş taban açılışı (I10) | SAL-C10/C20 prep'inden yeni başlık |
| | Kendi `ti_*` kancası oyunda | yeni başlık (SAL-C03..C05) |
| | Presentation galeri bakımı | SAL-C06 sonrası yeni başlık |
| **D sonu** | Kendi modelli kılıç (J-1) | yeni başlık (SAL-D07 J0 prep) |
| | Kendi müziğin (J-2) | yeni başlık (SAL-D04) |
| | Küçük harita (J-3) | yeni başlık (SAL-D05/D06) |
| | Std debug menüsü | yeni başlık (SAL-D11) |
| **E sonu** | Pilot dilim tam akış (N-1) | yeni başlık (SAL-E10) |
| | S1 tam tur | A6 turu (CHECKUP:132) üst başlığı |
| | W2 tick deneyi | D8-W2 (CHECKUP:163) |
| | Kit bless + alfa kararı | Oyun maddesi değil: bless komutu DEVIR'de (`UW_BLESS=1` + `UW_BLESS_PROJECTS`, PowerShell `$env:` ile); alfa = sahip kararı. CHECKUP'a yalnız "bless sonrası kırmızı söndü mü" tek-satır kontrolü |

Entegratör işi: yukarıdaki tabloda "yeni başlık" denen her maddeyi
`docs/CHECKUP.md`'nin son denemeler bölümüne numaralı biçimde ekle; plan §9'un
dışına çıkıp yeni oyun icat etme — madde yoksa tabloya "prep yok, atlandı" yaz.

## 6. Kapı + güvenli nokta komutları (entegratör)

```powershell
# Katman 3 — tam kapı (kod değiştiyse zorunlu; AGENTS.md "Her değişiklikten sonra"):
cargo build --workspace
cargo test --workspace

# Belge/ölçüm katmanı (kapanış commit'i yalnız .md ise bu yeter; HARITA satırı sonrası):
cargo test --test docs_map -p uw_cli

# İlerleme ölçümü — durak tablosu sayılarını buradan al, elle yazma:
pwsh assets/readme/make-progress.ps1
pwsh assets/readme/make-progress.ps1 -Svg   # README progress.svg yenilemesi

# Güvenli nokta (plan §8 "güvenli nokta"; commit mesajları İngilizce):
git push origin HEAD:main
```

Bilinen kırmızılar (tabanda ölçülenler; kapanışta yeniden ölç): `kit_identity`
(E13 digest bayatı, bless sahip kararı — plan §2/§10) ve varsa lane7
default-stack taşması (tabanda da vardı, DEVIR kaydı). İkisi de "yeşil" diye
yazılmaz; DEVIR/PROGRESS taslağındaki `<tek bilinen kırmızı>` yerine gerçek
durum yazılır. Yalnız `.md` değişen kapanış turunda CodeRabbit koşulmaz
(AGENTS.md CodeRabbit bölümü: belge turunda kota koruması).

## 7. K maddeleri (açık hükümler — entegratör bunlara göre yazar)

- **K1 — `docs_map` kırılır:** Bu dosya `docs/HARITA.md`'de satırsız doğdu;
  `crates/uw_cli/tests/docs_map.rs:53-61` haritasız her belgeyi yetim sayar.
  Entegratör kapanış commit'inde bu dosyanın HARITA satırını eklemezse kapı
  kırmızıdır. (Bu şerit HARITA'yı bilerek değiştirmedi; tek-dosya görevi.)
- **K2 — Sayı yasağı:** §1–§3'teki her yer tutucu `<...>` kapı/E19 çıktısından
  dolar. Özellikle: E19 başlık/çekirdek/aralık, paket test sayıları, README
  `#[test]` sayısı, kapanan şerit sayıları (A–E ayrı ayrı). Plan tablosundaki
  hedef krediler (%50 / +24,46) sonuç diye yazılmaz; ölçülen yazılır.
- **K3 — `kit_identity`:** Bless yapılmadıysa kapı "tek kırmızı kit_identity"
  olarak belgelenir (plan §10); bless yapıldıysa `UW_BLESS_PROJECTS` filtresiyle
  hangi projelerin bless'lendiği DEVIR'de tek satır söylenir.
- **K4 — Oyun kanıtı yoksa `deney=0`:** Sahibi partileri (§5) oynanmadıysa verim
  kaydında `--deney 0`; başlık kredisi "oyunda denenmedi" tavanında (.80) kalır.
  %50 hesabı buna dayanmaz (plan §2, §10) ama oyun sonucu varmış gibi yazılmaz.
- **K5 — README grafiği:** `progress.svg` ve alt metni aynı betik koşumundan
  güncellenir; grafik eski yüzdede kalıp metin yenilenirse şablon tutarsız olur.
- **K6 — PROGRESS tavanı:** Kayıt 10'u geçerse eskiler
  `docs/arsiv/progress-2026-12.md`'ye taşınır (`docs/PROGRESS.md:3`).
- **K7 — Kirli taban uyarısı:** Bu taslak yazılırken çalışma kopyasında önceden
  var olan değişiklikler vardı (`crates/uw_core/src/check.rs`,
  `crates/uw_core/tests/flow_run.rs` değişik; `examples/alex/uw/`,
  `examples/probes/override_menu_probe/native.lock`, `yeniduzen-tasari/`
  izlenmeyen). Bunlar SAL-E20'nin işi değildir; entegratör kendi base'inde
  `git status --short` ile doğrulasın, kapanış commit'ine katmasın.
- **K8 — CHANGELOG kapsam dışı:** Bu şeridin görevi yalnız DEVIR/PROGRESS/README
  taslağıdır. Kullanıcıya görünen SAL özellikleri CHANGELOG satırı istiyorsa
  (AGENTS.md proje hafızası) entegratör karar verir; bu taslak CHANGELOG yazmaz.
- **K9 — Sahip kararları kapanışta "yapıldı" olmaz:** `kit_identity` bless,
  text_color alfa kararı, `.gitignore` wishlist, yerel `master` ff ilerletmesi
  hâlâ sahip işiyse DEVIR taslağında öyle yazılır (taban DEVIR:17).
- **K10 — Düşen şeritler dürüstlüğü:** Kapıda düşen SAL şeridi varsa §1/§2'deki
  A–E özetleri "tamamlandı" diye yazılmaz; kapanan/düşen sayıları commit'lerden
  sayılır, düşenlerin nedeni tek satır söylenir (plan §10: güvenli noktadan dönülür).
