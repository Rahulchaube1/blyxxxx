use crate::vm::{CompiledProgram, FunctionNames};
use blyx_ast::{BlyxFile, FnDef, Item};
use blyx_parser::BlyxParser;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

struct Module {
    ast: BlyxFile,
    path: PathBuf,
    dependencies: Vec<usize>,
}

pub struct ModuleGraph {
    modules: Vec<Module>,
    visited: HashMap<PathBuf, usize>,
    native: bool,
}

pub fn import_path(source: &Path, name: &str) -> PathBuf {
    let parent = source.parent().unwrap_or(Path::new("."));
    let mut relative = PathBuf::new();
    relative.extend(name.split("::"));
    relative.set_extension("blyx");
    let local = parent.join(&relative);
    if !local.exists() && name.starts_with("vendor::") {
        if let Some(root) = parent.ancestors().find(|d| d.join("Blyx.toml").is_file()) {
            return root.join(relative);
        }
    }
    local
}

impl ModuleGraph {
    pub fn load(path: &Path, root: BlyxFile) -> Result<Self, String> {
        let mut graph = Self { modules: Vec::new(), visited: HashMap::new(), native: false };
        let path = path.canonicalize().map_err(|e| format!("{}: {e}", path.display()))?;
        graph.visit(path, root, &mut HashSet::new())?;
        Ok(graph)
    }

    fn visit(
        &mut self,
        path: PathBuf,
        ast: BlyxFile,
        active: &mut HashSet<PathBuf>,
    ) -> Result<usize, String> {
        if active.len() >= 64 || self.modules.len() >= 4096 {
            return Err("module graph exceeds its depth or file limit".into());
        }
        active.insert(path.clone());
        let mut dependencies = Vec::new();
        let id = self.modules.len();
        self.visited.insert(path.clone(), id);
        let imports: Vec<_> = ast
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Use(u) => Some(u.path.clone()),
                _ => None,
            })
            .collect();
        self.modules.push(Module { ast, path: path.clone(), dependencies: Vec::new() });
        for name in imports {
            if crate::std_primitives::is_vm_module(&name) {
                continue;
            }
            if name.starts_with("std::") {
                self.native = true;
                continue;
            }
            let dep = import_path(&path, &name);
            let dep = dep
                .canonicalize()
                .map_err(|e| format!("cannot import '{name}' from {}: {e}", path.display()))?;
            if active.contains(&dep) {
                return Err(format!("cyclic import of {} in {}", dep.display(), path.display()));
            }
            let target = if let Some(&i) = self.visited.get(&dep) {
                i
            } else {
                let source =
                    std::fs::read_to_string(&dep).map_err(|e| format!("{}: {e}", dep.display()))?;
                let mut parser = BlyxParser::new(&source);
                let ast = parser.parse_file(&dep.to_string_lossy());
                if let Some(error) = parser.errors().first() {
                    return Err(crate::diagnostics::format(
                        &dep.to_string_lossy(),
                        &source,
                        error,
                        false,
                    ));
                }
                self.visit(dep, ast, active)?
            };
            dependencies.push(target);
        }
        self.modules[id].dependencies = dependencies;
        active.remove(&path);
        Ok(id)
    }
    pub fn requires_native(&self) -> bool {
        self.native
    }

    pub fn compile(&self) -> Result<CompiledProgram, String> {
        let imports: Vec<_> = self
            .modules
            .iter()
            .map(|m| crate::std_primitives::Imports::from_file(&m.ast))
            .collect();
        let mut consts = Vec::with_capacity(self.modules.len());
        for m in &self.modules {
            consts.push(
                crate::vm::collect_consts(&m.ast)
                    .map_err(|e| format!("{}: {e}", m.path.display()))?,
            );
        }
        let mut definitions = Vec::<(&FnDef, usize)>::new();
        let mut scopes = vec![FunctionNames::new(); self.modules.len()];
        let mut exports = vec![FunctionNames::new(); self.modules.len()];
        let mut main = None;
        for (id, m) in self.modules.iter().enumerate() {
            for item in &m.ast.items {
                if let Item::Fn(f) | Item::Function(f) = item {
                    let i = definitions.len();
                    let target = (i as u32, f.params.len());
                    if scopes[id].insert(f.name.clone(), target).is_some() {
                        return Err(format!(
                            "duplicate function '{}' in {}",
                            f.name,
                            m.path.display()
                        ));
                    }
                    if f.is_pub {
                        exports[id].insert(f.name.clone(), target);
                    }
                    if id == 0 && f.name == "main" {
                        main = Some(i);
                    }
                    definitions.push((f, id));
                }
            }
        }
        for (id, m) in self.modules.iter().enumerate() {
            for dep in &m.dependencies {
                for (name, target) in &exports[*dep] {
                    if scopes[id].insert(name.clone(), *target).is_some() {
                        return Err(format!(
                            "duplicate imported or local function '{name}' in {}",
                            m.path.display()
                        ));
                    }
                }
            }
        }
        Ok(CompiledProgram::compile_functions(
            definitions.into_iter().map(|(f, id)| {
                (f, &scopes[id], &consts[id], imports[id], Some(self.modules[id].path.as_path()))
            }),
            main,
            false,
        ))
    }
}
