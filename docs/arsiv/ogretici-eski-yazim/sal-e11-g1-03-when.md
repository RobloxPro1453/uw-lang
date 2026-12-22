# Grup 1 — `when` (SAL-E11)

> Kod kaynağı: `examples/probes/tut_g1_e11/main.uw` satır 40–45
> (ayrıca menü seçeneğinde satır 16 ve 26, diyalog satırlarında satır 32–35).
> Kanıt: örnek proje `uw check` + `uw build --no-install` ile temiz derlendi
> (bkz. `sal-e11-g1-00-giris.md`). Oyunda denenmedi; oyun kanıtı yok.

## `when` ne yapar?

`when <koşul>`, arkasındaki şeyin **yalnız koşul tutarsa** geçerli olacağını
söyler. Koşul tutmazsa blok/satır/seçenek sessizce atlanır; hata çıkmaz.

İki yazılışı vardır.

### 1. Blok biçimi: `when <koşul> { ... }`

İçine yalnız dinleyiciler (`on ...`), `every ...` ve iç içe `when` blokları
konur. Örnek:

```uw
when visits > 0 {
    on key.pressed(k) when visits < 3 {
        display.message("The fire crackles. Visits: {visits}")
    }
}
```

(Kaynak: `main.uw` satır 41–45.)

- Dış `when visits > 0`: ateş hiç ziyaret edilmediyse içerideki dinleyici
  hiç kurulmaz demektir (pratikte: koşul sağlanana dek K tuşu bir şey yapmaz).
- İçerideki `on key.pressed(k) when visits < 3`: ikinci yazılış (aşağıda).

### 2. Satır biçimi: `<şey> when <koşul> { ... }`

Aynı fikir tek satırın başına da konur. Bu derste gördüğümüz yerler:

| Yer | Örnek (kaynak satırı) |
|---|---|
| Dinleyici | `on key.pressed(k) when visits < 3` (satır 42) |
| Menü seçeneği | `option rest_a_little "..." when visits < 3` (satır 16) |
| Diyalog satırı | `talk start -> lord_start "..." when met == 0` (satır 32) |

Hepsinde kural aynıdır: koşul yanlışsa o satır/seçenek/dinleyici devre dışıdır.

## Önemli ayrım: `when` ile `if` aynı şey değildir

- `if <koşul> { ... } else { ... }` bir **akış** kararıdır; blok çalışırken
  sorulur, iki yoldan biri seçilir. (Bkz. dilin genel kuralları; bu dersin
  örnek dosyasında `if` yalnız 04-wait dosyasında, akış başlatırken kullanılır.)
- `when <koşul>`, bir **dinleyicinin / seçeneğin / satırın** ne zaman geçerli
  olduğunu bildirir. Seçenek `when`'i tutmazsa seçenek listede görünmez;
  `if` ile seçeneği gizleyemezsin çünkü seçenek akış içinde değildir.

Pratik kural: "bu seçenek/satır hiç görünmesin" → `when`.
"bu kod çalışırken birine göre davran" → `if`.

## Hata ayıklama ipucu

Bir dinleyicinin neden çalışmadığını merak edersen: önce `when` koşulunu
o anki değerlerle zihninde değerlendir. Bizim örnekte K tuşu, `visits`
0 iken (dış `when`) ve 3'e ulaşınca (iç `when`) çalışmaz; ikisi de hata değildir.
