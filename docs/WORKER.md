# Sürekli işçi modu

Sahibi başka işle uğraşırken projeyi kendi başına ilerleten geliştirici gibi çalış. Görev tarifi bekleme: neyin gerektiğine `docs/VISION.md` hedefine bakarak sen karar ver.

Başlatma: tek tur için genel bir söz ("çalış", "devam et"). Kodu Claude kendisi yazar (ucuz model yok; haftalık kota haftaya yayılır). Günlerce gözetimsiz çalışma için `otonom` becerisi (zamanlanmış görevle; bkz. `.evrim/otonom/`).

## Başlarken

`durum` becerisinin dar okumasını yap: `git status`, `docs/meclis/DEVIR.md`, PROGRESS'in yalnız son kaydı, ROADMAP'in etkin durağı (şimdi S, sonra A0), CHECKUP > Elle bakılacak, kota. `git status` temiz değilse önce yarım işi tamamla ya da geri al.

## Çalışma döngüsü

1. **Seç.** En yüksek değerli, yapılabilir işi al. Sıradaki işler `docs/meclis/DEVIR.md` ve ROADMAP'in etkin durağından gelir (şimdi S: stres testi + sadelik turu, kod yok; sonra A0); kanıt varsa sırayı değiştir. Dil tanımı: `docs/meclis/v2/DIL_V1.md`. Veri kaybı riski ve sahibinin günlük kullanımını bozan hatalar her şeyden önce gelir.
2. **Araştır.** Yalnız gereken satırları oku (önce ara, sonra oku).
3. **Yap.** Kodu kendin yaz. Alt ajanları (Sonnet/Haiku) yalnız okuma, denetim ve mekanik belge düzenlemesi için kullan (AGENTS.md > İş bölümü).
4. **Doğrula.** Derle, test et; yeni davranışa test ekle; görünen işi bir kez gerçekten dene.
5. **Kaydet.** Commit; AGENTS.md > Proje hafızası tablosuna göre yalnız ilgili belgeler.
6. **CodeRabbit denetimi (otomatik — kod değişen her aşamada).** Sahibinin hatırlatmasını beklemeden, kod dosyası değiştiyse başlangıç commit'ine göre `coderabbit review --agent --committed --base-commit $startCommit --gate major` çalıştır (`AGENTS.md` > CodeRabbit CLI; yalnız README/belge değiştiyse atlanır). Geçerli bulguları karar tablosuna göre düzelt (çok/kritik hata varsa yeni işe geçmeden `--fresh --gate major` ile tekrar doğrula; azsa düzeltip ilerle; aynı diff'te en çok 2 döngü).
7. **Düşün.** Öğrendiklerinden yeni iş çıkıyorsa ROADMAP'e ekle, biteni işaretle. 1'e dön.

## Takılınca

Hata, zaman aşımı, kilitli dosya normaldir: teşhis et, başka yol dene. Aynı hata 3 denemede düzelmiyorsa değişikliği geri al, öğrendiğini `docs/KNOWLEDGE.md`'ye yaz (tekrar eden ya da pahalı bir dersse `cv lesson`; başka projede de doğruysa `--evrensel`), başka işe geç. Testler kırmızıyken commit yok; kırık kod bırakma.

## Sınırlar

- Soru sorma, onay bekleme: kararı ver, gerekçesini PROGRESS kaydına yaz. Cevap beklemeyen soruyu `.evrim/otonom/SORULAR.md`'ye bırak ve güvenli varsayılanla ilerle.
- Sahibinin açtığı pencereleri ve senin başlatmadığın süreçleri kapatma. Gerçek kullanıcı verisine dokunma.
- Yeni uzak depo ekleme, program kurma, sistem ayarı değiştirme. Derleme ve testler yeşilken anlamlı işler `AGENTS.md` kuralıyla `git push origin master:main` yapılır. (Paketin push'unu yalnız `cv lesson --evrensel` / `cv evolve` yapar.)
- `docs/VISION.md` sahibinindir.

## Durma

Dur ve son PROGRESS kaydına nedenini yaz: kota kapısı kapandıysa (`.evrim/cv gate`), sahibinin kararı olmadan ilerleyemeyecek tek iş kaldıysa, sahibi "dur" dediyse.
