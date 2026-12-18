# Açık kaynak araştırması — sistem ve kurallar

Bu klasör UW'nin açık kaynak araştırma arşividir. Amaç, `RAPOR.md` ve `notlar/` içindeki **her GitHub deposu** için ayrıntılı, kanıtlı bir inceleme raporu çıkarmaktır. UW'nin kendi araçları (derleyici, Studio, `uw_sim`, paketleme, editörler, çeviri, ajan iş akışı) yıllardır var olan olgun topluluk araçlarıyla karşılaştırılır; her araç/özellik **maksimum kapsam** ilkesiyle tasarlanır (KARARNAMELER > "Maksimum kapsam", 2026-12-18).

## Klasör düzeni

| Yer | Ne |
|---|---|
| `RAPOR.md` | Ana tarama raporu: 18 tema, 363 kaynak (Manus AI, 18 Aralık 2026). Karar dayanağı değil, giriş envanteridir; her iddia bu klasördeki notlarda ve web'de yeniden doğrulanır. |
| `notlar/` | Raporun ham tema notları (`01-wse2.md` … `18-engines.md`). |
| `repolar/<slug>.md` | **Bir GitHub deposu = bir Markdown dosyası.** Ayrıntılı inceleme: lisans + son commit + klon + ne yapar + UW'ye somut kazanç + maliyet (gün) + öncelik (P0/P1/P2). |
| `repolar/_SABLON.md` | Her repo raporunun zorunlu şablonu. |
| `repolar/ENVANTER.md` | **Kapanış envanteri:** 274 deponun tamamı — rapor bağlantısı, öncelik, kısa lisans ve son commit. 274/274 rapor tamam (2026-12-19). |
| `ozet_*.md` | 5 tema özeti (A1–A5): repoların sentezi, tablo (ne yapar / lisans / UW kazancı / maliyet / öncelik) ve ROADMAP'e aday maddeler. |

Yerel klonlar **depoya girmez** (`.gitignore` > `_yerel/`):

- `_yerel/acikkaynakarastirma/repolar/<slug>/` — incelenen depolar (`git clone --depth 1`).
- `_yerel/acikkaynakarastirma/referanslar/` — yalnız referans için açılan depolar.

Klonda yalnız inceleme yapılır; kopyalanan kod bu depoya taşınmaz. Kod yeniden kullanımı yalnız lisans kuralına uyuyorsa ve ayrı bir iş maddesinde atıfla yapılır.

## Lisans kuralı (pazarlıksız)

UW'nin lisansı **PolyForm-Noncommercial-1.0.0**'dur.

| Kaynak lisansı | Ne yapılabilir |
|---|---|
| MIT, Apache-2.0, BSD-2/3, zlib, ISC, Unlicense/CC0 | Kod alınabilir; dosya başında/commit'te atıf ve lisans bildirimi zorunlu. |
| GPL / LGPL / AGPL / MPL gibi copyleft'ler | **Kod kopyalanamaz.** Yalnız fikir, davranış, iş akışı, yerleşim ve format gözlemi; kaynak bağlantısı verilir. |
| Lisans belirtilmemiş / net değil | **Kod kopyalanamaz.** Yalnız fikir/format/yerleşim referansı. |
| Kapalı kaynak / indirilebilir binary | Yalnız davranış ve özellik kapsamı referansı (temiz oda). |

Bir repo raporunda lisans **repo sayfasından/`LICENSE` dosyasından** doğrulanır; "README'de yazıyor" yeterli değildir. Kaynak bağlantısı ve erişim tarihi (2026-12-18) yazılır.

## Kanıt disiplini

- Her repo için: **çalışan GitHub/URL bağlantısı**, **son commit tarihi + kısa SHA** (GitHub API ya da klon `git log -1`), **lisans** (SPDX + bağlantı), **klon SHA'sı**.
- "Var" iddiası klonun içindeki dosya:satır ya da commit'le kanıtlanır; kod yoksa bu açıkça yazılır.
- Doğrulanamayan şey "doğrulanamadı" diye yazılır; erişilemeyen/taşınmış repo raporda API kanıtıyla açıkça belirtilir.
- Öncelik: **P0** = v0.4.0'a değer / yakın işi doğrudan hızlandırır veya kapı açar; **P1** = v0.5 tasarım/format referansı; **P2** = sonra / tarihsel.

## Çalışma düzeni

- Envanter: `RAPOR.md` + `notlar/` içindeki tüm tekil GitHub depoları (**274 depo**, 2026-12-18). Kapanış: **274/274 rapor tamam** (`repolar/ENVANTER.md`, 2026-12-19).
- **10 ajan paralel** çalıştı; her ajan **5 repo** inceledi ve her biri için `repolar/<slug>.md` yazdı. Bir ajan bitince kuyruktan sıradaki 5 repoluk parti o ajana verildi; tüm depolar bitene kadar bu sürdü (53 parti + ilk 7 rapor).
- Her raporda zorunlu bölümler (Ne yapar / Lisans ve kod alınabilir mi / UW'ye somut kazanç / Maliyet / Riskler / Öneri), GitHub bağlantısı, son commit SHA'sı ve öncelik (P0/P1/P2) vardır; toplu doğrulama 274/274 geçti.
- Araştırma ve Claude görevleri tamamlandı: 5 tema özeti bu klasörde (`ozet_pack_turbo.md`, `ozet_motor_sim.md`, `ozet_derleyici.md`, `ozet_studio_varlik.md`, `ozet_ekosistem.md`); 5 Studio denetimi `docs/bilgi/studio_denetim/` altında (`birlik_esya.md`, `harita.md`, `sahne.md`, `varlik.md`, `genel_yapi.md`). ROADMAP bu aşamada değiştirilmedi; aday maddeler özetlerin sonundadır.

## Belge notu

`RAPOR.md` 18 Aralık 2026 tarihli Manus AI taramasıdır; yıldız/son-push sayıları o ana aittir ve hızla değişir. Bu klasördeki `repolar/` raporları tarih, SHA ve lisansı **yeniden doğrular**; çelişki varsa repo raporu ve klon SHA'sı esastır.
