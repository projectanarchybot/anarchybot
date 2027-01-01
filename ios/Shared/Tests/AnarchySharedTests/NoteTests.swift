// What a quick note means and is kept as. The sentences are those of web/src/things/understand.test.ts.
import Foundation
import Testing

@testable import AnarchyShared

/// A Tuesday.
private let today = "2026-12-22"

private func spent(_ title: String, _ cents: Int64, _ day: String, _ category: String?, _ currency: String = "BRL")
    -> Understood
{
    .paid(kind: "expense", title: title, cents: cents, currency: currency, day: day, category: category)
}

private func owed(_ title: String, _ cents: Int64, _ day: String, _ category: String?, _ currency: String = "BRL")
    -> Understood
{
    .paid(kind: "bill", title: title, cents: cents, currency: currency, day: day, category: category)
}

private let portuguese: [(String, Understood)] = [
    ("paguei 180 de combustível ontem", spent("Combustível", 18_000, "2026-12-21", "transport")),
    ("gastei R$ 32,50 na padaria", spent("Padaria", 3_250, "2026-12-22", "market")),
    ("12 reais de café anteontem", spent("Café", 1_200, "2026-12-20", "eating")),
    ("comprei um presente 89,90 ontem", spent("Presente", 8_990, "2026-12-21", nil)),
    ("gasto de 50 no uber sábado", spent("Uber", 5_000, "2026-12-19", "transport")),
    ("conta de luz 214,90 vence sexta", owed("Conta de luz", 21_490, "2026-12-25", "home")),
    ("boleto da escola 980 em 10 dias", owed("Boleto da escola", 98_000, "2027-01-01", nil)),
    ("comprar café, ovos e pão", .entries(titles: ["Café", "Ovos", "Pão"], list: nil)),
    ("leite na lista de compras", .entries(titles: ["Leite"], list: "Compras")),
    ("protetor solar pra lista mala", .entries(titles: ["Protetor solar"], list: "Mala para Recife")),
    ("lembrar de ligar pra Bia amanhã", .reminder(title: "Ligar pra Bia", day: "2026-12-23")),
    ("pagar o aluguel dia 5", .reminder(title: "Pagar o aluguel", day: "2027-01-05")),
    ("dentista 30/12", .reminder(title: "Dentista", day: "2026-12-30")),
    ("ligar para o médico sexta", .reminder(title: "Ligar para o médico", day: "2026-12-25")),
    ("regar as plantas", .reminder(title: "Regar as plantas", day: nil)),
    // A number alone is not money.
    ("o apartamento é o 42", .reminder(title: "Apartamento é o 42", day: nil)),
]

private let english: [(String, Understood)] = [
    ("paid 40 dollars for lunch yesterday", spent("Lunch", 4_000, "2026-12-21", "eating", "USD")),
    ("spent $12.50 at the pharmacy", spent("Pharmacy", 1_250, "2026-12-22", "health", "USD")),
    ("20 € taxi the day before yesterday", spent("Taxi", 2_000, "2026-12-20", "transport", "EUR")),
    ("electricity bill 80 due friday", owed("Electricity bill", 8_000, "2026-12-25", "home", "USD")),
    ("add milk and eggs to the shopping list", .entries(titles: ["Milk", "Eggs"], list: "Shopping")),
    ("buy bread", .entries(titles: ["Bread"], list: nil)),
    ("remind me to call Bia tomorrow", .reminder(title: "Call Bia", day: "2026-12-23")),
    ("water the plants", .reminder(title: "Water the plants", day: nil)),
]

// It catches a sentence read differently from the web and Android: money, day, list or title.
@Test(arguments: portuguese) func aNoteInPortugueseIsRead(said: String, meant: Understood) {
    #expect(understand(said, language: "pt", today: today, lists: ["Compras", "Mala para Recife"]) == meant)
}

@Test(arguments: english) func aNoteInEnglishIsRead(said: String, meant: Understood) {
    #expect(understand(said, language: "en", today: today, lists: ["Shopping"]) == meant)
}

// It catches a category, a list or where a spending came from lost between the note and what is kept.
@Test func aNoteIsKeptAsTheThingsItMeans() {
    let spending = understand("gastei 32 reais no almoço", language: "pt", today: today)
        .things(list: "Compras", everybody: true) { _ in "Alimentação" }
    let bought = understand("comprar pão e leite", language: "pt", today: today)
        .things(list: "Compras", everybody: false) { _ in nil }

    #expect(spending.count == 1)
    #expect(spending.first?["kind"] == "expense")
    #expect(spending.first?["date"] == .text(today))
    #expect(spending.first?["data"]?["amount"]?["cents"] == .number(3200))
    #expect(spending.first?["data"]?["from"] == "written")
    #expect(spending.first?["data"]?["category"] == "Alimentação")
    #expect(bought.compactMap { $0["title"]?.string } == ["Pão", "Leite"])
    #expect(bought.allSatisfy { $0["list"] == "Compras" && $0["everybody"] == .flag(false) && $0["kind"] == "entry" })
    #expect(Set(bought.compactMap { $0["id"]?.string }).count == 2)
}
