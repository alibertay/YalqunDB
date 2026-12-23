# YalqunDB • Phase 2 değerlendirmesi

*22 Aralık 2026 · Yalqun Rozi’ye ve Uygur dilini yaşatanlara ithafen.*

## 01 · Bugün elimizde ne var?

YalqunDB, bir veriyi ve o veriden hangi koşullarda hangi değerlerin üretileceğini birlikte saklayan, Rust ile yazılmış gömülü bir veritabanı. Kullanıcı hazır bir kuantum durumu, deneyden gelen sayımlar veya klasik alanlar ekleyebiliyor. Şemada hesapları tanımlıyor, sonra aynı kayıtları farklı sorularla inceleyebiliyor. Motor kuantum devresi çalıştırmıyor.

**En önemli kazanım, bir kez saklanmış durumun daha sonra sorulacak sorulara da hizmet edebilmesi.** Örneğin bugün yalnızca 00 sonucunun olasılığını saklamak isteyebilirsin. Yarın 10 sonucunu merak ettiğinde yeni bir sorgu kaydedebilirsin. İlk sorgu gereken genlik bloğunu okur. Aynı olasılığa farklı eşiklerle bakan sonraki sorgular, durum değişmedikçe ve değer önbellekte kaldıkça bloğu yeniden okumaz.

**Bugünkü kullanım önerim** yerel araştırma, tekrarlanabilir deney analizi ve yeni şema fikirlerini denemek. Tek tablolu motor, Rust ve Python üzerinden çalışıyor. Kaynak verinin ayrı kopyasını tutarak gerçek bir ekipte sınırlı pilot başlatmak makul. Tek kopyası motorda duran kritik veriler veya yoğun eşzamanlı yazma isteyen bir hizmet için daha fazla dayanıklılık kanıtı gerekiyor.

| Doğrulanan sonuç | Ne anlama geliyor? |
|---|---|
| 58 Rust ve 20 Python testi geçti | İki dilin aynı dosyayı, koşulları, durumları ve bazı hata türlerini nasıl ele aldığı denetlendi. |
| 256 kayıtta 466,4 µs → 63,7 µs | Aynı p10 yükünde önbellek ısındığında medyan sorgu süresi yaklaşık %86 düştü. |
| 64 MiB deneyinde 64 blok → 0 ek blok | İlk nokta sorgusu kayıt başına bir blok okudu. Sonraki 500 sorgu ek durum bloğu istemedi. |
| 76.635.924 → 67.183.762 bayt | Belirli bir güncelleme ve geri alma dizisinden sonra oluşturulan yeni kopya yaklaşık %12,3 daha küçüktü. |

[İlerleme günlüğü](IMPLEMENTATION_PROGRESS.md) 29 iş başlığının tamamında sınanan kapsamı kaydediyor. Bazı başlıklarda ilk hedefin yalnızca belirli türleri veya kullanım biçimleri destekleniyor. Bu ayrımları aşağıda tek tek belirttim.

## 02 · İlk sürümden bugüne

İlk prototipte özel dosya biçimi, kayıt kimliği (RID), işlem günlüğü (WAL), sürümlü sorgular, saklanan ve sanal alanlar, Z bazında nokta olasılığı ve sıralı olasılık indeksi vardı. Bu temeli koruyarak sorgu derleyicisini, hesaplamayı, depolamayı ve iki SDK’yı genişlettim.

| İki eşit dağılımlı kayıtla yapılan deney | İlk arşiv | Ara sürüm | Güncel sürüm |
|---|---:|---:|---:|
| Saklanan p00 ile sorgu, blok sayısı | 0 | 0 | 0 |
| Sonradan eklenen p10, ilk çağrı | 2 | 2 | 2 |
| Aynı p10, ikinci çağrı | 2 | 0 | 0 |
| Hesaplanmış kalıcı p10 alanı ekleme | SchemaChange | 0,25 | 0,25 |
| Yeni zorunlu skaler alan ekleme | SchemaChange | SchemaChange | Varsayılan veya RID başına değer |

Bu ayrım önemli. Tekrarlanan p10 okuması ara sürümde çözülmüştü. Sonraki çalışmalarda ortak ifade kullanımı, koşul çıkarımı, şema geçişleri ve kalıcılık kapsamı genişledi. Son turda özellikle zincirleme çıkarım, Python yönetim işlevleri, tahsis ve disk sayaçları, paralel okuyucular ve küçültülmüş kopyalar üzerinde çalıştım.

Depoda rapor hazırlanırken Git commit geçmişi bulunmuyordu. Başlangıç karşılaştırması için önceki raporlara, arşiv paketine ve saklanan ölçümlere dayanıyorum. [İlk uygulama raporu](docs/phase2-first-report.md) ve [son teknik rapor](FINAL_REPORT.md) aşamaları ayrıca belgeliyor.

## 03 · Bir sorgu nasıl çalışıyor?

Bir deney kaydında `state` vektörü ve `threshold` eşiği olsun. [Çalışan deney şeması](examples/experiment.yql) `p00` değerini kalıcı olarak hesaplıyor. `selected` alanı okuma sırasında p00 ile geçerli eşiği karşılaştırıyor. Eşiği değiştirmek vektörün genliklerini değiştirmediğinden olasılık hesabı geçerliliğini koruyor.

1. **Kaydetme.** YQL ayrıştırıcısı tabloyu, alanları, işlevleri, indeksleri ve kayıtlı sorguları okur. Derleyici tipleri ve döngüsel bağımlılıkları denetler.
2. **Planlama.** Derleyici ortak ifadeleri aynı grafikte birleştirir. Hangi alanların okunacağını, hangilerinin değişebileceğini ve uygun indeksleri belirler.
3. **Görünüm seçimi.** Motor işlem bağlamını, satırın görünürlüğünü ve o bağlama ait farkları uygular. Bir alan değişmişse ona bağlı hesaplar bu görünümde yeniden değerlendirilir.
4. **Hesaplama.** Önceki koşullar sonucu kesinleştirdiyse ilgili hesap atlanabilir. Gerekli bir değer, satır içindeki ortak bir ifadeden veya geçerli önbellek girişinden gelebilir. Gerekirse durum bloğu okunur ve sağlama toplamı doğrulanır.
5. **Sonuç veya yazma.** Okumada seçilen alanlar döner. Yoğun durum değişiyorsa yeni bloklar diske yazılır ve eşitlenir. İşlem günlüğü, ilgili değişiklikleri tek bir işlem olarak yayımlar. İndeksler ve satırlar aynı işlem sonucunu yansıtır.

| Karar | Bugün nasıl çalışıyor? | Ne zaman tercih ederim? |
|---|---|---|
| `stored` | Sonuç yazma sırasında üretilir ve saklanır. | Sık okunan, kararlı ve indekslenecek değerlerde. |
| `virtual` | Sonuç gerektiğinde üretilir. İçindeki saf hesaplar paylaşılabilir. | Ucuz, seyrek kullanılan veya değişken görünüme bağlı ifadelerde. |
| `adaptive` | Kullanım sıklığı, anahtar boyutu ve kapasiteye göre sonuç bellekte tutulabilir. | Tekrarlanan pahalı hesapta ölçüm avantaj gösterirse. |
| `conditional` | Etiketin eşleştiği dal seçilir. Kalıcı ve sanal biçimleri vardır. | Aynı kaydın farklı koşullarda farklı sonuç vermesi gerektiğinde. |

`conditional` bir seçim kuralıdır. Kalıcı veya sanal olması, dal sonuçlarının ne zaman üretildiğini belirler. Bu iki kararı ayrı vermek gerekir.

## 04 · Koşullu veri ve kuantum matematiği

### Aynı durumun alanları birlikte kalıyor

[Örnek Bell şeması](examples/bell.yql) bir alanı sağdaki `q[0]` bitinden, ikinci alanı dört açık etiketten üretir. Bell vektöründe yalnızca 00 ve 11 sonuçlarının ağırlığı vardır.

| Etiket | Olasılık | `value` | `other` |
|---|---:|---:|---:|
| 00 | %50 | 10 | 10 |
| 01 | %0 | 20 | 10 |
| 10 | %0 | 10 | 20 |
| 11 | %50 | 20 | 20 |

Açıkça 01 görünümünü seçmek mümkündür. Bell dağılımından örnek alırken 01 çekilmez. Tek çekilişte tüm alanlar aynı etiketi kullandığından 10 ile 20 karışık bir çift olarak ortaya çıkmaz. `value` için klasik beklenen değer 0,5 × 10 + 0,5 × 20 = **15** olur. Aynı değeri veren dalların olasılıkları toplanır.

Görünürlük bazı etiketleri dışlıyorsa ham ağırlıkların toplamı 1’den küçük olabilir. Motor beklenen değeri ve örneklemeyi görünür kütleye göre normalize eder. Görünür kütle sıfırsa `Probability` hatası döner. Klasik bir alanın ağırlıklı ortalamasıyla bir kuantum gözlenebilirinin beklentisi farklı işlemlerdir.

### Faz bilgisini saklamak neden önemli?

İki vektörün bütün Z olasılıkları aynı olsa bile X bazında sonuçlar ayrılabilir. [Faz testindeki](tests/quantum.rs) iki vektör bunu doğrudan gösteriyor.

| Vektör | Z bazında 00, 01, 10, 11 | q[1] için X artı | q[1] için X eksi |
|---|---|---:|---:|
| A = [0,5 • 0,5 • 0,5 • 0,5] | Her biri %25 | %100 | %0 |
| B = [0,5 • 0,5 • −0,5 • −0,5] | Her biri %25 | %0 | %100 |

Yalnız Z ölçüm sayımlarını kaydedersek bu iki durumu ayırt edecek faz bilgisi kaybolur. Sonradan faza duyarlı bir soru sorulacaksa orijinal karmaşık genlikleri veya ilgili işlemi destekleyen bir gösterimi korumak gerekir. Motor sayımlardan faz üretmez.

### İnceleme, örnekleme ve ölçüm

- **İnceleme** saklanan veriden olasılık veya başka bir matematiksel sonuç üretir. Durum değişmez.
- **Örnekleme** dağılımdan bir veya daha çok sonuç seçer. Testler için tohum verilebilir. Durum değişmez. Çekiliş önbelleğe alınmaz.
- **Ölçüm** desteklenen yoğun durumu seçilen sonuç üzerine izdüşürür, normalize eder ve günceller. Sonuç ve yeni durum aynı işlemle kalıcılaşır. Kurtarmada sonuç tekrar çekilmez.

## 05 · Yol haritasındaki 29 işin karşılığı

İlk plandaki YQ2 numaralarını korudum. Son sütun, özelliği kullanırken dikkate alınması gereken sınırı veya sonucu gösteriyor.

### Bağlam, koşullu depolama ve hesap paylaşımı

| İş | Uygulanan davranış | Sınır veya kanıt |
|---|---|---|
| 001 | İşlem içinde açık ya da kayıtlı durumdan örneklenmiş bağlam. Sağdaki en düşük bit `q[0]`. | İç içe ifadeler ve oturum yalıtımı [sınandı](tests/transactions.rs). |
| 002 | Sıralı kurallar, açık etiketler, kalıcı dal sonuçları ve sanal koşullu alanlar. | Skaler sonuçlar ve maske koşulları. İlk eşleşen dal seçilir. |
| 003 | Tablo, satır ve alan görünürlüğü ile var olma olasılığı. | Görünürlük bir yetkilendirme sistemi sağlamaz. |
| 004 | Tek temel satır üzerinde bağlamsal ekleme, güncelleme, silme ve global yazmalar. | Varsayılan `strict`. Ayrıca `first`, `last`, `priority` ve sayısal `merge_max` var. Genel kullanıcı birleştirme işlevi yok. |
| 005 | Değişmez durum kimliğiyle sorgular arasında olasılık ve saf matematik sonuçlarının paylaşımı. | LRU veya FIFO. Geri alma, eşik değişimi ve tek durum yenilemesi [denetlendi](tests/cache.rs). Bağımsız okuyucuların önbelleği ayrı. |
| 006 | Uyarlanabilir alanlar için kullanım sıklığı, boyut ve kapasiteye bağlı kabul. | Tam maliyet tahmin modeli yok. Kalıcı ve sanal alanların politikası korunur. |
| 007 | Aynı tipli alt ifadeler alan, filtre, dal ve seçilen sütunlarda paylaşılır. | Kısa devre ve seçilmeyen dal davranışı [doğrulandı](tests/graph.rs). |

### Matematik, ölçüm ve geçmiş

| İş | Uygulanan davranış | Sınır veya kanıt |
|---|---|---|
| 008 | Z, X, Y, doğrulanmış özel baz ve birden fazla eksende marjinal olasılık. | Özel baz iki ortonormal tek-qubit vektöründen oluşur. Eksen sırası önemlidir. |
| 009 | Genlik, olasılık, marjinal, beklenti, varyans, fidelity, entropi, saflık, korelasyon, iç çarpım, norm ve kısmi iz. | [Matematik tanımları](QUANTUM_TYPES.md) gösterime göre değişir. Rust, Python ve YQL aynı işlevlerin tamamını doğrudan sunmaz. |
| 010 | Birim operatör, Pauli X/Y/Z çarpımları, ağırlıklı toplamlar ve Hermit matrisler. | Yapılandırılmış çarpımlar için tam operatör matrisi kurmak gerekmez. |
| 011 | Belirli görünümde değer, ortak örnek, beklenen değer ve eşit sonuçları toplayan dağılım. | `distribution` skaler değerleri, eski `all_values` yöntemi i64 değerlerini işler. |
| 012 | Tekli, çoklu, koşullu ve ortak örnekleme. Kayıtlı `when sample` sorguları. | Tohumlu testler ve aynı satırdaki alanların ortak etiketi [denetlendi](tests/history.rs). |
| 013 | Tam veya kısmi ölçüm, baz seçimi, normalizasyon ve işlem günlüğüyle kurtarma. | Yoğun durumlarda özel yazma erişimi. [Kesinti testi](tests/crash.rs) eksik ve tam çerçeveyi ayırıyor. |
| 014 | Önceki sürümleri tutma, ebeveyn kimliği, eski sürümden dal açma ve değişmeyen blokları paylaşma. | `retain` sınırı düşerse fazla sürümler satırdan hemen kalkar. Ayrı dal ve açık okuyucu korunur. |

### Şema, planlama ve indeksler

| İş | Uygulanan davranış | Sınır veya kanıt |
|---|---|---|
| 015 | Eklemeli şema genişletme, skaler varsayılan ve her canlı RID için değerle doldurma. Geçiş ilerlemesi kalıcı. | `lazy`, `immediate`, `background`, `manual` ile `preserve`, `recompute`, `on_write` desteklenir. Genel alan silme ve tip değiştirme yok. |
| 016 | Bit maskesi, indirgenmiş sıralı ikili karar diyagramı (ROBDD) veya tipli ifade seçimi. | Karar diyagramının düğüm bütçesi aşılırsa normal ifade değerlendirmesi sürer. |
| 017 | Birden çok `and` veya `or` teriminden eşik, dışlama ve tamamlayıcılık çıkarımı. | Uyumlu alan, baz ve eksenlerde kanıt aranır. Hata payı yeterli değilse normal hesap yapılır. [Referans karşılaştırması](tests/chains.rs). |
| 018 | Sıralı olasılık indeksi, sıkıştırılmış RID aralıkları, ifade ve kısmi indeksler. | `auto`, `manual` ve `none`. Eşleşme ifade kökü veya ilk bağlaçla sınırlı. Temel indeksin geçersiz olduğu görünümde tarama yapılabilir. |

Örneğin bir Z dağılımında 00 ve 01 sonuçlarının olasılıkları ayrı ayrı 0,39’dan büyükse diğer bütün sonuçlara 0,22’den az kütle kalır. 10 sonucunun olasılığının 0,25’i aşıp aşmadığını ayrıca okumaya gerek kalmaz. Aynı hesabı farklı bazlara taşımak güvenilir bir çıkarım sağlamaz.

### Saklama, SDK’lar ve doğrulama

| İş | Uygulanan davranış | Sınır veya kanıt |
|---|---|---|
| 019 | Yoğun ve seyrek vektör, yoğunluk matrisi, stabilizer, MPS, tensör ağı, sayım ve dağılım. | Her tür desteklediği işlemleri bildirir. İkili tensör ağında site ve bağ sayılarının toplamı en çok 22. |
| 020 | Ana vektör complex128. Ayrıca complex64 gözlem, MPS kesme bilgisi ve sonuç başına bildirilen Z hata tahminleri. | Tahminler küresel hata garantisi vermez. Otomatik kayıplı dönüşüm yapılmaz. |
| 021 | Adreslenebilir bloklar, CRC, kısmi okumalar, akışta norm, Shannon entropisi ve Z marjinali. | Uygun bir marjinal [132 bayt blok bütçesiyle](tests/diagnostics.rs) 128 bloktan yalnız birini okudu. Bazı işlemler tam vektör ister. |
| 022 | Rust `yalqun` ile kayıt, sorgu, işlem, geçmiş, bakım ve profilleme. | [Rust rehberi](RUST_SDK.md) ve derlenen örnekler. |
| 023 | Python `yalqun`, NumPy, Qiskit, Cirq ve PennyLane veri dönüştürücüleri. | Yalnız hazır veri kullanılır. Sınırlı Python ifadeleri ortak derleyiciye gider. Motor Python geri çağrısı çalıştırmaz. |
| 024 | Aynı dizini Rust ve Python arasında açma, ölçüm, geçmiş, geri alma, şema doldurma ve işçi yönetimi. | [Ortak dosya testi](tests/test_interop.py) küçültülmüş kopyayı da denetliyor. Her hata bileşimi denenmedi. |
| 025 | `explain` ile plan, `profile` ile süre, hesap paylaşımı, koşul, indeks, blok, WAL ve tahsis sayaçları. | Aygıt trafiği sistem genelindedir. Rust tahsis sayımı uygulamanın izleyici kullanmasını gerektirir. |
| 026 | Altı performans sürücüsü, NumPy, SQLite, tam tarama, önbelleksiz ve önceki sürüm karşılaştırmaları. | Ölçümler tek Windows makinesine ve belirtilen yüklere ait. |
| 027 | Bozuk bloklar, eksik işlemler, yarım geçişler, geçersiz giriş, sürüm yalıtımı, referans ve eşzamanlılık testleri. | Gerçek donanımda güç kesintisi henüz sınanmadı. |
| 028 | Mimari, YQL, matematik, depolama, işlem, iki SDK, ölçüm ve ilerleme rehberleri. | [README](README.md) belgelerin giriş noktasıdır. |
| 029 | Biçim denetimi, katı Clippy, Rust ve Python testleri, wheel doğrulaması ve ölçümler. | Ayrıntılar [son raporda](FINAL_REPORT.md). |

## 06 · Performans sonuçlarını nasıl okuyorum?

Aşağıdaki ölçümler Windows x64 üzerinde Rust 1.85 release, Python 3.13.1 ve NumPy 2.2.6 ile alınan son kayıtlı koşudan geliyor. Bu değerlendirmeyi hazırlarken ham sonuçları kontrol ettim. Süreler mikrosaniye cinsinden. p50 medyanı, p99 ise örneklerin yaklaşık %99’unun altında kaldığı süreyi gösteriyor.

| İş yükü | Örnek | p50 | p95 | p99 |
|---|---:|---:|---:|---:|
| p10, önbellek kapalı | 200 | 466,4 | 537,8 | 896,2 |
| p10, önbellek sıcak | 200 | 63,7 | 67,7 | 74,5 |
| Aynı ifadeyi paylaşan başka sorgu | 200 | 64,1 | 68,9 | 82,8 |
| Kısmi indeks, 512 kayıt | 200 | 25,7 | 28,6 | 41,0 |
| Aynı koşul, tam tarama | 200 | 135,8 | 150,4 | 198,6 |
| Üç okuma ve bir yazma, tek tanıtıcı | 100 | 1.590,4 | 2.165,1 | 4.397,5 |
| Aynı grup, üç bağımsız okuyucu | 100 | 646,2 | 856,8 | 1.622,4 |

### Hangi sonuç karar vermek için yeterince güçlü?

**Ortak ifadeleri korumaya değer.** 256 kayıttaki p10 filtresinde önbelleksiz 200 çağrı 51.200 blok ve 3.481.600 segment baytı istedi. Isınmış sorgu ve aynı ifadeyi paylaşan diğer sorgu, ayrı ayrı 51.200 önbellek isabetiyle sıfır ek blok istedi. Sonuç kümeleri farklı olsa bile aynı ara değerin paylaşılabilmesi burada asıl kazanım.

**Seçici sorgularda indeks iyi sonuç verdi.** 512 kaydın 64’ü kısmi koşulu, 52’si tüm filtreyi geçti. Tam taramanın medyan süresi indeksli sorgunun yaklaşık 5,3 katıydı. Öte yandan 1.024 kayıtla her çağrıda motorun yeniden açıldığı deneyde tarama 5,58 ms, indeks 5,40 ms sürdü. Açılış maliyeti büyükse indeksten gelecek toplam kazanç sınırlı kalabilir.

**Her alanı adaptive yapmak için gerekçe yok.** Küçük olasılık ifadesinde `stored` 59,8 µs, `virtual` 151,3 µs, `adaptive` 207,5 µs medyan verdi. Bu iş yükünde ucuz hesabı sık sık yeniden kullanırken bile ek izleme maliyeti önemli. Alan politikasını seçerken yazma sıklığını ve kalıcı alanın güncelleme maliyetini de ölçmek gerekir.

**Bağımsız okuyucuların avantajı belirli bir okuma sözleşmesine bağlı.** Aynı sonuçları veren iki deneyde de 19.200 blok okundu. Okuyucular önceden açıldı ve yazıcı sonuçları etkilemeyen bir skaler alanı güncelledi. Medyan grup süresi yaklaşık %59 düştü. Her okumanın en son yazmayı görmesi gereken bir işte bu sayıyı doğrudan kullanmam.

**NumPy ve SQLite hangi soruya cevap veriyor?** Aynı sonuç biçimiyle bellekte NumPy hesabı 22,7 µs, önceden hesaplanmış SQLite sütununu okuma 85,9 µs medyan verdi. Yalnızca bir kez yapılacak ve zaten RAM’de bulunan basit bir hesapta NumPy iyi bir seçenek. YalqunDB’nin değerini ölçmek için veriyi saklama, farklı koşullarla yeniden sorgulama, sürüm tutma ve geri yüklemeyi birlikte değerlendirmek daha anlamlı.

### Disk ve bellek sayaçlarını ayırmak

64 MiB deneyinde 64 adet 16 qubit vektör vardı. Vektör başına 256 bloktan birer tane okumak 262.400 segment baytı gerektirdi. Sorgunun Rust bölümünde 267 tahsis çağrısı ve 290.180 baytlık toplam tahsis isteği kaydedildi. Aynı zaman aralığında fiziksel aygıtın bildirdiği okuma farkı sıfırdı.

- `state_reads` genlik bloğu isteklerini sayar. `bytes_read` segmentten alınan veriyi ve işaretçi baytlarını kapsar.
- Süreç sayaçları başka dosya işlemlerini de içerebilir. Aygıt sayaçları bütün süreçlerin trafiğini kapsar. İşletim sisteminin dosya önbelleği bu ölçümlerde temizlenmedi.
- Tahsis toplamı, zaman içinde tekrar kullanılan belleği birden çok kez sayabilir. Süreç tepe belleği ayrı bir ölçüdür.
- Sıcak ve soğuk ifadeleri motorun durumunu anlatır. Motoru yeniden açmak işletim sistemi önbelleğini boşaltmaz.

[Ölçüm kılavuzu](BENCHMARKS.md) · [Python](bench/final_phase2.json) · [Büyük vektörler](bench/final_large.json) · [İndeksler](bench/final_continuation.json) · [Sürüm karşılaştırması](bench/final_comparison.json) · [Dizin kopyası](bench/final_snapshot.json) · [Rust](bench/final_rust.csv)

## 07 · Kalıcılık, bakım ve riskler

YalqunDB dizininde `state.seg` yoğun vektör bloklarını, `delta.wal` ise katalog sürümlerini, kayıt farklarını, işlem gruplarını ve gözlem verilerini tutuyor. Aynı dizinin yazıcısı özel kilit alıyor. Yeni yoğun veri önce segmente yazılıyor. Günlükte yayımlanmamış bloklar geri alma veya kesinti sonrasında dosyada kalabiliyor.

| İhtiyaç | Kullanılacak yöntem | Önemli ayrıntı |
|---|---|---|
| Birkaç sorguda aynı veri görünümünü korumak | `reader()` | Satır metadatası ve indeksler kopyalanır. Güncel veriyi görmek için yeni okuyucu açılır. |
| Tam dizin yedeği almak | `snapshot(destination)` | Mevcut WAL ve erişilemeyen bloklar da kopyalanır. |
| Erişilebilir verilerle daha küçük bir dizin oluşturmak | `compact_into(destination)` | Kaynak yerinde kalır. Yeni dizin için ek alan gerekir. Çok az değişiklik varsa boyut küçülmeyebilir. |
| Önceki vektörleri saklamak | `retain(id, n)` ve `history` | Sınırı düşürmek fazla sürümleri ilgili kayıttan hemen kaldırır. |
| Aynı geçmişten alternatif bir kayıt oluşturmak | `branch` | Değişmeyen bloklar paylaşılır. Etkin bağlamsal farkların olduğu kayıtlarda kısıtlar vardır. |

Sekiz değiştirme ve bir geri alma sonrasında üç küçültülmüş kopya oluşturuldu. Medyan süre 206,2 ms oldu. Segment 76.620.800 bayttan 67.174.400 bayta, WAL 15.124 bayttan 9.362 bayta indi. Üç dizin yeniden açıldı ve sorgu sonuçları kaynakla karşılaştırıldı. Kaynak dosyaların boyutları değişmedi. Bu üç deneme uzun süreli performans tahmini için yeterli bir örneklem sunmuyor.

Bakım sırasında iki ayrıntı özellikle önemli. İlk olarak, küçültülmüş kopya silinen RID'lerin işaretlerini de taşıyor. Böylece silinmiş bir kayda referans yine `Conflict` üretiyor. İkinci olarak, kopyanın başlangıç kaydı okunup bitiş kaydı bulunamazsa motor eksik görüntüyü `Corrupt` ile reddediyor. [Kurtarma ve sıkıştırma testleri](tests/compact.rs) bu davranışı kapsıyor.

### Sürüm yükseltirken izleyeceğim yol

1. Eski sürümle okunabilen ayrı bir yedek alır, motor ve dosya biçimi bilgilerini birlikte saklarım. Yeni günlük kayıtlarını eski sürümün tanıyacağı varsayılmaz.
2. Yeni sürümle bir kopya açar, kayıt kimliklerini, birkaç bilinen olasılığı, geçmiş sürümlerini ve ölçüm sonuçlarını karşılaştırırım.
3. Yeni bir alan eklerken eski satırların değerini belirlerim. Hepsi aynı başlangıç değerini alabiliyorsa varsayılan kullanırım. Her kaydın değeri farklıysa `register_backfill` ile RID başına veri veririm.
4. Kalıcı bir işlev değiştiğinde eski hesapların korunmasını, topluca yenilenmesini veya sonraki yazmada güncellenmesini açıkça seçerim.
5. Yeni dizini kullanmaya geçmeden önce bekleyen geçişleri ve referansları doğrularım. İki dizini birbirinden bağımsız yazmaya açmam. Eski dizine dönüş, sonradan yapılmış yazmaları kendiliğinden taşımaz.

### Bugün tasarımı sınırlayan noktalar

- Bir veritabanında tek tablo ve aynı tablo içinde referanslar var. Dağıtık çalışma, genel tablo birleştirmeleri ve paralel yazıcılar bulunmuyor.
- Gözlem verileri belleğe alınıyor. Varsayılan kabul bütçesi 256 MiB. İşlem kopyaları, açık okuyucuların koruduğu eski veriler, indeksler ve geçici hesaplar ek bellek kullanabilir.
- Tek atomik günlük çerçevesi 16 MiB ile sınırlı. Büyük gruplar halinde zorunlu alan eklerken bu sınırı önceden hesaba katmak gerekiyor.
- 40 qubit etiketi kabul edilebilse de 40 qubit yoğun complex128 vektörün ham boyutu 16 TiB. Denenen 64 MiB iş yükünden bu ölçekte performans sonucu çıkarılamaz.
- `CommitUnknown` alınırsa motor kapatılıp tekrar açılarak sonuç kontrol edilmeli. Ölçümü veya eklemeyi doğrudan tekrarlamak ikinci bir değişikliğe yol açabilir.
- Görünürlük kuralları sorgu davranışını tanımlar. Doğrudan durum ve geçmiş erişimi temel kaydı inceleyebilir. Güvenilmeyen istemcilere özel bir erişim sınırı gerekir.
- `ir::Op::Logic`, `Stats` ve `Profile` değişti. Rust tarafında bu yapıları doğrudan oluşturan veya ayrıştıran uygulamalar kontrol edilmeli.

## 08 · Doğruluk için hangi kanıtlar var?

İlk kayıtlı aşamada 9 Rust ve 3 Python testi, daha sonraki iki kontrol noktasında sırasıyla 30/9 ve 47/16 test vardı. Bu raporu hazırlarken biçim denetimi, katı Clippy, tüm özelliklerle Rust çalışma alanı ve Python testlerini yeniden çalıştırdım. **58 Rust ve 20 Python testi geçti.** Önceki paket doğrulamasında aynı 20 Python testi ayrı dizine açılmış release wheel ile de geçmişti.

| Sorulacak soru | Eldeki kontrol |
|---|---|
| Bir optimizasyon sonucu değiştiriyor mu? | [Eşik kombinasyonları](tests/planner.rs), [uzun zincirler](tests/chains.rs), [indeks ve tarama](tests/index.rs) karşılaştırmaları. |
| Geri alınan durum sonraki sorguya sızıyor mu? | [Önbellek testi](tests/cache.rs) geçici durumla farklı bir sonuç alıyor, geri alıyor ve asıl sonucu yeniden denetliyor. |
| Kesinti ölçümü ikinci kez örnekler mi? | [Kurtarma testi](tests/crash.rs) ölçüm çerçevesinin eksik öneklerinde önceki durumu, tam çerçevede kaydedilen sonucu denetliyor. |
| Faz, karmaşık sayı ve dolanıklık korunuyor mu? | [Baz ve yoğunluk matrisi testleri](tests/quantum.rs), [gösterim testleri](tests/payload.rs) ve bağımsız NumPy kontrolleri. |
| Diller arası veri aktarımında kayıp var mı? | [Rust → Python → Rust](tests/test_interop.py) dosya, tohum, bağlam, geri alma, ölçüm, ekler ve geçmiş üzerinden sınandı. |
| Geçiş başarısız olursa ne olur? | [Python geçiş testi](tests/test_remaining.py) hatalı girdilerde WAL boyutunun değişmediğini, başarılı geçişte 20 kaydın tamamlandığını doğruluyor. |

Çerçeve karşılaştırmalarında hazır Qiskit, Cirq ve PennyLane verileri kullanıldı. Tamamlanmış testler bütün platformlarda aynı sonucu, her olası hata bileşimini ya da gerçek elektrik kesintisi sonrası dosya sistemi davranışını garanti etmiyor.

## 09 · Benim önerdiğim sonraki aşama

**İlk hedefim, belirli bir sürümün verisini yedekten geri getirip aynı sonuçları farklı makinede yeniden üretebilmek olurdu.** Ardından büyük veri ölçeğinde hangi işlemin darboğaz olduğunu ölçerdim. Aşağıdaki işler öneridir. Uygulanan özelliklerden ayrı tutulmalıdır.

| Öncelik | Önerilen çalışma | Bittiğini nasıl anlarız? |
|---|---|---|
| P0 · Tekrarlanabilir sürüm | Kaynakları, kilit dosyasını, örnekleri ve ham ölçümleri gözden geçirilmiş bir Git sürümünde sabitle. Windows ve Linux için otomatik test kur. | Temiz bir dizinden aynı sürüm derlenir. Rust ve Python testleri çalışır. Raporlar sürüm kimliğiyle eşleşir. |
| P0 · Kurtarma | Yazma, disk dolması, eşitleme ve dizin yayımlama adımlarında kontrollü hata üret. Ayrı bir deney ortamında gerçek güç kesintisi sınaması planla. | Her kesinti noktasında yeniden açılan veri eski veya tamamlanmış işlemle eşleşir. Aynı ölçüm iki kez uygulanmaz. Belirsiz sonuçlar açıkça raporlanır. |
| P0 · Dosya uyumluluğu | Biçim sürümünü ve gereken yetenekleri açıkça kaydet. Eski paketlerle hazırlanmış küçük örnek veritabanlarını sabitle. | Desteklenen dosya aynı RID ve sonuçlarla açılır. Desteklenmeyen sürüm veriyi değiştirmeden açıklayıcı hata verir. |
| P1 · Büyük veri | Önce 64 MiB, 256 MiB ve 1 GiB ile dene. Donanım izin verirse RAM’i aşan veri kullan. Yoğun veriyi, sayımı ve seyrek gözlemi ayrı ölç. | Açılış süresi, tepe bellek, gerçek aygıt trafiği, okuyucu oluşturma maliyeti ve p99 birlikte izlenir. Kaynak sınırı aşımında kontrollü hata verilir. |
| P1 · Gözlem depolaması | WAL’dan yüklenen büyük gözlemler için ihtiyaç anında blok okuma tasarımını dene. | Tek kayıt sorgusu, ilgisiz bütün gözlemleri belleğe almadan doğru sonucu üretir. Geri alma ve sürüm yalıtımı korunur. |
| P1 · Okuyucular | Satır metadatası ve indeksleri kopyalamanın maliyetini 1, 4 ve 16 okuyucuda ölç. Gerekirse değişmez sayfaları paylaş. | Okuyucu açılış süresi ve ek bellek raporlanır. Uzun okuma sırasında eski görünüm sabit kalır. |
| P1 · Sayısal doğruluk | Rastgele normalize vektörler, yaklaşık gösterimler, eşik sınırları ve farklı eksen sıraları için bağımsız referansları genişlet. | Hızlandırılmış ve tam değerlendirme aynı satırları döndürür. Sayısal farklar işlem bazında önceden belirlenen toleransı aşmaz. |
| P2 · Uyarlanabilir hesap | Hesap süresi, geçersizleşme sıklığı ve giriş boyutunu izleyerek mevcut sıklık kuralıyla karşılaştır. | Karar `profile` üzerinden açıklanır. Aynı iş yükünde toplam maliyet düşüyorsa yeni politika seçilir. |
| P2 · Ürünleştirme | Kurulumu, hata sınıflarını, bakım komutlarını ve çalışan tek bir uçtan uca örneği sürümle birlikte yayımlanabilir hale getir. | Yeni bir kullanıcı örneği temiz ortamda kurar, kayıt oluşturur, ölçer, kapatır ve geri açar. |

### İlk gerçek pilotu nasıl seçerdim?

Bir araştırma ekibinin hazır durumlarını ve deney parametrelerini alırdım. İlk gün yalnızca mevcut sonuçların yeniden üretildiğini kontrol eder, daha sonra önceden tanımlanmamış olasılık ve baz sorgularını eklerdim. Son adımda eski bir sürümden dal açar, bir ölçümü kaydeder ve yedekten geri dönüşü denerdim.

Bu pilotta üç soru belirleyici olur. Yeni bir bilimsel soru için kaç durum yeniden okunuyor? Eski bir sonuç hangi veri ve şema sürümüyle yeniden üretilebiliyor? Bir kesintiden sonra kullanıcı hangi işlemin kesin olarak tamamlandığını anlayabiliyor mu?

Bu cevaplar yeterince güçlü hale geldiğinde çoklu tablo veya daha fazla paralellik için gerçek kullanım ihtiyacına bakardım. Native derleme için önce işlemci profilinde yorumlayıcının belirgin maliyet oluşturmasını arardım. Dağıtık çalışmayı, tek makinede doğruluk ve dosya uyumluluğu güvenilir biçimde gösterildikten sonra ele alırdım. Devre çalıştırma ve genel amaçlı uygulama yürütme proje kapsamı dışında kalmalı.

## 10 · İki çalışan örnek

Örnekler [README’deki](README.md) Python kurulumu sonrası proje kökünden çalışır. İkisi de geçici dizin kullanır. Bu rapor hazırlanırken her iki kod parçası çalıştırıldı.

### Farklı sonuçlar, ortak olasılık hesabı

Her kontrolün ilk sayısı eşleşen satır sayısı, ikincisi ek blok okumasıdır. A hiçbir satır döndürmezken B iki satır döndürüyor. B’nin ek okuma yapmaması, yeniden kullanılan değerin son satır listesinden bağımsız olduğunu gösteriyor.

```python
from pathlib import Path
from tempfile import TemporaryDirectory
import numpy as np
from yalqun import Database

with TemporaryDirectory() as folder:
    db = Database.open(Path(folder) / "deney.ydb")
    try:
        schema = Path("examples/experiment.yql").read_text(encoding="utf-8")
        db.register(schema)
        for _ in range(2):
            db.execute("save", state=np.full(4, 0.5, complex), threshold=0.2)

        db.register(schema + """
        query A()=>Experiment when probability(state,|10>) > 0.5
        query B()=>Experiment when probability(state,|10>) < 0.8
        query set(id:rid,v:statevector<2>)=>Experiment(id).update(state:v)
        """)

        def check(name, **params):
            rows, profile = db.profile(name, **params)
            return len(rows), profile["state_reads"]

        assert check("by_probability", min=0.2) == (2, 0)
        assert check("A") == (0, 2)
        assert check("A") == (0, 0)
        assert check("B") == (2, 0)
        db.execute("change_threshold", id=1, value=0.6)
        assert check("B") == (2, 0)
        db.execute("set", id=1, v=np.array([0, 0, 1, 0], complex))
        assert check("A") == (1, 1)
    finally:
        db.close()
```

### Bell durumunda ortak örnekleme

İki koşullu alan aynı çekilişte aynı etiketi kullanır. Bu örnek açık görünüm, beklenen değer ve 64 ortak çekilişi bir arada denetler.

```python
from tempfile import TemporaryDirectory
import numpy as np
from yalqun import Database

with TemporaryDirectory() as folder:
    db = Database.open(folder)
    try:
        db.register_file("examples/bell.yql")
        v = np.array([1, 0, 0, 1], complex) / np.sqrt(2)
        rid = db.execute_in("global", "add", v=v)
        for label, expected in [("00", 10), ("11", 20)]:
            with db.transaction(label):
                row = db.execute("read")[0]
                assert row["value"] == row["other"] == expected
        mean = db.expected_value("read", rid, "state", "value")
        assert np.isclose(mean, 15)
        for label, row in db.sample_rows("read", rid, "state", 64, seed=7):
            assert label in ("00", "11")
            assert row["value"] == row["other"]
    finally:
        db.close()
```

## 11 · Kaynaklara hızlı erişim

- **Sistemi kurmak için** [README](README.md), [Python SDK](PYTHON_SDK.md) ve [Rust SDK](RUST_SDK.md).
- **Bir sorgunun davranışını anlamak için** [YQL](YQL_REFERENCE.md), [bağlam](STATE_CONTEXT.md), [koşullu depolama](CONDITIONAL_STORAGE.md) ve [matematik](QUANTUM_TYPES.md).
- **Motoru geliştirmek için** [mimari](ARCHITECTURE.md), [önbellek](DEPENDENCY_CACHE.md), [depolama biçimi](STORAGE_FORMAT.md) ve [işlemler](TRANSACTIONS.md).
- **Sonuçları denetlemek için** [ilerleme günlüğü](IMPLEMENTATION_PROGRESS.md), [teknik rapor](FINAL_REPORT.md) ve [ölçümler](BENCHMARKS.md).

*Yalqun Rozi’ye ve Uygur dilini yaşatanlara ithafen.*
