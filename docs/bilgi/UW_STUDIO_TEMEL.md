# UW Studio — Tauri Temeli (2026-12-09 kararı)

> Sahibinin kararı: egui kabuğu atıldı, **Tauri v2 + web ön yüz** geldi. Tek-exe şartı kalktı (Studio büyük program; ağırlık kabul, ama o ağırlık premium hisse çevrilir). Performans kritik değil — derleyici zaten ayrı `uw` süreci, o hızlı.

## Neden (8 araştırma ajanı, kaynaklarıyla)

| Konu | Sonuç |
|---|---|
| egui kabukları | `egui_dock`/`egui_tiles` olgun ama editör tavanı düşük; Zed/Lapce kod kopyalanamaz (GPL/uyumsuz), fikir alınır |
| egui dışı alternatifler | Tauri v2 artık meşru aday (WebView2 Win11'de hazır); Slint/Iced editörsüz, gpui GPL tuzaklı, Lapce fork eziyeti |
| VS Code tasarım dili | Dark Modern jetonları (hex) veri olarak alındı — kod kopyalanmadı. Aktiflik çubuğu 48px, durum çubuğu 22px/12px |
| Kod editörü | Monaco = VS Code'un editörünün kendisi; egui tarafında eşdeğeri yok |
| Photocraft | MIT/Apache ama **çatallı egui** üzerinde tam uygulama; kod kopyalanamaz. Ölçülen güncel akış (2026-12-10): HWND gömme sahibinin makinesinde çalışmadı → Photocraft **kendi ayrı penceresinde** açılır (birincil yol); yerleşik fabric hızlı editörü ikinci cephedir, DDS hattı bizdedir |
| Warband araçları | Rust BRF ayrıştırıcısı yok, OpenBRF GPL-2. Temiz yol: Swyter'ın **Unlicense** BRF şablonesinden kendi ayrıştırıcımız. Grid'ler `.txt`'e değil UW IR'ına bağlanır |
| 3B | egui içinde three-d/glow yolu vardı; Tauri'de aynı iş Three.js'le ucuzlar — BRF paneli faz 2 |
| Modülerlik | VS Code workbench kavramı: panel kaydı + komut kaydı + workspace klasörü + CLI köprüsü (NDJSON) |

## Seçilen yığın

- **Kabuk:** Tauri v2 (Rust arka uç) + React 19 + TypeScript + Vite
- **Paneller:** `dockview` (VS Code tarzı sekmeli/bölünebilir düzen), **Monaco** (`uw` dili Monarch ile), **xyflow** (Flow grafi), `cmdk` (komut paleti), `lucide-react` (ikonlar, ISC)
- **Tema:** kendi jetonlarımız (`studio/src/index.css`), Inter (arayüz) + Cascadia Code (kod), OFL lisanslarıyla gömülü
- **Arka uç:** `studio/src-tauri/` — `crates/uw_studio` **lib**'ini kullanır (engine/storage/data); komutlar `studio/src/api.ts` sözleşmesinde. `uw` CLI işleri alt süreç + `uw-log` olay akışı; kontrol `uw check --json` NDJSON ile. Dil değişirse yalnız lib + sözleşme güncellenir, panellerin modeli (blok etiketi kimliği) aynen kalır.

## Klasör düzeni (yeri yurdu belli)

```
studio/
  src/
    App.tsx            kabuk: başlık çubuğu + activity bar + kenar + dockview + durum çubuğu
    store.tsx          tek merkez durum (workspace, mod, sorunlar, konsol, iş durumu)
    api.ts             Tauri komut sözleşmesi (Rust tarafı bunu uygular)
    index.css          tema jetonları (koyu/açık) — renkler buradan, panel kodu sabit hex yazmaz
    components/        TitleBar, ActivityBar, StatusBar, SideBar, CommandPalette
    panels/            15 klasör (2026-12-10 sayımı): welcome, editor, flow, decompile, forge, photo, model3d, console, problems, play, translate, atlas, team, assets (dock panelleri) + explorer (yan çubukta)
  src-tauri/           Rust arka uç (komutlar, uw alt süreçleri)
crates/uw_studio/      saf lib: engine (rawops modeli+xref), storage (disk), data (flow projeksiyonu)
```

## Paneller ve VIZYON karşılıkları

| Panel | İş | Faz |
|---|---|---|
| Welcome / Explorer | klasör aç, dosya gez, decompile/kontrol/derle düğmeleri | 3B iskelet |
| Editor | Monaco + `uw` sözdizimi + sorun alt-çizgileri; Ctrl+S kaydeder | 3B (LSP sonra) |
| Flow | menü akış grafi (xyflow), çift tık → Decompile'da blok açar | 3A |
| Decompile | ağaç + UW metni + xref (kim kullanıyor) | X hattı |
| Forge | kayıt ızgarası (salt-okur v1); düzenleme X3c skaler alanlarıyla | 3B |
| Photo | Photocraft-first ana ekran: Photocraft ayrı pencerede açılır (HWND gömme sahibinde çalışmadı, 2026-12-10), dosya izlenir, önizleme kendiliğinden yenilenir; "Hızlı düzeltme" sekmesi yerleşik fabric editörüdür (PNG/DDS kayıt bizde) | 3B |
| Model3d | BRF görüntüleyici (Rust ayrıştırıcı + Three.js) | 3B/Blender köprüsü |
| Play | oyunu başlat + `rgl_log.txt` canlı izleme | 3B |
| Translate | kayıt metinlerini tablodan bul, UW kaynağına yazarak çevir | 3B |
| Atlas | `uw words` üzerinde aranabilir tarayıcı (işlem/sabit/anahtar kelime) | 3B |
| Team | workspace git durumu + ekip not defteri (`.uw-studio/notlar.md`) | 3B |
| Assets | mod klasöründeki BRF/DDS/görsel/sesleri gruplar, uygun panele/uygulamaya yollar | 3B |
| Console / Problems | `uw` iş çıktısı + `uw check` sorunları (tıkla → editör satırı) | 3B + 4A Doctor tohumu |

Yeni panel kuralı: 1 yeni dosya `studio/src/panels/` altına + `App.tsx` bileşen haritasına 1 kayıt. Panel, kabuğun başka panellerine doğrudan dokunmaz; haberleşme store üzerinden. Renk/boşluk sabitleri `index.css` jetonlarından gelir, panele özel hex basılmaz.

## Bilinen ertelenenler

- **Photocraft ayrı-pencere akışı (2026-12-10, ölçüldü):** HWND gömme denendi, sahibinin makinesinde çalışmadı; embed geri alındı, birincil yol Photocraft'ı kendi penceresinde açmak (`api.launchExe` + dosya izleme, önizleme kendiliğinden yenilenir). Gömme komutları (`photocraft_embed/place/close`) backend'de durur ama panelden çağrılmaz. Photocraft bulunamazsa sistem editörü yedektir.
- **Photocraft senkronu (sahibi, 2026-12-10):** Photo paneli varsayılan olarak Photocraft ana ekranını açar; yerleşik fabric.js editörü "Hızlı düzeltme" sekmesidir (kod kopyalanamaz — farklı yığın). Yukarı kaynak `github.com/storytold/photocraft` (MIT OR Apache-2.0) her güncellendiğinde kontrol edilir; yeni araç/filtre/düzeltme paneldeki parite listesine (`panels/photo/index.tsx` başlığı) eşdeğeriyle işlenir, kendi tasarım dilimiz ve DDS hattımız bozulmadan. Takip: her majör turda upstream release notlarına bak, farkı o listeye işle.
- **Photocraft gömme talebi (sahibi, 2026-12-10) — sonucu:** "Photocraft'ı al koy" isteği ayrı-pencere akışıyla karşılandı: eksiksiz özellik seti Photocraft'ın kendisinde; fabric editör hızlı-düzenleme cephesi olarak kalır ama Photocraft'ın yerine geçmez. Kalıcı not: Photocraft paritesi = upstream özellik listesinin tamamı (panel başlığındaki kontrol listesi).
- BRF okuma/yazma: temiz-oda, Unlicense şablondan (GPL kod kopyalanmaz); yazmada mesh bayrağı 30000 kuralı.
- Forge düzenleme: kayıt gövdelerindeki skaler alanlar (X3c devamı) olmadan yazma yok.
- LSP (`tower-lsp-server`): dış editörler için sonra; Studio içi kontrol `uw check --json` ile.
- `uw build --json` NDJSON çıktısı CLI tarafında hâlâ yok (yalnız check/words/find/coverage'da var); köprü şimdilik satır akışıyla çalışır.
- Eski egui kabuğu: `docs/arsiv/uw_studio_egui_kabugu/` (tarihçe; geri dönüş gerekirse oradan).
