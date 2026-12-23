# Durum bağlamı

`Context::basis("01")` iki bit genişliğinde açık bir etikettir. Sağdan başlayan q[0] 1, q[1] 0 olur. Baştaki sıfırlar korunur. En fazla 40 bit kabul edilir. Bağlam bir dağılım değildir. Açık bir etiket, genliği sıfır olsa da kavramsal bir görünüm seçebilir.

`Scope::At(c)` sorguya ve aynı satırdaki bağımlılıklara taşınır. `SharedDatabase::transaction` sabit kapsamlı bir Session verir. Python'da `with db.transaction("01")` boyunca execute o görünümü kullanır. İşlem bitince kapsam kaldırılır. Ayrı işlemler kilit altında sıralanır.

Tablo gövdesinde `visible when q[1] == 0` ve `exists when q[0] == 1` birlikte sağlanmalıdır. Alanın sonuna `visible when q[0] == 1` eklenebilir. Bir sorgu görünmeyen alanı doğrudan kullanırsa satır sonuçtan çıkar. Bu kurallar erişim yetkilendirme sistemi değildir. SDK'nın doğrudan durum ve tarihçe metotları temel kaydı inceler.

`conditional` belirtilen kaynak RID'nin Z dağılımını kullanır ve sadece sıfırdan büyük, görünür olasılıkları döndürür. `all_values` aynı i64 değerlerin kütlelerini toplar. Görünürlük sınırlıysa toplam 1'den küçük olabilir. `expected_value` ve `sample_rows` görünür kütleye göre normalize eder. Sıfır kütlede Probability hatası verir. Örneklenen satırın tüm alanları aynı etiketi paylaşır. `when_sample` kaynak RID ve alanından tek bir etiket çekerek kayıtlı sorguyu bu kapsamda çağırır. Örneklenen Context içinde sampled bayrağı aktiftir.

## Durumdan seçilen işlem

Rust’ta `sampled_transaction(id, field, seed, f)`, Python’da `with db.sampled_transaction(rid, field, seed=7) as label` işlem başlamadan aynı kilit altında tek Z etiketi seçer. Python etiketi baştaki sıfırlarla metin olarak döndürür. Rust `Context::sampled()` örneklenmiş etiketi ayırt eder. İşlemin tüm normal sorguları aynı etiketi kullanır.

`observation<n>` için sayım ve seyrek veri yalnız bulunan sonuçları dolaşır. `existence_probability`, `sample_rows` ve `expected_value` bu sütunlarda da çalışır. Tek RID'ye bağlı koşullu toplama sorgusunda @rid seçmek isteğe bağlıdır.

`distribution` skaler değerleri birleştirir. +0.0 ve −0.0 aynı sonuçtur. `expected_value` bool, i64, f64 ve probability alanlarını kabul eder. Bool true değeri 1 olur. `all_values` i64 için korunmuştur.
