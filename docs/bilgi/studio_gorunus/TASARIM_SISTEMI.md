# Studio tasarım sistemi (G03)

> Durum: **onaylı** (Claude, 2026-12-19; sahibi yönü seçti: "normal koyu ve açık tema sade profesyonel kurumsal, uwlang
> teması ortaçağ dokunuşlu"). Girdi: `ELESTIRI.md`. Kod: `studio/src/index.css` (değişkenler), `studio/src/ui/` (bileşenler).

## 1. Üç tema

| Tema | Kimlik | Yazı | Renk |
|---|---|---|---|
| **Koyu** (varsayılan) | Sade, kurumsal; VS Code / JetBrains yoğunluğu | Segoe UI / Inter; kod Cascadia Code | Nötr kömür zemin, tek çelik mavi vurgu |
| **Açık** | Aynı düzen, kâğıt beyazı | Aynı | Taş gri zemin, koyu lacivert vurgu |
| **UWLANG** | Aynı düzen + ortaçağ dokunuşu: parşömen yüzey, dövme demir başlık çubuğu, pirinç çizgiler, kırmızı mühür vurgusu | Başlıklar serif (Constantia, Palatino Linotype, Book Antiqua, Georgia; hepsi Windows'ta hazır, indirme yok); gövde yine Segoe UI | Parşömen, meşe, pirinç, mühür kırmızısı |

Kural: tema **yalnız renk, doku ve başlık yazısını** değiştirir. Boyut, boşluk ve düzen üç temada aynıdır. UWLANG teması
dokuyu yalnız çerçevede (başlık çubuğu, kenar paneller, diyalog başlıkları) kullanır; veri alanları (tablo, form, kod)
düz ve okunaklı kalır.

## 2. Ölçüler (üç temada aynı)

| Ölçü | Değişken | Değer |
|---|---|---|
| Yazı: küçük not, rozet | `--fs-xs` | 11px |
| Yazı: ikincil, etiket | `--fs-sm` | 12px |
| Yazı: gövde, liste, form | `--fs-md` | 13px |
| Yazı: bölüm başlığı | `--fs-lg` | 15px |
| Yazı: panel başlığı | `--fs-xl` | 18px |
| Boşluk ölçeği | `--sp-1..6` | 4, 8, 12, 16, 24, 32 |
| Satır (liste, tablo) | `--row-h` | 26px |
| Denetim yüksekliği | `--ctl-h` | 26px |
| Köşe | `--radius-control` | 3px |

Satır içi `fontSize` sayıları yasak: yalnız `var(--fs-*)`. Eski 9,5–12,5 arası on değer bu beşe toplandı.

## 3. Renk anlamı

- Kırmızı (`--error`): yalnız kaydı engelleyen hata.
- Turuncu (`--warning`): gerçek uyarı. Bilgi turuncu yazılmaz.
- Yeşil (`--success`): yalnız az önce olan başarı (kaydedildi, derlendi), kalıcı rozet değil.
- Mavi / mühür kırmızısı (`--accent`): tek birincil eylem ve seçim.
- Gri (`--muted`, `--faint`): her türlü bilgi.

## 4. Düzen kuralları

1. Bir panel = bir ana iş. Üstte en fazla bir araç çubuğu satırı; görünür düğme en fazla 5, gerisi "⋯" menüsünde.
2. Tek birincil düğme, araç çubuğunun sağ ucunda.
3. Ayrıntı sağ panelde ve katlanabilir; alt bölmeler varsayılan kapalı.
4. Konsol varsayılan kapalı; hata gelince durum çubuğunda rozet.
5. Arayüzde iç dil yok: görev numarası (S28, S09), kit dosya satırı (`module_troops.py:13`), iç terim (taslak, atlas,
   decompile, kit satırı) yalnız Ayarlar > "Geliştirici ayrıntılarını göster" açıkken.
6. Açıklama paragrafı yok: ipucu ya da tek satır.
7. Etiketler orantılı yazı; eş aralıklı yazı yalnız kod, kimlik ve sayı alanında.
8. Hata ekranı: ne oldu (insan dili) + ne yapmalı (düğme) + katlanır ayrıntı. Çiğ JavaScript hatası gösterilmez.
9. Boş durum: ikon + tek cümle + birincil eylem.
10. Proje kayıtları varsayılan; Native kayıtlar "Tümü" süzgecinde.

## 5. Studio kurgusu (sahibi 2026-12-19: "tüm ux kurgusunu baştan yap")

Studio bir kod editörü (IDE) gibi değil, **mod atölyesi** gibi kurulur. Kodu: `studio/src/components/NavSidebar.tsx`.

- **Sol gezinme kelimelerle:** proje adı, tek birincil "Oyunda dene", sonra alanlar: Genel bakış · İçerik (Birlikler, Eşyalar,
  Fraksiyonlar, Partiler, Parti şablonları, Karakter görünümü) · Dünya (Harita, Sahneler) · Hikâye (Diyalog ve menüler,
  Görevler) · Oyun (Ekranlar, Oyun ayarları, Çeviri) · Varlıklar (Modeller, Dosya kitaplığı) · Kod (Kod dosyaları) ·
  "Diğer araçlar" (kapalı açılır liste) · Ayarlar. İkon çubuğu ve kalıcı dosya ağacı yok; dosya ağacı "Kod dosyaları"nın alt görünümü.
- **Bir anda bir sayfa:** sekme şeridi yok (yalnız kod dosyalarında); sayfa değiştirmek açık sayfanın durumunu kaybettirmez.
- **Liste + belge:** kayıt sayfası solda sade liste (ad, altında kimlik ve tek bilgi), sağda belge: büyük ad, tek özet satırı
  (kimlik · fraksiyon · seviye · neyden türediği), sağ üstte Kod + tek birincil düğme (Kaydet; oyunun kendi kaydında "Düzenle"),
  altında sayfa sekmeleri (birlik: Genel / Nitelikler / Ekipman / Bağlantılar; diğer tablolar: Alanlar / Bağlantılar).
  Yan sütun yok. Alanlar etiket + girdi; değişen alanda yalnız küçük nokta ve geri al simgesi.
- **Seçiciler adla:** başvuru seçicilerinde büyük yazı oyun içi ad, küçük yazı kimlik.
- **Boş sayfa:** "Bu projede henüz X yok." + tek eylem; kendiliğinden oyunun kaydı seçilmez.

## 6. Uygulama sırası

1. Değişkenler ve satır içi yazı boyutlarının ölçeğe bağlanması (bütün Studio).
2. Tema adı: "Warband" → "UWLANG"; başlık serifi.
3. Kabuk: konsol kapalı başlar, geliştirici ayrıntısı anahtarı.
4. Tablo Editörü (en kötü panel) bu kurallarla yeniden düzenlenir; diğer paneller G08 görevleriyle aynı kalıba.
