#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Data { client: String },
    Notice(String),
}

pub type Changes = tokio::sync::broadcast::Sender<Change>;
