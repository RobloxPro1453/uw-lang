# Grup 1 — Diyalog (SAL-E11)

> Kod kaynağı: `examples/probes/tut_g1_e11/main.uw` satır 31–38.
> Kanıt: örnek proje `uw check` + `uw build --no-install` ile temiz derlendi
> (bkz. `sal-e11-g1-00-giris.md`). Oyunda konuşulmadı; oyun kanıtı yok.

## Diyalog satırı nasıl yazılır?

İki yazılış vardır:

- `talk <nereden> -> <nereye> "Metin" (when ...)? { ... }?` — karşı taraf söyler.
- `reply <nereden> -> <nereye> "Metin" (when ...)? { ... }?` — oyuncu söyler.

Oklar konuşmanın **hangi durumdan hangi duruma** geçeceğini gösterir.
Bu örnekte kitin hazır durum adları kullanılmıştır (`start`, `lord_start`,
`close_window`); örnek yalnız yazılışı öğretir, yeni durum tasarımı
bu grubun konusu değildir.

```uw
talk start -> lord_start "Ah, a traveller by the fire! We have met {met} times." when met == 0 {
    met += 1
}
talk start -> lord_start "Back again by the fire, traveller. We have met {met} times." when met > 0 {
    met += 1
}
reply lord_start -> close_window "Farewell for now."
```

(Kaynak: `main.uw` satır 32–38; değişken bildirimi satır 6: `var met = 0`.)

Satır satır:

- `talk start -> lord_start "..."` — konuşma `start` durumunda başlar,
  bu satır söylenince `lord_start` durumuna geçilir.
- Metindeki `{met}` o anki değerle dolar (menü başlığındaki gibi).
- `when met == 0` — bu satır yalnız daha önce hiç karşılaşılmadıysa söylenir.
  Satır söylendikten sonra `{ met += 1 }` bloğu çalışır (sonuç bloğu).
  Yani artık `met` 1'dir.
- İkinci `talk` satırı aynı oklarla başlar ama `when met > 0` koşuluna bağlıdır:
  ikinci karşılaşmada bu cümle söylenir. İki satır da aynı anda "hazır" değildir;
  koşul hangisinin söyleneceğini seçer. (Koşul yazılmazsa satır koşulsuzdur.)
- `reply lord_start -> close_window "Farewell for now."` — oyuncunun cevabı;
  `close_window` konuşmayı kapatır. Sonuç bloğu yoktur, gerek de yoktur.

## Özet

| Yazılış | Ne yapar |
|---|---|
| `talk A -> B "Metin"` | Karşı tarafın satırı; B durumuna geçer |
| `reply A -> B "Metin"` | Oyuncunun satırı; B durumuna geçer |
| `... when <koşul>` | Satır yalnız koşul tutarsa aday olur |
| Satır sonundaki `{ ... }` | Satır söylenince çalışan sonuç bloğu |
| Metinde `{değişken}` | O anki değeri yazar |

Diyalogda `when` kullanımı, 03-when dosyasının konusudur; burada yalnız
"görünür satırı koşul seçer" düzeyinde kalıyoruz.
