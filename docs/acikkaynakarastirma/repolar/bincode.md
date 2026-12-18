# bincode

> **Özet:** GitHub deposu **arşivlenmiş** ve içinde yalnızca SourceHut'a taşındığını söyleyen 8 satırlık bir `README.md` var; **hiç kaynak kod, test veya LICENSE dosyası yok**. GitHub API lisansı `null`, klonda tek dosya `README.md`. crates.io'daki `bincode 3.0.0` paketi `MIT` bildirir, fakat bu GitHub deposunda doğrulanacak kod bulunmadığından UW için değeri yalnız "arşivlenmiş/boş repo" dersi ve snapshot formatında sürüm başlığının UW'nin kendi zarfında tutulması gerektiği uyarısıdır; **P2 / şimdilik geç**, bağımlılık olarak alınmaz.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/bincode-org/bincode> (README birincil geliştirme merkezi olarak <https://sr.ht/~stygianentity/bincode/> adresini gösteriyor) |
| Son commit | 2025-08-15, kısa `5565ee1` (`git log -1`: `2025-08-15 13:21:35 +0200`, mesaj "Goodbye Github"; GitHub API `pushed_at=2025-08-15T11:21:51Z`, `archived=true`, `default_branch=trunk`, `language=null`, `license=null`, `size=0`, 3.059★; erişim 2026-12-18) |
| Lisans | **GitHub deposunda lisans yok / belirsiz** — API `license=null`; klonda `LICENSE` dosyası yok (tek dosya `README.md`). Ek kanıt: crates.io API `bincode 3.0.0` için `license="MIT"` ve `created_at=2025-12-16` der (`2.0.1` 2025-03-10, `2.0.0` 2025-03-06, hepsi MIT); ilk SourceHut sayfa yanıtında `licenses/MIT` bağlantılı MIT rozeti görüldü, sonraki erişim go-away engeline takıldı. **GitHub deposunda korunacak kod olmadığından kopyalama sorusu doğmaz; paket kullanılacaksa lisans crates.io/SourceHut paketinden ayrıca doğrulanmalıdır.** |
| Klon | `_yerel/acikkaynakarastirma/repolar/bincode/` — SHA `5565ee164515ccc5161b66c7f573b905336ba1ef` (`git log -1`, tam klon `--depth 1`); çalışma ağacında yalnız `README.md` (491 bayt) |
| Dil / boyut | Dil yok: `git ls-tree -r --name-only HEAD` **1 dosya** (`README.md`), `git show --stat HEAD` "1 file changed, 8 insertions(+)"; 0 kaynak dosya, 0 test |
| Öncelik | **P2** — kaynak kod/test yok, repo arşivli; yalnız tarihsel/format uyarısı, canlı bağımlılık adayı değil |

## Ne yapar (kanıtlı)

- **Depo fiilen boş bir taşınma notudur:** `README.md` (tek dosya) kısa bir açıklama dışında kod içermez; README'de "This repo has migrated to [sourcehut](https://sr.ht/~stygianentity/bincode/) as its primary development hub. Go there for any future code updates." yazar ve gerekçe olarak GitHub'ın üretken yapay zekâ entegrasyonuna yönelik itirazı gösterir. `git log` yalnız `5565ee1 Goodbye Github` commit'ini gösterir; `git show --stat` 8 ekleme/tek dosyadır. GitHub API `archived=true`, `size=0`, `language=null`, `license=null`, `default_branch=trunk` döndürür.
- **Önceki kod bu klonda yoktur:** Çalışma ağacında Rust kaynağı, test, `Cargo.toml`, `LICENSE` veya örnek bulunmaz (`rg --files`/`ls` yalnız `README.md`). Dolayısıyla bu rapor deponun geçmiş sürümlerindeki encoder/decoder davranışını, format ayrıntılarını veya test iddialarını bu klondan **doğrulayamaz**.
- **crates.io kaydı (depo dışı ikinci kaynak):** `https://crates.io/api/v1/crates/bincode` yanıtı en yeni sürüm `3.0.0`, `license="MIT"`, yayın `2025-12-16`, `yanked=false`; sıradaki `2.0.1` ve `2.0.0` da MIT. Paket kaynağı GitHub deposundan değil, README'nin işaret ettiği SourceHut geliştirme merkezinden yayımlanıyor görünmektedir; ancak bu raporda SourceHut kaynak ağacı klonlanmadı.
- **SourceHut erişimi:** `https://sr.ht/~stygianentity/bincode/` sayfasına ilk istekte MIT lisans rozeti (`licenses/MIT`) görüldü; ardından site istekleri `git.sr.ht` üzerinde `go-away` engeline yönlendirdi. Bu nedenle SourceHut'taki güncel commit, kod yapısı, test ve "geliştirme durdu" iddiası bu raporda **doğrulanamadı**. `docs/acikkaynakarastirma/notlar/12-vm.md:41,58` notlarındaki "upstream geliştirmeyi durdurdu, format başlık/şema sürümü sağlamaz" değerlendirmesi bu incelemede koddan teyit edilmedi; yalnız tarihsel not olarak durur.

## Lisans ve kod alınabilir mi

- **Kopyalanacak kod yok.** GitHub deposunda `LICENSE` dosyası yok ve API `license=null`; klonda yalnız `README.md` bulunur. Lisanssız/belirsiz repo kuralı gereği bu depodan hiçbir kod alınmaz; zaten kod da yoktur.
- **crates.io `3.0.0` paketi `MIT` bildirir** (crates.io API), SourceHut sayfasında da MIT rozeti görülmüştür. Ancak bu, GitHub deposundaki bir lisans dosyasıyla kanıtlanmamıştır; projeye bağımlılık eklenmesi gerekiyorsa seçilecek tam sürümün lisans metni paket kaynağından/SourceHut'tan ayrıca teyit edilmelidir. Bu raporun önerisi bağımlılık olarak almamaktır.
- README'nin kendisi telif/lisans beyanı içermez; alıntılanacak bir lisans metni yoktur. Yalnız depo bağlantısı ve taşınma gözlemi aktarılır.

## UW'ye somut kazanç

- **Doğrudan kod/kütüphane katkısı yok.** GitHub deposu tek README'den oluştuğu için UW'nin `uw_sim` snapshot/save formatına bu klondan alınabilecek encoder/decoder, test korpusu veya şema yoktur.
- **Kavramsal kazanç (negatif ders):** Snapshot/save formatı seçilirken serializer'ın kendi başına şema sürümü/başlık sağlamasına güvenilmemelidir; UW kendi zarfında (format sürümü, oyun/kit sürümü, RNG/tick durumu, bütünlük kontrolü) alanlarını açıkça saklamalıdır. `notlar/12-vm.md`'deki değerlendirme de bincode'u "header/schema version sağlamaz, yalnız format örneği" diye P2'ye koyar; bu raporda upstream kod bulunmadığından yalnız bu tasarım ilkesi tekrarlanır, iddia "kanıtlanmış format özelliği" olarak sunulmaz.
- **Bakım dersi:** Birincil geliştirme GitHub dışına taşındığında GitHub aynası arşivlenip boşaltılabilir; UW için bağımlılık seçiminde depo sağlığı ve lisansın kaynak ağacında görünür olması kabul ölçütü olmalıdır.

## Maliyet (gün)

- **0 gün (yalnız 5–10 dakikalık doğrulama).** Klon zaten tek README; incelenecek kod yok. Bu repoya dayalı bir yatırım önerilmez.
- **Alternatif snapshot bağımlılığına geçilirse** (bu rapor kapsamı dışında, ayrı aday incelemesiyle): `uw_sim` snapshot zarfı ve serde/postcard gibi seçeneklerin lisans/bakım doğrulaması ~0,5–1 gün tasarım + ~2–4 gün uygulama/test. bincode özelinde 0 gün kod uyarlama maliyeti yoktur.

## Riskler ve tuzaklar

- **Arşivli ve boş GitHub deposu:** `archived=true`, `size=0`, tek README; GitHub'ı kaynak sanan bir bağımlılık/araç zinciri kırılır. README'nin kendisi "future code updates" için SourceHut'a yönlendirir.
- **Lisans belirsizliği:** GitHub'da lisans yok (`license=null`); crates.io `3.0.0` MIT dese de bunu GitHub deposundaki bir `LICENSE` doğrulamaz. Lisansı belirsiz repolarda kod kopyalanamaz; bu repoda kod da yoktur.
- **Upstream erişimi/doğrulaması:** SourceHut sayfası go-away engeline takıldı; güncel durum, commit'ler, testler ve "geliştirme durdu" notu bağımsız teyit edilemedi. Notlardaki format iddiaları (şema sürümü sağlamaz vb.) bu incelemede kodla kanıtlanmadı.
- **crates.io–GitHub sürüm farkı:** GitHub'daki son commit 2025-08-15 iken crates.io'da `3.0.0` 2025-12-16'da yayımlanmıştır; iki kaynak aynı içerik değildir. "GitHub'daki lisans" diye crates.io metadata'sını sunmak yanıltıcı olur.
- **Format riski (notlardan):** `notlar/12-vm.md` bincode'un şema/sürüm başlığı sağlamadığı ve upstream gelişiminin durduğu uyarılarını taşır; bu uyarılar bu raporda doğrulanamadı ama UW snapshot formatı için zaten kendi açık sürüm zarfını tasarlamayı gerektirir.

## Öneri

**Şimdilik geç / yalnız tarihsel referans (P2).** İlk somut adım: `uw_sim` snapshot/save formatı gündeme geldiğinde bu repoyu aday listesinden çıkarmak (arşivli, kodu ve lisansı GitHub'da yok); snapshot zarfı için açık `format_version`, `kit_version`, `tick`, `rng_state` ve bütünlük alanlarını UW'nin kendi tipinde tanımlamak ve bakımlı, lisansı net bir serileştirici adayını ayrı bir belgede karşılaştırmak. bincode bağımlılık olarak eklenmez.
