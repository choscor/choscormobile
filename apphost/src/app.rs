use choscormobile_luau::compile;
use choscormobile_ui::Screen;

pub use choscormobile_app::{
    App, AppError, Clock, HOME_KIT, KIT, Program, Request, Saved, Setting, pack, unpack_all,
};

const PREVIEWS: &str = "previews";

#[derive(Clone, Debug, Default)]
pub struct Bundle {
    pub main: String,
    pub modules: Vec<(String, String)>,
    pub pictures: Vec<(String, Vec<u8>)>,
    pub saved: Saved,
    pub clock: Clock,
    pub seed: u32,
}

impl Bundle {
    pub fn show_preview(&mut self, name: &str) -> Result<(), String> {
        if !self.modules.iter().any(|(module, _)| module == PREVIEWS) {
            return Err("the folder has no previews.luau".into());
        }
        if name.contains(|letter: char| letter.is_control() || "\"\\".contains(letter)) {
            return Err("a preview's name has no quotes or backslashes".into());
        }
        self.main = format!(
            "local previews = require(\"app/{PREVIEWS}\")
            local draw = previews[\"{name}\"]
            if not draw then
                local names = {{}}
                for name in previews do table.insert(names, name) end
                table.sort(names)
                error(\"there is no such preview; there are: \" .. table.concat(names, \", \"), 0)
            end
            return function() return function() return draw() end end"
        );
        Ok(())
    }
}

pub fn start(source: &str, screen: Screen) -> Result<App, AppError> {
    let bundle = Bundle {
        main: source.into(),
        ..Bundle::default()
    };
    open(&bundle, screen)
}

pub fn open(bundle: &Bundle, screen: Screen) -> Result<App, AppError> {
    App::open(&build(bundle, &KIT)?, screen)
}

pub fn build(bundle: &Bundle, kit: &[(&str, &str)]) -> Result<Program, AppError> {
    let kit = kit.iter().map(|&(name, source)| (name.to_owned(), source));
    let own = bundle
        .modules
        .iter()
        .map(|(name, source)| (format!("app/{name}"), source.as_str()));
    let modules = kit
        .chain([("app".to_owned(), bundle.main.as_str())])
        .chain(own)
        .map(|(name, source)| Ok((name, compile(source)?)))
        .collect::<Result<_, AppError>>()?;
    Ok(Program {
        modules,
        pictures: bundle.pictures.clone(),
        saved: bundle.saved.clone(),
        clock: bundle.clock,
        seed: bundle.seed,
    })
}
