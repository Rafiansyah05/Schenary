use crate::{plan::wib, support::FakeAi};
use schenary_api::ai::{client::ChatMessage, prompt};

#[tokio::test]
async fn permintaan_hemat_token() {
    let (fake, client) = FakeAi::start(&[r#"{"items":[]}"#]).await;
    let completion = client
        .complete(&[ChatMessage {
            role: "user",
            content: "halo".to_owned(),
        }])
        .await
        .unwrap();

    assert_eq!(completion.usage.cache_hit, 800);
    assert_eq!(completion.usage.cache_miss, 500);
    assert_eq!(completion.usage.output, 150);
    let requests = fake.requests.lock().unwrap();
    let body = &requests[0];
    assert_eq!(body["model"], "deepseek-flash");
    assert_eq!(body["thinking"]["type"], "disabled");
    assert_eq!(body["response_format"]["type"], "json_object");
    assert_eq!(body["max_tokens"], 600);
}

#[tokio::test]
async fn saldo_dolar_dibaca_sekali_lalu_diingat() {
    let (fake, client) = FakeAi::start(&[]).await;
    for _ in 0..2 {
        assert_eq!(client.balance().await.unwrap(), Some(1.85));
    }
    assert_eq!(fake.calls(), 1);
}

#[test]
fn prompt_sistem_selalu_sama_agar_kena_cache() {
    let first = prompt::build(
        "satu",
        wib("2026-12-23T07:00:00Z".parse().unwrap()),
        &[],
        &[],
        &[],
        None,
        true,
    );
    let second = prompt::build(
        "dua",
        wib("2026-12-25T18:00:00Z".parse().unwrap()),
        &[],
        &[],
        &[],
        None,
        false,
    );
    assert_eq!(first[0].role, "system");
    assert_eq!(first[0].content, second[0].content);
    assert!(first[1].content.contains("Rabu 2026-12-23T14:00:00+07:00"));
    assert!(
        second[1]
            .content
            .contains("Sabtu 2026-12-26T01:00:00+07:00")
    );
}
