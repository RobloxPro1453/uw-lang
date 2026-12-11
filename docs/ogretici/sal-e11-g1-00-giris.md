# Öğretici grup 1 — giriş (SAL-E11)

> Kapsam: yalnız **menü / diyalog / when / wait**. İkinci grup (class, override,
> std, varlık) SAL-E12'nin dosyalarındadır; burada anlatılmaz.
> Bu dosyadaki her kod parçası, `examples/probes/tut_g1_e11/main.uw` dosyasından
> birebir kopyadır. Parçalar tek başına uydurulmadı; hepsi o dosyada birlikte derlendi.

## Bu öğretici neyi öğretir?

Küçük bir "kamp ateşi" modu üzerinden dört konu:

| Dosya | Konu |
|---|---|
| `sal-e11-g1-01-menu.md` | Kendi menün + kit menüsüne seçenek ekleme |
| `sal-e11-g1-02-diyalog.md` | Diyalog satırları: `talk` / `reply` |
| `sal-e11-g1-03-when.md` | `when`: koşul tutmazsa blok çalışmaz |
| `sal-e11-g1-04-wait.md` | `wait`: akışı durdurup bekletme |

## Örneği kendin derle

Proje klasörü: `examples/probes/tut_g1_e11/` (içinde `main.uw` + derleyici kilitleri).

```
uw check examples/probes/tut_g1_e11
uw build --no-install examples/probes/tut_g1_e11
```

`--no-install` demeden derlersen çıktı Warband'ın `Modules/` klasörüne kurulur;
öğrenirken `--no-install` yeterlidir.

## Kanıt durumu (dürüst not)

- `uw check`: **temiz** ("ok: no errors").
- `uw build --no-install`: **temiz**, kit ile 32 dosya üretildi, kurulum yapılmadı.
  Bu, "kod derleniyor" kanıtıdır; **oyunda denenmedi** demektir. Menüyü açıp
  seçeneklere tıklamak, diyaloğu konuşturmak ayrı bir oyun denemesidir
  (CHECKUP kuyruğuna yazılır, oyun kanıtı ancak öyle olur).
- Derlemede kullanılan `uw` binary'si, o günkü çalışma ağacında hazır bulunan
  `target/debug/uw.exe` idi; aynı ağaçta başka şeritler de çalıştığı için
  taze `cargo build` o sırada başka dosyaların yarım işi yüzünden kırılabiliyordu.
  Bütünleşme kapısında entegratörün taze derlemeyle tekrar koşması gerekir.

## Okuma sırası

1. Önce bu dosya.
2. Sonra 01 (menü) → 02 (diyalog) → 03 (when) → 04 (wait).
3. Her dosyadaki kod, örnek `main.uw` içindeki satır aralığıyla anılır;
   dosyayı açıp aynı yeri görebilirsin.
