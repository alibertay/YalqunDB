# Bağımlılık önbelleği

Her açık motorun kendi belleği vardır. Durum kimliği dosya içindeki değişmez mantıksal sürüm kimliği ve bit genişliğidir. Bir yazma yeni konum üretir. Aynı fiziksel durumu paylaşan dallar matematik sonuçlarını paylaşabilir. RID ve sorgu adı, yalnızca aynı genliğe bağlı bir değeri değiştirmez.

Nokta olasılığı anahtarı konum, genişlik ve Z sonuç indeksidir. Diğer saf matematik işlemlerinde eksen sırası, baz, sonuç ve işlem tanımı da kullanılır. Yoğun Hermit matrisleri önbelleğe alınmaz. Bu önbelleklerin yaşamı tek motor ve sabit complex128 hesaplama sürümüyle sınırlıdır. SAMPLE ve MEASURE sonuçları hesaplama önbelleğine girmez.

`configure_cache(0)` Python'da saklamayı kapatır. Varsayılan kapasite 4096 sonuçtur. LRU ve FIFO desteklenir. Nokta ve diğer matematik girdileri ortak sayısal sınır taşır. Önce aynı türden bir girdi çıkarılır. Sınır bayt cinsinden değildir.

Adaptive alanlar için ayrı, aynı sayıda girişle sınırlı LRU tablosu vardır. Anahtar katalog sürümü, RID, alan, bağlam ve görünür girdi değerlerini taşır. 4096 bayttan büyük anahtarlar saklanmaz. Varsayılan ikinci kullanımda sonuç saklanır. Admission sayısı ayarlanabilir. İsteğe bağlı Cost politikası son hesaplama sürelerinin ağırlıklı ortalamasını, aynı bağımlılıklarla erişim sayısını, değişim sayısını ve skaler sonuç genişliğini kullanır. Yeni sürümün ilk erişiminde bekler. Değişimler tekrar sayısından fazlaysa sonucu tutmaz. Diğer durumlarda tahmini tekrar süresini boyuta bağlı bir eşikle kıyaslar. PROFILE içindeki adaptive alanı kararları, bütçeyi ve hesabı verir. Bütçeye anahtar ve imza tampon kapasiteleri ile giriş yapıları girer. Harita ve ayırıcı ek maliyeti bu sayaca girmez. Virtual alanlar değerlendirilir, içlerindeki saf matematik işlemleri paylaşılabilir. Stored alanların fiziksel ilkesi değişmez.

Rollback geçici sonuçları temizler. Başarısız tekil işlemde yayımlanmamış konumlar tekrar atanmaz. Ayrı işlemler kilit altında seri yürür. İstatistikler birikimlidir. Profil tek sorgunun farkını verir. `state_reads` dosyadan istenen genlik bloklarını sayar. `bytes_read` dosya arayüzündeki segment ve işaretçi baytlarını içerir. `device_io` desteklenen aygıtlarda profil aralığındaki tüm sistem trafiğini ayrı verir. İşletim sisteminin hangi isteği önbellekten karşıladığı belirlenemez.

## İfade grafiği ve gözlemler

Tipli grafik her düğüme katalog içinde bir numara verir. Koşul, dal, alan ve izdüşüm aynı hesaplamayı isteyebilir. Bir yürütmenin tek satırındaki sonuçlar kapasite sıfırken de paylaşılır. `expressions_reused` bu paylaşımları sayar. `catalog_eliminated` grafik oluşturulurken birleştirilen komutların katalog toplamıdır. Sorgu başına kazanç olarak yorumlamayın.

Gözlemlerin nokta ve matematik anahtarları, yoğun segmentten ayrı bir ad alanında değişmez WAL kimliği taşır. Başarısız yazma sırasında ayrılmış kimlikler geri alınırken geçici sonuçlar temizlenir. Dallanma ve kısa devre kullanılmayan alanın hatasını veya okumasını tetiklemez. Adaptive alanın doğrudan girdileri hazır değilse anahtar üretmek için ek hesaplama yapılmaz.

Aynı motoru paylaşan çağrılar sıralandığından ikinci çağrı ilk çağrının sonucunu kullanabilir. `reader()` ile oluşturulan iki bağımsız görünümün önbellekleri ayrıdır. Birinde hesaplanan değer diğerini ısıtmaz. Sıkıştırma sonrasında kimlikler aynı kalsa bile yeni motor boş önbellekle açılır. Gözlem kimlikleri geri alınırken yeniden kullanılabilecek anahtarlar temizlenir.

## Eşzamanlı tekrar

`reader()` ile alınan sabit görünümler aynı segmentten okur. Önbellek açıkken, aynı görünür blok kimliği, genişlik, çalışma bütçesi ve işlem tanımı için çakışan yoğun vektör hesapları tek sonuç bekleyebilir. Her görünümün kalıcı belleği ayrıdır. `coalesced` eşzamanlı devralmayı sayar. Lider hata verir veya yürütmesi panikle çözülürse bekleyen işlem boş girdide yeniden hesaplayabilir. Tablo doluysa beklemeden normal hesaplamaya dönülür. Bu yol yoğun Hermit işlemlerini, gözlem nesnelerini veya örneklemeyi kapsamaz.
