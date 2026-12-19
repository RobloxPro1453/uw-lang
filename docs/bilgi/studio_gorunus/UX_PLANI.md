# UW Studio — UX/UI baştan kurulum planı (2026-12-19)

Sahibi: "plan yapmadan yama gibi yapınca olmuyor; 10 kere revize ettirdim hâlâ çok kötü."
Bu belge o yamaları durdurur. Kod bu plana göre, faz faz ve her fazda sahibinin onayıyla yazılır.
Kurallar `TASARIM_SISTEMI.md`'de kalır (renk, yazı ölçeği, tema); bu belge **ne nerede, nasıl davranır** sorusunu çözer.

---

## 0. Neden 10 revizyon tutmadı (kök neden)

1. **Aşağıdan yukarı yama.** Her turda var olan sayfayı alıp yazı gizledim, kutu kaldırdım. Sayfaların kendisi
   bir IDE'nin araç pencereleri olarak doğmuştu (28 panel, her biri ayrı oturumda, kendi araç çubuğu, kendi
   süzgeç çipleri, kendi "inspector"ı ile). Yama bu iskeleti değiştirmez; görünen kalabalık iskeletin kendisi.
2. **Kullanıcı ve görev tanımı yok.** Hiçbir sayfa "modcu burada ne yapmaya geliyor?" sorusundan kurulmadı;
   kitin veri şemasından (alan alan) kuruldu. Sonuç: her alan eşit önemde, her sayfa bir form.
3. **Ölçü yok.** "Daha az kalabalık" ölçülmedi. Sayılar (bu turda sayıldı, `<button`/`<input` kaynak sayımı):
   diyalog 200 düğme / 44 alan, tablolar 192 / 118, varlıklar 169 / 55, harita 157 / 65, çeviri 125 / 34.
4. **Yanlış yerde doğrulama.** Hep tarayıcı (mock) ekranında kendim baktım; sahibi masaüstünde denemeden
   "bitti" dedim. Sahibinin gözü tek kabul ölçütü olmalıydı.

## 1. Araştırmadan çıkan kurallar (kaynaklı)

| # | Kural | Kaynak |
|---|---|---|
| A1 | Varsayılan ekranda yalnız sık kullanılan az sayıda seçenek; gerisi **tek, görünür, adı açık** bir düğmenin arkasında. İlk ekranda duran her şey "önemli" sinyali verir. | NN/g Progressive Disclosure |
| A2 | Açılır katman **en fazla 2 seviye**; 3. seviye gerekiyorsa gruplamayı düzelt. | NN/g |
| A3 | **Tek gruplama düzeni**, her yerde aynı. Retool 100+ bileşendeki 40 farklı bölümü 3 etki grubuna indirdi. | Retool inspector |
| A4 | Önce **şeyi** seç, sonra özelliklerini gör; genel seçim ile ayrıntılı düzenleme ayrı. | Retool, Unity authoring flows |
| A5 | Bağlam değişince **yerleşim oynamaz**; içerik aynı yerde değişir. Seçim hem listede hem önizlemede görünür. | Unity |
| A6 | Menüye gömülü ikon yerine **görünür, yazılı** kontrol; sık açılıp kapanan şey için en doğrudan kontrol (onay kutusu > açılır liste). | Figma UI3 |
| A7 | Temelden farklı olan değeri **işaretle** (Unity'de kalın yazı) — bizde "oyunun değerinden farklı". | Unity |
| A8 | Editörü teknoloji değil **akış** belirler; sık tekrarlanan işin tık sayısını say, en sık olanı önce düzelt. | Game Developer, "Don't fear the Hammer" |
| A9 | Görev odaklı gezinme içerik odaklıya göre öğrenilebilirlik ve verimi anlamlı artırır. | Tampere tezi; Intercom IA |
| A10 | Fikirli yazılım: seçeneklere "hayır" de; komut menüsü her şeye kısa yol olsun. | Linear method |
| A11 | Geçişi kademeli yap, **eskiye dönüş anahtarı** bırak; uzun oturumda dene, ilk izlenimde değil. | Figma UI3 (yüzen paneller betadan sonra geri alındı) |
| A12 | Karmaşıklığı katmanına göre adlandır (bilgi / niyet / ortam); "tek mutlu yol" tasarlama. | NN/g 5 katman |

Örnek araçlar: Morgh's Editor (Warband): birlik/eşya/fraksiyon/parti için tek tablo ekranı; sevilmesinin nedeni
basit liste + değer. RPG Maker veritabanı: tür başına sabit bir sayfa düzeni; topluluk "veritabanı arayüzünden
bıkanlar" için CSV aracı yazmış (yoğun form = kötü). Bannerlord resmî kitinde birlik editörü yok; topluluk
"XML'e dokunmadan" oyun içi tasarımcı yazmış: modcu dosya değil **sonuç** görmek istiyor.

## 2. Kullanıcı ve işleri

**Birincil kullanıcı:** sahibi. Warband'ı iyi bilir, Module System bilmez, teknik terimden yorulur. Türkçe.
İkincil: topluluk modcusu (aynı profil). Üçüncül: uzman (kod yazar, kit adlarını bilir).

**En sık 10 iş** (sıklık tahmini; Faz 0'da sahibiyle doğrulanır):

| # | İş | Bugün kaç adım / nerede takılıyor |
|---|---|---|
| G1 | Yeni bir birlik yap (var olana benzeterek) | "Yeni" → id ister → "like" kavramı → form |
| G2 | Bir birliği değiştir (ad, seviye, teçhizat) | Liste "Projem"de boş, "Tümü"ne geç, "Düzenle", kaydet |
| G3 | Terfi ağacını kur / gör | Ağaç ayrı görünüm, düzenleme listede |
| G4 | Yeni eşya yap / fiyatını, gücünü değiştir | Eşya kartı |
| G5 | Fraksiyon / lord / şehir ekle-değiştir | 3 ayrı sayfa (Fraksiyonlar, Partiler, Harita) |
| G6 | Haritaya yer koy | Harita, 15+ araç düğmesi |
| G7 | Bir konuşma / menü yaz | Diyalog, kartlar + sağ form |
| G8 | Oyunun bir sayısını değiştir (ödül, maaş) | Oyun ayarları, 491 ayar |
| G9 | Oyunda dene, hata gör | "Oyunda dene", konsol |
| G10 | Modu paylaş / paketle | Paketleme (araçlar altında gömülü) |

Uzman işleri (kod yazma, kit sorgusu, decompile, kapsam, izleme) **ayrı bir moda** gider (§3).

## 3. Bilgi mimarisi: 28 panel → 7 alan + Uzman modu

İki mod, Ayarlar'dan ve sol alttan tek anahtar: **Modcu** (varsayılan) ve **Uzman**. Bugünkü
"geliştirici ayrıntıları" anahtarı bu olur. Modcu modunda kit adı, dosya yolu, satır no, ham sayı **hiç** görünmez.

| Sol gezinme (Modcu) | İçine giren bugünkü paneller | Not |
|---|---|---|
| **Ana sayfa** | welcome | Proje durumu + "kaldığın yer" + 10 işin kısa yolları |
| **Ordular** | tables: troops, party_templates · character (görünüm) · terfi ağacı | Ağaç bu alanın varsayılan görünümü; birlik kartı yanında açılır |
| **Eşyalar** | tables: items · model3d (eşyanın modeli) | Model ayrı sayfa değil, kartın "Görünüm"ü |
| **Dünya** | map · tables: factions, parties · sceneprop | Harita merkez; şehir/lord/fraksiyon haritadan seçilip kartta açılır |
| **Hikâye** | dialog (diyalog + menü) · tables: quests · flow (akış görünümü) | Akış ayrı panel değil, hikâyenin görünüm anahtarı |
| **Kurallar** | tweak · tables: skills ve diğer küçük tablolar · translate | "Oyunun sayıları" + "Metinler (çeviri)" |
| **Oyna ve paylaş** | play · package · problems | Tek sayfa: Oyunda dene → sorunlar → paketle |

| Uzman modunda ek | Bugünkü paneller |
|---|---|
| Kod | editor, explorer |
| Araçlar | atlas, references, forge, decompile, coverage, watch, sim, audit, assets, photo, team, console |
| Yardım | academy (Modcu'da da "Yardım" olarak sol altta) |

Silinecek kabuk parçaları: üst "Menü" düğmesi (komut menüsüne iner), `ActivityBar.tsx`, `SideBar.tsx`,
dockview sekme şeridi (Modcu'da tek sayfa; Uzman'da kalır), sayfa içi "Yenile"/"F5"/"Yedekler" düğmeleri
(Uzman'a).

## 4. Sayfa şablonları (her sayfa bu 4'ünden biri; başka şablon yok)

### Ş1 — Koleksiyon (Ordular, Eşyalar, Fraksiyonlar, Görevler, küçük tablolar: 27 tür tek şablon)

```
┌ Başlık: "Birlikler"           [Ara……………]  [Görünüm: Liste | Ağaç]   [+ Yeni birlik] ┐
├ Liste (sol, 280px)        │ Kart (orta, okunur genişlik ≤ 760px)   │ Önizleme (sağ, 300px, isteğe bağlı) ┤
│ ad · küçük özet           │ Ad (düzenlenebilir başlık)             │ 3B / ikon / harita konumu         │
│ "projende" işareti        │ 1 satır özet · [Kaydet] (tek birincil) │                                   │
│                           │ 2–4 bölüm (her biri ≤ 6 alan)          │                                   │
│ Süzgeç: tek açılır liste  │ ▸ Daha fazla (tek katman)              │                                   │
└───────────────────────────┴────────────────────────────────────────┴───────────────────────────────────┘
```
- Liste varsayılanı **hepsi** (oyunun + projenin), proje kayıtları üstte ve işaretli. "Projem/Tümü" ikiliği kalkar.
- Oyunun kaydını açmak için "Düzenle" yok: ilk değişiklikte otomatik "projeye kopyala" (alt çubukta "Bu birlik
  artık projende" bildirimi + geri al). Yanlış kopya korkusu geri alma ile çözülür (A8: tık sayısı).
- "Yeni" = 2 adımlı sihirbaz (A1 staged): **neye benzesin** (arama listesinden seç) → **adı, fraksiyonu** → Oluştur.
  id otomatik (addan), Uzman'da düzenlenir.
- Kart bölümleri tür başına **elle seçilmiş** (şemadan değil). Birlik: Kim / Güç / Silahlar / Teçhizat.
  Eşya: Ne (tür, fiyat) / Güç / Görünüm. Fraksiyon: Ad, renk, kültür / İlişkiler / Lordları.
- Farklı değer işareti (A7): alanın yanında nokta + "oyunda: 12" ipucu; tıklayınca geri al.

### Ş2 — Tuval (Dünya/harita, Hikâye/akış, Ekranlar)

```
┌ Başlık  [Ara]  [Araç: Seç | Ekle ▾ | Taşı]  ……  [Görünüm ▾] ┐
├ Tuval (tam alan)                          │ Seçilenin kartı (Ş1 kartı, dar) ┤
└ Alt şerit: yalnız seçim durumu / ipucu ─────────────────────────────────────┘
```
- Araç çubuğu **en fazla 5 kontrol**. Harita: Seç, Yer ekle ▾ (şehir/kale/köy), Boya ▾ (arazi), Görünüm ▾
  (3B, su, ızgara), Geri al. Bugünkü "Yakala 0,25, Tel kafes, Statik su F3, Prosedürel üret, UW üret, F5, F6"
  Görünüm/Uzman menüsüne.
- Sağdaki kart Ş1 kartıyla **aynı bileşen** (A3, A5).

### Ş3 — Ayar listesi (Kurallar: oyun sayıları, metinler)

- Solda **konu** (Savaş, Ekonomi, Parti…), ortada ayar satırı: insan diliyle ad + değer + "oyunda: X".
  Sağ inceleme paneli **yok**; satır tıklanınca altında 2 satırlık açıklama açılır.
- Süzgeç: yalnız "Değiştirdiklerim". Risk harfleri, kit kanıtı, önizleme çekmecesi Uzman'da.

### Ş4 — Pano (Ana sayfa, Oyna ve paylaş)

- Üstte tek büyük eylem (Ana sayfa: "Kaldığın yerden devam"; Oyna: "Oyunda dene").
- Altında en fazla 6 kart; her kart bir iş (G1–G10) veya bir durum (son hatalar, son değişiklikler).

## 5. Etkileşim kuralları (bütçe — her sayfada ölçülür)

| Ölçü | Sınır (Modcu modu) |
|---|---|
| Birincil düğme (dolu renk) | sayfa başına **1** |
| Sayfa araç çubuğu kontrolü | **≤ 5** (Ş2), **≤ 4** (Ş1) |
| Varsayılan görünen alan | **≤ 16** kart başına (bölüm başına ≤ 6) |
| Açılır katman | **≤ 2** seviye |
| Sekme | Kartta **yok**; yalnız sayfa görünüm anahtarı (Liste/Ağaç gibi) |
| Kit adı, dosya yolu, satır no, ham sayı, onaltılık | **0** |
| Aynı uyarının tekrarı | **1** yer (alt durum şeridi) |
| Uyarı metni | insan dili + ne yapmalı; kit sabiti yok |
| Simge | yalnız yazıyla birlikte (A6); tek başına ikon yalnız evrensel olanlar (ara, kapat, geri al) |

Kaydetme modeli (veri kaybı kuralı gereği **değişmez**): açık Kaydet + Ctrl+S, kaydedilmemiş değişiklik alt şeritte
tek yerde ("3 kayıtta değişiklik — Kaydet"). Sayfa değişince taslak korunur (bugünkü davranış).

## 6. Görsel sistem (değişiklik az)

`TASARIM_SISTEMI.md` jetonları kalır. Eklenenler: kart başlığı 26px, bölüm başlığı 15px yarı kalın, alan etiketi
13px soluk, sayı kutusu 24px. Aralık ritmi 8'in katları. Satır yüksekliği: liste 44px (ad + özet), ayar 40px.
Kenarlık yerine boşluk ve tek ince ayırıcı. Renkli rozet yok; durum yalnız nokta + kelime.

## 7. Bileşen kiti (önce bu, sonra sayfalar)

Tüm sayfalar yalnız bu parçalardan kurulur; sayfaya özel stil yasak (lint: `style={{` sayısı izlenir).

| Bileşen | Görev |
|---|---|
| `AppShell` | sol gezinme (7 alan), alt durum şeridi, komut menüsü |
| `PageHeader` | başlık, arama, görünüm anahtarı, tek birincil eylem |
| `CollectionPage` | Ş1 iskeleti (liste/kart/önizleme), seçim, boş durum |
| `RecordCard` | ad başlığı, özet, bölümler, "Daha fazla" |
| `Field` türleri | Metin, Sayı, SayıKutusu, Çubuk, Seç (arama), Renk, Bayrak grubu, Liste (eşya listesi) |
| `MoreSection` | tek katmanlı açılır bölüm |
| `CanvasPage` | Ş2 iskeleti |
| `SettingsList` | Ş3 |
| `Dashboard` | Ş4 |
| `Wizard` | 2–3 adımlı oluşturma |
| `EmptyState`, `Toast`, `ConfirmUndo` | durumlar |

Her bileşen **Galeri** sayfasında (Uzman > Galeri) üç temada gösterilir; sahibi önce yalnız galeriyi onaylar.

## 8. Fazlar (her faz sonunda sahibi masaüstünde dener; onay yoksa sonraki faz başlamaz)

| Faz | İş | Sahibinin kontrolü (2 dk) |
|---|---|---|
| **F0 Ölçüm** | Bugünkü 10 işi tek tek yap; her biri için tık sayısı, ekran görüntüsü, takıldığı yer. Sayfa bütçe ölçer betiği (görünür düğme/alan/ikon sayar) | Yok (benim işim) |
| **F1 Kit + Galeri** | §7 bileşenleri, Galeri sayfası | "Galeri'yi aç, kartlar/listeler/düğmeler hoşuna gidiyor mu?" |
| **F2 Kabuk** | 7 alanlı gezinme, Modcu/Uzman anahtarı, komut menüsü; eski kabuk "Eski görünüm" anahtarı ile duruyor (A11) | "Sol menüde aradığın her şeyi bulabiliyor musun?" |
| **F3 Ordular** | Ş1 + birlik kartı + ağaç + "Yeni birlik" sihirbazı | G1, G2, G3'ü yap |
| **F4 Eşyalar + küçük tablolar** | Aynı Ş1, tür başına kart tanımı (27 tür) | G4 |
| **F5 Dünya** | Ş2 harita + fraksiyon/parti kartları | G5, G6 |
| **F6 Hikâye** | Ş2 diyalog/menü/akış | G7 |
| **F7 Kurallar** | Ş3 oyun sayıları + metinler | G8 |
| **F8 Ana sayfa + Oyna ve paylaş** | Ş4 | G9, G10 |
| **F9 Temizlik** | Eski kabuk, eski sayfalar, ölü CSS silinir; bütçe ölçer CI'da | Son tur: 10 işin hepsi |

Her faz: bütçe ölçer temiz (§5), `tsc` temiz, ilgili birim testleri, F0'a göre tık sayısı düştü, sahibi onay.

## 9. Ölçüt (bitti ne demek)

- 10 işin her biri F0'daki tık sayısının **yarısı veya altı**.
- Her Modcu sayfası §5 bütçesinde (ölçer betiği sayar).
- Sahibi 10 işi **yardımsız** yapar ve "kayboldum" demez.

## 10. Sahibine sorular (yalnız yön; teknik kararlar bende)

1. 7 alanlı gezinme (§3) sana doğal geliyor mu, yoksa adlar başka mı olmalı?
2. Oyunun kendi kaydına dokununca **otomatik projeye kopyalasın** mı (§4 Ş1), yoksa "Düzenle" düğmesi kalsın mı?
3. En sık yaptığın 3 iş hangisi? (§2 tablosunun sırası buna göre düzelir.)

Kaynaklar: nngroup.com/articles/progressive-disclosure · nngroup.com/articles/complex-application-design-framework ·
retool.com/blog/simplifying-retools-inspector · unityeditordesignsystem.unity.com/patterns/authoring-flows ·
figma.com/blog/our-approach-to-designing-ui3 · gamedeveloper.com/design/don-t-fear-the-hammer-the-importance-of-ux-in-editors-tools ·
figma.com/blog/the-linear-method-opinionated-software · nexusmods.com/mountandblade/mods/1798 (Morgh's Editor) ·
rpgmakerofficial.com/product/MZ_help-en/01_08_01.html · trepo.tuni.fi (görev tabanlı gezinme tezi) · intercom.com/blog (IA).
