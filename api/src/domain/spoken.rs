use super::time::{MONTHS, MONTHS_IN_FULL};

pub fn spoken(text: &str) -> String {
    let words: Vec<&str> = text.split(' ').collect();
    let mut said: Vec<String> = Vec::with_capacity(words.len());
    for (index, word) in words.iter().enumerate() {
        let core = word.trim_end_matches(['.', ',', '!', '?', ':', ';']);
        let ending = &word[core.len()..];
        let before = index.checked_sub(1).map(|previous| words[previous]);
        let replaced = match before {
            Some(day) if is_day(day) => month_in_full(core).map(str::to_owned),
            _ => None,
        };
        let replaced = replaced.or_else(|| {
            let (hour, minute) = clock_of(core)?;
            if matches!(before, Some("jam" | "pukul")) {
                said.pop();
            }
            Some(said_clock(hour, minute))
        });
        match replaced {
            Some(replaced) => said.push(format!("{replaced}{ending}")),
            None => said.push((*word).to_owned()),
        }
    }
    said.join(" ")
}

fn is_day(word: &str) -> bool {
    word.parse::<u32>().is_ok_and(|day| (1..=31).contains(&day))
}

fn month_in_full(word: &str) -> Option<&'static str> {
    let index = MONTHS.iter().position(|month| *month == word)?;
    Some(MONTHS_IN_FULL[index])
}

fn clock_of(word: &str) -> Option<(u32, u32)> {
    let (hour, minute) = word.split_once('.')?;
    let number = |digits: &str| {
        (digits.len() == 2 && digits.bytes().all(|byte| byte.is_ascii_digit()))
            .then(|| digits.parse::<u32>().ok())
            .flatten()
    };
    let (hour, minute) = (number(hour)?, number(minute)?);
    (hour < 24 && minute < 60).then_some((hour, minute))
}

fn said_clock(hour: u32, minute: u32) -> String {
    if matches!((hour, minute), (23, 59) | (0, 0)) {
        return "tengah malam".to_owned();
    }
    let part = match hour {
        0..=3 => "dini hari",
        4..=10 => "pagi",
        11..=14 => "siang",
        15..=17 => "sore",
        _ => "malam",
    };
    let twelve = |hour: u32| (hour + 11) % 12 + 1;
    match minute {
        0 => format!("jam {} {part}", twelve(hour)),
        30 => format!("jam setengah {} {part}", twelve(hour + 1)),
        _ => format!("jam {} lewat {minute} {part}", twelve(hour)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jam_dan_bulan_dibaca_seperti_orang_bicara() {
        for (written, said) in [
            (
                "Laporan kujadwalin besok 15.00 sampai 17.30, deadline Jumat, 25 Des 23.59.",
                "Laporan kujadwalin besok jam 3 sore sampai jam setengah 6 sore, deadline Jumat, 25 Desember tengah malam.",
            ),
            ("Mulai jam 09.05.", "Mulai jam 9 lewat 5 pagi."),
            (
                "12.00 lalu 00.30",
                "jam 12 siang lalu jam setengah 1 dini hari",
            ),
            ("Baca bab 2.10 dan Des", "Baca bab 2.10 dan Des"),
            ("Versi 25.99 siap", "Versi 25.99 siap"),
        ] {
            assert_eq!(spoken(written), said);
        }
    }
}
