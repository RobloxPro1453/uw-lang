# Grup 1 — `wait` (SAL-E11)

> Kod kaynağı: `examples/probes/tut_g1_e11/main.uw` satır 47–71.
> Kanıt: örnek proje `uw check` + `uw build --no-install` ile temiz derlendi
> (bkz. `sal-e11-g1-00-giris.md`). Oyunda süreler ölçülmedi; oyun kanıtı yok.

## Fikir: `wait` bir fonksiyonu "akış" yapar

İçinde `wait` geçen bir `fn`, **akış (flow)** olur: normal fonksiyon gibi
çağrılmaz; `start` ile başlatılır ve modun geri kalanından **ayrı** ilerler.
Beklerken oyun durmaz. Değişkenini tutmak için `var ...: flow` bildirirsin:

```uw
var chorus_step = 0
var chorus: flow
```

(Kaynak: `main.uw` satır 7–8.)

## Üç `wait` yazılışı

```uw
fn warm_up() {
    chorus_step = 1
    display.message("The chorus warms up.")
    wait 1 second
}

fn fire_chorus() {
    wait warm_up()
    for i in 1..4 {
        chorus_step = i + 1
        display.message("Chorus {i} of 3 (step {chorus_step})")
        wait 2 seconds
    }
    wait until visits >= 3
    chorus_step = 0
    display.message("The chorus ends by the fire.")
}
```

(Kaynak: `main.uw` satır 48–64.)

| Yazılış | Anlamı |
|---|---|
| `wait 1 second` / `wait 2 seconds` | Süre kadar bekle, sonra devam et |
| `wait until visits >= 3` | Koşul tutana dek bekle |
| `wait warm_up()` | Öbür akış bitene dek bekle, sonra devam et |

Süreler: saniye/dakika sahne saatinde (sahnedeyken işler), saat/gün/hafta
oyun saatinde ilerler. Bu örnek yalnız saniye kullanır.

## Başlatmak ve durdurmak

```uw
on key.pressed(j) {
    if not chorus.running {
        chorus = start fire_chorus()
        display.message("Chorus started.")
    }
}
```

(Kaynak: `main.uw` satır 66–71.)

- `chorus = start fire_chorus()` — akışı başlatır, tutamak (handle) `chorus`a yazılır.
- `chorus.running` — o akış hâlâ çalışıyor mu? Çalışırken ikinci `start`
  yapmamak için örnek bunu denetler.
- Durdurmak istersen tutamaktan `chorus.cancel()` dersin (bu örnekte kullanılmıyor;
  kavram olarak bilmek yeterli).

## Beklerken ne hayatta kalır?

- **Sayılar, evet/hayır ve nesneler** `wait` sonrasında da geçerlidir.
  Örnekte `chorus_step` (sayı) beklemeler boyunca taşınır ve mesajda basılır.
- **Metinler, konumlar, listeler** `wait` sonrasında güvenilir değildir:
  ya bir `var`'a koy, ya beklemeden sonra yeniden üret. Bu yüzden örnek,
  bekleme sonrası mesajında yalnız sayıları (`{i}`, `{chorus_step}`) basar.

## Bu dersin sınırı

Akış kopyaları, iptal, `after ... as <ad>` ile gecikmeli bloklar ve
süre raporları bu grubun dışındadır. Burada yalnız şu kadarı bilinmeli:
`wait` içeren `fn` bir akıştır; `start` ile başlar, `wait` ile bekler,
`running`/`cancel()` tutamaktan yönetilir.
