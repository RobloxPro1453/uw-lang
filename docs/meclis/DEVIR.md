# Devir (`2026-11-29` akşam: belgeler yenilendi, 5 oyun deneyi turu işlendi, K-RENK/K-SİMGE düzeldi; sıradaki S)

> **Perspektif Anayasası (Asla Şaşma!):** **Module System = Assembly, UW = Python.** Derleyiciye mekaniğe özgü kelime
> eklenmez; yalnız genel dil yapı taşları ve kitten gelen motor kelimeleri. "Her şeyi kapsayamayız, her şeyi kapsatırız" (P0).
> **Dil tasarımı donmuştur:** `docs/meclis/v2/DIL_V1.md` (kararname 2026-11-29). Yeni yapı/kelime yalnız meclisle önce oraya.

## Neredeyiz

Büyük Meclis 2 (8 koltuk, çapraz sorgu, 3 masa, 5 durak grubu, karşı sınav, oy) bitti. Okuma sırası:
`docs/meclis/v2/SABAH.md` (1 sayfa) → `KARAR.md` → `DIL_V1.md` → `docs/ROADMAP.md` (yapım kitabı) → `SINAVLAR.md` →
`ESKI_DENETIM.md`. Çalışma kâğıtları `docs/meclis/v2/calisma/` (gerekmedikçe okunmaz).

### 2026-11-30: amiral gemisi mod, kör sınav girdisi, DeepSeek anlam verisi

- **Amiral gemisi mod** `examples/company/` (Free Company of Calradia): 11 dosya, 3041 satır UW, kitle derlenir, Warband'a kuruldu.
  1. oyun turu: 4 derleyici hatası + A0 düzeldi (CHANGELOG). 2. tur bulguları `docs/CHECKUP.md` > "Free Company: 2. turun
  bulguları" (9 madde, önce boş kalan parşömen ekran). Haftalık kota yenilenince oradan devam.
  Bulunan dil boşlukları `docs/KNOWLEDGE.md` > "Flagship mod" (Q girdisi). Sahibi: sistemlere giriş yolu serbest (VISION 11).

- **L&D anlatı atlası** (yerel, depoya girmez: `ornek mod mekanik arastirmasi (stres testi)/ligh and darkness bastan sona tum hikaye/`):
  Chapter I'in 13 sahne kartı, kronoloji, kişiler, mekânlar, belirsizlikler, `09_KOR_SINAV_KONTROLU.md`. **Amacı (sahibi):**
  v1 bitince mühürlenir, yapay zekâ yalnız bunu okuyup modu birebir yapar = ROADMAP > **P**. Kör kalsın diye **S1'de okunmaz**
  (S1'in girdisi aynı klasördeki `light-and-darkness-report/`). Açık: A09 turnuva sırası ve Darkness finali kaynakta çelişkili;
  lisansı belirsiz görseller Git'e eklenmez.
- **DeepSeek anlam verisi** `kit-meta/anlam/` (son bütçe, $1.87): işlemler 1057/1060 (tür, birim, bağlam), `game_*` 49 + `ti_*` 46,
  slotlar 569/569, globaller 793/793, betik sözleşmesi 46/610, **S1 kit kopya kâğıdı** (113 mekanik, `s1/`), **S2 Module System
  tarafı** (`s2/`), motor tuzakları (`tuzaklar/`). Kanıt satırları `py/anlam_check.py` ile denetli (S1 notlarında 8 geçersiz);
  anlamlar doğrulanmamış okuma: S1/S2'de kullanmadan önce örnekle.
- Kök toparlandı: eski kopyalar `_yerel-arsiv/` (yerel, `README.md` nedenleri yazar).

## ⏵ Önce: S — Stres sınavı ve kolaylık turu (`docs/ROADMAP.md` > S; kod yok)

Light & Darkness envanterinin 11 bölümü v1 ile yazılır (S1), v1'in yazım uzunluğu Native ve bugünkü UW ile ölçülür (S2),
boşluklar ve uzun yazımlar sadeleştirme meclisiyle DIL_V1'e işlenir (S3), sınav metinleri son yazıma çekilir (S4).
Sahibi sözdizimini karışık buluyor: S2/S3'ün ölçüsü "v1 hiçbir mekanikte bugünkü UW'den uzun ve zor değil".

## Bu hafta (kota 5 Aralık'ta yenilenene dek): yalnız küçük hazırlık işleri

Sahibi 2026-11-29: "büyük iş yok; haftaya kota yenilenince yol haritasına başlıyorum." Kod yazılmaz; her iş tek oturumluk.

| # | İş | Kim | Neden (sonuç) |
|---|---|---|---|
| H1 ✅ | `docs/meclis/v2/STRES_LND.md` iskeleti: L&D raporunun 11 bölümündeki mekanik başlıkları tabloya, sonuç sütunu boş | Claude (+Haiku) | S1 boş sayfadan başlamaz; pencere yazmaya gider ✅ 2026-11-29: 113 mekanik |
| H2 ✅ | S2 için 10 mekaniğin seçimi ve her birinin bugünkü UW / Native karşılığının dosya yeri | Claude | S2 ölçümü hazır girdiyle başlar ✅ 2026-11-29: STRES_LND §S2, M1–M10 |
| H3 ✅ | S3 gündemi: bilinen kolaylık sorunları (kısa yazımlar, `troop`/`agent` ayrımı, `== 0` yerine `bool`, uzun olay adları, `key_` öneki, `.agent` ile kişi bulma; sahibinin önerisi 2026-11-29: satır sonunda `;` C++ gibi serbest olsun, kopyala-yapıştırda girinti/boşluk kaybı kodu bozmasın — DIL_V1 §1 `;` ayırıcıyı ve `{ }` bloklarını zaten veriyor, girinti anlamsız; açık: sondaki `;` ve tek satıra birleşmiş kod için satır-devamı kuralı) | Claude | Sadeleştirme meclisi ilk dakikadan karar tartışır ✅ 2026-11-29: `S3_GUNDEM.md` G1–G6 |
| H4 ✅ | `cv guard` kalibre hatasını paket dersi olarak bildir (`cv lesson --evrensel`) | Claude | Kanca yanlış uyarı verip işi durdurmasın ✅ 2026-11-29: bu makinenin evrensel katmanına |
| H5 ✅ | `docs/CHECKUP.md` oyun sınavlarını dene, sonucu yaz | **Sahibi** | ✅ 2026-11-29: 5 tur (doldurulmuş sayfalar `docs/arsiv/checkup-2026-11.md`) |
| H6 | `examples/alex` commit'lenmemiş değişiklikleri (`main.uw`, `features/goldcounter.uw`) ve `uwlang_icons/` için karar: kaydet mi, kalsın mı | **Sahibi** | Çalışma ağacı temiz başlar |
| H7 | `docs/meclis/v2/SABAH.md` ve `DIL_V1.md` okunur; kısa yazım kararı S2 tablosundan sonra | **Sahibi** | Karar ölçüyle verilir, sezgiyle değil |

**29 Kasım akşamı (oyun deneyleri):** sahibi 5 tur denedi; her bulgu mikro (sınav kodu) / makro (derleyici) diye ayrıldı
(kararname "Oyun bulgusu önce sınıflanır"). Mikro düzeltmeler `examples/alex`'te. Makro: **K-RENK** ve **K-SİMGE** derleyicide
düzeldi (648 test geçti) ve **oyunda doğrulandı** (renkler doğru, partiye şehir simgesi kondu); **K3** değirmenin
görünmemesinin nedeni çıktı (A0 düzeltir); Esc'nin duraklatma menüsünü açması motor davranışı. Açık kalanlar:
`docs/CHECKUP.md` "Henüz düzelmeyenler" ve ROADMAP A8. Sahibinin iki dil sorusu (özellik yalnız belli yerde; kendi görev
sahnesi, ör. zindandan kaçış) C durağında; zindandan kaçış ilk sınavı olur. CHECKUP biçimi: numaralı deneme, "Beklenen"
alt maddeleri, boş "Sonuç" satırları, ajan terimi yok (sahibi bunu çok kolay buldu, hafızada "CHECKUP in plain words").

Kota yenilenince: yeni oturum, "merhaba", `/loop başla` → S.

## Sonra: A0 — Native belleği ve Anayasa temizliği (`docs/ROADMAP.md` > A0)

**Bugün kayıt bozan üç hata var** (`ESKI_DENETIM.md` K1–K3): UW listeleri Native'in ilişki dizisinde (`trp_player`
slot 162..253), `s60-67`/`pos56-63` Native'de kullanılıyor, `party.mill = 250` köy ticaret fiyatı dizisinde. A0 bunları
genel bellek kuralıyla kapatır (U9: `uwstore_*` + `kit-meta/slot_bases.toml`; yazmaç ölçümü), kapalı kelime listesi testini
ve "UW ataması Native aralığında = 0" testini kurar. Sonra A (önce araç: `--debug` çekirdekte + `uw log`; sonra deney turu).

1. A0.1–A0.11 sırayla (ROADMAP). Biçim 2 kilit göçü sahibinin Alex kayıtlarını bozar: rapor "kurtarma, garanti değil" der.
2. Sahibine yalnız dil kararı sorulur (sahibi 2026-11-29: "sınav modunun ayarı dil sorusu değil"): kısa yazımların
   (`menu`/`talk`) kalkması; öneri 3 sınavı yeni yazımla dene, sonra karar. Değirmen altını ve koşma tuşu sınav modunun
   ayrıntısıdır: Claude kendi seçer, sahibine sorulmaz.
3. DIL_V1 §22 G1–G3 (sabah denetimi): EBNF uçları ve `free()` kapandı; nesnesiz kit işlemi adı (`screen.*`) B2'de belgelenir.

## Çalışma düzeni

- Kodu yalnız Claude yazar (alt ajanlar yalnız okuma, denetim, belge düzeltmesi). Ölçü = dil sınavı (UW ile yazılıp oyunda çalışan program). Bağlam ~250k'yı geçince yeni oturum.
- PATH'teki `uw` kendini günceller; sahibine `cargo install` söyleme. Atlas 2026-11-29'da yeniden döküldü (`globals` alanı).
- Ölçüler (2026-11-29, komuttan): kapsam dört rakam 1013 adlandırılan / 663 indirilen / 7 altın / 0 oyunda (1060); `uw view` 9035/85308 (%10,6); sınav 1/11 oyunda; testler 646 geçti.
- Çalışma ağacında sahibine ait commit'lenmemiş dosyalar var (`examples/alex/main.uw`, `features/goldcounter.uw`,
  `uwlang_icons/`): dokunma, sahibine sor.

## Haftanın Tuzakları

- `crates/uw_core/src/lower/*.rs` içinde yorumda bile `"speed_modifier"`, `"troop_set_name"`, `"get_player_agent_no"`,
  `"key_is_down"`, `"trp_player"` geçemez (`lower_core.rs` bekçi testi).
- Sayılar binde birlik (`×1000`); **nesne tutan değer id'yi olduğu gibi taşır** (`Scaled::Engine`). Yeni değer kaynağı
  eklerken hangisi olduğunu test et (`call_kind`, `getter_kind`, `expr_kind`).
- Motor aynı anda tek presentation gösterir; görev tetiklerinde koşul ve gövde ayrı çalışır (her biri tetik değerini
  kendisi okur).
- Std dosyası her derlemeye girer; kullanılmayan fonksiyon atılır, kitin kuramadığı std fonksiyonu yalnız çağrılırsa hata.
- PowerShell here-string ile Rust düzenlerken satır sonu kaybolabiliyor (bir kez `///` yorumu koda yapıştı): derle, bak.
- Warband `.sav` uyumu için `slots.lock` numaraları asla küçülmez; liste blokları yalnız boş slota büyür.
- `cv council` bu makinede dış motor bulamıyor (CLI yok, DeepSeek bakiyesi yok) ve `.evrim/otonom/MECLIS.md`'yi ezer;
  meclis koltukları Claude ile yazılır.
- Kota kancası (`cv guard`, "kalibre") haftalık kotayı fazla gösteriyor (2026-11-29: kanca %95, gerçek %69). Karardan önce
  `mcp__ccd_session_mgmt__get_usage`.

## Belge yenilemesi (2026-11-29 öğleden sonra)

Eski meclisler, teftiş planı, öneri havuzu, CHECKUP/KNOWLEDGE tarihçesi `docs/arsiv/`'de (sicil ARS-09…13, HARITA).
CHECKUP yalnız sahibinin elle deneyeceklerini tutar; hatalar ve deneyler ROADMAP A0/A'da. "Kodu ucuz model yazar" anlatımı
AGENTS/WORKER/VISION'dan kalktı; eski kararnameler "(yerini aldı: …)" işaretli; `finalForm` O durağına bağlandı.
Bilerek bırakılan: 137 eski `cv/T-*` dalı (git birleştirilmiş göstermiyor; silmek geri alınamaz, sahibine sorulur).
