# Oyunda denenecekler

**Bu sayfa soru sormuyor.** Burada senin oyunda deneyeceğin şeylerin listesi var. Her maddeyi dene, altındaki
**Sonuç:** satırına ne gördüğünü yaz. Bu kadar. Sonuçları bir sonraki oturum okuyup işler.

## Başlamadan önce

1. Warband launcher'ında **alex** modunu seç (29 Kasım gecesi 5. kez kuruldu).
2. **Yeni oyun** aç. Eski, önemli bir kaydını kullanma: bugünkü derleyicide kaydı bozabilen bilinen bir hata var
   (yol haritasının ilk kod durağı A0'da düzelecek; değirmen de bu hatadan, aşağıda).
3. Karakter yaratma ekranı ve yüz editörü yine çıkacak; bu biliniyor (aşağıda "Henüz düzelmeyenler" 1). Geç ve oyuna gir.
4. Bir tuş oyunun kendi kısayoluyla çakışırsa sonuç satırına "tuş çakıştı" yaz, yeter.
5. Bir madde birden çok soru soruyorsa (a), (b) diye ayrıldı: her birine ayrı cevap yaz. Deneyemediğine "denemedim" yaz.

## Şu an denenecek: amiral gemisi mod "Free Company of Calradia" (30 Kasım)

Launcher'da **company** modunu seç, **yeni oyun** aç. Karakter ekranı ve yüz editörü yine çıkar, geç. Oyun Praven'in
sokaklarında başlar. Her maddenin altına ne gördüğünü yaz.

1. Oyun başlarken sol altta "The Free Company is founded. Renown 10, morale 70." yazısı çıkıyor mu?
   **Sonuç:**
2. Praven'in sokağında, önünde birkaç adım ileride bir masa var mı? Masaya yürü ve **F**'ye bas. "The Free Company of
   Calradia" başlıklı büyük bir ekran açılıyor mu?
   **Sonuç:**
3. Sokakta **K**'ye bas. Aynı ekran açılıyor mu? (K oyunun kendi bir tuşuyla çakışıyorsa yaz.)
   **Sonuç:**
4. O ekranda sırayla her düğmeye bir kez bas (ekran kapanır, K ile yeniden aç). Hangisi bir şey açtı ya da yazı çıkardı,
   hangisi hiçbir şey yapmadı? Kısaca yaz (ör. "Company sheet açıldı, Dice açılmadı").
   **Sonuç:**
5. Sağda/köşelerde ün ve moral çubukları görünüyor mu?
   **Sonuç:**
6. Şehirden çık, haritada Praven'e tekrar gir. Şehir menüsünde "Company quarters" ve sözleşme panosu seçenekleri var mı?
   Birine tıkla: ne oldu?
   **Sonuç:**
7. Haritada kamp kur (kamp menüsü). "Company quarters" ve ziyafet/zar seçenekleri var mı?
   **Sonuç:**
8. Bir gün bekle. Maaş ödendi ya da ödenmedi diye bir yazı çıkıyor mu?
   **Sonuç:**
9. Bir haydut grubuyla savaş. Savaşta K → "Battle cry" düğmesi ne yaptı? Düşman öldürünce seri yazıları çıktı mı?
   **Sonuç:**
10. Oyunu kaydet, çık, kaydı yükle. Ün ve moral aynı mı?
    **Sonuç:**

## Henüz düzelmeyenler (tekrar deneme gerekmez)

Hepsi yol haritasında; düzelince burada "tekrar dene" diye yeniden çıkacaklar.

1. Oyun Praven'de başlamıyor; stat/ad ekranı ve yüz editörü yine çıkıyor. Girdiğin ad ve yüz sonra koddakiyle eziliyor.
   **Neden henüz yok:** üç denemede bu iki ekran oyun motorunun kendi adımı çıktı; bir deney daha (A2) gerekiyor.
2. Karakter ekranında (C) ad yine değiştirilebiliyor. **Neden:** 1 ile aynı kök; birlikte çözülecek.
3. **Düzeldi (5. tur):** haritada partiye istediğin simgeyi koymak ve ekran renkleri artık çalışıyor. Konuşma kutusundaki
   yüz hâlâ biraz küçük (sınav kodunun ayarı; sonraki turda büyütülecek).
4. Hesap makinesinin düğmeleri ara sıra takılıyor. **Neden:** henüz bilinmiyor; renkler artık düzeldiği için sonraki turda tek bir denemeyle bakılacak.
5. **Değirmen yok (10.000 altınla da).** **Neden: derleyici hatası, A0'da düzelecek** — değirmen bilgisi köyde oyunun mal
   fiyatlarını tuttuğu yere yazılıyor; orası hiç boş olmadığı için oyun "değirmen zaten var" sanıyor. Para ile ilgisi yok.
6. **Ekran açıkken Esc oyunun duraklatma menüsünü de açıyor.** **Neden:** derleyici hatası değil; oyun motoru Esc'yi bu
   yöntemle yakalasak da kendi menüsünü açıyor. Başka modların çözümüne bakılacak; yoksa "oyunun sınırı" diye yazılacak.
7. **Yoldaşlarla gezilebilen kamp** (senin asıl kamp isteğin). **Neden:** yeni bir sınav; önce tasarlanacak, sonra yazılacak.
8. Kamp menüsünden yeniden dinlenince parti tıkladığın yere birkaç adım yürüyor; ayrıca dinlenme 8 saat dolmadan (yaklaşık
   1 saatte) menüye dönüyor. **Neden:** henüz bilinmiyor; oyunun kendi benzer seçeneği de aynı yöntemi kullanıyor, onunla
   karşılaştırılacak.
9. Ağaç yalnız belli açılardan vuruluyor ve devrilince altı açık görünüyor. **Neden:** seçtiğimiz ağaç modelinin kendisi;
   başka model ya da devrilince oyunun kendi devrik ağacına geçmek denenecek.
10. **Senin iki dil sorun** (4. tur): **"Özellik yalnız belli yerlerde çalışabiliyor mu?"** — Dilin planında var ("şu
    görev sahnesindeyken çalış" diye yazmak), ama derleyiciye henüz girmedi; yol haritasında C durağı. Bugün yalnız kodun
    içinde "hangi sahnedeyim" diye bakılabiliyor (gizlilik yazısı bu turda "düşman yoksa gösterme" ile çözüldü).
    **"Kendi görev sahnemi (ör. zindandan kaçış) kurup kullanabilir miyim?"** — Dilin planında var (yeni görev türü ve yeni
    sahne tanımlamak), derleyiciye henüz girmedi. Girdiğinde ilk sınavı tam senin örneğin olacak: gardiyanlardan
    saklanarak zindandan kaçış.

---

<sub>Ajanlar için: 1.–4. turların sahibince doldurulmuş sayfaları sözcüğü sözcüğüne `docs/arsiv/checkup-2026-11.md` sonunda;
deney gerçekleri `docs/KNOWLEDGE.md` [DENEY 2026-11-29b/c/d/e]. Bu tur (5. tur) → ROADMAP A8 liste: 1 → 20; 2 → 21; 3 → 23;
4 → 22; 5–6 → K-RENK (derleyici oturumu); 7 → 24 + K-SİMGE. "Derleyici düzeltmesi kuruldu" notunu derleyici oturumu ekler;
not yoksa 5–7 atlanır. Henüz düzelmeyenler: 1–2 → A2/A8.7; 3 → K-RENK/K-SİMGE; 4 → A8.6; 5 → K3 (A0); 6 → A8 "Esc = motor
davranışı"; 7–8 → A8 "Sınav istekleri" ve "Kamp dinlenmesi 8 saat"; 9 → A8 ağaç; 10 → A8 "Sahibinin dil soruları" (C, §12.1).
4. turda geçenler (tekrar sorulmuyor): HUD "Chapter I" görünüyor ve kayboluyor, gizlilik yazısı savaşta, vuruş hasarı,
ağaç devrilme, satır bölme, kamp sayacı. Biçim: numaralı başlık (ne ve hangi tuş) · "Önceki bildirimin" alıntısı · "Ne
değişti" · "Beklenen:" alt maddeler · boş "**Sonuç:**" satırları. **Yalnız tuş ve ekranda görüneni yaz; ajan terimi kullanma;
deneme mümkünse tek adım.** Yeni hata biçimi: belirti · nasıl tekrarlanır · tahmin · önem.<br>
**Sınıflama (KARARNAMELER "Oyun bulgusu önce sınıflanır"; kanıt ROADMAP A2–A5, A8):** 1.–3. tur önceki sayfada (arşiv).
4. tur: sinematikte HUD/koşma [mikro] · gizlilik sırası ve şehirde gösterme [mikro] · "özellik belli yerde" [makro: C, planlı] ·
"kendi görev sahnem" [makro: §12.1 `new mission_template`/`new scene`, planlı] · eksi can [mikro] · portre küçük [mikro] ·
dinlenme erken dönüyor [belirsiz].</sub>
