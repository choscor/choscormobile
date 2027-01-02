use crate::catalog::{App, Catalog, Refusal, Spot};

pub trait Shelf {
    type Problem;

    fn save_package(&mut self, app: u32, spot: Spot, package: &[u8]) -> Result<(), Self::Problem>;
    fn remove_package(&mut self, app: u32, spot: Spot) -> Result<(), Self::Problem>;
    fn remove_data(&mut self, app: u32) -> Result<(), Self::Problem>;
    fn remove_packages(&mut self, app: u32) -> Result<(), Self::Problem>;
    fn save_catalog(&mut self, catalog: &[u8]) -> Result<(), Self::Problem>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stopped<P> {
    Refused(Refusal),
    Unsure(P),
}

impl Catalog {
    pub fn install_on<S: Shelf>(
        &mut self,
        disk: &mut S,
        app: App,
        package: &[u8],
    ) -> Result<Option<S::Problem>, Stopped<S::Problem>> {
        let mut changed = self.clone();
        let placed = changed.install(app).map_err(Stopped::Refused)?;
        disk.save_package(placed.number, placed.spot, package)
            .and_then(|()| disk.save_catalog(&changed.pack()))
            .map_err(Stopped::Unsure)?;
        *self = changed;
        if !placed.is_update {
            return Ok(None);
        }
        let old = placed.spot.other();
        Ok(disk.remove_package(placed.number, old).err())
    }

    pub fn remove_from<S: Shelf>(&mut self, disk: &mut S, number: u32) -> Result<bool, S::Problem> {
        let mut changed = self.clone();
        if !changed.remove(number) {
            return Ok(false);
        }
        disk.remove_data(number)
            .and_then(|()| disk.remove_packages(number))
            .and_then(|()| disk.save_catalog(&changed.pack()))?;
        *self = changed;
        Ok(true)
    }
}
