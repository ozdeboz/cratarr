//! Play On as Cratarr's own source asks it (`playon_base::Players`).

use std::future::Future;
use std::pin::Pin;

use cratarr_core::app::error::ToggleError;
use super::playon::PlayOn;
use cratarr_base::{app::playon_base::Command, app::playon_base::Players, app::playon_base::PlayerView};

impl Players for PlayOn {
    fn get(&self, name: &str, acting: &cratarr_domain::serve::who::Acting) -> Option<PlayerView> {
        PlayOn::get(self, name, acting)
    }

    fn followed(&self, acting: &cratarr_domain::serve::who::Acting) -> Option<PlayerView> {
        PlayOn::followed(self, acting)
    }

    fn online(&self, acting: &cratarr_domain::serve::who::Acting) -> Vec<PlayerView> {
        self.list(acting).iter().filter(|p| p.online).filter_map(|p| PlayOn::get(self, &p.name, acting)).collect()
    }

    fn summary(&self, acting: &cratarr_domain::serve::who::Acting) -> String {
        PlayOn::summary(self, acting)
    }

    fn command<'a>(&'a self, name: &'a str, command: Command, acting: &'a cratarr_domain::serve::who::Acting) -> Pin<Box<dyn Future<Output = Result<(), ToggleError>> + Send + 'a>> {
        Box::pin(PlayOn::command(self, name, command, acting))
    }
}
