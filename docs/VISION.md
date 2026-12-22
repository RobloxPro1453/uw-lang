# Vizyon

Bu belge sahibine aittir. Ajanlar hedefi değiştirmez; öneriyi `docs/ROADMAP.md`'ye yazar.

## Hedef

universal_warband bir mod değil, **Mount & Blade: Warband için bir programlama dili ve derleyicisi (SDK)**. Warband exe'si motor sayılır; oyunun bütün mantığı Python benzeri, İngilizce anahtar kelimeli sade bir dilde (`.uw` dosyaları) yazılır. Derleyici bunu Module System 1.171'in `module_*.py` dosyalarına çevirir, kitin kendi build'i oyunun `.txt` dosyalarını üretir. Dildeki tek satır gerektiği kadar Native dosyasına dokunur (menü, script, mission template, sabit, presentation…). İlk hedef tarz: Light & Darkness ölçeğinde, hikâye ağırlıklı RPG modlarını hızlı ve az hatayla yazabilmek. Başarılırsa derleyici açık kaynak paylaşılacak.

## Sahibinin kararları

- 2026-11-15 (süzüldü): Oyun deneyleri **tek tek**: her deneyden sonra sahibi bakar; hata bulmak kolaylaşır.
- 2026-11-15 (süzüldü): **Döngü (`/loop`) açıkken hiç soru yok**, tam gözetimsiz; sahibi gece döngüyü başlatıp uyur. Rapor sahibinin anlayacağı dille: ne yapıldı; kritik hata ya da karar varsa açıkça yazılır ama iş beklemez (güvenli varsayılanla sürer). Döngü dışı oturumda önemli şeyler sorulabilir.
- 2026-11-15 (süzüldü): Kodu Claude yazar (2026-11-28 sahibi: DeepSeek yok, haftalık kota haftaya yayılır).
- 2026-11-15 (süzüldü): Kendi modunu yazmaya başlamak için acele yok; önce sistem ve mimari tam otursun.
- 2026-11-15 (süzüldü): Sprint sınavındaki "bar" = oyuncuyu kontrol ettiğin sahnelerde (savaş, şehirde gezme) ekranda duran stamina barı (görev içi HUD).
- 2026-11-15 (süzüldü): **UW ad uydurmaz.** Sahibi Claude'un `tavernkeeper.greeting` örneğini yakaladı: "tahmin ettin". Native'deki bir şeye (özellikle adsız diyaloglara) işaret etmek için bulma araçları gerekir: tablo, metinle arama, oyunda kimliği gösteren hata ayıklama derlemesi, editör yardımı. Bkz. `docs/bilgi/diyaloglar-ve-ceviri.md`.
- 2026-11-15 (süzüldü): Native adlarına okunaklı karşılık (town_6 = Praven): sahibinin fikri her ikisinin de görünmesi; VS Code tamamlamasında `town_` yazınca yanında adları. Kodda kanonik ad + editörde görünen ad yönünde; ayrıntı meclisin.
- 2026-11-15 (süzüldü): Hata mesajları **tamamen İngilizce** olabilir (önceki "önce Türkçe" kararının yerine; katalog yapısı Türkçeyi sonra eklemeye açık kalır). Belgeler/öğreticiler için önce-Türkçe kararı değişmedi.
- 2026-11-15 (süzüldü): Native haritası/gezgini gibi deneyimi çok artırmayan araçlar çekirdekten sonraya; önce çalışan çekirdek ve mimari.
- 2026-11-15 (süzüldü): Native değiştiyse (override ettiğin şey farklılaştıysa) derleme **durur**; katılık önemli (derle + oyuna gir = dakikalar).
- 2026-11-15 (süzüldü): Bir mekanik = bir klasör; parçaları (UI, kurallar…) ayrı dosyalarda.
- 2026-11-15 (süzüldü): **İlk mekanik sınavı: sprint** (tuşa bağlı eylem + stamina + menü/arayüz öğesi). Tuş önerisi Ctrl; çakışma kontrol edilecek.
- 2026-11-15 (süzüldü): Oyun içi hata ayıklama menüsü F12 (çakışmıyorsa).
- 2026-11-15 (süzüldü): Yedek yerel git; ilk çalışan sürüm GitHub'a konacak.
- 2026-11-15 (süzüldü): `override dialog tavernkeeper at start` örneğinde sahibi "start"ı "oyunun başı" sandı; Module System'de "konuşmanın açıldığı an" demek. → UW Module System terimlerini **sızdırmaz**, kendi açık adlarını kullanır (ör. `greeting`).
- 2026-11-15 (süzüldü): `uw new` her şeyi kendi bağlar: mod adını sorar, Warband'ın yerini bulur, `Modules/` altına Native'in kopyasını mod adıyla koyar, çıktı yolunu ayara yazar, Python 2.7'yi bulur (çoğu kişide PATH'te Python 3 var; 2.7 PATH'e eklenmemiş olabilir — ona güvenmeden arar).
- 2026-11-15 (süzüldü): `uw explain` kısa ve iyi anlatan olsun; uzun çıktı yorar (ayrıntı isteğe bağlı).
- 2026-11-15 (süzüldü): Native'in resmî Türkçe çevirisi kullanılsın (Warband'da var, doğrulandı).
- 2026-11-15 (süzüldü): `uw build` sonunda ne değişti özeti (menü/diyalog/eşya sayıları).
- 2026-11-15 (süzüldü): Bir `override`'ı geri almak = satırı silmek; ek onay gerekmez.
- 2026-11-15 (süzüldü): Oyun deneylerinde sahibi adım adım listeyle bakar, ekran görüntüsü atar.
- 2026-11-15 (süzüldü): Ad "UW / universal_warband" kalıyor (en son yeniden düşünülebilir).
- 2026-11-15 (süzüldü): Meclisin "Native + fark" kararı onaylandı ("aşırı iş yüküne gerek yok").
- 2026-11-15 (süzüldü): Taban tek seçenek değil, genişletilebilir **ön ayar listesi** (Native, Native haritası içi boş, düz zemin, ileride özel harita…); her biri deneyle kanıtlanınca açılır.
- 2026-11-15 (süzüldü): Harita üretimi **yükseklik haritası + arazi boyama** ile; deniz, göl, nehir, dağ, kayalık, orman ayırt edilebilmeli. Görseli sahibi çizer ya da Claude betikle üretir; 3B modelleme gerekmez.
- 2026-11-15 (süzüldü): Sahibinin prolog deneyiminden kalan tek iz: "game_start'taki soruları ve merchant_quest gibi bir şeyi sildim, bir şekilde çalıştı ama neden çalıştığını bilmiyorum." → Gerçek ihtiyaç: bir şeyi kapatınca **neyin etkileneceğini önceden görmek** (`uw explain` + etki raporu).
- 2026-11-15 (süzüldü): Native'de bir şeyi değiştirmek için `override` sözcüğü doğal geliyor ("burada bir şey var, kullanmıyoruz, üzerine yaz"). Süslü parantezle kapsam fikri sahibinin önerisi; nihai sözdizimi kararı meclisin.
- 2026-11-15 (süzüldü): Örnek hata mesajı biçimi (kod, dosya:satır, işaret, "şunu mu demek istedin") anlaşılır bulundu.
- 2026-11-15 (süzüldü): Derleme elle (`uw build`); hata **hem VS Code'da hem terminalde** görünür.
- 2026-11-15 (süzüldü): Derleyiciyi Claude yazar (2026-11-28 sahibi: DeepSeek yok, haftalık kota haftaya yayılır). Modu yazarken kullanılacak LLM'ler: Claude, Antigravity, ChatGPT; LLM dostu olma ölçüsü **Antigravity ile** sınanır.
- 2026-11-15 (süzüldü): Paket paylaşımı (bir moddaki mekaniği diğerinde kullanmak) kesinlikle isteniyor; sahibinin fikri `extern "stealth"` gibi bir satır. Biçim meclisin.
- 2026-11-15 (süzüldü): Sinematik sırasında kayıt yok; yarıda kalan sinematik baştan oynar (varsayılan; modcu değiştirebilir).
- 2026-11-15: Bilgi tabanının biçimine Claude karar verir (sahibi Obsidian'ı yalnız Markdown okuyucu olarak kullanıyor).
- 2026-11-15 (meclis sonrası): **UW'nin belli bir amacı yok, evrensel derleyicidir.** "Prolog silici, sprint ekleyici gibi built-in fonksiyonlar yapmıyoruz; istenen her mod yapılabilmeli." Praven/prolog/sprint örnekleri sahibinin farazi hikâyesinden gelen **kabul testleridir**, dilin özelliği değil. Native'den bir şeyi çıkarmak/değiştirmek genel mekanizmayla (herhangi bir Native girdisini `override`/`disable`) yapılır; "modlamak sistemi istediğin gibi bükmektir".
- 2026-11-15: **Öncelik mimaridir:** bütün iş yükü mimariyi doğru ve kapsamlı kurmaya gider. Kurulum kolaylığı (ör. Python 2.7'yi `uw`'nin kurması), topluluk ve paylaşım işleri en sona.
- 2026-11-15: **Oyunda bakmak** küçük şeyler için doğrulama sayılır ama nihai doğrulama değildir (küçük sessiz hata oyunda görünmez); asıl güvence otomatik testler.
- 2026-11-15: İlk sürüm yalnız `base: native`; `base: empty` deneyle kanıtlanınca sonra.
- 2026-11-15: **Kümülatif bilgi tabanı:** her rapor, araştırma ve muhakemeden bilgi "sökülür": bir milyon şeyin yüz binini al, onun da en önemli on binini; bu süzme binlerce kez tekrarlanınca süzülmüş, elenmiş, uygulamaya hazır bilgi birikir. Dış raporlar (Manus, Perplexity…) otorite değil, ham maddedir; onlara cevap yazılmaz, onlardan öğrenilir.

- 2026-11-15: **Kimlikler (adlar) yalnız ASCII İngilizce** (`village_square`, `farewell_father`); Türkçe karakterli ad yasak, derleyici hata verir — sessiz çeviri riskli (sahibinin düzeltmesi; Claude'un "Türkçe ad + otomatik çeviri" önerisi reddedildi). Oyunda görünen metinler ve yorumlar her dilde olabilir.
- 2026-11-15: **Derleyici katı:** "geç geç" yok. Şüpheli her şey derlemeyi durdurur (Rust gibi); oyunda fark edilen hata en pahalı hatadır (Warband açılışı ~1 dk). Katılık Module System'i bozmamanın da güvencesi.
- 2026-11-15: **İlk "oh be" ölçüsü:** Native'in karakter yaratma ekranlarını (geçmiş soruları, yüz editörü, şehir seçimi) ve prolog'u (Praven tüccarı görevi) kaldırıp kendi sorularını/hikâyesini koymak ve doğrudan haritada başlamak — sahibi bunun için 2 hafta uğraştı; UW ile **5 dakikada** yapılabilmeli. Faz 1'in kabulüne eklendi.
- 2026-11-15: UW ile birlikte "aç, çalıştır, kodu oku" tarzı çalışan örnek modlar gelecek.
- 2026-11-15: Sahneyi doğrudan test etmek (`uw run --scene …`: oyun açılınca karakter yaratmadan doğrudan o sahne) işe yarar.
- 2026-11-15: Geri alma güvencesi: her derlemede otomatik kayıt noktası, "dünkü haline dön", farkları görme — **yerel git üstüne kurulur**, sıfırdan sürüm algoritması yazılmaz.
- 2026-11-15: Editör: şimdilik VS Code + sözdizimi desteği yeter; kendi editör/Studio çok sonra, ayrı proje sayılır.
- 2026-11-15: Modun çok dilli olması: aşırı iş yükü getirmeyecekse olsun.
- 2026-11-15: **Birincil kullanıcı sahibinin kendisi:** programlama bilen (assembly'yi bile kendi öğrenmiş) ama Module System'i 12 farklı LLM'le bile öğrenememiş biri. UW programcıya tanıdık gelmeli, Module System kavramlarını tamamen gizlemeli. Paylaşım ikincil; topluluk için sahibinden taviz verilmez (önce Türkçe).
- 2026-11-15: Hata ayıklama iki yoldan: (1) **LLM'e yapıştırılabilir log** — modcu logu bir LLM'e verince sorun hemen çözülebilmeli; (2) **oyun içi hata ayıklama menüsü** — kayan buton, yanlış tıklama gibi şeyleri gözle görüp düzeltmek için.
- 2026-11-15: **Akış şeması (sahibinin fikri, `uw browse`'u görünce):** "kim kimi kullanıyor" verisinden (ör. `jump_to_menu`) olay örgüsü ağacı / şema diyagramı çıkarılsın: Native'de bir şey nereden nereye gidiyor (menü → menü, diyalog → diyalog, script → script) görülsün. Mod yapılınca aynı şema modun kendisi için de çıksın: "ne oluyor" gözle görülsün. Aynı veri Claude'un da kaynağı: karar vermeden önce kontrol etmek için kullanılır.
- 2026-11-15: praven_start (karakter yaratma Native, prolog yok, Praven'de başla) sahibi tarafından oyunda doğrulandı. "Oh be" ölçüsünün tamamı (karakter yaratma ekranlarını da kendi sorularıyla değiştirmek) henüz yok; o sıradaki adım.
- 2026-11-15: **Sahibinin en büyük derdi (praven_start'tan sonra):** "`start_phase_2`'yi nereden bileceğim, bozulmayacağını nasıl anlayacağım?" Native'in kimliğini bulmak ve etkisini bilmek sahibinin işi değil, aracın işidir. Çözüm üçlüsü (ROADMAP): oyunda kimlik gösteren hata ayıklama derlemesi (gör → yaz), derlemede etki raporu (neyi değiştirirsen ne ulaşılamaz kalır), akış şeması (bütünü gör).
- 2026-11-15: Paket ekosistemi (başkasının mekaniğini tek satırla eklemek) güzel olur ama öncelik sahibinin kendi kullanımı.
- 2026-11-15: Model/doku/ses tarafında sahibinin deneyimi yok; varlık eklemek de UW'nin kolaylaştıracağı iş (dosyayı koy, gerisini UW halletsin).
- 2026-11-15: Derleme hızı ortalama olsun; ileride "TurboUW" optimizasyonu olabilir. Modülerlik bunun için de önemli.
- 2026-11-15: Sahibi video/gösterimle öğreniyor; belge-sözlük okuyarak dil öğrenmek ona göre imkânsız. UW'nin öğretimi gösterimli öğreticilerle olmalı.
- 2026-11-15: Var olan bir modun Module System kaynağını UW'ye almak şimdilik gereksiz.
- 2026-11-15: **Evrensellik:** Module System'de yapılabilen her şey UW'de de yapılabilmeli, daha kolay (Counter-Strike modu bile). Hikâye dallanması, tetikleme biçimi, mekanik tasarımı gibi şeylerde UW karar vermez; modcuya her yolu açık bırakır.
- 2026-11-15: Tetikleme her koşulda çalışmalı: haritada bir yere yaklaşınca rastgele olay, biriyle konuşunca, bir yere girince… hepsi.
- 2026-11-15: Kod + GUI hibrit: isteyen kodla, isteyen GUI ile; GUI'de yapılan koda dönüşür.
- 2026-11-15: Eski kayıt dosyası uyumu ilk öncelik değil.
- 2026-11-14: **UW bir çerçevedir (framework), hazır mekanik paketi değil.** Hedef "sprint fonksiyonu" vermek değil, sprinti (ve gizliliği, tuzağı, VN diyaloğu, sinematiği, at yarışını, kamp kurmayı…) modcunun kendi tasarımıyla kolayca yazabileceği altyapıyı vermek. Tasarımı modcu yapar; UW mümkün ve kolay kılar.
- 2026-11-14: Haritalar: `base: empty` ve `base: native` seçilebilir; sahibinin kendi tercihi **tamamen boş**, farklı/yeni haritalarla mod yapmak. Harita eklemek kolay olmalı (sahibi bunda çok çile çekti).
- 2026-11-14: **Pilot mod (çerçevenin sınavı):** Sahibinin kendi lineer hikâyeli modu. Kaba akış: köyde oduncu genç, avcı baba → kraliyet muhafızları asker toplar, babayla duygusal veda → eğitim, savaş; düşman bir genci öldürmeyip bırakır → dönüşte köy yağmalanmış, babayı o bıraktığı kişi öldürmüş → iz sürme yolculuğu, yoldaşlar, **yerel maceralar** (asıl mekanikler burada: gizlilik/saklanma, ağaç kesme, kamp kurma, bina yapma…). Her faz, bu modun bir sahnesini UW ile yazılabilir kılmalı; sahnenin kendisini ve tasarımını sahibi yazar.
- 2026-11-14: Referans görüntüler (L&D): sahne sürerken üstte konuşan portresi + metin kutusu + ▼, altta cevap; HUD'da enerji barı, "Exposed" gizlilik göstergesi; ateşli sinematikler; kullanılabilir mancınık. Bunlar çekirdek ilkellerin yeterlilik ölçüsüdür (bkz. ARCHITECTURE "Çerçeve").
- 2026-11-14: Ana odak: **eksantrik mekanikler** (gizlilik, sprint, özel vuruş, yoldaş güçleri, yeni UI) ve **lineer hikâye** (bölümler, sinematik, VN tarzı estetik diyalog) eklemeyi kolaylaştırmak. Referans his: Light & Darkness: Heroes of Calradia (saf Module System ile yapıldı → bizim derleyiciyle de yapılabilir). İçerik kopyalanmaz.
- 2026-11-14: İki taban seçeneği: `base: native` (Native expansion yapanlar için) ve `base: empty` (boş dünya, sadece motor).
- 2026-11-14: Sahibinin en büyük acısı: her şey dağınık ve anlaşılmaz (prolog'u kaldırmak, bir kılıç eklemek bile cehennem). Ölçü: bir şeyi eklemek/çıkarmak tek dosya ya da tek satır olmalı.
- 2026-11-14: Hata mesajları ve belgeler iki dilli; **önce Türkçe**, sonra İngilizce.
- 2026-11-14: Sağlamlık hızdan önce gelir, ama kaplumbağa olmadan. Kod tabanı büyüyünce kontrol kaybolmasın: parçalı (modüler) mimari, her parça tek başına okunur ve test edilir.
- 2026-11-14: Derleyici dili **Rust** (sahibinin önerisi, Claude onayladı; gerekçe KARARNAMELER'de).
- 2026-11-14: İleride araçlar: eşya yöneticisi, harita editörü/yerleştirici, kod editörü (tamamlama, şablon). Çekirdekten sonra.
- 2026-11-14: Bu hafta kod yok: tasarım ve beyin fırtınası haftası (haftalık kota dolu). Kodlama sonraki hafta.
- 2026-11-14: Dil ve dosya uzantısı: **UW**, uzantı `.uw`, komut `uw` (karar Claude'a bırakıldı; neden: kısa, proje adıyla aynı, başka modlama aracıyla çakışmıyor).
- 2026-11-14: Hedef motor: düz **Warband 1.174**; WSE2 çekirdekte yok, ileride isteğe bağlı "hedef profili" olarak eklenebilecek şekilde açık bırakılır (karar Claude'a bırakıldı; neden: oyuncu ek kurulum yapmadan çalıştırır, L&D'nin kendisi WSE'siz yapıldı, yani hedef tarz için yetiyor).
- 2026-11-14: "Tekerleği yeniden icat etme": MIT/Apache/BSD/ISC lisanslı hazır kod ya da kütüphane varsa doğrudan kullanılır/kopyalanır (lisans notu korunarak); sıfırdan yeniden yazılmaz.
- 2026-11-14: Anahtar kelimeler İngilizce (evrensel olsun diye); isimler ve yorumlar her dilde yazılabilir.
- 2026-11-14: Yalnız tek oyunculu. Multiplayer kapsam dışı (isteyen ileride fork'lar).
- 2026-11-14: Paylaşım: başarılırsa açık kaynak (`licensePolicy: open-source`).
- 2026-11-14: Oyunu açıp elle denemek iş akışının parçası değil; doğrulama derleme + kitin build'inin hatasız geçmesi + üretilen dosyaların otomatik kontrolüdür. `export_dir` = Steam'deki `Modules/universalwarband/` (yalnız test derlemesi için).
- 2026-11-14: Kodu Claude yazar (2026-11-28 sahibi: DeepSeek yok, haftalık kota haftaya yayılır). Proje ücretli servise bağımlı olmaz, derleyici yerelde bedava çalışır.
- 2026-11-14: Sahibi teknik ayrıntı beklemiyor; yolu Claude seçer ve sonucu sade anlatır.
- 2026-11-15 (süzüldü, büyük meclis bekliyor): **Yön 2.** Sahibi: "Native'e yama işleri zorlaştırıyor; kendi oyunumu yazmak istiyorum." İstenen sonuç: (1) `uw new` Native'in tamamını klasörlere ayrılmış okunaklı UW dosyalarına çevrilmiş bir proje iskeleti olarak verir (ya da boş başlar); istemediğini siler, istediğini o dosyada değiştirir; zincir Module System → UW → Module System; zorunlu / isteğe bağlı ayrımı. (2) Dil alt seviye Native işlemlerinden kurtulur: okunaklı, yüksek seviyeli DSL (`party_relocate_near_party`, `change_screen_map`, `"@metin"` kullanıcıya gösterilmez; ham işlem kaçış kapısı olarak kalır). (3) Dünya: harita içe aktarma, yerleşimler kodla, bölgeler (poligon) hem yoğunluk hem olay tetiği. (4) Belgeler ve şablonlar iyi olmalı. Muhakeme ve fazlar: `docs/arsiv/meclis-yon1-yon2/yon-2-proje-modeli.md`; meclis soruları `docs/arsiv/MECLIS_GUNDEMI.md` > BÜYÜK MECLİS — Yön 2.
- 2026-11-16 (sahibi, oyun deneyinden sonra, "önemli, not et"): **Sonsuz ihtimal: modcu her şeyi kendisi tanımlar.** Ölçü sıfırdan başlayan modcudur: boş tabana şehir koyar, kendi kurduğu krallığa bağlar, kültürünü ve lordunu kendisi seçer. Yeni karakter ekler (lord, leydi, yoldaş…): adı, yüzü, statları/becerileri, envanteri ve teçhizatı, krallığı, nerede dolaştığı ve nerede bulunabildiği (meyhane vb.), kimi sevip sevmediği ve daha fazlası. Her karar ya modcunun elindedir ya da açıkça `auto` = "Warband'ın kendi AI'ı/düzeni yapsın" (ör. krallığa lordları kendisi tanımlar, bir şehre `auto` der). "Bilgi kusan" (ham, açıklamasız alan döken) bir şey olmayacak; Native'in gizli adımları (ör. oyun başında şehir → krallık, sonra şehir → lord) modcuya tek bir anlamlı satır olarak görünür. `owner` ancak bu modelin ilk parçasıdır.

## Bitiş çizgisi (Faz 1: çekirdeğin kanıtı)

Bu, döngünün ilk sözleşmesidir (`finalForm`). Sonraki fazlar için sözleşme sahibinin onayıyla yenilenir.

- [ ] `uw build examples/praven_start` tek komutla (derleyici Rust, `cargo test --workspace` yeşil) `.uw` → `module_*.py` → kit build → `.txt` zincirini çalıştırıyor, hata yok.
- [ ] Örnek modda karakter yaratma iki biçimde de tanımlanabiliyor: oyuncuya soru sorarak (A) ve statları doğrudan koyarak (B).
- [ ] `on game.start: player.spawn_at(near(praven, 3))` üretilen `scripts.txt`'de ana partiyi Praven yakınına taşıyor (test betiği doğruluyor).
- [ ] `base: native` üzerinde: Native karakter yaratma zinciri ve prolog kaldırılıp kendi soruları konuyor, oyuncu doğrudan haritada başlıyor — örnek `.uw` dosyası kısa ve okunur ("5 dakika" ölçüsü). Bu, genel `override`/`disable` mekanizmasıyla yapılır; prologa özel komut yok (sahibi, 2026-11-15).
- [ ] Yanlış yazılan bir isimde derleyici satır numarası ve "şunu mu demek istedin?" önerisiyle duruyor.
- [ ] Aynı olay (`on game.start`) birden çok dosyada yazılınca bağlayıcı hepsini doğru sırayla birleştiriyor.

## His ve kalite ölçüsü

- Sahibi örnek `.uw` dosyasını okuyunca ne yaptığını Module System bilmeden anlıyor.
- Aynı işi Module System'de elle yazmaya göre en az ~5 kat daha kısa.
- Sahibi pilot modunun bir sahnesini (ör. babayla veda: diyalog + kamera + bekleme) tek dosyada, belgeye bakarak kendisi yazabiliyor.
- Üretilen `module_*.py` okunabilir; elle açıp bakan modcu ne olduğunu anlar.

## Değişmezler

- Kitin `process_*.py` dosyalarına dokunulmaz; derleyici yalnız `module_*.py` üretir.
- "Hardwired" kayıtların sırası asla bozulmaz.
- Derleyicinin çıktısı belirlenimci: aynı girdi → bayt bayt aynı çıktı.
- TaleWorlds'ün kit dosyaları açık kaynak depoya konmaz; kit yolu ayardan okunur.

## Sahibinin kararları (2026-11-21, YÖN-3 konuşması)

- Hedef: Module System'in tamamını Module System bilmeden kullanmak. Sistem bittiğinde modcu yeni bir mekanik ya da arayüz istediğinde derleyiciye yama gerekmez. Gizlilik vb. yalnız örnektir; olasılık sınırsızdır.
- Dil **İngilizce**. **Çok kolay** ve aynı zamanda **tam kontrol**. Yazım mantık olarak hemen anlaşılmalı (cümle taklidi değil, okunur ve düzenli).
- Görsel editör ileride olabilir, şimdi değil.
- **İlk kabul denemesi (sınav, kapsam değil):** oyun doğrudan başlar; oyuncunun adı "Alex"; karakter yaratma soruları yok; yüz otomatik seçilmiş sabit bir yüz; oyuncu Praven şehrinin içinde başlar; ekranda dinamik güncellenen bir stamina çubuğu; Alt basılı tutulunca koşma (stamina harcar, bırakınca dolar). Oyunda denenerek kabul edilir.

## Sahibinin kararları (2026-11-21 akşam, YÖN-3 düzeltmesi: "assembly → Python")

- **Ana benzetme (sahibi: "çok isabetli"):** Module System assembly'dir, UW Python olmalı. Python'da "stamina sistemi" ya da "gizlilik sistemi" yoktur; Python bilen biri bunları assembly ile uğraşmadan, Python'un sınırları içinde kendisi yazar. UW'de de durum aynı olacak.
- Module System'de de stamina ya da HUD sistemi yoktur. Modcu onları MS ile kendisi yazar. UW bu yazımı kolaylaştırır ve MS'in tam kontrolünü verir. **Mekanik başına hazır parça (built-in) eklenmez.** YÖN-3'ün ilk planı bu hataya geri kaymıştı: Alex denemesi bir sınavken, ondan HUD yöneticisi ve başlangıç akışı gibi derleyici işleri çıkarılmıştı.
- Derleyicinin bildiği her şey sonlu olmalı: (1) kitten otomatik çıkarılan motorun tamamı, (2) genel dil kavramları, (3) MS'in mekanizma çilesinin gizlenmesi (yazmaçlar, slot numaraları, try blokları, id'ler). Turnusol: "Derleyiciyi yazan stamina/HUD/Praven diye bir şey duymamış olsaydı Alex denemesi yine yazılabilir miydi?"
- **Başlangıç noktası şart:** MS'e bakan kişi kaybolur, nereden başlayacağını, neyi nereye yazacağını, bir bloğun ne yaptığını bilemez. UW'de bunun tersi olmalı. Dilin okunması ve yazılmasının kolaylığı raporla ölçülür.
- Sahibinin örnekleri **taslaktır (sketch)**, nihai ürün değildir.
- **Modülerlik, dosya ve içe aktarma:** her konu kendi dosyasındadır (`stamina.uw`, `sprint.uw`; sprint stamina'dan ayrı, daha alt bir konudur). `main.uw` bunları `import` ile alır. Amaç modüler ve bakımı kolay bir yapı. Ayrıntı beyin fırtınasında kesinleşecek.
- Sahibi Python, assembly, C++ ve Pascal biliyor (eskiden). MS'te zorlanmasının sebebi dil değil, kapalı kutu olması: nereye ne yazılacağı, neyin ne yaptığı görünmüyor.
- **Süslü parantez:** kopyala-yapıştırda girinti bozulmaz.
- **Sınıf gibi nesne yazımı:** `agent_get_hit_points` yerine `agent.health`, `agent.skill.iron_flesh`, `agent.agility`; takma ad olabilir (`alias character = char`). Adlar motordan çıkar, uydurulmaz.
- `uw new` iki seçenek sunar: boş proje ya da Native'in tamamı.
- **Native diyalogları:** diyaloglar çevrilmiş Native dosyalarında görülüp doğrudan değiştirilebilir. Ayrıca tek bir diyalog kendi kimliğiyle, koşula bağlı ve dinamik olarak ezilebilir (örnek: ilişki 10'u geçince "merhaba yabancı" yerine "dostum").
- Hata mesajları şimdilik Türkçe, ileride İngilizce.
- **Sınır kuralı (sahibinin S1 cevaplarından):** oyunda ya da her oyun motorunda zaten bulunan genel olanaklar dilde hazır gelir. Örnekler: can, stat ve beceriler; olay/tetikleyici sistemi; zaman ("her gün", "saniyede"); arayüz parçaları. Arayüz parçaları güçlü özelleştirmeyle gelir (yaklaşık %80-90 dilde). Bir modun tasarım kararı ise modcunun kodudur (stamina, gizlilik). Yeni alan ekleme **mekanizması** dildedir, eklenen alan modcunundur. Derleyicinin gizli kod üretmesi kontrolü bozmaz.
- **Kaçış kapısı:** ham MS komutu yazılabilir (Pascal'daki satır içi asm gibi). Ama dil, buna gerek kalmayacak kadar tam olmalı.
- **Bitiş ölçüsü:** sahibi aklına gelen her şeyi, bize yeni sistem ekletmeden ve derleyiciye dokunmadan, yalnız UW yazarak yapabiliyorsa iş bitmiştir.
- Öncelik sırası (dil mi, Native'in çevrilmesi mi önce) Claude'a bırakıldı. Claude'un kararı: önce dil çekirdeği, sonra Native'in çevirisi bu dile taşınır.
- **Native hem içerik hem temel olabilir.** Kimi modcu Native'i geliştirir (overhaul: kervan, gaspçı, kral, şehir, ticaret ekler), kimi yalnız çekirdeğini alıp bambaşka bir dünya kurar, kimi ikisini karıştırır. Sistem bunların hiçbirini varsaymaz. Native, dille yazılmış, alınabilen, değiştirilebilen ve kısmen bırakılabilen bir koddur. `town.lord` gibi Native kavramları dilin değil Native kodunun parçasıdır.
- **Kendi türünü tanımlama (class):** modcu kendi sınıfını kurabilir, var olan şeyleri de isterse bir sınıfa oturtabilir.
- **Çok oyunculu kapsam dışı** (çok sonra). Asıl amaç tek oyunculu.
- **MS dışı araçlar da UW'nin işi:** harita, sahneler, modeller, dokular. Modcu bir milyon ayrı araçla uğraşmamalı. Şimdilik bunun anlamı şu: model ve dokuyu modcu yine Blender, Photoshop gibi kendi araçlarıyla yapar, UW bunları oyuna sokan her şeyi yapar (dönüştürme, kodda adıyla kullanma). Çok ileride bir "uw-studio" olabilir, ama uzak bir gelecek.
- **Hazır gelecek genel olanakların listesi kanıtla çıkarılır:** gerçek modların kodları incelenir; modcuların neyi ekleyip neyi kendisi yazdığına ve MS'te işlerin nasıl yürüdüğüne bakılır.
## Sahibinin kararları (2026-11-22, "kelimeler oyundan gelir")

- **Dilin kelimeleri motordan gelir, elle uydurulmaz.** Sahibinin sözü: modcu "motorda `agent.speed` varsa `if agent.speed != 0` derim; hız 0 değilken karakter yürüyordur" diye düşünür. Soyut düşünür, motorda `agent.moving` gibi özel bir şey aramaz; üstten bakıp anlamı kendisi kurar.
- Yani: dilde **motorun gerçekten sahip olduğu her şey** vardır (kitin 1060 işlemi, kitten çıkan adlarla: `agent.speed`, `agent.speed_modifier`, `agent.health`…). "Yürüyor mu", "yorgun mu", "koşabilir mi" gibi **anlamlar, eşikler ve sayılar modcunun `.uw` kodudur**. Derleyiciye bir örneği çalıştırmak için kelime eklenmez.
- 2026-11-22 hatası (bir daha olmasın diye): Alex koşu hatası düzeltilirken derleyiciye elle `agent.moving` (0,5 m/sn eşikli) eklendi. Hem gereksizdi (kitte `agent.speed` zaten var) hem elle yazılan `agent.speed` kitin aynı adını başka anlamla (hız çarpanı) ezmişti.
- `cooldown` dilin kelimesi olarak kalsın mı ve ilerleme nasıl ölçülsün kararları Claude'a bırakıldı; kararlar `.evrim/otonom/KARARNAMELER.md` > "Kelimeler oyundan gelir".

## Sahibinin kararı (2026-11-30, kör sınav)

- v1 bitince **kısa süre mühürlenir** (hiç değiştirilmez) ve bir yapay zekâ, yerel `_yerel/stres-testi/ligh and darkness bastan sona tum hikaye/` atlasını okuyarak *Light & Darkness: Heroes of Calradia* Chapter I'i **birebir** UW ile yeniden yapmaya çalışır. Soru tek: **dilimiz yetiyor mu?** Klasörün tek amacı budur (ROADMAP > P).

## Sahibinin kararları (2026-11-30, v1'in bitişi ve sonrası)

1. **Test aşaması ucuz modelle, çok modla.** P kör sınavı tek modla bitmez: birden çok mod seçilir, araştırılır, her biri bir
   ucuz ajana (Sonnet ya da DeepSeek) verilir; ajanlar yalnız `.uw` yazar. Derleyici değişmediği için ağır model gerekmez.
2. **Büyük meclis, yama değil kök.** Testlerin bulduğu eksikler tek tek yamalanmaz ("şu yazılamıyor, hemen ekleyelim" yok).
   Büyük meclis sorunların köküne iner, ortak nedeni bulur, çözümü genel dil kurallarına bağlı kurar; düzeltme meclisten sonra.
3. **Kalıcı mühür.** Düzeltmeden sonra dilin yapısı mühürlenir. Optimizasyon ve dil yapısını değiştirmeyen kolaylaştırıcılar
   eklenebilir; gramer ve anlam aynı kalır.
4. **Codex (dokümantasyon külliyatı).** Mühürden sonra onlarca ajan dili derinlemesine inceler ve yüzlerce sayfalık, ekran
   görüntüsü ve görsellerle desteklenmiş bir kaynak yazar. "İnsanlar dili nereden öğrenecek?" sorusunun cevabı budur; zamanla,
   gece gündüz çalışarak biter.
5. **v1'in bitişi** = sağlam derleyici + Codex: kararlı, bitmiş sürüm.
6. **Sonra v2 = TurboUW** (v1 tam oturup konu kapanınca): saf Rust ile milisaniyelerde derleme, Python indirme ve bekleme yok
   (Turbo Pascal gibi). Ayrıntı: `docs/bilgi/VIZYON_YOL_HARITASI_V2.md`.
7. **Test ajanı = sahadaki gerçek modcu.** P'deki her ajan bütün sürecini, düşünmesi dahil, adım adım günlüğe yazar
   ("main.uw'ye diplomasi modülünü import ettim → hata, satır x → derleyiciden mi? → hayır, ben yanlış yazmışım, düzelttim").
   Günlük, Q meclisinin ve Codex'in ham verisidir.
8. **Codex'in tek ölçüsü:** UW'yi hiç bilmeyen biri yalnız Codex'i okuyarak UW'yi %100 öğrenip mod yazabilmeli. Codex'teki
   her iddia kanıtlıdır (derleyicide hangi dosya, hangi satır); bağımsız bir yapay zekâ her kanıtı denetler: uydurma yok.
   Şemayı ajanlar kurar. Sahibi Codex aşaması için DeepSeek'e ~$20 ayırmayı düşünüyor.
9. **Yapay zekâya mod yazdırmak amaç değil.** UW insan yazsın diye yapılır; yapay zekânın UW'yi kolay anlayıp yardım
   edebilmesi yalnız amaçlardan biridir.
10. **Kurulum (sorunsuzsa):** Python tek paket halinde gelir; Module System'i modcu aramaz, `uw` resmi kaynaktan kendisi
    indirir (depo kiti dağıtmaz).
11. **Modculukta tek yol yoktur, "koca bir düzlük" vardır;** uyulacak tek kalıp UW'nin motor sınırıdır. Örnek modlar ve P'nin
    test ajanları kafalarını boşaltır: bir sistem K menüsünden, bir kasabadaki ofiste masadaki kâğıttan, harita menülerinden
    ya da bambaşka bir yoldan açılabilir; tek bir arayüz kalıbı kural diye sunulmaz. (Numpad tuşları Warband'da silah
    tuşudur; kullanılmaz.)

## Sahibinin kararı (2026-12-05, amiral gemisi)

Free Company (`examples/company`) amiral gemisi değil, **test modu**dur. Amiral gemisi daha kapsamlı bir
**ekonomi/tüccarlık modu** olacak (kapsamı sonra konuşulacak). Şimdilik öncelik derleyici ve dil; mikro (sınav kodu)
hataları ayrıca not edilir, sonra bakılır.

## Sahibinin kararları (2026-12-06, amiral gemisi kapsamı ve v1 bitişi)

- **Amiral gemisi = tüccarlık modu, gövde gösterisi:** prototip değil, "neredeyse başka bir oyun"; her santimetrekaresi
  işlenmiş, akıcı ve güzel arayüzlü. Masa başından yönetilen bir ticaret imparatorluğu: tıklanır Kalradya haritası
  (strateji oyunu masası gibi), kervan kurma ve adam atama, derin ama oyuncuya sade yansıyan ekonomi; bahçeli ev-ofis
  görev sahnesi, odada harita masası, küçük olaylar ve ayrıntılar. Ön rapor: `docs/amiral-gemisi/ON_RAPOR.md`;
  ayrıntılı tasarım orta-küçük bir mecliste yapılacak.
- **Kitle:** bütün topluluk (Discord sunucusu açıldı, ilk meraklılar geldi).
- **v1 bitti demek:** "Module System ile yapılabilecek her şeyi yapabilmek" = şimdiye kadar yapılmış bütün modları
  **saf UW ile** yazabilecek kapasite. Ölçü: açık kaynak mod derlemi taraması (`uw corpus`/`uw roundtrip`).
- **Sorular:** sahibine yalnız genel sorular (yön, hedef, modcunun deneyimi); iç teknik kararlar Claude'da.

## Sahibinin kararı (2026-12-19, Studio rafa)

- **UW Studio bir süreliğine rafta.** Studio'ya dokunulmaz; Studio değişiklikleri GitHub'a gitmez. Odak derleyicidir.
- Dönüldüğünde ölçü: Studio bir başlatıcı (launcher) değil, **tek çatı altında çalışan mod geliştirme ekosistemi** olmalı;
  dış araçları yalnız açmak yetmez, onları birleştirip ustaca yönetmeli.

## Sahibinin kararı (2026-12-19, asıl amaç: okunaklı Native)

- **İlk öncelik: Native'in tamamı UW ile okunaklı olsun.** Sahibi: "adam neden okyanusun ortasına sandalla gitsin …
  adam direkt modifiye etmek ister, üzerine eklemek değil." Modcu boş `main.uw`'ye ekleyerek değil, Native'i açıp
  yerinde değiştirerek başlar. Ekleme yolu kalır ama ikinci plandadır.
- **Bugünkü döküm yetmez:** "şuan uw'ye çevirebiliyoruz ama %90'ı module system gibi." Ölçü, UW biçimine girmiş
  olması değil, Module System bilmeyen birinin okuyup değiştirebilmesidir.

## Sahibinin kararı (2026-12-22, amaç çeviri değil: derleyici ve ekosistem)

Sözleri: "bizim amacımız mod yapmak, niye saplantılı şekilde başka modları decompile etmeye takıldın … biz tercüman mıyız modcu mu",
ardından "sadece mod yapmak değil, demek istediğim derleyiciyi ekosistemi geliştirmek … her şeyi yapacağız".

- İş, dili ve çevresini geliştirmektir: dil, hata iletileri, editör, `uw play`/`test`, hazır parçalar ve paylaşımı, öğretim, varlık ve ekran araçları.
- Native'i okunaklı açmak (`uw new`) bitmiş bir temeldir; bozulmasın diye testleri kalır, yeni tur işi olmaz.
- Başkalarının modlarını çevirmek hedef değildir. Bir mod en fazla "dil buna yetiyor mu" diye bakılan kaynaktır; v1 ölçüsü olarak kalan derlem sayıları iş sırasını belirlemez.
- Kendi modlarımızı da dilin eksiğini bulmak için yazarız; bulunan eksik derleyicide kapanır.
