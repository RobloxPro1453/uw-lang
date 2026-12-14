# Öğretici grup 2 — Kavram 4: varlıklar (`assets/`)

> Durum etiketi: **önemli düzeltme (2026-12-10, canlı denemeyle)** — örnek kod `uw build --no-install` ile tam derlendi (32 dosya, başarılı), ama `assets/` klasörü çekirdek (main.uw) çıktısına **kopyalanmadı**: ne derleme çıktısında `assets    1 file(s) copied` satırı var ne de çıktıda `assets/aciklama.txt`. Kopyalama davranışı tabanda yalnız eski (`uw.lock`) proje yolunda bağlıdır (`crates/uw_cli/src/build_project.rs` `copy_project_assets` + testleri, kaynak koddan **[DOĞRULANDI]**); çekirdek projeye bağlanması **[TASLAK]** ve entegratöre K-maddesi olarak taşındı. Dosyayı koddan adıyla çağırma da **[TASLAK]** (tabanda yok).

## Bu bölümde ne öğreneceksin?

- Kendi dosyanı (model, doku, ses) projenin `assets/` klasörüne koymayı,
- Kopyanın bugün hangi proje türünde çalıştığını, çekirdekte neden olmadığını (canlı kanıtıyla),
- Olmayan/boş klasörde ne olduğunu,
- Bugün **yapamadıklarını** (adıyla çağırma, ad doğrulama) dürüstçe bilmeyi.

Varlık (model/doku/ses dosyası) senin kendi aracınla üretilir (Blender, Photoshop… ne kullanıyorsan). UW'nin işi, ürettiğin dosyayı oyunun okuyacağı yere **koymak** ve derlemeye sokmaktır.

## Çalışan örnek

Klasör: `examples/probes/tut_g2_e12/assets_tut/`

```
assets_tut/
  main.uw
  assets/
    aciklama.txt
```

`main.uw` (bilerek neredeyse boş — varlık koddan çağrılmaz):

```uw
on game.start {
    display.message("Tut assets: this build shipped assets/aciklama.txt (look in the build output)")
}
```

Tek komutla dene (repo kökünden):

```
target\debug\uw.exe build examples/probes/tut_g2_e12/assets_tut --no-install
```

**Beklenen sonuç — bugünkü gerçek (taban `6db0324`, canlı denendi)**

- Örnek `main.uw` derlemesi başarılıdır; **ama** çekirdek (main.uw) projede `assets/` çıktına kopyalanmaz: `assets    N file(s) copied` satırı çıkmaz, çıktı klasöründe `assets/` bulunmaz. (Bu probeyle doğrulandı; ortak ağaçtaki ilk denemede şema değişikliği yüzünden takılan derleme, temiz taban worktree'sinde koşuldu.)
- Eski (`uw.lock`) projelerde davranış kaynak kod ve testleriyle sabittir **[DOĞRULANDI]**: kopya bire bir, görece yollar korunur (alt klasörler açılır), `assets    N file(s) copied` satırı çıkar (`--json` kipinde `{"event":"assets","files":N}` olayı), klasör yoksa derleme aynen sürer, boş klasörde `0 file(s) copied` yazar, okunamayan dosya derlemeyi durdurur ve dosyanın adını söyler.
- Çekirdek projeye bağlandığında beklenen sonuç yukarıdaki eski-proje davranışıdır; o zamana kadar bu bölüm o satırı "gelecek" diye okumalısın, bugünkü çıktı diye değil.

## Sınıflandırma

Tarayıcı modülü dosyaları uzantısından sınıflandırır (harf büyüklüğü fark etmez): `.brf` → model, `.dds`/`.png`/`.jpg`/`.jpeg`/`.tga` → doku, `.ogg`/`.wav`/`.mp3` → ses, gerisi (`.milkshape`, `.sco`, uzantısız…) → diğer. Listeleme görece yolla ve sıralı üretilir; eksik klasör boş rapor demektir, hata değildir.

Bu sınıflandırmanın kullanıcıya görünen komutu tabanda henüz bağlanmadı: **[TASLAK]** — tarama modülü (`crates/uw_cli/src/assets.rs`) hazır, komuta bağlanması entegratör işi. `.brf` içindeki mesh/material adlarını okuma da tabanda bağlı değildir (aynı dosyadaki seam notu).

## Bugün yapılamayanlar **[TASLAK]**

Dürüst sınır, gizli vaat değil:

- **Çekirdek projede** `assets/` kopyası **tabanda bağlı değil** (yukarıda canlı kanıtı var). Kopyalama yalnız eski proje yolunda çalışır; çekirdek yoluna bağlanması entegratör/K-maddesidir. Bağlanana kadar dosyalarını `assets/` altına koy (hazır dursun), ama çıktıda var sayma.
- Dosyayı kodda adıyla kullanmak (`item.x.mesh = mesh.<kendi modelin>` gibi şema alanları, `assets.lock` ile ad doğrulama ve çakışma hatası) **tabanda yok**; bunlar J durağının görevleridir (saldırı planında SAL-D01…D06). Bu bölümde öyle bir sözdizimi gösterilmez, çünkü henüz derlenmez.
- Varlık dosyalarının oyuna **yüklenme sırası ve adlandırılması** oyunda denenmedi (J0 deneyi sahibi partisinde); `.brf`/`.dds` içeriğini UW çözmez, oyun çözer.

Bugünkü güvenli akış: dosyayı `assets/` altına koy (yerleşim hazır) → bağlama gelince `uw build` çıktısında olduğunu gör. Adıyla çağırma ve çekirdek kopyası geldiğinde bu bölüm güncellenecek.

## Kurallar ve tuzaklar

- **Klasör adı `assets` (küçük harf)**, proje kökünde. Başka yere koyduğun dosya kopyalanmaz.
- Kopyalama (bağlı olduğu yerde) **bire birdir**: UW içeriği çevirmez/dönüştürmez; bozuk dosya koyarsan bozuk gider (hata oyunda çıkar, derlemede değil — bu yüzden dosyayı kendi aracında dene).
- "`uw build` assets'i kopyaladı" satırını **görmeden** çıktıda dosya var sayma — çekirdek projede bugün satır da dosya da yok; satır, bağlamanın kanıtıdır.
- Kit klasörüne **asla** yazılmaz; varlıklar yalnız proje `assets/` ağacından gelir.
- Büyük dosyalar: kopya her derlemede yeniden yapılır, okunamayan dosya derlemeyi durdurur.

## Ayrıca bakınız

- `crates/uw_cli/src/build_project.rs` — `copy_project_assets` ve testleri (`a_project_without_assets_copies_nothing`, klasör korunumu testleri).
- `crates/uw_cli/src/assets.rs` — tarayıcı, sınıflandırma ve BRF seam notu.
- Saldırı planı §7 (SAL-D01…D07) — varlık durağının kalan işleri: `assets.lock` ad doğrulama, BRF ad okuyucu, çıktı klasörleri (`Resource`/`SceneObj`/`Sounds`/`Music`).
