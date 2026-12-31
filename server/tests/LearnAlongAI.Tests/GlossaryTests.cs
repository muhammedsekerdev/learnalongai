using LearnAlongAI.Domain;

namespace LearnAlongAI.Tests;

public class GlossaryTests
{
    private static readonly Glossary Turkish = new("tr",
    [
        new Term("tr", "değer tipi", "Value Type", true, "valyu tayp"),
        new Term("tr", "değer", "Value", true),
        new Term("tr", "yığın", "Heap", false),
        new Term("en", "value", "worth", true),
    ]);

    [Theory]
    [InlineData("Bir değer tipi nedir?", "Bir Value Type nedir?")]
    [InlineData("Değer Tipi ve DEĞER TİPİ", "Value Type ve Value Type")]
    [InlineData("değer tipinin kopyası bir değer tipidir", "Value Type'ın kopyası bir Value Type'tır")]
    [InlineData("değer tipinde, değer tipini, değer tipine, değer tipiyle", "Value Type'ta, Value Type'ı, Value Type'a, Value Type'la")]
    [InlineData("değer tipleri, değer tiplerinin, değer tiplerinde", "Value Type'lar, Value Type'ların, Value Type'larda")]
    [InlineData("değerler, değerin, değere, değeri, değerden", "Value'ler, Value'nin, Value'ye, Value'yi, Value'den")]
    [InlineData("değerini, değerinde, değerlerinin", "Value'sini, Value'sinde, Value'lerinin")]
    // Other words that only begin or end alike.
    [InlineData("değerlendirme, değerli, eşdeğer", "değerlendirme, değerli, eşdeğer")]
    [InlineData("`değer tipi` ve değer", "`değer tipi` ve Value")]
    [InlineData("yığın ve yığında", "Heap ve yığında")]
    [InlineData("value", "value")]
    public void Puts_the_terms_in(string text, string expected) => Assert.Equal(expected, Turkish.Apply(text));

    [Fact]
    public void What_a_term_put_in_is_not_changed_again()
    {
        var glossary = new Glossary("en", [new Term("en", "heap", "stack", true), new Term("en", "stack", "heap", true)]);
        Assert.Equal("The stack's heaps", glossary.Apply("The heap's stacks").Replace("  ", " "));
    }

    [Fact]
    public void Counts_words_and_pairs_that_stand_side_by_side() =>
        Assert.Equal(["değer", "tipi", "değer tipi", "ısı", "değer"], Glossary.WordsAndPairs("Değer tipi, ISI. `kod` değer", "tr"));
}
