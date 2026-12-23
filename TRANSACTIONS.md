# İşlemler

Tekil kayıtlı çağrı atomiktir. `Database::transaction` ve Python context manager birden fazla çağrıyı tek WAL grubuna alır. İşlem başlangıcında satır metadatası, indeksler ve gözlem tanıtıcıları kopyalanır. Genlik segmenti paylaşılır. İşlem kendi değişimlerini görür. Dışarı taşan Result hatası veya Python istisnası rollback oluşturur. Kullanıcı hatayı işlem içinde yakalarsa önceki başarılı çağrılar commit edilebilir. İç içe işlem ve işlem içinde katalog değiştirme reddedilir.

Rust SharedDatabase tek mutex, Python tek RLock ile aynı motoru paylaşır. Aynı tanıtıcıyı paylaşan istemciler sıralı çalışır. Bir işlem bitmeden diğerine bağlam görünmez. İyimser yazma ve otomatik tekrar desteklenmez. Düşük seviyeli Rust begin/commit kullanılırken çalışma sırasından çağıran sorumludur. Panic kurtarması garantisi verilmez.

Ölçüm kayıtlı, tek alanı değiştiren UPDATE gerektirir. Kaynak, çekiliş, normalize edilmiş vektör ve sonuç aynı özel erişim sırasında işlenir. Yeni vektör ve sonuç bir WAL grubunda görünür olur. Recovery çekilişi tekrarlamaz. Belirsiz yazmada CommitUnknown motoru yeni işlemlere kapatır. Yeniden açıp sonucu kontrol edin. Otomatik retry yapılmaz.

`retain(id,n)` her yoğun durum alanının önceki en fazla n sürümünü saklar. Sınırı düşürmek eski sürümleri bu satırdan hemen kaldırır. Ebeveyn kimliği, sürüm artık sorgulanamasa da köken bilgisini koruyabilir. `history` konum temelli kimlik ve ebeveyni döndürür. `branch` seçili sürümü paylaşan yeni RID üretir. Karmaşık bağlamsal farkları olan satırlar için dallanma reddedilir. Bu tek durumun geçmişidir. Bütün veritabanı snapshot'ı değildir.


`snapshot(destination)` açık işlem yokken dosyaları kilit altında yeni bir dizine kopyalar. Hedef mevcutsa reddedilir. Yeni dizini Database.open ile açın. Kopyalama sırasında yazma bekler. Bu tam kopyadır. Başarısız kopya geçici .partial dizini bırakabilir. Dizin girdilerinin güç kesintisinde dayanıklılığı dosya sistemine bağlıdır.

## Geçiş sırasında atomiklik

`register_backfill` eksik zorunlu skaler alanları bütün canlı RID'ler için denetler ve katalogla aynı WAL grubunda kaydeder. Ayrı yürütülen arka plan geçişi her RID sonunda kalıcı ilerleme bırakır. Devam etmek için yeniden açtıktan sonra işçi tekrar başlatılabilir.

[Kesinti testi](tests/crash.rs) bir ölçüm çerçevesinin olası her eksik önekini yeniden açar. Eksik öneklerde önceki vektör ve geçmiş, tam çerçevede ölçüm sonucu ve yeni vektör korunur. Deney dosya düzeyindedir. Donanımın yazma sıralamasını veya güç kaybı davranışını ölçmez.

Yeni bir temel durum yazıldığında önceki ölçümün güncel sonuç işareti temizlenir. Ölçümün kendi yazması yeni işareti aynı işlem grubunda yayımlar. Birbirini izleyen ölçümler farklı tohumlarla da yeniden çalıştırılabilir.

## Paralel okuma

`Database::reader()`, `SharedDatabase::reader()` ve Python `db.reader()` son işlenmiş satırları, indeksleri ve katalog sürümünü sabitler. Bir yazma işlemi açıkken aynı motordan okuyucu oluşturma Conflict döndürür. Paylaşılan tanıtıcıda oluşturma önce kilidi bekler. Okumalar kendi dosya imlecini ve önbelleğini kullanır. Planlar ve değişmez durum verisi paylaşılır. Yeni yazmalar, şema geçişleri ve saklama sınırı değişiklikleri açık okuyucunun sonucunu değiştirmez.

Okuyucu üzerinde `execute`, `execute_in` ve `profile` ile sorgu çalıştırılabilir. Kalıcı yazma girişimleri ForbiddenWrite döndürür. Bekleyen alanlar okumada hesaplanabilir. Okuyucu geçişi diske yazmaz. Yeni işlemleri görmek için güncel motordan yeni okuyucu alın. Tanıtıcılar açıkken kaynak dosyaları değiştirmeyin veya taşımayın. [Eşzamanlılık testleri](tests/compact.rs).
