# Depolama biçimi

`*.ydb` dizininde delta.wal ve state.seg bulunur. Phase 3 ile oluşturulan dizinler ayrıca 24 baytlık yalqun.manifest içerir. Sürüm ve CRC ayrıntıları [FORMAT.md](FORMAT.md), kesinti davranışı [RECOVERY.md](RECOVERY.md) içinde. Tek motor WAL üzerinde özel dosya kilidi tutar. Eski Register ve Patch kayıtları okunur. Yeni kayıtlar yazıldıktan sonra eski sürümle açmayın. Önce dizinin kapalı kopyasını alın.

## delta.wal

Her çerçeve sırasıyla YQ02 (eski dizinlerde YQ01), little-endian u32 içerik boyutu, ilk sekiz baytın CRC32 değeri, UTF-8 JSON içeriği ve içeriğin CRC32 değerini taşır. İçerik en çok 16 MiB olabilir. Batch birden fazla farkı tek çerçeveye koyar. Layout, Catalog, Observation ve Patch işlemleri yeniden oynatılır. Son eksik çerçeve kesilir. Tam ama bozuk çerçeve Corrupt hatasıdır. CRC bütünlük denetimidir.

## state.seg

Her genlik little-endian f64 gerçek ve sanal çiftidir. Her bloğu bir CRC32 izler. Varsayılan 256 genlik, ilk satırdan önce 1–65536 arasında ikinin kuvveti ayarlanabilir. Son blok kısalabilir. Konumlar dosyanın başından itibaren bayt sayılarıdır.

Sürüm tutulurken değişen büyük vektörlerde üst biti 1 olan fiziksel konum, doğrudan veri yerine bir işaretçi tablosunu gösterir. Her işaretçi 8 bayt fiziksel konum ve 4 bayt CRC taşır. Değişmeyen blokların önceki konumu paylaşılır. Karşılaştırma için eski bloklar okunur. Tek genlik için gerektiğinde bir işaretçi ve bir veri bloğu okunur.

Yazma sırasında vektör segmenti, sonra WAL eşitlenir. Açılışta RID ve sıralı indeksler kurulur. Vektör CRC denetimi okuma sırasında yapılır. İptal edilen ve tarihçe süresi dolan bloklar, kaynak segmentte kalır. `compact_into` bu blokları yeni segmente taşımaz. Canlı dalların blokları korunur. Bellek bütçesi vektör yükleme ve bazı ara yapıları sınırlar. İndeksler, katalog, işlem kopyası ve işletim sistemi belleği için süreç toplamı garantisi vermez.


Açık motor üzerinden tutarlı dizin kopyası almak için [snapshot](TRANSACTIONS.md) kullanın. Kopya mevcut WAL ve sahipsiz blokları da içerir.

## Gözlem sütunları

`Payload` kayıtları veri türü, içerik ve varsa MPS kesme bilgisini saklar. `Observed` değeri gözlemin sayısal kimliği ve bit genişliğini taşır. Veri ve satır farkı aynı Batch içinde yayımlanır. Açılışta tür doğrulaması ve kimliklerin boyut denetimi yapılır. Ek gözlemlerin `Observation` kaydı okunmaya devam eder. Bu gösterimler açılışta RAM'e alınır ve WAL'ın 16 MiB çerçeve sınırına tabidir. Büyük yoğun vektörler için state.seg kullanın.

Z marjinal olasılığında sonuçla uyuşmayan yüksek bitli bloklar atlanır. Diğer bloklar sırayla okunur, düşük bitler blok içinde süzülür. Toplama yuvarlama hatası için düzeltme terimi kullanır.

İsteğe bağlı `Reported` varyantı tek bir gözlem verisini ve Z sonucuna göre hata tahminlerini içerir. İç içe bildirimler reddedilir. Hassasiyet ve desteklenen işlem kümesi saklanan türden çıkarılır. MPS kesme bilgisi ve bildirilen tahminler WAL tekrarında doğrulanır. Bu varyantı tanımayan sürümler yeni dosyaları açamaz.

## Bağımsız, küçültülmüş kopya

`compact_into(destination)` açık işlem dışında çalışır. Üst dizin mevcut, hedef dizin yeni olmalıdır. Kaynak dosyalar korunur. Yer açmak için yeni kopyaya geçiş ayrıca planlanmalıdır. İşlem yazıcıyı meşgul eder. Önceden oluşturulan okuyucular kendi görünümlerinden okumaya devam edebilir.

1. Aynı üst dizinde geçici bir dizin oluşturulur. İlk WAL kaydı `Origin` yeni sürüm kimliklerinin başlangıcını belirler. Blok boyutu ve sırasıyla tüm katalog tanımları taşınır.
2. Canlı satırlar, bağlamsal farklar, tutulan sürümler, dallar ve gözlemler kopyalanır. Silinen RID'lerin küçük silme kayıtları korunur. Böylece silinmiş bir hedefe referans yine Conflict döndürür.
3. Her erişilebilir fiziksel blok CRC denetiminden sonra bir kez yazılır. Ardışık bloklar doğrudan, diğerleri fiziksel işaretçi tablosuyla adreslenir. `Relocate` önceki mantıksal kimliği yeni fiziksel adrese bağlar. Sonraki yazmalar için önceki başlangıç ile eski segment uzunluğunun toplamı kullanılır. En yüksek bit işaretçi tablosunu belirtmek üzere ayrılmıştır.
4. `Seal` tamamlanan görüntüyü işaretler. Segment ve WAL eşitlenir. Yeni motor dizini açarak kataloğu ve erişim sınırlarını doğrular. Son adımda dizin yeniden adlandırılır. `Origin` okunup `Seal` eksikse açılış Corrupt döndürür. Sonradan eklenen işlemler normal WAL kurtarmasına tabidir.

Sıkıştırma için ek disk alanı gerekir. Az değişmiş veride ek adres kayıtları nedeniyle dosya küçülmeyebilir. Blok eşlemesi için her farklı bloğa 128 bayt bütçe ayrılır. Satır metadatası ve katalog bu sınıra dahil değildir. İşletim sistemi çökerse yayımlanmamış bir `.partial` dizini kalabilir. Dizin adının güç kesintisinde korunması dosya sistemine bağlıdır. Yeni WAL çeşitleri eski okuyucularla uyumlu değildir.

## Gözlem belleği

Gözlem sütunları ve adlı ekler için varsayılan kabul bütçesi 256 MiB. `Observation::memory_charge` veri boyutlarını, yapıların sabit maliyetini ve harita girdileri için payı toplar. `stats().observation_charge` o an hesaba katılan tutarı gösterir. Açılışta ve yer gerektiğinde erişilemeyen gözlemler ayıklanır. Açık işlem sırasında önceki sürümler korunur. Yeni veri ve önceki değer aynı anda sığmalıdır. Sınır aşılırsa Budget döner. Tek WAL çerçevesinin ayrıştırılması, geçici kopyalar, eşzamanlı okuyucuların tuttuğu önceki veriler ve süreç belleğinin tamamı bu tutara dahil değildir.
