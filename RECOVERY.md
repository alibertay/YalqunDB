# YalqunDB · Commit ve kurtarma

Yalqun Rozi’ye ithafen. [Dosya sözleşmesi](FORMAT.md).

1. Yeni veritabanında WAL kilitlenir, boş WAL ve segment eşitlenir. Sabit manifest geçici dosyaya yazılıp eşitlenir ve var olan dosyanın üzerine yazmadan yayımlanır. Unix üzerinde dizin eşitlenir. Windows üzerinde dizin girdisinin gerçek güç kaybı sonrası kalıcılığı doğrulanmadı.
2. Yoğun bloklar ve varsa fiziksel işaretçiler segmente eklenir, segment sync_all çağrısı tamamlanır. Açık işlem içindeki başarı yalnız geçici görünümü ifade eder.
3. Commit bir WAL çerçevesini write_all ile yazar ve WAL sync_all başarılı olduktan sonra döner. Segmentte günlükten önce yazılmış ve erişilemeyen bayt kalabilir. CommitUnknown alınırsa tanıtıcıyı kapatıp yeniden açın ve uygulama kimliğiyle sonucu denetleyin. Kör tekrar yapmayın.
4. Açılışta dosya sürümü ve kayıt CRC değerleri doğrulanır. Eksik son çerçevenin uyumlu başlığı veya eksik içeriği atılır ve kuyruk kısaltması eşitlenir. Tam başlık veya içerik CRC hatası açılışı durdurur. Bilinmeyen içerik, bozuk orta kayıt ve eksik Seal sessizce atlanmaz. Günlükteki satır farkları ve sonuçlar uygulanır. İndeksler yeniden kurulur. Salt örnekleme yazmaz. Yazma ile ilişkili örnek ve ölçüm sonuçları yeniden çekilmez.
5. Snapshot, geçici dizindeki iki dosyayı eşitler ve gerekiyorsa manifest yayımlar. Compact işlemi geçici yeni biçimli dizinde Origin, Layout, katalog, adresler, canlı satırlar, silme işaretleri, gözlemler ve Seal yazar. Segment, ardından WAL eşitlenir. Kopya yeniden açılır. Tam dizin son adımda yeniden adlandırılır. Unix üzerinde yayın dizini eşitlenir. Kaynak dosyalar otomatik silinmez. Kullanılmayan segmenti kaldıran bir motor işlemi yoktur. Temizlik sınırı sadece geçici dizin sahipliğinin bırakılmasıdır. Kesintide kalabilen .partial dizinlerini kaynak olarak kullanmayın.

## Deney

`cargo test --lib process_matrix -- --nocapture` yalnız test derlemesinde 20 kez yeni geçici dizin oluşturur. Alt süreç her onayı ana sürece bildirir. Test, normal yıkıcıları çalıştırmadan süreç çıkışını, bölünmüş yazmayı, WAL ortasında yer kalmamasını ve G/Ç hatasını, eşitleme hatasını ve yeni kopyanın yayımlanma noktalarını ayırır. Sonucun ya bütünüyle eski ya bütünüyle yeni olması, indeks ile tarama eşitliği ve ikinci açılış kontrol edilir. `cargo test --lib interrupted_legacy_conversion` eski biçimi dönüştürürken eşitlenmiş checkpoint sonrasında süreci durdurur. İki yeniden açılış ve ikinci dönüşümden sonra kaynağı bayt bayt doğrular. `cargo test --lib sampled_update_replays_recorded_context` salt örneklemenin WAL dosyasını değiştirmediğini ve örneklemeli yazmanın iki açılışta aynı bağlamda kaldığını sınar. `cargo test --test crash --test compact --test format` ölçümün eksik tüm öneklerini, kopyayı ve bozuk kayıtları kapsar. CRC rastlantısal bozulma denetimidir. Tam çerçevelerin dosya sonundan bütünüyle kaybı için harici onay bilgisi gerekir.

## Gerçek güç kaybı · uygulanmadı

Yalnız izinli, yalıtılmış bir deneme cihazı, sentetik kayıtlar, ayrı bir gözlemci ve doğrulanmış geri yükleme kopyasıyla çalışın. Aygıt, dosya sistemi ve yazma önbelleği ayarlarını kaydedin. Gözlemci her onayı bağımsız kalıcı kayda alsın. Yetkili laboratuvar operatörü farklı commit ve yayın sınırlarında kontrollü güç kesintisi uygulasın. Hedefi açmadan önce disk görüntüsü alın. Her görüntüyü iki kez açıp onay kümesini, belirsiz son işlemin bütünlüğünü, kayıt kimliklerini, ölçüm sonucunu, CRC ve indeks eşitliğini kontrol edin. İlk kayıpta deneyi durdurup görüntüyü koruyun. Bu çalışma ana makinenin gücünü değiştirmedi.

## Phase 3 ek doğrulaması

Windows'ta manifest, snapshot ve compact yayını aynı dizin içinde `MoveFileExW` ve `MOVEFILE_WRITE_THROUGH` kullanır. Var olan hedefi değiştirme ve başka birime kopyalama bayrakları verilmez. Linux üzerinde yeni dizin yayını `renameat2` ile `NOREPLACE` kullanır. Desteklenmeyen dosya sistemi hata döndürebilir. Diğer Unix sistemlerinde hedefin varlığı kontrol edilip standart yeniden adlandırma uygulanır. O aralıktaki hedef yaratma yarışı ayrıca doğrulanmalıdır. Unix dizin eşitlemesi sürer. Windows yazma isteği fiziksel güç kaybı garantisi sağlamaz.

Snapshot hazırlığı geçici dizin tanıtıcısı kullanır. Normal hata dönüşü dizini temizler. Ani süreç çıkışı ile kalan `.partial` dizinini otomatik kurtarma kaynağı olarak seçmeyin. Testlerde oluşturulan hedefin korunduğunu `competing_destination_survives` doğrular. `cargo test --lib process_matrix -- --nocapture` testinde yeniden adlandırma, staging bırakma ve bildirim sınırları ayrı kaydedilir.
