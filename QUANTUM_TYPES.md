# Kuantum veri tipleri ve matematik

Ana durum 1–40 qubit genliklerinden oluşan, boyutu 2ⁿ olan yoğun complex128 vektördür. Sonlu bileşenler ve norm karesi için mutlak 1e-12 toleransı aranır. Ayrılan bellek ve disk pratik sınırı belirler. 40 qubit 16 TiB ham veri gerektirir. Yükleme ve nokta okuması için ayrıca [depolama biçimine](STORAGE_FORMAT.md) bakın.

## İşlemler

- amplitude tek bir karmaşık katsayıyı verir. Hesaplama bazında probability genliğin mutlak değerinin karesidir. Norm Öklid normudur. İç çarpım ilk argümanın eşleniğini alır.
- marginal_probability seçilen eksenlerde baz vektörleriyle iç çarpım alır, seçilmeyen eksenler üzerinde olasılıkları toplar. İlk eksen en düşük sonuç bitidir. Y artı vektörü (1,i)/√2. Custom iki ortonormal tek-qubit ket ister. Aynı baz seçilen her eksende uygulanır.
- Observable::Sum gerçek katsayılı Pauli tensör çarpımlarını doğrudan genliklere uygular. Bir çarpımda bir qubit en çok bir kez geçer. Hermitian matriste boyut, sonluluk ve eşlenik simetri sınanır.
- Beklenti ⟨ψ|A|ψ⟩, varyans ‖Aψ−⟨A⟩ψ‖², correlation simetrik bağlı kovaryans Re⟨Aψ|Bψ⟩−⟨A⟩⟨B⟩. Koşullu klasik beklenti [bağlam belgesinde](STATE_CONTEXT.md) ayrı tanımlıdır.
- Saf fidelity |⟨ψ|φ⟩|². Karışık fidelity Tr(√(√ρ σ √ρ))². Density::new için Hermitiklik, iz ve özdeğerlerin negatif olmama koşulu doğrulanır. Kullanıcı toleransı 0–1e-6. Purity Tr(ρ²).
- Shannon entropisi ölçüm dağılımının, von Neumann entropisi yoğunluk matrisi özdeğerlerinin −Σp log₂ p değeridir. Sıfır terimler atlanır. partial_trace listelenen qubit'leri tutar. Saf durumun alt sistem dolaşıklık entropisi bu indirgenmiş matrisin von Neumann entropisidir.
- sample durumu değiştirmez. measure seçilen sonucu projekte eder, normalize eder ve özgün koordinatlara geri döner. Boş eksenle kalıcı ölçüme izin verilmez.

## Ek gözlemler

Rust `Observation` nesnesi RID'ye isimle eklenen değişmez bir gözlemdir. Türü Payload varyantı belirler. `Representation` ile doğrulama, destek denetimi, olasılık ve uygun tiplerde genlik erişimi sağlanır. Aynı veri `observation<n>` olarak da yazılabilir. Ana statevector sütununa otomatik dönüşüm yapılmaz.

| Temsil | Kapsam |
|---|---|
| Dense ve Single | Complex128 ana durum, ayrıca complex64 gözlem. Single norm karesi toleransı 1e-6. |
| Sparse | U64 indeksli sıfır olmayan genlikler. |
| Counts ve Distribution | Frekans veya doğrudan olasılık. Faz ve genlik için Unsupported. |
| Mixed | Doğrulanmış yoğunluk matrisi. Z olasılığı diyagonal elemandır. |
| ZStabilizer | Bağımsız işaretli tek-qubit Z üreteçleriyle sınırlı. |
| Mps | Açık sınır, iki matris/site, en düşük qubit önce, bağ boyutu en fazla 512. |
| Product | Ayrık normalize faktörlerin tensör ağı. Bağlı ağlar için ayrıca Network kullanılabilir. |

Yaklaşım varsayılan olarak kapalıdır. Sağlanan MPS için atılan ağırlık ve en büyük bağ boyutu kaydedilebilir. Bu kullanıcı metadatası küresel hata sınırı sağlamaz. Kayıplı otomatik dönüştürme yoktur. İndirgenen matris boyutu en fazla 1024. Tam vektör gerektiren işlemlerin ayrıca bellek maliyeti vardır.

## Yeni gösterimler ve sınırlar

- Stabilizer her qubit için bir bağımsız, karşılıklı değişmeli üreteç ister. `Generator {x,z,negative}` işareti ve Pauli maskelerini taşır. Operatör (−1)^negative i^popcount(x & z) X^x Z^z olarak tanımlıdır. X sütunlarının eliminasyonundan kalan Z koşulları desteği belirler. Destekteki olasılık 2^(−rank X) olur. Küresel faz verilmediğinden genlik erişimi desteklenmez.
- Network tipinde her site bir fiziksel qubit taşır. Her ikili bağ iki farklı sitede geçer. Bağ numaraları sıfırdan başlar ve kesintisizdir. Düz dizide düşük bit fiziksel değerdir, ardından bonds sırasındaki bitler gelir. Doğrudan toplamla hesaplanan ağda site ve bağ sayılarının toplamı en çok 22 olabilir.
- `observation<n>` sonuç olasılığı, Z marjinali, Z örnekleme ve Shannon hesabı sunar. Sayım veya dağılımda kuantum saflığı ve von Neumann entropisi Unsupported döndürür. Saf gösterimde bunlar sırasıyla 1 ve 0 olur. Ölçümle kalıcı güncelleme ve tarihçe yoğun statevector sütununda desteklenir.
- `dense::validate_with_tolerance` giriş denetimi için 0–1e-6 aralığını kabul eder. Dense saklama ve ona dayalı ispatlar 1e-12 sınırını korur. MPS kesme bilgisinden küresel hata türetilmez.

## Hata tahminleri

`with_estimates` ile sonuç bazında bildirilen Z olasılığı mutlak hata tahminleri kaydedilir. Her sonuç indeksi genişliğe sığmalı, tahmin sonlu ve 0–1 aralığında olmalıdır. Doğrulama tahminin doğruluğunu kanıtlamaz. Tahminler otomatik çıkarıma katılmaz. Kesme ağırlığı ile ayrı tutulur. MPS için bildirilen azami bağ boyutu matriste görülen boyutları kapsamalıdır.
