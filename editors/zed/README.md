# UW için Zed eklentisi

## Hızlı kurulum (2 dakika, bu bilgisayar)

1. Depo klasöründe (`universal_warband`) PowerShell'de bir kez çalıştır:
   `uw install-editor zed --local-grammar`
   (PATH'teki `uw` bu seçeneği bilmiyorsa: `.\target\debug\uw.exe install-editor zed --local-grammar`).
   Eklentinin bir kopyası `%LOCALAPPDATA%\Zed\uw-dev-extension` klasörüne konur; renk kuralları
   (dilbilgisi) GitHub'dan değil bu depodan alınır, internet ya da push gerekmez.
2. Zed'i aç → `Ctrl+Shift+X` (Extensions) → **Install Dev Extension** → şu klasörü seç:
   `%LOCALAPPDATA%\Zed\uw-dev-extension` (adres çubuğuna yazabilirsin).
   İlk seferde Zed 1–2 dakika derler (Rust ve dilbilgisi; gereken araçları kendisi indirir).
3. `examples/company/main.uw` dosyasını aç: kod renkli görünmeli, sağ altta dil **UW** yazmalı.
   Bir satırı boz (ör. `player.fly_to_the_moon(3)`) ve **kaydet** → satırın altı kırmızı çizilir.
   `F12` → tanıma git; yazarken öneriler gelir. Fareyle üstünde durunca açıklama ve yazarken
   (kaydetmeden) çıkan tanılar `uw` 0.3.1'den yeni bir sürüm ister (kurulu `uw` 0.3.1 yalnız
   kaydedince denetler).

Sorun olursa: komut paletinde `zed: open log`. Dil sunucusu `uw` komutunu PATH'ten bulur; başka bir
`uw.exe` kullanmak için Zed ayarına (`settings.json`) şunu ekle:
`"lsp": { "uw-lsp": { "binary": { "path": "C:/tam/yol/uw.exe" } } }`.
Dilbilgisini değiştirip commit ettikten sonra 1. adımı yeniden çalıştır, Extensions'ta UW → **Rebuild**.

Bu klasör UW (`.uw`) dosyaları için Zed geliştirme eklentisidir:

- `languages/uw/config.toml`: dil adı (`UW`), `.uw` uzantısı, yorum, sekme, parantez ve girinti ayarları.
- `languages/uw/*.scm`: renklendirme, parantez eşleme, girinti ve anahat sorguları
  (`tools/gen_editor_assets.py` üretir; elle düzenlenmez).
- `src/lib.rs`: `uw lsp` dil sunucusunu çalışma alanının PATH'inden başlatır. `uw` yoksa
  "uw not found: add the `uw` executable to PATH and restart Zed" hatası verir.
- `extension.toml`: eklenti künyesi, dilbilgisi deposu (`[grammars.uw]`) ve dil sunucusu.
- Dilbilgisi kaynağı: bu depodaki `editors/tree-sitter-uw/` klasörü (`grammar.js` ve
  üretilmiş `src/`).

## Gereksinimler

- Zed.
- Dil sunucusu (`uw lsp`) için `uw` komutu PATH'te olmalı (`uw` çalıştırınca yardım görünmeli).
  `uw` yoksa `.uw` renklendirmesi çalışır, dil sunucusu özellikleri çalışmaz; `uw`'yi PATH'e
  ekleyip Zed'i yeniden başlatın.
- Geliştirme eklentisini derlemek için Rust'ın rustup ile kurulu olması gerekir. Zed,
  `wasm32-wasip2` hedefini kendisi ekler; tree-sitter dilbilgisini derlemek için gereken
  wasi-sdk'yı da kendisi indirir (hazır kurulumu `WASI_SDK_PATH` ile gösterebilirsiniz).
  İlk kurulum bu yüzden biraz sürebilir.

Kaynak: <https://zed.dev/docs/extensions/developing-extensions>

## 1. Yerel kurulum (geliştirme eklentisi)

### Tek komutla kurulum: `uw install-editor zed`

Depo kökünde (bir UW checkout'unda) şunu çalıştırın:

```sh
uw install-editor zed
```

Komut, Zed'in `zed: install dev extension` ile yaptığı bağlantının aynısını kurar: bu depodaki
`editors/zed` klasörünü Zed'in kullanıcı klasöründeki `extensions/installed/uw-lang` yoluna
bağlar (Unix'te dizin sembolik bağı, Windows'ta junction; yönetici hakkı gerekmez). Rust köprüsü
ve tree-sitter dilbilgisi bu komutla derlenmez; Zed eklentiyi açılışta ya da **Rebuild** ile
kendisi derler.

- Zed açıksa eklentiyi otomatik yeniler; `extension.wasm` henüz yoksa Extensions sayfasında
  (`Ctrl+Shift+X`) UW eklentisinin yanındaki **Rebuild** düğmesine basın ya da
  `zed: install dev extension` ile `editors/zed` klasörünü seçin.
- `--source <klasör>`: `editors/zed` yerine başka bir eklenti klasörü kullanır.
- `--data-dir <klasör>`: Zed kullanıcı klasörünü belirtir (Windows'ta varsayılan
  `%LOCALAPPDATA%\Zed`, Linux'ta `$XDG_DATA_HOME/zed` ya da `~/.local/share/zed`, macOS'ta
  `~/Library/Application Support/Zed`).
- `--print` / `--dry-run`: hiçbir şey yazmadan doğrular ve planı gösterir.
- `--replace`: `installed/uw-lang` gerçek bir klasörse (yayınlanmış UW eklentisi) onu silmek
  yerine zaman damgalı yedeğe taşıyıp geliştirme eklentisini bağlar.
- Komut `extension.toml` içindeki `[grammars.uw]` `rev` değerini ve dilbilgisini doğrular.
  Yayınlanmış `https://...` deposunda `rev` dilbilgisini içeren commit değilse, önce dilbilgisini
  commit edip push edin ve `python tools/update_zed_rev.py` ile `rev`'i güncelleyin (bkz. §2–§4).
- Dilbilgisi yerel `file://` deposundan gelecekse `editors/zed/extension.toml` içindeki
  `repository` ve `rev`'i §3'teki gibi geçici olarak ayarlayıp yine bu komutu kullanabilirsiniz.
- `uw` PATH'te değilse komutu derlenmiş ikilinin tam yoluyla çalıştırın; `.uw` dosyalarında
  `uw lsp` özellikleri için `uw`'nin Zed'in gördüğü PATH'te olması yine gerekir.

### Elle kurulum (Zed arayüzü)

1. `uw` komutunun PATH'te olduğundan emin olun.
2. Zed'de Extensions sayfasını açın (`Ctrl+Shift+X`) ya da komut paletinde
   **`zed: install dev extension`** komutunu çalıştırın.
3. **Install Dev Extension** düğmesine basıp bu klasörü seçin: `editors/zed`.
4. Zed Rust eklentisini `wasm32-wasip2` hedefine, tree-sitter dilbilgisini de wasi-sdk ile
   WebAssembly'ye derler. İlerlemeyi ve hataları `zed: open log` günlüğünden izleyin; ayrıntılı
   günlük için Zed'i terminalden `zed --foreground` ile başlatın (Windows'ta `Zed.exe --foreground`).
5. Bir `.uw` dosyası açın; dil "UW" olarak görünmeli, renklendirme ve anahat çalışmalı;
   `uw lsp` tanıları, tamamlama ve hover için çalışmalı.

Zed'in yayınlanmış sürümü de kuruluysa, geliştirme eklentisi kurulurken yayınlanmış sürüm
kaldırılır ve Extensions sayfasında "Overridden by dev extension" yazar.

## 2. Dilbilgisi nereden geliyor? (`repository`, `rev`, `path`)

`extension.toml` içindeki `[grammars.uw]` bölümü dilbilgisini bildirir:

```toml
[grammars.uw]
repository = "https://github.com/RobloxPro1453/uw-lang"
rev = "<commit SHA>"
path = "editors/tree-sitter-uw"
```

Zed belgesine göre `repository` dilbilgisinin yükleneceği depodur, `rev` o depodaki bir Git
sürümüdür (bir commit SHA'sı) ve yerel geliştirmede `repository` bir `file://` adresi de
olabilir: <https://zed.dev/docs/extensions/languages> ("Grammar" bölümü).

Zed'in kaynak kodu (`checkout_repo` ve `compile_grammar`) bu adresi şöyle kullanır
(<https://github.com/zed-industries/zed/blob/main/crates/extension/src/extension_builder.rs>):

- Dilbilgisini `editors/zed/grammars/uw/` klasörüne `git init`, `git remote add origin <repository>`,
  `git fetch --depth 1 origin <rev>`, `git checkout <rev>` ile çeker ve derler.
- `path` bu depo köküne göre dilbilgisi klasörünü gösterir; orada `src/parser.c` (Zed'in derlediği
  dosya) ve `grammar.js` bulunmalıdır.
- `editors/zed/grammars/` git'ten çıkarılmış, `.gitignore`'daki bir derleme önbelleğidir.

Bundan çıkan sonuçlar:

- `rev` **tam bir commit SHA'sı** olmalıdır ve o commit depoda (yayında GitHub'da, dal üzerinden
  erişilebilir biçimde) bulunmalıdır; push edilmemiş bir SHA Zed'in çekmesini engeller.
- Zed dilbilgisini git'ten çektiği için çalışma ağacındaki **commit edilmemiş** dilbilgisi
  dosyaları görünmez. Önce `editors/tree-sitter-uw/` değişikliklerini commit edip push edin.
- `repository` adresini değiştirirken (ör. `https://...` ile `file://...` arasında) eski
  `editors/zed/grammars/` klasörünü silin: Zed klasör varsa içindeki `origin` adresinin yeni
  adresle aynı olmasını şart koşar, farklıysa kurulum hata verir.

## 3. Yerel dilbilgisi seçeneği: `file://` (commit/push beklemeden)

Dilbilgisi değişikliğini GitHub'a push etmeden ya da çevrimdışı denemek istediğinizde grameri
yerel bir git deposundan yükleyebilirsiniz. Bu yol yalnız bu bilgisayarda çalışır; yayına
giden `extension.toml` içinde asla `file://` bırakılmaz.

1. İçinde `editors/tree-sitter-uw/` klasörü bir commit'e kayıtlı olan yerel bir git deposu
   hazırlayın. Ana depoya dokunmadan örnek (PowerShell):

   ```powershell
   New-Item -ItemType Directory -Force C:\temp\uw-grammar-local\editors | Out-Null
   Copy-Item -Recurse -Force .\editors\tree-sitter-uw C:\temp\uw-grammar-local\editors\tree-sitter-uw
   Set-Location C:\temp\uw-grammar-local
   git init
   git add .
   git commit -m "Local UW grammar for Zed"
   git rev-parse HEAD
   ```

   Son komutun yazdırdığı tam SHA'yı kopyalayın. Yerel dilbilgisi deposunda her değişiklik
   yaptığınızda yeniden `git add .`, `git commit` yapıp yeni SHA'yı `rev`'e yazmanız gerekir;
   Zed çalışma ağacını değil, `rev`'deki commit'i çeker.

2. `editors/zed/extension.toml` içindeki `[grammars.uw]` bölümünü geçici olarak şöyle yapın:

   ```toml
   [grammars.uw]
   repository = "file:///C:/temp/uw-grammar-local"
   rev = "<1. adımdaki git rev-parse HEAD SHA'sı>"
   path = "editors/tree-sitter-uw"
   ```

   Windows yolunu `file:///C:/...` biçiminde, eğik çizgiyle yazın (üç eğik çizgi + sürücü
   harfi). TOML'da ters bölü kaçış olduğu için `file://C:\...` kullanmayın. `path` aynı kalır,
   çünkü yerel depoda da dilbilgisi `editors/tree-sitter-uw` altında.

3. `editors/zed/grammars/` klasörü önceki `https://...` kurulumundan kaldıysa silin.
   Ardından geliştirme eklentisini yeniden kurun: `zed: install dev extension` komutunu
   çalıştırıp `editors/zed` klasörünü seçin. Günlük: `zed: open log`.

4. Yayın ya da paylaşılan commit öncesinde `repository` alanını geri alın:
   `https://github.com/RobloxPro1453/uw-lang`. Buna bağlı `rev`'i yayınlanmış commit'e
   aşağıdaki betikle güncelleyin ve `editors/zed/grammars/` klasörünü yine silin.

## 4. Yayında `rev` güncelleme: tek komut

Dilbilgisi commit'i push edildikten sonra depo kökünde çalıştırın:

```sh
python tools/update_zed_rev.py
```

Betik `git rev-parse --verify HEAD^{commit}` ile hedef commit'i bulur, bu commit'in
`[grammars.uw] path` altında `grammar.js` ve `src/parser.c` dosyalarını içerdiğini doğrular ve
`editors/zed/extension.toml` içinde yalnız `rev` satırını atomik olarak (geçici dosya + ad
değiştirme) günceller. Dilbilgisi klasöründe commit edilmemiş değişiklik varsa ya da hedef
commit dilbilgisini içermiyorsa hiçbir şey yazmadan hata verir. Betik **commit ve push
yapmaz**; dilbilgisini commit edip push ettikten sonra çalıştırın, `extension.toml`
değişikliğini ayrıca gözden geçirip commit edin ve push edin.

- `--rev <ref>`: `HEAD` yerine başka bir dal/etiket/commit'i `git rev-parse` ile çözer.
- `--dry-run`: yalnız ne değişeceğini yazar, dosyaya dokunmaz.
- `--check`: yazmadan mevcut `rev`'in tam SHA olduğunu, yerelde bulunduğunu ve dilbilgisini
  içeren bir commit olduğunu doğrular. Ağa bağlanmaz; commit'in uzak depoya push edilmiş
  olduğunu denetlemez. `--rev <ref>` ile birlikte (`--check --rev HEAD` gibi), mevcut `rev`
  ayrıca `<ref>`'in çözdüğü commit'e eşit olmalıdır; bu, `rev` yeni güncellendikten sonra
  doğrulamak içindir (extension.toml ayrıca commit edilince `HEAD` ilerler ve eşitlik bozulur).
- Dosya yazıldıktan sonra `editors/zed/grammars/` klasörünü silip geliştirme eklentisini
  yeniden kurun (`zed: install dev extension`, `editors/zed`). `repository` değiştiyse silmek
  zaten zorunludur.

`file://` yerel deposu kullanırken `rev`'i o depoda `git rev-parse HEAD` ile kendiniz
güncellersiniz; betik ana depodaki `editors/zed/extension.toml` için çalışır.

## 5. Zed kayıt defterine yayın (zed-industries/extensions)

Zed belgesindeki yayın akışı ve ön koşullar:

- Geliştirme eklentisini, gönderilecek commit'te Zed içinde elle deneyin.
- Eklenti herkese açık bir Git deposunda olmalıdır; `zed-industries/extensions` deposuna
  iletilen PR eklentiyi `extensions/<eklenti-id>` altında alt modül (HTTPS adres, dal
  üzerindeki commit) olarak ekler. `extension.toml` depo kökünde değilse PR'daki
  `extensions.toml` girdisinde `path` alt klasörü gösterir; bu depo için `path = "editors/zed"`.
  Girdideki `version`, `extension.toml` içindeki `version` ile aynı olmalıdır (`0.1.0`).
- Eklenti kimliği kebab-case olmalı, `zed` ya da `extension` kelimelerini içermemeli ve
  sağladığı dili göstermelidir: `uw-lang`.
- Dil sunucusu eklentiye gömülmez; kullanıcının ortamından (PATH) bulunur. UW eklentisi bunu
  yapar, ek Rust kodu yalnız dil sunucusu için vardır.
- Kullanıcıya görünen metinler İngilizce olmalıdır (`extension.toml` `description` alanı ve
  `src/lib.rs` hata mesajı İngilizcedir).
- **Lisans:** Zed kayıt defteri eklenti klasöründe kabul edilen bir lisans dosyası ister:
  Apache 2.0, BSD 2/3, CC BY 4.0, GPLv3, LGPLv3, MIT, Unlicense ya da zlib. Dosya adı
  `LICENSE`/`LICENCE` ile başlamalı ve eklenti alt klasördeyse **eklenti klasöründe**
  (`editors/zed/LICENSE`) bulunmalıdır; depo kökündeki lisans alt klasör için sayılmaz. Bu
  deponun kök lisansı PolyForm-Noncommercial-1.0.0'dır ve Zed'in kabul listesinde yoktur;
  resmi kayıt defterine yayından önce sahibinin `editors/zed/LICENSE` için kabul edilen bir
  lisans kararı vermesi gerekir.

Kaynaklar:

- Yayın ön koşulları: <https://zed.dev/docs/extensions/publishing/prerequisites>
- Lisans kuralları: <https://zed.dev/docs/extensions/publishing/license-requirements>
- Yayın rehberi: <https://zed.dev/docs/extensions/publishing/publishing-guide>

## 6. Üretilen dosyalar, testler ve lisans notu

Editör varlıklarının iki tek kaynağı vardır; hiçbir üretilmiş dosya elle düzenlenmez:

- `uw words --editor-json` (derleyicinin kapalı kelime sözleşmesi + kit sözlüğü + `std`):
  VS Code grameri (`editors/vscode/syntaxes/uw.tmLanguage.json`), Zed'in `highlights.scm` ve
  `brackets.scm` dosyaları ve Studio'nun `uwTokens.json` buradan üretilir.
- `editors/tree-sitter-uw/queries/indents.scm` ve `outline.scm`: Zed'in
  `editors/zed/languages/uw/indents.scm` ve `outline.scm` dosyaları bu ortak sorgulardan
  üretilir. `outline.scm` `@name`/`@item` yakalamalarını aynen taşır. `indents.scm` dosyasındaki
  nvim-treesitter yakalamaları Zed biçimine çevrilir: iç içe `@indent.begin` / `@indent.end`
  → `@start` / `@end` (üst düğüme `@indent` eklenir), `@indent.branch` → `@outdent`;
  Zed'de karşılığı olmayan `@indent.ignore` kuralı atlanır. Kaynak sorguyu değiştirip üreteci
  yeniden çalıştırın; üretici kaynakları UTF-8 okur, CRLF/LF farkını yok sayar ve çıktıyı her
  platformda LF satır sonuyla atomik yazar.

```sh
python tools/gen_editor_assets.py            # üret
python tools/gen_editor_assets.py --check    # güncel mi? (bayatsa "Üreteci çalıştır" der)
python tools/gen_editor_assets.py --check --uw target/debug/uw.exe   # ikili yolu belirtmek için
```

`--check` hem `uw words --editor-json` hem de `editors/tree-sitter-uw/queries/` kaynak sorguları
değiştiğinde bayatlığı bayt düzeyinde yakalar.

Tree-sitter dilbilgisi `editors/tree-sitter-uw/` altındadır (`grammar.js`, üretilmiş `src/`).
Komutları o klasörde çalıştırın:

```sh
npx --yes tree-sitter-cli@0.25.10 test
npx --yes tree-sitter-cli@0.25.10 query -q ../../editors/zed/languages/uw/highlights.scm ../../examples/merchant/main.uw
npx --yes tree-sitter-cli@0.25.10 query -q ../../editors/zed/languages/uw/brackets.scm ../../examples/merchant/main.uw
npx --yes tree-sitter-cli@0.25.10 query -q ../../editors/zed/languages/uw/indents.scm ../../examples/merchant/main.uw
npx --yes tree-sitter-cli@0.25.10 query -q ../../editors/zed/languages/uw/outline.scm ../../examples/merchant/main.uw
```

Dilbilgisi artık sözcük düzeyi değil, dilin tamamını ayrıştırır; `test/corpus/` altındaki
25 test desteklenen her yapıyı kapsar ve `../../examples/` altındaki bütün `.uw` dosyaları
hatasız ayrıştırılır. Tree-sitter'in ortak sorguları `editors/tree-sitter-uw/queries/`
altındadır (`folds.scm`, `indents.scm`, `outline.scm`, `textobjects.scm`); Zed'in
`languages/uw/indents.scm` ve `outline.scm` dosyaları bunlardan, `highlights.scm` ve
`brackets.scm` dosyaları `uw words --editor-json` sözlüğünden `tools/gen_editor_assets.py`
tarafından üretilir.

`tree-sitter.json` yalnız dilbilgisi aracının okuduğu künyeyi taşır (`name`, `scope`, `path`,
`file-types`); Zed sorguları eklentinin `languages/uw/*.scm` dosyalarından gelir. Dilbilgisi
`tree-sitter-cli` 0.25.10 (MIT) ile üretilir; Rust eklentisinin tek bağımlılığı
`zed_extension_api = "0.7.0"` (Apache-2.0) olup kopyalanmış GPL/lisanssız üçüncü taraf kodu
yoktur.

## 7. Sorun giderme

- `uw not found: ...`: `uw` PATH'te değil ya da Zed eski PATH ile açılmış; PATH'i düzeltip Zed'i
  yeniden başlatın.
- `failed to fetch revision <rev> ...`: `rev` uzak depoda yok (commit/push edilmemiş) ya da
  `repository` yanlış. Yerelde `python tools/update_zed_rev.py --check` commit'i ve
  dilbilgisini doğrular; commit'in push edildiğini ayrıca GitHub'dan denetleyin.
- `grammar directory ... already exists, but is not a git clone of '...'`: `repository` adresi
  değişmiş; `editors/zed/grammars/` klasörünü silip geliştirme eklentisini yeniden kurun.
- Dilbilgisi değişiklikleri görünmüyor: dilbilgisi commit edilmiş ve `rev` o commit'i gösteriyor
  olmalı; `editors/zed/grammars/` klasörünü silip yeniden kurun ve açık `.uw` dosyasını
  yeniden yükleyin.
- Ayrıntılı günlük: `zed: open log`; daha ayrıntılısı için terminalden `zed --foreground`.
