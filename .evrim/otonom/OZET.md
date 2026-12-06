# Özet (sahibi için, sade)

## Şu an (2026-12-06 öğlen, tek otonom çevrim)
Yeni dil artık oyunun **bütün motor kancalarını** dinleyebiliyor; önceden yalnız "oyun başladı" kancası vardı.
Testler: 886 geçti, 0 hata. Kod incelemesi (CodeRabbit) temiz çıktı.

## Bitenler
- **`on game.<kanca>`:** kitin 49 kancasının hepsi (ör. ücret hesabı, parti karşılaşması) artık UW'de yazılabiliyor.
  Oyunun günlüğünde motorun aradığı ama kitte olmayan 6 kanca da eklendi; en önemlisi **C tuşu**
  (`game.character_screen_requested`): karakter yaratmasız başlangıç için kapı olabilir.
- **Hata düzeltmesi:** "oyun başlayınca / menü açılınca, şu koşulda" diye yazılan bir kod, koşul tutmayınca ondan sonra
  yazılmış bütün kodları da sessizce atlatıyordu. Artık her parça birbirinden bağımsız.
- Deneme modu: `examples/probes/hook_probe` (commit `fb59b60`).

## Karar verdiklerim
- Haftalık uyarı "çık" dedi; senin kuralınla (tek fren 5 saatlik limit) çalıştım. Pencere %33'te.
- Kancaların adı elle yazılmadı: kitin kanca listesinden ve oyunun kendi günlüğünden geliyor.

## Senin bakman gerekenler
- `docs/CHECKUP.md` en üstteki "Motorun gizli kancaları": `hook_probe` modunu kur, haritada **C**'ye bas,
  ekrana yazı çıkıyor mu? Sonuç satırına yaz. Bu cevap karakter yaratmasız başlangıcın yolunu belirler.

## Sıradaki
1. C kancası çalışıyorsa: karakter yaratmayı atlayan başlangıç deneyi (A2.2).
2. Kancaya değer döndürme (`override script.game_X -> T`), 3. C3.2k, B2.3k, C3.3k, D (`wait`) kalanları.
