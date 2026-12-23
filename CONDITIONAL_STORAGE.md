# Koşullu depolama

Veri modeli bir RID, temel satır ve her etiket için değişen alanlardan oluşur. Koşullu tablolarda kapsam belirtilmeden yapılan yazma Context hatasıdır. `global` bütün görünümleri, bit etiketi yalnız o görünümü hedefler. Bağlamsal insert yalnız seçili görünümde bulunur. Bağlamsal delete görünüm işareti, global delete kalıcı satır işareti bırakır. RID yeniden kullanılmaz.

`conditional` varsayılan olarak sıralı kurallar kullanır. İlk eşleşen dal seçilir. `explicit` tam bit etiketleri ister. Hiçbir kural eşleşmezse Context döner. `stored conditional` her dalın sonucunu dahili stored alanında tutup okumada seçer. `virtual conditional` ve yalın conditional okumada değerlendirilir. Kalıcı dallar sanal alanlara bağlı olamaz. [Bell örneği](examples/bell.yql).

Aynı etiket ve alandaki farklı değerler için strict hata, first mevcut, last yeni, priority daha yüksek öncelik ve merge_max sayısal maksimum kullanır. Eşit öncelikli farklı değerler çakışır. GLOBAL güncelleme aynı alanın farklarıyla aynı politika altında birleşir. Yeni temel değer kazandığında örtüşen fark kaldırılır. Genel kullanıcı merge fonksiyonu kabul edilmez.

İndeksler temel kaydın olasılığına göre kurulur. Bağlam varken temel aralık indeksi yerine görünüm doğrulaması yapılır. Koşullu RID aralıkları yazmada geçersiz olur. Aynı tabloda ref hedef silmeyi kısıtlar. Görünürlüğü kısıtlı hedeflere GLOBAL bağ kurulmasında ihtiyatlı ret uygulanır. Çapraz tablo ve sahiplik ilişkileri bulunmaz.

## Güncel yazma ve indeks davranışı

Satırda etkin bağlamsal fark veya silme işareti varsa UPDATE ve DELETE için kapsamı açıkça seçin. Temel değerle aynı değeri yazmak da mevcut farklarla çakışma denetiminden geçer. Bağlamsal güncelleme, değişen girdilerin bağımlı hesaplarını okuma görünümünde geçersiz kılar. UPDATE koşulları değişim öncesi görünümde sanal ve koşullu alanları kullanabilir.

`index isim on Tablo when ifade` kısmi indeks tanımıdır. İlk başarılı sorgu eşleşen RID'leri kapalı aralıklar halinde kaydeder. Aynı ifade farklı sorgular arasında paylaşılır. En çok 64 görünüm tutulur. Yazma, geri alma veya geçiş sonrasında gerekirse yeniden kurulur. [Karşılaştırma testleri](tests/graph.rs).
