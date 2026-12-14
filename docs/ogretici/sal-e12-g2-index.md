# Öğretici grup 2 — Dizindekiler (class / override / std / varlık)

> Kapsam: N4 öğreticisinin grup 2'deki dört kavramı (SAL-E12, saldırı planı §8). Grup 1 (menü/diyalog/`when`/`wait`) SAL-E11 şeridindedir, burada tekrar edilmez.

| # | Kavram | Bölüm | Çalışan örnek | Tek komut |
|---|---|---|---|---|
| 1 | `class` — kendi türün | [sal-e12-g2-class.md](sal-e12-g2-class.md) | `examples/probes/tut_g2_e12/class_tut/` | `uw check examples/probes/tut_g2_e12/class_tut` |
| 2 | `override` — Native'i adıyla değiştir | [sal-e12-g2-override.md](sal-e12-g2-override.md) | `examples/probes/tut_g2_e12/override_tut/` | `uw check examples/probes/tut_g2_e12/override_tut` |
| 3 | std — gömülü UW kütüphanesi | [sal-e12-g2-std.md](sal-e12-g2-std.md) | `examples/probes/tut_g2_e12/std_tut/` | `uw check examples/probes/tut_g2_e12/std_tut` |
| 4 | varlık — `assets/` klasörü | [sal-e12-g2-assets.md](sal-e12-g2-assets.md) | `examples/probes/tut_g2_e12/assets_tut/` | `uw build examples/probes/tut_g2_e12/assets_tut --no-install` |

## Nasıl denersin?

- Hızlı denetim: `uw check <klasör>` — sözdizimi + anlam denetimi, kit derlemesi yapmaz (saniyeler).
- Tam denetim: `uw build <klasör> --no-install` — kit ile derler, kurmaz; `slots.lock`, `variables.lock`, `native.lock` gibi kilit dosyalarını örnek klasörüne yazar (beklenen davranıştır, depoya girerler).
- Kurulumlu derleme yalnız kendi modunda: `uw build <klasör>` Warband `Modules/` altına kurar.

## Etiketler

Her bölümün başında o bölümün doğrulama durumu yazar:

- **[DOĞRULANDI]** — bu yazımda belirtilen komutlarla taban `6db0324` üzerinde koşuldu.
- **[KONTROL]** — `uw check` ile denetlendi (`override` menü örneği, `std` ui işaretlemesi).
- **[TASLAK]** — henüz koşulmadı ya da tabanda yok (oyun görüntüleri, varlığı koddan adıyla çağırma, assets taramasının komuta bağlanması).

## Ortak kurallar

- Tanımlayıcılar (adlar) yalnız ASCII İngilizce; görünen metinler ve yorumlar her dilde olabilir.
- Native adı uydurulmaz: `uw explain <ad>`, `uw words` ile bakılır.
- Bir kavramın örneği tek dosyadır; örnek klasöründeki `.lock` dosyaları derleme ürünüdür, elle düzenlenmez.
- Ekran görüntüsü kuralı (N-K2): her bölümde görüntünün geleceği yer işaretlidir; görüntüler sahibi oyun partilerinde `uw tried` ile üretilince eklenecek.
