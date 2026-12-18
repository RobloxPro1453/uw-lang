# UW için Zed eklentisi

Bu klasör UW (`.uw`) dosyaları için bir Zed geliştirme eklentisidir: sözdizimi renklendirme ve
anahat (`languages/uw/*.scm`), parantez/girinti ayarları (`languages/uw/config.toml`) ve
`uw lsp` dil sunucusu (`src/lib.rs`, `uw` PATH'ten bulunur).

## Kurulum (geliştirme eklentisi)

1. `uw` komutu PATH'te olsun (`uw` çalıştırınca yardım görünmeli). Dil sunucusu `uw` bulunamazsa
   Zed günlüğüne "uw bulunamadı" yazılır; `uw`'yi PATH'e ekleyip Zed'i yeniden başlatın.
2. Zed'de Extensions sayfasını açın (`Ctrl+Shift+X`) veya komut paletinde
   **`zed: install dev extension`** komutunu çalıştırın.
3. **Install Dev Extension** düğmesine basıp bu klasörü seçin: `editors/zed`.
4. Zed Rust eklentisini `wasm32-wasip2` hedefine derler (Rust'u rustup ile kurduysanız hedefi
   kendisi ekler; tree-sitter dilbilgisi için wasi-sdk'yı gerekirse kendisi indirir). İlk kurulum
   bu yüzden biraz sürebilir; ilerlemeyi `zed: open log` günlüğünden izleyebilirsiniz.
5. Bir `.uw` dosyası açın; dil "UW" olarak görünmeli ve `uw lsp` tanıları/tamamlama/anahat için
   çalışmalı.

## Dilbilgisi nereden geliyor? (`repository`, `rev`, `path`)

Zed'ün güncel eklenti belgesine göre (`zed.dev/docs/extensions`, "Developing Language Extensions")
her dil `extension.toml` içinde `[grammars.<ad>]` ile bir tree-sitter deposu bildirir:

```toml
[grammars.uw]
repository = "https://github.com/RobloxPro1453/uw-lang"
rev = "<commit SHA>"
path = "editors/tree-sitter-uw"
```

- `rev` bir commit SHA'sıdır. Yerel geliştirmede `repository` bir `file://` URL'si olabilir; ancak
  Zed grameri yine git ile çeker (`git fetch --depth 1 origin <rev>` + `git checkout <rev>`).
  Yani çalışma ağacındaki **commit edilmemiş** dilbilgisi dosyaları görünmez; `rev` mutlaka
  `editors/tree-sitter-uw/` klasörünü içeren bir commit'i göstermelidir.
- Bu depoda dilbilgisi yeni eklendiği ve bu görevde commit/push yapılmadığı için `extension.toml`
  şu an mevcut HEAD'i (`6a4bb1be…`) gösterir; bu commit yeni dilbilgisi klasörünü içermez.
  `editors/tree-sitter-uw` commit'lenip yayınlandıktan sonra `rev`'i o commit'in tam SHA'sıyla
  güncelleyin (Zed yeniden derlesin diye eklentiyi kaldırıp yeniden ekleyin ya da `zed: open log`
  ile hata varsa dev eklentisini tekrar kurun).
- Commit/push yapmadan yerelde denemek için `editors/tree-sitter-uw` klasörünü içeren bir yerel
  git deposu/klonu hazırlayıp `repository = "file:///C:/tam/yol/klon"` ve `rev` olarak o yerel
  commit'in SHA'sını yazın; `path = "editors/tree-sitter-uw"` kalır.

## Üretilen dosyalar ve testler

`uw words --editor-json` (derleyicinin kapalı kelime sözleşmesi + kit sözlüğü + `std`) tek
kaynaktır. Zed sorguları ve VS Code grameri elle düzenlenmez:

```sh
python tools/gen_editor_assets.py            # üret
python tools/gen_editor_assets.py --check    # güncel mi? (bayatsa "Üreteci çalıştır" der)
```

Tree-sitter dilbilgisi `editors/tree-sitter-uw/` altındadır (`grammar.js`, üretilmiş `src/`).
Test: `cd editors/tree-sitter-uw` sonra `tree-sitter test` (CLI yoksa
`npx --yes tree-sitter-cli@0.25.10 test`). Zed arayüzü ve dil sunucusu hakkında daha fazla ayrıntı
için `zed.dev/docs/extensions` ve `zed.dev/docs/extensions/languages` sayfalarına bakılabilir.
