# YalqunDB • Kalıcı biçim

Yalqun Rozi’ye ithafen. Kod [format.rs](src/format.rs), [storage.rs](src/storage.rs) ve [compaction.rs](src/compaction.rs) içindedir. Tüm çok baytlı sayılar little-endian. CRC32, crc32fast ile hesaplanır. Denetim kapsamı her kayıt için aşağıda verilmiştir.

## Sürüm ayrımı

`yalqun.manifest` dosyası tam 24 bayttır. Motor sabit uzunluğu okumadan önce doğrular. Başlık aşağıdaki sırayı izler.

| Bayt aralığı | Değer |
|---|---|
| 0..4 | ASCII YQMF |
| 4..6 | u16 manifest sürümü 1 |
| 6..8 | u16 WAL sürümü 2 |
| 8..10 | u16 segment sürümü 1 |
| 10..12 | u16 YQL söz dizimi sürümü 1 |
| 12..14 | u16 0x4c45, bayt sırası etiketi |
| 14..16 | u16 toplam uzunluk 24 |
| 16..20 | u32 zorunlu özellik maskesi 1. Bit 0 blok ve çerçeve CRC denetimi gerektirir. |
| 20..24 | Önceki 20 baytın CRC32 değeri |

Şema sürümü WAL içinde başarıyla yayımlanan Catalog ve eski Register kayıtlarının sayısıdır. Yeni sorgu veya alan eklemek dosya ve dil sürümlerini değiştirmez. Tanınmayan zorunlu alanlar Unsupported, hatalı CRC veya uzunluk Corrupt döndürür. Mevcut sözleşme günlük yazılmadan ve kesik kuyruk düzeltilmeden denetlenir.

## Günlük ve segment

Her `delta.wal` çerçevesi sırasıyla 4 bayt YQ02, u32 içerik uzunluğu, ilk 8 baytın u32 CRC32 değeri, UTF-8 JSON Delta ve yalnızca içeriğin u32 CRC32 değerini içerir. Tek Batch atomik işlem grubudur. Uzunluk 16 MiB ile sınırlıdır. Okuyucu uzunluk, başlık CRC ve mevcut dosya sınırını ayırma öncesi kontrol eder. Yazıcı sınırı aşan serileştirmeyi durdurur. Geçici JSON nesneleri ve işlem grubu toplam belleği bu boyuttan büyük olabilir.

`state.seg` başlıksızdır. Boyut bilgisi satırdaki Block alanında, blok genişliği WAL Layout kaydındadır. Varsayılan 256, geçerli değerler 1 ile 65536 arasında ikinin kuvvetleridir. Her genlik sırasıyla gerçek ve sanal iki f64 içerir. Bir blok min(2ⁿ, genişlik) adet complex128 genlik ve yalnız bu baytların u32 CRC32 değeridir. En düşük bit q[0] sağdadır. Makul vektör genişliği ve dosya sınırı açılışta, verinin CRC değeri erişimde sınanır. Üst biti işaretli fiziksel konum bir dizi 12 baytlık işaretçiyi gösterir. Her biri u64 blok adresi ve onun u32 CRC32 değeri. Mantıksal kimliklerin çevrilmesi için [depolama rehberine](STORAGE_FORMAT.md) bakın.

## Eski veri

Manifest bulunmayan ve iki dosyası mevcut olan eski dizin YQ01 kullanır. Yeni sürüm bu biçimde okumayı ve yazmayı sürdürür. Yeni oluşturulan dizinler YQ02 kullanır. Dolu YQ02 günlüğünün manifestini kaldırmak YQ01 kabulü sağlamaz. Boş günlükte sürüm kaybı ayırt edilemez. Eski dizini taşımak için açık işlem dışında `compact_into(yeni_dizin)` kullanın. Önce kaynağın tam yedeğini alın. Dönüşüm kaynak dosyaları değiştirmez. Yeni dizini doğrulayıp açık okuyucular kapandıktan sonra uygulamada dizin seçimini değiştirin. Eski motorla yeni dizini açmayın. Yarım kalan taşıma ve yayın sırası [RECOVERY.md](RECOVERY.md) içindedir.

`tests/fixtures/phase2.json` önceki yazıcıyla, `phase3.json` manifestli yazıcıyla üretilmiş küçük dosyaların tam bayt dizilerini içerir. Kimlik, karmaşık genlik, bit sırası ve filtre sonuçları iki SDK tarafından denetlenir.
