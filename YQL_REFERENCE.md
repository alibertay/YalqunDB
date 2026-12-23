# Yalqun Query Language • Başvuru

[Temel dosya](examples/experiment.yql) ve [koşullu dosya](examples/bell.yql) tam kayıt birimleridir. UTF-8 dosyada ASCII tanımlayıcılar ve küçük harfli anahtar kelimeler kullanın. Sorgu adı dışında çalışma anında serbest sorgu metni kabul edilmez.

## Alanlar ve fonksiyonlar

`rid`, `bool`, `i64`, `f64`, `probability`, `statevector<n>` desteklenir. `stored parent:ref` aynı tabloya güçlü RID bağıdır. `stored` doğrudan veya hesaplanmış, `virtual` ve `adaptive` hesaplanmış alan belirtir. `fn(new) => ...` içindeki alan adlarını `new.` ile niteleyin. Hesaplanan alana yazmak yasaktır.

```text
function identity(x:i64) -> i64 => x
condition enough(p:probability, cutoff:probability) => p >= cutoff
```

Sabitler tamsayı, ondalık, true ve false olabilir. Sayısal karşılaştırmalar >, >=, <, <= ve ==. Parantezler önceliği değiştirir. `and`, `or` öncesinde bağlanır. Her grup soldan sağa kısa devre yapar. Fonksiyon ve koşul gövdeleri saf ifade alt kümesidir. Döngüler ve harici I/O yoktur.

## Sorgular

```text
query phase()=>Experiment when probability(state,q[1],basis:X,result:+)>0.90 select @rid
query pair(min:f64)=>Experiment when expectation(state,Z(0)*Z(1))>=min
query both()=>Experiment when probability(state,|00>) > 0.9 and probability(state,|11>) > 0.8
@index(manual) query subset()=>Experiment when q[0] == 1 select @rid,p00
query remove(id:rid)=>Experiment(id).delete()
```

Bu tanımları temel dosyaya ekleyin. SELECT yoksa sonuç @rid olur. Alan sırasına güvenmeyin. RID sırası artandır. Tam vektörü SELECT ile döndürmek yerine SDK'nın state metodunu kullanın. probability ve marginal_probability için eksenleri sırayla verin. İlk eksen sonuç etiketinin sağ bitidir. expectation ve variance Pauli çarpımlarını kabul eder. norm ve shannon tek durum alır. Diğer matematik işlemlerinin kapsamı [tür belgesinde](QUANTUM_TYPES.md).

`@index(auto)` uygun kayıtlı olasılık eşiğine sıralı indeks seçer. `@index(none)` tarama kullanır. `@index(manual)` parametresiz filtrelerde ilk başarılı okumadan itibaren görünür RID aralıklarını tutar. Koşullu yazmada kapsamı SDK belirler. `update first`, `update all`, `otherwise` örneği [README](README.md) içinde.

## Sütun, kısmi indeks ve örneklenmiş sorgu

```text
table Run {
    stored raw:observation<2>
    stored rank:i64 default 0
    virtual p:probability=fn(new)=>probability(new.raw,|11>)
    conditional value:i64 {when q[0]==0=>10 when q[0]==1=>20}
}
index high on Run when p>=0.5
query add(v:observation<2>)=>Run.insert(raw:v)
query candidates(n:i64)=>Run when p>=0.5 and (rank>=n or q[1]==1) select @rid,p
query draw(src:rid,s:i64)=>Run when sample(src,raw,s) select @rid,value
```

Kayıtlı indeksteki ifade sorgu filtresinin tamamıyla veya ilk `and` terimiyle aynı tipli düğüme inerse RID aralıkları paylaşılır. Parametreli son ek her seferinde değerlendirilir. `@index(none)` ikisini de atlar. Görünüm ve katalog sürümü indeks kimliğine dahildir. Yalnız tanım kalıcıdır.

`sample` filtre başında bir kaynak RID parametresi, sütun adı ve isteğe bağlı negatif olmayan i64 tohum parametresi alır. Tohum verilmezse motor bir tane seçer. Devamında `and` ve isteğe bağlı koşul kullanılabilir. Z etiketini sorgu başına bir kere çeker. Aynı anda sabit bağlam seçmek Context hatasıdır. Bu SELECT kaynak durumunu değiştirmez.

`entropy` von Neumann entropisini, `purity` saflığı, `shannon` Z dağılımının Shannon entropisini verir. Gözlem sütununda desteklenmeyen işlemler Unsupported döndürür. `default` ile i64, f64, probability ve bool yazılabilir sütunları başlatılabilir. Kalıcı varsayılanlar sonradan değiştirilemez.

## Olasılık koşullarında çıkarım

```text
query excluded()=>Experiment when probability(state,|00>)>0.39 and probability(state,|01>)>0.39 and probability(state,|10>)>0.25
```

İlk iki koşul doğruysa farklı Z sonuçları için gereken toplam 1,03'ü aşar. Normalleştirilmiş bir yoğun durumda son hesap atlanır ve satır elenir. `or` zincirlerinde daha önce yanlış olan koşulların tersleri kullanılır. Aynı sonucun birden çok sınırından yalnız en güçlüsü toplama katılır. Eşitlik, açık ve kapalı eşiklere göre korunur.

Alan, baz, eksenlerin sırası ve sonuç genişliği uyuşmalıdır. Farklı sonuçların toplamı için çıkarım Z ile sınırlıdır. Sayım, dağılım ve complex64 gözlem noktalarında doğrulama toleransı ve bildirilen hatalar hesaba katılır. Bildirilen hata tek başına doğruluk kanıtı oluşturmaz. Sınıra yakın veya desteklenmeyen durumda normal hesaplama yapılır. `explain` olası kanıtları, `profile` çalışma sırasında atlanan terim sayısını gösterir. [Karşılaştırma testleri](tests/chains.rs).
