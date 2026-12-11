# SAL-E08 (M8 ölçek): 3 gerçek sistem tek projede + derleme süresi kaydı

Örnek proje: `examples/probes/scale_3sys_e08/` (yalnız bu klasör + bu belge
üretildi; üretim kodu değişmedi, commit yapılmadı). Kanıt düzeyi: derleme
(`uw build`) + `uw check` yeşili — oyun içi davranış [DENEY GEREK].

## Üç sistem (sınıf başına bir `features/*.uw`)

| Sistem (dil sınıfı) | Dosya | Satır | Kaynağı (bileşenlenmiş desen) | Ne yapıyor |
|---|---|---|---|---|
| ITEMS | `features/cargo.uw` | 188 | `examples/merchant/features/trading.uw` (mühürlü yük seferleri) | `var e08_cargo: item` değer olarak yük; sefer yardımcıları `-> item`/`-> party`/`-> number` döner (`route_cargo`, `route_cost`, `route_pay`); `player.add_item`/`has_item`/`remove_item`; `item.weight` okunur (`e08_cargo.weight`, party_ai probu deseni) |
| FLOW | `features/deadline.uw` | 50 | `examples/company/features/economy.uw` `mutiny` akışı (camp `drill` aynı şekil) | `var e08_seal: flow`; `e08_seal = after 7 days { … }` son teslim mührü; teslimde `e08_seal.cancel()`; `every 1 day` yalnız gün sayar, geç işaretini akış koyar |
| MENU | `features/ledger.uw` | 52 | `examples/merchant` kendi menüsü + `extend menu.town`; `examples/menu_demo` `override menu.start_phase_2.town_1` | kendi `menu e08_ledger` menüsü (koşullu seçenekler, `when …`, kendini yeniden zıplama), şehir menüsüne eklenen seçenek, bir Native seçeneği adresle yeniden başlıklandırma |

Bağlantı (sistemler birbirini dosya-kökü önekiyle çağırır — company'nin
`company.rank()`/`hub.open()` yolu): menü → `cargo.take_cargo()` vb.; cargo →
`deadline.arm()`/`deadline.is_late()`/`deadline.disarm()`; deadline →
`cargo.is_active()`. Başlangıç akışı (`main.uw`, 53 satır) merchant/party_ai
desenidir: yaratmasız, Praven yanında. Toplam `.uw`: **343 satır**.

Olumlu ek bulgular (gap değil, çalıştı): çapraz-dosya değişken okuma
(`cargo.e08_step` menü koşulunda), menü metni/seçenek etiketinde çapraz-dosya
fn çağrısı (`{cargo.deliveries()}`, `{cargo.route_cost(0)}`), tipli item
değişkeninde özellik okuma (`e08_cargo.weight`). `flows.lock` üretildi (akış
tutamacının kayıt durumu).

## Derleme süresi kaydı (sayılar komuttan)

Ölçüm: her koşu ayrı PowerShell `Stopwatch` ile, komut:
`target\debug\uw.exe build examples/probes/scale_3sys_e08 --no-install`
(çıktı `target/uw-build/scale_3sys_e08/staging/out`, kurulmadı).

| Koşu | Süre (s) |
|---|---|
| 1 | 105.346 |
| 2 | 105.696 |
| 3 | 167.030 |
| **medyan** | **105.696** |

Ayrıca `uw check examples/probes/scale_3sys_e08` tek koşu: **4.202 s**
("ok: no errors"; 120 assumed-number notu bastırıldı — tipsiz tam sayılar).

Makine: Intel(R) Core(TM) i7-9750H @ 2.60GHz, 15,8 GiB RAM, Windows 11 Home.
Tarih: 2026-12-10. Koşu 3'ün yavaşlığı (167 s) aynı çalışma alanında eşzamanlı
başka şeritlerin yüküne yoruluyor; atfedilmiyor, kayıt olduğu gibi bırakıldı —
temsilci sayı medyandır.

Dürüst sınırlar:
- `uw build --time` bayrağı yok (ROADMAP M8 metni onu varsayıyor): süre dışarıdan
  ölçüldü. **K-E08-1.**
- Ölçüm, kaynak tabanı `6db0324` iken çalışma alanındaki hazır
  `target/debug/uw.exe` (2026-12-10 17:57 derlemesi) ile yapıldı: o sırada
  eşzamanlı şeritlerin `crates/uw_core/src/check.rs` düzenlemesi `cargo`
  derlemesini arada kırıyordu. Kullanılan dil özellikleri (menü/akış/`after`/
  item yolları) tabandan eskidir; örnek kaynakları tabana göredir.
- Süreler bu makine + bu ikili içindir; başka makinede karşılaştırma ancak aynı
  yöntemle (3 koşu, medyan) anlamlıdır.

## K-maddeleri

- **K-E08-1** `uw build --time` yok — M8 metnindeki komut gerçekleşmemiş;
  dış ölçümle geçildi. Ölçü istenirse ayrı şeritlik üretim işi.
- **K-E08-2** [DENEY GEREK]: mührün oyunda dolması, `cancel()` sonrası geç
  bayrağının temizlenmesi, defter menüsünün görünümü oynanmadı; kanıt derleme
  düzeyindedir (§8 hedefi `.60`).
- **K-E08-3** (gözlem, engel değil): 3 koşuda ~62 s oynama — eşzamanlı yük altında
  tek koşu süreleri temsilci değildir; medyan standardı önerilir.
