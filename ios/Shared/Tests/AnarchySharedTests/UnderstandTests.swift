// The quick note, with the sentences of the tests of the web (web/src/things/understand.test.ts).
import Testing

@testable import AnarchyShared

/// A Tuesday.
private let today = "2026-12-22"

private func paid(
    _ title: String, _ cents: Int64, _ day: String?, _ category: String? = nil, currency: String = "BRL",
    bill: Bool = false
) -> Understood {
    .paid(
        Understood.Paid(
            kind: bill ? "bill" : "expense", title: title, cents: cents, currency: currency, day: day,
            category: category))
}

private func listed(_ titles: [String], _ list: String? = nil) -> Understood { .entries(titles, list: list) }

private func reminder(_ title: String, _ day: String? = nil) -> Understood { .reminder(title, day: day) }

private let portuguese: [(String, Understood)] = [
    ("paguei 180 de combustível ontem", paid("Combustível", 18_000, "2026-12-21", "transport")),
    ("gastei R$ 32,50 na padaria", paid("Padaria", 3_250, "2026-12-22", "market")),
    ("12 reais de café anteontem", paid("Café", 1_200, "2026-12-20", "eating")),
    ("comprei um presente 89,90 ontem", paid("Presente", 8_990, "2026-12-21")),
    ("gasto de 50 no uber sábado", paid("Uber", 5_000, "2026-12-19", "transport")),
    ("conta de luz 214,90 vence sexta", paid("Conta de luz", 21_490, "2026-12-25", "home", bill: true)),
    ("boleto da escola 980 em 10 dias", paid("Boleto da escola", 98_000, "2027-01-01", bill: true)),
    ("comprar café, ovos e pão", listed(["Café", "Ovos", "Pão"])),
    ("leite na lista de compras", listed(["Leite"], "Compras")),
    ("protetor solar pra lista mala", listed(["Protetor solar"], "Mala para Recife")),
    ("lembrar de ligar pra Nina amanhã", reminder("Ligar pra Nina", "2026-12-23")),
    ("pagar o aluguel dia 5", reminder("Pagar o aluguel", "2027-01-05")),
    ("dentista 30/12", reminder("Dentista", "2026-12-30")),
    ("ligar para o médico sexta", reminder("Ligar para o médico", "2026-12-25")),
    ("regar as plantas", reminder("Regar as plantas")),
    // A number alone is not money.
    ("o apartamento é o 42", reminder("Apartamento é o 42")),
]

private let english: [(String, Understood)] = [
    ("paid 40 dollars for lunch yesterday", paid("Lunch", 4_000, "2026-12-21", "eating", currency: "USD")),
    ("spent $12.50 at the pharmacy", paid("Pharmacy", 1_250, "2026-12-22", "health", currency: "USD")),
    ("20 € taxi the day before yesterday", paid("Taxi", 2_000, "2026-12-20", "transport", currency: "EUR")),
    (
        "electricity bill 80 due friday",
        paid("Electricity bill", 8_000, "2026-12-25", "home", currency: "USD", bill: true)
    ),
    ("add milk and eggs to the shopping list", listed(["Milk", "Eggs"], "Shopping")),
    ("buy bread", listed(["Bread"])),
    ("remind me to call Nina tomorrow", reminder("Call Nina", "2026-12-23")),
    ("water the plants", reminder("Water the plants")),
]

@Test(arguments: portuguese)
func aNoteInPortugueseIsUnderstood(typed: String, meant: Understood) {
    #expect(understand(typed, language: "pt", today: today, lists: ["Compras", "Mala para Recife"]) == meant)
}

@Test(arguments: english)
func aNoteInEnglishIsUnderstood(typed: String, meant: Understood) {
    #expect(understand(typed, language: "en", today: today, lists: ["Shopping"]) == meant)
}
