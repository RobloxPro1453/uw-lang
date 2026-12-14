---
name: kanitli-tamamlama-tr
description: Bir işi bitti, geçti ya da düzeltildi diye duyurmadan önce taze kanıtı koşup okumak için kullan.
---

# Kanıtlı Tamamlama

"Bitti" bir iddiadır, kanıt değildir. Eski çıktı, önceki koşunun başarısı ya da yarıda kesilmiş bir deneme bu işi kanıtlamaz. Bu beceri, kapanış iddiasından önce doğrulama komutunun taze koşulup çıktısının okunmasını ister.

## Kaynak ve uyarlama

Kaynak: `superpowers` tamamlama becerisi (`skills/verification-before-completion/SKILL.md`), MIT lisanslı. Bu metin o fikrin Türkçe ve kısa uyarlamasıdır; kanıt sırası korunmuş, anlatım ve kurallar bu paket için özgün yazılmıştır.

## Ne zaman kullanılır

- Görev, paket ya da düzeltme bitti diye duyurulurken.
- Commit ya da birleştirme öncesi.
- Başka bir ajan "başarılı" raporladığında doğrularken.
- Testlerin geçtiği söylenirken.

## Kanıt akışı

1. İddiayı tek cümleyle yaz: neyin değiştiğini ve hangi davranışın beklendiğini.
2. İddiayı kanıtlayacak komutu belirle; plan aşamasında yazılmış `Check:` satırını kullan.
3. Komutu şimdi, bu değişiklik üzerinde taze çalıştır.
4. Çıktının tamamını ve çıkış durumunu oku; hata ve uyarıları gizleme.
5. Çıktı iddiayı desteklemiyorsa "bitti" deme; kısmen ya da henüz değil de, eksiği söyle.

## Kontrol listesi

- Koşu bu değişiklikten sonra mı yapıldı?
- Çıktı gerçekten davranışı ölçüyor mu?
- Dokunulmayan akışlarda yeni kırık var mı?
- Komut yoksa elle gözlemi ve sınırını açıkça belirttin mi?
- Kanıtlayamadığın kısmı "test edilmedi" diye yazdın mı?

## İlişkili beceriler ve sınır

Ölçütler `dogrulanabilir-plan-tr` becerisinden gelir; kanıt sunulmadan kapanış yapılmaz. Şerit işlerinde bağımsız doğrulama komutu bu kontrolün yerine geçmez, onu tamamlar. Arayüz işinde görsel kanıt ve inceleme için `ui-design-review-tr` kullanılır.

<!-- claudevolution 3.0.7 -->
