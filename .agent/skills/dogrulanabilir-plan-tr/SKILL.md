---
name: dogrulanabilir-plan-tr
description: Belirsiz bir özellik veya görev isteğini ölçülebilir kabul ölçütlerine ve her ölçüte karşılık gelen bir doğrulama komutuna çevirmek için kullan.
---

# Doğrulanabilir Plan

Plan maddesi, iş bitince nasıl sınanacağını söylemiyorsa yapılmış sayılamaz. Bu beceri isteği kısa kabul ölçütlerine böler; her ölçüt tek gözlenebilir davranışı ve onu kanıtlayacak komutu taşır. Amaç uzun tarif değil, tartışmasız kapanış çizgisidir.

## Kaynak ve uyarlama

Kaynak: `zeroshot` plan becerisi (`plugins/zeroshot-claude/skills/zeroshot-plan/SKILL.md`), MIT lisanslı. Bu metin o fikrin Türkçe ve kısa uyarlamasıdır; ölçüt biçimi korunmuş, anlatım ve kurallar bu paket için özgün yazılmıştır.

## Ne zaman kullanılır

- Yeni bir özellik, görev paketi ya da düzeltme tarifi yazılırken.
- "Oldu mu?" sorusu öznel tartışmaya dönüyorsa.
- İş başlamadan önce kabul çizgisini sabitlemek istendiğinde.
- Keşif görüşmesinde çıkan ölçütler iş maddelerine inecekken.

## Ölçüt yazma akışı

1. İsteği tek davranışı olan parçalara böl; bir maddede birden çok davranış yazma.
2. Her parçayı tek satırda kur: `WHEN <koşul> THE SYSTEM SHALL <gözlenebilir davranış>.`
3. Sınır ve hata durumunda ne olacağını ayrı ölçüt olarak yaz.
4. Her ölçütün altına kanıtı ekle: otomatikse `Check: <komut>`, elle bakılacaksa `Check (manual): <gözlenecek şey>`.
5. Ölçütleri iş ölçeğiyle orantılı tut: küçük işte bir-üç ölçüt yeter; iş büyüyorsa önce işi böl.

## Kontrol listesi

- Ölçütü okuyan iki kişi de aynı sonucu verir mi?
- Komut gerçekten davranışı ölçüyor mu, yoksa girilen her durumda doğru mu dönüyor?
- Sınır durumları (boş, dolu, hata, yetkisiz) ölçütlerde var mı?
- Ölçüt, istenen sonucu mu yoksa aracın iç düzenini mi anlatıyor?
- Komutu olmayan ölçüt kaldıysa, elle bakma maddesi açıkça ayrılmış mı?

## İlişkili beceriler ve sınır

Bu beceri planı kurar; işin gerçekten bittiğini `kanitli-tamamlama-tr` kanıtlar. Yeni proje keşfi ve son biçim sözleşmesi bu becerinin yerine `cv-init` işidir; burada yalnız istenen davranış ölçüte çevrilir. Oturum değişirken ölçütler `oturum-devri-tr` belgesine taşınır.

<!-- claudevolution 3.0.7 -->
