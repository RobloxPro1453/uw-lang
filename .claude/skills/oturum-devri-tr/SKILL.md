---
name: oturum-devri-tr
description: Bağlam dolarken, kota eşiğine yaklaşırken ya da oturum/platform değiştirirken işi bağlam kaybı olmadan devretmek için kullan.
---

# Oturum Devri

Uzun iş tek oturuma sığmayabilir. Devir belgesi durum özeti değildir; yeni oturumun ilk işi bulup aynen uygulayacağı teslim tutanağıdır. Belge kanıt taşır, yarım işi yarım diye yazar ve tek somut kapanış cümlesiyle biter.

## Kaynak ve uyarlama

Kaynak: `metaswarm` devir becerisi (`skills/handoff/SKILL.md`), MIT lisanslı. Bu metin o fikrin Türkçe ve kısa uyarlamasıdır; bölüm düzeni korunmuş, anlatım ve kurallar bu paket için özgün yazılmıştır.

## Ne zaman kullanılır

- Bağlam penceresi dolarken ya da sıkıştırma yaklaşırken.
- Kota uyarısı işi bölecek eşiğe geldiğinde.
- Oturum, platform ya da model değişecekken.
- İşe uzun bir ara verilecekse ve kaldığı yerden başlanacaksa.

## Devir akışı

1. Durumu kanıtla topla: son doğrulama çıktısı, değişen dosyalar, dal ve kesinleşmemiş işler.
2. Belgeyi aşağıdaki bölümlerle yaz; bölümsüz kısa özet devir sayılmaz.
3. Yarım işi yarım diye, takıldığın noktayı açıkça yaz; yapılmamış maddeyi yapılmış gösterme.
4. Kapanışa tek eylem cümlesi koy: önce hangi dosyayı okuyup hangi somut işi yapacağı.
5. Belgeyi iş büyüklüğüne göre kısalt; boş bölümü tek satırla geç.

## Belge bölümleri

- Başlık ve tarih
- Şu anki durum
- Bitenler, kanıtlarıyla
- Yarım kalanlar ve takılınan nokta
- Verilen kararlar ve gerekçeleri
- Açık sorular
- Dokunulması yasak yollar ve kurallar
- Son doğrulama: komut ve sonucu
- Sıradaki tek iş
- Riskler ve dikkat edilecekler

## Kurallar

- Belgeye gizli bilgi, anahtar ya da kişisel yol yazma.
- Yeni oturum devir belgesini ilk iş olarak okur ve kapanış cümlesini aynen uygular.
- Belge ile kod çelişirse kodu kanıt say ve belgeyi düzelt.
- Sahibe özet vermek devrin yerine geçmez; `durum` becerisi yalnız okuma içindir.

## İlişkili beceriler

Kabul ölçütleri `dogrulanabilir-plan-tr` becerisinden taşınır; kapanış iddiası `kanitli-tamamlama-tr` kanıtı olmadan yazılmaz. Devir belgesi bu iki becerinin ürettiği ölçütü ve kanıtı yeni oturuma aynen devreder.

<!-- claudevolution 3.0.7 -->
