# Cyberpunk-Modding-Docs (CDPR-Modding-Documentation/Cyberpunk-Modding-Docs)

> **Özet:** Cyberpunk 2077 modlama topluluğunun GitBook tabanlı dev dokümantasyon deposu; yükleme sırası/çakışma davranışı için iyi bir tasarım karşılaştırması, ancak lisansı olmadığından metin/kod alınmaz, yalnız fikir ve iş akışı referansıdır.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/CDPR-Modding-Documentation/Cyberpunk-Modding-Docs> (erişim: 2026-12-18) |
| Son commit | 2026-12-18, `6e9dc4b` (GitHub API `repos/CDPR-Modding-Documentation/Cyberpunk-Modding-Docs`: `pushed_at=2026-12-18T15:50:05Z`, 53 yıldız, 2.197 commit; klon `git log -1`: `2026-12-18 15:50:00 +0000`, "GITBOOK-2413: CCXL Piercings") |
| Lisans | **Belirtilmemiş / lisanssız** — GitHub API `license.spdx_id=null`; `/license` uç noktası 404; 5.086 dosyalık ağaçta `LICENSE`/`LICENCE`/`COPYING`/`NOTICE` adlı dosya yok; `commits?path=LICENSE` 0 sonuç. Erişim: 2026-12-18 |
| Klon | `_yerel/acikkaynakarastirma/repolar/cyberpunk-modding-docs/` — SHA `6e9dc4bedecbdc936d1f5d81dc34484c99a350ad` (`git log -1`; **kısmi klon:** `git clone --filter=blob:none --no-checkout --depth 1`; tam klon büyük boyut nedeniyle iptal edildi, içerik `git show HEAD:<yol>` ve GitHub API ile okundu) |
| Dil / boyut | Ağırlıklı Markdown (GitBook) + medya; GitHub dil etiketi Redscript (örnek mod kodları), GitHub boyutu 3.491.654 KB (~3,4 GB); 5.086 izlenen dosya, 622 `.md` (`modding-guides` 299, `for-mod-creators-theory` 231, `for-mod-creators` 34, `for-mod-users` 23, `.gitbook` 18, diğer 17); `SUMMARY.md` 65.637 bayt |
| Öncelik | **P1** — mod yükleme sırası/çakışma ve dokümantasyon yapısı için tasarım referansı; lisanssız olduğundan kod/uygulama çıkarılamaz |

## Ne yapar (kanıtlı)

- **Depo bir GitBook wiki dışa aktarımıdır:** `README.md:1-25` frontmatter `description` ile başlar; okuyucuya "Coming from github? We're editing on GitBook these days!" diyerek asıl düzenlemenin `wiki.redmodding.org/cyberpunk-2077-modding/` adresinde yapıldığını söyler. Kökte `SUMMARY.md` (65.637 bayt), `.gitbook/` (18 `.md` + görseller), `_example_mods_and_templates/`, `bot/`, `modding-guides/`, `for-mod-creators-theory/`, `for-mod-users/`, `the-wiki/` gibi klasörler vardır.
- **İçerik dağılımı (commit `6e9dc4b` ağaç listesi):** 622 Markdown sayfasının 299'u `modding-guides` (alt başlıklar: world-editing 69, vehicles 54, npcs 41, items-equipment 39, animations 30…), 231'i `for-mod-creators-theory` (files-and-what-they-do 50, references-lists-and-overviews 49, core-mods-explained 34, modding-tools 34, 3d-modelling 25…), 23'ü `for-mod-users`. `.gitbook/assets/` altında 3.324 PNG, 765 JPEG, 78 WebP gibi binlerce medya dosyası vardır; bu yüzden depo ~3,4 GB'dır.
- **Yükleme sırası davranışı:** `for-mod-users/users-modding-cyberpunk-2077/load-order.md` (yazım 22 Kas 2023, son güncelleme 10 Kas 2026, satır 11) şunları belgeler:
  - `.archive` modları `Cyberpunk 2077/archive/pc/mod` içinde **ASCII alfabetik** sırayla yüklenir (satır 51); çakışma dosya bazındadır ve "dosyayı ilk değiştiren kazanır" (satır 32).
  - `modlist.txt` `archive/pc/mod` içinde bulunursa oyun arşivleri bu dosyadaki sıraya göre yükler; belge bunu "Delete this file and save yourself from a world of pain" diye uyarır (satır 66, örnek satır 73).
  - REDmod klasörleri `Cyberpunk 2077/mods` altında **kesinlikle `/archive/pc/mod` sonrasında** ve ASCII alfabetik yüklenir (satır 88); REDmod adı klasör, archive adı dosya adına göre sıralanır (satır 92).
  - TweakXL `r6/tweaks` dosyaları sözlük sırasıyla yüklenir, son yüklenen kazanır: `z_tweak.yaml`, `y_tweak.yaml`'ı yener (satır 116).
- **`for-mod-creators-theory`/`for-mod-users`:** REDmod kullanımı (`for-mod-users/users-modding-cyberpunk-2077/redmod/usage.md`, "Conflicts and Load Order" bölümü) dosya bazlı çakışma, açık yükleme sırası ve deploy iş akışını anlatır; kullanıcı rehberleri mo2/vortex, sorun giderme, log okuma, Linux/macOS modlama gibi sayfalar içerir.
- **Kod değil doküman:** 622 Markdown sayfası ve örnek şablonlar ağırlıklı içeriktir; 5.086 dosyanın yalnız küçük bir kısmı örnek mod/script'tir. Bu incelemede derleme/test çalıştırılmadı; repo bir yazılım projesi değil, GitBook wiki'sidir.

## Lisans ve kod alınabilir mi

- **Hiçbir metin veya kod kopyalanamaz.** GitHub API lisansı `null`, lisans uç noktası 404, depoda lisans dosyası yok ve `LICENSE` geçmişi boş. Dokümantasyon telifi varsayılan olarak yazarlarında kalır; ek taraflara örnek/mod dosyaları için de açık izin yoktur.
- UW PolyForm-Noncommercial-1.0.0 kuralına göre: **yalnız fikir, davranış gözlemi, iş akışı ve yerleşim referansı** alınabilir; sayfa metinleri, tablolar, görseller veya örnek dosyalar UW deposuna kopyalanmaz. Bağlantı verilerek atıf yapılabilir; gerekirse özgün şartname metni sıfırdan yazılır.

## UW'ye somut kazanç

- **Mod yükleme sırası / çakışma tasarımı:** UW'nin mod paketi ve birleştirme (`.uwpack`, mod merger, Studio mod listesi) tasarımında "dosya bazlı ilk/son kazanan", ASCII deterministik sıralama, katman türleri arasında sabit öncelik (archive → REDmod), açık sıra dosyasının (`modlist.txt`) kırılganlığı ve kullanıcıya "hangi mod kazandı" gösterme ihtiyacı gibi kararlar için gerçek motor gözlemi sunar. RAPOR'daki "deterministik tie-break, overlay kazananının mod adını gösterme, explicit order dosyasının riskini değerlendirme" maddesiyle örtüşür.
- **Dokümantasyon/UX kalıbı:** `SUMMARY.md` tabanlı içindekiler, sayfa başı `description`, "yazım/son güncelleme + yazar" satırı ve `for-mod-users` / `for-mod-creators` ayrımı; UW kullanıcı belgeleri, yardım paneli veya Studio içi dokümantasyon gezintisi için düzen fikri olarak kullanılabilir (metin kopyalanmadan).
- **Dil/örnek:** Sayfa yapısında kullanıcı (mod kuran) ve geliştirici (mod yazan) yollarının ayrılması, UW `uw docs`/Studio yardım içeriği planında "iki kitle, iki giriş yolu" ilkesi için referanstır.
- **Hangi eksik kapanır:** Doğrudan bir crate/komut kodlamaz; UW'nin henüz olgunlaşmamış mod sıralama/çakışma ve kullanıcı dokümantasyonu kararlarında dış emsal sağlar.

## Maliyet (gün)

- **~0,5 gün (belge/inceleme):** Tam klon 3,4 GB olduğu için boşuna indirilmemeli; `load-order.md`, `redmod/usage.md`, `SUMMARY.md` ve README gibi birkaç dosya GitHub/raw veya blob'suz klonla okunur. Yazılım bağımlılığı veya uyarlama maliyeti yoktur; bu inceleme için klon zaten blob'suz alınmıştır.

## Riskler ve tuzaklar

- **Lisanssızlık:** En büyük risk, serbestçe kopyalanabilir sanıp metin/tablo/örnek almak; lisans dosyası hiç eklenmemiş ve GitHub API `null` diyor.
- **Boyut ve gürültü:** ~3,4 GB'ın çoğu GitBook görselleri ve eski/artan sayfalardır; tam klon yavaş/pahalıdır, `--filter=blob:none --no-sparse` ile ağaç listesi alınmalıdır. Ağaç listesi yüzünden `git ls-tree -l` blob boyutu için uzak sunucuya fetch tetikleyebilir; bu incelemede bu komut kesildi.
- **Oyun-özel davranış:** Cyberpunk 2077'ye (REDmod/TweakXL/ArchiveXL) özgüdür; Warband'ın `.txt` tablo modeliyle doğrudan eşleşmez. Buradaki sıralama kuralları UW'ye olduğu gibi "kanıt" diye taşınmamalı, yalnız tasarım ilhamı olmalıdır.
- **GitBook dışa aktarımı:** HTML tablolar/`{% hint %}` blokları gibi üretilmiş biçimler vardır; sayfa yazarı/güncelleme tarihi GitBook tarafından yönetilir, repo içi tutarlılık beklenmemelidir.

## Öneri

**Yalnız referans (fikir/iş akışı); kod veya metin kopyalama.** İlk somut adım: `load-order.md` ve `redmod/usage.md`'deki kurallardan kendi cümlelerinizle çıkarılmış kısa bir "yükleme sırası gereksinim listesi" (ASCII sıralama, dosya bazlı çakışma, katman önceliği, `modlist.txt` riski, açık sıra dosyası değerlendirmesi) çıkarıp UW mod merger/tasarım notlarına girdi yapmak; bunu UW deposuna alıntı metin olarak değil özgün madde listesi olarak yazmak. Kod alımı yoktur.
