# Grup 1 — Menü (SAL-E11)

> Kod kaynağı: `examples/probes/tut_g1_e11/main.uw` satır 11–29.
> Kanıt: örnek proje `uw check` + `uw build --no-install` ile temiz derlendi
> (bkz. `sal-e11-g1-00-giris.md`). Oyunda tıklanmadı; oyun kanıtı yok.

## 1. Kendi menün: `menu`

Menü, ekranın üstündeki metin + altındaki seçeneklerden ibarettir.
Dört parça yazarsın: başlık metni (`text`), menü açılınca çalışan blok
(`on enter`), seçenekler (`option`). Seçeneğin arkasına `when` koyarsan
koşul tutmadığında seçenek görünmez (ayrıntı: 03-when dosyası).

```uw
menu campfire {
    text = "Camp visits: {visits}"
    on enter {
        visits += 1
    }
    option rest_a_little "Rest a little" when visits < 3 {
        display.message("You rest by the fire. Visits: {visits}")
    }
    option leave_fire "Leave the fire" {
        screen.return()
    }
}
```

Satır satır:

- `menu campfire { ... }` — kendi menünü tanımlar. Adı (`campfire`) ileride
  bu menüyü açmak için kullanılır (aşağıda 2. bölüm).
- `text = "..."` — menünün başlığı. Metnin içindeki `{visits}` o anki değerle
  dolar; menü her açıldığında güncel sayı görünür.
- `on enter { visits += 1 }` — menü her açıldığında bir kez çalışır.
  Burada ateşin başına her geliş sayısını artırıyoruz.
- `option rest_a_little "Rest a little" when visits < 3 { ... }` — bir seçenek.
  İlk ad (`rest_a_little`) kod adı, tırnaklı metin oyuncunun gördüğü yazıdır.
  `when visits < 3`: ziyaret sayısı üç olunca bu seçenek kaybolur.
  Seçeneğin `{ ... }` bloğu tıklanınca çalışır.
- `option leave_fire "Leave the fire" { screen.return() }` — `screen.return()`
  ekrandan geri döner / menüyü kapatır. Koşulsuz seçenek her zaman görünür.

Not: seçenek bloğunda da `{visits}` gibi değerler yazılabilir; örnekte
`display.message` satırı oyun içi mesaj olarak gösterir.

## 2. Kendi menünü açmak: `campfire.jump()`

Menü adı bir nesne gibi kullanılır; `.jump()` o menüyü açar. Bunu
kitin hazır `camp` (Kamp) menüsüne eklediğimiz seçenek yapıyor:

```uw
extend menu.camp {
    option sit_by_fire "Sit by the tutorial fire" when visits < 3 {
        campfire.jump()
    }
}
```

(Kaynak: `main.uw` satır 25–29.)

## 3. Kit menüsüne seçenek eklemek: `extend menu.<ad>`

`extend menu.camp { ... }`, kitin kendi kamp menüsünün **sonuna** bizim
seçeneğimizi ekler. Kit menüsünün kendi seçeneklerine dokunmaz.
Buradaki seçenek de `when visits < 3` koşulludur: üç ziyaretten sonra
"Tutorial fire" seçeneği artık çıkmaz (ateş dersimiz bitmiş demektir).

Özet:

| Yazılış | Ne yapar |
|---|---|
| `menu <ad> { text = ... option ... }` | Sıfırdan kendi menün |
| `on enter { ... }` | Menü açılınca bir kez çalışır |
| `option <kod_adı> "Görünen yazı" (when ...)? { ... }` | Bir seçenek; blok tıklanınca çalışır |
| `extend menu.<kit_menüsü> { option ... }` | Kit menüsünün sonuna seçenek ekler |
| `<menü_adı>.jump()` | O menüyü açar |
| `screen.return()` | Ekrandan geri döner |

Somut kurallar (CORE-v0 "Menus" bölümü): menü metni boş olamaz;
seçenek kod adları bu modda benzersiz olmalıdır. Kit menüsünü bütünüyle
değiştirmek / seçenek gizlemek `override` konusudur; o grup 2'dedir
(SAL-E12), burada anlatılmaz.
