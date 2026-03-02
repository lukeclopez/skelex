use skelex_core::Storage;
use std::path::Path;
use std::sync::Arc;

pub struct AppContext {
    pub storage: Arc<Storage>,
}

impl AppContext {
    pub fn new(db_path: &Path) -> skelex_core::Result<Self> {
        let storage = Arc::new(Storage::open(db_path)?);
        Ok(Self { storage })
    }

    pub fn create(db_path: &Path) -> skelex_core::Result<Self> {
        let storage = Arc::new(Storage::new(db_path)?);
        Ok(Self { storage })
    }
}
