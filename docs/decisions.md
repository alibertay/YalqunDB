# Tasarım 0.1 • 22 Aralık 2026

Kodlama öncesi öneriler. İlk çekirdekte tek yazıcı ve sıralı çağrılar yeterlidir.

1. Serializable varsayılsın. OCC için kayıt ve grup sürümlerine ek olarak okunan indeks aralıklarının değişimlerini commit kilidi altında doğrula. Aralık geçmişi yoksa indeksin tamamının sürümüne bak ve değiştiyse conflict döndür.
2. GLOBAL yazma aynı alanda farklı bir contextual değerle örtüşürse strict hata ver ve işlemi geri al. GLOBAL silme tüm görünümleri kaldırır.
3. Güçlü ref için kaynağın göründüğü her bağlamda hedef görünür olmalı. Kanıtlanamayan bağı reddet. Weak için görünmeyen hedef None döndürür.
4. SAMPLE ve MEASURE yeniden denemesi aynı kaynak sürümü ve aynı çekilişe bağlı kalsın. Sürüm değişirse conflict. Belirsiz commit otomatik tekrarlanmasın.
5. PyPI ve crates.io API'lerinde yalqun için 404 gözlendi. Yayından hemen önce adları yeniden kontrol et. [YDB](https://ydb.tech/docs/en/yql/reference/index) ile karışmaması için başlıklarda Yalqun Query Language kullan.

