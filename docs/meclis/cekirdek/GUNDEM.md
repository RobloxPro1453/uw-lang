# Çekirdek Dil Meclisi: gündem (KOD TURUNCU)

> **Durum:** açık, toplanmayı bekliyor (yeni oturumun ilk işi). **Alarm seviyesi: KOD TURUNCU** (sahibi, 2026-11-28):
> meclis için kota sınırı yoktur; tempo ve haftalık tavan kapıları bu iş için uygulanmaz. Kural: `.evrim/otonom/KARARNAMELER.md` > "Alarm seviyeleri".
> Çıktı: bu klasöre `KARAR.md`, ardından **aynı oturumda koda geçiş**.

## 1. Neden toplanıyoruz

Üç hafta boyunca haftalık kota %96'ya kadar kullanıldı; derleme zinciri, sözlük (kitin 1060 işleminin 927'sine dilden ulaşılıyor), zaman blokları, HUD ve metin içi değer çalışıyor. Ama UW henüz **bir dil gibi değil, motorun üstünde ince bir kabuk gibi** davranıyor:

- Aynı oyuncu bir yerde `player.agent.stamina`, bir yerde `troop.player.gold` diye yazılıyor. Motorun tablo sınırları modcunun koduna sızıyor.
- `var gold = troop.player.gold` bir kopya alıyor ve sessizce eskiyor. Güncel tutmak için zaman bloğu önermek hantal ve yanlıştı.
- Liste, tablo, kayıt yok; metin değişkende tutulamıyor; ekran veriden kurulamıyor. Bunlar olmadan modcu kendi sistemini (envanter, ekonomi, arayüz) kuramaz.
- Özellikler örnek uğruna eklendi (stamina), dilin çekirdeğinden doğmadı.

Sahibinin ölçütü: modcu Warband menüleriyle **zorlanmadan bir hesap makinesi, hatta 1:1 bir tablo programı** yazabilmeli (amaç değil, gücün sınavı). Benzetme: C++'ta hazır oyun sistemi yoktur, ama C++ ve raylib ile oyun yapılır.

## 2. Karara bağlanacak sorular

Her soru için meclis bir seçenek seçer, sözdizimini örnekle yazar, motordaki karşılığını (hangi kit işlemi, hangi gizli yapı) ve kabul testini belirler.

### S1. Bellek modeli: liste, tablo, kayıt
Motorda dizi yok. Açık kaynak modlar bunu sahte karakter/parti slotlarıyla ve `try_for_range` ile elle kuruyor.
- A) Gizli depo kaydı: derleyici her liste için bir gizli troop (ya da parti) ayırır, öğeler slotlarında; uzunluk ayrı slot. `slots.lock` ile kayıt uyumu.
- B) Nesne başına slot bloğu: `var agent.inventory: list[int; 16]` gibi sabit kapasite, nesnenin kendi slotlarında.
- C) A + B birlikte (global liste gizli depoda, nesneye bağlı liste nesnenin slotunda).
- Açık konular: sabit mi dinamik kapasite; liste içinde liste; kayıt (`record Cell { value: int, text: text }`) nasıl yerleşir; `.sav` uyumu.

### S2. Türler
Sayı (binde birlik sabit nokta), tam sayı, metin, doğru/yanlış, nesne başvurusu (troop/party/agent/item…), liste, kayıt.
- Metin değişkende nasıl tutulur? Motorda kalıcı metin ancak string register (`s0..s67`, oturumluk) ya da quick string; kalıcı metin için seçenekler: metni parçalardan her okunuşta yeniden kurmak, kayıt adlarını (troop adı) depo olarak kullanmak, yalnız oturumluk metin.
- Tür denetimi ne kadar sıkı: çıkarım mı, açık yazım mı (`var x: text`)?

### S3. Tek nesne modeli
`player` tek nesne olmalı: birlik (troop), ana parti (party) ve savaştaki beden (agent) onun yönleri.
- A) Özellikten çözüm: `player.gold` → yalnız troop'ta `gold` var → troop. İki yönde aynı ad varsa açık yazım ya da "şunu mu demek istedin".
- B) Açık yönler: `player.troop.gold`, `player.agent.hp` (bugünkü hâlin düzeni), ama `player` tek giriş.
- C) A + B: kısa yazım varsayılan, belirsizlikte yön adı.
- Aynı model lordlar, şehirler, eşyalar için de geçerli mi? (`lord`, `town` gibi kullanıcı tanımlı nesne türleri?)
- Öneksiz kayıt adları (`town_6.name`, kitteki görünen adla `Praven.name`) bu soruya dahil.

### S4. Canlı değer ve ad bağlama
`let gold = troop.player.gold` (üst düzeyde) her okunuşta yeniden hesaplanan ad mı olsun (Python property gibi)? `var` kopya, `let` canlı ayrımı yeterince açık mı?

### S5. Veriden kurulan ekranlar
Menü ve presentation'ı listeden döngüyle çizmek (`for item in list { ui.button … }`), tıklamaya olay bağlamak, sayı/metin girişi. Hesap makinesi ve tablo sınavları buna dayanır.
- Warband menüleri derlemede sabit; dinamik içerik metin değerleriyle ve presentation overlay'leriyle mümkün. Hangi katman hangi sınavı karşılar?

### S6. Sınav listesi ve uygulama sırası
Önerilen sınavlar (her biri yalnız UW ile yazılır, derlenir, oyunda çalışır):
1. **Hesap makinesi** (menüde ya da ekranda): rakamlar, dört işlem, sonuç gösterimi.
2. **Sıralama:** 10 sayılık listeyi sırala, ekranda göster.
3. **Envanter tablosu:** oyuncunun partisindeki askerleri adları ve sayılarıyla listele.
4. **Mini tablo programı:** hücre ızgarası, hücreye sayı gir, satır/sütun toplamı.
Önerilen kod sırası: bellek + liste → tür denetimi + metin → tek nesne → canlı değer → veriden ekran. Meclis bu sırayı onaylar ya da değiştirir.

## 3. Kanıt (meclisten önce ya da sırasında toplanacak)

- **17 açık kaynak mod** (yerel `warband-opensource-mods/`, `ornek-modlar/`): liste/dizi deyimleri (slot dizileri, depo troop'ları), metin saklama yöntemleri, dinamik presentation örnekleri. Kod kopyalanmaz, yalnız davranış incelenir.
- **Kit:** `kit-meta/easy/ops.json` (presentation/overlay işlemleri, `try_for_*`, slot işlemleri), `header_operations.py` sınırları (yazmaç sayıları, slot sınırları).
- **Bugünkü derleyici:** `docs/dil/CORE-v0.md`, `crates/uw_core/src/lower/` (yazmaç halkaları: `reg52..59`, `s60..67`, `pos56..63`), `slots.lock`.
- **Önceki kararlar:** `docs/meclis/maden/KARAR.md` (D0-D9, katmanlar, "derleyicide yalnız slot/tetik/id/yazmaç üreten şey"); bu meclis onunla çelişirse yeni karar geçerli olur ve haritada işaretlenir.

## 4. Koltuklar

- **Mimar:** sözdizimi ve IR, derleyiciye nasıl oturur.
- **Kanıtçı:** kit ve 17 mod; her iddia dosya:satırla. Uydurma Native adı yasak.
- **Modcu avukatı:** "Python bilen ama Module System bilmeyen biri bunu ilk denemede yazabilir mi?"
- **Ölçümcü:** her kararın kabul testi ve sınav programı; ilerleme yalnız sınavla sayılır.

Usul: tek tur görüş, moderatör (Claude) çelişkileri kanıtla çözer, `KARAR.md` yazılır. Araç: `cv council --topic "çekirdek dil"` ya da oturum içi alt ajanlar.

## 5. Meclisten sonra (aynı oturum)

1. `KARAR.md` + `docs/HARITA.md` satırı ("en güncel").
2. ROADMAP'e sınav listesi ve sıra.
3. S1'in ilk dilimi koda: liste sözdizimi, derleme, test; ilk sınavın (sıralama ya da hesap makinesi) iskeleti.
