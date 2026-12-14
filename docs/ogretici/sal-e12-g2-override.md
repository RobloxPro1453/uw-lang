# Öğretici grup 2 — Kavram 2: `override` (Native'i adıyla değiştirmek)

> Durum etiketi: bu bölümdeki betik örneği **[DOĞRULANDI]** — `examples/probes/tut_g2_e12/override_tut/main.uw`, taban `6db0324`ten derlenen `uw` ile `uw check` (temiz) + `uw build --no-install` (kit derlemesi başarılı, 32 dosya; derleme raporu dört hedefi listeler, 2026-12-10) ile denendi. Aynı üç biçim `examples/probes/override_probe` içinde **oyunda da denendi** (2026-12-06, `docs/KNOWLEDGE.md` "[DENEY 2026-12-06]"). Menü örneği **[KONTROL]** bölümünde: `examples/probes/override_menu_probe/main.uw` `uw check` ile denendi; oyun görüntüsü hâlâ **[TASLAK]**.

## Bu bölümde ne öğreneceksin?

- Native bir betiği **adıyla** bulup gövdesini değiştirmen,
- Native'in kendi gövdesini koruyup önüne/sonrasına kod eklemen (`native()`),
- Cevabı yalnız bir koşulda vermen (`when …`),
- Bir betiği `when false` ile boşaltman,
- Motorun kanca sorularına (`game_get_troop_wage` gibi) cevabı senin vermen (`-> number`, `-> text`).

## Çalışan örnek (tek dosya, üç biçim)

Dosya: `examples/probes/tut_g2_e12/override_tut/main.uw`

```uw
var encounters = 0

// 1. Replace: every soldier costs 1 denar a week, heroes nothing.
override script.game_get_troop_wage(troop, party) -> number {
    if troop.is_hero {
        return 0
    }
    return 1
}

// 2. Wrap: a line before and after Native's own encounter code.
override script.game_event_party_encounter(other) {
    encounters += 1
    display.message("Tut override: encounter #{encounters} starts (before Native)")
    native()
    display.message("Tut override: Native's encounter code ran (after Native)")
}

// 3. Conditional answer: 100 and more are "N UW denars".
override script.game_get_money_text(amount) -> text when amount >= 100 {
    return "{amount} UW denars"
}
```

Tek komutla dene (repo kökünden):

```
target\debug\uw.exe check examples/probes/tut_g2_e12/override_tut
target\debug\uw.exe build examples/probes/tut_g2_e12/override_tut --no-install
```

**Beklenen sonuç**

- `check`: `ok: no errors`.
- `build --no-install`: derleme raporunda dört `Native target` listelenir — üçü yukarıdakiler (`replace`, `wrap`, `conditional`) ve dördüncüsü `script.game_start` (`on game.start` gövdesini sarar) **[DOĞRULANDI]**.
- Oyunda (`override_probe` ile 2026-12-06'da denendi): asker ücreti kahramanlara 0, diğerlerine 1 dinar görünür; karşılaşma öncesi/sonrası mesajları çıkar; 100 ve üstü altın tutarları `N UW denars`, altı `N denars` yazılır. Bu öğretici probesinin oyun görüntüsü **[TASLAK]**.

## Parça parça

### Biçim 1 — Gövdeyi değiştir: `override script.<ad>(…) { … }`

Parantezdeki adlar parametrelerdir; türlerini ya sen yazarsın ya da kitin kanca yorumundan / adın kendisinden (örn. `troop`, `party`) derleyici çıkarır. Gövde Native'in yerine geçer. **Bir betiği aynı anda iki `override` gövdesi değiştiremez** — ikinci tam değiştirme derleme hatasıdır (sahiplik tek sahibindir).

### Biçim 2 — Sar: `{ önce; native(); sonra }`

`native()` Native'in kendi gövdesidir ve bir kez yazılır. Öncesi/sonrası onun etrafında çalışır. Birkaç sarma iç içe geçer (sıra: içe aktarma sırası).

### Biçim 3 — Koşullu cevap: `… when <koşul> { … }`

Koşul tutuyorsa senin gövden, tutmuyorsa Native'in gövdesi çalışır. `-> tür` ile birlikte de kullanılabilir (üçüncü örnek). `native()` ile aynı anda kullanılmaz.

### Kancaya cevap vermek: `-> number` / `-> text`

Motor bir betiğe *"söyle bakalım"* diye sorar (ücret ne kadar? metin ne olsun?). `override script.game_X(…) -> number { return … }` bu sorunun cevabını verir. Yanlış tür yazarsan derleyici hangi türün doğru olduğunu söyler. Türü yazılmamış sayı parametresi ×1000 ölçeğinde okunur (UW sayıları gibi).

### Boşaltmak: `override script.x when false`

Betik hiç çalışmaz hale gelir (gövde boşaltılır). Geri almak için satırı silmen yeterlidir.

## Menüler, diyaloglar, kayıtlar **[KONTROL]**

Aynı sözcük menü ve kayıtlar için de vardır; adlar oyunun tablolarına karşı denetlenir. Kaynak örnek: `examples/probes/override_menu_probe/main.uw` (üç satır):

```uw
override menu.camp "UW override: a quiet camp. What now?" {
    native()
    display.message("UW override: the camp menu opened (after Native)")
}

override menu.camp.camp_wait_here when false

override menu.camp.resume_travelling "UW override: break camp and ride on." {
    native()
    display.message("UW override: Native's resume ran (after Native)")
}
```

- `override menu.<ad> "yeni başlık" { … }` menü açılışından sonra kodunu çalıştırır, başlığı değiştirebilir.
- `override menu.<ad>.<seçenek> when false` seçeneği gizler.
- Ayrıca: `override dialog.<durum>[n] …` diyalog satırı `n`'i değiştirir (Native satırları 0'dan sayar); `override <tür>.<ad> { alan = değer }` tek kaydın alanlarını değiştirir (eşya, asker, parti…).

## `native.lock` — kit değişirse derleme durur

Değiştirdiğin her Native girişi proje klasöründe `native.lock`'a parmak iziyle yazılır (depoya girer, commit edersin). Kit güncellenir de o giriş değişirse `uw build` **durur** ve sana söyler; değişime baktıktan sonra kabul etmek için `uw build --relock <tablo>.<ad>` (ya da `--relock all`) koşarsın. Böylece "sessizce başka Native geldi" hatası oyunda değil, derlemede yakalanır.

## Kurallar ve tuzaklar

- **Adı uydurma.** Hedef ad (`game_get_troop_wage`, `camp_wait_here`…) Native'den gelir; bulmak için `uw explain <ad>` / `uw words`. Yanlış ad derlemede durur, oyunda patlamaz.
- **Tek sahip:** bir betiği iki yerde tam değiştirme hata verir (sar­malar iç içe geçebilir, değiştirmeler geçemez).
- **Sayı ölçeği:** kanca parametresi yazılmamış sayıysa derleyici ×1000 ile okur; `amount >= 100` gerçekten 100 demektir (100.000 değil).
- Bir `override`'ı geri almak = satırı silmek; ek onay gerekmez.

## Ayrıca bakınız

- `examples/probes/override_probe/main.uw` — oyunda denenmiş asıl prob (bu bölümün üç biçimi).
- `examples/probes/override_menu_probe/main.uw` — menü/seçenek biçimi.
- `crates/uw_core/tests/overrides.rs` — biçimlerin testleri.
- `docs/guide.md` "Changing a Native script by its name" — İngilizce özet.
