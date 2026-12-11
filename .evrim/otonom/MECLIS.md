# Meclis Müzakere Planı

- Tarih: 2026-12-11T11:09:24.755Z
- Konu: K4: cekirdek lexer'a ciplak dolar-global tokeni eklensin mi? Kanit: T30/T34'te 9 kasa var tanimlariyla tasindi; kalan kullanim ms blogunda kit globalleri () ve warn veriliyor. Token sozdizimini genisletir ama var disi yazimi kolaylastirir.
- Karar / Kip: `light` — Hafif Meclis (2 koltuk)
- Gerekçe: Hafif meclis istendi (5s %85, hafta %74 (kalan %26)): 2 odaklı koltuk ekonomik katmanlarla (haiku/sonnet/yerel CLI/ucuz API) çalışır.
- Karmaşıklık: `low` (istenen: `low`, derinlik: `light`)
- Plan / Kota: 5s %85, hafta %74 (kalan %26)
- Yerel CLI'lar: (yok)
- API Anahtarları: deepseek
- Lisans Politikası: `open-source` (Yalnız izin verici lisanslar (MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC) incelenir; copyleft/lisanssız koddan uyarlama yasaktır.)

## Lisans ve Araştırma Rehberi

Dağıtım/ticari kullanım politikası (open-source): Açık kaynak referans ve kod incelemelerini YALNIZCA MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC lisanslı projelerle sınırlandırın; GPL/AGPL/SSPL veya lisanssız depolardan kod/tasarım kopyalamayın.

## Koltuk Dağılımı

| Koltuk | Rol | Motor | Katman | Model |
|---|---|---|---|---|
| `arch` | Mimari & Sistem | `deepseek` | `economy` | `deepseek-flash` |
| `risk` | Şeytanın Avukatı & Risk/Lisans | `claude-subagent` | `haiku` | `haiku` |

## Kör Sentez Protokolü

1. Koltuk yanıtlarını birbirinden yalıtılmış (kör) biçimde topla.
2. Uzlaşı ve çatışma noktalarını ayrıştır; çoğunluk baskısına değil kanıta bak.
3. Lisans kuralını (open-source) doğrula.
4. Tek bir net mimari karar ve en küçük sonraki adımı çıkar.

## Koltuk İstemleri (Kör Müzakere)

### Mimari & Sistem (`arch` · `deepseek/economy`)

```xml
<role id="arch" engine="deepseek" tier="economy">
Sen "Mimari & Sistem" koltuğundaki bağımsız meclis üyesisin.
Odak açın: Sistem sınırları, veri akışı, modülerlik, geriye dönük uyumluluk ve bakım yükü.
</role>

<topic>
K4: cekirdek lexer'a ciplak dolar-global tokeni eklensin mi? Kanit: T30/T34'te 9 kasa var tanimlariyla tasindi; kalan kullanim ms blogunda kit globalleri () ve warn veriliyor. Token sozdizimini genisletir ama var disi yazimi kolaylastirir.
</topic>

<license_policy mode="open-source" restricted="true">
Dağıtım/ticari kullanım politikası (open-source): Açık kaynak referans ve kod incelemelerini YALNIZCA MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC lisanslı projelerle sınırlandırın; GPL/AGPL/SSPL veya lisanssız depolardan kod/tasarım kopyalamayın.
</license_policy>

<context>
Plan/Kota: 5s %85, hafta %74 (kalan %26).
</context>

<instructions>
1. Diğer üyelerin görüşünü görmeden tamamen bağımsız analiz yap (kör müzakere).
2. Kendi açından en önemli 3-5 somut bulguyu, riski veya mimari öneriyi kısa maddeler halinde yaz.
3. Varsa daha basit veya daha ucuz bir alternatif öner; belirsizlik varsa açıkça işaretle.
4. Gereksiz uzun anlatımdan ve kapsam dışı özellik önermekten kaçın.
</instructions>
```

### Şeytanın Avukatı & Risk/Lisans (`risk` · `claude-subagent/haiku`)

```xml
<role id="risk" engine="claude-subagent" tier="haiku">
Sen "Şeytanın Avukatı & Risk/Lisans" koltuğundaki bağımsız meclis üyesisin.
Odak açın: Kör noktalar, başarısızlık kipleri, güvenlik açıkları, gizli varsayımlar ve lisans uyumu.
</role>

<topic>
K4: cekirdek lexer'a ciplak dolar-global tokeni eklensin mi? Kanit: T30/T34'te 9 kasa var tanimlariyla tasindi; kalan kullanim ms blogunda kit globalleri () ve warn veriliyor. Token sozdizimini genisletir ama var disi yazimi kolaylastirir.
</topic>

<license_policy mode="open-source" restricted="true">
Dağıtım/ticari kullanım politikası (open-source): Açık kaynak referans ve kod incelemelerini YALNIZCA MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC lisanslı projelerle sınırlandırın; GPL/AGPL/SSPL veya lisanssız depolardan kod/tasarım kopyalamayın.
</license_policy>

<context>
Plan/Kota: 5s %85, hafta %74 (kalan %26).
</context>

<instructions>
1. Diğer üyelerin görüşünü görmeden tamamen bağımsız analiz yap (kör müzakere).
2. Kendi açından en önemli 3-5 somut bulguyu, riski veya mimari öneriyi kısa maddeler halinde yaz.
3. Varsa daha basit veya daha ucuz bir alternatif öner; belirsizlik varsa açıkça işaretle.
4. Gereksiz uzun anlatımdan ve kapsam dışı özellik önermekten kaçın.
</instructions>
```

## Yürütme Sonuçları

### Mimari & Sistem (deepseek/economy) — ok · $0.0011

**Mimari karar: K4 şimdilik eklenmesin; lexer yerine parser/resolver seviyesinde çözülsün.**

- **Lexer’a anlamsal token koymak yanlış sınır:** “Global” bir çözümleme/scope kararıdır, sözdizimsel değil. `$foo` gerekiyorsa lexer zaten `$` + `IDENT` üretmeli; “global” ayrımı parser/resolver’da yapılmalı. Aksi halde lexer’a dil semantiği sızar ve bakım yükü artar.
- **Kanıt eklemeyi değil ertelemeyi destekliyor:** 9 kasa taşınmış, kalan kullanım uyarı alan kit globalleri. Uyarı verilen kalıntıyı yeni core token ile “meşrulaştırmak” migrasyonu yavaşlatır. Önce codemod + uyarıların sıfırlanması; talep sürerse edition/feature flag arkasında değerlendirilmeli.
- **Geriye dönük uyumluluk riski:** `$` mevcut string/template/makro/identifier sözdiziminde geçiyorsa yeni token maximal-munch ve tüm downstream araçlarda (parser, formatter, highlighter, LSP, makro) kırılma yaratır. Corpus testi olmadan core’a alınmamalı.
- **Daha ucuz alternatif:** Lexer’ı değiştirmeden mevcut `$IDENT`/`IDENT` token’ını parser’da global çözümleme sözdizimsel şekeri olarak kabul et; `kit::name` veya açık `global name` gibi isimli formu tercih et. Bu, veri akışını ve modül sınırını görünür tutar, geri alma maliyetini düşürür.
- **Belirsizlik:** `$` ile mevcut sözdizimi çakışması ve makro hijyen ihtiyacı net değil. Bunlar doğrulanmadan token eklemek spekülatif genişleme olur; en az bir edition sınırı ve ölçülebilir kullanım eşiği tanımlanmalı.

**Özet:** Core lexer sabit kalsın; çözüm parser-level sugar veya codemod olsun. Yeni token ancak çakışma yoksa, tüm araç zinciri hazırsa ve uyarılı kullanım sıfırlandıktan sonra sürümlü olarak düşünülsün.

### Şeytanın Avukatı & Risk/Lisans (claude-subagent/haiku) — brief-ready

İstem hazır (.evrim/otonom/MECLIS.md); alt ajan veya yerel CLI ile çalıştırılabilir.

Toplam maliyet: $0.0011 (2 koltuk)

## Sentez (ok · deepseek · $0.0018)

## Baş Mimar Sentezi — K4

### 1) Ortak uzlaşı noktaları
> Not: Light modda 2 koltuk bekleniyordu; yalnız 1 koltuk yanıtı geldi. Aşağıdaki “uzlaşı” tek koltuğun tespitleridir; ikinci koltuğun yokluğu uzlaşı olarak sayılmamıştır. Karar bu nedenle düşük-orta güvenle ama net verilmiştir.

- “Global” ayrımı **lexer değil parser/resolver** kararıdır; core lexer’a anlamsal token eklemek sınır ihlalidir.
- Kanıt **eklemeyi değil ertelemeyi** destekliyor: 9 kasa taşınmış; kalan kullanımlar ms blogunda kit globalleri ve `warn` seviyesinde.
- Uyarı verilen kalıntıyı yeni token ile “meşrulaştırmak” migrasyonu yavaşlatır.
- `$` mevcut string/template/makro/identifier sözdiziminde geçiyorsa yeni token maximal-munch ve downstream araçlarda kırılma yaratır.
- Daha ucuz alternatif: lexer’ı değiştirmeden `$IDENT`/`IDENT` üzerinden **parser-level sugar** veya açık `kit::name` / `global name` formu.
- Kabul kapıları: sözdizimi çakışma denetimi, tüm araç zinciri corpus testi, uyarılı kullanımın sıfırlanması, edition/feature flag.

### 2) Koltuklar arası çatışma ve ödünleşim
- **Gerçek çatışma yok**: tek yanıt geldiği için karşıt görüş yok.
- **Ödünleşim açık**: çıplak `$global` kısa vadede “var dışı yazımı” kolaylaştırır; buna karşılık dil sözdizimini genişletir, lexer/parser/formatter/LSP/makro zincirinde bakım ve geriye dönük uyumluluk maliyeti üretir.
- **Kritik belirsizlik**: `$` ile mevcut sözdiziminin çakışıp çakışmadığı ve makro hijyen ihtiyacı doğrulanmadan token eklemek spekülatif genişleme olur.

### 3) Lisans politikası doğrulaması
- Bu karar dış kaynak koddan uyarlama gerektirmiyor.
- Uygulamada yalnız **MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, ISC** lisanslı referanslar incelenebilir.
- **Copyleft veya lisanssız koddan uyarlama yasaktır.** Parser-level sugar/codemod kendi kodumuzla yazılmalı; dışarıdan alınacaksa yalnız izin verici lisanslar ve atıf koşulları korunmalı.

### 4) Somut karar ve uygulama sırası
**Karar: K4 şimdilik reddedilir/ertelenir. Core lexer’a çıplak dolar-global tokeni eklenmez.**

En yüksek kaldıraç, en az karmaşıklık üreten yol:

1. **Envanter ve çakışma denetimi**: `$` kullanımlarını string/template/makro/identifier bağlamında tara; lexer’ın hâlihazırda `$` + `IDENT` üretip üretmediğini doğrula.
2. **Codemod**: Kalan kit globallerini açık forma taşı — tercihen `kit::name` veya `global name`. `warn` sayısını sıfıra indir.
3. **Parser-level sugar (opsiyonel, feature flag arkasında)**: Talep sürerse lexer’a dokunmadan `$IDENT`’i global çözümleme şekeri olarak parser/resolver’da kabul et. Varsayılan kapalı olsun.
4. **Araç zinciri corpus testi**: parser, formatter, highlighter, LSP, makro sistemi ve geriye dönük uyumluluk testleri.
5. **Sürümlü değerlendirme**: Ancak uyarılı kullanım sıfır, çakışma yok ve araç zinciri hazırsa yeni token edition/feature flag arkasında düşünülsün.

**Geri alma planı**: Parser-level sugar feature flag ile kapatılabilir; codemod geri alınabilir; core lexer değişmediği için dil ABI/sözdizimi riski düşük kalır.

### 5) Meclis sonucunu kilitleme önerisi
`.evrim/otonom/KARARNAMELER.md` veya `ROADMAP.md` için kayıt metni:

```md
## K4 — Çıplak dolar-global tokeni
Durum: Ertelendi / core lexer değişmeyecek
Karar: `$global` çıplak tokeni core lexer'a eklenmeyecek. Kalan kit globalleri codemod ile `kit::name` veya `global name` formuna taşınacak. Talep sürerse parser/resolver seviyesinde feature flag'li sugar değerlendirilecek.
Gerekçe: Global çözümleme sözdizimsel değil anlamsal katman kararıdır; 9 kasa taşınmış, kalan kullanım uyarılı kit globalidir. Token eklemek migrasyonu yavaşlatır ve araç zincirinde kırılma riski üretir.
Kabul kapıları: `$` çakışma denetimi; uyarılı kullanım = 0; parser/formatter/LSP/makro corpus testleri; edition/feature flag.
Lisans: Yalnız MIT/Apache-2.0/BSD-2-Clause/BSD-3-Clause/ISC; copyleft veya lisanssız koddan uyarlama yasak.
```
