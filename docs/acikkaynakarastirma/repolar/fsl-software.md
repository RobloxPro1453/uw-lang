# fsl.software (getsentry/fsl.software)

> **Özet:** Functional Source License (FSL) resmî tanıtım sitesinin kaynağı: statik HTML/CSS sayfası ve `FSL-1.1-MIT` / `FSL-1.1-ALv2` lisans metni şablonları. Çalıştırılabilir kod/kütüphane değil; deponun kendisi için `LICENSE` dosyası yok ve GitHub API lisansı `null` döndürüyor — site içeriği kopyalanamaz, yalnız lisans karşılaştırma metni olarak okunur. UW lisansı PolyForm-Noncommercial-1.0.0 olarak kalır; **P2**.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/getsentry/fsl.software> · <https://fsl.software/> |
| Son commit | 2026-05-29, `85f3fc7` (`git log -1`: `2026-05-29 14:17:15 -0400`, "Remove company logos (they belong on fair.io)"; GitHub API `pushed_at=2026-05-29T18:17:31Z`, `stars=217`, `forks=16`, `archived=false`, oluşturma 2023-08-11; erişim 2026-12-18) |
| Lisans | Depo için **belirsiz / lisans dosyası yok**: `LICENSE` yok, GitHub API `license: null`. Depodaki lisans şablonları `FSL-1.1-MIT` ve `FSL-1.1-ALv2` adını taşır (SPDX: `FSL-1.1-MIT`, `FSL-1.1-ALv2`); FSL, OSI onaylı açık kaynak değil, Fair Source lisans ailesidir (`index.html:120-133`, `README.md:1-13`). Bu şablonlar depo içeriği için kullanım izni değil, başka yazılımlara uygulanacak lisans metnidir. Erişim: 2026-12-18. |
| Klon | `_yerel/acikkaynakarastirma/repolar/fsl-software/` — SHA `85f3fc7ed6d487a49b70dc2d02e2790fd6242467` (`git log -1`) |
| Dil / boyut | HTML/CSS/Markdown; klonda 24 dosya: `index.html` (10.375 bayt), `style.css`, 5 şablon (2 etkin + 3 yönlendirme `index.html`), 10 SVG logo + 3 JPG + 2 WebP; GitHub `size=2284` KB; varsayılan dal `main`, dil `HTML` |
| Öncelik | **P2** — yalnız lisans stratejisi karşılaştırma referansı; UW'ye katacağı kod yok, lisans değişikliği sahibinin kararıdır |

## Ne yapar (kanıtlı)

- **Site:** `fsl.software` GitHub Pages sitesidir (`CNAME` içeriği `fsl.software`, `README.md:9-13`). `index.html` tek sayfadır: "What?" bölümü FSL'i "converts to Apache 2.0 or MIT after two years" diye tanıtır (`index.html:32-40`); şablon bağlantıları `FSL-1.1-ALv2` ve `FSL-1.1-MIT`'e gider (`index.html:48-63`); FAQ bölümü `index.html:80-215` arasındadır. Dışarıdan gelen logo dosyaları `logos/` altındadır; son commit şirket logolarını kaldırmıştır (`85f3fc7`).
- **Eski sürüm şablonları:** `FSL-1.0-Apache-2.0.template.md/index.html`, `FSL-1.0-MIT.template.md/index.html` ve `FSL-1.1-Apache-2.0.template.md/index.html` birer meta-refresh yönlendirmesidir (`/FSL-1.1-MIT.template.md` ya da karşılığı); gerçek şablon metni değildir. Etkin iki şablon `FSL-1.1-MIT.template.md` (4.329 bayt) ve `FSL-1.1-ALv2.template.md` (3.856 bayt).
- **FSL 1.1 şartları (metinden):**
  - "Competing Use" tanımı: yazılımın yerine geçen, satıcının sunduğu başka ürün/hizmetin yerine geçen veya aynı/benzer işlevi sunan ticari ürün/hizmette kullanmak yasak (`FSL-1.1-MIT.template.md:30-41`).
  - İzin verilen amaçlar: şirket içi kullanım, ticari olmayan eğitim, ticari olmayan araştırma ve lisanslı müşteriye sunulan profesyonel hizmetler (`:43-53`).
  - Yeniden dağıtımda koşulların kopyası/bağlantısı eklenir ve telif bildirimleri kaldırılmaz (`:67-70`); patent lisansı karşılıklı saldırıda sona erer (`:56-63`); marka lisansı verilmez (`:81-85`).
  - **Gelecek lisansı:** her sürümün kullanıma sunulduğu tarihten **ikinci yıldönümünde** otomatik olarak MIT (`FSL-1.1-MIT.template.md:88-93`) ya da Apache-2.0 (`FSL-1.1-ALv2.template.md:88-95`) geçerlidir; iki yıl sürüm başına işler (`index.html:204-210`).
  - FSL adı altında değişim lisansı değiştirilemez; Apache-2.0 veya MIT dışına çıkılamaz (`index.html:192-202`).
- **Kod yapısı:** derlenen, çalışan bir kütüphane/CLI/uygulama yoktur; sadece statik site ve Markdown şablonları vardır. Test, CI, paket yöneticisi ya da sürüm etiketi yoktur; tek commit geçmişiyle klonlanmıştır (shallow).

## Lisans ve kod alınabilir mi

- **Deponun kodu/içeriği alınamaz:** depo kökünde `LICENSE`/`COPYING` yoktur ve GitHub API `license: null` döndürür; bu nedenle `index.html`, `style.css`, görseller ve README için lisans belirsizdir → kopyalanamaz (UW kuralı: lisans belirsizse yalnız fikir/format/yerleşim referansı).
- **FSL şablonları** kendi başlarına lisans metnidir (yazılıma uygulanmak üzere tasarlanmıştır), kod değildir. UW'ye FSL şablonu eklemek/uygulamak lisans değişikliği olur; bu rapor önermez, karar yalnız sahibindir. UW şu an **PolyForm-Noncommercial-1.0.0** lisansındadır.
- FSL ile PolyForm-NC aynı şey değildir: FSL şirket içi ticari kullanıma izin verir ama "Competing Use"ı yasaklar ve sürüm başına 2 yıl sonra Apache/MIT'e açılır; PolyForm-NC ise ticari kullanımı baştan sınırlar ve süreli açılmaya sahip değildir. Karar gerekiyorsa hukuki inceleme ayrı iştir.

## UW'ye somut kazanç

- **Kod/crate kazancı yok.** UW derleyicisi, Studio, `uw_sim` veya paketleme için alınacak bir bileşen içermez.
- **Lisans belgesi/karşılaştırması için referans:** İleride README/`NOTICE` ya da lisans SSS'sinde "neden PolyForm-NC, neden FSL değil" sorusu gündeme gelirse `fsl.software` sayfasındaki tanımlar (Competing Use, sürüm başına 2 yıl, izin verilen amaçlar) ve iki şablonun farkı (`MIT` vs `ALv2` değişim lisansı) doğrudan birincil kaynaktır. Bu, mevcut kodda hiçbir özellik/bug kapatmaz.
- **Ürünle ilgili somut fayda:** UW'nin lisansını değiştirme niyeti olmadıkça sıfırdır; arşivde "lisans aileleri" tema notunun (`notlar/17-license-i18n.md:26`) birincil kaynak doğrulaması olarak kalır.

## Maliyet (gün)

- **0 gün** — yalnız okuma/referans. Entegrasyon, bağımlılık veya uyarlama işi yoktur.
- Sahibi ileride FSL/başka lisans seçeneklerini gerçekten tartmak isterse bu bir geliştirme maliyeti değil, ayrı bir hukuki/ürün kararıdır (bu araştırmanın kapsamı dışında).

## Riskler ve tuzaklar

- **Lisans karışıklığı:** Depoda `LICENSE` olmaması, "içinde FSL şablonu var → depo da FSL'dir" yanılgısına yol açabilir. API `license: null` ve dosya listesi bunu açıkça çürütür; site içeriği kopyalanmamalıdır.
- **"Open source" etiketi yanlış olur:** FSL, OSI onaylı açık kaynak değildir; Fair Source/source-available olarak anılmalıdır (`index.html:120-133`). UW lisans metni/README'sinde FSL "açık kaynak lisansı" diye tanıtılmamalıdır.
- **Sürüm başına tarih takibi:** FSL'nin 2 yıl kuralı sürüm/commit başına işlediğinden, gerçek bir benimsemede hangi sürümün hangi tarihte açıldığını izlemek gerekir; bu, basit "tek lisans metni" yönetiminden daha karmaşıktır. Bu raporda hukuki yorum yapılmadı.
- **Bakım/güncellik:** Site 2026-05-29'da son kez güncellenmiş; sürüm etiketi, değişiklik günlüğü veya test yoktur. Sayfadaki ifadeler ürün lisansı için tek başına hukuki dayanak sayılmamalıdır.
- **Küçük ama dikkat:** `FSL-1.0-*` dosyaları gerçek şablon değil yönlendirmedir; eski sürüm metni aranırken yanlış dosyaya bakılabilir.

## Öneri

**Yalnız referans / şimdilik geç.** İlk somut adım: hiçbir kod veya lisans dosyası değiştirilmez; UW lisansı PolyForm-Noncommercial-1.0.0 olarak kalır. Yalnız lisans tartışması açıldığında bu rapordaki `index.html` ve iki şablon bağlantısı birincil kaynak olarak okunur; FSL/başka lisans kararı sahibinin açık talebiyle ayrı hukuki inceleme işine bırakılır.
