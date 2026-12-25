//! Examines models the way the page "Beyin" does. cargo test --test brains -- --ignored --nocapture

use freefall::brain::Thinker;
use freefall::brains::examine;
use freefall::core::provider::{Choice, Provider, SONNET};

#[tokio::test]
#[ignore = "asks a real Claude"]
async fn the_usual_claude_passes() {
    freefall::log::start();
    let trial = examine(Choice::default(), None).await.expect("an examination");
    println!("{trial:?}");
    assert_eq!((trial.right, trial.choice.provider, trial.choice.model.as_str()), (trial.of, Provider::ClaudePlan, SONNET));
    assert!(Thinker::new(&trial.choice, None).is_claude());
}

/// FREEFALL_TRY="ollama some-model", with the model on this Mac.
#[tokio::test]
#[ignore = "asks a model on this Mac"]
async fn another_model_is_examined() {
    let wanted = std::env::var("FREEFALL_TRY").expect("a provider and a model");
    let (provider, model) = wanted.split_once(' ').expect("a provider and a model");
    let provider: Provider = serde_json::from_value(provider.into()).expect("a provider");
    let trial = examine(Choice { provider, model: model.into(), takes_effort: true }, None).await.expect("an examination");
    println!("{trial:?}");
    assert!(trial.of >= trial.right);
}
