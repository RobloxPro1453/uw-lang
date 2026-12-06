# Günlük (sona eklenir, silinmez; çevrim başında yalnız son 10 satır okunur)

Her çevrim 3-6 satır, sade ve dürüst: ne yaptım, neye mal oldu (kota %, $), değdi mi, bir dahakine ne. Uyku çevrimi tek satır. Kayıtları `.evrim/cv cycle end` ekler; elle de eklenebilir.

<!-- Biçim:
## 2026-01-15 23:05 · kota 5s %67 / hafta %26
Yaptım: ... Maliyet: ~%2 kota, 0 $. Değdi: evet. Sıradaki: ...
-->

## 2026-11-15 16:01 · kota 5s %48 / hafta %60
Yaptım: 3 DeepSeek tarifi başlatıldı (kılavuz, TR metin, altın test); --debug ve çıplak ad düzeltildi; sahibinin bütçe/kılavuz notu kaydedildi
Maliyet: 5s %4, DeepSeek <0.1$ · commit: 4 · Değdi: evet
Sıradaki: gramer kararı (ifade, if, option, text, menu) + IR, ardından DeepSeek şeritleri; biten T-011..13 gözden geçir

## 2026-11-15 16:07 · kota 5s %51 / hafta %60
Yaptım: T-013 ve T-012 birleşti (altın test, resmî Türkçe metin); gramer 2 kararı hafif meclisle (risk koltuğu haiku) alındı
Maliyet: 5s %3 · commit: 8 · Değdi: evet
Sıradaki: uw_syntax AST (Stmt/Expr/Cond/MenuItem/New) Claude yazar; ardından DeepSeek şeritleri: parser, lower, emit, check, altın testler, kılavuz bölümleri; T-011 gözden geçir

## 2026-11-15 16:14 · kota 5s %56 / hafta %61
Yaptım: OHAL ayarı (tavan %90, pay 3, 20 şerit); sıra kaydındaki test kayıtları silindi; T-011 kılavuz birleşti ve güncellendi; CHANGELOG
Maliyet: 5s %4 · commit: 5 · Değdi: evet
Sıradaki: uw_syntax AST (Stmt/Expr/Cond/MenuItem/New) + parser iskeleti Claude; ardından DeepSeek şeritleri (lower, emit, check, altın test, kılavuz)

## 2026-11-15 16:22 · kota 5s %61 / hafta %61
Yaptım: Gramer 2 iskeleti (AST, lower türleri, Action); T-014/016/017/018 DeepSeek şeritleri başladı
Maliyet: 5s %5 · commit: 3 · Değdi: evet
Sıradaki: uw_runtime yardımcıları (set_text, add_option, change_option, remove_option, add_entry) Claude; T-015 (menü öğeleri ayrıştırıcı) tarifi; biten dalları gözden geçir

## 2026-11-15 16:30 · kota 5s %68 / hafta %62
Yaptım: T-016, T-018, T-014 birleşti; lower this_or_next hatası düzeltildi; uw_runtime menü yardımcıları; T-015 başladı
Maliyet: 5s %3 · commit: 11 · Değdi: evet
Sıradaki: T-017 ve T-015 gözden geçir/birleştir; altın testler + örnek mod (if, option) + kılavuz bölümleri; release derle

## 2026-11-15 16:50 · kota 5s %75 / hafta %63
Yaptım: T-015 ve T-017 birleşti; menu_demo uçtan uca derlendi ve kuruldu; kılavuz 3.5-3.8; CHECKUP oyun deneyi; T-019 başladı; push izin denetiminde
Maliyet: 5s %5 · commit: 8 · Değdi: evet
Sıradaki: T-019 gözden geçir; bağlayıcı sırası (T-020) ve flow_json diyaloglar; bağlam 400k olunca devir

## 2026-11-16 22:31 · kota 5s %2 / hafta %84
Yaptım: T-100..T-114 birlesti: owner, dialog, area, kosul sozcukleri, uw check/words/find, rename --texts, name_tr, VS Code; 437 test, 12815/12815, 32/32
Maliyet: haftalik %82->%84, DeepSeek ~3.1 dolar · commit: 43 · Değdi: evet
Sıradaki: T-115 birlestir ve olc; oyun denemeleri; denetim tur 3

## 2026-11-22 12:40 · kota 5s %8 / hafta %50
Yaptım: damitma (ders birlesti) + Alex kosu hatalari: agent.moving evet/hayir ozelligi, 2 sn tired; 543 test
Maliyet: 5s %2->%8, DeepSeek 0 · commit: 2 · Değdi: evet
Sıradaki: sahibinin Alex denemesi; D4b baslangic akisi

## 2026-11-22 13:37 · kota 5s %29 / hafta %53
Yaptım: D4s 1-5: kit sozlugu yeni dilde (~300 kelime), vektor .x/.y/.z+uzunluk, elle agent.speed/moving ve cooldown kalkti, mission.time; Alex kit kelimeleriyle; T-171 seritte
Maliyet: 5s %13->%29, DeepSeek ~0.05 · commit: 3 · Değdi: evet
Sıradaki: T-171 topla; D4s 6 olcum; D4b kit kelimeleriyle

## 2026-11-22 15:14 · kota 5s %55 / hafta %56
Yaptım: D8a çekirdeği: uw_core::view (Native işlemi → yeni dil satırı, gidiş-dönüş testli)
Maliyet: 5s %2, $0 · commit: 1 · Değdi: evet
Sıradaki: D8a: Native menülerini view ile dök, yazılabilen payı ölç (uw view menüler)

## 2026-11-22 15:21 · kota 5s %58 / hafta %57
Yaptım: uw view ölçüsü: Native işlemlerinin %4,7'si yeni dilde yazılabiliyor; eksik listesi
Maliyet: 5s %2, $0 · commit: 1 · Değdi: evet
Sıradaki: D8a: koşullar ve try blokları view'da (if), sonra atama

## 2026-11-22 15:30 · kota 5s %61 / hafta %57
Yaptım: D8a koşul blokları: try → if/else, karşılaştırmalar; sahibi isteğiyle döngü durdu
Maliyet: 5s %2, $0 · commit: 1 · Değdi: evet
Sıradaki: yeni oturumda: uw view ölçüsünü bloğa geçir, sonra atama ve Native global yazımı

## 2026-11-28 12:13 · kota 5s %5 / hafta %1
Yaptım: Ayar: kod işi yalnız Claude, haftalık kota haftaya yayıldı; damıtma: 1 evrensel ders
Maliyet: 5s %3, $0 · commit: 0 · Değdi: evet
Sıradaki: D5: metin birleştirme {ifade} + koleksiyon for döngüleri (uw_core)

## 2026-11-28 12:25 · kota 5s %10 / hafta %2
Yaptım: D5 metin içi değer {…} + canlı HUD etiketi; 575 test, push
Maliyet: 5s %5, $0 · commit: 1 · Değdi: evet
Sıradaki: D5: str_store_* metin özellikleri ({troop.player.name}), sonra koleksiyon for

## 2026-11-28 12:45 · kota 5s %31 / hafta %5
Yaptım: D5 metin değerleri: {troop.player.name}, text.store_* kit adlarıyla; metin-sayı karışması hatası kapandı; coverage 927/1060
Maliyet: 5s %15, $0 · commit: 1 · Değdi: evet
Sıradaki: D5: koleksiyon for döngüleri (for a in mission.agents) — yeni oturumda

## 2026-11-28 13:01 · uyku · kota okunamadı
tempo YAVAS: 5s %52 / hedef %18; uzun oturum bağlamı pahalı, pencere sıfırlanana kadar hafif bekleme

## 2026-11-29 01:52 · kota 5s %74 / hafta %40
Yaptım: telefon hatası, metin, import, menü, kit global/slot/betik, diyalog, yeni kayıt, sahne olayları, 9 sınav, Qwen P0-P3, README
Maliyet: 5s ~%74, haftalık %40 · commit: 0 · Değdi: evet
Sıradaki: sahibinin oyun denemeleri, Qwen P4-P6, krallık araştırması

## 2026-11-29 öğleden sonra · belge yenilemesi
Yaptım: Büyük Meclis 2 bitti (DIL_V1 donmuş, yapım kitabı ROADMAP); belge yenilemesi (arşiv, harita, CHECKUP/KNOWLEDGE budandı, ucuz model anlatımı kaldırıldı); otonom hafıza dosyaları (KARARNAMELER/DERSLER/NOTLAR/SORULAR) eskimiş maddeler işaretlenerek güncellendi
Maliyet: haftalık %69, 5 saatlik %32 (get_usage; kanca %95 diyordu, yanlış kalibre) · commit: 0 · Değdi: evet
Sıradaki: ROADMAP S, sonra A0

## 2026-12-02 · CodeRabbit CLI kurulumu, 18 bulgu ve sıfır-Rust `v0.1.0` Windows sürümü
Yaptım: CodeRabbit CLI kalıcı kuruldu (`before-coderabbit` etiketi, `.coderabbit.yaml` önce kod-odaklı sonra yaşayan belgeleri açık bırakan ucu açık biçime evrildi, 2 yerel ders kaydedildi); ilk rapordaki 18 bulgu düzeltilip `--fresh --gate major` (`exit 0`) ile doğrulandı; sıfır-Rust Windows `v0.1.0` paketi (`uw setup` otomatik kit indirme + SHA-256 + gömülü 27 şema/`lib/core.uw` + mod/features içi çıplak `uw build` + `release.yml` + derlenmiş örnek ZIP'i + Discord duyurusu) tamamlandı ve temiz odada doğrulandı (672 test yeşil).
Maliyet: Antigravity oturumu, $0 API · Değdi: evet (ilk gerçek kullanıcı kurulum engelini kaldırdı ve 18 gizli hata kapandı).
Sıradaki: derleyiciye dönüş — ROADMAP S durağı (veya A0 / Free Company 2. tur bulguları).

## 2026-12-02 akşam · A0 + Free Company 2. tur + Stop S1/S2
Yaptım: A0.1-A0.11 (Native bellek güvenliği), CodeRabbit 3 tur (A0: 2 major + 1 minor; Free Company: 1 major) düzeltildi, Free Company #1-#7, STRES_LND 113 satır + S2 tablosu, G7-G9 gündemi.
Maliyet: Antigravity kotası bitti, CodeRabbit 3 inceleme · Değdi: evet (CodeRabbit gerçek hata yakaladı: yazı yazmacı taşması, bayat hub bayrağı).
Sıradaki: S3 meclisi, Free Company 3. tur, A0-1 oyun sınavı.

## 2026-12-06 02:59 · kota 5s %11 / hafta %40
Yaptım: C3.3 kısmi (class pos alanı) + CodeRabbit borcu 2 major 2 minor + 1 minor düzeltildi; 842 test geçti, tek kırmızı sahibinin kirli examples dosyaları
Maliyet: 5s %11, haftalık %38->%40, $0 · commit: 0 · Değdi: evet
Sıradaki: C3.3 liste alanı, B2.3 kalıcı metin, A2 başlangıç akışı

## 2026-12-06 14:35 · kota 5s %33 / hafta %54
Yaptım: on game.<hook> tüm motor kancaları (49 kit + 6 motor), dinleyici when hatası düzeltildi, hook_probe deneme modu
Maliyet: 5s ~%11 (22→33), $0 · commit: 0 · Değdi: evet
Sıradaki: C kancası oyun sonucu → A2.2; E10 override script.game_X

## 2026-12-06 19:41 · kota 5s %85 / hafta %74
Yaptım: 9 paralel alt ajan: explain anlam/tuzak+L3k, E11/E11k.1 override, E10.3 -> text, E8/E8k native.lock, belge temizliği, DERSLER 51->26, VS Code 0.3.0 kuruldu
Maliyet: 5s %83, $0 · commit: 0 · Değdi: evet
Sıradaki: 2. dalga CodeRabbit bulguları, Zed eklentisi (indirme izni), E11k/E10.3/E8k kalanları
