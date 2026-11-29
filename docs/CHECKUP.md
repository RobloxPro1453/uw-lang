# Oyunda denenecekler

**Bu sayfa soru sormuyor.** Burada senin oyunda deneyeceğin şeylerin listesi var. Her maddeyi dene, altındaki
**Sonuç:** satırına ne gördüğünü yaz. Bu kadar. Sonuçları bir sonraki oturum okuyup işler.

## Başlamadan önce

1. Warband launcher'ında **alex** modunu seç.
2. **Yeni oyun** aç. Eski, önemli bir kaydını kullanma: bugünkü derleyicide kaydı bozabilen bilinen bir hata var
   (yol haritasının ilk kod durağı A0'da düzelecek).
3. Karakter yaratma ekranı çıkacak; bu biliniyor (aşağıda "Zaten bildirdiklerin" 1). Geç ve oyuna gir.
4. Bir tuş oyunun kendi kısayoluyla çakışırsa sonuç satırına "tuş çakıştı" yaz, yeter.

## Denenecekler

Sonuç satırına örneğin şunu yaz: `çalıştı` ya da `çalışmadı: düğmeye basınca hiçbir şey olmadı`.
İstersen ekran görüntüsünün dosya adını da ekle.

### 1. Telefon — savaşta ya da arenada Numpad 1
Beklenen: sağda "- Phone -" yazan kutu, çalışan saat, dost sayısı, "Call medic" düğmesi (yaralıyken basınca can dolar
ve mesaj gelir). Biri yere düşünce sol altta "<ad> is down" yazar. Esc kutuyu kapatır.
**Sonuç:**

### 2. Not defteri — Numpad 2
Beklenen: her basışta "Notes of <adın>: first, 2, 3…" diye uzar. Kaydet, çık, kaydı yükle: kaldığı yerden sürer.
**Sonuç:**

### 3. Kamp — dünya haritasında "Camp" menüsü → "Set up a camp here"
Beklenen: "Nights spent in camp: 0". "Rest until morning" 8 saat ilerletir; tekrar kampa girince sayı 1 olur.
"Break camp" haritaya döner.
**Sonuç:**

### 4. Sinematik — sahnede Numpad 3
Beklenen: kamera 4 m yukarı çıkar, 6 saniye ileri kayar, ekranda "Chapter I - The Road to Praven" yazar, yazı kaybolur,
kamera geri döner.
**Sonuç:**

### 5. Konuşma kutusu — sahnede Numpad 6
Beklenen: altta bir panel, Borcha'nın portresi, adı ve sözü, iki düğme ("Lead the way." / "I can manage alone.").
Düğmeler farklı cevaba götürür; "Wait, come back!" başa döndürür. Portrenin boyutu düzgün mü, ona da bak.
**Sonuç:**

### 6. Dost selamı — ilişkin 10'dan yüksek bir lordla konuş
Beklenen: "Ah, <adın>, my friend!…" diye selamlar. İlişkin düşük bir lord oyunun normal selamını verir.
**Sonuç:**

### 7. Yeni asker — yeni oyunun başında parti ekranı
Beklenen: partinde 5 "River Guard" var. Adı ve çoğulu doğru mu, yükseltme ağacında görünüyor mu, bak.
**Sonuç:**

### 8. Ağaç kesme — sahnede Numpad 7
Beklenen: 3 m önünde bir ağaç ve can çubuğu çıkar. Vurdukça can azalır, bitince ağaç yana devrilir,
"Timber! +5 wood (5 in all)." yazar.
**Sonuç:**

### 9. Hesap makinesi — K tuşu
Beklenen: 4×4 tuşlu bir hesap makinesi, üstte "0". `1 2 + 3 =` → 15, `C` → 0, `7 / 2 =` → 3. Fare imleci görünür.
Esc kapatır; kapanınca ekrandaki dost/düşman sayısı geri gelir.
**Sonuç:**

### 10. Tablo (Excel gibi) — U tuşu
Beklenen: 4×4 kutu; bir kutuyu değiştirince satır, sütun ve genel toplam hemen değişir. Esc ile kapat, kaydet, çık,
yükle, tekrar aç: sayılar duruyor.
**Sonuç:**

### 11. Sıralama — J tuşu
Beklenen: "Random:" altında 10 sayı, "Sorted:" altında aynı sayılar küçükten büyüğe. Her basışta yeni sayılar.
Kaydet-yükle sonrası da çalışır.
**Sonuç:**

### 12. Envanter — sahnede R tuşu
Beklenen: "Your party" penceresi, askerler adı ve sayısıyla ("Swadian Recruit   x12"). X ve Esc kapatır.
**Sonuç:**

### 13. Ekranları kapatma — hesap makinesi (K), tablo (U) ya da telefon (Numpad 1) açıkken
Beklenen: arkada koyu bir panel, köşede X; X ekranı kapatır. Ekran açıkken Esc yalnız ekranı kapatır (oyunun duraklatma
menüsü açılmaz); ekran kapalıyken Esc duraklatma menüsünü açar.
**Sonuç:**

## Zaten bildirdiklerin (tekrar deneme gerekmez)

29 Kasım'da yazdığın sonuçlar. Nedenleri yol haritasında; düzelince burada "tekrar dene" diye yeniden çıkacaklar.

1. Oyun Praven'de başlamıyor; karakter yaratma ekranı yine çıkıyor.
2. Yarış bayrakları yere oturmuyor, oyuncunun boyu yüksekliğinde duruyor.
3. Köy menüsünde "Build a mill" görünmüyor. Büyük olasılıkla neden: Alex 400 altınla başlıyor, değirmen 500 istiyor.
4. "You have been seen" uyarısı her yerde çıkıyor (şehirde, konuşurken de).
5. Karakter ekranında (C) isim değiştirilebiliyor. Büyük olasılıkla oyunun kendi davranışı; doğrulanacak.

---

<sub>Ajanlar için: denemelerin yol haritasındaki karşılığı `docs/ROADMAP.md` A6 deney turu (#20); bildirilen sonuçlar
1 → A2, 2 → A3, 3 → A4, 4 → A5, 5 → A1/A2. Sahibinin yazdığı sonuç `docs/KNOWLEDGE.md`'ye [DENEY] olarak işlenir, madde
buradan çıkar (kaydı CHANGELOG'da). Yeni hata biçimi: belirti · nasıl tekrarlanır · tahmin edilen neden · önem. Bu
sayfanın önceki biçimi: `git log docs/CHECKUP.md`; eski ayrıntı: `docs/arsiv/checkup-2026-11.md`.</sub>
