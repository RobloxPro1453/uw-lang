# Warband Modcu Ekibi — UW Studio'da Eksikler ve Yeni Menüler (2026-12-10)

> Soru: "Başka sekmeye, başka programa geçmeden, bir Warband modcu ekibi Studio'da neye ihtiyaç duyar?"
> Bu rapor mevcut panelleri dürüstçe işaretler, eksikleri **yeni menü/panel** önerilerine çevirir.
> Her öneri: iş, veri kaynağı (`uw` komutu/CLI durumu), hangi dış aracın yerini alır, faz/öncelik.
> Dayanaklar: `docs/bilgi/VIZYON_YOL_HARITASI_V2.md` (3B bileşen listesi), `yardimciolabilir/README.md`
> (11 dış araç sentezi), `docs/CHECKUP.md` (oyun deneme kuyruğu), `crates/uw_cli/src/` komut envanteri.

## 1. Bugün Studio'da olanlar (dürüst durum)

| Panel | Durum |
|---|---|
| Welcome / Explorer | ✅ çalışıyor (klasör aç, dosya gez) |
| Editor (Monaco) | ✅ `uw` sözdizimi + sorun alt-çizgisi + Ctrl+S; LSP yok (kontrol `uw check --json` ile) |
| Flow | ✅ menü grafi; çift tık → Decompile'da blok |
| Decompile | ✅ ağaç/metin/xref; salt-okur |
| Forge | 🟡 kayıt ızgarası salt-okur (düzenleme X3c skaler alanlarına bağlı) |
| Photo | 🟡 png/jpg önizleme + dış editör köprüsü; **DDS açma/yazma yok** (BC1/BC3 tezgâhı yapılacak) |
| Model3d | 🔴 yer tutucu kart (BRF ayrıştırıcı henüz yok) |
| Console / Problems | ✅ `uw` iş çıktısı + `check` sorunları satıra tıklanabilir |

## 2. Modcu ekibi bir gün ne yapar? (iş akışı)

1. **Aç & kur:** modu/sahneyi oyunda gör (`uw build` → oyunu başlat). Bugün: Console'dan elle.
2. **Yaz:** kod (✅ Editor), diyalog/akış (✅ Flow), kayıtlar: asker/eşya/krallık (🟡 Forge salt-okur).
3. **İçerik üret:** 3B model + doku (DDS), ses/müzik, banner, sahne prop'ları, harita yerleşimi. Bugün: hep dış program.
4. **Deneye deneye düzelt:** oyunu aç, `rgl_log.txt` oku, hata satırını bul. Bugün: sorun paneli yarı yolda; log çevirici yok.
5. **Dengele:** eşya/asker fiyat-statistik aykırılıkları, ekonomi döngüsü. Bugün: yok.
6. **Çevir:** `strings` tablosu, eksik çeviri %, dil dosyaları. Bugün: yok (veri hazır: records/strings).
7. **Ekip işi:** kim neyi değiştirdi, çakışan kayıt var mı, herkes aynı sürümde mi? Bugün: yok.
8. **Yayınla:** sürüm + changelog + zip (Nexus/ModDB), eski kayıt uyumu. Bugün: yok.
9. **Belgele:** wiki/ansiklopedi, README. Bugün: yok.

Roller: **lead/scripter** (2,4,7,8), **içerik sanatçısı** (3), **yazar/çevirmen** (2 diyalog, 6), **denge/testçi** (4,5), **yayıncı** (8,9). Hepsi aynı pencerede kalmalı.

## 3. Yeni menüler (öneri sırasıyla — activity bar bu düzende büyür)

Her biri = 1 panel dosyası + activity ikonu + komut paleti kaydı (bkz. §5 disiplin). İkonlar lucide.

### 3.1 Oyna (Play) — hemen, ucuz-orta
- **İş:** tek tıkla oyunu başlat; seçimli sahneye atla (`uw test --scene` tohumu, Faz 2A yan ürünü); `rgl_log.txt` canlı kuyruk (Console'a logpaneli); çökme/hata satırı → `.uw` dosya:satır eşlemesi (UW Doctor çekirdeği).
- **Veri:** oyun yolu Registry'den (launcher-kit dersi: `IDC_PLAY_BUTTON`, `yardimciolabilir` rapor 09); log dosyası oyunun kendi klasöründen okunur.
- **Yerini alır:** elle oyun açma + Notepad'de log arama turu. Her modcunun günde 20 kez yaptığı iş.

### 3.2 Çeviri (Translate) — hemen, ucuz (veri hazır)
- **İş:** `strings` kayıtları ızgara: id | kaynak metin | çeviri; eksik % göstergesi; filtre (çevrilmemiş/bozuk `{s10}` işaretleri); çoklu dil export'u (`strings.txt` dilleri).
- **Veri:** `records/strings` (decompile çıktısında var) + `uw translate` (VIZYON 3B yan ürünü, CLI'da yapılacak).
- **Yerini alır:** Excel'de string kovalama. Çeviri yapan ekiplerin ana ekranı olur.

### 3.3 Atlas (Sözlük) — hemen, ucuz (CLI hazır)
- **İş:** 1.060 işlem + slotlar + sabitler arama kutusunda; karta tıklayınca imza/açıklama/`uw explain` çıktısı, "örnek kullanımlar" (corpus'tan).
- **Veri:** `uw words/explain` (zaten var; bu panel için `--json` çıktısı CLI'ya eklenmeli — küçük iş).
- **Değer:** yeni başlayan modcu + yapay zekâ ajanları için tek bakışta dil sözlüğü; kod yazarken ikinci sekme gerektirmez.

### 3.4 Ekip (Değişiklikler + Notlar + Kilitler) — hemen, ucuz-orta
- **İş:** workspace'de git durumu (değişen dosyalar listesi, tıklayınca Monaco diff görünümü); ekip defteri (`.uw-studio/notlar.md`, panelde düzenlenir); `slots.lock`/kayıt kilit çakışma raporu ("bu kaydı iki kişi değiştirmiş").
- **Veri:** `git status` alt süreç; kilitler UW'nin kendi lock dosyaları.
- **Değer:** tek başına çalışan da "dün ne değişti"yi görür; ekipte çakışma erken yakalanır.

### 3.5 Varlıklar (Assets) — orta
- **İş:** mod klasöründe `Textures/` + `Resources/` gezgini: BRF listesi (ad, mesh sayısı, bayraklar — OpenBRF'in liste görünümü), DDS küçük resimleri, ses/müzik listesi; item→mesh bağı tek bakışta ("bu kılıç hangi .brf'de, hangi dokuyu kullanıyor").
- **Veri:** dosya tarama (arka uç komutu) + ileride BRF ayrıştırıcı metadata'sı (Unlicense şablon, bkz. UW_STUDIO_TEMEL).
- **Yerini alır:** OpenBRF'de dosya arama turu + klasör gezme eziyeti.

### 3.6 Atölye tam (Forge+) — orta-büyük, X3c'ye bağlı
- **İş:** asker/eşya/krallık/parti/şablon/görev tabloları düzenlenebilir ızgara: bayrak onay kutuları (kit sabitleriyle), türe duyarlı alanlar (kılıç hasarı vs at zırhı karışmaz), asker terfi ağacı görseli, envanter seçici (önce items yüklenir). Yazma = UW kaydına, `.txt` yalnızca derlemede.
- **Veri:** X3c skaler alanları + kit-meta sabitleri.
- **Yerini alır:** Morgh's Editor (kapalı kaynak, ölü proje — temiz oda yeniden yazım; bkz. UW_STUDIO_TEMEL).

### 3.7 Yayın (Pack/Release) — orta
- **İş:** sürüm sihirbazı (sürüm no, changelog şablonu), tek tıkla dağıtım zip'i (Nexus/ModDB/Steam Workshop klasör düzeni), paket manifestosu özeti.
- **Veri:** `uw release` (VIZYON 2A yan ürünü) + ileride 2B Mod Merger paneli (tikle-birleştir-oyna).
- **Yerini alır:** elle zip'leme + "hangi dosyayı eklemiştik" turu.

### 3.8 Denge (Balance) — orta
- **İş:** eşya/asker istatistiklerinde aykırı değer (outlier) listesi; fiyat/hasar/sağlık saçılım özeti; ekonomi döngüsü hızlı özeti (kim, ne üretiyor/tüketiyor tablosu).
- **Veri:** `uw balance` (VIZYON 3B yan ürünü) — Forge verisi üstünde çalışır.

### 3.9 Wiki (Ansiklopedi) — ucuz-orta
- **İş:** modun asker ağaçları/eşyaları/krallıkları tek tıkla HTML ansiklopediye; panelde önizleme + klasöre yazma.
- **Veri:** `uw wiki` (VIZYON 3B yan ürünü). Oyuncuların sevdiği ekran görüntüsü malzemesi.

### 3.10 Kayıt Uyumu (Save Guard) — orta
- **İş:** "bu sürüm eski kayıtla açılır mı" raporu: slot/kilit farkı özeti (warbend MIT şeması dersi, `yardimciolabilir` rapor 10).
- **Veri:** `.sav` okuyucu dersi + `slots.lock` karşılaştırması. Veri kaybının panzehiri.

### 3.11 Harita (Map) — büyük, yer tutucu ile başla
- **İş:** `map.txt` gezgini: şehir/kale/köy listesi, konumlar, parti simge adayları; ileride görsel yerleştirici (Thorgrim yerine). Şimdilik liste + "oyun içi harita editörüyle aç" yönergesi.
- **Veri:** `map.txt` okuma (decompile çıktısında ham veri mevcut).

### 3.12 Simülasyon (Sim) — büyük (Faz 4A), yer tutucu şimdi
- **İş:** ekransız N gün koşusu, tetik/fingerprint raporu, `uw diagnose <rgl_log>` satır eşleme.
- **Veri:** `uw_sim` (var) + Doctor çevirici (VIZYON 4A). Panel şimdilik "4A yolda" kartı + log dosyası seçici iskeleti.

### 3.13 Sahne (Scene) köprüsü — yer tutucu şimdi
- **İş:** `.sco` listesi + sahne prop envanteri; oyun içi Edit Mode (Ctrl+E) hâlâ asıl sahne editörü — panel "sahneyi oyunda aç" düğmesi + yönerge taşır.

## 4. Dış araç → Studio karşılığı

| Dış araç (durum) | Studio karşılığı | Panel § |
|---|---|---|
| Morgh's Editor (kapalı/ölü) | Forge+ (temiz oda) | 3.6 |
| OpenBRF (GPL-2, C++/Qt) | Varlıklar listesi → 3B paneli (Rust ayrıştırıcı) | 3.5, Model3d |
| PhotoCraft (egui çatallı, gömülmez) | Photo tezgâhı: kendi fabric tabanlı tam-ekran bench (DDS oku/yaz) + dış editör köprüsü | Photo |
| Thorgrim Map Editor (kapalı) | Harita gezgini → yerleştirici | 3.11 |
| Launcher'lar (elle oyun açma) | Oyna paneli (Registry bulma) | 3.1 |
| TweakMB (kapalı) | Hızlı ayarlar: modül ayarları ızgarası (ileride) | — |
| Excel'de çeviri | Çeviri paneli | 3.2 |
| Elle zip sürümleme | Yayın paneli (`uw release`) | 3.7 |
| Notepad'de rgl_log | Oyna paneli log kuyruğu + Doctor | 3.1, 3.12 |

## 5. Ekleme disiplini (yeni menü = 4 küçük dokunuş)

1. `studio/src/panels/<Ad>.tsx` yeni dosya (tek panel, store üzerinden konuşur).
2. `App.tsx` bileşen haritasına 1 kayıt + ActivityBar'a 1 ikon.
3. Komut paletine 1-2 komut (`store` aksiyonu veya `openPanel`).
4. CLI tarafında gerekirse `--json` NDJSON (bugün eksik: `build`, `graph`, `explain` — `check/words/find/coverage`'da var; köprü sözleşmesi `studio/src/api.ts` + UW_STUDIO_TEMEL).

Renk/boşluk panele özel yazılmaz (`index.css` jetonları); veri kaybı riski taşıyan yazma işlemleri yedek+test kuralına uyar (AGENTS.md kural 1).

## 6. Öncelik sırası (öneri)

1. **Hemen (ucuz, günlük kazanç):** Oyna (3.1), Çeviri (3.2), Atlas (3.3), Ekip (3.4), Varlıklar listesi (3.5'in ilk yarısı).
2. **Sonra:** Forge+ düzenleme (3.6, X3c bitince), Yayın (3.7), Denge (3.8), Wiki (3.9), Save Guard (3.10).
3. **Büyükler (yer tutucu şimdi, motor sonra):** Harita editörü (3.11), Sim (3.12), Sahne (3.13), BRF yazma, Pack birleştirici (Faz 2B).

Sahip onayı gereken tek karar: activity bar sırası ve ilk 5'in kesinleşmesi. Geri kalanı §5 disipliniyle tek tek eklenir; hiçbir panel başka sekmeyi gerektirmez.
