# Kontrol listesi

Düzeltilmeden bildirilen hatalar ve sahibinin elle denemesi gerekenler. Hata ve deney sahibi `docs/ROADMAP.md`'dir (A0, A); düzeltilen madde silinir (kaydı CHANGELOG'da kalır). Eski ayrıntılı metin: `docs/arsiv/checkup-2026-11.md`.

Bilinen kayıt bozan hata (K1–K3, ESKI_DENETIM): düzeltilene kadar (ROADMAP A0) yeni liste/alan eklenmez; önemli kayıtlarla deneme yapılmaz.

**Oyun deneyi kuyruğu.** Döngü soru sormaz; oyunu açmayı gerektiren deneyleri buraya tek tek yazar ve beklemeden başka işe geçer. Sahibi sırayla yapar, sonucu maddenin altına yazar; sonraki çevrim `docs/KNOWLEDGE.md`'ye [DENEY] olarak işler ve maddeyi siler. Test modu: `alex` (launcher'da seç; PATH'teki `uw` güncel olsun).

## Sahibinin elle deneyeceği sınavlar

Sahibi: sonucu ve gerekirse ekran görüntüsünü maddenin altına yaz. Tuş çakışırsa ilgili `features/*.uw` içindeki `key.pressed(…)` harfini değiştir.

- **Telefon (Numpad 1, savaş/arena):** sağda "- Phone -", canlı saat, dost sayısı, "Call medic" (yaralıyken can dolar, mesaj gelir); biri düşünce sol altta "<ad> is down"; Esc kapatır. (A6 #20)
- **Notlar (Numpad 2):** her basışta "Notes of <adın>: first, 2, 3…" uzar; kaydet-çık-yükle sonrası sürer. (A6 #20)
- **Kamp (haritada "Camp" → "Set up a camp here"):** "Nights spent in camp: 0"; "Rest until morning" 8 saat ilerletir, yeniden kampta sayı 1; "Break camp" haritaya döner. (A6 #20)
- **Sinematik (Numpad 3):** kamera 4 m yukarı, 6 sn ileri kayar, "Chapter I - The Road to Praven" yazar, sonra yazı kaybolur, kamera döner. (A6 #20)
- **VN (Numpad 6):** alt panel, Borcha portresi, ad, satır, iki düğme; "Lead the way." / "I can manage alone." dalları, "Wait, come back!" geri döner; portre boyutuna bak. (A6 #20)
- **Dost selamı (ilişki 10 üstü lord):** "Ah, <adın>, my friend!…" gelir; düşük ilişkide Native selamı. (A6 #20)
- **Yeni asker (yeni oyun):** partide 5 "River Guard"; parti ekranında ad/çoğul, yükseltme ağacında görünüp görünmediği. (A6 #20)
- **Ağaç (Numpad 7):** 3 m önde ağaç, can çubuğu; vurunca can düşer, bitince yana yatar, "Timber! +5 wood (5 in all)." (A6 #20)
- **Hesap makinesi (K):** 4×4 tuş, üstte "0"; `1 2 + 3 =` → 15, `C` → 0, 7/2 → 3; fare imleci görünür; Esc kapatır, Friends/Foes geri gelir. (A6 #20)
- **Excel (U):** 4×4 kutu, satır/sütun/genel toplam anında değişir; Esc → kaydet → çık → yükle → L: sayılar durur. (A6 #20)
- **Sıralama (J):** "Random:" altında 10 sayı, "Sorted:" altında küçükten büyüğe; her basışta yeni sayılar; kaydet-yükle sonrası çalışır. (A6 #20)
- **Envanter (R, sahnede):** "Your party" penceresi, askerler ad ve sayıyla ("Swadian Recruit   x12"); X ve Esc kapatır. (A6 #20)
- **Ekran X ve Esc (K, U, Numpad 1):** arkada koyu panel, köşede X kapatır; ekran açıkken Esc yalnız ekranı kapatır (duraklatma menüsü açılmaz), kapalıyken duraklatma menüsünü açar. Sonuç KNOWLEDGE'a [DENEY]. (A6 #20)
- **Gizlilik:** savaşta düşmana ayakta ~25 m görüş hattında yaklaş: "You have been seen!"; eğilip 8 m'den uzak kal: uyarı yok (eğilme: `agent.crouch_mode`). Kasaba/diyalogda çıkmamalı. (A5, sınav A-4)
- **Yarış (Numpad 4 başlat, Numpad 5 en iyi beş süre):** 30 m arayla 3 bayrak, "Go!", "Flag 1 of 3"…, "Finished in N seconds!"; bayraklar yere oturmalı, doğru yönde olmalı. (A3)
- **Değirmen (köy menüsü sonu, "Build a mill here (500 denars)"):** altın 500 azalır, mesaj, o köyde kaybolur, ertesi gün "Your 1 mill(s) paid 20 denars.", kaydet-yükle sonrası da kayıp. Alex 400 altınla başlıyor, değirmen 500 istiyor — A4'te düzelir. (A4)

## Sahibinin 2026-11-29 oyun sonuçları

1. Praven'de başlamıyor: isim/stat ekranı ve yüz editörü yine çıkıyor (`main.uw` `start_game_0` atlaması çalışmıyor). → A2
2. Yarış bayrakları yere oturmuyor (oyuncu yüksekliğinde; `pos.z_to_ground_level` kullanılmadı). → A3
3. Köy menüsünde "Build a mill" görünmüyor (koşul 500 altın, Alex 400 başlıyor; 21+ seçenek sınırı hipotezi). → A4
4. "You have been seen" her yerde (şehirde, diyalogda; `not a.is_ally` kasaba halkını da sayıyor). → A5
5. C (karakter ekranı) ile isim değiştirilebiliyor (büyük olasılıkla Native davranışı; doğrulanmalı). → A1/A2'de incelenir

Biçim (yeni hata): belirti · nasıl tekrarlanır · tahmin edilen neden · önem.
