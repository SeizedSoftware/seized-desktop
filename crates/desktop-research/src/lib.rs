//! Answers questions with a model that runs on this computer. Only the searches
//! and the visits to pages go over the internet.

mod answer;
mod curl;
mod model;
mod page;
mod passages;
mod research;
mod search;

pub use self::{model::Model, research::Desk, search::Finder};

#[derive(Debug, thiserror::Error)]
pub enum ResearchError {
    #[error("there is no model in {0}")]
    NoModel(String),
    #[error("could not start {0}")]
    Start(&'static str, #[source] std::io::Error),
    #[error("{0} ended by itself: {1}")]
    Ended(&'static str, String),
    #[error("{0} took too long to start")]
    Slow(&'static str),
    #[error("searching needs Docker: {0}")]
    Docker(String),
    #[error("the search gave a strange answer")]
    Search,
    #[error("the model gave an error: {0}")]
    Model(String),
    #[error("{0}")]
    Network(String),
    #[error("it was stopped")]
    Stopped,
}
