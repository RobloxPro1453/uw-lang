# Serbest Pazar (`examples/serbest`)

Serbest klasör düzenini gösteren küçük ama gerçek bir UW modu: hiçbir klasör adı zorunlu değil, her dosya
kökten Python gibi içe aktarılır. Derleyiciye mekaniğe özel bir kelime eklenmedi; pazar, stamina, akış ve
olay dinleyicisi tamamen normal UW kodu.

## Ne gösteriyor?

| Yol | Ne yapar |
|---|---|
| `main.uw` | Giriş noktası: başlangıç (Praven yanında 200 dinar), kısayol tuşları ve `import` satırları |
| `sistemler/ekonomi/pazar.uw` | Şehir menüsüne eklenen "Serbest pazar tezgâhı" (20 dinara tuz al, 30 dinara sat), 2 saniyelik `wait` akışı, kendi olayının `max 2` dinleyicisi |
| `lib/hesap.uw` | Yalnız `import lib.hesap` diyen dosya derlenirken okunan kitaplık; kâr marjını hesaplar |
| `ozellikler/stamina.uw` | Gerçek stamina: sahnede Alt basılıyken koşarsın, stamina tükenir; durunca yenilenir |
| `deneme/stamina.uw` | `stamina.uw` adını taşıyan ikinci dosya; `main.uw` onu `import deneme.stamina as deneme` ile bağlar ve Numpad 3'te raporunu çağırır |

Dosya düzeni serbesttir: `sistemler/ekonomi/pazar.uw` → `import sistemler.ekonomi.pazar`,
`ozellikler/stamina.uw` → `import ozellikler.stamina`. Aynı ada sahip iki dosya `as` ile ayrılır;
`lib/` dosyası yalnız onu içe aktaran modül derlenirken çalışır.

## Derleme ve kurulum

Tek komut:

```
uw build examples/serbest
```

Bu, modu resmi Module System 1.171 kitiyle derleyip Warband'ın `Modules/serbest` klasörüne kurar.
Yalnız derleyip kurmadan bırakmak için: `uw build examples/serbest --no-install`.
Derlemeden yalnız hata kontrolü: `uw check examples/serbest`.

## Oyunda neye bakılır?

1. **Yeni oyun:** Praven'in yanında, 200 dinarla başlarsın; ekranda kısa bir karşılama mesajı görünür.
2. **Şehir menüsü → "Serbest pazar tezgâhı":** Kesen, son kâr ve toplam kâr görünür. "Tuz al, kervana sat"
   seçeneği 20 dinarı keser, 30 dinar ekler; kârın 10 dinar arttığını ve kesenin 210 olduğunu görürsün.
3. **Sahnede Numpad 1 (pazar turu):** "2 saniye sonra dönecek" mesajı çıkar; akış bitince +15 dinar ve güncel
   toplam kârı yazar. Akış sürerken Numpad 1'e tekrar basmak onu durdurur.
4. **Sahnede Numpad 2 üst üste üç kez (`max 2` olay dinleyicisi):** Her nabız 1 saniye sürer; ilk ikisi akar,
   ikisi bitmeden gelen üçüncü nabız yutulur. "Başladı / tamamlandı" mesajlarına bak.
5. **Sahnede Alt basılıyken hareket et (stamina):** Daha hızlı koşarsın, stamina tükenince koşma durur ve
   durunca yeniden dolar. Numpad 3 anlık raporu gösterir: `Stamina denemesi: 100/100 (zinde).`

Derleme çıktıları `.gitignore` ile dışlanır; `*.lock` dosyaları depoda kalır.
