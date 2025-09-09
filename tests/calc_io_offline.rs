use std::env;

#[test]
fn calc_eval_basic() {
    let v = gpt_scraper::tools::calc::evaluate("2+3*4").unwrap();
    assert_eq!(v, 14.0);
}

#[test]
fn csv_read_write_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("q.csv");
    std::fs::write(&p, "id,question,notes\nQ1,What?,n\n").unwrap();
    let items = gpt_scraper::io::read_csv(&p).unwrap();
    assert_eq!(items.len(), 1);
    let out = dir.path().join("out.csv");
    gpt_scraper::io::write_csv(&out, &items).unwrap();
    let items2 = gpt_scraper::io::read_csv(&out).unwrap();
    assert_eq!(items2.len(), 1);
}

#[test]
fn offline_fetch() {
    env::set_var("GPT_SCRAPER_OFFLINE", "1");
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async move {
        let page = gpt_scraper::tools::fetch::fetch_readable("https://example.com").await.unwrap();
        assert!(page.text.contains("offline"));
    });
}

