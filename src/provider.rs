use laravel::container::Registrar;
use laravel::foundation::ServiceProvider;

use crate::{Bitbucket, PROVIDER};

/// Registers [`Bitbucket`] under [`PROVIDER`].
#[derive(Debug, Clone, Copy, Default)]
pub struct BitbucketServiceProvider;

impl ServiceProvider for BitbucketServiceProvider {
    fn register(&self, app: &mut Registrar) {
        app.social().extend(PROVIDER, |_config| Bitbucket);
    }
}
