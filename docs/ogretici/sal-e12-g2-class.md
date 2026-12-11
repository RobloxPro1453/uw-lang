# Öğretici grup 2 — Kavram 1: `class` (kendi türün)

> Durum etiketi: bu bölümdeki kod **[DOĞRULANDI]** — `examples/probes/tut_g2_e12/class_tut/main.uw`, taban `6db0324`ten derlenen `uw` ile `uw check` (temiz) + `uw build --no-install` (kit derlemesi başarılı, 32 dosya, 2026-12-10) ile denendi. Oyun görüntüsü: **[TASLAK]** — oyunda çekilecek ilk görüntü buraya gelecek.

## Bu bölümde ne öğreneceksin?

- Motorda hazır olmayan bir şeyi (kamp, kervan, görev…) **kendi türün** olarak tanımlamayı,
- Türünün kaç tanesinin yaşayabileceğini (`max`) söylemeyi,
- Alan okuyup yazmayı, metot çağırmayı, satırı geri bırakmayı (`free()`),
- Canlı satırların üzerinde gezmeyi (`for`, `count`).

## Çalışan örnek (tek dosya)

Dosya: `examples/probes/tut_g2_e12/class_tut/main.uw`

```uw
class Camp max 4 {
    nights = 0
    owner: troop
    label: text
    home: pos
    stock: list[3]

    fn rest(self, by: number = 1) {
        self.nights += by
    }

    fn tired(self) -> bool {
        return self.nights > 3
    }
}

var camp_count = 0
var camp_nights = 0
var tired_count = 0

fn make_camp() {
    let k = Camp(nights = 2, owner = troop.player, label = "South Camp", home = (10, 20))
    if k != none {
        k.rest(by = 2)
        k.stock[0] = 12
        camp_nights = k.nights
        camp_count = count c in Camp
        tired_count = 0
        for c in Camp where c.tired() {
            tired_count += 1
        }
        display.message("Tut class: {camp_count} camp(s), {camp_nights} night(s), tired: {tired_count}")
        k.free()
    }
}

on game.start {
    make_camp()
}
```

Tek komutla dene (repo kökünden):

```
target\debug\uw.exe check examples/probes/tut_g2_e12/class_tut
target\debug\uw.exe build examples/probes/tut_g2_e12/class_tut --no-install
```

Kurulu `uw` kullanıyorsan ilk sözcüğü at: `uw check …`, `uw build … --no-install`.

**Beklenen sonuç**

- `check`: `ok: no errors` (bir `W0301` uyarısı gelir: `Camp.home: pos` yalnız x, y, z ve z çevresindeki dönüşü saklar — eğim saklanmaz. Bu uyarı hata değildir, bilerek bırakıldı.)
- `build --no-install`: kit derlemesi geçer (`built 32 files …`), sınıfta kullandığın için `slots.lock` güncellenir ve `native.lock`'ta `script.game_start` görünür (`on game.start` bir Native girişini sarar).
- Oyunda (henüz denenmedi, **[TASLAK]**): oyun başlayınca ekranda `Tut class: 1 camp(s), 4 night(s), tired: 1` mesajı çıkması beklenir.

## Parça parça

### Türü tanımlamak: `class Camp max 4 { … }`

- `max 4`: aynı anda **en çok 4 kamp** yaşayabilir. Motorun yığını (heap) yoktur; her satır kayıtta saklanan bir sütundur. `max` yazmazsan derleme durur: *"a class says how many of it can live at once: `class Camp max 16 { … }`"*.
- Alanlar: sayı (`nights = 0` varsayılanlı), oyun nesnesi (`owner: troop`), metin (`label: text`), konum (`home: pos`), sabit listeler (`stock: list[3]`; türüyle: `list[16] of faction` gibi, `examples/c8_dip/features/deny_terms.uw`).
- Metotlar: ilk parametre her zaman `self`. `k.rest(by = 2)`, varsayılanı da var (`k.rest()` 1 ekler). `self.nights` o satırın kendi alanıdır.
- `pos` alanı x, y, z ve z ekseni dönüşünü tutar (W0301 uyarısı: eğim saklanmaz). Alan okuma: `s.home.y` gibi eksen de okunabilir.

### Satır almak: `Camp(...)`

- `Camp(nights = 2, owner = troop.player, …)` ilk **boş** satırı alır ve alanları yazar.
- Havuz doluysa `none` döner. Bu yüzden her zaman denetle: `if k != none { … }`. Örnekte kamp doluysa hiçbir şey olmaz (hata da yok).
- Satır alırken yazılan alanlar, tanımlanırken verdiğin varsayılanları ezer.

### Alan okuyup yazmak, metot çağırmak

- `k.nights` oku, `k.rest(by = 2)` çağır, `k.stock[0] = 12` listeye yaz. Hepsi o satırın üstünde çalışır; derleyici arkasında gizli sütunlara (slotlara) çevirir, sen slot görmezsin.

### Canlı satırları gezmek

- `for c in Camp where c.tired()` — yalnız **yaşayan** (alınmış ve `free()` edilmemiş) satırları gezer; `where` koşulu isteğe bağlı.
- `count c in Camp` — yaşayan satır sayısı (sayıma gövde gerekmez; derleme çıktısında kullanılmayan döngü değişkeni için zararsız bir kit uyarısı çıkabilir).
- `k.free()` satırı havuza geri bırakır; sonraki `Camp(...)` aynı satırı yeniden kullanır.

### Tür her yerde geçerli

`class` bir **türdür**: `var ana_kamp: Camp`, `fn incele(k: Camp)`, `var filo: list[4] of Camp` yazılabilir. Tür adı senin verdiğin addır (`Camp`); motorun adlarıyla çakışmamalı — ad uydurma yasağı Native kayıtları için, bu senin kendi türündür.

## Kurallar ve tuzaklar

- **`max` zorunlu ve kayıtla kilitli.** Satırlar `slots.lock`'a sütun sütun yazılır. `max`'ı büyütmek kilidin izin verdiği aralığa kadar sessizce olur; ayrılmış alanın ötesine geçerse derleme hata verir (sabiti büyütmek eski kayda sığmaz). Alan eklemek de aynı kilide tabidir: hata görürsen listeyi/aileyi büyütmek yerine **yeni ad** ver.
- **`none` denetimini atlama.** Dolu havuz hata vermez, `none` verir; denetimsiz alan okuma yanlış satıra dokunur.
- **Alan türleri:** sayı + varsayılan, oyun nesnesi (örn. `troop`, `party`), başka sınıf, `text`, `pos`, `list[N]`. Konum alanına sayı yazamazsın (derleyici reddeder).
- Sınıf, **var olan bir nesneye alan eklemek** değildir (o iş ayrı yazılır: `var troop.ekip: list[3] of agent` gibi nesne listeleri). Burada sıfırdan yeni bir tür kuruyorsun; motorun kayıtları (`new troop.x …`) da ayrıdır.

## Ayrıca bakınız

- `examples/c8_dip/features/deny_terms.uw` — gerçek kullanım: Diplomacy'nin bildirim kuyruğu `class NoticeQueue max 1` içinde üç liste olarak yazılmış.
- `crates/uw_core/tests/classes.rs` — sınıfın bütün davranışlarının testi (kurucu `none`, alan koruma kuşağı, `free()`, büyüme sınırları).
- `docs/guide.md` §3.1c — İngilizce kılavuzdaki `Caravan` örneği (alan + metot + `sum` toplamı).
