# Devir (2026-12-11: kapanış sonrası yerel toparlanma)

Eski DEVIR blokları: `docs/arsiv/devir-2026-12-06.md`. Okuma sırası: bu dosya → `docs/BILGI_DIZINI.md`. Ölçüm standardı: `docs/bilgi/ilerleme-yuzdesi.md` (son resmî başlık **%34,6**, çekirdek %64,1, aralık %30,4–%38,7; ham kutu 43/119).

## Şu an durum (tek doğru bu)

- **GitHub KAPALI ve öyle kalacak:** uzak `main` tek ebeveynsiz kapanış commit'i (`ac88da7`): yalnız İngilizce README + logo. Sahip kararı: bitene kadar push yok. Yerel geçmişle ortak ata yok.
- **Yerel ağaç:** dal `gemini/buyuk-tur`, HEAD `6db0324` (saldırı planı commit'i) + 284 kirli yol (100 şeritlik SAL entegrasyonu, hiçbiri commit'li değil). Adım 1 sınıflandırması yapıldı (2026-12-11): çoğu gerçek iş (129 değişen + 410 yeni dosya); üretilmiş çöp yalnız 38 dosya (probe kilitleri + decompile artıkları). Silinmesi bekleyen karar: `hud_two_features` golden kasası ağaçta silinmiş.
- **Yedek:** `C:/Users/yasink/Desktop/gerekli/+dev/uw-yedek-2026-12-11` (29.228 dosya, hash doğrulandı; `target`/kişisel kütükler hariç). Mayın klasörleri (denememod vb.) `.gitignore`'da.
- **Yüzde:** resmî %34,6. SAL taslağı (`docs/bilgi/sal-integrasyon-yuzde-hazirlik.md`) merkez %47,1 diyor ama **kapı koşulmadan resmî değildir** — kendi alt ucu %35,3. %50 planı (`v1-yuzde50-saldiri-plani.md`) hedefi tutturmadı (taslak bile).

## Kodda gerçekten olan (dalga özeti, şüpheli olanlar işaretli)

- **Dalga 6–7:** BRF lazy-three; X5 bayt kapısı 32/32 (düzeltme kodda: `records_b.rs` spaced_tokens; revize dosya tablosu repoda yok — iki payda: 32 baseline çıktısı / 34 Native .txt, map+game_variables meşru dışarıda); checker `uw build`'de + E030x kataloğu (ama 11 koddan yalnız 4'ü checker'da üretiliyor — bkz. açıklar); `uw sim` (bugün 149 op/1060); ilk 3 altın hücre.
- **Dalga 8:** B0.6 minting (canlılık tabanlı iki-geçiş; yalnız text/pos sanal register — sayılar hâlâ `:_uwN` lokali); D4k `after` şekeri uçtan uca (eski `after as` yazımı bilinçli kırıldı); company + alex HUD göçleri; CI var ama kit'li testler CI'da atlanıyor.
- **Dalga 9:** L1 kervan probu lowering'de olumlu (`examples/probes/party_ai`; yürüme oyunda DENENMEDİ); D3k-b `max N>1` kopyalar + D3k-c görev-bağı iptali (oyun kanıtı CHECKUP'ta bekliyor); legacy checker dönüştürücüsü faz-0 (faz-1 açık); `uw_record_patch` crate'i var; parse derinlik koruması var ama lane7 testi stack-duyarlı kırılgan; E14/döngü ve gate atomikliği dalga notunda "bitti" — kod tarafı Adım 6'da tek tek doğrulanacak.
- **Dil:** `fn/if/for/while/var/class`, `on mission.*`/`on game.*`, `after`, görev-bağı akışları, ×1000 ölçek — hepsi kodda. **Fn-değeri (closure) YOK** (tasarım hazır, parser reddediyor). `ms{}` kaçış bloğu sınırlı (zengin ifade yok).
- **Studio:** Tauri + 14 panel + 32 komut kablolu; release exe diskte (2026-12-10). Eksik: LSP yok, BRF salt-okunur, Photocraft gömme ölü (ayrı pencere çalışıyor). egui kabuk arşivde ölü.
- **Modcu:** std = `crates/uw_core/std/` (math/ui/list/text/time, kayıtlı); `lib/std/debug.uw` **kayıtsız** (F12 her moda dayatılmasın diye — bilerek). Oynanabilir örnek yalnız `company` (prototip) + `merchant` (küçük, bitmiş döngü). Amiral gemisi koda başlamadı (Marnid/masa/mektup kodda yok); `company` README'si ile ON_RAPOR çelişiyor.
- **Boş taban:** hook seed'leri bağlı; 61 hardwired kayıt tohumlanmıyor (`records: Vec::new()`, `core_build.rs`) + `uw new --empty` yok + oyun kanıtı sıfır. `docs/bilgi/bos-taban.md` yok.

## Bilinen kırmızılar / kuyruk

- `kit_identity` kırmızı: E13 göçü digest'leri bayatlatmış. Bless = beklenen sonuçları güncelleme → Adım 5'te diff sahibine gösterilip öyle yapılacak (`UW_BLESS_PROJECTS=menu_demo`, alex farkı ayrıca okunur).
- `lane7_regressions`: stack'e duyarlı kırılgan (varsayılan 1MB'de taşma iddiası, 16MiB'de yeşil).
- CHECKUP: 63 sonuç yuvasından 4 dolu, 59 boş (oyun kanıtı bu yüzden zayıf: golden toplam 14 op + 3 ti + 1 game + 10 tablo; oyunda 3 hücre).

## Sıradaki (15 Aralık planı, adım adım; yürütme tek el, ajan yalnız okuma)

1. ✅ Kasa kilidi (yedek + .gitignore) · 2. ✅ Enkaz sınıflandırma · 3. Belgeler tek doğru (**bu adım**) · 4. Yerel tema commit'leri (PUSH YOK) · 5. Test diyeti (canavarlar ayrılır, hızlı kapı dakikalar içinde) · 6. `kit_identity` + lane7 kapatma · 7. Kod riskleri ya da dürüst "bilinen eksik" listesi · 8. 15 Aralık son kapısı (temiz derleme + hızlı testler + tek sayfalık özet).

## Kurallar (kısa)

- Commit mesajları İngilizce. **GitHub push yok** (sahip kararı, bitene kadar). Yerel commit tamam.
- İlerleme yalnız `docs/bilgi/ilerleme-yuzdesi.md` standardıyla; tarihsiz yüzde bayattır.
- Dokunma: `docs/VISION.md`, `.evrim/`, `Module_system 1.171/`, `crates/uw_lsp/`, `.gitignore` (sahip izniyle bu turda eklendi).
- Uzun test koşusu yok: hedefli koştular. Yeni özellik yok (donduruldu).
