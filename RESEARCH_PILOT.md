# YalqunDB · Çevrimdışı araştırma pilotu

Yalqun Rozi’ye ithafen. Bu akış dışarıdan sağlanan bir durumun tekrar sorgulanmasını sınar. Dahili sentetik pilot tamamlandı. Gerçek bir araştırmacıdan geri bildirim alınmadı.

## Deneme

Kurulu yerel `yalqun` wheel'i ve NumPy ile proje kökünde çalışın. `input.npy` size ait, önceden üretilmiş, tek boyutlu bir durum olsun. Dosyayı `benchmarks/data/` altında tutabilirsiniz. Bu dizin ve `benchmarks/raw/` Git dışında bırakılır. Dosya ve sonuçlar bu komutla ağ üzerinden paylaşılmaz.

```powershell
python benchmarks/research_pilot.py benchmarks/data/input.npy benchmarks/raw/my-results.csv --qubit 1 --thresholds 0.4 0.7
```

- Tip complex64 veya complex128, uzunluk 2ⁿ, 1 ≤ n ≤ 20. q[0] en sağdaki bittir. NumPy dizisini bu sıraya getirin. Ölçüm sayımlarından faz oluşturulmaz.
- Sürücü pickle açmaz. Girdi normunun 1'den farkı complex64 için 10⁻⁶, complex128 için 10⁻¹² sınırını aşarsa durur. Kabul edilen girdiyi hafızada birim norma getirir ve özgün normu raporlar.
- Vektörü bir kez geçici veritabanına kaydeder. Yeniden açtıktan sonra X+ ve Y+ filtrelerini ekler. Sonraki adımlar yalnız eşiği değiştirir. Son filtre sonuçlarını tekrar açılışta doğrular.
- NumPy referansı ile mutlak hata sınırı 10⁻¹¹. Tam eşik çevresindeki satırlar `near_boundary` ile işaretlenir. Sayısal olarak ayırt edilemeyen sınırda seçimin diğer sistemde birebir eşleşmesi beklenmez. Motorun kendi olasılığı için katı `>` kuralı her satırda denetlenir.
- CSV yalnız yeni dosyaya yazılır. Girilen genlikler dışarı aktarılmaz. Olasılıkların kendisi de hassas olabilir. Çıktıyı paylaşma kararı araştırmacıya aittir.
- Bu sürücüde NumPy referansı için tam vektör kullanılır. GiB düzeyindeki blok deneyinin komutları [ayrı rehberdedir](benchmarks/README.md).

## Katılımcı değerlendirme formu

1. Kullanılan platformu, SDK sürümünü ve kübit sayısını belirtin. Ham durum veya kişisel bilgi eklemeyin.
2. Hangi baz, kübit ve eşiklerde bağımsız referansla fark oluştu? Varsa farkın mutlak değerini ve `near_boundary` işaretini kaydedin.
3. Eşik değişince `blocks` değeri sıfır mıydı? Kapatıp açma sırasında beklenmeyen sonuç oluştu mu?
4. Yeni kayıtlı sorguyu eklerken en fazla zaman alan adım hangisiydi? Tekrar kullanımı engelleyecek bir eksik var mı?
5. Geri bildirimin hangi bölümünün paylaşılmasına izin verdiğinizi belirtin. Bu form otomatik olarak gönderilmez.
