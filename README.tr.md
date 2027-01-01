<p align="center"><img src="claude/assets/logo.svg" width="88" alt="LearnAlongAI logosu"></p>
<h1 align="center">LearnAlongAI</h1>
<p align="center"><b>Yapay zekâ kodunu yazarken öğren.</b></p>
<p align="center">
  <a href="README.md"><img src="docs/readme/en.svg" alt="English"></a>
  <a href="README.tr.md"><img src="docs/readme/tr-on.svg" alt="Türkçe"></a>
</p>

Kodu Claude yazar, LearnAlongAI sana o kodla ilgili kısa bir soru sorar. Bildiklerin beceri ağacında büyür, unutmadan önce yeniden sorulur.

![Solda yeni kodla ilgili bir soru, sağda beceri ağacı](docs/readme/tr.png)

## Claude'a kur

Claude masaüstü uygulaması ve [Claude Code](https://code.claude.com/docs/en/setup) 2.1.292 ya da daha yenisi gerekir.

**1.** Terminalde şunu çalıştır:

```
claude plugin install learnalongai --marketplace muhammedsekerdev/learnalongai
```

**2.** Claude masaüstü uygulamasının Code sekmesinde **yeni bir oturum** aç.

**3.** `/learnalongai` yaz ve bir roadmap seç.

Bu kadar. Claude'a biraz kod yazdır, ilk soru gelir.

> Kurulumda, eklentinin araç çağrılarını değiştirebileceğine dair bir uyarı çıkar. Değiştirmez: yalnızca Claude'un değiştirdiğini, değişiklikten sonra okur.

## Neler var

- **Roadmap'ler:** .NET, Laravel, Python, Go, SQL, Backend ve Yazılım Mimarı, Junior'dan Senior'a.
- **Yapay zekâ masrafı yok:** sorular önceden hazırlandı, token harcamaz.
- **Ertele:** 5 dakikadan bir aya kadar soru gelmez.
- **İstersen GitHub ile gir (şimdilik yalnızca Windows'ta):** ilerlemen bütün editörlerinde ortak olur, herkese açık [sıralamada](https://learnalongai.muhammedseker.net) yerin olur.

## Kodun sende kalır

Kodun, dosya adların ve promptların hiçbir yere gönderilmez. `.env` ve anahtar dosyaları atlanır. [Gizlilik](https://learnalongai.muhammedseker.net/privacy/)

## Diğer editörler

VS Code ve JetBrains IDE'leri yakında geliyor.

---

[Sorun bildir](https://github.com/muhammedsekerdev/learnalongai/issues) · [Geliştiriciler için (İngilizce)](docs/DEVELOPING.md) · [MIT Lisansı](LICENSE)
