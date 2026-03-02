use skelex_core::Storage;
use std::path::Path;
use std::rc::Rc;

pub struct AppContext {
    pub storage: Rc<Storage>,
    pub verbose: bool,
}

impl AppContext {
    pub fn new(db_path: &Path, verbose: bool) -> skelex_core::Result<Self> {
        let storage = Rc::new(Storage::open(db_path)?);
        Ok(Self { storage, verbose })
    }

    pub fn create(db_path: &Path, verbose: bool) -> skelex_core::Result<Self> {
        let storage = Rc::new(Storage::new(db_path)?);
        Ok(Self { storage, verbose })
    }
}
