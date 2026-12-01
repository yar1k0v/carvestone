//! Code graph: a definition and its call sites are found, and a changed file shows in the next query.

use carvestone_engine::code::{CodeQuery, find, uses};
use carvestone_engine::search::Hit;

use crate::support::Store;

fn query(target: &str) -> CodeQuery {
    CodeQuery {
        target: target.into(),
        ..CodeQuery::default()
    }
}

/// The file of every hit.
fn paths(hits: &[Hit]) -> Vec<&str> {
    hits.iter().map(|hit| hit.path.as_str()).collect()
}

/// The file an expected hit line names: the field after the symbol, before `:L`.
fn file_of(line: &str) -> &str {
    let at = line.split("  ").nth(1).unwrap_or_default();
    at.split(":L").next().unwrap_or_default()
}

/// A store whose code lives under `src/`.
fn project(files: &[(&str, &str)]) -> Store {
    let store = Store::new();
    store.write("stone/config.yml", "project: t\ntask_prefix: CS\ncode_roots: [src/]\n");
    for (rel, text) in files {
        store.write(rel, text);
    }
    store
}

/// Rust edges need the crate manifest: it tells which crate a file belongs to.
const CARGO: &str = "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n";

/// `start` calls `app::run`, which calls `util::helper`; `Runner::total` calls nothing.
fn rust_project() -> Store {
    project(&[
        ("Cargo.toml", CARGO),
        (
            "src/lib.rs",
            "pub mod app;\npub mod util;\n\npub fn start() -> u32 {\n    app::run()\n}\n",
        ),
        ("src/util.rs", "pub fn helper() -> u32 {\n    1\n}\n"),
        (
            "src/app.rs",
            "use crate::util::helper;\n\npub struct Runner {\n    pub count: u32,\n}\n\nimpl Runner {\n    pub fn total(&self) -> u32 {\n        self.count\n    }\n}\n\npub fn run() -> u32 {\n    helper()\n}\n",
        ),
    ])
}

/// A Terraform resource, and a second file in its folder that names it.
const TF_VPC: &str = "resource \"aws_vpc\" \"main\" {\n  cidr_block = \"10.0.0.0/16\"\n}\n";
const TF_SUBNET: &str = "resource \"aws_subnet\" \"a\" {\n  vpc_id = aws_vpc.main.id\n}\n";

#[test]
fn each_language_finds_a_definition_and_its_call_site_in_another_file() {
    // (language, files, name, find lines, uses lines); only the file of each expected line is checked.
    type Row<'a> = (&'a str, &'a [(&'a str, &'a str)], &'a str, &'a [&'a str], &'a [&'a str]);
    let rows: [Row; 15] = [
        (
            "rust",
            &[
                ("Cargo.toml", CARGO),
                ("src/lib.rs", "pub mod app;\npub mod util;\n"),
                ("src/util.rs", "pub fn helper() -> u32 {\n    1\n}\n"),
                (
                    "src/app.rs",
                    "use crate::util::helper;\n\npub fn run() -> u32 {\n    helper()\n}\n",
                ),
            ],
            "helper",
            &["util::helper  src/util.rs:L1-3  function  exact  pub fn helper() -> u32"],
            &[
                "src/app.rs  src/app.rs:L1-5  imports  exact  @L1",
                "app::run  src/app.rs:L3-5  calls  exact  @L4 pub fn run() -> u32",
            ],
        ),
        (
            "rust method",
            &[
                ("Cargo.toml", CARGO),
                ("src/lib.rs", "pub mod app;\npub mod world;\n"),
                (
                    "src/world.rs",
                    "pub struct World;\n\nimpl World {\n    pub fn new() -> World {\n        World\n    }\n}\n",
                ),
                (
                    "src/app.rs",
                    "use crate::world::World;\n\npub fn run() -> World {\n    World::new()\n}\n",
                ),
            ],
            "World::new",
            &["world::World::new  src/world.rs:L4-6  method  exact  pub fn new() -> World"],
            &["app::run  src/app.rs:L3-5  calls  exact  @L4 pub fn run() -> World"],
        ),
        (
            "rust method tail keeps case",
            &[
                ("Cargo.toml", CARGO),
                ("src/lib.rs", "pub mod app;\npub mod geo;\n"),
                (
                    "src/geo.rs",
                    "pub mod world;\n\npub struct World;\n\nimpl World {\n    pub fn new() -> World {\n        World\n    }\n}\n",
                ),
                ("src/geo/world.rs", "pub fn new() -> u32 {\n    1\n}\n"),
                (
                    "src/app.rs",
                    "use crate::geo::World;\n\npub fn run() -> World {\n    World::new()\n}\n",
                ),
            ],
            "World::new",
            &["geo::World::new  src/geo.rs:L6-8  method  exact  pub fn new() -> World"],
            &["app::run  src/app.rs:L3-5  calls  exact  @L4 pub fn run() -> World"],
        ),
        (
            "rust macro call",
            &[
                ("Cargo.toml", CARGO),
                ("src/lib.rs", "pub mod app;\npub mod util;\n"),
                ("src/util.rs", "pub fn helper() -> u32 {\n    1\n}\n"),
                (
                    "src/app.rs",
                    "use crate::util::helper;\n\npub fn run() -> String {\n    format!(\"{}\", helper())\n}\n",
                ),
            ],
            "helper",
            &["util::helper  src/util.rs:L1-3  function  exact  pub fn helper() -> u32"],
            &[
                "src/app.rs  src/app.rs:L1-5  imports  exact  @L1",
                "app::run  src/app.rs:L3-5  calls  exact  @L4 pub fn run() -> String",
            ],
        ),
        (
            "rust module and method",
            &[
                ("Cargo.toml", CARGO),
                ("src/lib.rs", "pub mod app;\npub mod world;\n"),
                (
                    "src/world.rs",
                    "pub struct Globe;\n\npub fn make() -> Globe {\n    Globe\n}\n\nimpl Globe {\n    pub fn world(&self) -> u32 {\n        1\n    }\n}\n",
                ),
                (
                    "src/app.rs",
                    "use crate::world;\n\npub fn run() -> String {\n    format!(\"{}\", world::make().world())\n}\n",
                ),
            ],
            "world",
            &[
                "world  src/lib.rs:L2-2  module  exact  pub mod world;",
                "world::Globe::world  src/world.rs:L8-10  method  exact  pub fn world(&self) -> u32",
                "world::Globe  src/world.rs:L1-1  type  exact  pub struct Globe",
                "world::make  src/world.rs:L3-5  function  exact  pub fn make() -> Globe",
            ],
            &[
                "src/app.rs  src/app.rs:L1-5  imports  exact  @L1",
                "app::run  src/app.rs:L3-5  calls  inferred  @L4 pub fn run() -> String",
            ],
        ),
        (
            "rust module and two methods",
            &[
                ("Cargo.toml", CARGO),
                ("src/lib.rs", "pub mod app;\npub mod world;\n"),
                (
                    "src/world.rs",
                    "pub struct Globe;\npub struct Moon;\n\nimpl Globe {\n    pub fn world(&self) -> u32 {\n        1\n    }\n}\n\nimpl Moon {\n    pub fn world(&self) -> u32 {\n        2\n    }\n}\n",
                ),
                ("src/app.rs", "use crate::world;\n\npub fn run() {}\n"),
            ],
            "world",
            &[
                "world  src/lib.rs:L2-2  module  exact  pub mod world;",
                "world::Globe::world  src/world.rs:L5-7  method  exact  pub fn world(&self) -> u32",
                "world::Moon::world  src/world.rs:L11-13  method  exact  pub fn world(&self) -> u32",
                "world::Globe  src/world.rs:L1-1  type  exact  pub struct Globe",
                "world::Moon  src/world.rs:L2-2  type  exact  pub struct Moon",
            ],
            &["src/app.rs  src/app.rs:L1-3  imports  exact  @L1"],
        ),
        (
            "rust fn declared in a macro body",
            &[
                ("Cargo.toml", CARGO),
                ("src/lib.rs", "pub mod app;\npub mod util;\n"),
                ("src/util.rs", "pub fn zz_target() {}\n"),
                (
                    "src/app.rs",
                    "use crate::util::zz_target;\n\npub fn run() {\n    declare! { fn zz_target() {} }\n}\n",
                ),
            ],
            "zz_target",
            &["util::zz_target  src/util.rs:L1-1  function  exact  pub fn zz_target()"],
            &["src/app.rs  src/app.rs:L1-5  imports  exact  @L1"],
        ),
        (
            "typescript",
            &[
                ("src/util.ts", "export function helper(): number {\n  return 1;\n}\n"),
                (
                    "src/app.ts",
                    "import { helper } from \"./util\";\n\nexport function run(): number {\n  return helper();\n}\n",
                ),
            ],
            "helper",
            &["src/util::helper  src/util.ts:L1-3  function  exact  export function helper(): number"],
            &[
                "src/app.ts  src/app.ts:L1-5  imports  exact  @L1",
                "src/app::run  src/app.ts:L3-5  calls  exact  @L4 export function run(): number",
            ],
        ),
        (
            "python",
            &[
                ("src/util.py", "def helper():\n    return 1\n"),
                (
                    "src/app.py",
                    "from util import helper\n\n\ndef run():\n    return helper()\n",
                ),
            ],
            "helper",
            &["util.helper  src/util.py:L1-2  function  exact  def helper()"],
            &[
                "src/app.py  src/app.py:L1-5  imports  exact  @L1",
                "app.run  src/app.py:L4-5  calls  exact  @L5 def run()",
            ],
        ),
        (
            "csharp",
            &[
                (
                    "src/Util.cs",
                    "namespace Demo\n{\n    public static class Util\n    {\n        public static int Helper()\n        {\n            return 1;\n        }\n    }\n}\n",
                ),
                (
                    "src/App.cs",
                    "using Demo;\n\nnamespace Demo\n{\n    public class App\n    {\n        public int Run()\n        {\n            return Util.Helper();\n        }\n    }\n}\n",
                ),
            ],
            "Helper",
            &["Demo.Util.Helper  src/Util.cs:L5-8  method  exact  public static int Helper()"],
            &["Demo.App.Run  src/App.cs:L7-10  calls  exact  @L9 public int Run()"],
        ),
        (
            "dart",
            &[
                ("src/lib/util.dart", "int helper() {\n  return 1;\n}\n"),
                (
                    "src/lib/app.dart",
                    "import 'util.dart';\n\nint run() {\n  return helper();\n}\n",
                ),
            ],
            "helper",
            &["src/lib/util.dart#helper  src/lib/util.dart:L1-3  function  exact  int helper()"],
            &["src/lib/app.dart#run  src/lib/app.dart:L3-5  calls  exact  @L4 int run()"],
        ),
        (
            "sql",
            &[
                (
                    "src/db/customers.sql",
                    "CREATE TABLE customers (\n  id INT PRIMARY KEY\n);\n",
                ),
                (
                    "src/db/orders.sql",
                    "CREATE TABLE orders (\n  id INT PRIMARY KEY,\n  customer_id INT REFERENCES customers(id)\n);\n",
                ),
            ],
            "customers",
            &["customers  src/db/customers.sql:L1-3  type  exact  CREATE TABLE customers ("],
            &["orders  src/db/orders.sql:L1-4  references  exact  @L1 CREATE TABLE orders ("],
        ),
        (
            "terraform",
            &[
                ("src/infra/net/main.tf", TF_VPC),
                ("src/infra/net/outputs.tf", TF_SUBNET),
            ],
            "aws_vpc.main",
            &["src/infra/net#aws_vpc.main  src/infra/net/main.tf:L1-3  type  exact  resource \"aws_vpc\" \"main\" {"],
            &[],
        ),
        (
            "json",
            &[(
                "src/config/app.json",
                "{\n  \"database\": {\n    \"host\": \"x\"\n  }\n}\n",
            )],
            "database",
            &["src/config/app.json#database  src/config/app.json:L2-4  member  exact  \"database\": {"],
            &[],
        ),
        (
            "yaml",
            &[("src/config/app.yaml", "server:\n  port: 80\n")],
            "server",
            &["src/config/app.yaml#server  src/config/app.yaml:L1-2  member  exact  server:"],
            &[],
        ),
    ];
    for (lang, files, name, want_find, want_uses) in rows {
        let store = project(files);
        let repo = store.repo();
        let found = find(&repo, &query(name)).unwrap();
        let used = uses(&repo, &query(name)).unwrap();
        let found_lines: Vec<String> = found.hits.iter().map(Hit::line).collect();
        let used_lines: Vec<String> = used.hits.iter().map(Hit::line).collect();
        for want in want_find {
            assert!(
                paths(&found.hits).contains(&file_of(want)),
                "{lang} find: {want}; got {found_lines:?}"
            );
        }
        for want in want_uses {
            assert!(
                paths(&used.hits).contains(&file_of(want)),
                "{lang} uses: {want}; got {used_lines:?}"
            );
        }
        if want_uses.is_empty() {
            assert!(used_lines.is_empty(), "{lang} uses: want none, got {used_lines:?}");
        }
    }

    // A module block's local `source` imports the Terraform files of that folder.
    let store = project(&[
        ("src/infra/net/main.tf", TF_VPC),
        ("src/infra/net/outputs.tf", TF_SUBNET),
        ("src/infra/main.tf", "module \"net\" {\n  source = \"./net\"\n}\n"),
    ]);
    let used: Vec<String> = uses(&store.repo(), &query("src/infra/net/main.tf"))
        .unwrap()
        .hits
        .iter()
        .map(Hit::line)
        .collect();
    assert_eq!(
        used,
        ["src/infra#module.net  src/infra/main.tf:L1-3  imports  exact  @L2 module \"net\" {"]
    );
}

#[test]
fn a_changed_file_shows_in_the_next_query() {
    let store = rust_project();
    let repo = store.repo();
    assert!(!uses(&repo, &query("helper")).unwrap().hits.is_empty());
    assert!(find(&repo, &query("fresh")).unwrap().hits.is_empty());

    store.write(
        "src/app.rs",
        "pub fn run() -> u32 {\n    2\n}\n\npub fn fresh() -> u32 {\n    3\n}\n",
    );
    assert!(!find(&repo, &query("fresh")).unwrap().hits.is_empty());
    assert!(uses(&repo, &query("helper")).unwrap().hits.is_empty());
}

#[test]
fn an_empty_answer_says_what_is_not_indexed() {
    let store = rust_project();
    let repo = store.repo();
    let rows = [
        ("uses", uses(&repo, &query("total")).unwrap().gap),
        ("find", find(&repo, &query("zzz")).unwrap().gap),
    ];
    for (command, gap) in rows {
        let gap = gap.unwrap_or_else(|| panic!("{command} has no gap"));
        let lines: Vec<&str> = gap.lines().collect();
        assert_eq!(lines.len(), 3, "{command}: {gap}");
        assert_eq!(
            lines[1], "not indexed: string literals, nested config keys",
            "{command}"
        );
    }
}
