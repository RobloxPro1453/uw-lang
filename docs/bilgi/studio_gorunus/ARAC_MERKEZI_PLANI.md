# UW Studio — Araç Merkezi planı (2026-12-19)

Sahibi (2026-12-19): "UW Studio'yu en son şöyle yaparız: Thorgrim editörü filan hepsini buluruz, onları açar, ayrı
menüde onların backend'liğini yapar, yönetir; UW Studio arka planda ayak işlerini otomatik yapar. Lisans yüzünden
dosyaları repoya atmayız, kendisi otomatik indirir."

Bu plan `UX_PLANI.md`'nin yerine geçer: Studio kendi editörlerini (birlik kartı, harita, sahne, 3B) yazmayı bırakır;
topluluğun yıllardır kullandığı, olgun araçları bulur, indirir, ayarlar, açar ve **UW projesiyle aralarındaki köprüyü**
kurar. Studio'nun kendi ekranı bir "araç dolabı" ve "iş durumu" kadar küçük kalır. Kod editörü (Monaco) ve Zed desteği
korunur. `UX_PLANI.md` askıdadır (yalnız §0 kök neden dersi geçerli).

---

## 1. Araç kataloğu (araştırma, 2026-12-19)

| Araç | İş | Kaynak | Otomatik indirme | Lisans | Warband 1.174 | Not |
|---|---|---|---|---|---|---|
| **OpenBRF Redux** (Swyter, Tarini'nin devamı) | Model, doku, iskelet, animasyon (`.brf`) | github.com/Swyter/openbrf-redux/releases | **Evet** (release zip, ör. `openbrf-redux-2024.03.24-14.37.zip`, 8,4 MB; en yeni dosya listenin sonunda) | GPL-2.0 | Topluluk standardı | 64 bit, koyu tema |
| **Cartographer** (Swyter) | Dünya haritası + parti yerleri | github.com/Swyter/cartographer (`revamp` dalı) | **Evet** (depo zip'i; `cartographer.cmd` + gömülü `luajit.exe`) | Belirtilmemiş | Belirtilmemiş | Module System `.py` ile çalışır, `.obj` dışa aktarır |
| **Thorgrim's Map Editor** | Dünya haritası (`map.txt`, `parties.txt`) | TaleWorlds forum konu 5646 | **Hayır** (forum, bot erişimine kapalı) | Belirtilmemiş | Son sürüm 0.9.0 (2008); Warband'da "geçici çözümle" | Sahibinin adını verdiği araç |
| **Morgh's M&B WB/WFAS Editor** | Birlik, eşya, fraksiyon, parti, şablon (`.txt`) | mircon.de (resmî), nexusmods.com/mountandblade/mods/1798 | **Doğrulanmadı** (mircon.de bağlantıyı kesti; Nexus girişli) | Belirtilmemiş | Resmî destek 1.113–1.143 | 1.174 elle denenecek |
| **W.R.E.C.K.** (Lav) | Module System derleyicisi (hızlı, iyi hata) | nexusmods.com/mbwarband/mods/5981 | **Hayır** (Nexus girişli) | Belirtilmemiş | — | Python 2.6/2.7 ister; UW kendi derleyicisini kullanır, yalnız `.py` modları için |
| **WSE2** | Motor genişletici | TaleWorlds forum konu 384882 | **Hayır** (forum) | Belirtilmemiş (eski WSE kaynağı WTFPL) | Her Warband modülüyle uyumlu (konu metni) | Oyun klasörüne kurulur: yedek şart |
| **TweakMB** | Oyun ayarı yamaları | Nexus | **Hayır** | Belirtilmemiş | Native 1.143 | UW'nin kendi `tweak`'i aynı işi yapıyor; isteğe bağlı |
| **Oyunun Edit Mode'u** | Sahne düzenleme (oyun içi) | Oyunun kendisi | Kurulum gerekmez | TaleWorlds | Evet | Studio yalnız modu açıp oyunu o sahneyle başlatır (ayar yeri F0'da doğrulanır) |
| **Zed + UW LSP** | Kod | Ayrı oturumda kuruluyor | — | — | — | |

Bulgu: Nexus ve TaleWorlds forumu otomatik isteklere 403 veriyor; Nexus'un doğrudan indirme API'si yalnız premium üyeye
ve kişisel anahtarla açık. **Bu siteleri kazımak, sahibinin çerezini ya da oturumunu kullanmak yasak.**

## 2. İndirme kuralları (lisans ve güvenlik)

1. **Depoya ve release'e hiçbir araç dosyası girmez.** Depoda yalnız katalog (`studio/tools/catalog.json`): ad, iş, kaynak
   sayfası, sürüm, indirme adresi, **SHA-256**, lisans adı, yazar, çalıştırılacak `.exe`, okuduğu/yazdığı dosyalar.
2. Araçlar sahibinin makinesine iner: `%LOCALAPPDATA%\uw\tools\<araç>\<sürüm>\`. Silinince Studio yeniden indirir.
3. İlk indirmeden önce tek ekran: aracın adı, yazarı, kaynağı, lisansı, boyutu → "İndir". Onay araç başına bir kez.
4. Yalnız HTTPS ve katalogdaki izinli adresler (`github.com`, `objects.githubusercontent.com`, doğrulanırsa `mircon.de`).
   SHA-256 tutmazsa dosya silinir, açılmaz. Arşiv açarken klasör dışına yazma (zip-slip) engellenir.
5. Hiçbir kurucu yönetici olarak çalıştırılmaz. Araçlar `launch_exe`'nin dar kapısından açılır.
6. **Elle indirme yolu** (Nexus, forum): Studio aracın sayfasını tarayıcıda açar ("Bu dosyayı indir" der), İndirilenler
   klasörünü izler; katalogdaki SHA-256'ya uyan arşiv gelince kendisi açar ve kurar. Sahibinin yaptığı tek şey sayfadaki
   indir düğmesine basmak.
7. Oyun klasörüne kurulan araç (WSE2) için önce değişecek dosyaların yedeği alınır, "geri al" düğmesi olur.

## 3. Ayak işleri (Studio'nun arka planda yaptıkları)

Asıl değer burada: eski araçlar derlenmiş `.txt` / `.brf` düzenler, UW ise kaynak (`.uw`) tutar. Studio ikisini bağlar.

| Akış | Ne olur |
|---|---|
| **Aç** | `uw build` ile modu derler → araç için **çalışma kopyası** (`Modules/<mod>` staging) hazırlar → aracın ayar dosyasına oyun ve mod yolunu yazar → aracı açar |
| **İzle** | Araç açıkken çalışma kopyasındaki dosya değişikliklerini izler |
| **Geri getir** | Araç kapanınca (ya da "Kaydettim" deyince) değişen `.txt`'leri eskisiyle karşılaştırır; değişen kayıtları `uw_decomp` / `uw_record_patch` ile `.uw` kaynağına yazmayı **önerir**: "3 birlik, 1 eşya değişti — projene yazayım mı?" Onaysız kaynağa yazmaz; yazmadan önce yedek alır |
| **Çakışma** | Aynı kayıt hem `.uw`'da hem araçta değiştiyse ikisini yan yana gösterir, sahibi seçer |
| **Kaynaklar** | OpenBRF'in kaydettiği `.brf`'leri projenin `Resource/` klasörüne alır, `module.ini` `load_mod_resource` satırlarını kendisi ekler |
| **Dene** | Modu kurup oyunu başlatır (var: Oyna paneli), `rgl_log.txt` hatalarını Türkçe özetler |
| **Güncelle** | Katalogda yeni sürüm varsa haber verir; eski sürüm silinmeden kalır |

Veri kaybı kuralı: geri getirme akışı yuvarlak-yolculuk testleriyle (`.uw → .txt → araç düzenlemesi taklidi → .uw`)
kanıtlanmadan açılmaz.

## 4. Studio'nun ekranı (en az)

- **Sol menü:** Ana sayfa · Araçlar · Kod · Oyunda dene · Ayarlar. Başka sayfa yok (eski paneller Uzman'da donar).
- **Araçlar sayfası:** iş başına bir kart, kartta oyunun kendi resmi (Steam kopyasından, `game_art`):
  "Haritayı düzenle" (Thorgrim / Cartographer), "Birlik ve eşya düzenle" (Morgh), "Model ve doku" (OpenBRF),
  "Sahne düzenle" (oyunun Edit Mode'u), "Kod yaz" (Zed / yerleşik editör). Kartta yalnız durum ("Hazır", "İndir",
  "Elle indir") ve tek düğme ("Aç").
- **Alt şerit:** arka plandaki iş ("Morgh açık — değişiklikler izleniyor", "2 kayıt projene yazılmayı bekliyor").

## 5. Fazlar

| Faz | İş | Bitti ölçütü |
|---|---|---|
| **A0 Elle deneme** | Her aracı bir kez elle indir, Warband 1.174 + bir UW modu ile aç; çalışıyor mu, hangi dosyaları yazıyor, ayarını nereden okuyor. Sonuç katalog satırına ve `docs/CHECKUP.md`'ye | Her araç için "çalışıyor / geçici çözümle / çalışmıyor" |
| **A1 Katalog + indirici** | `catalog.json`, Rust indirici (HTTPS, izinli adres, SHA-256, zip-slip), elle indirme yolu (İndirilenler izleme), birim testleri | OpenBRF Redux tek tıkla iner ve açılır |
| **A2 Başlatıcı + yol ayarı** | Çalışma kopyası, aracın ayar dosyasına yol yazma, açma, kapanışı algılama | Morgh ve Thorgrim doğru modla açılır |
| **A3 Geri getirme köprüsü** | `.txt` farkı → `.uw` önerisi, yedek, çakışma ekranı, yuvarlak-yolculuk testleri | Morgh'ta değişen birlik `.uw`'ya onayla yazılır, veri kaybı yok |
| **A4 Kaynak köprüsü** | OpenBRF `.brf` → `Resource/`, `module.ini` | Yeni model oyunda görünür |
| **A5 Ekran** | §4 menü ve Araçlar sayfası; eski paneller Uzman'a | Sahibi 5 işi Studio'dan başlatabilir |
| **A6 Temizlik** | Kullanılmayan kendi editörlerimiz (birlik kartı, harita atölyesi, karakter stüdyosu) silinir | Kod tabanı küçülür |

Her faz sonunda sahibi tek adımlık, 2 dakikalık bir deneme yapar.

## 6. Açık riskler

- Morgh resmî olarak 1.143'e kadar destekliyor, Thorgrim 2008 tarihli: 1.174 `.txt` biçimleriyle uyumu A0'da elle
  doğrulanmadan katalogda "hazır" yazılmaz.
- Cartographer Module System `.py` bekler; UW `.py` üretmez. A0'da `.txt`/`.obj` yolu denenir, olmazsa katalogdan çıkar.
- Lisansı belirtilmemiş araçlar yalnız sahibinin kendi makinesine, kendi isteğiyle iner; Studio onları yeniden dağıtmaz.
- Elle indirme yolunda SHA-256 bilinmezse ilk dosya sahibinin onayıyla kabul edilir, özeti kataloğa yazılır.

Kaynaklar: github.com/Swyter/openbrf-redux · github.com/Swyter/cartographer · github.com/swyter/wse ·
signpath.org/projects/openbrf-redux · forums.taleworlds.com (konu 5646 Thorgrim, 384882 WSE2, 325102 W.R.E.C.K.) ·
nexusmods.com/mountandblade/mods/1798 (Morgh) · nexusmods.com/mbwarband/mods/5981 (W.R.E.C.K.) ·
mbmodwiki.github.io/OpenBRF · moddb.com Thorgrim harita öğreticisi.
