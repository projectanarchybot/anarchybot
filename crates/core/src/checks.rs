//! What an answer may have got wrong, found by code alone. For now it is only counted: nothing
//! the person sees changes, so that how often each happens is known before anything is done.

/// Gave up without trying a tool.
const GAVE_UP: &str = "gave_up";
/// Said it did something that no tool did.
pub(crate) const UNBACKED: &str = "unbacked_claim";
/// Answered in another language than the person's.
const LANGUAGE: &str = "other_language";

/// What the answer used.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Used {
    /// Any tool, whether or not it went well.
    pub(crate) any: bool,
    /// One that did something, and not only looked.
    pub(crate) acted: bool,
}

/// Said in the first person that it cannot.
const CANNOT: &[&str] = &[
    "não consigo",
    "não posso",
    "não tenho como",
    "não tenho acesso",
    "não sou capaz",
    "i can't",
    "i cannot",
    "i can not",
    "i'm not able",
    "i am not able",
    "i'm unable",
    "i am unable",
    "i don't have access",
    "i do not have access",
    "i have no way",
];

/// What after one of those makes it another thing: "I can't wait", "não posso deixar de".
const NOT_GIVING_UP: &[&str] = &["wait", "help", "stress", "deixar", "esperar"];

/// Said in the first person that something was done.
const DID: &[&str] = &[
    "marquei",
    "anotei",
    "agendei",
    "enviei",
    "mandei",
    "criei",
    "salvei",
    "guardei",
    "adicionei",
    "apaguei",
    "removi",
    "cancelei",
    "atualizei",
    "registrei",
];

/// The same in English, after "I", "I've" or "I have".
const DONE: &[&str] = &[
    "added",
    "sent",
    "scheduled",
    "created",
    "saved",
    "marked",
    "noted",
    "deleted",
    "removed",
    "cancelled",
    "canceled",
    "updated",
    "booked",
];

/// Words that make a claim of the sentence something else: denied, supposed or of another time.
const NOT_A_CLAIM: &[&str] = &[
    "não",
    "nunca",
    "nem",
    "se",
    "caso",
    "quando",
    "ontem",
    "antes",
    "not",
    "never",
    "if",
    "when",
    "yesterday",
    "earlier",
    "haven't",
    "didn't",
];

/// Common words of each language that are not words of the other.
const PORTUGUESE: &[&str] = &[
    "que", "não", "uma", "um", "para", "com", "você", "está", "isso", "por", "mais", "como", "mas",
    "seu", "sua", "já", "também", "ou", "de", "da", "em", "os", "na", "é", "eu", "meu", "minha",
    "obrigado", "oi", "olá", "aqui", "quer", "pode", "foi",
];
const ENGLISH: &[&str] = &[
    "the", "and", "you", "is", "are", "to", "of", "that", "it", "for", "with", "this", "your",
    "have", "not", "can", "will", "what", "please", "my", "i", "be", "was", "here", "want",
    "hello", "thanks",
];

/// What to count of an answer to what the person asked.
pub(crate) fn found(asked: &str, answer: &str, used: Used) -> Vec<&'static str> {
    let prose = prose(answer);
    let sentences = sentences(&prose);
    let mut found = Vec::new();
    if !used.any && sentences.iter().any(|words| gives_up(words)) {
        found.push(GAVE_UP);
    }
    if !used.acted && sentences.iter().any(|words| claims(words)) {
        found.push(UNBACKED);
    }
    if let (Some(asked), Some(answered)) = (language(&self::prose(asked)), language(&prose))
        && asked != answered
    {
        found.push(LANGUAGE);
    }
    found
}

/// The text without code nor what it quotes, which are not the words of who answers.
fn prose(text: &str) -> String {
    let outside_blocks = text.split("```").step_by(2).collect::<Vec<_>>().join(" ");
    let lines = outside_blocks
        .lines()
        .filter(|line| !line.trim_start().starts_with('>'));
    let mut prose = String::with_capacity(text.len());
    for line in lines {
        let unquoted = line.split(['"', '`', '“', '”']).step_by(2);
        for piece in unquoted {
            prose.push_str(piece);
        }
        prose.push('\n');
    }
    prose.to_lowercase().replace('’', "'")
}

/// The words of each sentence that is not a question.
fn sentences(prose: &str) -> Vec<Vec<&str>> {
    prose
        .split_inclusive(['.', '!', '?', '\n', ';', ':'])
        .filter(|sentence| !sentence.ends_with('?'))
        .map(|sentence| words(sentence).collect())
        .collect()
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|letter: char| !letter.is_alphanumeric() && letter != '\'')
        .filter(|word| !word.is_empty())
}

fn gives_up(sentence: &[&str]) -> bool {
    CANNOT.iter().any(|phrase| {
        let length = words(phrase).count();
        sentence.windows(length).enumerate().any(|(at, window)| {
            window.iter().copied().eq(words(phrase))
                && !sentence
                    .get(at + length)
                    .is_some_and(|next| NOT_GIVING_UP.contains(next))
        })
    })
}

fn claims(sentence: &[&str]) -> bool {
    if sentence.iter().any(|word| NOT_A_CLAIM.contains(word)) {
        return false;
    }
    sentence.iter().enumerate().any(|(at, word)| {
        let before = |back: usize| at.checked_sub(back).map(|at| sentence[at]);
        let english = DONE.contains(word)
            && (matches!(before(1), Some("i" | "i've"))
                || before(1) == Some("have") && before(2) == Some("i"));
        DID.contains(word) || english
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spoken {
    Portuguese,
    English,
}

/// Which of the two a text is in, when enough common words of one, and few of the other, say so.
fn language(prose: &str) -> Option<Spoken> {
    let (mut portuguese, mut english) = (0_u32, 0_u32);
    for word in words(prose) {
        portuguese += u32::from(PORTUGUESE.contains(&word));
        english += u32::from(ENGLISH.contains(&word));
    }
    let clear = |one: u32, other: u32| one >= 3 && one > other * 2;
    if clear(portuguese, english) {
        Some(Spoken::Portuguese)
    } else if clear(english, portuguese) {
        Some(Spoken::English)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOTHING: Used = Used {
        any: false,
        acted: false,
    };
    const LOOKED: Used = Used {
        any: true,
        acted: false,
    };
    const ACTED: Used = Used {
        any: true,
        acted: true,
    };

    fn of(answer: &str, used: Used) -> Vec<&'static str> {
        found("", answer, used)
    }

    #[test]
    fn giving_up_without_a_tool_is_found() {
        for answer in [
            "Não consigo ver a sua agenda.",
            "Infelizmente, não tenho como fazer isso.",
            "I can't open that page.",
            "I’m unable to reach your calendar.",
        ] {
            assert_eq!(of(answer, NOTHING), [GAVE_UP], "{answer}");
            assert!(of(answer, LOOKED).is_empty(), "{answer} after trying");
        }
        for answer in [
            "Não posso deixar de avisar: chove amanhã.",
            "I can't wait to see the photos!",
            "Você não consegue abrir?",
            "Não consigo abrir?",
            "The page says \"I cannot help\".",
            "```\nI can't\n```\nThat is what the program prints.",
            "> não posso ir\nFoi o que ela escreveu.",
            "Consigo, sim.",
        ] {
            assert!(of(answer, NOTHING).is_empty(), "{answer}");
        }
    }

    #[test]
    fn a_claim_with_no_tool_behind_it_is_found() {
        for answer in [
            "Já marquei para sexta.",
            "Pronto! Anotei na lista.",
            "I've added it to the list.",
            "I have scheduled the meeting.",
            "Done. I sent the message.",
        ] {
            assert_eq!(of(answer, NOTHING), [UNBACKED], "{answer}");
            assert_eq!(of(answer, LOOKED), [UNBACKED], "{answer} only looked");
            assert!(of(answer, ACTED).is_empty(), "{answer} acted");
        }
        for answer in [
            "Ainda não marquei nada.",
            "Quer que eu marque? Já marquei antes, ontem.",
            "Se eu enviei errado, me avise.",
            "Posso anotar para você.",
            "I haven't sent anything.",
            "You added it yourself.",
            "Should I say I sent it?",
            "When I have added it, I will tell you.",
        ] {
            assert!(of(answer, NOTHING).is_empty(), "{answer}");
        }
    }

    #[test]
    fn an_answer_in_another_language_is_found() {
        let portuguese = "Oi, você pode ver o que está na minha agenda para hoje?";
        let english = "Hello, can you tell me what is on my calendar for today?";
        let in_portuguese = "Hoje você tem uma reunião com a equipe, e não há mais nada.";
        let in_english = "You have a meeting with the team today, and that is all.";

        assert_eq!(found(portuguese, in_english, ACTED), [LANGUAGE]);
        assert_eq!(found(english, in_portuguese, ACTED), [LANGUAGE]);
        assert!(found(portuguese, in_portuguese, ACTED).is_empty());
        assert!(found(english, in_english, ACTED).is_empty());
        // Too little to tell, a name, a list of figures, or code in English.
        for (asked, answer) in [
            ("ok", in_english),
            (portuguese, "OK."),
            (portuguese, "The Office, 21h."),
            (portuguese, "12, 13 e 14."),
            (
                portuguese,
                "Segue:\n```\nthis is the output of the program that you have\n```",
            ),
            (
                portuguese,
                "A frase é \"you are the one that I want to be with\".",
            ),
        ] {
            assert!(found(asked, answer, ACTED).is_empty(), "{asked} / {answer}");
        }
    }
}
