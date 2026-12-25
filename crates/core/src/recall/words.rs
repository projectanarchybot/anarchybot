//! The words of a message that may find something: without those every sentence has, each with
//! the other ways it may be written, in Portuguese and in English.

use std::{
    collections::{HashMap, HashSet},
    sync::LazyLock,
};

use anarchy_store::plain;
use jiff::{ToSpan, civil::Date};

/// Words of one message that are looked for, the longest ones when there are more.
const MOST_WORDS: usize = 10;
/// Characters of a message that are read for its words.
const READ: usize = 2_000;

/// Words too usual to find anything by.
const USUAL: &str = "a o as os um uma uns umas de do da dos das em no na nos nas por pelo pela para \
    pra pro com sem sob sobre entre ate apos e ou mas se que quem qual quais quando quanto quanta \
    quantos quantas onde como porque pois entao tambem so ja ainda nao sim mais menos muito muita \
    pouco bem mal aqui ai la ali isso isto aquilo esse essa este esta aquele aquela meu minha meus \
    minhas seu sua seus suas nosso nossa dele dela eu tu voce ele ela eles elas me te lhe mim ti \
    si ser sou es somos sao era eram foi foram sera estar estou estamos estao estava ter tenho \
    tem temos tinha ha haver vou vai vamos vao ir fui fazer faz faco fiz feito fica ficar pode \
    posso podemos poder podia quero quer queria preciso precisa devo deve saber sei sabe ver vejo \
    olha dar dou dizer diz manda mandar passa passar lembra lembrar ajuda ajudar favor obrigado \
    obrigada oi ola bom boa dia noite tarde manha certo ok beleza legal otimo agora depois antes \
    sempre nunca outro outra outros outras mesmo mesma cada algum alguma alguns nenhum todo toda \
    todos todas coisa vez deixa vc tb pq qdo gente ne \
    the an of to in on at for with without from by about between until after before and or but if \
    that this these those who what which when where how why because so also just already still not \
    no yes more less very much many little well here there it its he she they them his her their \
    my your our me you we us be is am are was were been being have has had do does did done can \
    could will would shall should may might must need want know see get got give say tell send \
    let please thanks thank hi hello good morning night ok okay now then always never other each \
    some any all every thing time some one up out over again back \
    continua continuar continue repete repetir repeat gostei adorei perfeito perfect acho think \
    mind pago paga pagar pagou pay paid hora horas toma tomo tomar take maior menor melhor bigger \
    best curto curta longo longa shorter longer";

/// Words that stand for the same thing.
const ALIKE: &[&str] = &[
    "carro veiculo automovel car vehicle",
    "moto motocicleta motorbike motorcycle",
    "bicicleta bike bicycle",
    "filho filha crianca menino menina cacula guri moleque son daughter child kid children boy \
        girl lad",
    "esposa esposo mulher marido companheiro companheira parceiro parceira wife husband partner \
        spouse",
    "mae mamae mom mum mother",
    "pai papai dad father",
    "irma irmao mana mano sister brother sibling",
    "medico medica doutor doutora dr dra pediatra doctor physician gp",
    "veterinario veterinaria vet",
    "dentista odontologista dentist",
    "professor professora prof teacher tutor",
    "remedio medicamento comprimido analgesico antibiotico medicine medication pill meds tablet \
        drug",
    "apartamento apto flat apartment",
    "trabalho emprego servico escritorio job work office",
    "escola colegio school",
    "cachorro cao cadela cachorrinho dog puppy pup",
    "gato gata cat kitten",
    "dinheiro grana money cash",
    "boleto fatura bill invoice",
    "viagem viajar ferias passeio trip travel holiday vacation",
    "aniversario niver parabens birthday bday",
    "mercado supermercado feira compras groceries shopping supermarket",
    "comida racao refeicao food meal",
    "academia ginastica malhar gym workout",
    "reuniao encontro meeting appointment",
    "celular telefone fone phone mobile",
    "computador notebook laptop computer",
    "aluguel locacao rent lease",
    "presente lembrancinha gift present",
    "aula curso class course lesson",
    "natacao piscina nadar swim swimming pool",
    "danca bale dance ballet",
    "limpeza faxina higienizar higiene sanitizar cleaning cleaner sanitise sanitize",
    "seguro cobertura insurance cover",
    "conserto reparo oficina manutencao repair garage service",
    "combustivel gasolina etanol diesel abastecer tanque fuel petrol",
    "habilitacao cnh carteira licence license",
    "pneu roda tire tyre wheel",
    "endereco rua address street",
    "energia luz eletricidade electricity power",
    "internet wifi broadband",
    "imposto tributo declaracao declarar tax",
    "contador contabilidade escrituracao accountant bookkeeper",
    "dipirona metamizol novalgina",
    "verme vermifugo dewormer wormer",
    "praga barata inseto dedetizacao dedetizar pest cockroach",
    "time clube torcida torcer team club",
    "estacionar estacionamento garagem vaga parking",
    "fiscalizacao vigilancia inspecao inspection",
    "devolver devolucao trocar refund",
    "divida devendo debt owe",
    "aposentadoria previdencia pension retirement",
    "poupanca reserva savings",
];

/// Words that go with one another without standing for the same: what has one of them may be what
/// is asked by another, less surely.
const NEAR: &[&str] = &[
    "medico consulta clinica exame doctor appointment clinic",
    "doente dor febre mancando machucado vomitando medico veterinario sick hurt fever limping vet",
    "escola aula professor turma school class teacher",
    "carro tanque pneu placa oficina estacionamento garagem car",
    "cachorro gato racao bicho pet dog cat",
    "leite lactose sorvete queijo iogurte milk dairy cheese yogurt",
    "amendoim castanha noz peanut nut",
    "jantar almoco cozinhar prato dinner lunch cook meal",
    "apartamento predio condominio sindico portaria vizinho building neighbour",
    "encomenda entrega pacote delivery parcel",
    "viagem passagem pousada hotel mala passaporte flight luggage passport",
    "musica instrumento violino piano ensaiar music instrument violin rehearse practice",
    "banco conta cartao fatura bank account card statement",
    "roupa camisa calca uniforme sapato tenis tamanho clothes shirt shoes trainers size",
    "oculos grau vista enxergar olhos glasses eyes sight",
];

/// Endings taken off a word to find what it comes from, the longest first.
const ENDINGS_OFF: &[&str] = &[
    "amentos", "imentos", "amento", "imento", "acoes", "icoes", "acao", "icao", "ancas", "anca",
    "mente", "ando", "endo", "indo", "ados", "adas", "idos", "idas", "ing", "ies", "ado", "ada",
    "ido", "ida", "oes", "ais", "ed", "es", "ar", "er", "ir", "ao", "os", "as", "al", "ou", "a",
    "o", "e", "s", "y",
];
/// Endings put on what is left, which are the other ways the word may be written.
const ENDINGS_ON: &[&str] = &[
    "", "a", "o", "e", "s", "as", "os", "es", "al", "ais", "ar", "er", "ir", "ou", "ei", "am",
    "em", "ado", "ada", "ados", "adas", "ido", "ida", "ando", "endo", "indo", "amento", "amentos",
    "imento", "acao", "acoes", "ao", "oes", "anca", "ancas", "ing", "ed", "ers", "y", "ies",
];

const WEEK: [[&str; 2]; 7] = [
    ["segunda", "monday"],
    ["terca", "tuesday"],
    ["quarta", "wednesday"],
    ["quinta", "thursday"],
    ["sexta", "friday"],
    ["sabado", "saturday"],
    ["domingo", "sunday"],
];

/// A word as it is looked for.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Word {
    /// As typed, in small letters and without accents.
    pub(crate) typed: String,
    /// The ways it may be written in what is kept, the typed one among them.
    pub(crate) forms: Vec<String>,
    /// Which of the words that stand for the same it is one of.
    pub(crate) kind: Option<usize>,
    /// What goes with it, in the ways it may be written.
    pub(crate) near: Vec<String>,
    /// It names a day, as "tomorrow" does, and not what is asked about.
    pub(crate) day: bool,
}

/// The words of a message, without the usual ones. `today` is the day of who wrote it.
pub(crate) fn of(text: &str, today: Date) -> Vec<Word> {
    let mut found: Vec<Word> = Vec::new();
    let mut asked_to = false;
    for typed in tokens(text).map(|(word, _)| word) {
        // "Me conta" asks to be told: no bill nor account is meant.
        let told = asked_to && typed == "conta";
        asked_to = typed == "me";
        if told {
            continue;
        }
        let word = match days_from(&typed) {
            Some(days) => day_of(typed, today, days),
            None if typed.chars().count() < 2 || usual(&typed) => None,
            None => Some(named(typed)),
        };
        if let Some(word) = word
            && !found.iter().any(|one| one.typed == word.typed)
        {
            found.push(word);
        }
    }
    // Stable, so that what is kept is still in the order it was written.
    if found.len() > MOST_WORDS {
        let mut lengths: Vec<usize> = found.iter().map(|word| word.typed.len()).collect();
        lengths.sort_unstable_by(|one, other| other.cmp(one));
        let shortest = lengths[MOST_WORDS - 1];
        found.retain(|word| word.typed.len() >= shortest);
        found.truncate(MOST_WORDS);
    }
    found
}

/// The words of a text in small letters and without accents, each with whether it began with a
/// capital.
pub(crate) fn tokens(text: &str) -> impl Iterator<Item = (String, bool)> {
    let end = text
        .char_indices()
        .nth(READ)
        .map_or(text.len(), |(at, _)| at);
    text[..end]
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(|word| {
            let capital = word.starts_with(char::is_uppercase);
            let folded = word
                .chars()
                .flat_map(char::to_lowercase)
                .map(plain)
                .collect();
            (folded, capital)
        })
}

pub(crate) fn usual(word: &str) -> bool {
    static SET: LazyLock<HashSet<&str>> = LazyLock::new(|| USUAL.split_whitespace().collect());
    SET.contains(word)
}

/// Which of the words that stand for the same a word is one of, however it ends.
pub(crate) fn kind_of(word: &str) -> Option<usize> {
    static KINDS: LazyLock<HashMap<&str, usize>> = LazyLock::new(|| {
        let groups = ALIKE.iter().enumerate();
        groups
            .flat_map(|(kind, group)| group.split_whitespace().map(move |one| (one, kind)))
            .collect()
    });
    KINDS.get(word).copied()
}

/// The words that stand for the same, with their plural.
pub(crate) fn alike(kind: usize) -> impl Iterator<Item = String> {
    ALIKE[kind]
        .split_whitespace()
        .flat_map(|one| [one.to_owned(), format!("{one}s")])
}

fn named(typed: String) -> Word {
    let mut forms = other_ways(&typed);
    let kind = forms.iter().find_map(|form| kind_of(form));
    if let Some(kind) = kind {
        for one in alike(kind) {
            if !forms.contains(&one) {
                forms.push(one);
            }
        }
    }
    let near = near(&forms);
    Word {
        typed,
        forms,
        kind,
        near,
        day: false,
    }
}

/// What goes with any of these ways of a word and is none of them.
fn near(forms: &[String]) -> Vec<String> {
    let mut near = Vec::new();
    for group in NEAR {
        let mut members = group.split_whitespace();
        if members.any(|member| forms.iter().any(|form| form == member)) {
            let written = group
                .split_whitespace()
                .flat_map(|one| [one.to_owned(), format!("{one}s")]);
            for one in written {
                if !forms.contains(&one) && !near.contains(&one) {
                    near.push(one);
                }
            }
        }
    }
    near
}

/// The word and the ways it may end, when enough of it is left for them to be of it.
fn other_ways(word: &str) -> Vec<String> {
    let stem = ENDINGS_OFF.iter().find_map(|ending| {
        let least = if ending.len() >= 4 { 3 } else { 4 };
        word.strip_suffix(ending)
            .filter(|stem| stem.chars().count() >= least)
    });
    let mut forms = vec![word.to_owned()];
    match stem {
        Some(stem) => {
            for ending in ENDINGS_ON {
                let form = format!("{stem}{ending}");
                if form != word {
                    forms.push(form);
                }
            }
        }
        None if word.chars().any(char::is_alphabetic) => forms.push(format!("{word}s")),
        None => {}
    }
    forms
}

/// How many days from today a word names.
fn days_from(word: &str) -> Option<i64> {
    match word {
        "hoje" | "today" | "tonight" => Some(0),
        "amanha" | "tomorrow" => Some(1),
        "ontem" | "yesterday" => Some(-1),
        _ => None,
    }
}

/// A day is looked for by its name in the week, which is how what repeats is kept.
fn day_of(typed: String, today: Date, days: i64) -> Option<Word> {
    let date = today.checked_add(days.days()).ok()?;
    let names = WEEK[usize::from(date.weekday().to_monday_zero_offset().unsigned_abs())];
    let forms = names
        .into_iter()
        .flat_map(|name| [name.to_owned(), format!("{name}s")])
        .collect();
    Some(Word {
        typed,
        forms,
        kind: None,
        near: Vec::new(),
        day: true,
    })
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn typed(text: &str) -> Vec<String> {
        let found = of(text, date(2026, 12, 23));
        found.into_iter().map(|word| word.typed).collect()
    }

    #[test]
    fn usual_words_are_left_out_and_the_others_written_as_they_may_be() {
        assert_eq!(
            typed("Quando é que vence o meu seguro?"),
            ["vence", "seguro"]
        );
        assert_eq!(typed("what is it about, please?"), Vec::<String>::new());

        let found = of("meus carros, a consulta", date(2026, 12, 23));
        assert!(found[0].forms.iter().any(|form| form == "carro"));
        assert!(found[0].forms.iter().any(|form| form == "veiculo"));
        assert!(found[1].forms.iter().any(|form| form == "consultas"));
    }

    #[test]
    fn a_day_is_named_by_its_day_of_the_week() {
        // A Wednesday.
        let found = of("e amanhã?", date(2026, 12, 23));
        assert_eq!(found.len(), 1);
        assert!(found[0].day);
        assert!(found[0].forms.contains(&"quinta".to_owned()));
        assert!(found[0].forms.contains(&"thursdays".to_owned()));
    }
}
