use super::model::MsgMode;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Done,
    Snooze,
    AgendaToday,
    AgendaTomorrow,
    ReplyMode(MsgMode),
}

pub fn parse(text: &str) -> Option<Command> {
    let normalized = normalize(text);
    match normalized.as_str() {
        "selesai" | "sudah selesai" | "udah selesai" | "beres" | "sudah beres" | "udah beres" => {
            Some(Command::Done)
        }
        "tunda" | "tunda dulu" | "nanti" | "nanti aja" | "nanti saja" | "nanti dulu" => {
            Some(Command::Snooze)
        }
        "hari ini ada apa" | "ada apa hari ini" | "jadwal hari ini" => Some(Command::AgendaToday),
        "besok ada apa" | "ada apa besok" | "jadwal besok" => Some(Command::AgendaTomorrow),
        "jawab pakai suara" | "jawab pake suara" => Some(Command::ReplyMode(MsgMode::Voice)),
        "jawab pakai teks" | "jawab pake teks" => Some(Command::ReplyMode(MsgMode::Text)),
        _ => None,
    }
}

fn normalize(text: &str) -> String {
    text.to_lowercase()
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mengenali_perintah_utuh() {
        assert_eq!(parse("Selesai."), Some(Command::Done));
        assert_eq!(parse("  udah   beres! "), Some(Command::Done));
        assert_eq!(parse("Nanti aja"), Some(Command::Snooze));
        assert_eq!(parse("Hari ini ada apa?"), Some(Command::AgendaToday));
        assert_eq!(parse("besok ada apa"), Some(Command::AgendaTomorrow));
        assert_eq!(
            parse("Jawab pakai suara"),
            Some(Command::ReplyMode(MsgMode::Voice))
        );
    }

    #[test]
    fn kalimat_yang_lebih_panjang_bukan_perintah() {
        assert_eq!(parse("laporan selesai besok"), None);
        assert_eq!(parse("tambah tugas review materi, jawab pakai suara"), None);
        assert_eq!(parse("tunda laporan ke Jumat"), None);
        assert_eq!(parse(""), None);
    }
}
