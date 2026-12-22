# UW ile mod yazmak

UW Pascal'a benzer, İngilizce gibi okunur. Buradaki her örnek, derleyicideki her değişiklikte derlenip denenir.
(Eski `{ }` ve `fn` yazımı: [UW_KILAVUZU.md](UW_KILAVUZU.md).)

## Başlangıç

{{1}}

Sırasıyla: oyunun tamamını okunup değiştirilebilir yazı olarak açar, hata var mı bakar, menüleri ve günleri oyunu
açmadan oynatır, bir robota oynatıp kusur arattırır, modu derleyip oyunun Modules klasörüne koyar.

Kendi dosyalarını klasörün istediğin yerine, istediğin adla koy; sonu `.uw` olsun yeter. Hiçbir yere kaydetmen gerekmez.

## İlk değişiklik

{{2}}

`extend` oyunda zaten olan bir şeye ekler. Onsuz yazarsan yeni bir şey yaparsın:

{{3}}

- `:=` değer verir, `=` ikisi aynı mı diye sorar, `<>` farklı mı diye.
- Yazılar `'` arasında durur. İçindeki `{ }` bir değeri gösterir.
- `begin … end;` birkaç satırı bir arada tutar; tek satıra gerekmez.
- `//` not düşmek içindir.
- Adlar bitişik yazılır: `Praven`, `SwadianFootman`, `Player`. Büyük küçük harf derleyici için fark etmez.

## Değerler

{{4}}

Sayılar tamsayıdır: `div` böler, `mod` kalanı verir. `var`da verilen değer yeni oyun başlarken konur; mod eklenmeden
önce kaydedilmiş oyunda 0'dır.

Oyundaki şeylere `record` ile kendi alanlarını ekle:

{{5}}

## Karar vermek ve tekrarlamak

{{6}}

`break` döngüden çıkar, `continue` sıradakine geçer, `return` yordamı bitirir.

## Kendi sözcüklerin

{{7}}

`procedure` iş yapar, `function` cevap verir. İlk değeri öne de yazabilirsin: `Player.reward(100)`.

## Zaman ve olaylar

{{8}}

## Ekranlar

{{9}}

Yukarıdan aşağı konabilecekler: `label` yazı, `button` düğme, `link` tıklanan yazı, `image` resim, `portrait` yüz,
`slider` sürgü, `number` sayı kutusu, `bar` çubuk, `checkbox` işaret kutusu, `choice` seçenek, `edit` yazı kutusu,
`list` liste. Her parçanın arkasına `at (x, y)`, `size`, `color`, `tip`, `when` yazılabilir. Ekran 1000 eninde, 750
boyundadır; (0, 0) sol alttır. `hud` da aynı yazılır, sen oynarken ekranda kalır.

## Yeni şeyler

{{10}}

`like` ötekinin her şeyiyle başlar; yalnız farklı olanı yaz. Başka neler yazılabildiğini görmek için oyunun kendi
dosyalarından birini aç (`troops/`, `items/`).

## Konuşmak

{{11}}

## Denemek

Sonu `.play` olan dosya bir denemedir. `uw test` hepsini çalıştırır, sonra modun içine bir robot salar.

{{12}}

`uw test`in *Not verified* altında saydıkları oyunun dışında bir şey yapmaz: onlara oyunun içinde bak.

## Bütün örnekler

`uw add` küçük, bitmiş parçaları listeler: banka, kervan, feribot, arena dövüşleri. `uw add bank` birini moduna kopyalar;
okur, değiştirirsin. Hepsi [pieces/](../../pieces/README.md) içinde.

`uw explain Praven` bir adın ne olduğunu ve nerede kullanıldığını söyler. `uw words gold` bir konuyla ilgili sözcükleri bulur.
