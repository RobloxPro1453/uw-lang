
---

## Kalıcı hat: MADEN (17 açık kaynak mod)

Her durağın tarama adımı 6 bu hattan beslenir: M1 [x] derlem envanteri · M2 sistem okuması (durak başına ihtiyaç olan
sistemler, Claude, küçük dilimler) · M3 UW'ye çeviri (durak sınavlarının derlem eşi) · M4 derlenmiş dosya sınavı (F) ·
M5 motor gerçekleri veritabanı (`kit-meta/engine-facts.toml`, [DENEY] sonuçlarıyla) · M6 her tasarım sorusunda önce
derlemde ara. Mod kodu kopyalanmaz, yalnız davranış incelenir.

## Bekleyen havuz (durak sonu taramasında yerleştirilir)

- "1 satır → MS" görselleri (README; `uw explain-build`?) → L adayı.
- UW Studio / TurboUW (kendi editör, canlı menü önizlemesi) → v1 sonrası; L2 VS Code ile yetinilir.
- Hikâye grafiği (ulaşılamayan aşamayı bulur) → L ile.
- Esnek adlar ölçüsü (atlas adlarının kaçı türler arasında çakışıyor; öneksiz ad) → B ya da F.
- Modun çok dilli olması (çeviri dosyaları) → J ya da N.
- Kalıtım, arayüz, genel türler (generics), kapanış (closure): v1 dışı; derlemde ihtiyaç görülmedi (DIL_V1 §8).
- Serbest bırakılmış `class` örneği için kuşak sütunu (`_gen`): yalnız S1 + C-3 bayat tutamaç gösterirse (M4 §6).

## Yapılmayacaklar

- Var olan bir modu toptan UW'ye çevirip dağıtmak (modlar yalnız incelenir, sınav olarak kullanılır).
- Native'in eski sürümlerinin kayıt dosyalarıyla uyum (UW projesinin kendi kayıt uyumu `.lock` ailesiyle korunur).
- Multiplayer (sahibinin kararı; fork'a açık).
- WSE2 çekirdekte (ileride isteğe bağlı hedef profili).
- Kitin `process_*.py` dosyalarını yeniden yazmak.
- Native kaydını listeden silmek / mezar taşı (kimlik = sıra; kapatma `override … when false`).
- Mekaniğe özgü kelime (`sprint`, `stealth`, `cooldown`, `teleport`…) derleyicide; mekanikler modcunun ya da std'nin UW kodudur.
- Uydurma motor olayı (`on load`, `on save`, genel `on mission_end`): kitte yoksa dilde yok.
- Aynı iş için ikinci sözdizimi (eski kısa yazımlar `menu`/`talk`/`screen`/`extend` geri gelmez).
